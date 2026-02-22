use std::io;
use std::sync::Arc;

use flate2::write::ZlibEncoder;
use flate2::Compression;
use std::io::Write;
use tokio::sync::Mutex;
use tracing;

use crate::game::player::Player;
use crate::net::connection::Connection;
use crate::protocol::packets::{ClientPacket, ServerPacket};
use crate::world::chunk;
use crate::world::manager::WorldManager;

const SEA_LEVEL: i32 = (chunk::HEIGHT / 2) as i32;

pub struct GameServer {
    world: WorldManager,
    next_player_id: u32,
}

impl GameServer {
    pub fn new(seed: i32) -> Self {
        Self {
            world: WorldManager::new(seed),
            next_player_id: 1,
        }
    }

    fn allocate_player_id(&mut self) -> u32 {
        let id = self.next_player_id;
        self.next_player_id += 1;
        id
    }
}

pub async fn handle_connection(
    conn: &mut Connection,
    game: &Arc<Mutex<GameServer>>,
) -> io::Result<()> {
    // Wait for Hello packet
    let packet = conn.read_packet().await?;
    let ClientPacket::Hello { username, .. } = packet else {
        let reject = ServerPacket::Reject {
            reason: "expected Hello packet".to_string(),
        };
        conn.send_packet(&reject).await?;
        return Ok(());
    };

    tracing::info!("Player '{username}' joining");

    let player = {
        let mut game = game.lock().await;
        let id = game.allocate_player_id();
        // Spawn at world center, y = sea_level + 5
        Player::new(id, username, 0.0, (SEA_LEVEL + 5) as f32, 0.0)
    };

    let hello_ack = ServerPacket::HelloAck {
        player_id: player.id,
        spawn_x: player.x,
        spawn_y: player.y,
        spawn_z: player.z,
        health: player.health,
    };
    conn.send_packet(&hello_ack).await?;

    // Main packet loop
    loop {
        let packet = conn.read_packet().await?;
        match packet {
            ClientPacket::RequestChunk { chunk_x, chunk_z } => {
                tracing::debug!("Chunk request ({chunk_x}, {chunk_z})");

                let compressed = {
                    let mut game = game.lock().await;
                    let chunk = game.world.get_or_generate_chunk(chunk_x, chunk_z);

                    let mut encoder = ZlibEncoder::new(Vec::new(), Compression::default());
                    encoder.write_all(chunk.block_ids.as_ref())?;
                    encoder.finish()?
                };

                let chunk_data = ServerPacket::ChunkData {
                    chunk_x,
                    chunk_z,
                    compressed_data: compressed,
                };
                conn.send_packet(&chunk_data).await?;
            }
            ClientPacket::Ping => {
                conn.send_packet(&ServerPacket::Pong).await?;
            }
            ClientPacket::Hello { .. } => {
                tracing::warn!("Unexpected Hello packet after login");
            }
        }
    }
}
