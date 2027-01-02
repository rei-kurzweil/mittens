use super::protocol::{Record, State, Writer, decode};
use super::{Claim, MAX_BODY, Place, ReplicationEvent, ReplicationTable, Sample};

const BOOK: u32 = 10;
const CUP: u32 = 11;

fn at(x: f32) -> Sample {
    Sample {
        translation: [x, 1.0, -2.0],
        rotation: [0.0, 0.0, 0.0, 1.0],
        linear: [0.0; 3],
        acceleration: [0.0; 3],
        angular: [0.0; 3],
    }
}

fn bed(part: &str) -> Place {
    Place {
        on: "truck".into(),
        part: part.into(),
    }
}

/// One player's machine: the table, and where its objects are.
struct Machine {
    id: u32,
    table: ReplicationTable<u32>,
    poses: Vec<(u32, f32)>,
    /// What its objects are attached to.
    place: Option<Place>,
    claimable: bool,
    events: Vec<ReplicationEvent<u32>>,
}

impl Machine {
    fn new(id: u32, objects: &[(u32, &str)]) -> Self {
        let mut table = ReplicationTable::default();
        for &(key, name) in objects {
            table.register(key, name).unwrap();
        }
        Self {
            id,
            table,
            poses: objects.iter().map(|&(key, _)| (key, 0.0)).collect(),
            place: None,
            claimable: true,
            events: Vec::new(),
        }
    }

    fn place(&mut self, key: u32, x: f32) {
        self.poses.iter_mut().find(|(k, _)| *k == key).unwrap().1 = x;
    }

    fn x(&self, key: u32) -> f32 {
        self.poses.iter().find(|(k, _)| *k == key).unwrap().1
    }
}

/// A host and its clients, a send tick at a time. `lose` is the percentage of
/// packets that don't arrive.
struct Session {
    machines: Vec<Machine>,
    now: f64,
    lose: u32,
    random: u32,
}

impl Session {
    fn new(clients: usize, objects: &[(u32, &str)]) -> Self {
        Self {
            machines: (0..=clients)
                .map(|index| Machine::new(index as u32 + 1, objects))
                .collect(),
            now: 0.0,
            lose: 0,
            random: 1,
        }
    }

    fn tick(&mut self) -> usize {
        self.now += 0.05;
        let clients: Vec<(u32, u64)> = self.machines[1..].iter().map(|m| (m.id, 1)).collect();
        let mut wire = Vec::new();
        for machine in &mut self.machines {
            if machine.id == 1 {
                machine.table.set_session(1, true, &clients);
            } else {
                machine.table.set_session(machine.id, false, &[(1, 1)]);
            }
            for &(key, x) in &machine.poses {
                machine
                    .table
                    .sample(key, at(x), machine.place.as_ref(), machine.claimable);
            }
            for (to, body) in machine.table.packets(self.now) {
                assert!(body.len() <= MAX_BODY);
                wire.push((machine.id, to, body));
            }
        }
        let sent = wire.len();
        for (from, to, body) in wire {
            self.random = self.random.wrapping_mul(1_103_515_245).wrapping_add(12_345);
            if (self.random >> 16) % 100 < self.lose {
                continue;
            }
            if let Some(machine) = self.machines.iter_mut().find(|m| m.id == to) {
                machine.table.receive(from, &body);
            }
        }
        for machine in &mut self.machines {
            for (key, x) in &mut machine.poses {
                if let Some(received) = machine.table.take_received(*key) {
                    *x = received.sample.translation[0];
                    machine.place = received.place;
                }
            }
            machine.events.extend(machine.table.take_events());
        }
        sent
    }

    fn run(&mut self, ticks: usize) {
        for _ in 0..ticks {
            self.tick();
        }
    }

    fn assert_agree(&self, key: u32, owner: u32, x: f32) {
        for machine in &self.machines {
            assert_eq!(machine.table.owner(key), Some(owner), "on {}", machine.id);
            assert_eq!(machine.x(key), x, "on {}", machine.id);
        }
    }
}

#[test]
fn records_survive_the_wire_and_split_between_packets() {
    let mut writer = Writer::default();
    let mut sent = Vec::new();
    for number in 0..60 {
        let mut sample = at(number as f32);
        if number % 2 == 0 {
            sample.linear = [1.0, 0.0, 0.5];
        }
        sent.push(Record::State(State {
            number,
            revision: 3,
            owner: 2,
            sequence: 9,
            want_ack: number % 3 == 0,
            claimable: number % 5 == 0,
            sample,
            place: (number % 4 == 0).then(|| bed(if number % 8 == 0 { "" } else { "bed" })),
        }));
    }
    sent.push(Record::Bind {
        number: 4,
        id: "readme_book".into(),
    });
    sent.push(Record::Ack {
        number: 4,
        revision: 1,
        sequence: 2,
    });
    for record in &sent {
        writer.push(record);
    }
    let bodies = writer.finish();
    assert!(bodies.len() > 1);
    assert!(bodies.iter().all(|body| body.len() <= MAX_BODY));
    let received: Vec<_> = bodies.iter().flat_map(|body| decode(body)).collect();
    assert_eq!(received, sent);
}

#[test]
fn nonsense_is_dropped() {
    assert!(decode(&[]).is_empty());
    assert!(decode(&[99, 1, 2, 3]).is_empty());
    let mut writer = Writer::default();
    let mut sample = at(0.0);
    sample.translation[1] = f32::NAN;
    writer.push(&Record::State(State {
        number: 1,
        revision: 1,
        owner: 1,
        sequence: 1,
        want_ack: false,
        claimable: true,
        sample,
        place: None,
    }));
    let body = writer.finish().remove(0);
    assert!(decode(&body).is_empty());
    assert!(decode(&body[..body.len() - 3]).is_empty());
}

#[test]
fn a_joiner_gets_the_hosts_pose_and_then_silence() {
    let mut session = Session::new(1, &[(BOOK, "book")]);
    session.machines[0].place(BOOK, 3.0);
    session.run(12);
    session.assert_agree(BOOK, 1, 3.0);
    assert!(session.machines[0]
        .events
        .contains(&ReplicationEvent::Matched { key: BOOK, peer: 2 }));
    assert!(session.machines[1]
        .events
        .contains(&ReplicationEvent::Matched { key: BOOK, peer: 1 }));
    for _ in 0..20 {
        assert_eq!(session.tick(), 0, "an object at rest sends nothing");
    }
}

/// Put on something where it already is, it still has to be told.
#[test]
fn being_attached_is_sent_once_and_reaches_a_late_joiner() {
    let mut session = Session::new(1, &[(BOOK, "book")]);
    session.lose = 30;
    session.run(80);
    session.machines[0].place = Some(bed("bed"));
    session.run(80);
    assert_eq!(session.machines[1].place, Some(bed("bed")));
    session.machines.push(Machine::new(3, &[(BOOK, "book")]));
    session.run(80);
    assert_eq!(session.machines[2].place, Some(bed("bed")));
    assert_eq!(session.tick(), 0, "it rides along without packets");
    session.machines[0].place = None;
    session.run(80);
    assert!(session.machines.iter().all(|machine| machine.place.is_none()));
}

#[test]
fn whoever_claims_it_moves_it_and_keeps_it() {
    let mut session = Session::new(2, &[(BOOK, "book")]);
    session.run(12);
    assert_eq!(session.machines[1].table.claim(BOOK), Claim::Mine);
    for step in 1..=10 {
        session.machines[1].place(BOOK, step as f32);
        session.tick();
    }
    session.run(12);
    session.assert_agree(BOOK, 2, 10.0);
    // The host has checked once that its owner still is one.
    session.run(12);
    assert_eq!(session.tick(), 0);
    // From one client to the other, through the host.
    assert_eq!(session.machines[2].table.claim(BOOK), Claim::Mine);
    session.machines[2].place(BOOK, -4.0);
    session.run(12);
    session.assert_agree(BOOK, 3, -4.0);
    assert!(session.machines[1]
        .events
        .contains(&ReplicationEvent::OwnerChanged {
            key: BOOK,
            owner: Some(3),
            previous: Some(2),
            is_mine: false,
        }));
}

#[test]
fn of_two_claims_at_once_one_wins_everywhere() {
    for host_claims in [true, false] {
        let mut session = Session::new(2, &[(BOOK, "book")]);
        session.run(12);
        if host_claims {
            // The host has to follow before it can claim.
            session.machines[1].table.claim(BOOK);
            session.run(12);
            session.machines[0].table.claim(BOOK);
        } else {
            session.machines[1].table.claim(BOOK);
        }
        session.machines[2].table.claim(BOOK);
        for (index, machine) in session.machines.iter_mut().enumerate() {
            if machine.table.is_mine(BOOK) {
                machine.place(BOOK, index as f32 + 5.0);
            }
        }
        session.run(20);
        let winner = if host_claims { 0 } else { 1 };
        session.assert_agree(BOOK, winner + 1, winner as f32 + 5.0);
        // The loser can still take it afterwards.
        session.machines[2].table.claim(BOOK);
        session.machines[2].place(BOOK, 9.0);
        session.run(12);
        session.assert_agree(BOOK, 3, 9.0);
    }
}

#[test]
fn an_owner_can_keep_others_from_taking_it() {
    let mut session = Session::new(1, &[(BOOK, "book")]);
    session.run(12);
    // Claimed before hearing that it's no longer allowed: the host refuses.
    session.machines[0].claimable = false;
    session.machines[1].table.claim(BOOK);
    session.machines[1].place(BOOK, 6.0);
    // The host's own sample comes first in a tick.
    session.run(12);
    session.assert_agree(BOOK, 1, 0.0);
    assert_eq!(session.machines[1].table.claim(BOOK), Claim::Refused);
    session.machines[0].claimable = true;
    session.run(6);
    assert_eq!(session.machines[1].table.claim(BOOK), Claim::Mine);
    session.run(12);
    session.assert_agree(BOOK, 2, 0.0);
}

#[test]
fn the_host_takes_over_from_whoever_leaves() {
    let mut session = Session::new(2, &[(BOOK, "book")]);
    session.run(12);
    session.machines[1].table.claim(BOOK);
    session.machines[1].place(BOOK, 7.0);
    session.run(12);
    let mut left = session.machines.remove(1);
    session.run(12);
    session.assert_agree(BOOK, 1, 7.0);
    // On the machine that left, everything is its own again.
    left.table.disconnect();
    assert!(left.table.is_mine(BOOK));
    assert_eq!(left.table.claim(BOOK), Claim::Mine);
}

#[test]
fn a_client_that_loses_the_host_starts_over() {
    let mut host = ReplicationTable::default();
    let mut client = ReplicationTable::default();
    host.register(BOOK, "book").unwrap();
    client.register(BOOK, "book").unwrap();
    let mut now = 0.0;
    for join in 1..=3_u64 {
        for _ in 0..12 {
            now += 0.05;
            host.set_session(1, true, &[(2, join)]);
            client.set_session(2, false, &[(1, join)]);
            host.sample(BOOK, at(join as f32), None, true);
            client.sample(BOOK, at(0.5), None, true);
            for (_, body) in host.packets(now) {
                client.receive(1, &body);
            }
            for (_, body) in client.packets(now) {
                host.receive(2, &body);
            }
        }
        assert_eq!(client.owner(BOOK), Some(1));
        assert_eq!(
            client.take_received(BOOK).map(|r| r.sample.translation[0]),
            Some(join as f32)
        );
        // It holds the object when the connection drops.
        assert_eq!(client.claim(BOOK), Claim::Mine);
        client.sample(BOOK, at(0.5), None, true);
        for (_, body) in client.packets(now + 0.01) {
            host.receive(2, &body);
        }
        assert_eq!(host.owner(BOOK), Some(2));
    }
}

#[test]
fn a_lossy_connection_only_delays() {
    for lose in [10, 30, 50] {
        let mut session = Session::new(2, &[(BOOK, "book"), (CUP, "cup")]);
        session.lose = lose;
        session.run(80);
        session.assert_agree(BOOK, 1, 0.0);
        for round in 0..6 {
            let machine = &mut session.machines[1 + round % 2];
            assert_eq!(machine.table.claim(BOOK), Claim::Mine);
            for step in 0..5 {
                let x = round as f32 * 10.0 + step as f32;
                session.machines[1 + round % 2].place(BOOK, x);
                session.tick();
            }
            session.run(80);
            session.assert_agree(BOOK, 2 + (round % 2) as u32, round as f32 * 10.0 + 4.0);
        }
        session.assert_agree(CUP, 1, 0.0);
    }
}

#[test]
fn objects_can_come_and_go() {
    let mut session = Session::new(1, &[(BOOK, "book")]);
    session.machines[0].table.register(CUP, "cup").unwrap();
    session.machines[0].poses.push((CUP, 2.0));
    session.run(12);
    assert!(session.machines[1].events.contains(&ReplicationEvent::Unknown {
        id: "cup".into(),
        peer: 1,
    }));
    // The client makes its own later.
    session.machines[1].table.register(CUP, "cup").unwrap();
    session.machines[1].poses.push((CUP, 0.0));
    session.run(12);
    session.assert_agree(CUP, 1, 2.0);
    // It holds the cup, and removes it.
    session.machines[1].table.claim(CUP);
    session.run(12);
    session.machines[1].table.unregister(CUP);
    session.run(12);
    assert_eq!(session.machines[0].table.owner(CUP), Some(1));
    assert_eq!(session.tick(), 0);
    // Back again, then gone from the host.
    session.machines[1].table.register(CUP, "cup").unwrap();
    session.run(12);
    session.assert_agree(CUP, 1, 2.0);
    session.machines[0].table.unregister(CUP);
    session.run(12);
    assert!(session.machines[1].table.is_mine(CUP));
    assert_eq!(session.machines[1].table.owner(CUP), None);
    assert_eq!(session.tick(), 0);
}

#[test]
fn an_id_can_only_be_used_once() {
    let mut table = ReplicationTable::default();
    assert_eq!(table.register(BOOK, "book"), Ok(()));
    assert_eq!(table.register(BOOK, "book"), Ok(()));
    assert_eq!(table.register(CUP, "book"), Err(BOOK));
    table.unregister(BOOK);
    assert_eq!(table.register(CUP, "book"), Ok(()));
}
