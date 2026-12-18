//! PC voice chat (docs/task/voice-chat-system.md): Opus framing, the send
//! and receive workers, and `VoiceChatSystem`, which decides each frame what
//! they carry. Voice goes to the `MultiplayerSession`'s peers over its own
//! UDP socket when a `VoiceChat` component names a microphone, and plays
//! through `AudioStream.voice(peer_id)` sources;
//! `AudioStream.voice_loopback(input)` plays your own microphone through
//! the codec for a headphone test. With neither, no worker runs.

mod codec;
mod receive;
mod send;

#[cfg(test)]
mod tests;

use std::collections::HashMap;
use std::net::{IpAddr, SocketAddr, UdpSocket};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use self::codec::{VOICE_FRAME_SAMPLES, VOICE_SAMPLE_RATE, VoicePacket};
use self::receive::{NetworkInlet, VoiceReceiveSystem};
use self::send::{NetworkOutlet, VoiceSendSystem};
use crate::engine::ecs::component::{
    AudioInputComponent, AudioStreamComponent, AudioStreamFeed, ComponentRef, QueryRootMode,
    VoiceChatComponent, VoiceGate, VoiceMode, resolve_component_ref,
};
use crate::engine::ecs::system::MultiplayerSystem;
use crate::engine::ecs::system::audio_system::StreamProducer;
use crate::engine::ecs::system::{AudioInputSystem, AudioSystem};
use crate::engine::ecs::{ComponentId, World};

/// How often the workers wake to move audio when nothing arrives sooner.
pub(crate) const WORKER_POLL: Duration = Duration::from_millis(5);
/// Speaker id of the local loopback; session peer ids start at 1.
pub(crate) const LOOPBACK_SPEAKER: u32 = 0;
/// Packets in flight between the send and receive workers on loopback.
const LOOPBACK_PACKET_QUEUE: usize = 64;
const STATS_INTERVAL: Duration = Duration::from_secs(2);

pub(crate) fn max_ns(worst: &AtomicU64, value: u64) {
    worst.fetch_max(value, Ordering::Relaxed);
}

/// An `AudioStream` with a voice feed, and how far it is wired.
#[derive(Debug, Default)]
struct VoiceStream {
    speaker: Option<u32>,
    /// The microphone a loopback stream asks for.
    loopback_input: Option<ComponentId>,
    /// A producer not yet handed to the receive worker.
    producer: Option<StreamProducer>,
    /// The receive worker holds this stream's producer.
    attached: bool,
    /// The producer went with a stopped worker: ask for a new queue.
    needs_reopen: bool,
}

/// What the voice socket is bound for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct NetworkKey {
    local: u32,
    is_host: bool,
    port: u16,
    peer_port: u16,
}

/// The bound voice socket, kept while the port stays the same so a worker
/// restart or a new peer id never has to rebind a port a worker may still
/// hold.
#[derive(Debug)]
struct VoiceSocket {
    port: u16,
    socket: UdpSocket,
}

/// Retry interval for a voice socket that wouldn't bind.
const BIND_RETRY: Duration = Duration::from_secs(2);

/// Owns the voice workers and decides what they carry.
#[derive(Debug, Default)]
pub struct VoiceChatSystem {
    send: VoiceSendSystem,
    receive: VoiceReceiveSystem,
    streams: HashMap<ComponentId, VoiceStream>,
    /// The microphone the send worker is tapping.
    tapped: Option<ComponentId>,
    gate: Option<Arc<VoiceGate>>,
    /// Open gate for a loopback without a `VoiceChat`.
    loopback_gate: Option<Arc<VoiceGate>>,
    loopback_on: bool,
    socket: Option<VoiceSocket>,
    /// What the workers' socket handles are set up for, and the peers they
    /// were last given.
    wired: Option<NetworkKey>,
    wired_peers: Vec<(u32, IpAddr)>,
    bind_failed_at: Option<Instant>,
    roster: Vec<(u32, IpAddr)>,
    next_stream_id: u32,
    report: Option<StatsReport>,
}

impl VoiceChatSystem {
    pub fn tick(
        &mut self,
        world: &World,
        audio: &mut AudioSystem,
        audio_input: &mut AudioInputSystem,
        multiplayer: &MultiplayerSystem,
    ) {
        self.update_streams(world, audio);

        // What's wanted this frame.
        let chat = find_voice_chat(world);
        let chat_input = chat.and_then(|(id, chat)| {
            chat.input
                .as_ref()
                .and_then(|input| resolve_input(world, input, id))
        });
        let loopback_input = self.streams.values().find_map(|s| s.loopback_input);
        let session = multiplayer.media_peers(&mut self.roster);
        let network = match (chat, chat_input, session) {
            (Some((_, chat)), Some(_), Some((local, is_host))) if !self.roster.is_empty() => {
                let (host_port, client_port) = chat.ports;
                Some(if is_host {
                    NetworkKey { local, is_host, port: host_port, peer_port: client_port }
                } else {
                    NetworkKey { local, is_host, port: client_port, peer_port: host_port }
                })
            }
            _ => None,
        };
        let input = chat_input.or(loopback_input);
        let needs_receive = loopback_input.is_some() || network.is_some();
        let needs_send = input.is_some() && needs_receive;
        let gate = match chat {
            Some((_, chat)) if chat_input.is_some() => chat.gate.clone(),
            _ => self
                .loopback_gate
                .get_or_insert_with(|| Arc::new(VoiceGate::new(VoiceMode::Open)))
                .clone(),
        };

        // Workers: started only when something needs them.
        if needs_receive != self.receive.is_running() {
            if needs_receive {
                self.receive.start();
                eprintln!("[Voice] receive worker on");
            } else {
                self.receive.stop();
                eprintln!("[Voice] receive worker off");
            }
            for stream in self.streams.values_mut() {
                if stream.attached {
                    stream.attached = false;
                    stream.needs_reopen = true;
                }
            }
            self.reset_outlets();
        }
        if needs_send != self.send.is_running() {
            if needs_send {
                self.next_stream_id = self.next_stream_id.wrapping_add(1);
                self.send.start(self.next_stream_id, gate.clone());
                self.gate = Some(gate.clone());
                if let Some(input) = self.tapped {
                    // The old worker took the current tap with it.
                    audio_input.renew_pcm_tap(input);
                }
                eprintln!(
                    "[Voice] send worker on: libopus {}, mono {} Hz, {} ms frames",
                    opus::version(),
                    VOICE_SAMPLE_RATE,
                    VOICE_FRAME_SAMPLES as u32 * 1000 / VOICE_SAMPLE_RATE,
                );
            } else {
                self.send.stop();
                self.gate = None;
                eprintln!("[Voice] send worker off");
            }
            self.reset_outlets();
        }
        if self.send.is_running() && !self.gate.as_ref().is_some_and(|g| Arc::ptr_eq(g, &gate)) {
            self.send.set_gate(gate.clone());
            self.gate = Some(gate);
        }

        self.wire_streams(world, audio);
        self.wire_loopback(loopback_input.is_some());
        self.wire_network(network);

        // The microphone feeds the send worker while it runs.
        let wanted_tap = if self.send.is_running() { input } else { None };
        if wanted_tap != self.tapped {
            if let Some(old) = self.tapped {
                audio_input.set_pcm_tap(old, false);
            }
            if let Some(new) = wanted_tap {
                audio_input.set_pcm_tap(new, true);
            }
            self.tapped = wanted_tap;
        }
        if let Some(input) = self.tapped {
            if let Some(tap) = audio_input.take_pcm_tap(input) {
                self.send.attach_capture(tap);
            }
        }

        self.report_stats(audio, loopback_input.is_some());
    }

    /// New stream producers in, removed streams out, feeds resolved.
    fn update_streams(&mut self, world: &World, audio: &mut AudioSystem) {
        for (id, producer) in audio.take_opened_streams() {
            let stream = self.streams.entry(id).or_default();
            stream.producer = Some(producer);
            stream.attached = false;
            stream.needs_reopen = false;
        }
        let receive = &mut self.receive;
        self.streams.retain(|&id, stream| {
            let feed = world
                .get_component_by_id_as::<AudioStreamComponent>(id)
                .map(|component| &component.feed);
            let (speaker, loopback_input) = match feed {
                Some(AudioStreamFeed::VoicePeer(peer)) => (Some(*peer), None),
                Some(AudioStreamFeed::VoiceLoopback(input)) => (
                    Some(LOOPBACK_SPEAKER),
                    // Unresolved for now: try again next frame.
                    resolve_input(world, input, id),
                ),
                // Gone, or not a voice stream.
                Some(AudioStreamFeed::None) | None => (None, None),
            };
            if speaker.is_none() {
                if stream.attached {
                    if let Some(old) = stream.speaker {
                        receive.forget(old);
                    }
                }
                return false;
            }
            stream.speaker = speaker;
            stream.loopback_input = loopback_input;
            true
        });
    }

    /// Hands waiting producers to the receive worker; asks for new queues
    /// for streams whose producer went with a stopped worker.
    fn wire_streams(&mut self, world: &World, audio: &mut AudioSystem) {
        if !self.receive.is_running() {
            return;
        }
        for (&id, stream) in self.streams.iter_mut() {
            if stream.needs_reopen {
                stream.needs_reopen = false;
                audio.reopen_stream(world, id);
                continue;
            }
            let (Some(speaker), Some(producer)) = (stream.speaker, stream.producer.take()) else {
                continue;
            };
            self.receive.attach_playback(speaker, producer);
            stream.attached = true;
        }
    }

    /// Both workers re-learn their outlets and inlets after a (re)start.
    fn reset_outlets(&mut self) {
        self.loopback_on = false;
        self.wired = None;
        self.wired_peers.clear();
        if self.report.is_some() {
            self.report = Some(StatsReport::new());
        }
    }

    fn wire_loopback(&mut self, wanted: bool) {
        let wanted = wanted && self.send.is_running();
        if wanted == self.loopback_on {
            return;
        }
        if wanted {
            let (outlet, inlet) = rtrb::RingBuffer::<VoicePacket>::new(LOOPBACK_PACKET_QUEUE);
            self.send.set_loopback(Some(outlet));
            self.receive.set_loopback(Some(inlet));
            eprintln!("[Voice] loopback on");
        } else {
            self.send.set_loopback(None);
            self.receive.set_loopback(None);
            eprintln!("[Voice] loopback off");
        }
        self.loopback_on = wanted;
    }

    fn wire_network(&mut self, wanted: Option<NetworkKey>) {
        let Some(key) = wanted else {
            if self.wired.is_some() {
                self.send.set_network(None);
                self.receive.set_network(None);
                self.wired = None;
                self.wired_peers.clear();
            }
            // Close the port once nobody needs it.
            if self.socket.take().is_some() {
                eprintln!("[Voice] voice socket closed");
            }
            return;
        };
        if self.socket.as_ref().is_none_or(|socket| socket.port != key.port) {
            if self
                .bind_failed_at
                .is_some_and(|at| at.elapsed() < BIND_RETRY)
            {
                return;
            }
            match UdpSocket::bind(("0.0.0.0", key.port)) {
                Ok(socket) => {
                    self.socket = Some(VoiceSocket {
                        port: key.port,
                        socket,
                    });
                    self.wired = None;
                    self.bind_failed_at = None;
                }
                Err(error) => {
                    if self.bind_failed_at.is_none() {
                        eprintln!(
                            "[Voice] cannot bind the voice socket on UDP {}: {error} (retrying every {} s)",
                            key.port,
                            BIND_RETRY.as_secs()
                        );
                    }
                    self.bind_failed_at = Some(Instant::now());
                    return;
                }
            }
        }
        if self.wired != Some(key) {
            let Some(socket) = self.socket.as_ref() else {
                return;
            };
            let handles = socket
                .socket
                .try_clone()
                .and_then(|send| Ok((send, socket.socket.try_clone()?)));
            let (send_socket, receive_socket) = match handles {
                Ok(handles) => handles,
                Err(error) => {
                    eprintln!("[Voice] cannot share the voice socket: {error}");
                    return;
                }
            };
            self.send.set_network(Some(NetworkOutlet {
                socket: send_socket,
                sender: key.local,
            }));
            self.receive.set_network(Some(NetworkInlet {
                socket: receive_socket,
                local: key.local,
            }));
            self.wired = Some(key);
            self.wired_peers.clear();
            eprintln!(
                "[Voice] voice socket on UDP {} as peer {} ({}); peers on UDP {}",
                key.port,
                key.local,
                if key.is_host { "host" } else { "client" },
                key.peer_port,
            );
        }
        if self.wired_peers == self.roster {
            return;
        }
        self.wired_peers.clone_from(&self.roster);
        let targets: Vec<SocketAddr> = self
            .wired_peers
            .iter()
            .map(|&(_, ip)| SocketAddr::new(ip, key.peer_port))
            .collect();
        let accepted = self.wired_peers.iter().map(|&(_, ip)| ip).collect();
        let relay = if key.is_host {
            targets.clone()
        } else {
            Vec::new()
        };
        self.send.set_targets(targets);
        self.receive.set_peers(accepted, relay);
        eprintln!(
            "[Voice] peers: {}",
            self.wired_peers
                .iter()
                .map(|(id, ip)| format!("{id}@{ip}"))
                .collect::<Vec<_>>()
                .join(", ")
        );
    }

    /// Every 2 s while a loopback runs, or with MITTENS_VOICE_STATS=1.
    fn report_stats(&mut self, audio: &AudioSystem, loopback: bool) {
        let wanted = self.send.is_running() || self.receive.is_running();
        if !wanted || !(loopback || stats_enabled()) {
            self.report = None;
            return;
        }
        let report = self.report.get_or_insert_with(StatsReport::new);
        let elapsed = report.at.elapsed();
        if elapsed < STATS_INTERVAL {
            return;
        }
        let load = |counter: Option<&AtomicU64>| counter.map_or(0, |c| c.load(Ordering::Relaxed));
        let send = self.send.stats();
        let receive = self.receive.stats();
        let now = StatsSnapshot {
            frames: load(send.map(|s| &s.frames)),
            held: load(send.map(|s| &s.held)),
            bytes: load(send.map(|s| &s.bytes)),
            encode_ns: load(send.map(|s| &s.encode_ns)),
            datagrams: load(send.map(|s| &s.datagrams)),
            packets: load(receive.map(|s| &s.packets)),
            decode_ns: load(receive.map(|s| &s.decode_ns)),
            underruns: self
                .streams
                .keys()
                .filter_map(|&id| audio.stream_underruns(id))
                .sum(),
        };
        let last = report.last;
        let seconds = elapsed.as_secs_f64().max(1e-3);
        let delta = |now: u64, last: u64| now.saturating_sub(last);
        let frames = delta(now.frames, last.frames);
        let packets = delta(now.packets, last.packets);
        let per_frame_ms = |ns: u64, count: u64| ns as f64 / count.max(1) as f64 / 1e6;
        let rate = audio.playback_sample_rate().unwrap_or(VOICE_SAMPLE_RATE) as f64;
        eprintln!(
            "[Voice] sent {:.1} frames/s ({:.1} held), {:.1} kbit/s, {:.1} datagrams/s, encode {:.3} ms/frame (worst {:.3}); received {:.1} packets/s, decode {:.3} ms/frame (worst {:.3}); lost {} late {} reordered {} unheard {} rejected {} relayed {}; dropped: mic {} samples, loopback {} packets, latency {} frames; send errors {}, codec errors {}/{}; playback queue peak {:.1} ms, underruns {}",
            frames as f64 / seconds,
            delta(now.held, last.held) as f64 / seconds,
            delta(now.bytes, last.bytes) as f64 * 8.0 / 1000.0 / seconds,
            delta(now.datagrams, last.datagrams) as f64 / seconds,
            per_frame_ms(delta(now.encode_ns, last.encode_ns), frames),
            load(send.map(|s| &s.worst_encode_ns)) as f64 / 1e6,
            packets as f64 / seconds,
            per_frame_ms(delta(now.decode_ns, last.decode_ns), packets),
            load(receive.map(|s| &s.worst_decode_ns)) as f64 / 1e6,
            load(receive.map(|s| &s.lost)),
            load(receive.map(|s| &s.late)),
            load(receive.map(|s| &s.reordered)),
            load(receive.map(|s| &s.unheard)),
            load(receive.map(|s| &s.rejected)),
            load(receive.map(|s| &s.relayed)),
            load(send.map(|s| &s.mic_dropped)),
            load(send.map(|s| &s.outlet_full)),
            load(receive.map(|s| &s.latency_dropped)),
            load(send.map(|s| &s.send_errors)),
            load(send.map(|s| &s.encode_errors)),
            load(receive.map(|s| &s.decode_errors)),
            receive.map_or(0, |s| s.queued.swap(0, Ordering::Relaxed)) as f64 * 1000.0 / rate,
            delta(now.underruns, last.underruns),
        );
        report.at = Instant::now();
        report.last = now;
    }
}

/// The first enabled `VoiceChat` in the scene.
fn find_voice_chat(world: &World) -> Option<(ComponentId, &VoiceChatComponent)> {
    world.ids_of::<VoiceChatComponent>().find_map(|id| {
        world
            .get_component_by_id_as::<VoiceChatComponent>(id)
            .filter(|chat| chat.enabled)
            .map(|chat| (id, chat))
    })
}

fn resolve_input(world: &World, input: &ComponentRef, owner: ComponentId) -> Option<ComponentId> {
    resolve_component_ref(world, input, Some(owner), QueryRootMode::WorldRoot).filter(|&input| {
        world
            .get_component_by_id_as::<AudioInputComponent>(input)
            .is_some_and(|input| input.enabled)
    })
}

fn stats_enabled() -> bool {
    static ENABLED: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *ENABLED.get_or_init(|| std::env::var("MITTENS_VOICE_STATS").is_ok_and(|v| v == "1"))
}

#[derive(Debug, Clone, Copy, Default)]
struct StatsSnapshot {
    frames: u64,
    held: u64,
    bytes: u64,
    encode_ns: u64,
    datagrams: u64,
    packets: u64,
    decode_ns: u64,
    underruns: u64,
}

#[derive(Debug)]
struct StatsReport {
    at: Instant,
    last: StatsSnapshot,
}

impl StatsReport {
    fn new() -> Self {
        Self {
            at: Instant::now(),
            last: StatsSnapshot::default(),
        }
    }
}
