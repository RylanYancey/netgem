use std::sync::Arc;

use futures::StreamExt;
use tokio::{net::TcpStream, sync::mpsc};
use tracing::warn;

use crate::rtc::RTCApi;

pub struct Client {}

pub(super) async fn handle_client(stream: TcpStream, rtc: Arc<RTCApi>) {
    let (ws_in, ws_out) = match tokio_tungstenite::accept_async(stream).await {
        Ok(ws) => ws.split(),
        Err(e) => {
            warn!("Error while accepting websocket connection: '{e}'");
            return;
        }
    };
}
