use std::sync::Arc;

use ::webrtc::{
    api::{
        APIBuilder, interceptor_registry::register_default_interceptors, media_engine::MediaEngine,
    },
    ice_transport::ice_server::RTCIceServer,
    interceptor::registry::Registry,
    peer_connection::configuration::RTCConfiguration,
};
use api::messages::Error;
use tracing::warn;
use webrtc::{
    api::API,
    data_channel::{RTCDataChannel, data_channel_init::RTCDataChannelInit},
    peer_connection::{RTCPeerConnection, offer_answer_options::RTCOfferOptions},
};

pub struct RTCApi {
    api: API,
}

impl RTCApi {
    pub fn init() -> Arc<Self> {
        // Initialize WebRTC MediaEngine, which we will use to define how information
        // is received or sent.
        let mut engine = MediaEngine::default();
        engine
            .register_default_codecs()
            .expect("Failed to register MediaEngine codecs for WebRTC.");

        // An Inceptor Registry is the user-configurable RTC pipeline.
        let mut registry = Registry::new();
        registry = register_default_interceptors(registry, &mut engine)
            .expect("Failed to register default interceptors for WebRTC.");

        // WebRTC MediaEngine API.
        // This is how we submit out API to WebRTC.
        let api = APIBuilder::new()
            .with_media_engine(engine)
            .with_interceptor_registry(registry)
            .build();

        Arc::new(Self { api })
    }

    pub async fn create_peer(&self) -> Result<RtcPeer, Error> {
        // Prepare the WebRTC configuration for the client.
        let config = RTCConfiguration {
            ice_servers: vec![RTCIceServer {
                urls: vec!["stun:stun.l.google.com:19302".to_owned()],
                ..Default::default()
            }],
            ..Default::default()
        };

        // Create a new RTC connection
        let conn = match self.api.new_peer_connection(config).await {
            Ok(conn) => conn,
            Err(e) => return Err(Error::new("Failed to create WebRTC Connection").long(e)),
        };

        // Create a WebRTC offer that will be sent over the websocket to establish the connection.
        let offer = match conn.create_offer(None).await {
            Ok(offer) => offer,
            Err(e) => return Err(Error::new("Failed to create a WebRTC Offer").long(e)),
        };

        //
        let chan = match conn
            .create_data_channel(
                "gamepad-updates",
                Some(RTCDataChannelInit {
                    ordered: Some(true),
                    max_retransmits: Some(0),
                    ..Default::default()
                }),
            )
            .await
        {
            Ok(channel) => channel,
            Err(e) => return Err(Error::new("Failed to create WebRTC Data Channel").long(e)),
        };

        Ok(RtcPeer { conn, chan })
    }
}

pub struct RtcPeer {
    pub conn: RTCPeerConnection,
    pub chan: Arc<RTCDataChannel>,
}

pub enum RtcChannelState {
    Uninit,
    Pending,
    Accepted,
}
