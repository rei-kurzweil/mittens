//! Nonblocking UDP polled from the frame loop: no worker thread, bounded
//! receive work per poll, oversize datagrams discarded rather than truncated.
use super::protocol::{MAX_DATAGRAM, Packet};
use crate::engine::udp::{UdpEndpoint, UdpSystem};
use std::{io, net::SocketAddr};

/// Starts a datagram of replicated transforms: this, the sender's session id,
/// then the replication table's bytes. Session packets are JSON.
const REPLICATION_MAGIC: &[u8; 4] = b"MREP";
const REPLICATION_HEADER: usize = 4 + 16;
const _: () = assert!(REPLICATION_HEADER + crate::engine::replication::MAX_BODY <= MAX_DATAGRAM);

/// A received datagram of replicated transforms.
#[derive(Debug)]
pub struct ReplicationPacket {
    pub from: SocketAddr,
    pub session: uuid::Uuid,
    pub body: Vec<u8>,
}

/// Datagrams drained per poll; the rest wait for the next frame.
const MAX_RECV_PER_POLL: usize = 256;

#[derive(Debug, Default, Clone, Copy)]
pub struct TransportStats {
    pub sent_packets: u64,
    pub sent_bytes: u64,
    pub received_packets: u64,
    pub received_bytes: u64,
    pub oversize_drops: u64,
    pub decode_drops: u64,
    pub send_errors: u64,
}

#[derive(Debug)]
pub struct UdpTransport {
    socket: UdpEndpoint,
    udp: UdpSystem,
    pub stats: TransportStats,
}

impl UdpTransport {
    pub fn bind_on(udp: &UdpSystem, addr: SocketAddr) -> io::Result<Self> {
        let socket = udp.bind(addr, MAX_DATAGRAM, "multiplayer")?;
        Ok(Self {
            socket,
            udp: udp.clone(),
            stats: TransportStats::default(),
        })
    }

    pub fn local_addr(&self) -> io::Result<SocketAddr> {
        self.socket.local_addr()
    }

    pub fn send(&mut self, packet: &Packet, to: SocketAddr) -> Result<(), String> {
        self.send_bytes(&packet.encode()?, to)
    }

    pub fn send_replication(
        &mut self,
        session: uuid::Uuid,
        body: &[u8],
        to: SocketAddr,
    ) -> Result<(), String> {
        let mut bytes = Vec::with_capacity(REPLICATION_HEADER + body.len());
        bytes.extend_from_slice(REPLICATION_MAGIC);
        bytes.extend_from_slice(session.as_bytes());
        bytes.extend_from_slice(body);
        self.send_bytes(&bytes, to)
    }

    fn send_bytes(&mut self, bytes: &[u8], to: SocketAddr) -> Result<(), String> {
        match self.socket.send_to(bytes, to) {
            Ok(_) => {
                self.stats.sent_packets += 1;
                self.stats.sent_bytes += bytes.len() as u64;
                Ok(())
            }
            // Full OS buffer: drop like any lost datagram.
            Err(error) if error.kind() == io::ErrorKind::WouldBlock => Ok(()),
            Err(error) => {
                self.stats.send_errors += 1;
                Err(error.to_string())
            }
        }
    }

    /// Drain up to `MAX_RECV_PER_POLL` decodable packets.
    pub fn recv_into(
        &mut self,
        out: &mut Vec<(SocketAddr, Packet)>,
        replication: &mut Vec<ReplicationPacket>,
    ) {
        let report = self
            .udp
            .poll(&self.socket, MAX_RECV_PER_POLL, |from, bytes| {
                self.stats.received_packets += 1;
                self.stats.received_bytes += bytes.len() as u64;
                if bytes.len() >= REPLICATION_HEADER && bytes.starts_with(REPLICATION_MAGIC) {
                    let (header, body) = bytes.split_at(REPLICATION_HEADER);
                    if let Ok(session) = uuid::Uuid::from_slice(&header[4..]) {
                        replication.push(ReplicationPacket {
                            from,
                            session,
                            body: body.to_vec(),
                        });
                    }
                    return;
                }
                match Packet::decode(bytes) {
                    Some(packet) => out.push((from, packet)),
                    None => self.stats.decode_drops += 1,
                }
            });
        if let Ok(report) = report {
            self.stats.oversize_drops += report.oversized as u64;
        }
    }
}
