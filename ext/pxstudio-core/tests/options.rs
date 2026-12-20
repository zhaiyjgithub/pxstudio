//! Device options on the demo device: the list's kinds, ranges and values,
//! round trips, refusals, and a change while capturing. One test, because
//! the core is one per process.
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

        // ---- the list: one of each kind ----
        let options = api::device_options().await.unwrap();
        println!("{options:?}");
        let height = option("max_height").await;
        assert_eq!(height.kind, DeviceOptionKind::Choice);
        assert!(height.choices.len() >= 2, "{height:?}");
        let current = height.choice_value.clone().expect("a current choice");
        assert!(height.choices.iter().any(|c| c.id == current));
        assert!(height.bool_value.is_none() && height.number_value.is_none());

        let vth = option("vth").await;
        assert_eq!(vth.kind, DeviceOptionKind::Number);
        assert_eq!((vth.min, vth.max, vth.step), (Some(0.0), Some(5.0), Some(0.1)));
        assert_eq!((vth.unit.as_str(), vth.decimals), ("V", 1));
        assert_eq!(vth.number_value, Some(1.0));
        assert!(vth.choice_value.is_none() && vth.choices.is_empty());

        let edge = option("clock_edge").await;
        assert_eq!(edge.kind, DeviceOptionKind::Bool);
        assert_eq!(edge.bool_value, Some(false));
        assert!(edge.min.is_none() && !edge.locked);

        // The pattern has the Device panel's Select and is not listed.
        assert!(options.iter().all(|o| o.id != "pattern_mode"), "{options:?}");

        // ---- round trips ----
        api::set_device_option("vth".into(), number(3.3)).await.expect("set vth");
        assert_eq!(option("vth").await.number_value, Some(3.3));
        api::set_device_option("clock_edge".into(), bool_value(true)).await.expect("set clock_edge");
        assert_eq!(option("clock_edge").await.bool_value, Some(true));
        let other = height.choices.iter().find(|c| c.id != current).unwrap().id.clone();
        api::set_device_option("max_height".into(), choice(&other)).await.expect("set max_height");
        assert_eq!(option("max_height").await.choice_value, Some(other));

        // ---- refusals leave the values alone ----
        let before = api::device_options().await.unwrap();
        let bad = [
            ("unknown id", api::set_device_option("nope".into(), number(1.0)).await),
            ("above the range", api::set_device_option("vth".into(), number(5.5)).await),
            ("below the range", api::set_device_option("vth".into(), number(-0.1)).await),
            ("not a number", api::set_device_option("vth".into(), number(f64::NAN)).await),
            ("unknown choice", api::set_device_option("max_height".into(), choice("no such height")).await),
            ("a number for a bool", api::set_device_option("clock_edge".into(), number(1.0)).await),
            ("a bool for a number", api::set_device_option("vth".into(), bool_value(true)).await),
            ("a choice for a bool", api::set_device_option("clock_edge".into(), choice("1")).await),
            ("no value", api::set_device_option("vth".into(), DeviceOptionValue::default()).await),
            (
                "two values",
                api::set_device_option("vth".into(), DeviceOptionValue { bool_value: Some(true), number_value: Some(1.0), ..Default::default() })
                    .await,
            ),
        ];
        for (what, result) in bad {
            let error = result.expect_err(what);
            assert_eq!(error.code, PxErrorCode::InvalidRequest, "{what}: {error:?}");
        }
        assert_eq!(api::device_options().await.unwrap(), before, "a refusal changed an option");

        // The ends of the range are accepted.
        api::set_device_option("vth".into(), number(0.0)).await.expect("0 V");
        api::set_device_option("vth".into(), number(5.0)).await.expect("5 V");
        assert_eq!(option("vth").await.number_value, Some(5.0));

        // ---- a change while capturing is refused ----
        api::start_capture(false).await.expect("start");
        match api::set_device_option("vth".into(), number(2.0)).await {
            Err(error) => assert_eq!(error.code, PxErrorCode::CaptureInProgress, "{error:?}"),
            // The demo finished before the call.
            Ok(()) => assert!(!api::capture_status().await.unwrap().state.is_running()),
        }
        api::wait_for_capture(TIMEOUT).await.expect("capture ends");
        api::set_device_option("vth".into(), number(1.0)).await.expect("after the capture");
        api::set_device_option("clock_edge".into(), bool_value(false)).await.expect("restore");
        assert_eq!(option("vth").await.number_value, Some(1.0));
        assert_eq!(option("clock_edge").await.bool_value, Some(false));
    });
}
