//! The renderer's queries (`pxstudio_core::render`) against a demo capture,
//! called from a thread of their own as NSH's render thread calls them.
//! One test: the core is one per process.

use std::collections::BTreeMap;

use futures_executor::block_on;
use pxstudio_core::{
    api,
    model::{AnnotationQuery, DecoderSpec},
    render::{self, column},
    viewport,
};

const TIMEOUT: u64 = 60_000;

/// Removes the decoders the demo's pattern file loads, so the test sees only its own.
async fn clear_decoders() {
    for d in api::decoders().await.unwrap() {
        api::remove_decoder(d.instance_id).await.unwrap();
    }
}

/// Retries a query while the core thread is busy.
fn query<T>(mut f: impl FnMut() -> Result<T, render::Busy>) -> T {
    for _ in 0..2000 {
        if let Ok(v) = f() {
            return v;
        }
        std::thread::sleep(std::time::Duration::from_millis(1));
    }
    panic!("the core stayed busy");
}

/// Runs `f` on another thread (the render thread's stand-in).
fn off_core<T: Send + 'static>(f: impl FnOnce() -> T + Send + 'static) -> T {
    std::thread::spawn(f).join().unwrap()
}

fn levels(channel: i32, n: u64) -> Vec<bool> {
    let cols = query(|| render::logic_columns(channel, 0.0, 1.0, n as u32)).expect("data");
    assert_eq!(cols.columns.len(), n as usize);
    cols.columns
        .iter()
        .map(|c| {
            assert!(c & column::DATA != 0);
            c & column::LEVEL != 0
        })
        .collect()
}

#[test]
fn render_queries_on_a_demo_capture() {
    block_on(async {
        let devices = api::devices().await.unwrap();
        let demo = devices.iter().find(|d| d.name == "Demo Device").expect("demo");
        api::open_device(demo.id.clone()).await.unwrap();
        clear_decoders().await;
        api::set_demo_pattern("protocol".into()).await.unwrap();
        api::start_capture(false).await.unwrap();
        api::wait_for_capture(TIMEOUT).await.unwrap();

        // ---- data info and the viewport mirror ----
        let info = off_core(|| query(render::data_info));
        assert!(info.logic_samples >= 60_000, "{info:?}");
        // The first 60000 samples are compared column by column with single
        // samples (a query covers at most 65535 columns).
        assert!(info.samplerate > 0.0);
        let n = info.logic_samples.min(60_000);

        let state = api::set_view_width(1000).await.unwrap();
        let mirror = render::view().expect("published");
        assert_eq!(mirror.width, 1000.0);
        assert_eq!(mirror.samples_per_point, state.samples_per_pixel);
        assert_eq!(mirror.offset_samples, state.offset_samples);

        // ---- logic columns: decimated columns agree with single samples ----
        let uart = 5; // the protocol pattern's UART channel
        let raw = off_core(move || levels(uart, n));
        assert!(raw.windows(2).any(|w| w[0] != w[1]), "UART has edges");
        for spc in [3.0_f64, 8.0, 50.0, 997.0] {
            let width = (n as f64 / spc).floor() as u32;
            let cols = off_core(move || query(|| render::logic_columns(uart, 0.0, spc, width)).unwrap());
            assert_eq!(cols.first_level, raw[0]);
            for (c, &bits) in cols.columns.iter().enumerate() {
                let a = (c as f64 * spc).ceil() as usize;
                let b = (((c + 1) as f64 * spc).ceil() as usize).min(raw.len());
                if a >= b {
                    continue;
                }
                assert!(bits & column::DATA != 0, "column {c} at {spc}");
                // An edge is where a sample differs from the one before it.
                let edge = (a.max(1)..b).any(|k| raw[k] != raw[k - 1]);
                assert_eq!(bits & column::EDGE != 0, edge, "edge in column {c} at {spc} samples/column");
                assert_eq!(bits & column::LEVEL != 0, raw[b - 1], "level after column {c} at {spc}");
            }
        }

        // Before sample 0 and past the end there is no data.
        let cols = off_core(move || query(|| render::logic_columns(uart, -100.0, 10.0, 20)).unwrap());
        assert!(cols.columns[..10].iter().all(|c| c & column::DATA == 0));
        assert!(cols.columns[10..].iter().all(|c| c & column::DATA != 0));
        let total = info.logic_samples as f64;
        let past = off_core(move || query(|| render::logic_columns(uart, total - 50.0, 10.0, 20)).unwrap());
        assert!(past.columns[..5].iter().all(|c| c & column::DATA != 0));
        assert!(past.columns[6..].iter().all(|c| c & column::DATA == 0));
        // A channel without data.
        assert_eq!(off_core(|| query(|| render::logic_columns(99, 0.0, 1.0, 10))), None);

        // ---- decode spans agree with the annotation pages ----
        let mut options = BTreeMap::new();
        options.insert("baudrate".to_string(), nsh_core::JsonValue::from(115200));
        let mut channels = BTreeMap::new();
        channels.insert("rx".to_string(), uart);
        let id = api::add_decoder(DecoderSpec {
            id: "uart_c".into(),
            options: Some(options),
            channels,
            label: None,
            stack_on: None,
        })
        .await
        .unwrap();
        let states = api::wait_for_decoders(TIMEOUT).await.unwrap();
        let all = info.logic_samples;
        let row = states[0].rows.iter().position(|r| r.count > 0.0).unwrap_or_else(|| panic!("no row with annotations: {states:?}")) as i32;
        // The waveform draws lanes: the one with the list row's title.
        let title = &states[0].rows[row as usize].title;
        let lane = states[0]
            .lanes
            .iter()
            .find(|l| &l.title == title)
            .unwrap_or_else(|| panic!("no lane titled {title}: {states:?}"))
            .index;
        let page = api::annotations(AnnotationQuery {
            instance_id: id.clone(),
            row: Some(row),
            start: None,
            end: None,
            offset: None,
            limit: Some(10_000),
            order: None,
        })
        .await
        .unwrap();
        assert!(page.items.len() > 3, "{page:?}");

        // Zoomed in: every annotation is its own span, with its texts.
        let spc = 1.0;
        let id2 = id.clone();
        let found = off_core(move || {
            query(|| render::decode_spans(&id2, lane, 0.0, spc, all as u32, 100_000)).expect("the decoder")
        });
        // The row's shortest and longest annotation, and the channels the
        // decoder reads, for the renderer's zoom hint and marks.
        let lens: Vec<u64> = page.items.iter().filter(|a| a.end > a.start).map(|a| (a.end - a.start) as u64).collect();
        assert_eq!(found.max_len, lens.iter().copied().max().unwrap_or(0));
        assert_eq!(found.min_len, lens.iter().copied().min().unwrap_or(0));
        // RX carries the type of the RX data bits (209): PXTOOL marks the bits on it.
        assert_eq!(found.probes, vec![(uart, 209)]);
        let spans = found.spans;
        assert_eq!(spans.len(), page.items.len());
        for (s, a) in spans.iter().zip(&page.items) {
            assert!(!s.dense);
            assert_eq!(s.start as f64, a.start);
            assert_eq!(s.end as f64, a.end);
            assert_eq!(s.texts, a.texts);
        }
        // A window in the middle starts with the annotation it cuts.
        let third = page.items[page.items.len() / 3].clone();
        let from = (third.start + third.end) / 2.0;
        let id3 = id.clone();
        let window = off_core(move || query(|| render::decode_spans(&id3, lane, from, 1.0, 2000, 1000)).unwrap().spans);
        assert_eq!(window[0].start as f64, third.start);

        // Zoomed out: narrow annotations merge into dense spans, and there
        // are never more spans than columns.
        let id4 = id.clone();
        let coarse = off_core(move || query(|| render::decode_spans(&id4, lane, 0.0, all as f64 / 50.0, 50, 1000)).unwrap().spans);
        assert!(!coarse.is_empty() && coarse.len() <= 50, "{}", coarse.len());
        assert_eq!(off_core(|| query(|| render::decode_spans("nope", 0, 0.0, 1.0, 10, 10))), None);

        // ---- the viewport chain: wheel and drag, coalesced ----
        api::zoom_fit().await.unwrap();
        let fit = render::view().unwrap();
        let before = render::revision();
        for _ in 0..10 {
            viewport::wheel(viewport::Wheel { x: 500.0, dy: -3.0, lines: true, ..Default::default() });
        }
        let zoomed = wait_view(|v| v.samples_per_point < fit.samples_per_point / 50.0).await;
        assert!(render::revision() > before);
        // Zoomed around x = 500: the sample there stays put (within a point).
        let at = |v: &render::RenderView| v.offset_samples + 500.0 * v.samples_per_point;
        assert!((at(&zoomed) - at(&fit)).abs() <= fit.samples_per_point, "{zoomed:?} {fit:?}");

        let target = viewport::drag_start(300.0).unwrap();
        assert!(matches!(target, viewport::DragTarget::Pan { .. }));
        viewport::drag_move(-20.0);
        viewport::drag_move(-100.0);
        viewport::drag_end();
        let panned = wait_view(|v| (v.offset_samples - zoomed.offset_samples - 100.0 * v.samples_per_point).abs() < 1.0 * v.samples_per_point).await;
        assert_eq!(panned.samples_per_point, zoomed.samples_per_point);

        // A cursor is picked up and moved by a drag.
        let sample = (panned.offset_samples + 400.0 * panned.samples_per_point).round();
        let key = api::add_cursor(sample as u64).await.unwrap();
        wait_view(|v| !v.cursors.is_empty()).await;
        let target = viewport::drag_start(401.0).unwrap();
        assert_eq!(target, viewport::DragTarget::Cursor { key, start_x: 401.0 });
        viewport::drag_move(50.0);
        viewport::drag_end();
        let moved = wait_view(|v| v.cursors.iter().any(|&(k, s)| k == key && s as f64 > sample + 40.0 * v.samples_per_point)).await;
        let x = (moved.cursors[0].1 as f64 - moved.offset_samples) / moved.samples_per_point;
        assert!((x - 451.0).abs() <= 1.0, "{x}");

        // ---- an animated fit holds, then glides ----
        let (state, toward) = viewport::zoom_fit_animated().await.unwrap();
        let toward = toward.expect("the fit changed the view");
        let tr = render::transition().expect("a transition");
        assert_eq!(tr.to.samples_per_point, state.samples_per_pixel);
        // Before the bound value moves, the old window still shows.
        let (shown, animating) = render::displayed(1.0 - toward).unwrap();
        assert!(animating);
        assert_eq!(shown.samples_per_point, tr.from.samples_per_point);
        let (shown, animating) = render::displayed(toward).unwrap();
        assert!(!animating);
        assert_eq!(shown.samples_per_point, state.samples_per_pixel);

        // ---- analog columns: a DSO capture's min/max per column ----
        assert_eq!(off_core(|| query(|| render::analog_columns(0, 0.0, 1.0, 100))), None, "no DSO data in logic mode");
        api::set_work_mode(pxstudio_core::model::WorkMode::Dso).await.unwrap();
        // A single DSO capture (a running one repeats until stopped).
        api::start_capture(true).await.unwrap();
        api::wait_for_capture(TIMEOUT).await.unwrap();
        let fine = off_core(|| query(|| render::analog_columns(0, 0.0, 1.0, 200)).expect("DSO data"));
        assert!(fine.sample_count > 200, "{}", fine.sample_count);
        assert!(fine.min.iter().zip(&fine.max).all(|(a, b)| (0.0..=1.0).contains(a) && a <= b));
        let n = fine.sample_count as f64;
        let coarse = off_core(move || query(|| render::analog_columns(0, 0.0, n / 50.0, 60)).unwrap());
        // The demo's wave swings: an overview column spans a range; columns
        // past the data have none.
        assert!(coarse.max[10] - coarse.min[10] > 0.05, "{:?}", (coarse.min[10], coarse.max[10]));
        assert!(coarse.min[55].is_nan());
        api::set_work_mode(pxstudio_core::model::WorkMode::Logic).await.unwrap();
    });
}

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
