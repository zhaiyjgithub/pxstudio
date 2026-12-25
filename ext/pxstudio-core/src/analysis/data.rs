//! What the bridge's reading functions return, as plain data.
use crate::ffi::ffi;
/// One run of a logic channel: the level that starts at `sample`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Run {
    pub sample: u64,
    pub level: bool,
}
/// The runs of a logic channel in a range: the level at the range's first sample,
/// then each edge with the level after it.
#[derive(Debug, Clone, PartialEq)]
pub struct LogicRuns {
    pub runs: Vec<Run>,
    /// An edge follows the last run, at `next_sample`.
    pub more: bool,
    pub next_sample: u64,
    /// Samples in the capture.
    pub sample_count: u64,
    pub sample_rate: f64,
}
impl From<ffi::LogicRunsRaw> for LogicRuns {
    fn from(r: ffi::LogicRunsRaw) -> Self {
        Self {
            runs: r.runs.iter().map(|x| Run { sample: x.sample, level: x.level }).collect(),
            more: r.more,
            next_sample: r.next_sample,
            sample_count: r.sample_count,
            sample_rate: r.samplerate,
        }
    }
}
/// Which kind of channel an [`AnalogBlock`] was read from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AnalogKind {
    /// Oscilloscope: values in mV.
    Dso,
    /// Analog: values in the channel's own unit.
    Analog,
}
/// An analog or oscilloscope channel in blocks of `step` samples: the lowest,
/// highest and mean value of each. Block `i` starts at `start + i * step`.
#[derive(Debug, Clone, PartialEq)]
pub struct AnalogBlock {
    pub kind: AnalogKind,
    pub sample_count: u64,
    pub sample_rate: f64,
    pub step: u64,
    pub min: Vec<f64>,
    pub max: Vec<f64>,
    pub avg: Vec<f64>,
}
impl From<ffi::AnalogBlockRaw> for AnalogBlock {
    fn from(r: ffi::AnalogBlockRaw) -> Self {
        Self {
            kind: if r.kind == 1 { AnalogKind::Dso } else { AnalogKind::Analog },
            sample_count: r.sample_count,
            sample_rate: r.samplerate,
            step: r.step,
            min: r.min,
            max: r.max,
            avg: r.avg,
        }
    }
}
