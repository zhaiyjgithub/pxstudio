//! `PxError { code, message }` (design §5.1), with `code` from
//! `pv::api::ErrorCode`.

use std::fmt;

use nsh_core::prelude::*;

/// What failed, as `pv::api::ErrorCode` names it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PropEnum)]
pub enum PxErrorCode {
    /// The request is malformed (an argument out of range, an unknown id).
    InvalidRequest,
    /// No device is open.
    MissingDevice,
    /// The device refused the operation.
    DeviceError,
    /// The device went away.
    DeviceDisconnected,
    /// A capture is running.
    CaptureInProgress,
    /// No capture is running.
    CaptureNotStarted,
    /// There is no captured data.
    NoData,
    /// No decoder has that id.
    DecoderNotFound,
    /// The decoder failed.
    DecoderError,
    /// No channel has that index.
    ChannelNotFound,
    /// The device has no such setting.
    ConfigNotSupported,
    /// The setting's value is not accepted.
    ConfigInvalid,
    /// Exporting failed.
    ExportFailed,
    /// Saving failed.
    SaveFailed,
    /// Loading a file failed.
    LoadFailed,
    /// Out of memory.
    OutOfMemory,
    /// A fault in the core or the bridge.
    InternalError,
    /// The session is busy with another operation (saving, decoding).
    SessionBusy,
    /// The operation is not valid in the session's current state.
    InvalidState,
    /// The user cancelled a save or export (not a core error code).
    Cancelled,
}

impl PxErrorCode {
    /// From `pv::api::ErrorCode`'s value.
    pub fn from_raw(code: i32) -> Self {
        use PxErrorCode::*;
        match code {
            1 => InvalidRequest,
            2 => MissingDevice,
            3 => DeviceError,
            4 => DeviceDisconnected,
            5 => CaptureInProgress,
            6 => CaptureNotStarted,
            7 => NoData,
            8 => DecoderNotFound,
            9 => DecoderError,
            10 => ChannelNotFound,
            11 => ConfigNotSupported,
            12 => ConfigInvalid,
            13 => ExportFailed,
            14 => SaveFailed,
            15 => LoadFailed,
            16 => OutOfMemory,
            18 => SessionBusy,
            19 => InvalidState,
            _ => InternalError,
        }
    }

    /// The camel-case name TSX sees as `error.code`.
    pub fn name(self) -> &'static str {
        use PxErrorCode::*;
        match self {
            InvalidRequest => "invalidRequest",
            MissingDevice => "missingDevice",
            DeviceError => "deviceError",
            DeviceDisconnected => "deviceDisconnected",
            CaptureInProgress => "captureInProgress",
            CaptureNotStarted => "captureNotStarted",
            NoData => "noData",
            DecoderNotFound => "decoderNotFound",
            DecoderError => "decoderError",
            ChannelNotFound => "channelNotFound",
            ConfigNotSupported => "configNotSupported",
            ConfigInvalid => "configInvalid",
            ExportFailed => "exportFailed",
            SaveFailed => "saveFailed",
            LoadFailed => "loadFailed",
            OutOfMemory => "outOfMemory",
            InternalError => "internalError",
            SessionBusy => "sessionBusy",
            InvalidState => "invalidState",
            Cancelled => "cancelled",
        }
    }
}

/// An error of the core. TSX gets an `Error` whose `code` is the
/// [`PxErrorCode`] name (`"decoderNotFound"`) and whose `message` is for
/// people; map `code` to localized text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PxError {
    /// What failed.
    pub code: PxErrorCode,
    /// A description for logs and developers.
    pub message: String,
}

impl PxError {
    /// An error with `code` and `message`.
    pub fn new(code: PxErrorCode, message: impl Into<String>) -> Self {
        Self { code, message: message.into() }
    }

    /// An `InvalidRequest` error.
    pub fn invalid(message: impl Into<String>) -> Self {
        Self::new(PxErrorCode::InvalidRequest, message)
    }

    /// From a C++ exception thrown by the adapter: `"<code>\x1f<message>"`
    /// (`cpp/bridge.cpp`, `fail()`), or any other text as an internal error.
    pub fn from_cxx(e: &cxx::Exception) -> Self {
        let what = e.what();
        match what.split_once('\u{1f}') {
            Some((code, message)) => match code.parse::<i32>() {
                Ok(code) => Self::new(PxErrorCode::from_raw(code), message),
                Err(_) => Self::new(PxErrorCode::InternalError, what),
            },
            None => Self::new(PxErrorCode::InternalError, what),
        }
    }
}

impl From<cxx::Exception> for PxError {
    fn from(e: cxx::Exception) -> Self {
        Self::from_cxx(&e)
    }
}

impl fmt::Display for PxError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.code.name(), self.message)
    }
}

impl std::error::Error for PxError {}

impl From<PxError> for JsError {
    fn from(e: PxError) -> Self {
        JsError::Error(e.message).with_code(e.code.name())
    }
}
