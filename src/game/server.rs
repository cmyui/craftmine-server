use std::collections::HashMap;
use std::io;
use std::sync::Arc;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use flate2::write::ZlibEncoder;
use flate2::Compression;
use std::io::Write;
use tokio::sync::Mutex;
use tracing;

use crate::game::player::Player;
use crate::net::connection::{ConnectionReader, ConnectionSender};
use crate::protocol::packets::{ClientPacket, ServerPacket};
use crate::world::chunk;
use crate::world::generation;
use crate::world::manager::WorldManager;

const ATTACK_DAMAGE: f32 = 4.0;
const ATTACK_RANGE: f32 = 5.0;
const ATTACK_COOLDOWN_SECS: f64 = 0.5;
const RESPAWN_DELAY_SECS: u64 = 3;

struct ConnectedPlayer {
    player: Player,
    sender: ConnectionSender,
}

pub struct GameServer {
    world: WorldManager,
    next_player_id: u32,
    players: HashMap<u32, ConnectedPlayer>,
}

impl GameServer {
    pub fn new(seed: i32) -> Self {
        Self {
            world: WorldManager::new(seed),
            next_player_id: 1,
            players: HashMap::new(),
        }
    }

    fn allocate_player_id(&mut self) -> u32 {
        let id = self.next_player_id;
        self.next_player_id += 1;
        id
    }

    fn broadcast_except(&self, exclude_id: u32, packet: &ServerPacket) {
        for (id, connected) in &self.players {
            if *id != exclude_id {
                connected.sender.send(packet);
            }
        }
    }

    fn broadcast_all(&self, packet: &ServerPacket) {
        for (_, connected) in &self.players {
            connected.sender.send(packet);
        }
    }

    fn spawn_position(&self) -> (f32, f32, f32) {
        let spawn_x = 12.0 * chunk::SIZE as f32;
        let spawn_z = 12.0 * chunk::SIZE as f32;
        let surface_y = generation::get_surface_height(spawn_x, spawn_z, self.world.seed());
        (spawn_x, (surface_y + 2) as f32, spawn_z)
    }

    fn add_player(&mut self, player: Player, sender: ConnectionSender) {
        self.players.insert(player.id, ConnectedPlayer { player, sender });
    }

    fn remove_player(&mut self, player_id: u32) -> Option<Player> {
        self.players.remove(&player_id).map(|cp| cp.player)
    }
}

pub async fn handle_connection(
    mut reader: ConnectionReader,
    sender: ConnectionSender,
    game: &Arc<Mutex<GameServer>>,
) -> io::Result<()> {
    // Wait for Hello packet
    let packet = reader.read_packet().await?;
    let ClientPacket::Hello { username, .. } = packet else {
        sender.send(&ServerPacket::Reject {
            reason: "expected Hello packet".to_string(),
        });
        return Ok(());
    };

    // Validate username
    if username.is_empty() || username.len() > 16 {
        sender.send(&ServerPacket::Reject {
            reason: "Username must be 1-16 characters".to_string(),
        });
        return Ok(());
    }

    tracing::info!("Player '{username}' joining");

    let player_id;
    {
        let mut game = game.lock().await;

        // Check for duplicate username (case-insensitive)
        let username_lower = username.to_lowercase();
        let duplicate = game
            .players
            .values()
            .any(|cp| cp.player.username.to_lowercase() == username_lower);
        if duplicate {
            sender.send(&ServerPacket::Reject {
                reason: "Username already taken".to_string(),
            });
            return Ok(());
        }

        let id = game.allocate_player_id();
        let (spawn_x, spawn_y, spawn_z) = game.spawn_position();
        let player = Player::new(id, username, spawn_x, spawn_y, spawn_z);

        // Send HelloAck to the new player
        sender.send(&ServerPacket::HelloAck {
            player_id: player.id,
            spawn_x: player.x,
            spawn_y: player.y,
            spawn_z: player.z,
            health: player.health,
        });

        // Send existing players to the new player
        for (_, connected) in &game.players {
            let p = &connected.player;
            sender.send(&ServerPacket::PlayerJoin {
                player_id: p.id,
                username: p.username.clone(),
                x: p.x,
                y: p.y,
                z: p.z,
                yaw: p.yaw,
                pitch: p.pitch,
            });
        }

        // Broadcast new player join to all existing players
        let join_packet = ServerPacket::PlayerJoin {
            player_id: player.id,
            username: player.username.clone(),
            x: player.x,
            y: player.y,
            z: player.z,
            yaw: player.yaw,
            pitch: player.pitch,
        };
        game.broadcast_except(player.id, &join_packet);

        player_id = player.id;
        game.add_player(player, sender.clone());
    }

    // Main packet loop
    let result = handle_packets(&mut reader, &sender, game, player_id).await;

    // Cleanup on disconnect
    {
        let mut game = game.lock().await;
        game.remove_player(player_id);
        let leave_packet = ServerPacket::PlayerLeave { player_id };
        game.broadcast_except(player_id, &leave_packet);
    }
    tracing::info!("Player {player_id} disconnected");

    result
}

async fn handle_packets(
    reader: &mut ConnectionReader,
    sender: &ConnectionSender,
    game_ref: &Arc<Mutex<GameServer>>,
    player_id: u32,
) -> io::Result<()> {
    loop {
        let packet = reader.read_packet().await?;
        match packet {
            ClientPacket::RequestChunk { chunk_x, chunk_z } => {
                tracing::debug!("Chunk request ({chunk_x}, {chunk_z})");

                let game = Arc::clone(game_ref);
                let sender = sender.clone();
                tokio::spawn(async move {
                    if let Err(e) = generate_and_send_chunk(game, sender, chunk_x, chunk_z).await {
                        tracing::warn!("Failed to send chunk ({chunk_x}, {chunk_z}): {e}");
                    }
                });
            }
            ClientPacket::PlayerPosition { x, y, z, yaw, pitch } => {
                let mut game = game_ref.lock().await;
                if let Some(connected) = game.players.get_mut(&player_id) {
                    connected.player.x = x;
                    connected.player.y = y;
                    connected.player.z = z;
                    connected.player.yaw = yaw;
                    connected.player.pitch = pitch;
                }
                let pos_packet = ServerPacket::PlayerPosition {
                    player_id,
                    x,
                    y,
                    z,
                    yaw,
                    pitch,
                };
                game.broadcast_except(player_id, &pos_packet);
            }
            ClientPacket::BlockChange { x, y, z, block_id } => {
                let mut game = game_ref.lock().await;
                if y >= 0 && y < chunk::HEIGHT as i32 {
                    game.world.set_block(x, y, z, block_id);
                    let block_packet = ServerPacket::BlockChange { x, y, z, block_id };
                    game.broadcast_except(player_id, &block_packet);
                }
            }
            ClientPacket::ChatMessage { message } => {
                let game = game_ref.lock().await;
                let username = game
                    .players
                    .get(&player_id)
                    .map(|cp| cp.player.username.clone())
                    .unwrap_or_default();
                tracing::info!("<{username}> {message}");
                let chat_packet = ServerPacket::ChatMessage {
                    player_id,
                    username,
                    message,
                };
                game.broadcast_all(&chat_packet);
            }
            ClientPacket::Attack { target_id } => {
                let now = SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_secs_f64();

                let mut game = game_ref.lock().await;

                // Validate attacker state
                let attacker_dead = game
                    .players
                    .get(&player_id)
                    .map(|cp| cp.player.dead)
                    .unwrap_or(true);
                if attacker_dead {
                    continue;
                }

                let last_attack = game
                    .players
                    .get(&player_id)
                    .map(|cp| cp.player.last_attack_time)
                    .unwrap_or(now);
                if now - last_attack < ATTACK_COOLDOWN_SECS {
                    continue;
                }

                // Get attacker position
                let (ax, ay, az) = match game.players.get(&player_id) {
                    Some(cp) => (cp.player.x, cp.player.y, cp.player.z),
                    None => continue,
                };

                // Get target state
                let (tx, ty, tz, target_alive) = match game.players.get(&target_id) {
                    Some(cp) => (cp.player.x, cp.player.y, cp.player.z, !cp.player.dead),
                    None => continue,
                };

                if !target_alive {
                    continue;
                }

                // Check distance
                let dx = ax - tx;
                let dy = ay - ty;
                let dz = az - tz;
                let dist: f32 = (dx * dx + dy * dy + dz * dz).sqrt();
                if dist > ATTACK_RANGE {
                    continue;
                }

                // Update attacker cooldown
                if let Some(cp) = game.players.get_mut(&player_id) {
                    cp.player.last_attack_time = now;
                }

                // Apply damage
                let (new_health, target_username) = {
                    let target = &mut game.players.get_mut(&target_id).unwrap().player;
                    target.health -= ATTACK_DAMAGE;
                    if target.health < 0.0 {
                        target.health = 0.0;
                    }
                    (target.health, target.username.clone())
                };

                let attacker_username = game
                    .players
                    .get(&player_id)
                    .map(|cp| cp.player.username.clone())
                    .unwrap_or_default();

                tracing::info!(
                    "{attacker_username} hit {target_username} for {ATTACK_DAMAGE} damage (health: {new_health})"
                );

                // Broadcast health update
                game.broadcast_all(&ServerPacket::HealthUpdate {
                    player_id: target_id,
                    health: new_health,
                });

                // TODO: Calculate and broadcast knockback

                // Handle death
                if new_health <= 0.0 {
                    if let Some(cp) = game.players.get_mut(&target_id) {
                        cp.player.dead = true;
                    }

                    tracing::info!("{target_username} was killed by {attacker_username}");

                    game.broadcast_all(&ServerPacket::PlayerDied {
                        player_id: target_id,
                        killer_id: player_id,
                    });

                    // Spawn respawn task
                    let game_clone = Arc::clone(game_ref);
                    tokio::spawn(async move {
                        tokio::time::sleep(Duration::from_secs(RESPAWN_DELAY_SECS)).await;
                        let mut game = game_clone.lock().await;

                        let (spawn_x, spawn_y, spawn_z) = game.spawn_position();

                        if let Some(cp) = game.players.get_mut(&target_id) {
                            cp.player.health = 20.0;
                            cp.player.dead = false;
                            cp.player.x = spawn_x;
                            cp.player.y = spawn_y;
                            cp.player.z = spawn_z;
                        }

                        game.broadcast_all(&ServerPacket::PlayerRespawn {
                            player_id: target_id,
                            x: spawn_x,
                            y: spawn_y,
                            z: spawn_z,
                        });

                        tracing::info!("{target_username} respawned");
                    });
                }
            }
            // TODO: Server-side position validation (anti-fly, speed checks)
            ClientPacket::Ping => {
                sender.send(&ServerPacket::Pong);
            }
            ClientPacket::Hello { .. } => {
                tracing::warn!("Unexpected Hello packet after login");
            }
        }
    }
}

async fn generate_and_send_chunk(
    game: Arc<Mutex<GameServer>>,
    sender: ConnectionSender,
    chunk_x: i32,
    chunk_z: i32,
) -> io::Result<()> {
    // Check cache first (brief lock)
    let cached_block_ids = {
        let game = game.lock().await;
        game.world
            .get_chunk(chunk_x, chunk_z)
            .map(|c| c.block_ids.clone())
    };

    let block_ids = match cached_block_ids {
        Some(ids) => ids,
        None => {
            // Generate outside the lock on the blocking thread pool
            let seed = game.lock().await.world.seed();
            let chunk = tokio::task::spawn_blocking(move || {
                generation::generate_chunk(chunk_x, chunk_z, seed)
            })
            .await
            .map_err(|e| io::Error::new(io::ErrorKind::Other, e))?;

            let ids = chunk.block_ids.clone();

            // Insert into cache (brief lock)
            game.lock().await.world.insert_chunk(chunk_x, chunk_z, chunk);

            ids
        }
    };

    // Compress on the blocking thread pool
    let compressed = tokio::task::spawn_blocking(move || -> io::Result<Vec<u8>> {
        let mut encoder = ZlibEncoder::new(Vec::new(), Compression::fast());
        encoder.write_all(block_ids.as_ref())?;
        encoder.finish()
    })
    .await
    .map_err(|e| io::Error::new(io::ErrorKind::Other, e))??;

    sender.send(&ServerPacket::ChunkData {
        chunk_x,
        chunk_z,
        compressed_data: compressed,
    });

    Ok(())
}
