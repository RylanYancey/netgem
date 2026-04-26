use std::sync::Arc;

use api::{
    arena::{ArenaBox, Index},
    messages::{ClientMsg, Error, ServerMsg},
};
use bytes::{Bytes, BytesMut};
use futures::{StreamExt, TryStreamExt};
use futures::{
    channel::mpsc::{UnboundedReceiver, UnboundedSender, unbounded},
    future,
};
use tokio::{net::TcpStream, sync::RwLock};
use tokio_tungstenite::tungstenite::Message as WsMessage;
use tracing::error;
use types::gamepad::GamepadType;

use crate::{
    Config, State,
    rtc::{RTCApi, RtcChannelState, RtcPeer},
};

pub struct Client {
    /// Devices connected through this client.
    pub devices: ArenaBox<Index>,

    /// Used to send messages on the websocket
    pub ws_tx: UnboundedSender<WsMessage>,

    /// RTC Peer Connection and Data Channel
    pub rtc_peer: Option<RtcPeer>,

    /// Whether the rtc channel is pending, accepted, or uninitialized.
    pub rtc_state: RtcChannelState,

    /// Used as a scratch buffer for outgoing messages.
    pub buffer: BytesMut,
}

impl Client {
    pub fn send_mut(&mut self, msg: ServerMsg) {
        msg.encode_into(&mut self.buffer);
        let msg = WsMessage::Binary(self.buffer.split().freeze());
        self.ws_tx.unbounded_send(msg);
    }
}

/// A device that exists on the client, for which
/// updates are received from the client.
pub struct Device {
    pub controller: Index,
    pub ty: GamepadType,
}

pub async fn handle_client(stream: TcpStream) {
    // Accept the websocket connection
    let (ws_out, ws_inc) = match tokio_tungstenite::accept_async(stream).await {
        Ok(ws) => ws.split(),
        Err(e) => {
            error!("Failed to accept websocket connection. (error = '{e}')");
            return;
        }
    };

    // Construct a channel for writing the websocket asyncronously
    let (ws_tx, ws_out_rx) = unbounded::<WsMessage>();

    // Forward the output of ws_out_rx to ws_out, which implements Sink.
    let ws_send_future = ws_out_rx.map(Ok).forward(ws_out);
}

async fn handle_incoming_websocket_messages(client_id: Index, msg: WsMessage) -> Result<(), Error> {
    match ClientMsg::decode(msg.into_data()).map_err(|e| {
        Error::new("unprocessable websocket message")
            .unprocessable()
            .long(e)
            .fatal()
    })? {
        ClientMsg::Success(_) => {}
        ClientMsg::SubmitCommand(_) => {}
        ClientMsg::ConnectGamepad(msg) => {
            // {
            //     //
            //     let mut state = state.write().await;
            //     if let Some(client) = state.clients.get_mut(client_id) {
            //         if client.remotes.len() >= config.max_devices_per_client {
            //             return Err(Error::new("device limit exceeded").limit_exceeded());
            //         }
            //     }
            // }
        }
    }

    Ok(())
}
