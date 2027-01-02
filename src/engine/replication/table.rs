//! The table of shared objects on one machine.
//!
//! Each object has one owner, which simulates it and sends its pose; everyone
//! else follows. The host starts with all of them. Whoever claims an object
//! owns it at once, under a higher revision, and tells the host, which takes
//! the first claim to reach it and refuses the rest. Clients exchange packets
//! only with the host.
//!
//! Nothing here relies on a packet arriving: whatever a peer must know is
//! repeated until it answers. An object at rest is sent until its final pose
//! is acknowledged, and then not at all. One attached to something is at rest
//! on it, however that moves.
use super::protocol::{MAX_ID_BYTES, Place, Record, Sample, State, Writer, decode};
use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::hash::Hash;

const HOST: u32 = 1;
/// Seconds between repeats of a binding, and of a pose at rest, until answered.
const REPEAT_BINDING: f64 = 0.25;
const REPEAT_POSE: f64 = 0.1;
/// Seconds an owner is quiet before the host checks that it still is one.
const CONFIRM_OWNER: f64 = 0.5;
/// Movement below these since the last pose sent is none.
const STILL_METRES: f32 = 0.0005;
const STILL_ROTATION_DOT: f32 = 1.0 - 1.0e-6;

#[derive(Debug, Clone, PartialEq)]
pub enum ReplicationEvent<K> {
    /// The peer has this object too.
    Matched { key: K, peer: u32 },
    /// The host shares an id that isn't here (yet).
    Unknown { id: String, peer: u32 },
    /// `None` is this machine, while it isn't connected.
    OwnerChanged {
        key: K,
        owner: Option<u32>,
        previous: Option<u32>,
        is_mine: bool,
    },
}

/// What became of `claim`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Claim {
    /// It's this machine's, now or already.
    Mine,
    /// Its owner doesn't let it go.
    Refused,
    /// The host's state isn't here yet; ask again.
    NotYet,
}

/// A pose to show here.
#[derive(Debug, Clone, PartialEq)]
pub struct Received {
    pub sample: Sample,
    /// What it's attached to, and the sample relative to.
    pub place: Option<Place>,
}

type Version = (u32, u32);

#[derive(Debug)]
struct Object {
    id: String,
    number: Option<u32>,
    owner: Option<u32>,
    revision: u32,
    sequence: u32,
    /// The newest pose, sampled here or received.
    sample: Option<Sample>,
    /// What `sample` is relative to.
    place: Option<Place>,
    /// `sample` is a final pose.
    settled: bool,
    /// Whether the owner lets others take it.
    claimable: bool,
    /// The owner and pose are the host's (always so on the host).
    synced: bool,
    next_bound: f64,
    /// A pose to show, not collected yet.
    received: Option<Received>,
}

impl Object {
    fn version(&self) -> Version {
        (self.revision, self.sequence)
    }
}

/// What a peer knows about one object.
#[derive(Debug, Default)]
struct Known {
    /// Whether the peer has it; `None` until it answers.
    here: Option<bool>,
    sent: Option<Version>,
    acked: Option<Version>,
    next: f64,
}

#[derive(Debug)]
struct Peer<K> {
    /// Changes when the peer starts over, even under the same id.
    join: u64,
    objects: BTreeMap<K, Known>,
    /// Numbers it must forget.
    unbind: BTreeSet<u32>,
    next_unbind: f64,
    replies: Vec<Record>,
}

impl<K> Peer<K> {
    fn new(join: u64) -> Self {
        Self {
            join,
            objects: BTreeMap::new(),
            unbind: BTreeSet::new(),
            next_unbind: 0.0,
            replies: Vec::new(),
        }
    }
}

#[derive(Debug)]
pub struct ReplicationTable<K> {
    /// This machine's peer id and whether it hosts, while in a session.
    link: Option<(u32, bool)>,
    objects: BTreeMap<K, Object>,
    ids: HashMap<String, K>,
    numbers: HashMap<u32, K>,
    next_number: u32,
    peers: BTreeMap<u32, Peer<K>>,
    /// The highest revision claimed here, kept for good: a late answer to an
    /// old claim must not look like one to a new claim.
    claimed: u32,
    /// Client: every number the host announced, by id.
    announced: HashMap<String, u32>,
    events: Vec<ReplicationEvent<K>>,
}

impl<K> Default for ReplicationTable<K> {
    fn default() -> Self {
        Self {
            link: None,
            objects: BTreeMap::new(),
            ids: HashMap::new(),
            numbers: HashMap::new(),
            next_number: 1,
            peers: BTreeMap::new(),
            claimed: 0,
            announced: HashMap::new(),
            events: Vec::new(),
        }
    }
}

impl<K: Copy + Eq + Hash + Ord> ReplicationTable<K> {
    /// Share `key` under `id`, the same on every machine. `Err` names the
    /// object that has the id already.
    pub fn register(&mut self, key: K, id: &str) -> Result<(), K> {
        debug_assert!(!id.is_empty() && id.len() <= MAX_ID_BYTES);
        if let Some(&other) = self.ids.get(id) {
            return if other == key { Ok(()) } else { Err(other) };
        }
        self.ids.insert(id.to_string(), key);
        self.objects.insert(
            key,
            Object {
                id: id.to_string(),
                number: None,
                owner: None,
                revision: 0,
                sequence: 0,
                sample: None,
                place: None,
                settled: false,
                claimable: true,
                synced: false,
                next_bound: 0.0,
                received: None,
            },
        );
        match self.link {
            Some((_, true)) => self.adopt(key),
            Some((_, false)) => {
                if let Some(&number) = self.announced.get(id) {
                    self.bind(key, number);
                }
            }
            None => {}
        }
        Ok(())
    }

    pub fn unregister(&mut self, key: K) {
        let Some(object) = self.objects.remove(&key) else {
            return;
        };
        self.ids.remove(&object.id);
        let Some(number) = object.number else {
            return;
        };
        self.numbers.remove(&number);
        let host = self.link.is_some_and(|(_, host)| host);
        for peer in self.peers.values_mut() {
            if host {
                if peer.objects.remove(&key).is_some() {
                    peer.unbind.insert(number);
                }
            } else {
                peer.objects.remove(&key);
                peer.replies.push(Record::Bound {
                    number,
                    here: false,
                });
            }
        }
    }

    /// Who is here, each frame: this machine's peer id, whether it hosts, and
    /// the peers it exchanges packets with, as (id, join).
    pub fn set_session(&mut self, local: u32, host: bool, peers: &[(u32, u64)]) {
        if self.link != Some((local, host)) {
            self.disconnect();
            self.link = Some((local, host));
            if host {
                let keys: Vec<K> = self.objects.keys().copied().collect();
                for key in keys {
                    self.adopt(key);
                }
            }
        }
        let gone: Vec<u32> = self
            .peers
            .iter()
            .filter(|(id, peer)| !peers.contains(&(**id, peer.join)))
            .map(|(&id, _)| id)
            .collect();
        for id in gone {
            self.peers.remove(&id);
            if host {
                self.take_back(id, None);
            } else {
                self.forget_host();
            }
        }
        for &(id, join) in peers {
            self.peers.entry(id).or_insert_with(|| Peer::new(join));
        }
    }

    /// No session: every object is this machine's again.
    pub fn disconnect(&mut self) {
        if self.link.is_none() {
            return;
        }
        self.forget_host();
        self.peers.clear();
        self.link = None;
    }

    pub fn has_peers(&self) -> bool {
        !self.peers.is_empty()
    }

    pub fn is_mine(&self, key: K) -> bool {
        self.objects
            .get(&key)
            .is_none_or(|object| self.mine(object.owner))
    }

    pub fn owner(&self, key: K) -> Option<u32> {
        self.objects.get(&key).and_then(|object| object.owner)
    }

    /// Take `key` over.
    pub fn claim(&mut self, key: K) -> Claim {
        let Some((local, host)) = self.link else {
            return Claim::Mine;
        };
        let Some(object) = self.objects.get_mut(&key) else {
            return Claim::Mine;
        };
        if object.owner == Some(local) {
            return Claim::Mine;
        }
        if !host && !object.synced {
            return Claim::NotYet;
        }
        if !object.claimable {
            return Claim::Refused;
        }
        let revision = object.revision.max(self.claimed) + 1;
        self.claimed = revision;
        self.hand_over(key, local, revision);
        Claim::Mine
    }

    /// The pose of an object this machine owns, at the rate poses are sent: in
    /// the world, or on the `place` it's attached to.
    pub fn sample(&mut self, key: K, sample: Sample, place: Option<&Place>, claimable: bool) {
        let Some((local, _)) = self.link else {
            return;
        };
        let Some(object) = self
            .objects
            .get_mut(&key)
            .filter(|object| object.owner == Some(local) && sample.is_valid())
        else {
            return;
        };
        let changed = object.claimable != claimable
            || object.place.as_ref() != place
            || object.sample.is_none_or(|last| moved(&last, &sample));
        if changed {
            object.settled = false;
            object.sample = Some(sample);
        } else if !object.settled {
            object.settled = true;
            object.sample = Some(sample.at_rest());
        } else {
            return;
        }
        if object.place.as_ref() != place {
            object.place = place.cloned();
        }
        object.claimable = claimable;
        object.sequence += 1;
    }

    /// Whether its last pose, here or from its owner, was a final one.
    pub fn is_settled(&self, key: K) -> bool {
        self.objects.get(&key).is_some_and(|object| object.settled)
    }

    /// A pose received since the last call, for an object followed here.
    pub fn take_received(&mut self, key: K) -> Option<Received> {
        self.objects.get_mut(&key)?.received.take()
    }

    pub fn take_events(&mut self) -> Vec<ReplicationEvent<K>> {
        std::mem::take(&mut self.events)
    }

    /// What to send now, as (peer, body). `now` is in seconds.
    pub fn packets(&mut self, now: f64) -> Vec<(u32, Vec<u8>)> {
        let mut out = Vec::new();
        let Some((local, host)) = self.link else {
            return out;
        };
        for (&id, peer) in &mut self.peers {
            let mut writer = Writer::default();
            for reply in peer.replies.drain(..) {
                writer.push(&reply);
            }
            if !peer.unbind.is_empty() && now >= peer.next_unbind {
                peer.next_unbind = now + REPEAT_BINDING;
                for &number in &peer.unbind {
                    writer.push(&Record::Unbind { number });
                }
            }
            for (&key, object) in &mut self.objects {
                let Some(number) = object.number else {
                    continue;
                };
                let known = peer.objects.entry(key).or_default();
                if host {
                    match known.here {
                        Some(true) if object.owner == Some(id) => {
                            // Its owner knows all this, unless it has
                            // forgotten that it is; ask once it goes quiet.
                            let version = object.version();
                            if known.sent != Some(version) {
                                known.sent = Some(version);
                                known.next = now + CONFIRM_OWNER;
                            } else if let Some(sample) = object.sample
                                && known.acked != Some(version)
                                && now >= known.next
                            {
                                known.next = now + CONFIRM_OWNER;
                                writer.push(&Record::State(State {
                                    number,
                                    revision: object.revision,
                                    owner: id,
                                    sequence: object.sequence,
                                    want_ack: true,
                                    claimable: object.claimable,
                                    sample,
                                    place: object.place.clone(),
                                }));
                            }
                            continue;
                        }
                        Some(true) => {}
                        None if now >= known.next => {
                            known.next = now + REPEAT_BINDING;
                            writer.push(&Record::Bind {
                                number,
                                id: object.id.clone(),
                            });
                            continue;
                        }
                        _ => continue,
                    }
                } else if !object.synced {
                    if now >= object.next_bound {
                        object.next_bound = now + REPEAT_BINDING;
                        writer.push(&Record::Bound { number, here: true });
                    }
                    continue;
                } else if object.owner != Some(local) {
                    continue;
                }
                let (Some(owner), Some(sample)) = (object.owner, object.sample) else {
                    continue;
                };
                let version = object.version();
                let repeat =
                    object.settled && known.acked != Some(version) && now >= known.next;
                if known.sent == Some(version) && !repeat {
                    continue;
                }
                known.sent = Some(version);
                known.next = now + REPEAT_POSE;
                writer.push(&Record::State(State {
                    number,
                    revision: object.revision,
                    owner,
                    sequence: object.sequence,
                    want_ack: object.settled
                        || known.acked.map(|(revision, _)| revision) != Some(object.revision),
                    claimable: object.claimable,
                    sample,
                    place: object.place.clone(),
                }));
            }
            out.extend(writer.finish().into_iter().map(|body| (id, body)));
        }
        out
    }

    pub fn receive(&mut self, from: u32, body: &[u8]) {
        let Some((_, host)) = self.link else {
            return;
        };
        if !self.peers.contains_key(&from) {
            return;
        }
        for record in decode(body) {
            match record {
                Record::Bind { number, id } if !host => self.bind_received(from, number, id),
                Record::Unbind { number } if !host => self.unbind_received(from, number),
                Record::Refuse { number, revision } if !host => {
                    self.refuse_received(number, revision)
                }
                Record::Bound { number, here } if host => self.bound_received(from, number, here),
                Record::State(state) if host => self.state_from_client(from, state),
                Record::State(state) => self.state_from_host(from, state),
                Record::Ack {
                    number,
                    revision,
                    sequence,
                } => self.ack_received(from, number, (revision, sequence)),
                // Meant for the other role.
                _ => {}
            }
        }
    }

    fn mine(&self, owner: Option<u32>) -> bool {
        match (owner, self.link) {
            (Some(owner), Some((local, _))) => owner == local,
            _ => true,
        }
    }

    /// Host: number an object and own it.
    fn adopt(&mut self, key: K) {
        let number = self.next_number;
        self.next_number += 1;
        if let Some(object) = self.objects.get_mut(&key) {
            object.number = Some(number);
            object.owner = Some(HOST);
            object.synced = true;
            self.numbers.insert(number, key);
        }
    }

    /// Give `key` to `owner` under `revision`, with no pose yet.
    fn hand_over(&mut self, key: K, owner: u32, revision: u32) {
        let Some(object) = self.objects.get_mut(&key) else {
            return;
        };
        let previous = object.owner.replace(owner);
        object.revision = revision;
        object.sequence = 0;
        object.sample = None;
        object.place = None;
        object.settled = false;
        object.received = None;
        self.owner_changed(key, previous);
    }

    fn owner_changed(&mut self, key: K, previous: Option<u32>) {
        let owner = self.owner(key);
        let is_mine = self.mine(owner);
        self.events.push(ReplicationEvent::OwnerChanged {
            key,
            owner,
            previous,
            is_mine,
        });
    }

    /// Host: `peer`'s objects (or just the one) are the host's, where they are.
    fn take_back(&mut self, peer: u32, only: Option<K>) {
        let keys: Vec<(K, u32)> = self
            .objects
            .iter()
            .filter(|(key, object)| {
                object.owner == Some(peer) && only.is_none_or(|only| only == **key)
            })
            .map(|(&key, object)| (key, object.revision + 1))
            .collect();
        for (key, revision) in keys {
            self.hand_over(key, HOST, revision);
        }
    }

    /// Client: the host is gone or starting over, so nothing it said holds.
    fn forget_host(&mut self) {
        self.announced.clear();
        self.numbers.clear();
        let keys: Vec<K> = self.objects.keys().copied().collect();
        for key in keys {
            self.release(key);
        }
    }

    /// The object is no longer shared with anyone: this machine's, unowned.
    fn release(&mut self, key: K) {
        let Some(object) = self.objects.get_mut(&key) else {
            return;
        };
        let previous = object.owner.take();
        object.number = None;
        object.revision = 0;
        object.sequence = 0;
        object.sample = None;
        object.place = None;
        object.settled = false;
        object.claimable = true;
        object.synced = false;
        object.received = None;
        if !self.mine(previous) {
            self.owner_changed(key, previous);
        }
    }

    /// Client: `number` stands for `key`; the host's state follows.
    fn bind(&mut self, key: K, number: u32) {
        let Some(object) = self.objects.get(&key) else {
            return;
        };
        if object.number == Some(number) {
            return;
        }
        if let Some(old) = object.number {
            self.numbers.remove(&old);
            self.release(key);
        }
        if let Some(object) = self.objects.get_mut(&key) {
            object.number = Some(number);
            object.next_bound = 0.0;
        }
        self.numbers.insert(number, key);
        self.events
            .push(ReplicationEvent::Matched { key, peer: HOST });
    }

    fn bind_received(&mut self, from: u32, number: u32, id: String) {
        if self.announced.get(&id).is_some_and(|&newest| number < newest) {
            // Delayed: the host has numbered it again since.
            self.reply(
                from,
                Record::Bound {
                    number,
                    here: false,
                },
            );
            return;
        }
        let here = self.ids.get(&id).copied();
        match here {
            Some(key) => self.bind(key, number),
            None if !self.announced.contains_key(&id) => {
                self.events.push(ReplicationEvent::Unknown {
                    id: id.clone(),
                    peer: from,
                })
            }
            None => {}
        }
        self.announced.insert(id, number);
        self.reply(
            from,
            Record::Bound {
                number,
                here: here.is_some(),
            },
        );
    }

    fn unbind_received(&mut self, from: u32, number: u32) {
        self.announced.retain(|_, announced| *announced != number);
        if let Some(key) = self.numbers.remove(&number) {
            self.release(key);
        }
        self.reply(
            from,
            Record::Bound {
                number,
                here: false,
            },
        );
    }

    fn bound_received(&mut self, from: u32, number: u32, here: bool) {
        let Some(&key) = self.numbers.get(&number) else {
            if let Some(peer) = self.peers.get_mut(&from) {
                if here {
                    peer.unbind.insert(number);
                } else {
                    peer.unbind.remove(&number);
                }
            }
            return;
        };
        let Some(peer) = self.peers.get_mut(&from) else {
            return;
        };
        let known = peer.objects.entry(key).or_default();
        let before = known.here.replace(here);
        if here {
            // It asks until it has a state, so whatever was sent is sent again.
            known.sent = None;
            known.acked = None;
            if before != Some(true) {
                self.events
                    .push(ReplicationEvent::Matched { key, peer: from });
            } else if self.owner(key) == Some(from) {
                // It started over with this object and no longer owns it.
                self.take_back(from, Some(key));
            }
        } else if before != Some(false) {
            self.take_back(from, Some(key));
        }
    }

    fn state_from_client(&mut self, from: u32, state: State) {
        if state.owner != from {
            return;
        }
        let Some(&key) = self.numbers.get(&state.number) else {
            if let Some(peer) = self.peers.get_mut(&from) {
                peer.unbind.insert(state.number);
            }
            return;
        };
        let Some(object) = self.objects.get(&key) else {
            return;
        };
        let owns = object.owner == Some(from);
        if owns && state.revision < object.revision {
            // An old packet, from before it lost the object and took it again.
            return;
        }
        if !owns && (state.revision <= object.revision || !object.claimable) {
            self.reply(
                from,
                Record::Refuse {
                    number: state.number,
                    revision: state.revision,
                },
            );
            // Followed by how things really are.
            if let Some(known) = self
                .peers
                .get_mut(&from)
                .and_then(|peer| peer.objects.get_mut(&key))
            {
                known.sent = None;
                known.acked = None;
            }
            return;
        }
        self.accept(from, key, state);
    }

    fn state_from_host(&mut self, from: u32, state: State) {
        let Some(&key) = self.numbers.get(&state.number) else {
            self.reply(
                from,
                Record::Bound {
                    number: state.number,
                    here: false,
                },
            );
            return;
        };
        let local = self.link.map(|(local, _)| local);
        let Some(object) = self.objects.get(&key) else {
            return;
        };
        if Some(state.owner) == local {
            // The host is checking that this machine still owns it.
            if object.owner == local {
                if object.revision == state.revision {
                    self.reply(
                        from,
                        Record::Ack {
                            number: state.number,
                            revision: state.revision,
                            sequence: state.sequence,
                        },
                    );
                }
            } else if state.revision >= object.revision {
                // It doesn't: start over with this object.
                self.reply(
                    from,
                    Record::Bound {
                        number: state.number,
                        here: true,
                    },
                );
            }
            return;
        }
        // A claim of ours the host hasn't heard of yet has a higher revision,
        // and stands until refused.
        let current = !object.synced
            || state.revision > object.revision
            || (state.revision == object.revision && object.owner == Some(state.owner));
        if current {
            self.accept(from, key, state);
        }
    }

    /// Take over a state that is at least as new as this machine's, and
    /// acknowledge it.
    fn accept(&mut self, from: u32, key: K, state: State) {
        let Some(object) = self.objects.get_mut(&key) else {
            return;
        };
        let new_owner = object.owner != Some(state.owner);
        let previous = object.owner;
        if !object.synced
            || new_owner
            || (state.revision, state.sequence) > object.version()
        {
            object.synced = true;
            object.owner = Some(state.owner);
            object.revision = state.revision;
            object.sequence = state.sequence;
            object.claimable = state.claimable;
            object.sample = Some(state.sample);
            object.settled = state.want_ack && state.sample.at_rest() == state.sample;
            object.received = Some(Received {
                sample: state.sample,
                place: state.place.clone(),
            });
            object.place = state.place;
            if new_owner {
                self.owner_changed(key, previous);
            }
        }
        if state.want_ack {
            self.reply(
                from,
                Record::Ack {
                    number: state.number,
                    revision: state.revision,
                    sequence: state.sequence,
                },
            );
        }
    }

    fn refuse_received(&mut self, number: u32, revision: u32) {
        let Some(&key) = self.numbers.get(&number) else {
            return;
        };
        let local = self.link.map(|(local, _)| local);
        let Some(object) = self.objects.get_mut(&key) else {
            return;
        };
        if object.owner != local || object.revision != revision {
            // An older claim, already answered.
            return;
        }
        object.owner = Some(HOST);
        object.revision = 0;
        object.sequence = 0;
        object.sample = None;
        object.place = None;
        object.settled = false;
        // Whoever has it, their state comes with the refusal.
        object.synced = false;
        object.next_bound = 0.0;
        self.owner_changed(key, local);
    }

    fn ack_received(&mut self, from: u32, number: u32, version: Version) {
        let Some(key) = self.numbers.get(&number) else {
            return;
        };
        let Some(current) = self.objects.get(key).map(Object::version) else {
            return;
        };
        let Some(known) = self
            .peers
            .get_mut(&from)
            .and_then(|peer| peer.objects.get_mut(key))
        else {
            return;
        };
        // Versions start over when the object does, so an old acknowledgement
        // can be ahead of what was sent.
        let newest = known
            .acked
            .is_none_or(|acked| acked > current || version > acked);
        if version <= current && newest {
            known.acked = Some(version);
        }
    }

    fn reply(&mut self, to: u32, record: Record) {
        if let Some(peer) = self.peers.get_mut(&to) {
            peer.replies.push(record);
        }
    }
}

fn moved(from: &Sample, to: &Sample) -> bool {
    let distance_squared: f32 = (0..3)
        .map(|i| (to.translation[i] - from.translation[i]).powi(2))
        .sum();
    let dot: f32 = (0..4).map(|i| to.rotation[i] * from.rotation[i]).sum();
    distance_squared > STILL_METRES * STILL_METRES || dot.abs() < STILL_ROTATION_DOT
}
