use std::sync::Arc;

use api::{
    arena::{Arena, ArenaBox, Index},
    messages::ConnectGamepad,
};
use tokio::net::TcpListener;
use tokio::sync::RwLock;
use tracing::info;

use crate::{
    client::{Client, Device},
    controller::Controller,
    rtc::RTCApi,
};

mod client;
mod controller;
mod rtc;

#[derive(Clone, Debug)]
pub struct Config {
    pub controller_limit: usize,
    pub max_devices_per_client: usize,
    pub allow_overflow: bool,
    pub activation_bias: f32,
    pub activation_threshold: f32,
    pub address: String,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            controller_limit: 3,
            max_devices_per_client: 2,
            allow_overflow: false,
            activation_bias: 1.25,
            activation_threshold: 0.6,
            address: "0.0.0.0:8080".into(),
        }
    }
}

struct State {
    controllers: ArenaBox<Controller>,
    clients: Arena<Client>,
    devices: Arena<Device>,
}

impl State {}

struct Context {
    state: RwLock<State>,
    config: Config,
    rtc: Arc<RTCApi>,
}

impl Context {
    async fn handle_gamepad_connect(&self, client_id: Index, msg: ConnectGamepad) {
        {
            let mut state = self.state.write().await;
            let Some(client) = state.clients.get_mut(client_id) else {
                return;
            };
            if client.devices.len() >= self.config.max_devices_per_client {}
        }
    }
}

pub async fn start(config: Config) {
    let listener = TcpListener::bind(&config.address)
        .await
        .expect("Failed to bind TcpListener for WebSocket server");
    info!("Listening on: {}", listener.local_addr().unwrap());
}
