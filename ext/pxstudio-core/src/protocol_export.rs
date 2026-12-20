//! The protocol list export: a decoder's annotations to a CSV or text file,
//! PXTOOL's `ProtocolExp::save_proc` layout. The header is
//! `Id,Time[ns],<row titles>`; each line takes, from every chosen row, the
//! next annotation that starts at the line's sample (the earliest start
//! among the rows' next annotations), its first text in the row's column.
//! Unlike PXTOOL a cell with a comma, a quote or a line break is quoted.
//! The rows are read through `api::annotations`; the file is written on a
//! helper thread, to a `.part` file renamed when it is whole.
use std::{
    io::Write,
    sync::{
        Arc,
        atomic::{AtomicBool, AtomicU64, Ordering},
    },
};
use futures_util::{FutureExt, future};
use crate::{
    api, core,
    error::{PxError, PxErrorCode},
    model::{AnnotationQuery, ProtocolExportOptions},
};
/// Set by `Session.cancelTransfer`; the running protocol export stops.
static CANCEL: AtomicBool = AtomicBool::new(false);
/// Asks the running protocol export to stop.
pub fn cancel() {
    CANCEL.store(true, Ordering::SeqCst);
}
const PAGE: u32 = 10_000;
/// A row's annotations as (start sample, first text), in start order.
pub type RowAnnotations = Vec<(u64, String)>;
/// One line of the list: its start sample and a cell per row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Line {
    pub start: u64,
    pub cells: Vec<Option<String>>,
}
/// PXTOOL's merge: on each line the earliest next start, and from each row
/// its next annotation when it starts there.
pub fn merge(rows: &[RowAnnotations]) -> Vec<Line> {
    let mut next = vec![0usize; rows.len()];
    let mut lines = Vec::new();
    loop {
        let start = rows.iter().zip(&next).filter_map(|(r, &i)| r.get(i).map(|a| a.0)).min();
        let Some(start) = start else { break };
        let cells = rows
            .iter()
            .zip(next.iter_mut())
            .map(|(r, i)| match r.get(*i) {
                Some((s, text)) if *s == start => {
                    *i += 1;
                    Some(text.clone())
                }
                _ => None,
            })
            .collect();
        lines.push(Line { start, cells });
    }
    lines
}
/// `field` as a CSV cell: quoted when it holds a comma, a quote or a line break.
pub fn escape(field: &str) -> String {
    if field.contains([',', '"', '\n', '\r']) {
        format!("\"{}\"", field.replace('"', "\"\""))
    } else {
        field.to_string()
    }
}
/// The header line.
pub fn header(titles: &[String]) -> String {
    let mut s = String::from("Id,Time[ns]");
    for t in titles {
        s.push(',');
        s.push_str(&escape(t));
    }
    s
}
/// Line `id` (from 1): its number, its time in ns with two decimals, its cells.
pub fn format_line(id: usize, line: &Line, sample_rate: f64) -> String {
    let ns = if sample_rate > 0.0 { line.start as f64 * 1e9 / sample_rate } else { 0.0 };
    let mut s = format!("{id},{ns:.2}");
    for c in &line.cells {
        s.push(',');
        if let Some(text) = c {
            s.push_str(&escape(text));
        }
    }
    s
}
/// Writes `options.instanceId`'s rows (`options.rows`, or every row with
/// annotations) to `options.path`; `progress` hears 0 to 1. A cancel
/// rejects with `PxErrorCode::Cancelled` and leaves no file.
pub async fn export(options: ProtocolExportOptions, mut progress: impl FnMut(f64)) -> Result<(), PxError> {
    CANCEL.store(false, Ordering::SeqCst);
    let path = options.path.trim().to_string();
    if path.is_empty() || path.ends_with('/') || path.ends_with('\\') {
        return Err(PxError::invalid("no file name"));
    }
    let decoders = api::decoders().await?;
    let state = decoders
        .iter()
        .find(|d| d.instance_id == options.instance_id)
        .ok_or_else(|| PxError::new(PxErrorCode::DecoderNotFound, format!("no decoder {}", options.instance_id)))?;
    if state.running {
        return Err(PxError::new(PxErrorCode::SessionBusy, "the decoder is still decoding"));
    }
    let chosen: Vec<i32> = match &options.rows {
        Some(rows) => {
            if rows.is_empty() {
                return Err(PxError::invalid("no rows chosen"));
            }
            let mut seen = Vec::new();
            for r in rows {
                if !state.rows.iter().any(|row| row.index == *r) {
                    return Err(PxError::invalid(format!("the decoder has no row {r}")));
                }
                if !seen.contains(r) {
                    seen.push(*r);
                }
            }
            seen
        }
        None => state.rows.iter().filter(|r| r.count > 0.0).map(|r| r.index).collect(),
    };
    let titles: Vec<String> = chosen
        .iter()
        .map(|i| state.rows.iter().find(|r| r.index == *i).map(|r| r.title.clone()).unwrap_or_default())
        .collect();
    let total: f64 = chosen
        .iter()
        .map(|i| state.rows.iter().find(|r| r.index == *i).map(|r| r.count).unwrap_or(0.0))
        .sum();
    if total <= 0.0 {
        return Err(PxError::new(PxErrorCode::NoData, "No data to export"));
    }
    let sample_rate = api::capture_status().await?.sample_rate;
    // Read the rows: half the progress.
    let mut rows: Vec<RowAnnotations> = Vec::with_capacity(chosen.len());
    let mut read = 0.0;
    for row in &chosen {
        let mut list = RowAnnotations::new();
        loop {
            if CANCEL.load(Ordering::SeqCst) {
                return Err(cancelled());
            }
            let page = api::annotations(AnnotationQuery {
                instance_id: options.instance_id.clone(),
                row: Some(*row),
                offset: Some(list.len() as f64),
                limit: Some(PAGE),
                ..Default::default()
            })
            .await?;
            let n = page.items.len();
            list.extend(page.items.into_iter().map(|a| (a.start as u64, a.texts.into_iter().next().unwrap_or_default())));
            read += n as f64;
            progress((read / total * 0.5).min(0.5));
            if n == 0 || list.len() as f64 >= page.total {
                break;
            }
        }
        list.sort_by_key(|a| a.0);
        rows.push(list);
    }
    // Write: the other half, on a helper thread.
    let written = Arc::new(AtomicU64::new(0));
    let count: u64 = rows.iter().map(|r| r.len() as u64).sum();
    let (tx, rx) = futures_channel::oneshot::channel();
    {
        let written = written.clone();
        let path = path.clone();
        std::thread::spawn(move || {
            let _ = tx.send(write_file(&path, &titles, &rows, sample_rate, &written));
        });
    }
    let mut rx = rx.fuse();
    let result = loop {
        let tick = Box::pin(core::delay(100));
        match future::select(&mut rx, tick).await {
            future::Either::Left((r, _)) => break r.unwrap_or_else(|_| Err(PxError::new(PxErrorCode::ExportFailed, "the writer stopped"))),
            future::Either::Right(_) => {
                if count > 0 {
                    progress(0.5 + 0.5 * (written.load(Ordering::Relaxed) as f64 / count as f64).min(1.0));
                }
            }
        }
    };
    if result.is_ok() {
        progress(1.0);
    }
    result
}
fn cancelled() -> PxError {
    PxError::new(PxErrorCode::Cancelled, "cancelled")
}
fn write_file(path: &str, titles: &[String], rows: &[RowAnnotations], sample_rate: f64, written: &AtomicU64) -> Result<(), PxError> {
    let part = format!("{path}.part");
    let failed = |e: std::io::Error| PxError::new(PxErrorCode::ExportFailed, format!("{part}: {e}"));
    let run = || -> Result<(), PxError> {
        let file = std::fs::File::create(&part).map_err(failed)?;
        let mut out = std::io::BufWriter::new(file);
        writeln!(out, "{}", header(titles)).map_err(failed)?;
        for (i, line) in merge(rows).iter().enumerate() {
            if CANCEL.load(Ordering::SeqCst) {
                return Err(cancelled());
            }
            writeln!(out, "{}", format_line(i + 1, line, sample_rate)).map_err(failed)?;
            written.fetch_add(line.cells.iter().filter(|c| c.is_some()).count() as u64, Ordering::Relaxed);
        }
        out.flush().map_err(failed)?;
        drop(out);
        std::fs::rename(&part, path).map_err(|e| PxError::new(PxErrorCode::ExportFailed, format!("{path}: {e}")))
    };
    let result = run();
    if result.is_err() {
        let _ = std::fs::remove_file(&part);
    }
    result
}
#[cfg(test)]
mod tests {
    use super::*;
    fn row(items: &[(u64, &str)]) -> RowAnnotations {
        items.iter().map(|(s, t)| (*s, t.to_string())).collect()
    }
    #[test]
    fn rows_merge_by_start_sample() {
        let a = row(&[(10, "A1"), (30, "A2"), (30, "A3")]);
        let b = row(&[(10, "B1"), (20, "B2")]);
        let lines = merge(&[a, b]);
        let got: Vec<(u64, Vec<Option<&str>>)> =
            lines.iter().map(|l| (l.start, l.cells.iter().map(|c| c.as_deref()).collect())).collect();
        assert_eq!(
            got,
            vec![
                (10, vec![Some("A1"), Some("B1")]),
                (20, vec![None, Some("B2")]),
                // Two of one row at one sample: one line each (PXTOOL).
                (30, vec![Some("A2"), None]),
                (30, vec![Some("A3"), None]),
            ]
        );
        assert!(merge(&[]).is_empty());
        assert!(merge(&[row(&[])]).is_empty());
    }
    #[test]
    fn cells_are_csv_escaped() {
        assert_eq!(escape("plain"), "plain");
        assert_eq!(escape("a,b"), "\"a,b\"");
        assert_eq!(escape("say \"hi\""), "\"say \"\"hi\"\"\"");
        assert_eq!(escape("two\nlines"), "\"two\nlines\"");
        assert_eq!(header(&["TX".into(), "Data, bits".into()]), "Id,Time[ns],TX,\"Data, bits\"");
    }
    #[test]
    fn lines_have_the_time_in_ns_with_two_decimals() {
        let line = Line { start: 3, cells: vec![Some("0x55".into()), None, Some("a,b".into())] };
        assert_eq!(format_line(7, &line, 3e6), "7,1000.00,0x55,,\"a,b\"");
        assert_eq!(format_line(1, &Line { start: 1, cells: vec![None] }, 3e9), "1,0.33,");
    }
}
