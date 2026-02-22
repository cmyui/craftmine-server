mod config;
mod game;
mod net;
mod protocol;
mod world;

use std::sync::Arc;

use tokio::sync::Mutex;

use crate::config::ServerConfig;
use crate::game::server::GameServer;

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt::init();

    let config = ServerConfig::default();
    let game = Arc::new(Mutex::new(GameServer::new(config.seed)));

    // Spawn 20Hz game tick loop (for future use)
    let _tick_game = Arc::clone(&game);
    tokio::spawn(async move {
        let mut interval = tokio::time::interval(std::time::Duration::from_millis(50));
        loop {
            interval.tick().await;
            // Future: process game ticks
        }
    });

    if let Err(e) = net::listener::start(game, config.port).await {
        tracing::error!("Server error: {e}");
    }
}
