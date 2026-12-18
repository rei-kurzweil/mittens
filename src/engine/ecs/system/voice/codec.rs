//! Opus framing for voice: mono 48 kHz, 20 ms frames (the slice-1 starting
//! point in docs/task/voice-chat-system.md), plus the streaming resampler
//! between device rates and the codec rate.

/// Opus runs at 48 kHz; capture and playback devices are resampled to it.
pub(crate) const VOICE_SAMPLE_RATE: u32 = 48_000;
/// 20 ms at 48 kHz.
pub(crate) const VOICE_FRAME_SAMPLES: usize = 960;
/// Within the 24–32 kbit/s range the ticket asks to measure.
pub(crate) const VOICE_BITRATE: i32 = 24_000;
/// Encoder output bound for one 20 ms frame (~200 kbit/s); at 24 kbit/s a
/// packet is about 60 bytes.
pub(crate) const MAX_PACKET_BYTES: usize = 512;

/// Voice datagram: magic "MV", version, flags (0), then little-endian
/// sender peer id, stream id, sequence and 48 kHz timestamp (u32 each),
/// then the Opus payload.
pub(crate) const WIRE_HEADER_BYTES: usize = 20;
pub(crate) const MAX_DATAGRAM_BYTES: usize = WIRE_HEADER_BYTES + MAX_PACKET_BYTES;
const WIRE_MAGIC: [u8; 2] = *b"MV";
const WIRE_VERSION: u8 = 1;

/// One encoded 20 ms frame and its media position. Fixed size so the
/// workers pass packets through a ring buffer without allocating.
#[derive(Debug, Clone, Copy)]
pub(crate) struct VoicePacket {
    /// Session peer id of the speaker; `LOOPBACK_SPEAKER` locally.
    pub sender: u32,
    /// Identity of one encoder run; a new run (restart, reconfiguration)
    /// gets a new id and the receiver resets its decoder.
    pub stream: u32,
    /// Counts sent packets: a gap is loss. Frames not sent (silence, mute)
    /// don't advance it.
    pub sequence: u32,
    /// 48 kHz sample index of the frame's first sample (wrapping). Advances
    /// for every captured frame, sent or not, so a jump with no sequence gap
    /// is a pause in speech, not loss.
    pub timestamp: u32,
    pub len: u16,
    pub bytes: [u8; MAX_PACKET_BYTES],
}

impl VoicePacket {
    pub(crate) fn new(sender: u32, stream: u32) -> Self {
        Self {
            sender,
            stream,
            sequence: 0,
            timestamp: 0,
            len: 0,
            bytes: [0; MAX_PACKET_BYTES],
        }
    }

    pub(crate) fn payload(&self) -> &[u8] {
        &self.bytes[..self.len as usize]
    }

    /// Writes the datagram into `out`, returning its length.
    pub(crate) fn write_datagram(&self, out: &mut [u8; MAX_DATAGRAM_BYTES]) -> usize {
        out[0..2].copy_from_slice(&WIRE_MAGIC);
        out[2] = WIRE_VERSION;
        out[3] = 0;
        out[4..8].copy_from_slice(&self.sender.to_le_bytes());
        out[8..12].copy_from_slice(&self.stream.to_le_bytes());
        out[12..16].copy_from_slice(&self.sequence.to_le_bytes());
        out[16..20].copy_from_slice(&self.timestamp.to_le_bytes());
        let len = self.len as usize;
        out[WIRE_HEADER_BYTES..WIRE_HEADER_BYTES + len].copy_from_slice(self.payload());
        WIRE_HEADER_BYTES + len
    }

    /// Parses a datagram; `None` for anything that isn't a voice packet of
    /// this version or is too long.
    pub(crate) fn read_datagram(bytes: &[u8]) -> Option<Self> {
        if bytes.len() < WIRE_HEADER_BYTES
            || bytes.len() > MAX_DATAGRAM_BYTES
            || bytes[0..2] != WIRE_MAGIC
            || bytes[2] != WIRE_VERSION
        {
            return None;
        }
        let word = |at: usize| u32::from_le_bytes([bytes[at], bytes[at + 1], bytes[at + 2], bytes[at + 3]]);
        let payload = &bytes[WIRE_HEADER_BYTES..];
        let mut packet = Self::new(word(4), word(8));
        packet.sequence = word(12);
        packet.timestamp = word(16);
        packet.len = payload.len() as u16;
        packet.bytes[..payload.len()].copy_from_slice(payload);
        Some(packet)
    }
}

pub(crate) struct VoiceEncoder {
    opus: opus::Encoder,
}

impl VoiceEncoder {
    pub(crate) fn new() -> Result<Self, String> {
        let mut opus = opus::Encoder::new(
            VOICE_SAMPLE_RATE,
            opus::Channels::Mono,
            opus::Application::Voip,
        )
        .map_err(|error| error.to_string())?;
        opus.set_bitrate(opus::Bitrate::Bits(VOICE_BITRATE))
            .map_err(|error| error.to_string())?;
        opus.set_signal(opus::Signal::Voice)
            .map_err(|error| error.to_string())?;
        Ok(Self { opus })
    }

    /// Encodes one frame into `packet`, setting its length.
    pub(crate) fn encode(
        &mut self,
        frame: &[f32; VOICE_FRAME_SAMPLES],
        packet: &mut VoicePacket,
    ) -> Result<(), String> {
        let len = self
            .opus
            .encode_float(frame, &mut packet.bytes)
            .map_err(|error| error.to_string())?;
        packet.len = len.min(MAX_PACKET_BYTES) as u16;
        Ok(())
    }
}

pub(crate) struct VoiceDecoder {
    opus: opus::Decoder,
}

impl VoiceDecoder {
    pub(crate) fn new() -> Result<Self, String> {
        let opus = opus::Decoder::new(VOICE_SAMPLE_RATE, opus::Channels::Mono)
            .map_err(|error| error.to_string())?;
        Ok(Self { opus })
    }

    /// Decodes one packet into `out`, or conceals a lost frame when
    /// `payload` is empty. Returns the samples written.
    pub(crate) fn decode(
        &mut self,
        payload: &[u8],
        out: &mut [f32; VOICE_FRAME_SAMPLES],
    ) -> Result<usize, String> {
        self.opus
            .decode_float(payload, out, false)
            .map_err(|error| error.to_string())
    }

    pub(crate) fn reset(&mut self) {
        let _ = self.opus.reset_state();
    }
}

/// Streaming linear resampler, one input sample at a time. Good enough to
/// start measuring voice; a band-limited resampler can replace it behind
/// the same calls.
#[derive(Debug, Clone)]
pub(crate) struct LinearResampler {
    /// Input samples per output sample.
    step: f64,
    /// Next output's position between `previous` (0) and the incoming
    /// sample (1).
    position: f64,
    previous: f32,
}

impl LinearResampler {
    pub(crate) fn new(from_rate: u32, to_rate: u32) -> Self {
        Self {
            step: from_rate.max(1) as f64 / to_rate.max(1) as f64,
            position: 0.0,
            previous: 0.0,
        }
    }

    #[inline]
    pub(crate) fn push(&mut self, sample: f32, mut emit: impl FnMut(f32)) {
        if self.step == 1.0 {
            emit(sample);
            return;
        }
        while self.position < 1.0 {
            let t = self.position as f32;
            emit(self.previous + (sample - self.previous) * t);
            self.position += self.step;
        }
        self.position -= 1.0;
        self.previous = sample;
    }
}
