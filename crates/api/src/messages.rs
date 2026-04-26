use core::fmt;

use bytes::{Buf, BufMut, Bytes};
use serde::{Deserialize, Serialize};
use tracing::warn;

use types::gamepad::GamepadType;

#[derive(Debug)]
pub enum DecodeError {
    /// Magic was valid, but the body failed to deserialize.
    Serde(serde_json::Error),

    /// Magic was read, but could not be resolved to a known message type.
    /// The remainder of the body is included.
    InvalidMagic(u32, Bytes),

    /// There wasn't enough data in the message to read a magic.
    Truncated,
}

impl From<serde_json::Error> for DecodeError {
    fn from(value: serde_json::Error) -> Self {
        Self::Serde(value)
    }
}

impl fmt::Display for DecodeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{self:?}")
    }
}

/// A message sent from the client to the server over the websockets API.
#[derive(Debug)]
pub enum ClientMsg {
    ConnectGamepad(ConnectGamepad),
    SubmitCommand(SubmitCommand),
    Success(Success),
}

impl ClientMsg {
    pub fn encode(&self, buf: impl BufMut) {
        if let Err(e) = self.try_encode(buf) {
            warn!("Failed to encode client message. (error: '{e}', value: '{self:?}')")
        }
    }

    pub fn try_encode(&self, mut buf: impl BufMut) -> Result<(), serde_json::Error> {
        match self {
            Self::ConnectGamepad(v) => {
                buf.put_u32_le(ConnectGamepad::MAGIC);
                serde_json::to_writer(buf.writer(), v)?;
            }
            Self::SubmitCommand(v) => {
                buf.put_u32_le(SubmitCommand::MAGIC);
                serde_json::to_writer(buf.writer(), v)?;
            }
            Self::Success(v) => {
                buf.put_u32_le(Success::MAGIC);
                serde_json::to_writer(buf.writer(), v)?;
            }
        }
        Ok(())
    }

    pub fn decode(mut data: impl Buf) -> Result<Self, DecodeError> {
        let Ok(magic) = data.try_get_u32_le() else {
            return Err(DecodeError::Truncated);
        };

        Ok(match magic {
            ConnectGamepad::MAGIC => Self::ConnectGamepad(serde_json::from_reader(data.reader())?),
            Success::MAGIC => Self::Success(serde_json::from_reader(data.reader())?),
            _ => {
                return Err(DecodeError::InvalidMagic(
                    magic,
                    data.copy_to_bytes(data.remaining()),
                ));
            }
        })
    }
}

/// Sent from client to server to inform intent to connect a remote device
/// to a local emulated device, creating one if possible or necessary.
#[derive(Serialize, Deserialize, Debug)]
pub struct ConnectGamepad {
    /// The type of gamepad that will be created.
    /// If unsupported, or unknown, just use XBox360.
    pub ty: GamepadType,

    /// ID given by the client to identify the request.
    /// Will be returned when a response is sent.
    pub req_id: u32,
}

impl ConnectGamepad {
    /// u32 used to identify a message of this type.
    pub const MAGIC: u32 = 0xAB42_8871;
}

/// Sent from a client to the server to submit a command.
/// Servers dont respond to command directly. They are just
/// passed through to listeners.
#[derive(Serialize, Deserialize, Debug)]
pub struct SubmitCommand {
    /// The command as a string.
    pub text: String,
}

impl SubmitCommand {
    /// u32 used to identify a message of this type.
    pub const MAGIC: u32 = 0x881C_8E66;
}

/// A message sent from the server to the client over the websockets API.
#[derive(Debug)]
pub enum ServerMsg {
    Error(Error),
    Success(Success),
}

impl ServerMsg {
    pub fn encode_into(&self, buf: impl BufMut) {
        if let Err(e) = self.try_encode(buf) {
            warn!("Failed to encode server message. (error: '{e}', value: '{self:?}')")
        }
    }

    pub fn try_encode(&self, mut buf: impl BufMut) -> Result<(), serde_json::Error> {
        match self {
            Self::Error(v) => {
                buf.put_u32_le(Error::MAGIC);
                serde_json::to_writer(buf.writer(), v)?;
            }
            Self::Success(v) => {
                buf.put_u32_le(Success::MAGIC);
                serde_json::to_writer(buf.writer(), v)?;
            }
        }
        Ok(())
    }

    pub fn decode(mut data: impl Buf) -> Result<Self, DecodeError> {
        let Ok(magic) = data.try_get_u32_le() else {
            return Err(DecodeError::Truncated);
        };

        Ok(match magic {
            Error::MAGIC => Self::Error(serde_json::from_reader(data.reader())?),
            Success::MAGIC => Self::Success(serde_json::from_reader(data.reader())?),
            _ => {
                return Err(DecodeError::InvalidMagic(
                    magic,
                    data.copy_to_bytes(data.remaining()),
                ));
            }
        })
    }
}

/// Sent to acknowledge successful execution of a request.
/// May be sent by either the client or server.
#[derive(Serialize, Deserialize, Debug)]
pub struct Success {
    /// The ID that was assigned as a result of the operation.
    pub assigned_id: u32,

    /// The ID of the request.
    pub req_id: u32,
}

impl Success {
    pub const MAGIC: u32 = 0x77A1_3817;
}

/// Sent to indicate an error occurred, which may
/// or may not be associated with a request, and may
/// or may not be fatal.
#[derive(Serialize, Deserialize)]
pub struct Error {
    /// A short, human-readable explanation of the error.
    /// This is what should be displayed to the user.
    pub short: String,

    /// A longer explanation of the error for advanced users
    /// or for bug reports, etc.
    pub long: Option<String>,

    /// The request for which the error occurred, if any.
    pub req_id: Option<u32>,

    /// What kind of error occurred?
    pub kind: ErrorKind,

    /// Whether the error was fatal.
    pub fatal: bool,
}

impl Error {
    /// u32 used to identify a message of this type.
    pub const MAGIC: u32 = 0xD6F1_6BA1;

    pub fn new(short: impl Into<String>) -> Self {
        Self {
            short: short.into(),
            kind: ErrorKind::Unknown,
            long: None,
            req_id: None,
            fatal: false,
        }
    }

    pub fn kind(mut self, kind: ErrorKind) -> Self {
        self.kind = kind;
        self
    }

    pub fn dc(self) -> Self {
        self.kind(ErrorKind::Disconnected)
    }

    pub fn violated(self) -> Self {
        self.kind(ErrorKind::ProtocolViolation)
    }

    pub fn limit_exceeded(self) -> Self {
        self.kind(ErrorKind::LimitExceeded)
    }

    pub fn unprocessable(self) -> Self {
        self.kind(ErrorKind::Unprocessable)
    }

    pub fn fatal(mut self) -> Self {
        self.fatal = true;
        self
    }

    pub fn long(mut self, long: impl ToString) -> Self {
        self.long = Some(long.to_string());
        self
    }

    pub fn req(mut self, id: u32) -> Self {
        self.req_id = Some(id);
        self
    }
}

impl fmt::Debug for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(
            f,
            "Error(short = '{}', long = '{:?}', fatal={})",
            &self.short, &self.long, self.fatal
        )
    }
}

#[derive(Copy, Clone, Eq, PartialEq, Debug, Hash, Serialize, Deserialize)]
pub enum ErrorKind {
    Unknown = 0,
    Disconnected = 1,
    ProtocolViolation = 2,
    LimitExceeded = 3,
    Unprocessable = 4,
}
