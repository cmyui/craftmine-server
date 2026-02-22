use std::io::{self, Cursor, Read, Write};

use byteorder::{BigEndian, ReadBytesExt, WriteBytesExt};

const MAX_PACKET_SIZE: usize = 200 * 1024;

pub const PACKET_C2S_HELLO: u8 = 0x01;
pub const PACKET_S2C_HELLO_ACK: u8 = 0x02;
pub const PACKET_S2C_REJECT: u8 = 0x03;
pub const PACKET_S2C_CHUNK_DATA: u8 = 0x30;
pub const PACKET_C2S_REQUEST_CHUNK: u8 = 0x31;
pub const PACKET_C2S_PING: u8 = 0x70;
pub const PACKET_S2C_PONG: u8 = 0x71;

#[derive(Debug)]
pub enum ClientPacket {
    Hello { username: String, password: String },
    RequestChunk { chunk_x: i32, chunk_z: i32 },
    Ping,
}

#[derive(Debug)]
pub enum ServerPacket {
    HelloAck {
        player_id: u32,
        spawn_x: f32,
        spawn_y: f32,
        spawn_z: f32,
        health: f32,
    },
    Reject {
        reason: String,
    },
    ChunkData {
        chunk_x: i32,
        chunk_z: i32,
        compressed_data: Vec<u8>,
    },
    Pong,
}

impl ClientPacket {
    pub fn decode(packet_type: u8, payload: &[u8]) -> io::Result<Self> {
        let mut cursor = Cursor::new(payload);
        match packet_type {
            PACKET_C2S_HELLO => {
                let username_len = cursor.read_u8()? as usize;
                let mut username_buf = vec![0u8; username_len];
                cursor.read_exact(&mut username_buf)?;
                let username = String::from_utf8(username_buf)
                    .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;

                let password_len = cursor.read_u8()? as usize;
                let mut password_buf = vec![0u8; password_len];
                cursor.read_exact(&mut password_buf)?;
                let password = String::from_utf8(password_buf)
                    .map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))?;

                Ok(Self::Hello { username, password })
            }
            PACKET_C2S_REQUEST_CHUNK => {
                let chunk_x = cursor.read_i32::<BigEndian>()?;
                let chunk_z = cursor.read_i32::<BigEndian>()?;
                Ok(Self::RequestChunk { chunk_x, chunk_z })
            }
            PACKET_C2S_PING => Ok(Self::Ping),
            _ => Err(io::Error::new(
                io::ErrorKind::InvalidData,
                format!("unknown client packet type: 0x{packet_type:02x}"),
            )),
        }
    }
}

impl ServerPacket {
    pub fn encode(&self) -> io::Result<Vec<u8>> {
        let mut payload = Vec::new();

        match self {
            Self::HelloAck {
                player_id,
                spawn_x,
                spawn_y,
                spawn_z,
                health,
            } => {
                payload.write_u8(PACKET_S2C_HELLO_ACK)?;
                payload.write_u32::<BigEndian>(*player_id)?;
                payload.write_f32::<BigEndian>(*spawn_x)?;
                payload.write_f32::<BigEndian>(*spawn_y)?;
                payload.write_f32::<BigEndian>(*spawn_z)?;
                payload.write_f32::<BigEndian>(*health)?;
            }
            Self::Reject { reason } => {
                payload.write_u8(PACKET_S2C_REJECT)?;
                payload.write_u8(reason.len() as u8)?;
                payload.write_all(reason.as_bytes())?;
            }
            Self::ChunkData {
                chunk_x,
                chunk_z,
                compressed_data,
            } => {
                payload.write_u8(PACKET_S2C_CHUNK_DATA)?;
                payload.write_i32::<BigEndian>(*chunk_x)?;
                payload.write_i32::<BigEndian>(*chunk_z)?;
                payload.write_all(compressed_data)?;
            }
            Self::Pong => {
                payload.write_u8(PACKET_S2C_PONG)?;
            }
        }

        let mut frame = Vec::with_capacity(2 + payload.len());
        frame.write_u16::<BigEndian>(payload.len() as u16)?;
        frame.write_all(&payload)?;

        Ok(frame)
    }
}

pub fn validate_frame_length(length: u16) -> io::Result<()> {
    if length as usize > MAX_PACKET_SIZE {
        return Err(io::Error::new(
            io::ErrorKind::InvalidData,
            format!("packet too large: {length} bytes"),
        ));
    }
    Ok(())
}
