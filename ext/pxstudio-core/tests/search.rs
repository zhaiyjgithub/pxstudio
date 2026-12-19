//! Pattern search on the demo device's data: next and previous agree with
//! search-all, edge and level conditions behave, and bad input is refused.
//! One test, because the core is one per process.
use futures_executor::block_on;
use pxstudio_core::{api, error::PxErrorCode};

const TIMEOUT: u64 = 60_000;

fn pattern(symbols: &[(usize, char)]) -> String {
    let len = symbols.iter().map(|(c, _)| c + 1).max().unwrap_or(1);
    let mut p = vec!['X'; len];
    for (channel, symbol) in symbols {
        p[*channel] = *symbol;
    }
    p.into_iter().collect()
}

#[test]
fn demo_pattern_search() {
    block_on(async {
        let devices = api::devices().await.unwrap();
        let demo = devices.iter().find(|d| d.name == "Demo Device").expect("demo device");
        api::open_device(demo.id.clone()).await.expect("open the demo");
        api::set_demo_pattern("protocol".into()).await.expect("pattern");

        // ---- no data yet ----
        let err = api::search(0, true, "R".into()).await.unwrap_err();
        assert_eq!(err.code, PxErrorCode::NoData, "{err:?}");
        let err = api::search_all("R".into(), 10).await.unwrap_err();
        assert_eq!(err.code, PxErrorCode::NoData, "{err:?}");

        api::start_capture(false).await.expect("start");
        // ---- a capture is running ----
        let err = api::search(0, true, "R".into()).await.unwrap_err();
        assert!(
            matches!(err.code, PxErrorCode::CaptureInProgress | PxErrorCode::NoData),
            "{err:?}"
        );
        let status = api::wait_for_capture(TIMEOUT).await.expect("capture ends");
        assert!(status.have_data);

        // ---- bad patterns ----
        for bad in ["", "XXXX", "2", "R?", "r r"] {
            let err = api::search(0, true, bad.into()).await.unwrap_err();
            assert_eq!(err.code, PxErrorCode::InvalidRequest, "{bad:?}: {err:?}");
        }
        let err = api::search_all("R".into(), 0).await.unwrap_err();
        assert_eq!(err.code, PxErrorCode::InvalidRequest, "{err:?}");

        // ---- every kind of condition on some channel finds hits in order ----
        let mut busiest = None;
        for channel in 0..8 {
            let all = api::search_all(pattern(&[(channel, 'C')]), 100_000).await.unwrap();
            println!("channel {channel}: {} edges (truncated {})", all.hits.len(), all.truncated);
            if all.hits.len() > 4 && busiest.is_none() {
                busiest = Some((channel, all));
            }
        }
        let (channel, edges) = busiest.expect("a channel with edges in the protocol pattern");
        assert!(edges.hits.windows(2).all(|w| w[0] < w[1]), "ordered");

        // The limit caps and says so.
        let capped = api::search_all(pattern(&[(channel, 'C')]), 3).await.unwrap();
        assert_eq!(capped.hits, edges.hits[..3]);
        assert!(capped.truncated);
        assert!(!edges.truncated);

        // Rising and falling edges are the edges, and they alternate.
        let rising = api::search_all(pattern(&[(channel, 'R')]), 100_000).await.unwrap();
        let falling = api::search_all(pattern(&[(channel, 'F')]), 100_000).await.unwrap();
        let mut merged: Vec<f64> = rising.hits.iter().chain(&falling.hits).copied().collect();
        merged.sort_by(f64::total_cmp);
        assert_eq!(merged, edges.hits, "rising + falling = either edge");

        // ---- next and previous walk the same list ----
        let first = edges.hits[0] as u64;
        let second = edges.hits[1] as u64;
        let last = *edges.hits.last().unwrap() as u64;
        let p = pattern(&[(channel, 'C')]);
        assert_eq!(api::search(0, true, p.clone()).await.unwrap(), Some(first));
        assert_eq!(api::search(first, true, p.clone()).await.unwrap(), Some(second));
        assert_eq!(api::search(second, false, p.clone()).await.unwrap(), Some(first));
        assert_eq!(api::search(first, false, p.clone()).await.unwrap(), None);
        assert_eq!(api::search(last, true, p.clone()).await.unwrap(), None);
        for pair in edges.hits.windows(2) {
            let (a, b) = (pair[0] as u64, pair[1] as u64);
            assert_eq!(api::search(a, true, p.clone()).await.unwrap(), Some(b));
            assert_eq!(api::search(b, false, p.clone()).await.unwrap(), Some(a));
        }
        // From the middle of a gap.
        let mid = (first + second) / 2;
        assert_eq!(api::search(mid.max(first), true, p.clone()).await.unwrap(), Some(second));

        // ---- levels: a hit is a sample that holds, and next/previous agree ----
        let high = pattern(&[(channel, '1')]);
        let low = pattern(&[(channel, '0')]);
        let highs = api::search_all(high.clone(), 100_000).await.unwrap();
        assert!(!highs.hits.is_empty());
        // Next is strictly after `from`.
        let first_after_zero = highs.hits.iter().copied().find(|&h| h > 0.0);
        assert_eq!(api::search(0, true, high.clone()).await.unwrap().map(|h| h as f64), first_after_zero);
        // Every rising edge is a sample where the channel is high.
        for edge in &rising.hits {
            assert!(highs.hits.binary_search_by(|h| h.total_cmp(edge)).is_ok(), "R at {edge} is high");
        }
        // Every falling edge is a sample where it is low.
        let lows = api::search_all(low.clone(), 100_000).await.unwrap();
        for edge in &falling.hits {
            assert!(lows.hits.binary_search_by(|h| h.total_cmp(edge)).is_ok(), "F at {edge} is low");
        }
        let h1 = highs.hits[highs.hits.len() / 2] as u64;
        let before = api::search(h1, false, high.clone()).await.unwrap();
        let after = api::search(h1, true, high.clone()).await.unwrap();
        let idx = highs.hits.iter().position(|&h| h as u64 == h1).unwrap();
        assert_eq!(before.map(|h| h as f64), idx.checked_sub(1).map(|i| highs.hits[i]));
        assert_eq!(after.map(|h| h as f64), highs.hits.get(idx + 1).copied());

        // ---- two channels at once ----
        let other = (channel + 1) % 8;
        let both = pattern(&[(channel, '1'), (other, '0')]);
        let both_hits = api::search_all(both, 100_000).await.unwrap();
        assert!(both_hits.hits.len() <= highs.hits.len());
        for hit in &both_hits.hits {
            assert!(highs.hits.binary_search_by(|h| h.total_cmp(hit)).is_ok());
        }
        println!("search ok: channel {channel}, {} edges", edges.hits.len());
    });
}
