//! Export options on the demo's captured data: a sample range, a channel
//! subset, original or compressed rows, a format's own options, and cancel.
//! One test, because the core is one per process.
use futures_executor::block_on;
use pxstudio_core::{
    api,
    error::PxErrorCode,
    model::{ExportOptionKind, ExportOptionValue, ExportOptions},
};
const TIMEOUT: u64 = 60_000;
fn scratch(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("pxstudio-core-export-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir.join(name)
}
/// The header's column names, the data rows and the first row's time.
struct Csv {
    columns: usize,
    rows: usize,
    first_time: f64,
}
fn read_csv(path: &std::path::Path) -> Csv {
    let text = std::fs::read_to_string(path).expect("the export file");
    let mut lines = text.lines().filter(|l| !l.trim().is_empty() && !l.starts_with(';'));
    let header = lines.next().expect("a header");
    let first = lines.clone().next().map(|l| l.split(',').next().unwrap().trim().parse::<f64>().unwrap());
    Csv { columns: header.split(',').count(), rows: lines.count(), first_time: first.unwrap_or(-1.0) }
}
fn options(path: &std::path::Path, format: &str) -> ExportOptions {
    ExportOptions { path: path.to_string_lossy().into_owned(), format: Some(format.into()), ..Default::default() }
}
async fn csv(name: &str, tweak: impl FnOnce(&mut ExportOptions)) -> Result<Csv, pxstudio_core::error::PxError> {
    let path = scratch(name);
    let _ = std::fs::remove_file(&path);
    let mut o = options(&path, "csv");
    tweak(&mut o);
    api::export(o, |_| {}).await?;
    Ok(read_csv(&path))
}
#[test]
fn demo_export_options() {
    block_on(async {
        let devices = api::devices().await.unwrap();
        let demo = devices.iter().find(|d| d.name == "Demo Device").expect("demo device");
        api::open_device(demo.id.clone()).await.expect("open the demo");
        api::set_demo_pattern("protocol".into()).await.expect("pattern");
        api::start_capture(false).await.expect("start");
        let status = api::wait_for_capture(TIMEOUT).await.expect("capture ends");
        assert!(status.have_data);
        let rate = api::sample_config().await.unwrap().sample_rate;
        let samples = status.samples as usize;
        let channels = api::traces().await.unwrap().iter().filter(|t| t.enabled).count();
        // ---- the formats list their own options ----
        let formats = api::export_formats().await.unwrap();
        let ascii = formats.iter().find(|f| f.id == "ascii").expect("ascii format");
        let width = ascii.options.iter().find(|o| o.id == "width").expect("ascii width");
        assert_eq!(width.kind, ExportOptionKind::Number, "{width:?}");
        assert!(width.number_default.is_some());
        assert!(ascii.options.iter().any(|o| o.id == "charset" && o.kind == ExportOptionKind::Text));
        assert!(formats.iter().find(|f| f.id == "csv").unwrap().options.is_empty());
        // ---- the default export is every sample ----
        let all = csv("all.csv", |o| o.original = Some(true)).await.expect("export");
        assert_eq!(all.columns, 1 + channels, "time and every channel");
        assert_eq!(all.rows, samples);
        csv("default.csv", |_| {}).await.expect("a default export");
        // ---- a range: exactly those samples, the first at its own time ----
        let ranged = csv("range.csv", |o| {
            o.original = Some(true);
            o.start_sample = Some(1000.0);
            o.end_sample = Some(3000.0);
        })
        .await
        .expect("a range");
        assert_eq!(ranged.rows, 2000);
        assert!((ranged.first_time - 1000.0 / rate).abs() < 0.5 / rate, "{} vs {}", ranged.first_time, 1000.0 / rate);
        // The two cursors may come in either order.
        let reversed = csv("reversed.csv", |o| {
            o.original = Some(true);
            o.start_sample = Some(3000.0);
            o.end_sample = Some(1000.0);
        })
        .await
        .expect("a reversed range");
        assert_eq!(reversed.rows, 2000);
        // From a sample to the end, and from the start to a sample.
        let tail = csv("tail.csv", |o| {
            o.original = Some(true);
            o.start_sample = Some((samples - 100) as f64);
        })
        .await
        .expect("to the end");
        assert_eq!(tail.rows, 100);
        let head = csv("head.csv", |o| {
            o.original = Some(true);
            o.end_sample = Some(50.0);
        })
        .await
        .expect("from the start");
        assert_eq!(head.rows, 50);
        // ---- bad ranges start nothing ----
        for (a, b, what) in [
            (Some(500.0), Some(500.0), "equal ends"),
            (Some(samples as f64 + 10.0), None, "past the data"),
            (Some(-5.0), Some(10.0), "negative"),
            (Some(f64::NAN), Some(10.0), "NaN"),
            (None, Some(0.0), "to sample 0"),
        ] {
            let path = scratch("bad.csv");
            let _ = std::fs::remove_file(&path);
            let mut o = options(&path, "csv");
            o.start_sample = a;
            o.end_sample = b;
            let err = api::export(o, |_| {}).await.unwrap_err();
            assert_eq!(err.code, PxErrorCode::InvalidRequest, "{what}: {err:?}");
            assert!(!path.exists(), "{what}: a file was written");
        }
        // ---- a channel subset: exactly those columns ----
        let two = csv("two.csv", |o| {
            o.original = Some(true);
            o.channels = Some(vec![0, 2]);
        })
        .await
        .expect("a subset");
        assert_eq!(two.columns, 3, "time and two channels");
        assert_eq!(two.rows, samples);
        let both = csv("subset-range.csv", |o| {
            o.original = Some(true);
            o.channels = Some(vec![1]);
            o.start_sample = Some(10.0);
            o.end_sample = Some(110.0);
        })
        .await
        .expect("a subset and a range");
        assert_eq!((both.columns, both.rows), (2, 100));
        for bad in [vec![], vec![99], vec![-1]] {
            let err = csv("bad.csv", |o| o.channels = Some(bad.clone())).await.err().expect("refused");
            assert_eq!(err.code, PxErrorCode::InvalidRequest, "{bad:?}: {err:?}");
        }
        // ---- original writes every sample, compressed only the changes ----
        let compressed = csv("compressed.csv", |o| o.original = Some(false)).await.expect("compressed");
        assert!(compressed.rows > 0 && compressed.rows < all.rows, "{} vs {}", compressed.rows, all.rows);
        // ---- a format's own options ----
        let path = scratch("a.txt");
        let _ = std::fs::remove_file(&path);
        let mut o = options(&path, "ascii");
        o.options = Some(vec![ExportOptionValue { id: "width".into(), number_value: Some(20.0), ..Default::default() }]);
        api::export(o, |_| {}).await.expect("ascii with a width");
        let narrow = std::fs::read_to_string(&path).unwrap();
        let _ = std::fs::remove_file(&path);
        api::export(options(&path, "ascii"), |_| {}).await.expect("ascii");
        let normal = std::fs::read_to_string(&path).unwrap();
        assert!(narrow.lines().count() > normal.lines().count(), "a narrower line wraps more");
        let bad_options = [
            ("nosuch", ExportOptionValue { id: "nosuch".into(), number_value: Some(1.0), ..Default::default() }),
            ("wrong type", ExportOptionValue { id: "width".into(), text_value: Some("x".into()), ..Default::default() }),
            ("fraction", ExportOptionValue { id: "width".into(), number_value: Some(1.5), ..Default::default() }),
            ("no value", ExportOptionValue { id: "width".into(), ..Default::default() }),
            ("two values", ExportOptionValue { id: "width".into(), number_value: Some(1.0), bool_value: Some(true), ..Default::default() }),
        ];
        for (what, value) in bad_options {
            let mut o = options(&path, "ascii");
            o.options = Some(vec![value]);
            let err = api::export(o, |_| {}).await.unwrap_err();
            assert_eq!(err.code, PxErrorCode::InvalidRequest, "{what}: {err:?}");
        }
        // The core's own csv option is not the user's.
        let mut o = options(&scratch("type.csv"), "csv");
        o.options = Some(vec![ExportOptionValue { id: "type".into(), number_value: Some(0.0), ..Default::default() }]);
        assert_eq!(api::export(o, |_| {}).await.unwrap_err().code, PxErrorCode::InvalidRequest);
        // ---- cancel ----
        api::cancel_store().await.expect("cancel with nothing running is fine");
        let path = scratch("cancel.csv");
        let _ = std::fs::remove_file(&path);
        let o = options(&path, "csv");
        let cancel = async {
            core_delay(150).await;
            api::cancel_store().await
        };
        let (result, cancelled) = futures_util::future::join(api::export(o.clone(), |_| {}), cancel).await;
        cancelled.expect("cancel");
        println!("cancel outcome: {:?}", result.as_ref().map_err(|e| e.code));
        match result {
            Err(e) => {
                assert_eq!(e.code, PxErrorCode::Cancelled, "{e:?}");
                assert!(!path.exists(), "a cancelled export left its file");
            }
            // The export finished before the cancel got in: a whole file.
            Ok(()) => assert_eq!(read_csv(&path).rows > 0, true),
        }
        // The next export works.
        csv("after-cancel.csv", |_| {}).await.expect("an export after a cancel");
        let _ = std::fs::remove_dir_all(scratch("x").parent().unwrap());
    });
}
async fn core_delay(ms: u64) {
    pxstudio_core::core::delay(ms).await
}
