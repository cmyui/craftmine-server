use std::io;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::tcp::{OwnedReadHalf, OwnedWriteHalf};
use tokio::net::TcpStream;
use tokio::sync::mpsc;

use crate::protocol::packets::{self, ClientPacket, ServerPacket};

const WRITER_CHANNEL_CAPACITY: usize = 64;

pub struct ConnectionReader {
    reader: OwnedReadHalf,
}

impl ConnectionReader {
    pub async fn read_packet(&mut self) -> io::Result<ClientPacket> {
        let length = self.reader.read_u16().await?;
        packets::validate_frame_length(length)?;

        let mut buf = vec![0u8; length as usize];
        self.reader.read_exact(&mut buf).await?;

        if buf.is_empty() {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "empty packet frame",
            ));
        }

        let packet_type = buf[0];
        let payload = &buf[1..];
        ClientPacket::decode(packet_type, payload)
    }
}

#[derive(Clone)]
pub struct ConnectionSender {
    tx: mpsc::Sender<ServerPacket>,
}

impl ConnectionSender {
    pub fn send(&self, packet: &ServerPacket) {
        // Use try_send to avoid blocking; drop packet if channel is full
        let _ = self.tx.try_send(packet.clone());
    }
}

async fn writer_task(mut rx: mpsc::Receiver<ServerPacket>, mut writer: OwnedWriteHalf) {
    while let Some(packet) = rx.recv().await {
        let data = match packet.encode() {
            Ok(data) => data,
            Err(e) => {
                tracing::error!("Failed to encode packet: {e}");
                continue;
            }
        };
        if let Err(e) = writer.write_all(&data).await {
            tracing::debug!("Writer task ending: {e}");
            break;
        }
    }
}

pub fn split_connection(stream: TcpStream) -> (ConnectionReader, ConnectionSender) {
    let (read_half, write_half) = stream.into_split();
    let (tx, rx) = mpsc::channel(WRITER_CHANNEL_CAPACITY);

    tokio::spawn(writer_task(rx, write_half));

    let reader = ConnectionReader { reader: read_half };
    let sender = ConnectionSender { tx };
    (reader, sender)
}
