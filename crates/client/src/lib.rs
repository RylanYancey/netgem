use futures::StreamExt;
use std::io;
use tokio_tungstenite::tungstenite::Error as WsError;

pub enum ConnectError {
    Ws(WsError),
}

impl From<WsError> for ConnectError {
    fn from(value: WsError) -> Self {
        Self::Ws(value)
    }
}

pub struct Client {}

impl Client {
    pub async fn connect(url: String) -> Result<Self, ConnectError> {
        let (ws, _) = tokio_tungstenite::connect_async(url).await?;
        let (ws_inc, ws_out) = ws.split();
        todo!()
    }
}
