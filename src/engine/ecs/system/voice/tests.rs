use std::net::{IpAddr, Ipv4Addr, SocketAddr, UdpSocket};
use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::{Duration, Instant};

use super::LOOPBACK_SPEAKER;
use super::codec::{
    LinearResampler, MAX_DATAGRAM_BYTES, VOICE_FRAME_SAMPLES, VOICE_SAMPLE_RATE, VoiceDecoder,
    VoiceEncoder, VoicePacket,
};
use super::receive::{
    NetworkInlet, REORDER_WAIT, ReceiveStats, Speaker, VoiceReceiveSystem,
};
use super::send::{
    Activation, NetworkOutlet, PREROLL_FRAMES, SendStats, Transmitter, VoiceSendSystem,
};
use crate::engine::ecs::component::{VoiceGate, VoiceMode};
use crate::engine::ecs::system::audio_input_system::PcmTap;
use crate::engine::ecs::system::audio_system::StreamProducer;

/// A voiced test signal: a 140 Hz glottal-like harmonic series under a slow
/// vowel-ish envelope, so Opus's speech modes see something speech-shaped.
fn voiced(samples: usize, rate: u32) -> Vec<f32> {
    (0..samples)
        .map(|i| {
            let t = i as f32 / rate as f32;
            let f0 = 140.0 * (1.0 + 0.03 * (std::f32::consts::TAU * 5.0 * t).sin());
            let mut value = 0.0;
            for harmonic in 1..=12 {
                let h = harmonic as f32;
                // Two broad formant humps around 700 Hz and 1.2 kHz.
                let frequency = f0 * h;
                let formant = (-((frequency - 700.0) / 300.0).powi(2)).exp()
                    + 0.6 * (-((frequency - 1200.0) / 400.0).powi(2)).exp()
                    + 0.05;
                value += formant / h * (std::f32::consts::TAU * f0 * h * t).sin();
            }
            0.25 * value * (0.6 + 0.4 * (std::f32::consts::TAU * 2.0 * t).sin())
        })
        .collect()
}

fn energy(samples: &[f32]) -> f32 {
    samples.iter().map(|v| v * v).sum::<f32>() / samples.len().max(1) as f32
}

/// Best normalised correlation of `decoded` against `source` over codec
/// delays up to `max_lag` samples.
fn best_correlation(source: &[f32], decoded: &[f32], max_lag: usize) -> f32 {
    let mut best = 0.0_f32;
    for lag in 0..max_lag {
        let n = source.len().min(decoded.len().saturating_sub(lag));
        let (mut cross, mut a, mut b) = (0.0_f64, 0.0_f64, 0.0_f64);
        for i in 0..n {
            let x = source[i] as f64;
            let y = decoded[i + lag] as f64;
            cross += x * y;
            a += x * x;
            b += y * y;
        }
        if a > 0.0 && b > 0.0 {
            best = best.max((cross / (a * b).sqrt()) as f32);
        }
    }
    best
}

fn round_trip(source: &[f32]) -> (Vec<f32>, Vec<usize>) {
    let mut encoder = VoiceEncoder::new().unwrap();
    let mut decoder = VoiceDecoder::new().unwrap();
    let mut packet = VoicePacket::new(1, 1);
    let mut out = [0.0_f32; VOICE_FRAME_SAMPLES];
    let mut decoded = Vec::with_capacity(source.len());
    let mut sizes = Vec::new();
    for chunk in source.chunks_exact(VOICE_FRAME_SAMPLES) {
        let frame: &[f32; VOICE_FRAME_SAMPLES] = chunk.try_into().unwrap();
        encoder.encode(frame, &mut packet).unwrap();
        sizes.push(packet.len as usize);
        let n = decoder.decode(packet.payload(), &mut out).unwrap();
        decoded.extend_from_slice(&out[..n]);
    }
    (decoded, sizes)
}

#[test]
fn opus_round_trip_keeps_a_voiced_signal_at_the_target_bitrate() {
    let source = voiced(VOICE_SAMPLE_RATE as usize, VOICE_SAMPLE_RATE);
    let (decoded, sizes) = round_trip(&source);
    assert_eq!(decoded.len(), source.len());

    // Skip the first 100 ms while the encoder settles.
    let settle = VOICE_SAMPLE_RATE as usize / 10;
    let correlation = best_correlation(&source[settle..], &decoded[settle..], 1_000);
    // SILK and CELT are waveform coders, so the delayed output still
    // tracks the input closely; garbage or silence would be near zero.
    assert!(correlation > 0.5, "correlation {correlation}");
    let ratio = energy(&decoded[settle..]) / energy(&source[settle..]);
    assert!((0.4..2.5).contains(&ratio), "energy ratio {ratio}");

    // 24 kbit/s is about 60 bytes per 20 ms frame.
    let mean = sizes.iter().sum::<usize>() as f32 / sizes.len() as f32;
    assert!(mean < 100.0, "mean packet {mean} bytes");
}

#[test]
fn a_lost_frame_is_concealed_rather_than_silent() {
    let source = voiced(VOICE_SAMPLE_RATE as usize / 2, VOICE_SAMPLE_RATE);
    let mut encoder = VoiceEncoder::new().unwrap();
    let mut decoder = VoiceDecoder::new().unwrap();
    let mut packet = VoicePacket::new(1, 1);
    let mut out = [0.0_f32; VOICE_FRAME_SAMPLES];
    for chunk in source.chunks_exact(VOICE_FRAME_SAMPLES).take(10) {
        encoder
            .encode(chunk.try_into().unwrap(), &mut packet)
            .unwrap();
        decoder.decode(packet.payload(), &mut out).unwrap();
    }
    let n = decoder.decode(&[], &mut out).unwrap();
    assert_eq!(n, VOICE_FRAME_SAMPLES);
    assert!(energy(&out) > 1e-5, "concealment was silent");
}

#[test]
fn linear_resampler_emits_the_rate_ratio() {
    for (from, to) in [(44_100, 48_000), (48_000, 44_100), (16_000, 48_000), (48_000, 48_000)] {
        let mut resampler = LinearResampler::new(from, to);
        let mut emitted = 0usize;
        for i in 0..from {
            resampler.push((i as f32 * 0.01).sin(), |_| emitted += 1);
        }
        assert!(
            (emitted as i64 - to as i64).abs() <= 2,
            "{from} -> {to}: {emitted}"
        );
    }
}

fn playback(rate: u32, seconds: f32) -> (StreamProducer, rtrb::Consumer<f32>) {
    let (pcm, consumer) = rtrb::RingBuffer::new((rate as f32 * seconds) as usize);
    (
        StreamProducer {
            pcm,
            sample_rate: rate,
        },
        consumer,
    )
}

fn encoded(source: &[f32]) -> Vec<VoicePacket> {
    let mut encoder = VoiceEncoder::new().unwrap();
    let mut packet = VoicePacket::new(2, 7);
    source
        .chunks_exact(VOICE_FRAME_SAMPLES)
        .enumerate()
        .map(|(i, chunk)| {
            encoder
                .encode(chunk.try_into().unwrap(), &mut packet)
                .unwrap();
            packet.sequence = i as u32;
            packet.timestamp = (i * VOICE_FRAME_SAMPLES) as u32;
            packet
        })
        .collect()
}

fn speaker(rate: u32) -> (Speaker, Arc<ReceiveStats>, rtrb::Consumer<f32>) {
    let stats = Arc::new(ReceiveStats::default());
    let mut speaker = Speaker::new(VoiceDecoder::new().unwrap(), stats.clone());
    let (producer, consumer) = playback(rate, 1.0);
    speaker.set_playback(producer);
    (speaker, stats, consumer)
}

fn count(counter: &AtomicU64) -> u64 {
    counter.load(Ordering::Relaxed)
}

#[test]
fn datagrams_round_trip_and_reject_foreign_bytes() {
    let mut packet = encoded(&voiced(VOICE_FRAME_SAMPLES, VOICE_SAMPLE_RATE))[0];
    packet.sequence = 0xDEAD_BEEF;
    packet.timestamp = u32::MAX - 5;
    let mut datagram = [0u8; MAX_DATAGRAM_BYTES];
    let len = packet.write_datagram(&mut datagram);
    let read = VoicePacket::read_datagram(&datagram[..len]).unwrap();
    assert_eq!(
        (read.sender, read.stream, read.sequence, read.timestamp),
        (2, 7, 0xDEAD_BEEF, u32::MAX - 5)
    );
    assert_eq!(read.payload(), packet.payload());

    assert!(VoicePacket::read_datagram(&datagram[..10]).is_none());
    assert!(VoicePacket::read_datagram(br#"{"v":2,"session":"x"}"#).is_none());
    let mut other_version = datagram;
    other_version[2] = 9;
    assert!(VoicePacket::read_datagram(&other_version[..len]).is_none());
}

#[test]
fn speaker_reorders_and_drops_late_packets() {
    let packets = encoded(&voiced(VOICE_FRAME_SAMPLES * 4, VOICE_SAMPLE_RATE));
    let (mut speaker, stats, mut consumer) = speaker(44_100);
    let now = Instant::now();
    // 0, 1, 3 (held), 2 (fills the gap: 2 and 3 play), then 1 again.
    for &i in &[0usize, 1, 3, 2, 1] {
        speaker.receive(&packets[i], now);
    }
    assert_eq!(count(&stats.packets), 4);
    assert_eq!(count(&stats.lost), 0);
    assert_eq!(count(&stats.reordered), 1);
    assert_eq!(count(&stats.late), 1);
    // Four 20 ms frames at 44.1 kHz.
    let queued = consumer.slots();
    assert!((queued as i64 - 4 * 882).abs() <= 4, "queued {queued}");
    while consumer.pop().is_ok() {}
}

#[test]
fn speaker_conceals_a_gap_once_the_window_moves_past_it() {
    let packets = encoded(&voiced(VOICE_FRAME_SAMPLES * 6, VOICE_SAMPLE_RATE));
    let (mut speaker, stats, consumer) = speaker(VOICE_SAMPLE_RATE);
    let now = Instant::now();
    // 1 never arrives; 2, 3, 4 wait for it; 5 is past the window.
    for &i in &[0usize, 2, 3, 4] {
        speaker.receive(&packets[i], now);
    }
    assert_eq!(consumer.slots(), VOICE_FRAME_SAMPLES);
    speaker.receive(&packets[5], now);
    assert_eq!(count(&stats.lost), 1);
    // 0, the concealed 1, then 2 to 5.
    assert_eq!(consumer.slots(), 6 * VOICE_FRAME_SAMPLES);
}

#[test]
fn speaker_stops_waiting_for_a_missing_packet_after_a_while() {
    let packets = encoded(&voiced(VOICE_FRAME_SAMPLES * 3, VOICE_SAMPLE_RATE));
    let (mut speaker, stats, consumer) = speaker(VOICE_SAMPLE_RATE);
    let start = Instant::now();
    speaker.receive(&packets[0], start);
    speaker.receive(&packets[2], start);
    speaker.flush_stale(start + REORDER_WAIT / 2);
    assert_eq!(consumer.slots(), VOICE_FRAME_SAMPLES);
    speaker.flush_stale(start + REORDER_WAIT + Duration::from_millis(1));
    assert_eq!(count(&stats.lost), 1);
    assert_eq!(consumer.slots(), 3 * VOICE_FRAME_SAMPLES);
    // The missing one turning up now is late.
    speaker.receive(&packets[1], start + REORDER_WAIT * 2);
    assert_eq!(count(&stats.late), 1);
}

#[test]
fn speaker_bounds_playback_latency() {
    let packets = encoded(&voiced(VOICE_SAMPLE_RATE as usize, VOICE_SAMPLE_RATE));
    let stats = Arc::new(ReceiveStats::default());
    let mut speaker = Speaker::new(VoiceDecoder::new().unwrap(), stats.clone());
    let (producer, consumer) = playback(VOICE_SAMPLE_RATE, 0.5);
    speaker.set_playback(producer);

    // A burst of 50 frames with nothing playing: the queue stops near the
    // bound (120 ms plus the frame that crossed it) and the rest drop.
    let now = Instant::now();
    for packet in &packets {
        speaker.receive(packet, now);
    }
    let queued_ms = consumer.slots() as f32 * 1000.0 / VOICE_SAMPLE_RATE as f32;
    assert!(queued_ms <= 141.0, "queued {queued_ms} ms");
    assert!(count(&stats.latency_dropped) > 0);
}

#[test]
fn activation_follows_mode_mute_and_release() {
    let release_ms = 60.0; // three frames
    let step = |activation: &mut Activation, mode, muted, talking, level| {
        activation.step(mode, muted, talking, 0.02, release_ms, level)
    };

    let mut open = Activation::default();
    assert!(step(&mut open, VoiceMode::Open, false, false, 0.0));
    // Mute overrides every mode, and no release outlasts it.
    assert!(!step(&mut open, VoiceMode::Open, true, true, 1.0));
    assert!(!step(&mut Activation::default(), VoiceMode::PushToTalk, true, true, 1.0));

    let mut ptt = Activation::default();
    assert!(!step(&mut ptt, VoiceMode::PushToTalk, false, false, 1.0));
    assert!(step(&mut ptt, VoiceMode::PushToTalk, false, true, 0.0));
    // Let go: three more frames, then closed.
    let tail: Vec<bool> = (0..5)
        .map(|_| step(&mut ptt, VoiceMode::PushToTalk, false, false, 0.0))
        .collect();
    assert_eq!(tail, vec![true, true, true, false, false]);

    let vad = VoiceMode::VoiceActivation;
    let mut voice = Activation::default();
    // Below the threshold doesn't open; the closing level is lower.
    assert!(!step(&mut voice, vad, false, false, 0.015));
    assert!(step(&mut voice, vad, false, false, 0.03));
    assert!(step(&mut voice, vad, false, false, 0.015));
    // Below 60% of the threshold: the release runs out, then it closes.
    let tail: Vec<bool> = (0..5)
        .map(|_| step(&mut voice, vad, false, false, 0.005))
        .collect();
    assert_eq!(tail, vec![true, true, true, false, false]);
}

#[test]
fn transmitter_sends_the_preroll_when_voice_starts_and_holds_silence() {
    let gate = Arc::new(VoiceGate::new(VoiceMode::VoiceActivation));
    gate.set_release_ms(0.0);
    gate.set_threshold(0.01);
    let stats = Arc::new(SendStats::default());
    let mut transmitter = Transmitter::new(5, VoiceEncoder::new().unwrap(), gate.clone(), stats.clone());
    let (outlet, mut inlet) = rtrb::RingBuffer::<VoicePacket>::new(16);
    transmitter.sender.loopback = Some(outlet);

    // Four silent frames, then two voiced ones, then silence again.
    let silent = vec![0.0_f32; VOICE_FRAME_SAMPLES * 4];
    let voice = voiced(VOICE_FRAME_SAMPLES * 2, VOICE_SAMPLE_RATE);
    for &sample in silent.iter().chain(&voice).chain(&silent) {
        transmitter.push(sample);
    }
    let packets: Vec<_> = std::iter::from_fn(|| inlet.pop().ok()).collect();
    // The pre-roll (the last two silent frames), then the voiced two.
    assert_eq!(packets.len(), PREROLL_FRAMES + 2);
    assert!(packets.iter().all(|p| p.sender == LOOPBACK_SPEAKER && p.stream == 5));
    assert_eq!(
        packets.iter().map(|p| p.sequence).collect::<Vec<_>>(),
        vec![0, 1, 2, 3]
    );
    let frame = VOICE_FRAME_SAMPLES as u32;
    assert_eq!(
        packets.iter().map(|p| p.timestamp).collect::<Vec<_>>(),
        vec![2 * frame, 3 * frame, 4 * frame, 5 * frame]
    );
    // Four silent frames before, four after.
    assert_eq!(count(&stats.held), 8);
    assert!(!gate.transmitting());

    // Muted, nothing goes out even while speaking.
    gate.set_muted(true);
    for &sample in &voice {
        transmitter.push(sample);
    }
    assert!(inlet.pop().is_err());
    assert!(gate.level() > 0.02);
}

#[test]
fn transmitter_without_an_outlet_sends_nothing() {
    let gate = Arc::new(VoiceGate::new(VoiceMode::Open));
    let stats = Arc::new(SendStats::default());
    let mut transmitter = Transmitter::new(1, VoiceEncoder::new().unwrap(), gate.clone(), stats.clone());
    for sample in voiced(VOICE_FRAME_SAMPLES * 3, VOICE_SAMPLE_RATE) {
        transmitter.push(sample);
    }
    assert_eq!(count(&stats.frames), 0);
    assert!(!gate.transmitting());
}

fn microphone(rate: u32) -> (rtrb::Producer<f32>, PcmTap) {
    let (mic, pcm) = rtrb::RingBuffer::<f32>::new(VOICE_SAMPLE_RATE as usize);
    (
        mic,
        PcmTap {
            pcm,
            sample_rate: rate,
            dropped: Arc::new(AtomicU64::new(0)),
        },
    )
}

/// Feeds `seconds` of speech into `mic` like a capture device (10 ms
/// blocks) and collects what plays from `out` until `want` samples or 2 s.
fn speak_and_listen(
    mic: &mut rtrb::Producer<f32>,
    rate: u32,
    seconds: f32,
    out: &mut rtrb::Consumer<f32>,
    want: usize,
) -> Vec<f32> {
    let source = voiced((rate as f32 * seconds) as usize, rate);
    let mut heard = Vec::new();
    for block in source.chunks(rate as usize / 100) {
        for &sample in block {
            mic.push(sample).unwrap();
        }
        std::thread::sleep(Duration::from_millis(10));
        while let Ok(sample) = out.pop() {
            heard.push(sample);
        }
    }
    let deadline = Instant::now() + Duration::from_secs(2);
    while Instant::now() < deadline && heard.len() < want {
        std::thread::sleep(Duration::from_millis(10));
        while let Ok(sample) = out.pop() {
            heard.push(sample);
        }
    }
    heard
}

#[test]
fn loopback_workers_carry_microphone_pcm_to_the_stream() {
    let (mut mic, tap) = microphone(44_100);
    let (outlet, inlet) = rtrb::RingBuffer::<VoicePacket>::new(64);
    let mut send = VoiceSendSystem::default();
    let mut receive = VoiceReceiveSystem::default();
    send.start(1, Arc::new(VoiceGate::new(VoiceMode::Open)));
    receive.start();
    send.set_loopback(Some(outlet));
    receive.set_loopback(Some(inlet));
    let (producer, mut speaker_out) = playback(48_000, 0.5);
    receive.attach_playback(LOOPBACK_SPEAKER, producer);
    send.attach_capture(tap);

    // 0.3 s in: every complete 20 ms frame comes back (the last partial
    // frame waits for more input).
    let heard = speak_and_listen(&mut mic, 44_100, 0.3, &mut speaker_out, 48_000 / 5);
    assert!(heard.len() >= 48_000 / 5, "heard {} samples", heard.len());
    assert!(energy(&heard) > 1e-4, "heard silence");
    let sent = count(&send.stats().unwrap().frames);
    let received = count(&receive.stats().unwrap().packets);
    assert!(received >= 10 && received <= sent, "sent {sent}, received {received}");
    assert_eq!(count(&receive.stats().unwrap().lost), 0);
    send.stop();
    receive.stop();
    assert!(!send.is_running() && !receive.is_running());
}

fn local_socket() -> (UdpSocket, SocketAddr) {
    let socket = UdpSocket::bind("127.0.0.1:0").unwrap();
    let address = socket.local_addr().unwrap();
    (socket, address)
}

const LOCALHOST: IpAddr = IpAddr::V4(Ipv4Addr::LOCALHOST);

#[test]
fn voice_crosses_udp_between_two_peers() {
    let (client_socket, _) = local_socket();
    let (host_socket, host_address) = local_socket();

    // The client (peer 2) speaks to the host (peer 1).
    let (mut mic, tap) = microphone(48_000);
    let mut send = VoiceSendSystem::default();
    send.start(9, Arc::new(VoiceGate::new(VoiceMode::Open)));
    send.set_network(Some(NetworkOutlet {
        socket: client_socket,
        sender: 2,
    }));
    send.set_targets(vec![host_address]);
    send.attach_capture(tap);

    let mut receive = VoiceReceiveSystem::default();
    receive.start();
    receive.set_network(Some(NetworkInlet {
        socket: host_socket,
        local: 1,
    }));
    receive.set_peers(vec![LOCALHOST], Vec::new());
    let (producer, mut heard_out) = playback(48_000, 0.5);
    receive.attach_playback(2, producer);

    let heard = speak_and_listen(&mut mic, 48_000, 0.3, &mut heard_out, 48_000 / 5);
    assert!(heard.len() >= 48_000 / 5, "heard {} samples", heard.len());
    assert!(energy(&heard) > 1e-4, "heard silence");
    let stats = receive.stats().unwrap();
    assert_eq!(count(&stats.rejected), 0);
    assert_eq!(count(&stats.unheard), 0);
    assert!(count(&send.stats().unwrap().datagrams) >= 10);
    assert_eq!(count(&send.stats().unwrap().send_errors), 0);
}

#[test]
fn host_relays_a_clients_voice_to_the_other_clients() {
    let (host_socket, host_address) = local_socket();
    let (first, first_address) = local_socket();
    let (second, second_address) = local_socket();
    second
        .set_read_timeout(Some(Duration::from_secs(2)))
        .unwrap();
    first
        .set_read_timeout(Some(Duration::from_millis(200)))
        .unwrap();

    let mut receive = VoiceReceiveSystem::default();
    receive.start();
    receive.set_network(Some(NetworkInlet {
        socket: host_socket,
        local: 1,
    }));
    receive.set_peers(vec![LOCALHOST], vec![first_address, second_address]);
    // Let the worker apply its configuration.
    std::thread::sleep(Duration::from_millis(50));

    let packet = encoded(&voiced(VOICE_FRAME_SAMPLES, VOICE_SAMPLE_RATE))[0];
    let mut datagram = [0u8; MAX_DATAGRAM_BYTES];
    let len = packet.write_datagram(&mut datagram);
    first.send_to(&datagram[..len], host_address).unwrap();

    let mut buffer = [0u8; MAX_DATAGRAM_BYTES];
    let (received, from) = second.recv_from(&mut buffer).unwrap();
    assert_eq!(from, host_address);
    assert_eq!(&buffer[..received], &datagram[..len]);
    // Not echoed back to its sender.
    assert!(first.recv_from(&mut buffer).is_err());
    assert_eq!(count(&receive.stats().unwrap().relayed), 1);
    // Nothing plays peer 2 on the host, so it isn't decoded.
    assert_eq!(count(&receive.stats().unwrap().unheard), 1);

    // Datagrams from outside the roster are dropped, not relayed.
    let (stranger, _) = local_socket();
    receive.set_peers(vec![IpAddr::V4(Ipv4Addr::new(10, 9, 8, 7))], vec![second_address]);
    std::thread::sleep(Duration::from_millis(50));
    stranger.send_to(&datagram[..len], host_address).unwrap();
    std::thread::sleep(Duration::from_millis(100));
    assert_eq!(count(&receive.stats().unwrap().rejected), 1);
    assert_eq!(count(&receive.stats().unwrap().relayed), 1);
}

/// Opus on real speech: `MITTENS_VOICE_WAV=path/to/speech.wav cargo test
/// --lib voice::tests::prerecorded -- --ignored --nocapture`. Prints the
/// encode and decode cost and bitrate, and writes the decoded audio to
/// docs/.debug/voice-loopback.wav to listen to.
#[test]
#[ignore]
fn prerecorded_speech_round_trip() {
    use crate::engine::ecs::system::audio_decode::decode_audio_file;
    use crate::engine::ecs::system::audio_sample_format_convert::{
        PlaybackFormat, convert_sample_format,
    };

    let path = std::env::var("MITTENS_VOICE_WAV").expect("set MITTENS_VOICE_WAV");
    let decoded = decode_audio_file(&path).expect("decode");
    let source = convert_sample_format(
        decoded,
        PlaybackFormat {
            sample_rate: VOICE_SAMPLE_RATE,
            channels: 1,
        },
    )
    .expect("convert")
    .samples;

    let mut encoder = VoiceEncoder::new().unwrap();
    let mut decoder = VoiceDecoder::new().unwrap();
    let mut packet = VoicePacket::new(1, 1);
    let mut out = [0.0_f32; VOICE_FRAME_SAMPLES];
    let mut heard = Vec::with_capacity(source.len());
    let (mut encode, mut decode) = (Duration::ZERO, Duration::ZERO);
    let (mut worst_encode, mut worst_decode) = (Duration::ZERO, Duration::ZERO);
    let mut bytes = 0usize;
    let mut frames = 0usize;
    for chunk in source.chunks_exact(VOICE_FRAME_SAMPLES) {
        let started = Instant::now();
        encoder
            .encode(chunk.try_into().unwrap(), &mut packet)
            .unwrap();
        let took = started.elapsed();
        encode += took;
        worst_encode = worst_encode.max(took);
        let started = Instant::now();
        let n = decoder.decode(packet.payload(), &mut out).unwrap();
        let took = started.elapsed();
        decode += took;
        worst_decode = worst_decode.max(took);
        heard.extend_from_slice(&out[..n]);
        bytes += packet.len as usize;
        frames += 1;
    }
    let seconds = frames as f64 * VOICE_FRAME_SAMPLES as f64 / VOICE_SAMPLE_RATE as f64;
    println!(
        "[Voice] {path}: {frames} frames ({seconds:.2} s), {:.1} kbit/s, encode {:.3} ms/frame (worst {:.3}), decode {:.3} ms/frame (worst {:.3}), correlation {:.3}",
        bytes as f64 * 8.0 / 1000.0 / seconds,
        encode.as_secs_f64() * 1000.0 / frames.max(1) as f64,
        worst_encode.as_secs_f64() * 1000.0,
        decode.as_secs_f64() * 1000.0 / frames.max(1) as f64,
        worst_decode.as_secs_f64() * 1000.0,
        best_correlation(&source, &heard, 1_000),
    );

    let out_path = std::path::Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("docs/.debug/voice-loopback.wav");
    std::fs::create_dir_all(out_path.parent().unwrap()).unwrap();
    std::fs::write(&out_path, wav_mono_i16(&heard, VOICE_SAMPLE_RATE)).unwrap();
    println!("[Voice] wrote {}", out_path.display());
}

fn wav_mono_i16(samples: &[f32], rate: u32) -> Vec<u8> {
    let data_len = (samples.len() * 2) as u32;
    let mut out = Vec::with_capacity(44 + data_len as usize);
    out.extend_from_slice(b"RIFF");
    out.extend_from_slice(&(36 + data_len).to_le_bytes());
    out.extend_from_slice(b"WAVEfmt ");
    out.extend_from_slice(&16u32.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes()); // PCM
    out.extend_from_slice(&1u16.to_le_bytes()); // mono
    out.extend_from_slice(&rate.to_le_bytes());
    out.extend_from_slice(&(rate * 2).to_le_bytes());
    out.extend_from_slice(&2u16.to_le_bytes());
    out.extend_from_slice(&16u16.to_le_bytes());
    out.extend_from_slice(b"data");
    out.extend_from_slice(&data_len.to_le_bytes());
    for &sample in samples {
        let value = (sample.clamp(-1.0, 1.0) * i16::MAX as f32).round() as i16;
        out.extend_from_slice(&value.to_le_bytes());
    }
    out
}
