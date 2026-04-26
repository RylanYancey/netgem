use bytes::{Buf, BufMut, Bytes};
use serde::{Deserialize, Serialize};
use tracing::warn;
use virtual_gamepad::GamepadType;

pub enum Error {
    /// Magic was valid, but the body failed to deserialize.
    Serde(serde_json::Error),

    /// Magic was read, but could not be resolved to a known message type.
    /// The remainder of the body is included.
    InvalidMagic(u32, Bytes),

    /// There wasn't enough data in the message to read a magic.
    Truncated,
}

impl From<serde_json::Error> for Error {
    fn from(value: serde_json::Error) -> Self {
        Self::Serde(value)
    }
}

/// A message sent from the client to the server over the websockets API.
#[derive(Debug)]
pub enum ClientMsg {
    ConnectGamepad(ConnectGamepad),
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
            Self::Success(v) => {
                buf.put_u32_le(Success::MAGIC);
                serde_json::to_writer(buf.writer(), v)?;
            }
        }
        Ok(())
    }

    pub fn decode(mut data: Bytes) -> Result<Self, Error> {
        let Ok(magic) = data.try_get_u32_le() else {
            return Err(Error::Truncated);
        };

        Ok(match magic {
            ConnectGamepad::MAGIC => Self::ConnectGamepad(serde_json::from_reader(data.reader())?),
            Success::MAGIC => Self::Success(serde_json::from_reader(data.reader())?),
            _ => return Err(Error::InvalidMagic(magic, data)),
        })
    }
}

/// Sent from client to server to inform intent to connect to a gamepad,
/// creating one if possible or necessary.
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
    /// u16 used to identify a message of this type.
    pub const MAGIC: u32 = 0xAB42_8871;
}

/// A message sent from the server to the client over the websockets API.
#[derive(Debug)]
pub enum ServerMsg {
    ProtocolViolation(ProtocolViolation),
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
            Self::ProtocolViolation(v) => {
                buf.put_u32_le(ProtocolViolation::MAGIC);
                serde_json::to_writer(buf.writer(), v)?;
            }
            Self::Success(v) => {
                buf.put_u32_le(Success::MAGIC);
                serde_json::to_writer(buf.writer(), v)?;
            }
        }
        Ok(())
    }

    pub fn decode(mut data: Bytes) -> Result<Self, Error> {
        let Ok(magic) = data.try_get_u32_le() else {
            return Err(Error::Truncated);
        };

        Ok(match magic {
            Success::MAGIC => Self::Success(serde_json::from_reader(data.reader())?),
            _ => return Err(Error::InvalidMagic(magic, data)),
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

/// Sent to indicate forced disconnection because
/// an expectation made by the remote was violated.
#[derive(Serialize, Deserialize, Debug)]
pub struct ProtocolViolation {
    /// A short, human-readable explanation of the error.
    /// This is what should be displayed to the user.
    pub short: String,

    /// A longer explanation of the error for advanced users
    /// or for bug reports, etc.
    pub long: Option<String>,
}

impl ProtocolViolation {
    pub const MAGIC: u32 = 0xD6F1_6BA1;
}
