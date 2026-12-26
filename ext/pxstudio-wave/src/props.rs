//! The renderer's props as TSX sends them (JSON), parsed once per change.

use nsh_core::JsonValue;
use serde::Deserialize;

/// A color as the GPU takes it: sRGB-encoded, premultiplied alpha.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Color(pub [f32; 4]);

impl Color {
    /// From straight (not premultiplied) sRGB components, 0..1.
    pub fn rgba(r: f32, g: f32, b: f32, a: f32) -> Self {
        Color([r * a, g * a, b * a, a])
    }

    /// `#rgb`, `#rgba`, `#rrggbb` or `#rrggbbaa` (what `token()` gives).
    pub fn parse(text: &str) -> Option<Self> {
        let hex = text.trim().strip_prefix('#')?;
        let digits: Vec<u8> = hex
            .chars()
            .map(|c| c.to_digit(16).map(|d| d as u8))
            .collect::<Option<_>>()?;
        let (r, g, b, a) = match digits.len() {
            3 => (digits[0] * 17, digits[1] * 17, digits[2] * 17, 255),
            4 => (digits[0] * 17, digits[1] * 17, digits[2] * 17, digits[3] * 17),
            6 => (digits[0] << 4 | digits[1], digits[2] << 4 | digits[3], digits[4] << 4 | digits[5], 255),
            8 => (
                digits[0] << 4 | digits[1],
                digits[2] << 4 | digits[3],
                digits[4] << 4 | digits[5],
                digits[6] << 4 | digits[7],
            ),
            _ => return None,
        };
        Some(Self::rgba(r as f32 / 255.0, g as f32 / 255.0, b as f32 / 255.0, a as f32 / 255.0))
    }

    /// The same color at `alpha` times its opacity.
    pub fn alpha(self, alpha: f32) -> Self {
        let [r, g, b, a] = self.0;
        Color([r * alpha, g * alpha, b * alpha, a * alpha])
    }

    /// Straight 8-bit components (for text).
    pub fn straight_u8(self) -> [u8; 4] {
        let [r, g, b, a] = self.0;
        let un = |c: f32| if a > 0.0 { (c / a).clamp(0.0, 1.0) } else { 0.0 };
        [
            (un(r) * 255.0).round() as u8,
            (un(g) * 255.0).round() as u8,
            (un(b) * 255.0).round() as u8,
            (a.clamp(0.0, 1.0) * 255.0).round() as u8,
        ]
    }

    /// `self` drawn over the opaque color `under`.
    pub fn over(self, under: Color) -> Color {
        let [r, g, b, a] = self.0;
        let [ur, ug, ub, ua] = under.0;
        Color([r + ur * (1.0 - a), g + ug * (1.0 - a), b + ub * (1.0 - a), a + ua * (1.0 - a)])
    }
}

/// The colors the theme gives (`palette` prop): TSX resolves them with
/// `token()` from the theme's waveform tokens.
#[derive(Debug, Clone, PartialEq)]
pub struct Palette {
    /// `wave-bg`
    pub bg: Color,
    /// `wave-grid`
    pub grid: Color,
    /// `wave-fg`: ruler text, separators, hover line, annotation text.
    pub fg: Color,
    /// `cursor`
    pub cursor: Color,
    /// `trigger`
    pub trigger: Color,
    /// `selection`
    pub selection: Color,
    /// `decode-1` … `decode-8`: a decoder's color (its header swatch, its lanes' tint).
    pub decode: [Color; 8],
    /// `ann-1` … `ann-16`: annotation fills by type (PXTOOL's
    /// `DecodeTrace::Colours`, picked by `type % 100 % 16`).
    pub ann: [Color; 16],
    /// `ann-fg`: annotation text.
    pub ann_fg: Color,
    /// `measure`: the hover pulse measure's arrows.
    pub measure: Color,
}

impl Default for Palette {
    /// Neutral grays until the `palette` prop arrives (not a theme: TSX
    /// always sends one).
    fn default() -> Self {
        let gray = |v: f32| Color::rgba(v, v, v, 1.0);
        Palette {
            bg: gray(0.0),
            grid: gray(0.2),
            fg: gray(0.8),
            cursor: gray(0.9),
            trigger: gray(0.7),
            selection: gray(0.5).alpha(0.3),
            decode: [gray(0.6); 8],
            ann: [gray(0.6); 16],
            ann_fg: gray(0.0),
            measure: gray(0.9),
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PaletteJson {
    wave_bg: Option<String>,
    wave_grid: Option<String>,
    wave_fg: Option<String>,
    cursor: Option<String>,
    trigger: Option<String>,
    selection: Option<String>,
    decode: Option<Vec<String>>,
    ann: Option<Vec<String>>,
    ann_fg: Option<String>,
    measure: Option<String>,
}

impl Palette {
    /// From the prop's JSON: `{ waveBg, waveGrid, waveFg, cursor, trigger,
    /// selection, decode: [8], ann: [16], annFg, measure }`, colors as `#rrggbbaa`. Missing or bad
    /// entries keep the default.
    pub fn from_json(value: Option<&JsonValue>) -> Self {
        let mut p = Palette::default();
        let Some(json) = value.and_then(|v| PaletteJson::deserialize(v).ok()) else {
            return p;
        };
        let set = |slot: &mut Color, text: &Option<String>| {
            if let Some(c) = text.as_deref().and_then(Color::parse) {
                *slot = c;
            }
        };
        set(&mut p.bg, &json.wave_bg);
        set(&mut p.grid, &json.wave_grid);
        set(&mut p.fg, &json.wave_fg);
        set(&mut p.cursor, &json.cursor);
        set(&mut p.trigger, &json.trigger);
        set(&mut p.selection, &json.selection);
        set(&mut p.ann_fg, &json.ann_fg);
        set(&mut p.measure, &json.measure);
        let list = |slots: &mut [Color], list: &Option<Vec<String>>| {
            for (slot, text) in slots.iter_mut().zip(list.iter().flatten()) {
                if let Some(c) = Color::parse(text) {
                    *slot = c;
                }
            }
        };
        list(&mut p.decode, &json.decode);
        list(&mut p.ann, &json.ann);
        p
    }

    /// Whether the background is dark (PXTOOL picks the lane tint's
    /// strength by it: `channel_tint_color`).
    pub fn dark(&self) -> bool {
        let [r, g, b, _] = self.bg.straight_u8();
        (r as u32 + g as u32 + b as u32) < 3 * 128
    }
}

/// What the whole view draws (`view` prop).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum View {
    /// Lanes on the time axis.
    #[default]
    Time,
    /// The FFT spectrum on a frequency axis.
    Spectrum,
    /// The Lissajous plot of two channels.
    Xy,
}
impl View {
    /// From the prop's text: `"time"`, `"spectrum"` or `"xy"`; anything else
    /// is the time view.
    pub fn parse(value: Option<&JsonValue>) -> Self {
        match value.and_then(JsonValue::as_str) {
            Some("spectrum") => View::Spectrum,
            Some("xy") => View::Xy,
            _ => View::Time,
        }
    }
}
/// What a lane of the waveform shows.
#[derive(Debug, Clone, PartialEq)]
pub enum LaneKind {
    /// A logic channel.
    Logic { channel: i32 },
    /// One row of a decoder's annotations.
    Decode { decoder: String, row: i32 },
    /// An analog (data acquisition) or oscilloscope channel.
    Analog { channel: i32, dso: bool },
    /// The math channel (two oscilloscope channels combined) with its zero line.
    Math,
}

/// One horizontal lane: where it is (points from the view's top) and what
/// it shows. TSX lays the lanes out beside its trace headers.
#[derive(Debug, Clone, PartialEq)]
pub struct Lane {
    pub kind: LaneKind,
    pub y: f32,
    pub height: f32,
    /// The trace's color (from the trace data, not the theme); `None`:
    /// the palette's foreground.
    pub color: Option<Color>,
    /// The values at the lane's bottom and top (volts), for the value axis
    /// of an analog lane; `None`: no axis.
    pub axis: Option<(f64, f64)>,
    /// A decode lane's decoder, by order: its tint is `decode-(slot % 8 + 1)`.
    pub slot: Option<u32>,
}

#[derive(Deserialize)]
struct AxisJson {
    min: f64,
    max: f64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct LaneJson {
    kind: String,
    y: f32,
    height: f32,
    channel: Option<i32>,
    decoder: Option<String>,
    row: Option<i32>,
    color: Option<String>,
    axis: Option<AxisJson>,
    slot: Option<u32>,
}

/// From the `layout` prop: `[{ kind: "logic" | "decode" | "analog" |
/// "dso" | "math", y, height, channel?, decoder?, row?, color?, axis?: { min, max }, slot? }]`. Entries that do
/// not parse are left out.
pub fn lanes_from_json(value: Option<&JsonValue>) -> Vec<Lane> {
    let Some(JsonValue::Array(items)) = value else {
        return Vec::new();
    };
    items
        .iter()
        .filter_map(|item| {
            let l = LaneJson::deserialize(item).ok()?;
            if !(l.height > 0.0) || !l.y.is_finite() {
                return None;
            }
            let kind = match l.kind.as_str() {
                "logic" => LaneKind::Logic { channel: l.channel? },
                "decode" => LaneKind::Decode { decoder: l.decoder?, row: l.row.unwrap_or(0) },
                "analog" => LaneKind::Analog { channel: l.channel?, dso: false },
                "dso" => LaneKind::Analog { channel: l.channel?, dso: true },
                "math" => LaneKind::Math,
                _ => return None,
            };
            let axis = l.axis.filter(|a| a.min.is_finite() && a.max.is_finite() && a.max > a.min).map(|a| (a.min, a.max));
            Some(Lane { kind, y: l.y, height: l.height, color: l.color.as_deref().and_then(Color::parse), axis, slot: l.slot })
        })
        .collect()
}

/// The hover pulse measure (`pulse` prop): arrows along a logic lane's
/// middle from the edge before the pointer to the next edge, and on to the
/// edge after it (PXTOOL `Viewport::paintMeasure`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PulseMark {
    /// The lane's middle, in layout points (scrolled with the lanes).
    pub y: f32,
    /// Samples.
    pub start: f64,
    pub mid: f64,
    pub end: Option<f64>,
}

/// The annotation the protocol list selected (`annMark` prop): a triangle
/// under its box (PXTOOL `DecoderStack::set_mark_index`).
#[derive(Debug, Clone, PartialEq, Deserialize)]
pub struct AnnMark {
    pub decoder: String,
    pub start: u64,
    pub end: u64,
}

impl AnnMark {
    /// From `{ decoder, start, end }`; `null` or bad JSON is none.
    pub fn from_json(value: Option<&JsonValue>) -> Option<Self> {
        AnnMark::deserialize(value?).ok()
    }
}

#[derive(Deserialize)]
struct PulseJson {
    y: f32,
    start: f64,
    mid: f64,
    end: Option<f64>,
}

impl PulseMark {
    /// From `{ y, start, mid, end? }`; `null` or bad JSON is none.
    pub fn from_json(value: Option<&JsonValue>) -> Option<Self> {
        let p = PulseJson::deserialize(value?).ok()?;
        (p.y.is_finite() && p.start.is_finite() && p.mid.is_finite()).then_some(PulseMark {
            y: p.y,
            start: p.start,
            mid: p.mid,
            end: p.end.filter(|e| e.is_finite() && *e > p.mid),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn colors_parse_and_premultiply() {
        assert_eq!(Color::parse("#ff000080").unwrap().0, [128.0 / 255.0 * 1.0, 0.0, 0.0, 128.0 / 255.0]);
        assert_eq!(Color::parse("#fff").unwrap().0, [1.0; 4]);
        assert!(Color::parse("red").is_none());
        assert_eq!(Color::parse("#336699").unwrap().straight_u8(), [0x33, 0x66, 0x99, 255]);
    }

    #[test]
    fn layout_and_palette_parse() {
        let layout = serde_json::json!([
            { "kind": "logic", "y": 24, "height": 30, "channel": 3, "color": "#00ff00ff" },
            { "kind": "decode", "y": 60, "height": 20, "decoder": "7", "row": 1 },
            { "kind": "logic", "y": 0, "height": 0, "channel": 1 },
            { "kind": "nope", "y": 0, "height": 10 },
            { "kind": "math", "y": 90, "height": 40, "color": "#ff0000ff" },
            { "kind": "dso", "y": 0, "height": 10, "channel": 0, "axis": { "min": -2.5, "max": 2.5 } },
            { "kind": "dso", "y": 0, "height": 10, "channel": 1, "axis": { "min": 1, "max": 1 } }
        ]);
        let lanes = lanes_from_json(Some(&layout));
        assert_eq!(lanes.len(), 5);
        assert_eq!(lanes[3].axis, Some((-2.5, 2.5)));
        assert_eq!(lanes[4].axis, None);
        assert_eq!(View::parse(Some(&serde_json::json!("spectrum"))), View::Spectrum);
        assert_eq!(View::parse(Some(&serde_json::json!("xy"))), View::Xy);
        assert_eq!(View::parse(Some(&serde_json::json!("time"))), View::Time);
        assert_eq!(View::parse(Some(&serde_json::json!(3))), View::Time);
        assert_eq!(View::parse(None), View::Time);
        assert_eq!(lanes[2].kind, LaneKind::Math);
        assert_eq!((lanes[2].y, lanes[2].height), (90.0, 40.0));
        assert_eq!(lanes[0].kind, LaneKind::Logic { channel: 3 });
        assert_eq!(lanes[1].kind, LaneKind::Decode { decoder: "7".into(), row: 1 });
        let palette = Palette::from_json(Some(&serde_json::json!({ "waveBg": "#102030ff", "decode": ["#ff0000ff"] })));
        assert_eq!(palette.bg.straight_u8(), [0x10, 0x20, 0x30, 255]);
        assert_eq!(palette.decode[0].straight_u8(), [255, 0, 0, 255]);
        assert_eq!(palette.decode[1], Palette::default().decode[1]);
    }
}
