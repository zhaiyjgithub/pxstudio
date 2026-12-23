//! Decoder enhancements on the demo device's `protocol` pattern: stacking a
//! decoder on another and removing a layer, a decode range, the annotation
//! format, the time-ordered list and the keyword search. One test, because
//! the core is one per process.
use std::collections::BTreeMap;
use futures_executor::block_on;
use pxstudio_core::{
    api,
    error::PxErrorCode,
    model::{Annotation, AnnotationQuery, AnnotationSearchQuery, DecoderSpec, DecoderState},
};

const TIMEOUT: u64 = 60_000;

/// Removes the decoders the demo's pattern file loads, so the test sees only its own.
async fn clear_decoders() {
    for d in api::decoders().await.unwrap() {
        api::remove_decoder(d.instance_id).await.unwrap();
    }
}

fn scratch(name: &str) -> std::path::PathBuf {
    let dir = std::env::temp_dir().join(format!("pxstudio-core-stack-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    dir.join(name)
}

fn total(state: &DecoderState) -> f64 {
    state.rows.iter().map(|r| r.count).sum()
}

async fn all(id: &str, order: &str) -> Vec<Annotation> {
    let page = api::annotations(AnnotationQuery {
        instance_id: id.into(),
        limit: Some(10_000),
        order: Some(order.into()),
        ..Default::default()
    })
    .await
    .expect("annotations");
    assert_eq!(page.total as usize, page.items.len(), "the demo has under 10000 annotations");
    page.items
}

fn key(a: &Annotation) -> (u64, i32, u64) {
    (a.start as u64, a.row, a.end as u64)
}

#[test]
fn stack_range_format_order_and_search() {
    block_on(async {
        let devices = api::devices().await.unwrap();
        let demo = devices.iter().find(|d| d.name == "Demo Device").expect("the demo device");
        api::open_device(demo.id.clone()).await.expect("open the demo");
        api::set_demo_pattern("protocol".into()).await.expect("pattern");
        clear_decoders().await;
        api::start_capture(false).await.expect("start");
        let status = api::wait_for_capture(TIMEOUT).await.expect("capture ends");
        assert!(status.have_data, "{status:?}");

        // ---- what can be stacked on what ----
        let available = api::available_decoders().await.unwrap();
        let info = |id: &str| available.iter().find(|d| d.id == id).unwrap_or_else(|| panic!("no {id}"));
        assert_eq!(info("i2c_c").inputs, ["logic"]);
        assert_eq!(info("i2c_c").outputs, ["i2c"]);
        assert_eq!(info("eeprom24xx_c").inputs, ["i2c"]);

        let id = api::add_decoder(DecoderSpec {
            id: "i2c_c".into(),
            channels: BTreeMap::from([("sda".into(), 0), ("scl".into(), 1)]),
            ..Default::default()
        })
        .await
        .expect("add i2c_c");
        let states = api::wait_for_decoders(TIMEOUT).await.unwrap();
        let base = states.iter().find(|d| d.instance_id == id).unwrap().clone();
        assert!(base.error.is_none() && total(&base) > 0.0, "{base:?}");
        assert!(base.stack.is_empty() && base.range.is_none(), "{base:?}");

        // ---- stack ----
        let stack_on = |decoder: &str, parent: &str| DecoderSpec {
            id: decoder.into(),
            stack_on: Some(parent.into()),
            ..Default::default()
        };
        assert_eq!(
            api::add_decoder(stack_on("uart_c", &id)).await.unwrap_err().code,
            PxErrorCode::InvalidRequest,
            "uart_c does not read i2c"
        );
        assert_eq!(
            api::add_decoder(stack_on("eeprom24xx_c", "0")).await.unwrap_err().code,
            PxErrorCode::DecoderNotFound
        );
        assert_eq!(
            api::add_decoder(stack_on("nosuch_c", &id)).await.unwrap_err().code,
            PxErrorCode::DecoderNotFound
        );
        let bad_option = DecoderSpec {
            options: Some(BTreeMap::from([("nosuch".into(), 1.into())])),
            ..stack_on("eeprom24xx_c", &id)
        };
        assert_eq!(api::add_decoder(bad_option).await.unwrap_err().code, PxErrorCode::InvalidRequest);
        let parent = api::add_decoder(stack_on("eeprom24xx_c", &id)).await.expect("stack eeprom24xx_c");
        assert_eq!(parent, id, "stacking returns the decoder it is stacked on");
        let states = api::wait_for_decoders(TIMEOUT).await.unwrap();
        assert_eq!(states.len(), 1, "a stacked decoder is not a decoder of its own");
        let stacked = states[0].clone();
        assert!(stacked.error.is_none(), "{stacked:?}");
        assert_eq!(stacked.stack.len(), 1, "{stacked:?}");
        assert_eq!(stacked.stack[0].decoder_id, "eeprom24xx_c");
        assert!(stacked.stack[0].options.contains_key("chip"), "{:?}", stacked.stack[0]);
        assert!(stacked.rows.len() > base.rows.len(), "the layer's rows: {:?} vs {:?}", stacked.rows, base.rows);
        assert_eq!(stacked.channels, base.channels);

        // ---- the stack survives a .dsl save and open ----
        let saved = scratch("stack.dsl");
        api::save(saved.to_string_lossy().into_owned(), |_| {}).await.expect("save");
        let results = api::open_file(saved.to_string_lossy().into_owned()).await.expect("open");
        assert_eq!(results.len(), 1, "{results:?}");
        let status = api::wait_for_capture(TIMEOUT).await.unwrap();
        let states = api::wait_for_decoders(TIMEOUT).await.unwrap();
        assert_eq!(states.len(), 1, "{states:?}");
        assert_eq!(states[0].stack.len(), 1, "{:?}", states[0]);
        assert_eq!(states[0].stack[0].decoder_id, "eeprom24xx_c");
        assert_eq!(states[0].rows.len(), stacked.rows.len());
        let id = states[0].instance_id.clone();

        // ---- remove a layer ----
        assert_eq!(
            api::remove_stacked_decoder(id.clone(), 1).await.unwrap_err().code,
            PxErrorCode::InvalidRequest
        );
        assert_eq!(
            api::remove_stacked_decoder("0".into(), 0).await.unwrap_err().code,
            PxErrorCode::DecoderNotFound
        );
        api::remove_stacked_decoder(id.clone(), 0).await.expect("remove the layer");
        let states = api::wait_for_decoders(TIMEOUT).await.unwrap();
        assert!(states[0].stack.is_empty(), "{:?}", states[0]);
        assert_eq!(states[0].rows.len(), base.rows.len());
        assert_eq!(total(&states[0]), total(&base), "decoding again gives the same annotations");
        assert!(states[0].error.is_none(), "{:?}", states[0]);

        // ---- time order ----
        let by_row = all(&id, "row").await;
        let by_time = all(&id, "time").await;
        assert_eq!(by_row.len(), by_time.len());
        if let Some(i) = by_time.windows(2).position(|w| w[0].start > w[1].start) { panic!("not in time order at {i}: {:?}", &by_time[i.saturating_sub(2)..(i + 3).min(by_time.len())]); }
        assert!(by_row.windows(2).any(|w| w[0].start > w[1].start), "the rows were already one in time order");
        let mut a: Vec<_> = by_row.iter().map(key).collect();
        let mut b: Vec<_> = by_time.iter().map(key).collect();
        a.sort();
        b.sort();
        assert_eq!(a, b, "the same annotations");
        let page = api::annotations(AnnotationQuery {
            instance_id: id.clone(),
            order: Some("time".into()),
            offset: Some(3.0),
            limit: Some(4),
            ..Default::default()
        })
        .await
        .unwrap();
        assert_eq!(page.total as usize, by_time.len());
        assert_eq!(page.items, by_time[3..7]);
        let one_row = api::annotations(AnnotationQuery {
            instance_id: id.clone(),
            row: Some(by_time[0].row),
            order: Some("time".into()),
            limit: Some(10_000),
            ..Default::default()
        })
        .await
        .unwrap();
        assert!(one_row.items.iter().all(|a| a.row == by_time[0].row) && !one_row.items.is_empty());
        let first = by_time[0].clone();
        let ranged = api::annotations(AnnotationQuery {
            instance_id: id.clone(),
            order: Some("time".into()),
            start: Some(first.start),
            end: Some(first.end),
            ..Default::default()
        })
        .await
        .unwrap();
        let ranged_row = api::annotations(AnnotationQuery {
            instance_id: id.clone(),
            start: Some(first.start),
            end: Some(first.end),
            ..Default::default()
        })
        .await
        .unwrap();
        assert_eq!(ranged.total, ranged_row.total);
        assert_eq!(ranged.items.len(), ranged_row.items.len());
        let bad = api::annotations(AnnotationQuery {
            instance_id: id.clone(),
            order: Some("sideways".into()),
            ..Default::default()
        })
        .await;
        assert_eq!(bad.unwrap_err().code, PxErrorCode::InvalidRequest);

        // ---- decode range ----
        let samples = status.samples as u64;
        let mid = by_time[by_time.len() / 2].start as u64;
        assert_eq!(api::set_decode_range(id.clone(), Some((mid, mid - 1))).await.unwrap_err().code, PxErrorCode::InvalidRequest);
        assert_eq!(api::set_decode_range(id.clone(), Some((0, samples + 10))).await.unwrap_err().code, PxErrorCode::InvalidRequest);
        assert_eq!(api::set_decode_range("0".into(), None).await.unwrap_err().code, PxErrorCode::DecoderNotFound);
        api::set_decode_range(id.clone(), Some((mid, samples - 1))).await.expect("range");
        let states = api::wait_for_decoders(TIMEOUT).await.unwrap();
        let state = &states[0];
        assert_eq!(state.range.as_ref().map(|r| (r.start as u64, r.end as u64)), Some((mid, samples - 1)), "{state:?}");
        assert!(state.error.is_none(), "{state:?}");
        assert!(total(state) > 0.0 && total(state) < total(&base), "{} of {}", total(state), total(&base));
        let in_range = all(&id, "time").await;
        assert!(in_range.iter().all(|a| a.start as u64 >= mid), "annotations before the range");
        api::set_decode_range(id.clone(), None).await.expect("whole capture");
        let states = api::wait_for_decoders(TIMEOUT).await.unwrap();
        assert!(states[0].range.is_none(), "{:?}", states[0]);
        assert_eq!(total(&states[0]), total(&base));

        // ---- annotation format ----
        assert_eq!(states[0].format, "hex");
        // i2c_c prints its numbers into the text, so no format reaches them.
        assert!(!states[0].numeric, "{:?}", states[0]);
        let hex = all(&id, "time").await;
        assert_eq!(
            api::set_annotation_format(id.clone(), "base64".into()).await.unwrap_err().code,
            PxErrorCode::InvalidRequest
        );
        assert_eq!(
            api::set_annotation_format("0".into(), "dec".into()).await.unwrap_err().code,
            PxErrorCode::DecoderNotFound
        );
        for format in ["dec", "oct", "bin", "ascii"] {
            api::set_annotation_format(id.clone(), format.into()).await.expect(format);
            assert_eq!(api::decoders().await.unwrap()[0].format, format);
        }
        let ascii = all(&id, "time").await;
        assert_eq!(hex, ascii, "text without a {{$}} does not follow the format");
        api::set_annotation_format(id.clone(), "hex".into()).await.expect("hex");
        assert_eq!(all(&id, "time").await, hex);

        // ---- keyword search ----
        let text = hex.iter().flat_map(|a| a.texts.iter()).find(|t| t.len() >= 2).expect("a text").clone();
        let word: String = text.chars().take(2).collect();
        let found = api::search_annotations(AnnotationSearchQuery {
            instance_id: id.clone(),
            keyword: word.clone(),
            ..Default::default()
        })
        .await
        .unwrap();
        let expect: Vec<_> = hex
            .iter()
            .filter(|a| a.texts.iter().any(|t| t.to_lowercase().contains(&word.to_lowercase())))
            .cloned()
            .collect();
        assert!(!expect.is_empty());
        assert_eq!(found.count as usize, expect.len());
        assert_eq!(found.items, expect, "the matches, in time order");
        assert_eq!(found.positions.len(), found.items.len());
        for (item, at) in found.items.iter().zip(&found.positions) {
            assert_eq!(&hex[*at as usize], item, "a position is the match's place in the time-ordered list");
        }
        // One row: the places are those of the row's own list.
        let row_search = api::search_annotations(AnnotationSearchQuery {
            instance_id: id.clone(),
            keyword: word.clone(),
            row: Some(found.items[0].row),
            ..Default::default()
        })
        .await
        .unwrap();
        let row_list = api::annotations(AnnotationQuery {
            instance_id: id.clone(),
            row: Some(found.items[0].row),
            limit: Some(10_000),
            ..Default::default()
        })
        .await
        .unwrap();
        assert!(!row_search.items.is_empty() && row_search.items.iter().all(|a| a.row == found.items[0].row));
        for (item, at) in row_search.items.iter().zip(&row_search.positions) {
            assert_eq!(&row_list.items[*at as usize], item);
        }
        assert!(!found.truncated);
        // Prev / next over the matches from a position, as the list does.
        let from = found.items[found.items.len() / 2].start;
        let next = found.items.iter().position(|a| a.start > from);
        let prev = found.items.iter().rposition(|a| a.start < from);
        assert!(next.is_none_or(|i| found.items[i].start > from));
        assert!(prev.is_none_or(|i| found.items[i].start < from));
        let limited = api::search_annotations(AnnotationSearchQuery {
            instance_id: id.clone(),
            keyword: word.clone(),
            limit: Some(1),
            ..Default::default()
        })
        .await
        .unwrap();
        assert_eq!(limited.count, 1.0);
        assert_eq!(limited.truncated, expect.len() > 1);
        assert_eq!(limited.items[0], expect[0]);
        let exact = api::search_annotations(AnnotationSearchQuery {
            instance_id: id.clone(),
            keyword: word.to_uppercase(),
            case_sensitive: Some(true),
            ..Default::default()
        })
        .await
        .unwrap();
        let expect_exact = hex.iter().filter(|a| a.texts.iter().any(|t| t.contains(&word.to_uppercase()))).count();
        assert_eq!(exact.count as usize, expect_exact);
        let none = api::search_annotations(AnnotationSearchQuery {
            instance_id: id.clone(),
            keyword: "\u{1}no such text\u{1}".into(),
            ..Default::default()
        })
        .await
        .unwrap();
        assert_eq!((none.count, none.truncated), (0.0, false));
        let empty = AnnotationSearchQuery { instance_id: id.clone(), keyword: String::new(), ..Default::default() };
        assert_eq!(api::search_annotations(empty).await.unwrap_err().code, PxErrorCode::InvalidRequest);
        let missing = AnnotationSearchQuery { instance_id: "0".into(), keyword: "a".into(), ..Default::default() };
        assert_eq!(api::search_annotations(missing).await.unwrap_err().code, PxErrorCode::DecoderNotFound);
        let bad_row = AnnotationSearchQuery { instance_id: id.clone(), keyword: "a".into(), row: Some(99), ..Default::default() };
        assert_eq!(api::search_annotations(bad_row).await.unwrap_err().code, PxErrorCode::InvalidRequest);

        api::remove_decoder(id).await.unwrap();
        api::open_device(demo.id.clone()).await.expect("back to the demo");
    });
}
