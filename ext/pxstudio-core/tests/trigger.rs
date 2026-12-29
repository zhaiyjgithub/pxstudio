//! The trigger on the demo device: the simple logic trigger and the
//! oscilloscope settings round-trip, bad input is refused without changing
//! what was set, and a capture with a trigger reports it. PXTOOL's demo does
//! not list SR_CONF_HAVE_ADVANCED_TRIGGER, so advanced and serial triggers
//! are refused here (configNotSupported); their ds_trigger_* paths are
//! checked on hardware (docs/hardware-verification.md). One test, because
//! the core is one per process.
use futures_executor::block_on;
use pxstudio_core::{
    api,
    core::EventKind,
    error::PxErrorCode,
    model::{
        CaptureState, DsoTrigger, DsoTriggerSlope, DsoTriggerSource, LogicTrigger, TriggerLogic,
        TriggerMode, TriggerPhase, TriggerStage, WorkMode,
    },
};

const TIMEOUT: u64 = 60_000;

/// The bytes of entry `name` of the zip at `path` (a .dsl).
fn read_entry(path: &std::path::Path, name: &str) -> Vec<u8> {
    use std::io::Read;
    let mut archive = zip::ZipArchive::new(std::fs::File::open(path).unwrap()).unwrap();
    let mut bytes = Vec::new();
    archive.by_name(name).unwrap().read_to_end(&mut bytes).unwrap();
    bytes
}

/// Rewrites the zip at `path` with entry `name` removed, or replaced by `bytes`;
/// every other entry is copied as it is.
fn rewrite_entry(path: &std::path::Path, name: &str, bytes: Option<&[u8]>) {
    use std::io::Write;
    let source = std::fs::read(path).unwrap();
    let mut archive = zip::ZipArchive::new(std::io::Cursor::new(source)).unwrap();
    let mut out = zip::ZipWriter::new(std::fs::File::create(path).unwrap());
    for i in 0..archive.len() {
        let entry = archive.by_index_raw(i).unwrap();
        if entry.name() != name {
            out.raw_copy_file(entry).unwrap();
        }
    }
    if let Some(bytes) = bytes {
        let options = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Deflated);
        out.start_file(name, options).unwrap();
        out.write_all(bytes).unwrap();
    }
    out.finish().unwrap();
}

unsafe extern "C" {
    fn ds_trigger_get_en() -> u16;
}

fn pattern(symbols: &[(usize, char)], channels: usize) -> String {
    let mut p = vec!['X'; channels];
    for (channel, symbol) in symbols {
        p[*channel] = *symbol;
    }
    p.into_iter().collect()
}

#[test]
fn demo_trigger_configuration_and_status() {
    block_on(async {
        let devices = api::devices().await.unwrap();
        let demo = devices.iter().find(|d| d.name == "Demo Device").expect("demo device");
        api::open_device(demo.id.clone()).await.expect("open the demo");

        // ---- capabilities ----
        let state = api::trigger_state().await.unwrap();
        let caps = &state.capabilities;
        println!("{caps:?}");
        assert!(caps.present && caps.editable && caps.logic && !caps.dso);
        // PXTOOL's demo has no advanced trigger (its option list lacks the key).
        assert!(!caps.advanced && !caps.stream);
        assert_eq!((caps.channels, caps.max_stages, caps.min_position), (16, 16, 1));
        assert!(caps.max_position >= 1 && caps.max_position <= 90);
        let n = caps.channels as usize;
        assert!(!state.logic.enabled);
        assert_eq!(state.logic.mode, TriggerMode::Simple);

        // ---- simple ----
        let simple = LogicTrigger {
            enabled: true,
            position: 30,
            mode: TriggerMode::Simple,
            simple: pattern(&[(0, 'R'), (3, '1')], n),
            stages: state.logic.stages.clone(),
            serial: state.logic.serial.clone(),
        };
        let mut events = pxstudio_core::core::subscribe();
        api::set_logic_trigger(simple.clone()).await.expect("simple trigger");
        assert_eq!(api::trigger_state().await.unwrap().logic, simple);
        // Every surface hears it (each JS realm has its own signals).
        let mut kinds = Vec::new();
        while let Ok(e) = events.try_recv() {
            kinds.push(e.kind);
        }
        assert!(kinds.contains(&EventKind::TriggerChanged), "{kinds:?}");

        // ---- advanced ----
        let stage = |symbols: &[(usize, char)], count| TriggerStage {
            value0: pattern(symbols, n),
            value1: pattern(&[], n),
            inv0: false,
            inv1: true,
            logic: TriggerLogic::Or,
            contiguous: true,
            count,
        };
        let advanced = LogicTrigger {
            mode: TriggerMode::Advanced,
            position: 10,
            stages: vec![stage(&[(1, 'F')], 1), stage(&[(2, '0'), (5, 'C')], 4)],
            ..simple.clone()
        };
        let error = api::set_logic_trigger(advanced.clone()).await.unwrap_err();
        assert_eq!(error.code, PxErrorCode::ConfigNotSupported, "{error:?}");
        assert_eq!(api::trigger_state().await.unwrap().logic, simple, "a refused advanced trigger changed it");

        // ---- serial ----
        let mut serial = advanced.clone();
        serial.mode = TriggerMode::Serial;
        serial.serial.start = pattern(&[(0, 'F')], n);
        serial.serial.stop = pattern(&[(0, 'R')], n);
        serial.serial.clock = pattern(&[(1, 'R')], n);
        serial.serial.data_channel = 2;
        serial.serial.data = pattern(&[(2, '1')], n);
        serial.serial.bits = 8;
        let error = api::set_logic_trigger(serial.clone()).await.unwrap_err();
        assert_eq!(error.code, PxErrorCode::ConfigNotSupported, "{error:?}");
        assert_eq!(api::trigger_state().await.unwrap().logic, simple, "a refused serial trigger changed it");

        // ---- refused input leaves the trigger as it was ----
        let refuse = |mut t: LogicTrigger, change: &dyn Fn(&mut LogicTrigger)| {
            change(&mut t);
            t
        };
        let bad: Vec<(&str, LogicTrigger, PxErrorCode)> = vec![
            ("symbol", refuse(simple.clone(), &|t| t.simple = "Z".repeat(n)), PxErrorCode::InvalidRequest),
            ("position 0", refuse(simple.clone(), &|t| t.position = 0), PxErrorCode::InvalidRequest),
            ("position 100", refuse(simple.clone(), &|t| t.position = 100), PxErrorCode::InvalidRequest),
            ("advanced stages", refuse(advanced.clone(), &|t| t.stages.clear()), PxErrorCode::ConfigNotSupported),
            ("serial channel", refuse(serial.clone(), &|t| t.serial.data_channel = 16), PxErrorCode::ConfigNotSupported),
        ];
        for (what, trigger, code) in bad {
            let error = api::set_logic_trigger(trigger).await.unwrap_err();
            assert_eq!(error.code, code, "{what}: {error:?}");
            assert_eq!(api::trigger_state().await.unwrap().logic, simple, "{what} changed the trigger");
        }

        // ---- a capture with a trigger; the trigger cannot change meanwhile ----
        api::start_capture(false).await.expect("start");
        let status = api::capture_status().await.unwrap();
        if status.state.is_running() {
            let phase = status.trigger_phase;
            assert!(matches!(phase, TriggerPhase::Waiting | TriggerPhase::Triggered), "{phase:?}");
        }
        let error = api::set_logic_trigger(advanced.clone()).await.unwrap_err();
        assert_eq!(error.code, PxErrorCode::CaptureInProgress);
        let status = api::wait_for_capture(TIMEOUT).await.expect("capture ends");
        assert_eq!(status.state, CaptureState::Stopped, "{status:?}");
        assert_eq!(status.trigger_phase, TriggerPhase::None);
        println!("with a trigger: triggered {} samples {}", status.triggered, status.samples);

        // ---- an instant capture runs without the trigger, the next one with it ----
        assert_eq!(unsafe { ds_trigger_get_en() }, 1, "armed");
        api::start_capture(true).await.expect("instant start");
        assert_eq!(unsafe { ds_trigger_get_en() }, 0, "an instant capture ignores the trigger");
        api::wait_for_capture(TIMEOUT).await.expect("instant capture ends");
        assert_eq!(api::trigger_state().await.unwrap().logic, simple, "the stored trigger is kept");
        api::start_capture(false).await.expect("start again");
        assert_eq!(unsafe { ds_trigger_get_en() }, 1, "the trigger is back");
        api::wait_for_capture(TIMEOUT).await.expect("capture ends");
        // ---- oscilloscope ----
        api::set_work_mode(WorkMode::Dso).await.expect("dso mode");
        let state = api::trigger_state().await.unwrap();
        println!("{:?} {:?}", state.capabilities, state.dso);
        assert!(state.capabilities.dso && !state.capabilities.logic);
        // What it reports is what it takes back (the demo starts at position 0).
        assert!((1..=99).contains(&state.dso.position), "{:?}", state.dso);
        api::set_dso_trigger(state.dso.clone()).await.expect("the reported trigger is valid");
        let error = api::set_logic_trigger(simple.clone()).await.unwrap_err();
        assert_eq!(error.code, PxErrorCode::InvalidState);
        let dso = DsoTrigger {
            position: 40,
            source: DsoTriggerSource::Ch0,
            slope: DsoTriggerSlope::Falling,
            ..state.dso.clone()
        };
        api::set_dso_trigger(dso.clone()).await.expect("dso trigger");
        assert_eq!(api::trigger_state().await.unwrap().dso, dso);
        for (what, trigger) in [
            ("position 0", DsoTrigger { position: 0, ..dso.clone() }),
            ("position 100", DsoTrigger { position: 100, ..dso.clone() }),
            ("margin 16", DsoTrigger { margin: 16, ..dso.clone() }),
            ("channel 2", DsoTrigger { channel: 2, ..dso.clone() }),
            ("holdoff", DsoTrigger { holdoff_ns: 11.0e9, ..dso.clone() }),
            ("holdoff NaN", DsoTrigger { holdoff_ns: f64::NAN, ..dso.clone() }),
        ] {
            assert!(api::set_dso_trigger(trigger).await.is_err(), "{what}");
            assert_eq!(api::trigger_state().await.unwrap().dso, dso, "{what} changed the trigger");
        }
        api::start_capture(false).await.expect("dso capture");
        let phase = api::capture_status().await.unwrap().trigger_phase;
        assert!(matches!(phase, TriggerPhase::Waiting | TriggerPhase::Triggered), "{phase:?}");
        // The scope's trigger changes while it runs, as in PXTOOL.
        let live = DsoTrigger { position: 60, ..dso.clone() };
        api::set_dso_trigger(live.clone()).await.expect("dso trigger while running");
        assert_eq!(api::trigger_state().await.unwrap().dso, live);
        // A stop right after a DSO start can leave the demo's collect thread
        // running (a core race, see src/features/trigger/NOTES.md): stop once
        // the first frame has arrived.
        for _ in 0..100 {
            if api::capture_status().await.unwrap().have_data {
                break;
            }
            pxstudio_core::core::delay(100).await;
        }
        api::stop_capture().await.expect("stop");
        api::wait_for_capture(TIMEOUT).await.expect("dso capture ends");

        // The logic trigger comes back with the mode.
        api::set_work_mode(WorkMode::Logic).await.expect("logic mode");
        assert_eq!(api::trigger_state().await.unwrap().logic, simple);

        // ---- the trigger is saved with the file and shown when it is opened ----
        let dir = std::env::temp_dir().join(format!("pxstudio-core-trigger-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let save_open = |name: &str| {
            let path = dir.join(name).to_string_lossy().into_owned();
            let saved = path.clone();
            async move {
                api::save(saved, |_| {}).await.expect("save");
                path
            }
        };
        api::start_capture(true).await.expect("instant capture");
        api::wait_for_capture(TIMEOUT).await.expect("capture ends");
        let path = save_open("simple.dsl").await;
        api::open_file(path.clone()).await.expect("open the saved file");
        let state = api::trigger_state().await.unwrap();
        assert!(!state.capabilities.editable);
        assert_eq!(state.logic, simple, "the simple trigger comes back");
        // Nothing is armed for a file, and it cannot be changed.
        api::wait_for_capture(TIMEOUT).await.expect("the file is read");
        let error = api::set_logic_trigger(advanced.clone()).await.unwrap_err();
        assert_eq!(error.code, PxErrorCode::InvalidState);

        // The same file without the key (an older .dsl) shows the defaults.
        let old = dir.join("old.dsl");
        std::fs::copy(&path, &old).unwrap();
        rewrite_entry(&old, "session", None);
        api::open_file(old.to_string_lossy().into_owned()).await.expect("a file without a trigger opens");
        api::wait_for_capture(TIMEOUT).await.expect("the file is read");
        let state = api::trigger_state().await.unwrap();
        assert_eq!(state.logic.position, 1, "{:?}", state.logic);
        assert!(!state.logic.enabled && state.logic.mode == TriggerMode::Simple);
        assert!(state.logic.simple.chars().all(|c| c == 'X'));

        // Opening the demo device afterwards drops what the file showed.
        api::open_file(path.clone()).await.expect("reopen");
        api::wait_for_capture(TIMEOUT).await.expect("the file is read");
        assert_eq!(api::trigger_state().await.unwrap().logic, simple);
        let devices = api::devices().await.unwrap();
        let demo = devices.iter().find(|d| d.name == "Demo Device").expect("demo device");
        api::open_device(demo.id.clone()).await.expect("open the demo again");
        let state = api::trigger_state().await.unwrap();
        assert!(state.capabilities.editable);
        assert_eq!(state.logic.position, 1, "{:?}", state.logic);
        assert!(!state.logic.enabled && state.logic.simple.chars().all(|c| c == 'X'));

        // An advanced trigger of two stages is read back from a file too. The demo cannot
        // set one, so the saved file's trigger entry is rewritten as a device with it saves it.
        let advanced_file = dir.join("advanced.dsl");
        std::fs::copy(&path, &advanced_file).unwrap();
        let mut session: serde_json::Value =
            serde_json::from_slice(&read_entry(&advanced_file, "session")).expect("the session entry");
        let stages: Vec<serde_json::Value> = advanced
            .stages
            .iter()
            .map(|s| {
                serde_json::json!({
                    "value0": s.value0, "value1": s.value1, "inv0": s.inv0, "inv1": s.inv1,
                    "logic": if s.logic == TriggerLogic::Or { 0 } else { 1 },
                    "contiguous": s.contiguous, "count": s.count,
                })
            })
            .collect();
        let logic = &mut session["pxstudioTrigger"]["logic"];
        assert!(logic.is_object(), "{session}");
        logic["mode"] = 1.into();
        logic["position"] = advanced.position.into();
        logic["enabled"] = advanced.enabled.into();
        logic["stages"] = stages.into();
        rewrite_entry(&advanced_file, "session", Some(&serde_json::to_vec(&session).unwrap()));
        api::open_file(advanced_file.to_string_lossy().into_owned()).await.expect("open the advanced file");
        api::wait_for_capture(TIMEOUT).await.expect("the file is read");
        let state = api::trigger_state().await.unwrap();
        assert!(!state.capabilities.editable);
        assert_eq!(state.logic, advanced);
        api::open_device(demo.id.clone()).await.expect("back to the demo");
        assert_eq!(api::trigger_state().await.unwrap().logic.stages.len(), 1);
    });
}
