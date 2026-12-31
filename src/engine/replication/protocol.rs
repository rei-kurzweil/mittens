//! Replication's packets: a version byte, then records back to back. The
//! session's transport frames them and says which peer each came from.

const VERSION: u8 = 1;
/// Room for records in one datagram, after the transport's own header.
pub const MAX_BODY: usize = 1160;
pub const MAX_ID_BYTES: usize = 96;

const BIND: u8 = 1;
const BOUND: u8 = 2;
const UNBIND: u8 = 3;
const STATE: u8 = 4;
const ACK: u8 = 5;
const REFUSE: u8 = 6;

const WANT_ACK: u8 = 1;
const CLAIMABLE: u8 = 2;
const MOTION: u8 = 4;

/// Where an object is, in the world, and how it's moving.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sample {
    pub translation: [f32; 3],
    pub rotation: [f32; 4],
    pub linear: [f32; 3],
    pub acceleration: [f32; 3],
    pub angular: [f32; 3],
}

impl Sample {
    pub fn at_rest(self) -> Self {
        Self {
            linear: [0.0; 3],
            acceleration: [0.0; 3],
            angular: [0.0; 3],
            ..self
        }
    }

    fn is_at_rest(&self) -> bool {
        self.linear == [0.0; 3] && self.acceleration == [0.0; 3] && self.angular == [0.0; 3]
    }

    pub fn is_valid(&self) -> bool {
        let finite = self
            .translation
            .iter()
            .chain(&self.rotation)
            .chain(&self.linear)
            .chain(&self.acceleration)
            .chain(&self.angular)
            .all(|v| v.is_finite());
        finite && self.rotation.iter().map(|v| v * v).sum::<f32>() > 1.0e-6
    }
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct State {
    pub number: u32,
    pub revision: u32,
    pub owner: u32,
    pub sequence: u32,
    pub want_ack: bool,
    pub claimable: bool,
    pub sample: Sample,
}

#[derive(Debug, Clone, PartialEq)]
pub(super) enum Record {
    /// Host: this number stands for this id. Repeated until answered.
    Bind { number: u32, id: String },
    /// Client: whether it has the object the number stands for.
    Bound { number: u32, here: bool },
    /// Host: the number stands for nothing any more. Repeated until answered.
    Unbind { number: u32 },
    State(State),
    Ack { number: u32, revision: u32, sequence: u32 },
    /// Host: that claim didn't go through.
    Refuse { number: u32, revision: u32 },
}

/// Packs records into as few bodies as they fit in.
#[derive(Debug, Default)]
pub(super) struct Writer {
    body: Vec<u8>,
    done: Vec<Vec<u8>>,
}

impl Writer {
    pub fn push(&mut self, record: &Record) {
        let before = self.body.len();
        self.encode(record);
        if self.body.len() > MAX_BODY && before > 1 {
            let record = self.body.split_off(before);
            self.done.push(std::mem::take(&mut self.body));
            self.body.push(VERSION);
            self.body.extend_from_slice(&record);
        }
    }

    pub fn finish(mut self) -> Vec<Vec<u8>> {
        if self.body.len() > 1 {
            self.done.push(self.body);
        }
        self.done
    }

    fn encode(&mut self, record: &Record) {
        if self.body.is_empty() {
            self.body.push(VERSION);
        }
        match record {
            Record::Bind { number, id } => {
                debug_assert!(id.len() <= MAX_ID_BYTES);
                self.body.push(BIND);
                self.u32(*number);
                self.body.push(id.len() as u8);
                self.body.extend_from_slice(id.as_bytes());
            }
            Record::Bound { number, here } => {
                self.body.push(BOUND);
                self.u32(*number);
                self.body.push(*here as u8);
            }
            Record::Unbind { number } => {
                self.body.push(UNBIND);
                self.u32(*number);
            }
            Record::State(state) => {
                let moving = !state.sample.is_at_rest();
                self.body.push(STATE);
                self.u32(state.number);
                self.u32(state.revision);
                self.u32(state.owner);
                self.u32(state.sequence);
                let mut flags = 0;
                if state.want_ack {
                    flags |= WANT_ACK;
                }
                if state.claimable {
                    flags |= CLAIMABLE;
                }
                if moving {
                    flags |= MOTION;
                }
                self.body.push(flags);
                self.floats(&state.sample.translation);
                self.floats(&state.sample.rotation);
                if moving {
                    self.floats(&state.sample.linear);
                    self.floats(&state.sample.acceleration);
                    self.floats(&state.sample.angular);
                }
            }
            Record::Ack {
                number,
                revision,
                sequence,
            } => {
                self.body.push(ACK);
                self.u32(*number);
                self.u32(*revision);
                self.u32(*sequence);
            }
            Record::Refuse { number, revision } => {
                self.body.push(REFUSE);
                self.u32(*number);
                self.u32(*revision);
            }
        }
    }

    fn u32(&mut self, value: u32) {
        self.body.extend_from_slice(&value.to_le_bytes());
    }

    fn floats(&mut self, values: &[f32]) {
        for value in values {
            self.body.extend_from_slice(&value.to_le_bytes());
        }
    }
}

/// The records up to the first that makes no sense.
pub(super) fn decode(body: &[u8]) -> Vec<Record> {
    let mut reader = Reader(body);
    let mut records = Vec::new();
    if reader.u8() != Some(VERSION) {
        return records;
    }
    while !reader.0.is_empty() {
        let Some(record) = reader.record() else {
            break;
        };
        records.push(record);
    }
    records
}

struct Reader<'a>(&'a [u8]);

impl Reader<'_> {
    fn take(&mut self, count: usize) -> Option<&[u8]> {
        if self.0.len() < count {
            return None;
        }
        let (taken, rest) = self.0.split_at(count);
        self.0 = rest;
        Some(taken)
    }

    fn u8(&mut self) -> Option<u8> {
        self.take(1).map(|bytes| bytes[0])
    }

    fn u32(&mut self) -> Option<u32> {
        let bytes = self.take(4)?;
        Some(u32::from_le_bytes([bytes[0], bytes[1], bytes[2], bytes[3]]))
    }

    fn floats<const N: usize>(&mut self) -> Option<[f32; N]> {
        let mut out = [0.0; N];
        for slot in &mut out {
            *slot = f32::from_bits(self.u32()?);
        }
        Some(out)
    }

    fn record(&mut self) -> Option<Record> {
        Some(match self.u8()? {
            BIND => {
                let number = self.u32()?;
                let len = self.u8()? as usize;
                if len == 0 || len > MAX_ID_BYTES {
                    return None;
                }
                let id = std::str::from_utf8(self.take(len)?).ok()?.to_string();
                Record::Bind { number, id }
            }
            BOUND => Record::Bound {
                number: self.u32()?,
                here: self.u8()? != 0,
            },
            UNBIND => Record::Unbind {
                number: self.u32()?,
            },
            STATE => {
                let number = self.u32()?;
                let revision = self.u32()?;
                let owner = self.u32()?;
                let sequence = self.u32()?;
                let flags = self.u8()?;
                let translation = self.floats()?;
                let rotation = self.floats()?;
                let mut sample = Sample {
                    translation,
                    rotation,
                    linear: [0.0; 3],
                    acceleration: [0.0; 3],
                    angular: [0.0; 3],
                };
                if flags & MOTION != 0 {
                    sample.linear = self.floats()?;
                    sample.acceleration = self.floats()?;
                    sample.angular = self.floats()?;
                }
                if !sample.is_valid() {
                    return None;
                }
                Record::State(State {
                    number,
                    revision,
                    owner,
                    sequence,
                    want_ack: flags & WANT_ACK != 0,
                    claimable: flags & CLAIMABLE != 0,
                    sample,
                })
            }
            ACK => Record::Ack {
                number: self.u32()?,
                revision: self.u32()?,
                sequence: self.u32()?,
            },
            REFUSE => Record::Refuse {
                number: self.u32()?,
                revision: self.u32()?,
            },
            _ => return None,
        })
    }
}
