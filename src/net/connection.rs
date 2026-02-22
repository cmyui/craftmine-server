use std::io;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;

use crate::protocol::packets::{self, ClientPacket, ServerPacket};

pub struct Connection {
    stream: TcpStream,
}

impl Connection {
    pub fn new(stream: TcpStream) -> Self {
        Self { stream }
    }

    pub async fn read_packet(&mut self) -> io::Result<ClientPacket> {
        let length = self.stream.read_u16().await?;
        packets::validate_frame_length(length)?;

        let mut buf = vec![0u8; length as usize];
        self.stream.read_exact(&mut buf).await?;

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

    pub async fn send_packet(&mut self, packet: &ServerPacket) -> io::Result<()> {
        let data = packet.encode()?;
        self.stream.write_all(&data).await?;
        Ok(())
    }
}
