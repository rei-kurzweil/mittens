//! `VoiceReceiveSystem`: one receive worker per playing process. It takes
//! voice packets from its inlets (the local loopback queue and/or the voice
//! socket), puts each speaker's packets back in order, decodes them,
//! conceals gaps, and pushes PCM at the playback rate into that speaker's
//! `AudioStream` queue. A host also relays each client's datagrams to the
//! other clients, which don't know each other's addresses.

use std::collections::HashMap;
use std::net::{IpAddr, SocketAddr, UdpSocket};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use rtrb::Consumer;

use super::codec::{
    LinearResampler, MAX_DATAGRAM_BYTES, VOICE_FRAME_SAMPLES, VOICE_SAMPLE_RATE, VoiceDecoder,
    VoicePacket,
};
use super::{WORKER_POLL, max_ns};
use crate::engine::ecs::system::audio_system::StreamProducer;

/// Concealed frames at most for one gap; past that the decoder restarts.
const MAX_CONCEALED_FRAMES: u32 = 5;
/// Packets held while waiting for a missing one (60 ms of audio).
pub(crate) const REORDER_SLOTS: usize = 3;
/// How long held packets wait for a missing one before it counts as lost.
pub(crate) const REORDER_WAIT: Duration = Duration::from_millis(40);
/// Queued playback above which a frame is dropped rather than queued, so
/// capture/playback clock drift and bursts can't grow the latency.
const MAX_PLAYBACK_QUEUE_SEC: f32 = 0.12;
/// Datagrams read per wake before the worker services its other work.
const MAX_DATAGRAMS_PER_WAKE: usize = 64;

/// Cumulative counters, read by the main thread for the stats line.
#[derive(Debug, Default)]
pub(crate) struct ReceiveStats {
    pub packets: AtomicU64,
    pub decode_ns: AtomicU64,
    pub worst_decode_ns: AtomicU64,
    /// Frames missing from a sequence (concealed up to a limit).
    pub lost: AtomicU64,
    /// Duplicates and packets older than one already played.
    pub late: AtomicU64,
    /// Packets that arrived out of order and were put back in place.
    pub reordered: AtomicU64,
    /// Packets from a peer nothing plays (not decoded).
    pub unheard: AtomicU64,
    /// Datagrams that weren't voice packets or came from outside the roster.
    pub rejected: AtomicU64,
    pub relayed: AtomicU64,
    /// Frames dropped because the playback queue was over its bound.
    pub latency_dropped: AtomicU64,
    pub decode_errors: AtomicU64,
    /// Largest playback queue after a push since the last stats line, in
    /// playback-rate samples (the stats line resets it).
    pub queued: AtomicU64,
}

/// The voice socket as the receiver uses it: whom to accept from and, on
/// the host, whom to relay to.
#[derive(Debug)]
pub(crate) struct NetworkInlet {
    pub socket: UdpSocket,
    /// This peer's own id, ignored if a relay echoes it back.
    pub local: u32,
}

enum ReceiveControl {
    Playback(u32, StreamProducer),
    Forget(u32),
    Loopback(Option<Consumer<VoicePacket>>),
    Network(Option<NetworkInlet>),
    /// Addresses whose datagrams are accepted, and the relay targets (the
    /// host's clients; empty on a client).
    Peers {
        accepted: Vec<IpAddr>,
        relay: Vec<SocketAddr>,
    },
}

#[derive(Default)]
pub(crate) struct VoiceReceiveSystem {
    worker: Option<ReceiveWorker>,
}

struct ReceiveWorker {
    control: mpsc::Sender<ReceiveControl>,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
    stats: Arc<ReceiveStats>,
}

impl VoiceReceiveSystem {
    pub(crate) fn is_running(&self) -> bool {
        self.worker.is_some()
    }

    /// Starts the worker, replacing a running one (whose playback queues
    /// go with it).
    pub(crate) fn start(&mut self) {
        self.stop();
        let (control, inbox) = mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        let stats = Arc::new(ReceiveStats::default());
        let thread = {
            let stop = stop.clone();
            let stats = stats.clone();
            std::thread::Builder::new()
                .name("voice-receive".into())
                .spawn(move || run(inbox, stop, stats))
        };
        match thread {
            Ok(thread) => {
                self.worker = Some(ReceiveWorker {
                    control,
                    stop,
                    thread: Some(thread),
                    stats,
                })
            }
            Err(error) => eprintln!("[Voice] cannot start the receive worker: {error}"),
        }
    }

    fn send(&self, message: ReceiveControl) {
        if let Some(worker) = &self.worker {
            let _ = worker.control.send(message);
        }
    }

    /// Where `speaker`'s decoded voice plays from now on.
    pub(crate) fn attach_playback(&mut self, speaker: u32, playback: StreamProducer) {
        self.send(ReceiveControl::Playback(speaker, playback));
    }
    /// Stop decoding `speaker` (its stream is gone).
    pub(crate) fn forget(&mut self, speaker: u32) {
        self.send(ReceiveControl::Forget(speaker));
    }
    pub(crate) fn set_loopback(&mut self, inlet: Option<Consumer<VoicePacket>>) {
        self.send(ReceiveControl::Loopback(inlet));
    }
    pub(crate) fn set_network(&mut self, inlet: Option<NetworkInlet>) {
        self.send(ReceiveControl::Network(inlet));
    }
    pub(crate) fn set_peers(&mut self, accepted: Vec<IpAddr>, relay: Vec<SocketAddr>) {
        self.send(ReceiveControl::Peers { accepted, relay });
    }

    pub(crate) fn stats(&self) -> Option<&ReceiveStats> {
        self.worker.as_ref().map(|worker| &*worker.stats)
    }

    pub(crate) fn stop(&mut self) {
        self.worker = None;
    }
}

impl Drop for ReceiveWorker {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

impl std::fmt::Debug for VoiceReceiveSystem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("VoiceReceiveSystem")
            .field("running", &self.is_running())
            .finish()
    }
}

fn run(inbox: mpsc::Receiver<ReceiveControl>, stop: Arc<AtomicBool>, stats: Arc<ReceiveStats>) {
    let mut speakers: HashMap<u32, Speaker> = HashMap::new();
    let mut loopback: Option<Consumer<VoicePacket>> = None;
    let mut network: Option<NetworkInlet> = None;
    let mut accepted: Vec<IpAddr> = Vec::new();
    let mut relay: Vec<SocketAddr> = Vec::new();
    let mut datagram = [0u8; MAX_DATAGRAM_BYTES + 1];
    while !stop.load(Ordering::Acquire) {
        while let Ok(message) = inbox.try_recv() {
            match message {
                ReceiveControl::Playback(speaker, playback) => match speakers.get_mut(&speaker) {
                    Some(existing) => existing.set_playback(playback),
                    None => match VoiceDecoder::new() {
                        Ok(decoder) => {
                            let mut created = Speaker::new(decoder, stats.clone());
                            created.set_playback(playback);
                            speakers.insert(speaker, created);
                        }
                        Err(error) => eprintln!("[Voice] cannot create the Opus decoder: {error}"),
                    },
                },
                ReceiveControl::Forget(speaker) => {
                    speakers.remove(&speaker);
                }
                ReceiveControl::Loopback(inlet) => loopback = inlet,
                ReceiveControl::Network(inlet) => {
                    if let Some(inlet) = &inlet {
                        // Blocks for at most one poll, so a datagram is
                        // handled as it arrives.
                        let _ = inlet.socket.set_read_timeout(Some(WORKER_POLL));
                    }
                    network = inlet;
                }
                ReceiveControl::Peers {
                    accepted: next_accepted,
                    relay: next_relay,
                } => {
                    accepted = next_accepted;
                    relay = next_relay;
                }
            }
        }
        let now = Instant::now();
        if let Some(inlet) = loopback.as_mut() {
            while let Ok(packet) = inlet.pop() {
                deliver(&mut speakers, &stats, &packet, now);
            }
        }
        match &network {
            Some(inlet) => {
                // Each read waits up to one poll (the read timeout), so a
                // datagram is handled as it arrives.
                for _ in 0..MAX_DATAGRAMS_PER_WAKE {
                    let (len, from) = match inlet.socket.recv_from(&mut datagram) {
                        Ok(received) => received,
                        Err(error)
                            if matches!(
                                error.kind(),
                                std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut
                            ) =>
                        {
                            break;
                        }
                        // Windows reports an earlier send's ICMP "port
                        // unreachable" (a peer not listening yet) here.
                        Err(error) if error.kind() == std::io::ErrorKind::ConnectionReset => {
                            continue;
                        }
                        Err(_) => {
                            std::thread::sleep(WORKER_POLL);
                            break;
                        }
                    };
                    let bytes = &datagram[..len];
                    let packet = if accepted.contains(&from.ip()) {
                        VoicePacket::read_datagram(bytes)
                    } else {
                        None
                    };
                    let Some(packet) = packet else {
                        stats.rejected.fetch_add(1, Ordering::Relaxed);
                        continue;
                    };
                    if packet.sender == inlet.local {
                        continue;
                    }
                    for target in relay.iter().filter(|&&target| target != from) {
                        if inlet.socket.send_to(bytes, target).is_ok() {
                            stats.relayed.fetch_add(1, Ordering::Relaxed);
                        }
                    }
                    deliver(&mut speakers, &stats, &packet, Instant::now());
                }
            }
            None => std::thread::sleep(WORKER_POLL),
        }
        let now = Instant::now();
        for speaker in speakers.values_mut() {
            speaker.flush_stale(now);
        }
    }
}

fn deliver(
    speakers: &mut HashMap<u32, Speaker>,
    stats: &ReceiveStats,
    packet: &VoicePacket,
    now: Instant,
) {
    match speakers.get_mut(&packet.sender) {
        Some(speaker) => speaker.receive(packet, now),
        None => {
            stats.unheard.fetch_add(1, Ordering::Relaxed);
        }
    }
}

/// Decode state for one incoming voice: in-order delivery with a small
/// reorder window, concealment of lost frames, and the playback queue.
pub(crate) struct Speaker {
    decoder: VoiceDecoder,
    stats: Arc<ReceiveStats>,
    stream: Option<u32>,
    /// Next sequence to play.
    expected: u32,
    /// `pending[i]` holds sequence `expected + i` once it has arrived
    /// (slot 0 is always empty between calls).
    pending: [Option<VoicePacket>; REORDER_SLOTS + 1],
    waiting_since: Option<Instant>,
    concealed_run: u32,
    pcm: [f32; VOICE_FRAME_SAMPLES],
    playback: Option<StreamProducer>,
    resampler: LinearResampler,
    max_queued: usize,
}

impl Speaker {
    pub(crate) fn new(decoder: VoiceDecoder, stats: Arc<ReceiveStats>) -> Self {
        Self {
            decoder,
            stats,
            stream: None,
            expected: 0,
            pending: [None; REORDER_SLOTS + 1],
            waiting_since: None,
            concealed_run: 0,
            pcm: [0.0; VOICE_FRAME_SAMPLES],
            playback: None,
            resampler: LinearResampler::new(VOICE_SAMPLE_RATE, VOICE_SAMPLE_RATE),
            max_queued: 0,
        }
    }

    pub(crate) fn set_playback(&mut self, playback: StreamProducer) {
        self.resampler = LinearResampler::new(VOICE_SAMPLE_RATE, playback.sample_rate);
        self.max_queued = (playback.sample_rate as f32 * MAX_PLAYBACK_QUEUE_SEC) as usize;
        self.playback = Some(playback);
    }

    pub(crate) fn receive(&mut self, packet: &VoicePacket, now: Instant) {
        if self.stream != Some(packet.stream) {
            // A new encoder run: start over from its first packet here.
            self.decoder.reset();
            self.stream = Some(packet.stream);
            self.expected = packet.sequence;
            self.pending = [None; REORDER_SLOTS + 1];
            self.waiting_since = None;
        }
        let mut ahead = packet.sequence.wrapping_sub(self.expected);
        if ahead > u32::MAX / 2 {
            self.stats.late.fetch_add(1, Ordering::Relaxed);
            return;
        }
        if ahead as usize > REORDER_SLOTS + MAX_CONCEALED_FRAMES as usize {
            // Too far to bridge: drop what was held and restart here.
            self.stats.lost.fetch_add(ahead as u64, Ordering::Relaxed);
            self.decoder.reset();
            self.expected = packet.sequence;
            self.pending = [None; REORDER_SLOTS + 1];
            self.waiting_since = None;
            ahead = 0;
        }
        // Beyond the window: stop waiting for the oldest missing frames.
        while ahead as usize > REORDER_SLOTS {
            if self.pending[0].is_some() {
                self.play_next();
            } else {
                self.give_up_one();
            }
            ahead -= 1;
        }
        let slot = ahead as usize;
        if self.pending[slot].is_some() {
            self.stats.late.fetch_add(1, Ordering::Relaxed);
            return;
        }
        self.stats.packets.fetch_add(1, Ordering::Relaxed);
        if slot > 0 {
            self.waiting_since.get_or_insert(now);
        } else if self.waiting_since.is_some() {
            self.stats.reordered.fetch_add(1, Ordering::Relaxed);
        }
        self.pending[slot] = Some(*packet);
        self.drain();
    }

    /// Gives up on missing frames that held packets have waited too long for.
    pub(crate) fn flush_stale(&mut self, now: Instant) {
        let Some(since) = self.waiting_since else {
            return;
        };
        if now.duration_since(since) < REORDER_WAIT {
            return;
        }
        while self.pending.iter().any(Option::is_some) {
            if self.pending[0].is_none() {
                self.give_up_one();
            }
            self.drain();
        }
    }

    /// Plays every packet that is next in sequence.
    fn drain(&mut self) {
        while self.pending[0].is_some() {
            self.play_next();
        }
        if self.pending.iter().all(Option::is_none) {
            self.waiting_since = None;
        }
    }

    fn play_next(&mut self) {
        if let Some(packet) = self.pending[0].take() {
            self.concealed_run = 0;
            self.decode(packet.payload());
        }
        self.advance();
    }

    /// The next frame is lost: conceal it (within a limit) and move on.
    fn give_up_one(&mut self) {
        self.stats.lost.fetch_add(1, Ordering::Relaxed);
        if self.concealed_run < MAX_CONCEALED_FRAMES {
            self.concealed_run += 1;
            self.decode(&[]);
        }
        self.advance();
    }

    fn advance(&mut self) {
        self.expected = self.expected.wrapping_add(1);
        self.pending.rotate_left(1);
        self.pending[REORDER_SLOTS] = None;
    }

    /// Decodes (or conceals, for an empty payload) one frame and queues it.
    fn decode(&mut self, payload: &[u8]) {
        let started = Instant::now();
        let decoded = self.decoder.decode(payload, &mut self.pcm);
        let elapsed = started.elapsed().as_nanos() as u64;
        self.stats.decode_ns.fetch_add(elapsed, Ordering::Relaxed);
        max_ns(&self.stats.worst_decode_ns, elapsed);
        match decoded {
            Ok(samples) => self.play(samples.min(VOICE_FRAME_SAMPLES)),
            Err(error) => {
                if self.stats.decode_errors.fetch_add(1, Ordering::Relaxed) == 0 {
                    eprintln!("[Voice] decode failed: {error}");
                }
            }
        }
    }

    fn play(&mut self, samples: usize) {
        let Some(playback) = self.playback.as_mut() else {
            return;
        };
        let capacity = playback.pcm.buffer().capacity();
        let queued = capacity - playback.pcm.slots();
        if queued > self.max_queued {
            self.stats.latency_dropped.fetch_add(1, Ordering::Relaxed);
            return;
        }
        let resampler = &mut self.resampler;
        for &sample in &self.pcm[..samples] {
            resampler.push(sample, |sample| {
                let _ = playback.pcm.push(sample);
            });
        }
        let queued = capacity - playback.pcm.slots();
        max_ns(&self.stats.queued, queued as u64);
    }
}
