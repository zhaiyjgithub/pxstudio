//! Y (voltage) cursors on the demo oscilloscope: the state in `ViewState` and
//! the renderer's view, the pointer's pick-up and 1:1 drag, and the clearing on
//! a mode change. One test, because the core is one per process.

use futures_executor::block_on;
use pxstudio_core::{
    api,
    error::PxErrorCode,
    model::{WorkMode, YLane},
    render, viewport,
};

async fn wait_view(done: impl Fn(&render::RenderView) -> bool) -> render::RenderView {
    for _ in 0..500 {
        if let Some(v) = render::view()
            && done(&v)
        {
            return v;
        }
        pxstudio_core::core::delay(10).await;
    }
    panic!("the view never got there: {:?}", render::view());
}

#[test]
fn y_cursors_live_in_rust_and_follow_the_pointer() {
    block_on(async {
        let devices = api::devices().await.unwrap();
        let demo = devices.iter().find(|d| d.name == "Demo Device").expect("demo device");
        api::open_device(demo.id.clone()).await.expect("open the demo");
        api::set_view_width(1000).await.unwrap();

        // ---- logic channels take none ----
        let e = api::add_y_cursor(0, 0.5).await.unwrap_err();
        assert_eq!(e.code, PxErrorCode::InvalidRequest, "{e:?}");
        assert!(api::view_state().await.unwrap().y_cursors.is_empty());

        // ---- add, move, remove ----
        api::set_work_mode(WorkMode::Dso).await.expect("dso mode");
        // The mode change's messages may still be on their way.
        pxstudio_core::core::delay(300).await;
        assert_eq!(api::add_y_cursor(0, f64::NAN).await.unwrap_err().code, PxErrorCode::InvalidRequest);
        assert_eq!(api::add_y_cursor(99, 0.5).await.unwrap_err().code, PxErrorCode::InvalidRequest);
        let a = api::add_y_cursor(0, 0.5).await.unwrap();
        let b = api::add_y_cursor(0, -0.5).await.unwrap();
        assert_ne!(a, b);
        let state = api::view_state().await.unwrap();
        assert_eq!(
            state.y_cursors.iter().map(|c| (c.key, c.channel, c.volts)).collect::<Vec<_>>(),
            vec![(a as f64, 0, 0.5), (b as f64, 0, -0.5)]
        );
        // The renderer reads the same cursors.
        let seen = wait_view(|v| v.y_cursors.len() == 2).await;
        assert_eq!(seen.y_cursors, vec![(a, 0, 0.5), (b, 0, -0.5)]);
        let moved = api::move_y_cursor(a, 1.25).await.unwrap();
        assert_eq!(moved.y_cursors[0].volts, 1.25);
        assert_eq!(api::move_y_cursor(b + 99, 1.0).await.unwrap_err().code, PxErrorCode::InvalidRequest);
        assert_eq!(api::move_y_cursor(a, f64::INFINITY).await.unwrap_err().code, PxErrorCode::InvalidRequest);
        assert_eq!(api::remove_y_cursor(b).await.unwrap().y_cursors.len(), 1);
        assert_eq!(api::remove_y_cursor(b).await.unwrap_err().code, PxErrorCode::InvalidRequest);
        let removed = api::clear_y_cursors().await.unwrap();
        assert!(removed.y_cursors.is_empty());
        wait_view(|v| v.y_cursors.is_empty()).await;

        // ---- the pointer picks one up and drags it 1:1 ----
        let lane = YLane { channel: 0, top: 24.0, height: 100.0, min: -2.5, max: 2.5 };
        let lanes = [lane];
        let key = api::add_y_cursor(0, 1.0).await.unwrap();
        let row = lane.y_of(1.0);
        let hit = viewport::hit_test_at(&render::view().unwrap(), 300.0, Some(row + 2.0), &lanes);
        assert_eq!(hit.y_cursor.map(|c| c.0), Some(key));
        assert_eq!(hit.lane.map(|l| l.0.channel), Some(0));
        let target = viewport::drag_start_at(300.0, Some(row + 2.0), &lanes).unwrap();
        assert!(matches!(target, viewport::DragTarget::YCursor { key: k, .. } if k == key), "{target:?}");
        viewport::drag_move_by(40.0, 10.0);
        viewport::drag_end();
        let dragged = wait_view(|v| v.y_cursors.iter().any(|c| c.0 == key && c.2 < 1.0)).await;
        let volts = dragged.y_cursors[0].2;
        assert!((lane.y_of(volts) - row - 10.0).abs() < 1e-6, "ten points down is ten rows: {volts}");
        // Away from it, a drag still pans.
        let away = viewport::drag_start_at(300.0, Some(row + 30.0), &lanes).unwrap();
        assert!(matches!(away, viewport::DragTarget::Pan { .. }), "{away:?}");
        viewport::drag_end();
        // Up past the lane's top stops at the axis' end.
        viewport::drag_start_at(300.0, Some(lane.y_of(volts)), &lanes).unwrap();
        viewport::drag_move_by(0.0, -1000.0);
        viewport::drag_end();
        wait_view(|v| v.y_cursors.iter().any(|c| c.0 == key && c.2 == 2.5)).await;

        // ---- a mode change ends them ----
        assert_eq!(api::view_state().await.unwrap().y_cursors.len(), 1);
        api::set_work_mode(WorkMode::Logic).await.unwrap();
        wait_view(|v| v.y_cursors.is_empty()).await;
        assert!(api::view_state().await.unwrap().y_cursors.is_empty());
    });
}
