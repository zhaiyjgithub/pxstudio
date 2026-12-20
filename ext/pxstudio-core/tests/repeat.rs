//! The repeat interval: the demo's is fixed at 0.1 s once Repeat is chosen
//! (PXTOOL), and out-of-range values are refused.
//! One test, because the core is one per process.
use futures_executor::block_on;
use pxstudio_core::{api, error::PxErrorCode, model::CollectMode};
#[test]
fn demo_repeat_interval() {
    block_on(async {
        let devices = api::devices().await.unwrap();
        let demo = devices.iter().find(|d| d.name == "Demo Device").expect("demo device");
        api::open_device(demo.id.clone()).await.expect("open the demo");
        let cfg = api::sample_config().await.unwrap();
        assert_eq!(cfg.collect_mode, CollectMode::Single);
        assert!(cfg.repeat_fixed, "the demo's interval is fixed: {cfg:?}");
        let result = async {
            api::set_collect_mode(CollectMode::Repeat).await.expect("repeat");
            let cfg = api::sample_config().await.unwrap();
            assert_eq!(cfg.collect_mode, CollectMode::Repeat);
            assert!((cfg.repeat_interval - 0.1).abs() < 1e-9, "{cfg:?}");
            for bad in [0.0, 11.0, f64::NAN, f64::INFINITY, 0.05] {
                let error = api::set_repeat_interval(bad).await.unwrap_err();
                assert_eq!(error.code, PxErrorCode::InvalidRequest, "{bad}");
            }
            api::set_repeat_interval(2.34).await.expect("a valid interval");
            let cfg = api::sample_config().await.unwrap();
            assert!((cfg.repeat_interval - 2.3).abs() < 1e-9, "{cfg:?}");
        }
        .await;
        api::set_collect_mode(CollectMode::Single).await.expect("restore single");
        result
    });
}
