//! Where the renderer's data comes from: the core (`pxstudio_core::render`)
//! in the app, a synthetic source in the pixel tests.

pub use pxstudio_core::render::{AnalogColumns, AnnSpan, AnnSpans, Busy, LogicColumns, MathColumns, RenderView, SpectrumColumns, XyPoints, column};

/// What a frame reads. Called on the render thread; every call returns at
/// once (a busy core answers [`Busy`]).
pub trait Source: Send {
    /// The viewport to draw for the bound animated value `mix`, and whether
    /// a transition is drawing (`None`: the core has not started).
    fn displayed(&self, mix: f32) -> Option<(RenderView, bool)>;
    /// Changes whenever what is drawn may have changed.
    fn revision(&self) -> u64;
    /// The view data's sample rate (Hz; 0: none).
    fn samplerate(&self) -> Result<f64, Busy>;
    /// See [`pxstudio_core::render::logic_columns`].
    fn logic_columns(&self, channel: i32, start: f64, spc: f64, columns: u32) -> Result<Option<LogicColumns>, Busy>;
    /// See [`pxstudio_core::render::analog_columns`]. No data by default.
    fn analog_columns(&self, _channel: i32, _start: f64, _spc: f64, _columns: u32) -> Result<Option<AnalogColumns>, Busy> {
        Ok(None)
    }
    /// See [`pxstudio_core::render::math_columns`]. No data by default.
    fn math_columns(&self, _start: f64, _spc: f64, _columns: u32) -> Result<Option<MathColumns>, Busy> {
        Ok(None)
    }
    /// See [`pxstudio_core::render::spectrum`]. No data by default.
    fn spectrum(&self, _columns: u32) -> Result<Option<SpectrumColumns>, Busy> {
        Ok(None)
    }
    /// See [`pxstudio_core::render::xy_points`]. No data by default.
    fn xy_points(&self, _max_points: u32) -> Result<Option<XyPoints>, Busy> {
        Ok(None)
    }
    /// See [`pxstudio_core::render::decode_spans`].
    fn decode_spans(
        &self,
        decoder: &str,
        row: i32,
        start: f64,
        spc: f64,
        columns: u32,
        max: u32,
    ) -> Result<Option<AnnSpans>, Busy>;
    /// Calls `wake` from any thread when [`Self::revision`] changes; the
    /// registration lasts as long as the returned value.
    fn on_change(&self, wake: Box<dyn Fn() + Send + Sync>) -> Box<dyn Send>;
}

/// The app's source: the session in `pxstudio-core`.
pub struct CoreSource;

impl Source for CoreSource {
    fn displayed(&self, mix: f32) -> Option<(RenderView, bool)> {
        pxstudio_core::render::displayed(mix)
    }

    fn revision(&self) -> u64 {
        pxstudio_core::render::revision()
    }

    fn samplerate(&self) -> Result<f64, Busy> {
        pxstudio_core::render::data_info().map(|i| i.samplerate)
    }

    fn logic_columns(&self, channel: i32, start: f64, spc: f64, columns: u32) -> Result<Option<LogicColumns>, Busy> {
        pxstudio_core::render::logic_columns(channel, start, spc, columns)
    }

    fn analog_columns(&self, channel: i32, start: f64, spc: f64, columns: u32) -> Result<Option<AnalogColumns>, Busy> {
        pxstudio_core::render::analog_columns(channel, start, spc, columns)
    }

    fn math_columns(&self, start: f64, spc: f64, columns: u32) -> Result<Option<MathColumns>, Busy> {
        pxstudio_core::render::math_columns(start, spc, columns)
    }
    fn spectrum(&self, columns: u32) -> Result<Option<SpectrumColumns>, Busy> {
        pxstudio_core::render::spectrum(columns)
    }
    fn xy_points(&self, max_points: u32) -> Result<Option<XyPoints>, Busy> {
        pxstudio_core::render::xy_points(max_points)
    }
    fn decode_spans(
        &self,
        decoder: &str,
        row: i32,
        start: f64,
        spc: f64,
        columns: u32,
        max: u32,
    ) -> Result<Option<AnnSpans>, Busy> {
        pxstudio_core::render::decode_spans(decoder, row, start, spc, columns, max)
    }

    fn on_change(&self, wake: Box<dyn Fn() + Send + Sync>) -> Box<dyn Send> {
        Box::new(pxstudio_core::render::add_waker(wake))
    }
}
