//! Importing files of the 13 libsigrok input formats, PXTOOL's "Import"
//! menu: each opens in a new session that becomes the active one, a DSView
//! CSV export is switched to csv with its header's values, and a failure
//! creates nothing. One test, because the core is one per process.
use futures_executor::block_on;
use pxstudio_core::{
    api,
    error::PxErrorCode,
    model::{ExportOptionKind, ExportOptionValue, SessionInfo},
};

fn scratch(name: &str, bytes: &[u8]) -> String {
    let dir = std::env::temp_dir().join(format!("pxstudio-core-import-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let path = dir.join(name);
    std::fs::write(&path, bytes).unwrap();
    path.to_string_lossy().into_owned()
}

fn number(id: &str, v: f64) -> ExportOptionValue {
    ExportOptionValue { id: id.into(), number_value: Some(v), ..Default::default() }
}
fn text(id: &str, v: &str) -> ExportOptionValue {
    ExportOptionValue { id: id.into(), text_value: Some(v.into()), ..Default::default() }
}
fn flag(id: &str, v: bool) -> ExportOptionValue {
    ExportOptionValue { id: id.into(), bool_value: Some(v), ..Default::default() }
}

fn u32le(d: &mut Vec<u8>, v: u32) {
    d.extend_from_slice(&v.to_le_bytes());
}
fn u64le(d: &mut Vec<u8>, v: u64) {
    d.extend_from_slice(&v.to_le_bytes());
}
fn f64le(d: &mut Vec<u8>, v: f64) {
    d.extend_from_slice(&v.to_le_bytes());
}

/// An 8 MiB LA8 sample block and its 5-byte trailer; the sample rate is
/// the module's default option (100 MHz).
fn chronovu() -> Vec<u8> {
    let mut d = vec![0xffu8; 8 * 1024 * 1024];
    d[0] = 0;
    d.extend_from_slice(&[99, 0, 0, 0, 0]);
    d
}
fn isf() -> Vec<u8> {
    let mut d = b"NR_PT 3;YOFF 0;YZERO 0;YMULT 1;XINCR 0.5;BYT_NR 1;BYT_OR LSB;BN_FMT RI;ENCDG BIN;WFID \"CH1,DC\";CURVE #13"
        .to_vec();
    d.extend_from_slice(&[0, 1, 2]);
    d
}
fn logicport() -> Vec<u8> {
    let s = "Version\x111.2\x11123\x11 CAUTION: Do not change the contents of this file.\r\n\
             SampleData\x111\x112\r\n{\r\nD0,Count\r\n0,1\r\n1,1\r\n}\r\n\
             AcquiredSamplePeriod\x111e-6\r\nAcquiredChannelList\x11True\r\n\
             InvertedChannelList\x11False\r\nSignals\x11D0\r\nNotesString/\x11\r\n\x11/\r\n";
    s.as_bytes().to_vec()
}
fn saleae() -> Vec<u8> {
    let mut d = b"<SALEAE>".to_vec();
    u32le(&mut d, 0);
    u32le(&mut d, 0);
    u32le(&mut d, 0);
    for v in [0.0, 4e-6] {
        f64le(&mut d, v);
    }
    u64le(&mut d, 3);
    for v in [1e-6, 2e-6, 3e-6] {
        f64le(&mut d, v);
    }
    d
}
fn trace32() -> Vec<u8> {
    let mut d = vec![0u8; 0x50];
    d[..29].copy_from_slice(b"trace32 power integrator data");
    d[0x20] = 0x01;
    d[0x36] = 0x08;
    d[0x38] = 28;
    d[0x3c] = 0x02;
    d[0x40] = 0x02;
    let mut first = vec![0u8; 28];
    first[0x08] = 0x01;
    let mut second = vec![0u8; 28];
    second[0x00] = 0x01;
    d.extend(first);
    d.extend(second);
    d
}
/// A Sigma Test File with one record of 448 samples on A0, stored as an
/// LZO1X literal run (a valid stream any LZO1X decompressor reads).
fn stf() -> Vec<u8> {
    let mut raw = Vec::new();
    u32le(&mut raw, 0);
    u32le(&mut raw, 1);
    u64le(&mut raw, 0);
    u64le(&mut raw, 447);
    u64le(&mut raw, 448);
    for cluster in 0..64u64 {
        u64le(&mut raw, cluster * 7);
    }
    for i in 0..448u32 {
        raw.extend_from_slice(&((i & 1) as u16).to_le_bytes());
    }
    assert_eq!(raw.len(), 1440);
    // LZO1X: a first literal run of more than 238 bytes is 0x00, then
    // (len - 3 - 15) as 0x00 bytes of 255 plus a final byte, then the end
    // marker 0x11 0x00 0x00.
    let mut lzo = vec![0u8];
    let mut rest = raw.len() - 18;
    while rest > 255 {
        lzo.push(0);
        rest -= 255;
    }
    lzo.push(rest as u8);
    lzo.extend_from_slice(&raw);
    lzo.extend_from_slice(&[0x11, 0, 0]);
    let mut d = b"Sigma Test File\0".to_vec();
    d.extend_from_slice(b"TestFirstTS=0\r\nTestLengthTS=447\r\n");
    d.extend_from_slice(b"Sigma.ClockSource=ClockScheme=0;Period=1\r\n");
    d.extend_from_slice(b"Sigma.SigmaInputs=A0\r\n");
    d.extend_from_slice(b"Traces.Traces=Type=Input:Caption=D0:Input0=0\r\n");
    d.push(0);
    u32le(&mut d, lzo.len() as u32);
    u32le(&mut d, crc32(&lzo));
    d.extend(lzo);
    u32le(&mut d, 0xffff_ffff);
    u32le(&mut d, 0);
    d
}
fn crc32(data: &[u8]) -> u32 {
    let mut crc = !0u32;
    for &b in data {
        crc ^= u32::from(b);
        for _ in 0..8 {
            crc = if crc & 1 != 0 { (crc >> 1) ^ 0xedb8_8320 } else { crc >> 1 };
        }
    }
    !crc
}
const VCD: &str = "$timescale 1 us $end\n$scope module test $end\n$var wire 1 ! flag $end\n\
                   $upscope $end\n$enddefinitions $end\n#0\n0!\n#1\n1!\n#2\n0!\n";
const DSVIEW_CSV: &str = "; Channels (2/2)\n; Sample rate: 1 MHz\n; Sample count: 4 Samples\n\
                          Time(s), D0, D1\n0,0,0\n1e-06,1,1\n2e-06,0,0\n3e-06,1,1\n";

struct Case {
    format: &'static str,
    name: &'static str,
    bytes: Vec<u8>,
    options: Vec<ExportOptionValue>,
    channels: usize,
    rate: f64,
    samples: f64,
}

async fn active() -> SessionInfo {
    api::sessions().await.unwrap().into_iter().find(|s| s.active).expect("an active session")
}

#[test]
fn imports_each_format_into_a_new_session() {
    block_on(async {
        let first = active().await;

        // ---- the formats, in PXTOOL's menu order, with their options ----
        let formats = api::import_formats().await.unwrap();
        let ids: Vec<&str> = formats.iter().map(|f| f.id.as_str()).collect();
        assert_eq!(
            ids,
            [
                "binary", "chronovu-la8", "csv", "isf", "logicport", "null", "protocoldata", "raw_analog", "saleae",
                "stf", "trace32_ad", "vcd", "wav"
            ]
        );
        let option = |format: &str, id: &str| {
            formats.iter().find(|f| f.id == format).unwrap().options.iter().find(|o| o.id == id).cloned().unwrap()
        };
        let word = option("saleae", "wordsize");
        assert_eq!(word.kind, ExportOptionKind::Choice, "{word:?}");
        assert_eq!(word.choices, ["8", "16", "32", "64"]);
        assert_eq!(word.text_default.as_deref(), Some("8"));
        let skip = option("vcd", "skip");
        assert_eq!(skip.kind, ExportOptionKind::Text, "{skip:?}");
        assert_eq!(skip.text_default.as_deref(), Some("18446744073709551615"));
        assert_eq!(option("binary", "numchannels").kind, ExportOptionKind::Number);
        assert_eq!(option("csv", "header").kind, ExportOptionKind::Bool);
        assert_eq!(option("raw_analog", "format").kind, ExportOptionKind::Choice);
        assert!(formats.iter().find(|f| f.id == "null").unwrap().options.is_empty());
        assert_eq!(formats.iter().find(|f| f.id == "vcd").unwrap().extensions, ["vcd"]);

        // ---- a sample file of each format ----
        let cases = vec![
            Case {
                format: "binary",
                name: "logic.bin",
                bytes: vec![0x00, 0xff, 0x00, 0xff, 0x00, 0xff, 0x00, 0xff],
                options: vec![number("numchannels", 8.0), text("samplerate", "1000000")],
                channels: 8,
                rate: 1e6,
                samples: 8.0,
            },
            Case {
                format: "chronovu-la8",
                name: "capture.kdt",
                bytes: chronovu(),
                options: vec![],
                channels: 8,
                rate: 1e8,
                samples: 8388608.0,
            },
            // A CSV that is not a DSView export: as in PXTOOL, the importer's
            // plan has no sample count for it (the session keeps 1 sample) and
            // only cross data (dsview_cross_data) reaches the session. The
            // DSView export below is the full check.
            Case {
                format: "csv",
                name: "plain.csv",
                bytes: b"0\n1\n3\n2\n".to_vec(),
                options: vec![
                    number("single_column", 1.0),
                    number("logic_channels", 2.0),
                    text("single_format", "hex"),
                    flag("header", false),
                    text("samplerate", "1000000"),
                    flag("dsview_cross_data", true),
                ],
                channels: 2,
                rate: 1e6,
                samples: 0.0,
            },
            Case { format: "isf", name: "wave.isf", bytes: isf(), options: vec![], channels: 1, rate: 2.0, samples: 3.0 },
            Case {
                format: "logicport",
                name: "capture.lpf",
                bytes: logicport(),
                options: vec![],
                channels: 0,
                rate: 1e6,
                samples: 2.0,
            },
            Case {
                format: "protocoldata",
                name: "uart.bin",
                bytes: vec![0x41],
                options: vec![text("protocol", "uart")],
                channels: 0,
                rate: 1e6,
                samples: 0.0,
            },
            Case {
                format: "raw_analog",
                name: "analog.raw",
                bytes: vec![0x00, 0x80, 0xff],
                options: vec![number("numchannels", 1.0), text("samplerate", "1234"), text("format", "U8 (0..255)")],
                channels: 1,
                rate: 1234.0,
                samples: 3.0,
            },
            Case {
                format: "saleae",
                name: "logic.logic",
                bytes: saleae(),
                options: vec![
                    text("format", "logic2-digital"),
                    flag("changed", false),
                    text("wordsize", "8"),
                    text("samplerate", "1000000"),
                ],
                channels: 0,
                rate: 1e6,
                samples: 3.0,
            },
            Case { format: "stf", name: "capture.stf", bytes: stf(), options: vec![], channels: 0, rate: 0.0, samples: 448.0 },
            Case {
                format: "trace32_ad",
                name: "capture.ad",
                bytes: trace32(),
                options: vec![],
                channels: 0,
                rate: 0.0,
                samples: 1.0,
            },
            Case {
                format: "vcd",
                name: "wave.vcd",
                bytes: VCD.as_bytes().to_vec(),
                options: vec![number("numchannels", 1.0), text("skip", "0"), text("samplerate_overwrite", "1000000")],
                channels: 1,
                rate: 1e6,
                samples: 2.0,
            },
            // The analog snapshot's ring count wraps to 0 when a file fills it
            // exactly (as WAV does), so its sample count is not checked here;
            // pxcore_import checks the snapshot holds all 1024.
            Case { format: "wav", name: "tone.wav", bytes: wav(1024), options: vec![], channels: 1, rate: 8000.0, samples: 0.0 },
        ];
        let mut count = api::sessions().await.unwrap().len();
        for case in cases {
            let path = scratch(case.name, &case.bytes);
            let id = api::import_file(path.clone(), case.format.into(), case.options)
                .await
                .unwrap_or_else(|e| panic!("{}: {e:?}", case.format));
            count += 1;
            let list = api::sessions().await.unwrap();
            assert_eq!(list.len(), count, "{}: {list:?}", case.format);
            let s = active().await;
            assert_eq!(s.id, id, "{}", case.format);
            assert_eq!(s.kind, "file", "{}: {s:?}", case.format);
            assert_eq!(s.path, path, "{}", case.format);
            let base = case.name.rsplit_once('.').unwrap().0;
            assert_eq!(s.title, base, "{}: the tab is named after the file", case.format);
            let status = api::capture_status().await.unwrap();
            assert!(s.have_data, "{}: {s:?} {status:?} {:?}", case.format, api::traces().await);
            assert!(status.have_data, "{}: {status:?}", case.format);
            if case.rate > 0.0 {
                assert_eq!(status.sample_rate, case.rate, "{}: {status:?}", case.format);
            }
            if case.samples > 0.0 {
                assert!(status.samples >= case.samples, "{}: {status:?}", case.format);
            }
            let traces = api::traces().await.unwrap();
            if case.channels > 0 {
                assert_eq!(traces.len(), case.channels, "{}: {traces:?}", case.format);
            } else {
                assert!(!traces.is_empty(), "{}", case.format);
            }
        }

        // ---- a DSView CSV export, chosen as vcd, is read as csv ----
        let csv = scratch("dsview.csv", DSVIEW_CSV.as_bytes());
        let plan = api::import_plan(csv.clone(), "vcd".into()).await.unwrap();
        assert_eq!(plan.format_id, "csv", "{plan:?}");
        let preset = |id: &str| plan.options.iter().find(|o| o.id == id).cloned();
        assert_eq!(preset("samplerate"), Some(text("samplerate", "1000000")), "{plan:?}");
        assert_eq!(preset("logic_channels"), Some(number("logic_channels", 2.0)), "{plan:?}");
        assert_eq!(preset("first_column"), Some(number("first_column", 2.0)), "{plan:?}");
        assert_eq!(preset("dsview_cross_data"), Some(flag("dsview_cross_data", true)), "{plan:?}");
        let plain = api::import_plan(scratch("other.vcd", VCD.as_bytes()), "vcd".into()).await.unwrap();
        assert_eq!(plain.format_id, "vcd");
        assert!(plain.options.is_empty(), "{plain:?}");
        api::import_file(csv, plan.format_id.clone(), plan.options.clone()).await.expect("DSView CSV");
        count += 1;
        let status = api::capture_status().await.unwrap();
        assert_eq!(status.sample_rate, 1e6, "{status:?}");
        assert_eq!(status.samples, 4.0, "{status:?}");
        assert_eq!(api::traces().await.unwrap().len(), 2);
        let before = active().await;

        // ---- failures create nothing and keep the active session ----
        let fails = |e: pxstudio_core::error::PxError, code: PxErrorCode, message: &str| {
            assert_eq!(e.code, code, "{e:?}");
            assert!(e.message.contains(message), "{e:?}");
        };
        let bin = scratch("bad.bin", &[0, 1, 2, 3]);
        fails(
            api::import_file(bin.clone(), "binary".into(), vec![text("samplerate", "12x")]).await.unwrap_err(),
            PxErrorCode::InvalidRequest,
            "samplerate",
        );
        fails(
            api::import_file(bin.clone(), "saleae".into(), vec![text("wordsize", "12")]).await.unwrap_err(),
            PxErrorCode::InvalidRequest,
            "wordsize",
        );
        fails(
            api::import_file("/no/such/file.csv".into(), "csv".into(), vec![]).await.unwrap_err(),
            PxErrorCode::LoadFailed,
            "import:openFailed",
        );
        fails(
            api::import_file(bin.clone(), "no-such-format".into(), vec![]).await.unwrap_err(),
            PxErrorCode::LoadFailed,
            "import:unsupportedFormat",
        );
        fails(
            api::import_file(bin.clone(), "null".into(), vec![]).await.unwrap_err(),
            PxErrorCode::LoadFailed,
            "import:noDevice",
        );
        let garbage = scratch("garbage.isf", b"this is not a waveform file at all");
        let e = api::import_file(garbage, "isf".into(), vec![]).await.unwrap_err();
        assert_eq!(e.code, PxErrorCode::LoadFailed, "{e:?}");
        assert!(e.message.starts_with("import:"), "{e:?}");
        let list = api::sessions().await.unwrap();
        assert_eq!(list.len(), count, "{list:?}");
        assert_eq!(active().await.id, before.id);
        assert_eq!(api::capture_status().await.unwrap().samples, 4.0, "the active session keeps its data");
        assert!(list.iter().any(|s| s.id == first.id));
    });
}
/// A mono 16-bit PCM WAV of `n` samples at 8 kHz.
fn wav(n: u32) -> Vec<u8> {
    let mut d = b"RIFF".to_vec();
    u32le(&mut d, 36 + n * 2);
    d.extend_from_slice(b"WAVEfmt ");
    u32le(&mut d, 16);
    d.extend_from_slice(&[1, 0, 1, 0]);
    u32le(&mut d, 8000);
    u32le(&mut d, 16000);
    d.extend_from_slice(&[2, 0, 16, 0]);
    d.extend_from_slice(b"data");
    u32le(&mut d, n * 2);
    for i in 0..n {
        d.extend_from_slice(&(((i % 64) as i16 - 32) * 512).to_le_bytes());
    }
    d
}
