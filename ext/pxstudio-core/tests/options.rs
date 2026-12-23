//! Device options on the demo device: the list PXTOOL's demo driver gives
//! (Max Height, a choice), round trips, refusals, and a change while
//! capturing. The number and bool kinds have no demo option; their controls
//! are tested on a stand-in list (src/features/capture/Options.test.tsx).
//! One test, because the core is one per process.
use futures_executor::block_on;
use pxstudio_core::{
    api,
    error::PxErrorCode,
    model::{DeviceOption, DeviceOptionKind, DeviceOptionValue},
};

const TIMEOUT: u64 = 60_000;

async fn option(id: &str) -> DeviceOption {
    api::device_options().await.unwrap().into_iter().find(|o| o.id == id).unwrap_or_else(|| panic!("option {id}"))
}

fn bool_value(value: bool) -> DeviceOptionValue {
    DeviceOptionValue { bool_value: Some(value), ..Default::default() }
}

fn number(value: f64) -> DeviceOptionValue {
    DeviceOptionValue { number_value: Some(value), ..Default::default() }
}

fn choice(id: &str) -> DeviceOptionValue {
    DeviceOptionValue { choice_value: Some(id.to_string()), ..Default::default() }
}

#[test]
fn demo_device_options() {
    block_on(async {
        let devices = api::devices().await.unwrap();
        let demo = devices.iter().find(|d| d.name == "Demo Device").expect("demo device");
        api::open_device(demo.id.clone()).await.expect("open the demo");

        // ---- the list: the demo's SR_CONF_DEVICE_OPTIONS less the pattern ----
        let options = api::device_options().await.unwrap();
        println!("{options:?}");
        // The pattern has the Device panel's Select and is not listed.
        assert_eq!(options.iter().map(|o| o.id.as_str()).collect::<Vec<_>>(), ["max_height"], "{options:?}");
        let height = option("max_height").await;
        assert_eq!(height.kind, DeviceOptionKind::Choice);
        assert!(height.choices.len() >= 2, "{height:?}");
        let current = height.choice_value.clone().expect("a current choice");
        assert!(height.choices.iter().any(|c| c.id == current));
        assert!(height.bool_value.is_none() && height.number_value.is_none());
        assert!(height.min.is_none() && !height.locked);

        // ---- round trip ----
        let other = height.choices.iter().find(|c| c.id != current).unwrap().id.clone();
        api::set_device_option("max_height".into(), choice(&other)).await.expect("set max_height");
        assert_eq!(option("max_height").await.choice_value, Some(other.clone()));

        // ---- refusals leave the value alone ----
        let before = api::device_options().await.unwrap();
        let bad = [
            ("unknown id", api::set_device_option("nope".into(), number(1.0)).await),
            ("unknown choice", api::set_device_option("max_height".into(), choice("no such height")).await),
            ("a number for a choice", api::set_device_option("max_height".into(), number(1.0)).await),
            ("a bool for a choice", api::set_device_option("max_height".into(), bool_value(true)).await),
            ("no value", api::set_device_option("max_height".into(), DeviceOptionValue::default()).await),
            (
                "two values",
                api::set_device_option("max_height".into(), DeviceOptionValue { choice_value: Some(current.clone()), number_value: Some(1.0), ..Default::default() })
                    .await,
            ),
        ];
        for (what, result) in bad {
            let error = result.expect_err(what);
            assert_eq!(error.code, PxErrorCode::InvalidRequest, "{what}: {error:?}");
        }
        assert_eq!(api::device_options().await.unwrap(), before, "a refusal changed an option");

        // ---- a change while capturing is refused ----
        api::start_capture(false).await.expect("start");
        match api::set_device_option("max_height".into(), choice(&current)).await {
            Err(error) => assert_eq!(error.code, PxErrorCode::CaptureInProgress, "{error:?}"),
            // The demo finished before the call.
            Ok(()) => assert!(!api::capture_status().await.unwrap().state.is_running()),
        }
        api::wait_for_capture(TIMEOUT).await.expect("capture ends");
        api::set_device_option("max_height".into(), choice(&current)).await.expect("restore");
        assert_eq!(option("max_height").await.choice_value, Some(current));
    });
}
