//! `VoiceSendSystem`: one send worker per playing process. It reads
//! microphone PCM, resamples it to the codec rate, decides per 20 ms frame
//! whether to send (`VoiceGate`: mute, push-to-talk, voice activation),
//! encodes each sent frame once, and hands the packet to its outlets: the
//! local loopback queue and/or the voice socket's peers.

use std::net::{SocketAddr, UdpSocket};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::mpsc;
use std::thread::JoinHandle;
use std::time::Instant;

use rtrb::Producer;

use super::codec::{
    LinearResampler, MAX_DATAGRAM_BYTES, VOICE_FRAME_SAMPLES, VOICE_SAMPLE_RATE, VoiceEncoder,
    VoicePacket,
};
use super::{LOOPBACK_SPEAKER, WORKER_POLL, max_ns};
use crate::engine::ecs::component::{VoiceGate, VoiceMode};
use crate::engine::ecs::system::audio_input_system::PcmTap;

/// Voice activation closes below this share of the opening threshold.
pub(crate) const CLOSE_RATIO: f32 = 0.6;
/// Frames kept while not sending and sent first when sending starts, so
/// the start of a word isn't lost to the activation delay (40 ms).
pub(crate) const PREROLL_FRAMES: usize = 2;
const FRAME_MS: f32 = VOICE_FRAME_SAMPLES as f32 * 1000.0 / VOICE_SAMPLE_RATE as f32;

/// Cumulative counters, read by the main thread for the stats line.
#[derive(Debug, Default)]
pub(crate) struct SendStats {
    /// Frames encoded (pre-roll included).
    pub frames: AtomicU64,
    /// Frames captured but not sent (silence, mute, push-to-talk up).
    pub held: AtomicU64,
    pub bytes: AtomicU64,
    pub encode_ns: AtomicU64,
    pub worst_encode_ns: AtomicU64,
    pub datagrams: AtomicU64,
    pub send_errors: AtomicU64,
    /// Packets the loopback queue refused (its receiver fell behind).
    pub outlet_full: AtomicU64,
    pub encode_errors: AtomicU64,
    /// Microphone samples the capture callback dropped (this worker fell
    /// behind), from the current tap.
    pub mic_dropped: AtomicU64,
}

/// The voice socket and the id this peer sends as.
#[derive(Debug)]
pub(crate) struct NetworkOutlet {
    pub socket: UdpSocket,
    pub sender: u32,
}

enum SendControl {
    Capture(PcmTap),
    Gate(Arc<VoiceGate>),
    Loopback(Option<Producer<VoicePacket>>),
    Network(Option<NetworkOutlet>),
    Targets(Vec<SocketAddr>),
}

#[derive(Default)]
pub(crate) struct VoiceSendSystem {
    worker: Option<SendWorker>,
}

struct SendWorker {
    control: mpsc::Sender<SendControl>,
    stop: Arc<AtomicBool>,
    thread: Option<JoinHandle<()>>,
    stats: Arc<SendStats>,
}

impl VoiceSendSystem {
    pub(crate) fn is_running(&self) -> bool {
        self.worker.is_some()
    }

    /// Starts the worker, replacing a running one. `stream` identifies this
    /// encoder run in every packet.
    pub(crate) fn start(&mut self, stream: u32, gate: Arc<VoiceGate>) {
        self.stop();
        let (control, inbox) = mpsc::channel();
        let stop = Arc::new(AtomicBool::new(false));
        let stats = Arc::new(SendStats::default());
        let thread = {
            let stop = stop.clone();
            let stats = stats.clone();
            std::thread::Builder::new()
                .name("voice-send".into())
                .spawn(move || run(stream, gate, inbox, stop, stats))
        };
        match thread {
            Ok(thread) => {
                self.worker = Some(SendWorker {
                    control,
                    stop,
                    thread: Some(thread),
                    stats,
                })
            }
            Err(error) => eprintln!("[Voice] cannot start the send worker: {error}"),
        }
    }

    fn send(&self, message: SendControl) {
        if let Some(worker) = &self.worker {
            let _ = worker.control.send(message);
        }
    }

    /// Hands the worker the microphone's newest tap.
    pub(crate) fn attach_capture(&mut self, tap: PcmTap) {
        self.send(SendControl::Capture(tap));
    }
    pub(crate) fn set_gate(&mut self, gate: Arc<VoiceGate>) {
        self.send(SendControl::Gate(gate));
    }
    pub(crate) fn set_loopback(&mut self, outlet: Option<Producer<VoicePacket>>) {
        self.send(SendControl::Loopback(outlet));
    }
    pub(crate) fn set_network(&mut self, outlet: Option<NetworkOutlet>) {
        self.send(SendControl::Network(outlet));
    }
    pub(crate) fn set_targets(&mut self, targets: Vec<SocketAddr>) {
        self.send(SendControl::Targets(targets));
    }

    pub(crate) fn stats(&self) -> Option<&SendStats> {
        self.worker.as_ref().map(|worker| &*worker.stats)
    }

    pub(crate) fn stop(&mut self) {
        self.worker = None;
    }
}

impl Drop for SendWorker {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

impl std::fmt::Debug for VoiceSendSystem {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("VoiceSendSystem")
            .field("running", &self.is_running())
            .finish()
    }
}

fn run(
    stream: u32,
    gate: Arc<VoiceGate>,
    inbox: mpsc::Receiver<SendControl>,
    stop: Arc<AtomicBool>,
    stats: Arc<SendStats>,
) {
    let encoder = match VoiceEncoder::new() {
        Ok(encoder) => encoder,
        Err(error) => {
            eprintln!("[Voice] cannot create the Opus encoder: {error}");
            return;
        }
    };
    let mut transmitter = Transmitter::new(stream, encoder, gate, stats.clone());
    let mut capture: Option<PcmTap> = None;
    let mut resampler = LinearResampler::new(VOICE_SAMPLE_RATE, VOICE_SAMPLE_RATE);
    while !stop.load(Ordering::Acquire) {
        while let Ok(message) = inbox.try_recv() {
            match message {
                SendControl::Capture(tap) => {
                    resampler = LinearResampler::new(tap.sample_rate, VOICE_SAMPLE_RATE);
                    // A partial frame from the old device would splice two
                    // streams together; start the next frame clean.
                    transmitter.discard_partial();
                    capture = Some(tap);
                }
                SendControl::Gate(gate) => transmitter.gate = gate,
                SendControl::Loopback(outlet) => transmitter.sender.loopback = outlet,
                SendControl::Network(outlet) => transmitter.sender.network = outlet,
                SendControl::Targets(targets) => transmitter.sender.targets = targets,
            }
        }
        if let Some(tap) = capture.as_mut() {
            while let Ok(sample) = tap.pcm.pop() {
                resampler.push(sample, |sample| transmitter.push(sample));
            }
            stats
                .mic_dropped
                .store(tap.dropped.load(Ordering::Relaxed), Ordering::Relaxed);
        }
        std::thread::sleep(WORKER_POLL);
    }
}

/// Voice activation and push-to-talk with a release: decides per frame
/// whether to send.
#[derive(Debug, Default, Clone, Copy)]
pub(crate) struct Activation {
    active: bool,
    hang_frames: u32,
}

impl Activation {
    pub(crate) fn step(
        &mut self,
        mode: VoiceMode,
        muted: bool,
        talking: bool,
        threshold: f32,
        release_ms: f32,
        level: f32,
    ) -> bool {
        // Mute overrides everything, and a release doesn't outlast it.
        if muted {
            *self = Self::default();
            return false;
        }
        let wanted = match mode {
            VoiceMode::Open => true,
            VoiceMode::PushToTalk => talking,
            VoiceMode::VoiceActivation => {
                level >= threshold || (self.active && level >= threshold * CLOSE_RATIO)
            }
        };
        if wanted {
            self.active = true;
            self.hang_frames = (release_ms.max(0.0) / FRAME_MS).round() as u32;
        } else if self.active {
            if self.hang_frames == 0 {
                self.active = false;
            } else {
                self.hang_frames -= 1;
            }
        }
        self.active
    }
}

/// Encodes a frame once and sends it to every outlet.
pub(crate) struct Sender {
    encoder: VoiceEncoder,
    stats: Arc<SendStats>,
    pub(crate) loopback: Option<Producer<VoicePacket>>,
    pub(crate) network: Option<NetworkOutlet>,
    pub(crate) targets: Vec<SocketAddr>,
    packet: VoicePacket,
    datagram: [u8; MAX_DATAGRAM_BYTES],
}

impl Sender {
    fn has_outlet(&self) -> bool {
        self.loopback.is_some() || (self.network.is_some() && !self.targets.is_empty())
    }

    fn send(&mut self, frame: &[f32; VOICE_FRAME_SAMPLES], timestamp: u32) {
        self.packet.timestamp = timestamp;
        let started = Instant::now();
        let encoded = self.encoder.encode(frame, &mut self.packet);
        let elapsed = started.elapsed().as_nanos() as u64;
        self.stats.encode_ns.fetch_add(elapsed, Ordering::Relaxed);
        max_ns(&self.stats.worst_encode_ns, elapsed);
        if let Err(error) = encoded {
            if self.stats.encode_errors.fetch_add(1, Ordering::Relaxed) == 0 {
                eprintln!("[Voice] encode failed: {error}");
            }
            return;
        }
        self.stats.frames.fetch_add(1, Ordering::Relaxed);
        self.stats
            .bytes
            .fetch_add(self.packet.len as u64, Ordering::Relaxed);
        if let Some(loopback) = &mut self.loopback {
            let mut packet = self.packet;
            packet.sender = LOOPBACK_SPEAKER;
            if loopback.push(packet).is_err() {
                self.stats.outlet_full.fetch_add(1, Ordering::Relaxed);
            }
        }
        if let Some(network) = &self.network {
            self.packet.sender = network.sender;
            let len = self.packet.write_datagram(&mut self.datagram);
            for target in &self.targets {
                match network.socket.send_to(&self.datagram[..len], target) {
                    Ok(_) => self.stats.datagrams.fetch_add(1, Ordering::Relaxed),
                    Err(_) => self.stats.send_errors.fetch_add(1, Ordering::Relaxed),
                };
            }
        }
        // Every encoded packet takes a sequence number, so a packet an
        // outlet dropped shows up at the receiver as loss.
        self.packet.sequence = self.packet.sequence.wrapping_add(1);
    }
}

/// Collects 48 kHz samples into 20 ms frames, gates them, and sends the
/// ones that pass (with the pre-roll when sending starts).
pub(crate) struct Transmitter {
    pub(crate) gate: Arc<VoiceGate>,
    pub(crate) sender: Sender,
    stats: Arc<SendStats>,
    activation: Activation,
    sending: bool,
    frame: [f32; VOICE_FRAME_SAMPLES],
    filled: usize,
    /// Media position of `frame`'s first sample.
    timestamp: u32,
    preroll: [[f32; VOICE_FRAME_SAMPLES]; PREROLL_FRAMES],
    preroll_timestamps: [u32; PREROLL_FRAMES],
    preroll_next: usize,
    preroll_count: usize,
}

impl Transmitter {
    pub(crate) fn new(
        stream: u32,
        encoder: VoiceEncoder,
        gate: Arc<VoiceGate>,
        stats: Arc<SendStats>,
    ) -> Self {
        Self {
            gate,
            sender: Sender {
                encoder,
                stats: stats.clone(),
                loopback: None,
                network: None,
                targets: Vec::new(),
                packet: VoicePacket::new(LOOPBACK_SPEAKER, stream),
                datagram: [0; MAX_DATAGRAM_BYTES],
            },
            stats,
            activation: Activation::default(),
            sending: false,
            frame: [0.0; VOICE_FRAME_SAMPLES],
            filled: 0,
            timestamp: 0,
            preroll: [[0.0; VOICE_FRAME_SAMPLES]; PREROLL_FRAMES],
            preroll_timestamps: [0; PREROLL_FRAMES],
            preroll_next: 0,
            preroll_count: 0,
        }
    }

    pub(crate) fn discard_partial(&mut self) {
        // The media timeline still advances over the dropped samples.
        self.timestamp = self.timestamp.wrapping_add(self.filled as u32);
        self.filled = 0;
    }

    #[inline]
    pub(crate) fn push(&mut self, sample: f32) {
        self.frame[self.filled] = sample;
        self.filled += 1;
        if self.filled == VOICE_FRAME_SAMPLES {
            self.filled = 0;
            self.frame_complete();
        }
    }

    fn frame_complete(&mut self) {
        let level = (self.frame.iter().map(|v| v * v).sum::<f32>() / VOICE_FRAME_SAMPLES as f32)
            .sqrt();
        let gate = &self.gate;
        let wanted = self.activation.step(
            gate.mode(),
            gate.muted(),
            gate.talking(),
            gate.threshold(),
            gate.release_ms(),
            level,
        );
        let send = wanted && self.sender.has_outlet();
        gate.report(level, send);
        if send {
            if !self.sending {
                self.send_preroll();
            }
            self.sender.send(&self.frame, self.timestamp);
        } else {
            self.stats.held.fetch_add(1, Ordering::Relaxed);
            self.preroll[self.preroll_next] = self.frame;
            self.preroll_timestamps[self.preroll_next] = self.timestamp;
            self.preroll_next = (self.preroll_next + 1) % PREROLL_FRAMES;
            self.preroll_count = (self.preroll_count + 1).min(PREROLL_FRAMES);
        }
        self.sending = send;
        self.timestamp = self.timestamp.wrapping_add(VOICE_FRAME_SAMPLES as u32);
    }

    fn send_preroll(&mut self) {
        let oldest = (self.preroll_next + PREROLL_FRAMES - self.preroll_count) % PREROLL_FRAMES;
        for offset in 0..self.preroll_count {
            let index = (oldest + offset) % PREROLL_FRAMES;
            self.sender
                .send(&self.preroll[index], self.preroll_timestamps[index]);
        }
        self.preroll_count = 0;
    }
}
