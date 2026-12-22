//! The core's log options on a real file in a temp folder: the defaults, the
//! refusal of a bad level, writing, the level, appending against starting
//! empty, clearing while written and while not, and opening a missing file.
//! One test, because the core is one per process.
use futures_executor::block_on;
use pxstudio_core::{
    api,
    error::PxErrorCode,
    model::LogSettings,
};

fn settings(level: i32, save_to_file: bool, append: bool) -> LogSettings {
    LogSettings { level, save_to_file, append }
}

/// How many "Set log level" lines the file has.
fn level_lines(path: &str) -> Vec<String> {
    std::fs::read_to_string(path)
        .unwrap_or_default()
        .lines()
        .filter(|l| l.contains("Set log level"))
        .map(str::to_string)
        .collect()
}

#[test]
fn log_file_options() {
    let dir = std::env::temp_dir().join(format!("pxstudio-core-log-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let file = dir.join("PXStudio.log");
    let path = file.to_string_lossy().into_owned();
    // The core reads this when it starts, so before the first call.
    unsafe { std::env::set_var("PXSTUDIO_LOG_FILE", &path) };
    block_on(async {
        // ---- the defaults: info, no file ----
        let o = api::log_options().await.unwrap();
        assert_eq!(o.level, 3);
        assert!(!o.save_to_file && !o.append);
        assert_eq!(o.path, path);
        assert!(!o.file_exists);
        assert_eq!(o.file_size, 0.0);
        // Opening needs a file.
        let err = api::open_log_file().await.unwrap_err();
        assert_eq!(err.code, PxErrorCode::InvalidState);
        // ---- bad levels are refused and change nothing ----
        for level in [-1, 6, 100] {
            let err = api::set_log_options(settings(level, true, false)).await.unwrap_err();
            assert_eq!(err.code, PxErrorCode::InvalidRequest, "level {level}");
        }
        let o = api::log_options().await.unwrap();
        assert_eq!(o.level, 3);
        assert!(!o.save_to_file && !file.exists());
        // ---- on: the file exists and takes what is logged at the level ----
        api::set_log_options(settings(3, true, false)).await.unwrap();
        let o = api::log_options().await.unwrap();
        assert!(o.save_to_file && !o.append && o.file_exists);
        api::set_log_options(settings(4, true, false)).await.unwrap();
        assert_eq!(api::log_options().await.unwrap().level, 4);
        let lines = level_lines(&path);
        assert_eq!(lines.len(), 1, "{lines:?}");
        assert!(lines[0].ends_with("Set log level: 4"), "{lines:?}");
        assert!(api::log_options().await.unwrap().file_size > 0.0);
        // At level 0 the core logs nothing, not even the change; 5 logs again.
        api::set_log_options(settings(0, true, false)).await.unwrap();
        assert_eq!(level_lines(&path).len(), 1);
        api::set_log_options(settings(5, true, false)).await.unwrap();
        assert_eq!(level_lines(&path).len(), 2);
        // ---- clear while written: the file stays, empty, and goes on ----
        api::clear_log_file().await.unwrap();
        let o = api::log_options().await.unwrap();
        assert!(o.file_exists && o.save_to_file);
        assert_eq!(o.file_size, 0.0);
        api::set_log_options(settings(3, true, false)).await.unwrap();
        let lines = level_lines(&path);
        assert_eq!(lines.len(), 1, "{lines:?}");
        assert!(lines[0].ends_with("Set log level: 3"), "{lines:?}");
        // ---- off: the file stays and nothing is added ----
        api::set_log_options(settings(3, false, false)).await.unwrap();
        let o = api::log_options().await.unwrap();
        assert!(!o.save_to_file && o.file_exists);
        let kept = std::fs::read_to_string(&path).unwrap();
        api::set_log_options(settings(4, false, false)).await.unwrap();
        assert_eq!(std::fs::read_to_string(&path).unwrap(), kept);
        // ---- on again with append keeps the old lines; without it starts empty ----
        let before = level_lines(&path).len();
        api::set_log_options(settings(4, true, true)).await.unwrap();
        assert!(api::log_options().await.unwrap().append);
        api::set_log_options(settings(5, true, true)).await.unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.starts_with(&kept), "{text:?}");
        assert_eq!(level_lines(&path).len(), before + 1);
        api::set_log_options(settings(5, false, false)).await.unwrap();
        api::set_log_options(settings(5, true, false)).await.unwrap();
        assert_eq!(std::fs::metadata(&path).unwrap().len(), 0);
        api::set_log_options(settings(3, false, false)).await.unwrap();
        // ---- clear while not written deletes the file ----
        api::clear_log_file().await.unwrap();
        let o = api::log_options().await.unwrap();
        assert!(!o.file_exists && !file.exists());
        assert_eq!(api::open_log_file().await.unwrap_err().code, PxErrorCode::InvalidState);
    });
    let _ = std::fs::remove_dir_all(&dir);
}
