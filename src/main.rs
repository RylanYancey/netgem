use std::sync::Arc;

use clap::Parser;
use tokio::net::TcpListener;
use tracing::{info, warn};

use crate::{arena::Arena, controller::Controller};

mod arena;
mod client;
mod controller;
mod messages;
mod rtc;

#[derive(Parser)]
#[command(version, about, long_about = None)]
struct Cli {
    /// Defaults to 9090.
    #[arg(long, short)]
    port: Option<u16>,

    /// Defaults to 4.
    /// Cannot be greater than 32.
    #[arg(long, short)]
    controller_limit: Option<usize>,

    /// Whether to allow controller overflow.
    #[arg(long, short)]
    overflow: bool,

    /// Only relevant when overflow=true.
    /// Values greater than 1.0 will mean fewer connections
    /// to a single controller need to press a button for it to activate.
    #[arg(long)]
    activation_bias: Option<f32>,

    /// Only relevant when overflow=true.
    /// Should remain in the range 0.1 to 0.9.
    #[arg(long)]
    activation_threshold: Option<f32>,
}

struct Config {
    controller_limit: usize,
    allow_overflow: bool,
    activation_bias: f32,
    activation_threshold: f32,
    address: String,
}

struct State {
    controllers: Arena<Controller, u32>,
}

#[tokio::main]
async fn main() {
    // Parse CLI Arguments
    let args = Cli::parse();

    // Initialize logger
    tracing_subscriber::fmt()
        .with_max_level(tracing::Level::DEBUG)
        .init();

    // Create the TCP Listener on which connections will be accepted.
    let addr = format!("0.0.0.0:{}", args.port.unwrap_or(9090));
    let listener = TcpListener::bind(&addr)
        .await
        .expect("Failed to bind TcpListener for WebSocket server");
    info!("Listening on: {}", listener.local_addr().unwrap());

    loop {
        match tokio::select! {
            _ = tokio::signal::ctrl_c() => break,
            result = listener.accept() => result
        } {
            Err(e) => panic!("TcpListener Error: '{e}'"),
            Ok((stream, _addr)) => {
                todo!()
            }
        }
    }
}
