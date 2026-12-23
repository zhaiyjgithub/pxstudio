//! The protocol list export on the demo's protocol pattern: a UART decoder's
//! rows to CSV and TXT, the header and lines PXTOOL writes, and the
//! refusals. One test, because the core is one per process.
use std::collections::{BTreeMap, BTreeSet};
use futures_executor::block_on;
use pxstudio_core::{
    api,
    error::PxErrorCode,
    model::{AnnotationQuery, DecoderSpec, ProtocolExportFormat, ProtocolExportOptions},
};
const TIMEOUT: u64 = 60_000;

/// Removes the decoders the demo's pattern file loads, so the test sees only its own.
async fn clear_decoders() {
    for d in api::decoders().await.unwrap() {
        api::remove_decoder(d.instance_id).await.unwrap();
    }
}
fn scratch(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("pxstudio-core-protocol-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir.join(name)
}
fn options(path: &std::path::Path, id: &str) -> ProtocolExportOptions {
    ProtocolExportOptions { path: path.to_string_lossy().into_owned(), instance_id: id.into(), ..Default::default() }
}
#[test]
fn demo_protocol_list_export() {
    block_on(async {
        let devices = api::devices().await.unwrap();
        let demo = devices.iter().find(|d| d.name == "Demo Device").expect("demo device");
        api::open_device(demo.id.clone()).await.expect("open the demo");
        api::set_demo_pattern("protocol".into()).await.expect("pattern");
        clear_decoders().await;
        api::start_capture(false).await.expect("start");
        api::wait_for_capture(TIMEOUT).await.expect("capture ends");
        let id = api::add_decoder(DecoderSpec {
            id: "uart_c".into(),
            channels: BTreeMap::from([("rx".into(), 5)]),
            options: Some(BTreeMap::from([("baudrate".into(), 115200.into())])),
            label: Some("UART".into()),
            stack_on: None,
        })
        .await
        .expect("add uart_c");
        let states = api::wait_for_decoders(TIMEOUT).await.expect("decoding ends");
        let state = states.iter().find(|d| d.instance_id == id).unwrap().clone();
        let rows: Vec<_> = state.rows.iter().filter(|r| r.count > 0.0).cloned().collect();
        assert!(!rows.is_empty(), "{state:?}");
        println!("rows: {:?}", rows.iter().map(|r| (r.index, &r.title, r.count)).collect::<Vec<_>>());
        // ---- every row with annotations ----
        let csv = scratch("list.csv");
        api::export_protocol(options(&csv, &id), |_| {}).await.expect("export");
        let text = std::fs::read_to_string(&csv).unwrap();
        let mut lines = text.lines();
        let header = lines.next().unwrap();
        let titles: Vec<&str> = rows.iter().map(|r| r.title.as_str()).collect();
        assert_eq!(header, format!("Id,Time[ns],{}", titles.join(",")));
        let body: Vec<&str> = lines.collect();
        // Every annotation is in one line; a line per distinct start at least.
        let mut starts = BTreeSet::new();
        let mut annotations = 0usize;
        for r in &rows {
            let page = api::annotations(AnnotationQuery { instance_id: id.clone(), row: Some(r.index), limit: Some(10000), ..Default::default() })
                .await
                .unwrap();
            annotations += page.items.len();
            starts.extend(page.items.iter().map(|a| a.start as u64));
        }
        assert!(body.len() >= starts.len() && body.len() <= annotations, "{} lines, {} starts, {} annotations", body.len(), starts.len(), annotations);
        let mut cells = 0usize;
        let mut last = -1.0f64;
        for (i, line) in body.iter().enumerate() {
            let mut parts = line.splitn(3, ',');
            assert_eq!(parts.next().unwrap(), (i + 1).to_string());
            let t: f64 = parts.next().unwrap().parse().unwrap();
            assert!(t >= last, "times ascend: {line}");
            last = t;
            let rest = parts.next().unwrap_or("");
            cells += rest.split(',').filter(|c| !c.is_empty()).count();
        }
        assert!(cells >= annotations, "{cells} cells, {annotations} annotations");
        assert!(!scratch("list.csv.part").exists());
        // ---- TXT has the same lines; one row has one column ----
        let txt = scratch("list.txt");
        api::export_protocol(ProtocolExportOptions { format: Some(ProtocolExportFormat::Txt), ..options(&txt, &id) }, |_| {})
            .await
            .expect("txt");
        assert_eq!(std::fs::read_to_string(&txt).unwrap(), text);
        let one = scratch("one.csv");
        let first = rows[0].index;
        api::export_protocol(ProtocolExportOptions { rows: Some(vec![first]), ..options(&one, &id) }, |_| {})
            .await
            .expect("one row");
        let one_text = std::fs::read_to_string(&one).unwrap();
        assert_eq!(one_text.lines().next().unwrap(), format!("Id,Time[ns],{}", rows[0].title));
        assert_eq!(one_text.lines().count() - 1, rows[0].count as usize);
        // ---- refusals ----
        let bad = scratch("bad.csv");
        let err = api::export_protocol(options(&bad, "nosuch"), |_| {}).await.unwrap_err();
        assert_eq!(err.code, PxErrorCode::DecoderNotFound, "{err:?}");
        for r in [vec![999], vec![]] {
            let err = api::export_protocol(ProtocolExportOptions { rows: Some(r.clone()), ..options(&bad, &id) }, |_| {}).await.unwrap_err();
            assert_eq!(err.code, PxErrorCode::InvalidRequest, "{r:?}: {err:?}");
        }
        let err = api::export_protocol(ProtocolExportOptions { path: " ".into(), ..options(&bad, &id) }, |_| {}).await.unwrap_err();
        assert_eq!(err.code, PxErrorCode::InvalidRequest);
        // A row without annotations is no data.
        if let Some(empty) = state.rows.iter().find(|r| r.count == 0.0) {
            let err = api::export_protocol(ProtocolExportOptions { rows: Some(vec![empty.index]), ..options(&bad, &id) }, |_| {})
                .await
                .unwrap_err();
            assert_eq!(err.code, PxErrorCode::NoData, "{err:?}");
        }
        assert!(!bad.exists());
        // A decoder that finds nothing: no data.
        let silent = api::add_decoder(DecoderSpec {
            id: "uart_c".into(),
            channels: BTreeMap::from([("rx".into(), 15)]),
            options: Some(BTreeMap::from([("baudrate".into(), 300.into())])),
            label: Some("Silent".into()),
            stack_on: None,
        })
        .await
        .expect("add a second uart_c");
        let states = api::wait_for_decoders(TIMEOUT).await.unwrap();
        let s = states.iter().find(|d| d.instance_id == silent).unwrap();
        if s.rows.iter().all(|r| r.count == 0.0) {
            let err = api::export_protocol(options(&bad, &silent), |_| {}).await.unwrap_err();
            assert_eq!(err.code, PxErrorCode::NoData, "{err:?}");
        } else {
            println!("the silent decoder found {:?}", s.rows);
        }
        api::remove_decoder(silent).await.unwrap();
        api::remove_decoder(id).await.unwrap();
        let _ = std::fs::remove_dir_all(scratch("x").parent().unwrap());
    });
}
