use std::io;
use std::sync::Arc;

use tokio::net::TcpListener;
use tokio::sync::Mutex;
use tracing;

use crate::game::server::GameServer;
use crate::net::connection;

pub async fn start(game: Arc<Mutex<GameServer>>, port: u16) -> io::Result<()> {
    let listener = TcpListener::bind(("0.0.0.0", port)).await?;
    tracing::info!("Listening on port {port}");

    loop {
        let (stream, addr) = listener.accept().await?;
        tracing::info!("Connection from {addr}");

        let game = Arc::clone(&game);
        tokio::spawn(async move {
            let (reader, sender) = connection::split_connection(stream);
            if let Err(e) = crate::game::server::handle_connection(reader, sender, &game).await {
                tracing::warn!("Connection from {addr} ended: {e}");
            }
        });
    }
}
