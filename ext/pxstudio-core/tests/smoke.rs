use futures_executor::block_on;

#[test]
fn core_starts_and_lists_the_demo_device() {
    let devices = block_on(pxstudio_core::device_entries()).expect("device list");
    assert!(devices.iter().any(|d| d.name.contains("Demo")), "{:?}", devices.iter().map(|d| &d.name).collect::<Vec<_>>());
}
