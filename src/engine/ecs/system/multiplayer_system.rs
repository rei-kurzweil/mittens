//! Multiplayer session control: connections, roster, heartbeats and app messages.
//! Spatial telemetry and application bindings use typed UDP channels.
//!
//! Deliberately absent (stubbed at the marked TODOs): snapshot interpolation,
//! client prediction/reconciliation, reliable channels, interest management,
//! delta compression, late-join entity spawning, and NAT traversal.
#[path = "multiplayer_system/endpoint.rs"]
mod endpoint;
#[path = "multiplayer_system/protocol.rs"]
mod protocol;
#[cfg(test)]
#[path = "multiplayer_system/tests.rs"]
mod tests;
#[path = "multiplayer_system/transport.rs"]
mod transport;

use crate::engine::ecs::component::MultiplayerSessionComponent;
use crate::engine::ecs::{ComponentId, EventSignal, SignalEmitter, World};
use endpoint::{MultiplayerEndpoint, MultiplayerEvent};
use std::time::Instant;

#[derive(Debug)]
struct SessionRuntime {
    component: ComponentId,
    endpoint: MultiplayerEndpoint,
    send_interval_sec: f32,
    send_accumulator_sec: f32,
    tick: u64,
    /// CLI diagnostics: the configured address, whether a client has its
    /// host's welcome, how many peers are in, and time since the last
    /// "still waiting" notice.
    addr: String,
    joined: bool,
    peers: usize,
    quiet_sec: f32,
    /// "Still waiting" notices printed since the last connection.
    notices: u32,
}

/// Seconds before the first "still waiting" notice. A host prints it once
/// per wait; a client repeats it, each time twice as long after, up to
/// MAX_WAITING_NOTICE_SEC.
const WAITING_NOTICE_SEC: f32 = 10.0;
const MAX_WAITING_NOTICE_SEC: f32 = 120.0;

#[derive(Debug, Default)]
pub struct MultiplayerSystem {
    session: Option<SessionRuntime>,
}

impl MultiplayerSystem {
    pub fn register_session(
        &mut self,
        world: &mut World,
        emit: &mut dyn SignalEmitter,
        component: ComponentId,
    ) {
        self.register_session_on(
            world,
            emit,
            component,
            &crate::engine::udp::UdpSystem::default(),
        );
    }
    pub fn register_session_on(
        &mut self,
        world: &mut World,
        emit: &mut dyn SignalEmitter,
        component: ComponentId,
        udp: &crate::engine::udp::UdpSystem,
    ) {
        let Some(config) = world.get_component_by_id_as::<MultiplayerSessionComponent>(component)
        else {
            return;
        };
        if !config.enabled {
            return;
        }
        if let Some(active) = &self.session {
            if active.component != component {
                emit.push_event(
                    component,
                    EventSignal::MultiplayerError {
                        phase: "configuration".into(),
                        message: "only one MultiplayerSession may be active per process".into(),
                    },
                );
                return;
            }
        }
        if config.tick_hz.is_finite() && config.tick_hz > 0.0 && config.tick_hz < 1.0 {
            emit.push_event(
                component,
                EventSignal::MultiplayerError {
                    phase: "configuration".into(),
                    message: "tick_hz must be at least 1 Hz to maintain the session heartbeat"
                        .into(),
                },
            );
            return;
        }
        let tick_hz = if config.tick_hz.is_finite() && config.tick_hz > 0.0 {
            config.tick_hz.min(120.0)
        } else {
            20.0
        };
        match MultiplayerEndpoint::bind_on(
            udp,
            config.role,
            &config.addr,
            &config.player_name,
            Instant::now(),
        ) {
            Ok(endpoint) => {
                if let Some(addr) = endpoint.local_addr() {
                    eprintln!(
                        "[multiplayer] {} '{}' bound {addr}",
                        if endpoint.is_host() { "host" } else { "client" },
                        config.player_name
                    );
                }
                if !endpoint.is_host() {
                    eprintln!("[multiplayer] joining host at {}", config.addr);
                }
                self.session = Some(SessionRuntime {
                    component,
                    endpoint,
                    send_interval_sec: 1.0 / tick_hz,
                    send_accumulator_sec: 0.0,
                    tick: 0,
                    addr: config.addr.clone(),
                    joined: false,
                    peers: 0,
                    quiet_sec: 0.0,
                    notices: 0,
                });
            }
            Err(message) => {
                eprintln!("[multiplayer] could not bind {}: {message}", config.addr);
                emit.push_event(
                    component,
                    EventSignal::MultiplayerError {
                        phase: "bind".into(),
                        message,
                    },
                )
            }
        }
    }

    /// The session as direct media (voice) sees it: this peer's id and
    /// whether it hosts, with the remote peers it can address written to
    /// `peers`. `None` until the session has a local peer id.
    pub fn media_peers(&self, peers: &mut Vec<(u32, std::net::IpAddr)>) -> Option<(u32, bool)> {
        peers.clear();
        let session = self.session.as_ref()?;
        let local = session.endpoint.local_peer_id()?;
        session.endpoint.remote_ips(peers);
        Some((local, session.endpoint.is_host()))
    }

    /// This peer's id and whether it hosts, with the peers it exchanges
    /// replicated transforms with written to `peers` as (id, join). `None`
    /// until the session has a local peer id.
    pub(crate) fn replication_peers(&self, peers: &mut Vec<(u32, u64)>) -> Option<(u32, bool)> {
        peers.clear();
        let session = self.session.as_ref()?;
        let local = session.endpoint.local_peer_id()?;
        session.endpoint.replication_peers(peers);
        Some((local, session.endpoint.is_host()))
    }

    /// This frame's replicated transforms, as (peer, body).
    pub(crate) fn take_replication(&mut self, out: &mut Vec<(u32, Vec<u8>)>) {
        out.clear();
        if let Some(session) = &mut self.session {
            session.endpoint.take_replication(out);
        }
    }

    pub(crate) fn send_replication(&mut self, peer: u32, body: &[u8]) {
        if let Some(session) = &mut self.session {
            session.endpoint.send_replication(peer, body);
        }
    }

    /// Teardown for a removed `MultiplayerSession`.
    pub fn component_removed(&mut self, component: ComponentId) {
        if self
            .session
            .as_ref()
            .is_some_and(|s| s.component == component)
        {
            // Dropping the endpoint sends Bye.
            self.session = None;
        }
    }

    pub fn send_message(
        &mut self,
        emit: &mut dyn SignalEmitter,
        component: ComponentId,
        name: &str,
        text: &str,
    ) {
        let result = match &mut self.session {
            Some(session) if session.component == component => {
                session.endpoint.send_app(name, text)
            }
            _ => Err("MultiplayerSession is not active".to_string()),
        };
        if let Err(message) = result {
            emit.push_event(
                component,
                EventSignal::MultiplayerError {
                    phase: "send".into(),
                    message,
                },
            );
        }
    }

    /// Receive session events and publish roster/heartbeat control at `tick_hz`.
    pub fn tick(&mut self, world: &mut World, emit: &mut dyn SignalEmitter, dt_sec: f32) {
        self.tick_at(world, emit, dt_sec, Instant::now());
    }
    fn tick_at(
        &mut self,
        world: &mut World,
        emit: &mut dyn SignalEmitter,
        dt_sec: f32,
        now: Instant,
    ) {
        let Some(session) = &mut self.session else {
            return;
        };
        session.endpoint.poll(now);
        let is_host = session.endpoint.is_host();
        let scope = session.component;
        if let Some(config) = world.get_component_by_id_as_mut::<MultiplayerSessionComponent>(scope)
        {
            config.peer_id = session.endpoint.local_peer_id().unwrap_or(0);
        }

        for event in session.endpoint.take_events() {
            log_event(session, &event, is_host);
            if let MultiplayerEvent::PeerJoined { peer_id, .. } = &event {
                if let Some(ip) = session.endpoint.peer_ip(*peer_id) {
                    if let Some(c) =
                        world.get_component_by_id_as_mut::<MultiplayerSessionComponent>(scope)
                    {
                        c.peer_ips.insert(*peer_id, ip);
                    }
                }
            }
            if let MultiplayerEvent::PeerLeft { peer_id, .. } = &event {
                if let Some(c) =
                    world.get_component_by_id_as_mut::<MultiplayerSessionComponent>(scope)
                {
                    c.peer_ips.remove(peer_id);
                }
            }

            emit.push_event(scope, to_signal(event, is_host));
        }

        waiting_notice(session, is_host, dt_sec);
        session.send_accumulator_sec += dt_sec.max(0.0);
        if session.send_accumulator_sec < session.send_interval_sec {
            return;
        }
        // Never burst to catch up on missed control updates.
        session.send_accumulator_sec %= session.send_interval_sec;
        session.tick += 1;
        session.endpoint.publish(session.tick);
    }
}

/// One CLI line per session event, so a failed join is visible from the
/// terminal (the scene sees the same events as signals).
fn log_event(session: &mut SessionRuntime, event: &MultiplayerEvent, is_host: bool) {
    match event {
        MultiplayerEvent::Connected { peer_id } => {
            if !is_host {
                session.joined = true;
                eprintln!("[multiplayer] joined host at {} as peer {peer_id}", session.addr);
            }
        }
        MultiplayerEvent::PeerJoined { peer_id, name } => {
            session.peers += 1;
            let from = session.endpoint.peer_ip(*peer_id).unwrap_or_else(|| "?".into());
            eprintln!("[multiplayer] '{name}' joined (peer {peer_id}, {from})");
        }
        MultiplayerEvent::PeerLeft { peer_id, name } => {
            session.peers = session.peers.saturating_sub(1);
            eprintln!("[multiplayer] '{name}' left (peer {peer_id})");
        }
        MultiplayerEvent::Error { phase, message } => {
            eprintln!("[multiplayer] {phase} error: {message}");
        }
        MultiplayerEvent::App { .. } => {}
    }
}

/// While nobody is connected, what to check: once for a host, and with
/// growing gaps for a client.
fn waiting_notice(session: &mut SessionRuntime, is_host: bool, dt_sec: f32) {
    let waiting = if is_host { session.peers == 0 } else { !session.joined };
    if !waiting {
        session.quiet_sec = 0.0;
        session.notices = 0;
        return;
    }
    if is_host && session.notices > 0 {
        return;
    }
    session.quiet_sec += dt_sec.max(0.0);
    let wait = (WAITING_NOTICE_SEC * 2f32.powi(session.notices.min(8) as i32)).min(MAX_WAITING_NOTICE_SEC);
    if session.quiet_sec < wait {
        return;
    }
    session.quiet_sec = 0.0;
    session.notices += 1;
    let port = session.addr.rsplit(':').next().unwrap_or("?");
    if is_host {
        eprintln!(
            "[multiplayer] hosting on {}, no one has joined yet. The other player runs the same \
             scene with MITTENS_MULTIPLAYER_ROLE=client MITTENS_MULTIPLAYER_ADDR=<this machine's IP>:{port}; \
             UDP {port} (and the scene's own ports) must reach this machine.",
            session.addr
        );
    } else {
        eprintln!(
            "[multiplayer] no reply from the host at {} yet. Check: the host is running the same \
             scene and hosting (MITTENS_MULTIPLAYER_ROLE unset or host, not client); the address is \
             its IP (e.g. its Tailscale IP); UDP {port} and the scene's own ports are allowed both \
             ways (firewall, tailnet rules); both are on the same commit.",
            session.addr
        );
    }
}

fn to_signal(event: MultiplayerEvent, is_host: bool) -> EventSignal {
    match event {
        MultiplayerEvent::Connected { peer_id } => {
            EventSignal::MultiplayerConnected { peer_id, is_host }
        }
        MultiplayerEvent::PeerJoined { peer_id, name } => {
            EventSignal::MultiplayerPeerJoined { peer_id, name }
        }
        MultiplayerEvent::PeerLeft { peer_id, name } => {
            EventSignal::MultiplayerPeerLeft { peer_id, name }
        }
        MultiplayerEvent::App { from, name, text } => {
            EventSignal::MultiplayerMessage { from, name, text }
        }
        MultiplayerEvent::Error { phase, message } => EventSignal::MultiplayerError {
            phase: phase.into(),
            message,
        },
    }
}
