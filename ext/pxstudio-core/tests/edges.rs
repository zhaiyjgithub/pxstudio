//! Edge counting between two samples on the demo device's data: the counts
//! equal the rising and falling hits the pattern search finds in the same
//! range, in either order, and bad input is refused. One test, because the
//! core is one per process.
use futures_executor::block_on;
use pxstudio_core::{api, error::PxErrorCode};
const TIMEOUT: u64 = 60_000;
fn pattern(channel: usize, symbol: char) -> String {
    let mut p = vec!['X'; channel + 1];
    p[channel] = symbol;
    p.into_iter().collect()
}
#[test]
fn demo_edge_counts() {
    block_on(async {
        let devices = api::devices().await.unwrap();
        let demo = devices.iter().find(|d| d.name == "Demo Device").expect("demo device");
        api::open_device(demo.id.clone()).await.expect("open the demo");
        api::set_demo_pattern("protocol".into()).await.expect("pattern");
        api::start_capture(false).await.expect("start");
        let status = api::wait_for_capture(TIMEOUT).await.expect("capture ends");
        assert!(status.have_data);
        let last = status.samples as u64 - 1;
        // ---- a channel with edges, and its rising and falling hits ----
        let mut busiest = None;
        for channel in 0..8usize {
            let all = api::search_all(pattern(channel, 'C'), 100_000).await.unwrap();
            if all.hits.len() > 4 && busiest.is_none() {
                busiest = Some(channel);
            }
        }
        let channel = busiest.expect("a channel with edges in the protocol pattern");
        let rising = api::search_all(pattern(channel, 'R'), 100_000).await.unwrap().hits;
        let falling = api::search_all(pattern(channel, 'F'), 100_000).await.unwrap().hits;
        // An edge belongs to a range when it is after the earlier sample and not after the later one.
        let within = |hits: &[f64], a: u64, b: u64| hits.iter().filter(|&&h| h > a as f64 && h <= b as f64).count() as f64;
        let ch = channel as i32;
        // ---- the whole capture, then ranges around the edges ----
        let all = api::count_edges(ch, 0, last).await.unwrap();
        assert!(all.valid);
        assert_eq!(all.rising, rising.len() as f64);
        assert_eq!(all.falling, falling.len() as f64);
        assert_eq!(all.total, all.rising + all.falling);
        let first = rising.iter().chain(&falling).copied().fold(f64::MAX, f64::min) as u64;
        let ranges = [
            (0, first.saturating_sub(1)),
            (0, first),
            (first, last),
            (first + 1, last),
            (last / 3, last / 2),
            (last / 2, last / 3),
            (7, 7),
        ];
        for (a, b) in ranges {
            let (lo, hi) = (a.min(b), a.max(b));
            let got = api::count_edges(ch, a, b).await.unwrap();
            assert!(got.valid, "{a}..{b}");
            assert_eq!(got.rising, within(&rising, lo, hi), "rising {a}..{b}");
            assert_eq!(got.falling, within(&falling, lo, hi), "falling {a}..{b}");
            assert_eq!(got.total, got.rising + got.falling);
        }
        // ---- bad input ----
        let past = api::count_edges(ch, 0, last + 1).await.unwrap();
        assert!(!past.valid);
        assert_eq!((past.rising, past.falling, past.total), (0.0, 0.0, 0.0));
        let err = api::count_edges(99, 0, last).await.unwrap_err();
        assert_eq!(err.code, PxErrorCode::ChannelNotFound, "{err:?}");
        println!("edges ok: channel {channel}, {} rising, {} falling", all.rising, all.falling);
    });
}
