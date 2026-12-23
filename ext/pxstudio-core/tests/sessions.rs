//! Several sessions on the demo device and a saved file: a file opens in its
//! own tab, every tab keeps its own traces, decoders, trigger and data, a
//! capture in one tab leaves the others alone, closing activates a neighbour
//! and the last tab stays. One test, because the core is one per process.
use std::collections::BTreeMap;
use futures_executor::block_on;
use pxstudio_core::{
    api,
    core::EventKind,
    error::PxErrorCode,
    model::{DecoderSpec, LogicTrigger, TriggerMode},
};
const TIMEOUT: u64 = 90_000;

/// Removes the decoders the demo's pattern file loads, so the test sees only its own.
async fn clear_decoders() {
    for d in api::decoders().await.unwrap() {
        api::remove_decoder(d.instance_id).await.unwrap();
    }
}
fn scratch(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("pxstudio-core-sessions-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir.join(name)
}
fn drain(events: &mut futures_channel::mpsc::UnboundedReceiver<pxstudio_core::core::CoreEvent>) -> Vec<EventKind> {
    let mut kinds = Vec::new();
    while let Ok(e) = events.try_recv() {
        kinds.push(e.kind);
    }
    kinds
}
#[test]
fn tabs_keep_their_own_state() {
    block_on(async {
        // ---- one session at the start ----
        let list = api::sessions().await.unwrap();
        assert_eq!(list.len(), 1, "{list:?}");
        assert!(list[0].active && list[0].kind == "device" && !list[0].running && !list[0].have_data, "{list:?}");
        let first = list[0].id;
        let devices = api::devices().await.unwrap();
        let demo = devices.iter().find(|d| d.name == "Demo Device").expect("demo device");
        api::open_device(demo.id.clone()).await.expect("open the demo");
        api::set_demo_pattern("protocol".into()).await.expect("pattern");
        clear_decoders().await;

        // ---- a capture with a decoder, saved ----
        api::start_capture(false).await.expect("start");
        let captured = api::wait_for_capture(TIMEOUT).await.expect("capture ends");
        assert!(captured.have_data && captured.samples > 0.0, "{captured:?}");
        api::add_decoder(DecoderSpec {
            id: "uart_c".into(),
            channels: BTreeMap::from([("rx".into(), 5)]),
            ..Default::default()
        })
        .await
        .expect("add uart_c");
        api::wait_for_decoders(TIMEOUT).await.expect("decoding ends");
        let saved = scratch("tab.dsl");
        api::save(saved.to_string_lossy().into_owned(), |_| {}).await.expect("save");
        let n = api::trigger_state().await.unwrap().logic.simple.len();
        let trigger = LogicTrigger {
            enabled: true,
            position: 30,
            mode: TriggerMode::Simple,
            simple: format!("R{}", "X".repeat(n - 1)),
            ..api::trigger_state().await.unwrap().logic
        };
        api::set_logic_trigger(trigger.clone()).await.expect("trigger in the first tab");
        let traces_first = api::traces().await.unwrap();

        // ---- a failing file creates no tab ----
        let bad = api::create_session("/no/such/file.dsl".into()).await.unwrap_err();
        assert_eq!(bad.code, PxErrorCode::LoadFailed, "{bad:?}");
        let list = api::sessions().await.unwrap();
        assert_eq!(list.len(), 1, "{list:?}");
        assert_eq!(list[0].id, first);
        assert_eq!(api::trigger_state().await.unwrap().logic, trigger, "the first tab is as it was");
        assert_eq!(api::decoders().await.unwrap().len(), 1);

        // ---- the file opens in its own tab ----
        let mut events = pxstudio_core::core::subscribe();
        let (file_id, loaded) = api::create_session(saved.to_string_lossy().into_owned()).await.expect("file tab");
        assert_ne!(file_id, first);
        assert_eq!(loaded.len(), 1, "{loaded:?}");
        assert_eq!(loaded[0].resolved_id, "uart_c");
        let kinds = drain(&mut events);
        assert!(kinds.contains(&EventKind::SessionsChanged), "{kinds:?}");
        let list = api::sessions().await.unwrap();
        assert_eq!(list.len(), 2, "{list:?}");
        assert!(!list[0].active && list[1].active && list[1].id == file_id, "{list:?}");
        assert_eq!(list[1].kind, "file");
        assert_eq!(list[1].title, "tab.dsl");
        assert!(list[1].path.ends_with("tab.dsl"), "{list:?}");
        let file_status = api::wait_for_capture(TIMEOUT).await.expect("the file is read");
        assert!(file_status.have_data, "{file_status:?}");
        assert_eq!(file_status.samples, captured.samples);
        assert!(api::current_device().await.unwrap().unwrap().is_file);
        let states = api::wait_for_decoders(TIMEOUT).await.expect("the file's decoder runs");
        assert_eq!(states.len(), 1, "{states:?}");
        let file_traces = api::traces().await.unwrap();
        assert_eq!(file_traces.len(), traces_first.len());

        // ---- back to the first tab: its own device, decoder and trigger ----
        api::activate_session(first).await.expect("activate the first tab");
        let list = api::sessions().await.unwrap();
        assert!(list[0].active && !list[1].active, "{list:?}");
        let device = api::current_device().await.unwrap().unwrap();
        assert!(device.is_demo && !device.is_file, "{device:?}");
        assert_eq!(api::decoders().await.unwrap().len(), 1);
        assert_eq!(api::trigger_state().await.unwrap().logic, trigger);
        assert_eq!(api::traces().await.unwrap().len(), traces_first.len());
        assert!(api::capture_status().await.unwrap().have_data, "the first tab kept its data");

        // ---- a capture in the first tab does not touch the file's tab ----
        api::start_capture(false).await.expect("capture in the first tab");
        let again = api::wait_for_capture(TIMEOUT).await.expect("capture ends");
        assert!(again.have_data);
        api::activate_session(file_id).await.expect("activate the file tab");
        let file_again = api::capture_status().await.unwrap();
        assert_eq!(file_again.samples, captured.samples, "{file_again:?}");
        assert!(api::current_device().await.unwrap().unwrap().is_file);
        assert_eq!(api::decoders().await.unwrap().len(), 1);

        // ---- a new tab on the demo has the demo's decoders only ----
        let (third, _) = api::create_session(String::new()).await.expect("a demo tab");
        let list = api::sessions().await.unwrap();
        assert_eq!(list.len(), 3, "{list:?}");
        assert!(list[2].active && list[2].id == third && list[2].kind == "device", "{list:?}");
        assert!(!api::capture_status().await.unwrap().have_data);
        let demo_ids: Vec<String> = api::decoders().await.unwrap().into_iter().map(|d| d.decoder_id).collect();
        assert_eq!(demo_ids, ["i2c_c", "uart_c", "spi_c", "can_fd_c"], "the demo's pattern decoders");
        clear_decoders().await;
        assert!(!api::trigger_state().await.unwrap().logic.enabled);

        // ---- a capture running in a tab stops when another is activated ----
        api::start_capture(false).await.expect("capture in the third tab");
        api::activate_session(first).await.expect("switch while capturing");
        let list = api::sessions().await.unwrap();
        assert!(list.iter().all(|s| !s.running), "{list:?}");
        assert!(api::capture_status().await.unwrap().have_data);

        // ---- a file's tab closes, and the file opens again in a new one ----
        let (again_id, _) = api::create_session(saved.to_string_lossy().into_owned()).await.expect("the file again");
        api::wait_for_capture(TIMEOUT).await.expect("read");
        api::activate_session(first).await.expect("back to the first tab");
        api::close_session(again_id).await.expect("close the second file tab");
        let names: Vec<String> = api::devices().await.unwrap().into_iter().map(|d| d.name).collect();
        assert!(names.iter().any(|n| n == "Demo Device"), "{names:?}");
        let (reopened, _) = api::create_session(saved.to_string_lossy().into_owned()).await.expect("and again");
        api::wait_for_capture(TIMEOUT).await.expect("read");
        api::activate_session(first).await.expect("back to the first tab");
        api::close_session(reopened).await.expect("close it");

        // ---- close: the active tab hands over to its neighbour ----
        api::close_session(first).await.expect("close the first tab");
        let list = api::sessions().await.unwrap();
        assert_eq!(list.len(), 2, "{list:?}");
        assert!(list[0].active && list[0].id == file_id, "{list:?}");
        assert!(api::current_device().await.unwrap().unwrap().is_file);
        // Closing a tab in the background leaves the active one alone.
        api::close_session(third).await.expect("close a background tab");
        let list = api::sessions().await.unwrap();
        assert_eq!(list.len(), 1, "{list:?}");
        assert_eq!(list[0].id, file_id);
        // ---- the last tab stays; unknown ids are refused ----
        let last = api::close_session(file_id).await.unwrap_err();
        assert_eq!(last.code, PxErrorCode::InvalidRequest, "{last:?}");
        let unknown = api::activate_session(999).await.unwrap_err();
        assert_eq!(unknown.code, PxErrorCode::InvalidRequest, "{unknown:?}");
        let unknown = api::close_session(999).await.unwrap_err();
        assert_eq!(unknown.code, PxErrorCode::InvalidRequest, "{unknown:?}");
        assert_eq!(api::sessions().await.unwrap().len(), 1);
        assert_eq!(api::decoders().await.unwrap().len(), 1, "the file tab still has its decoder");
    });
}
