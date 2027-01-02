//! Shared objects: what `ReplicationTable` decides, applied to the scene
//! (docs/task/replicated-transforms.md).
//!
//! Each object is one transform with a `Replicated` directly under it. Its
//! owner's machine moves it as it likes and sends where it is; the others
//! show that through a `MotionBlend`, with the object's own `Velocity` off.
//! Grabbing an object takes it over, as does pushing one that stands still
//! (`Pushable`). One its owner attaches to a shared vehicle, or to another
//! shared object, is attached to the same part of it everywhere, and rides
//! along with nothing sent (replication_places.rs). Everything travels on the
//! `MultiplayerSession`'s connection. Without a session, or a peer in it,
//! there is nothing to do per frame and no blend or probe is made.
use super::grabbable_system::reparent_preserving_world;
use super::replication_places::{Anchor, anchor_of, find_place, is_attached, pose_from, pose_on};
use crate::engine::ecs::component::{
    Component, MotionBlendComponent, MotionCorrection, MotionProbeComponent, PushableComponent,
    ReplicatedComponent, ReplicatedPhysics, ReplicationScopeComponent, SerializeComponent,
    TransformComponent, VelocityComponent,
};
use crate::engine::ecs::system::{GrabbableSystem, MultiplayerSystem};
use crate::engine::ecs::{ComponentId, EventSignal, IntentValue, SignalEmitter, World};
use crate::engine::replication::{
    Claim, MAX_ID_BYTES, Place, ReplicationEvent, ReplicationTable, Sample,
};
use crate::engine::transform::TransformSpace;
use std::collections::BTreeMap;

/// Seconds between the poses of a moving object.
const SEND_INTERVAL: f32 = 0.05;

#[derive(Debug)]
struct Entry {
    id: String,
    scope: ComponentId,
    target: ComponentId,
    /// The `Velocity` that moves the target, when it has one: its parent.
    velocity: Option<ComponentId>,
    physics: ReplicatedPhysics,
    blend: Option<ComponentId>,
    probe: Option<ComponentId>,
    /// In the table, as opposed to switched off.
    shared: bool,
    /// Another machine moves it.
    following: bool,
    /// Its `Velocity` was on, and is off while following.
    velocity_stopped: bool,
    /// Where it hung when it was added; a copy taken off something goes back
    /// there.
    home: Option<ComponentId>,
    /// The parent `anchor` was worked out for.
    anchored_under: Option<Option<ComponentId>>,
    /// What it's attached to here, to tell the others.
    anchor: Option<Anchor>,
    /// Following: what its owner has it attached to.
    attached: Option<Attached>,
}

#[derive(Debug)]
struct Attached {
    place: Place,
    sample: Sample,
    /// The component it was hung on; `None` until that's done.
    part: Option<ComponentId>,
    /// That it isn't here has been reported.
    missing: bool,
}

#[derive(Debug, Default)]
pub struct ReplicationSystem {
    /// Added since the last pass; by then the scene around them is complete.
    added: Vec<ComponentId>,
    entries: BTreeMap<ComponentId, Entry>,
    table: ReplicationTable<ComponentId>,
    removed: Vec<(ComponentId, String)>,
    now: f64,
    since_send: f32,
    peers: Vec<(u32, u64)>,
    packets: Vec<(u32, Vec<u8>)>,
}

impl ReplicationSystem {
    pub fn register(&mut self, component: ComponentId) {
        if !self.added.contains(&component) && !self.entries.contains_key(&component) {
            self.added.push(component);
        }
    }

    pub fn component_removed(&mut self, world: &mut World, component: ComponentId) {
        self.added.retain(|&added| added != component);
        let Some(mut entry) = self.entries.remove(&component) else {
            return;
        };
        self.table.unregister(component);
        if let Some(scope) =
            world.get_component_by_id_as_mut::<ReplicationScopeComponent>(entry.scope)
        {
            scope.objects.retain(|(id, _)| *id != entry.id);
        }
        // The object may stay without its `Replicated`.
        set_following(world, &mut entry, false);
        self.removed.push((entry.scope, entry.id));
    }

    /// After this frame's motion probes and the session's receive, before
    /// blends move their transforms.
    pub fn tick(
        &mut self,
        world: &mut World,
        session: &mut MultiplayerSystem,
        grabs: &mut GrabbableSystem,
        emit: &mut dyn SignalEmitter,
        dt: f32,
    ) {
        for component in std::mem::take(&mut self.added) {
            self.add(world, emit, component);
        }
        for (scope, id) in std::mem::take(&mut self.removed) {
            if world.get_component_record(scope).is_some() {
                emit.push_event(scope, EventSignal::ReplicatedRemoved { id });
            }
        }
        if self.entries.is_empty() && !self.table.has_peers() {
            return;
        }
        self.now += dt.max(0.0) as f64;
        self.since_send += dt.max(0.0);

        let mut peers = std::mem::take(&mut self.peers);
        match session.replication_peers(&mut peers) {
            Some((local, host)) => self.table.set_session(local, host, &peers),
            None => self.table.disconnect(),
        }
        self.peers = peers;
        if !self.table.has_peers() {
            // Whatever a leaving peer owned is this machine's again.
            self.apply_events(world, grabs, emit);
            return;
        }
        self.sync_with_components(world);
        self.add_motion_helpers(world, emit);

        let mut packets = std::mem::take(&mut self.packets);
        session.take_replication(&mut packets);
        for (peer, body) in &packets {
            self.table.receive(*peer, body);
        }
        self.packets = packets;
        // A lost object leaves the hand here, before what's held is claimed.
        self.apply_events(world, grabs, emit);
        self.claim_requested(world);
        self.claim_held(world, grabs, emit);
        self.claim_pushed(world);
        self.apply_events(world, grabs, emit);

        let due = self.since_send >= SEND_INTERVAL;
        if due {
            // A late frame doesn't send twice to catch up.
            self.since_send %= SEND_INTERVAL;
            self.sample_owned(world);
            for (peer, body) in self.table.packets(self.now) {
                session.send_replication(peer, &body);
            }
        }
        self.show_received(world, grabs, emit, due);
    }

    fn add(&mut self, world: &mut World, emit: &mut dyn SignalEmitter, component: ComponentId) {
        let Some(replicated) = world.get_component_by_id_as::<ReplicatedComponent>(component)
        else {
            return;
        };
        let id = replicated.id.clone();
        let physics = replicated.physics;
        // Without a scope it isn't shared: a prefab can carry one anywhere.
        let Some(scope) = nearest_scope(world, component) else {
            return;
        };
        let Some(target) = world.parent_of(component).filter(|&parent| {
            world
                .get_component_by_id_as::<TransformComponent>(parent)
                .is_some()
        }) else {
            eprintln!("[replication] '{id}' must sit directly under the transform it shares");
            return;
        };
        if id.is_empty() || id.len() > MAX_ID_BYTES {
            eprintln!(
                "[replication] '{id}' isn't shared: an id has 1 to {MAX_ID_BYTES} bytes"
            );
            return;
        }
        if let Some(other) = self.entries.values().find(|entry| entry.id == id) {
            eprintln!(
                "[replication] two objects have the id '{id}': {} is shared, {} isn't",
                described(world, other.target),
                described(world, target)
            );
            return;
        }
        let velocity = world.parent_of(target).filter(|&parent| {
            world
                .get_component_by_id_as::<VelocityComponent>(parent)
                .is_some()
        });
        self.entries.insert(
            component,
            Entry {
                id: id.clone(),
                scope,
                target,
                velocity,
                physics,
                blend: None,
                probe: None,
                shared: false,
                following: false,
                velocity_stopped: false,
                home: world.parent_of(target),
                anchored_under: None,
                anchor: None,
                attached: None,
            },
        );
        if let Some(scope) = world.get_component_by_id_as_mut::<ReplicationScopeComponent>(scope) {
            scope.objects.push((id.clone(), target));
        }
        emit.push_event(scope, EventSignal::ReplicatedAdded { id, target });
    }

    /// `enabled` puts an object in the table or takes it out; `owner()` and
    /// `is_mine()` read what the table says.
    fn sync_with_components(&mut self, world: &mut World) {
        for (&component, entry) in &mut self.entries {
            let Some(replicated) =
                world.get_component_by_id_as_mut::<ReplicatedComponent>(component)
            else {
                continue;
            };
            let switched = replicated.enabled != entry.shared;
            entry.shared = replicated.enabled;
            if switched && entry.shared {
                // Ids are unique among the entries.
                let _ = self.table.register(component, &entry.id);
            } else if switched {
                self.table.unregister(component);
            }
            replicated.owner = self.table.owner(component);
            replicated.is_mine = self.table.is_mine(component);
            if switched && !entry.shared {
                set_following(world, entry, false);
            }
        }
    }

    /// The blend that shows an object while following and the probe that
    /// measures it while owned: made once somebody else is here, unless the
    /// object has its own.
    fn add_motion_helpers(&mut self, world: &mut World, emit: &mut dyn SignalEmitter) {
        for entry in self.entries.values_mut() {
            if entry.probe.is_some() || !entry.shared {
                continue;
            }
            let children = world.children_of(entry.target);
            let own_blend = children.iter().copied().find(|&child| {
                world
                    .get_component_by_id_as::<MotionBlendComponent>(child)
                    .is_some()
            });
            let own_probe = children.iter().copied().find(|&child| {
                world
                    .get_component_by_id_as::<MotionProbeComponent>(child)
                    .is_some()
            });
            let blend = own_blend.unwrap_or_else(|| {
                let blend = MotionBlendComponent::default();
                add_helper(world, emit, entry.target, "replicated_blend", Box::new(blend))
            });
            let probe = own_probe.unwrap_or_else(|| {
                let probe = MotionProbeComponent::default();
                add_helper(world, emit, entry.target, "replicated_probe", Box::new(probe))
            });
            if let Some(blend) = world.get_component_by_id_as_mut::<MotionBlendComponent>(blend) {
                blend.set_enabled(entry.following);
            }
            entry.blend = Some(blend);
            entry.probe = Some(probe);
        }
    }

    fn claim_requested(&mut self, world: &mut World) {
        for &component in self.entries.keys() {
            if let Some(replicated) =
                world.get_component_by_id_as_mut::<ReplicatedComponent>(component)
                && replicated.claim_requested
                && self.table.claim(component) != Claim::NotYet
            {
                replicated.claim_requested = false;
            }
        }
    }

    /// Holding an object takes it over, or lets go when its owner won't
    /// have that.
    fn claim_held(
        &mut self,
        world: &mut World,
        grabs: &mut GrabbableSystem,
        emit: &mut dyn SignalEmitter,
    ) {
        for (&component, entry) in &self.entries {
            if !self.table.is_mine(component)
                && grabs.is_held(entry.target)
                && self.table.claim(component) == Claim::Refused
            {
                grabs.end_grabs_of(world, emit, entry.target);
            }
        }
    }

    /// Pushing something that stands still takes it over. Not while it
    /// moves, or two players pushing one thing would keep swapping it.
    fn claim_pushed(&mut self, world: &World) {
        for (&component, entry) in &self.entries {
            if self.table.is_mine(component) || !self.table.is_settled(component) {
                continue;
            }
            let pushed = entry.velocity.is_some_and(|velocity| {
                world.children_of(velocity).iter().any(|&child| {
                    world
                        .get_component_by_id_as::<PushableComponent>(child)
                        .is_some_and(|pushable| pushable.pushed)
                })
            });
            if pushed {
                self.table.claim(component);
            }
        }
    }

    fn apply_events(
        &mut self,
        world: &mut World,
        grabs: &mut GrabbableSystem,
        emit: &mut dyn SignalEmitter,
    ) {
        for event in self.table.take_events() {
            match event {
                ReplicationEvent::Matched { key, peer } => {
                    if let Some(entry) = self.entries.get(&key) {
                        emit.push_event(
                            entry.scope,
                            EventSignal::ReplicatedMatched {
                                id: entry.id.clone(),
                                target: entry.target,
                                peer_id: peer,
                            },
                        );
                    }
                }
                ReplicationEvent::Unknown { id, peer } => {
                    eprintln!(
                        "[replication] peer {peer} shares '{id}', which isn't in this scene (yet)"
                    );
                    let scopes: Vec<_> = world.ids_of::<ReplicationScopeComponent>().collect();
                    for scope in scopes {
                        emit.push_event(
                            scope,
                            EventSignal::ReplicatedUnknown {
                                id: id.clone(),
                                peer_id: peer,
                            },
                        );
                    }
                }
                ReplicationEvent::OwnerChanged {
                    key,
                    owner,
                    previous,
                    is_mine,
                } => {
                    let Some(entry) = self.entries.get_mut(&key) else {
                        continue;
                    };
                    if let Some(replicated) =
                        world.get_component_by_id_as_mut::<ReplicatedComponent>(key)
                    {
                        replicated.owner = owner;
                        replicated.is_mine = is_mine;
                    }
                    // Taken out of this machine's hand. (Held when joining,
                    // it had no owner here, and is claimed instead.)
                    if !is_mine && !entry.following && previous.is_some() {
                        grabs.end_grabs_of(world, emit, entry.target);
                    }
                    set_following(world, entry, !is_mine);
                    let event = EventSignal::ReplicatedOwnerChanged {
                        id: entry.id.clone(),
                        target: entry.target,
                        owner,
                        previous,
                        is_mine,
                    };
                    // It bubbles from the object to its scope, unless
                    // somebody holds the object somewhere else.
                    if nearest_scope(world, key) != Some(entry.scope) {
                        emit.push_event(entry.scope, event.clone());
                    }
                    emit.push_event(key, event);
                }
            }
        }
    }

    fn sample_owned(&mut self, world: &World) {
        for (&component, entry) in &mut self.entries {
            if !self.table.is_mine(component) {
                continue;
            }
            let claimable = world
                .get_component_by_id_as::<ReplicatedComponent>(component)
                .is_none_or(|replicated| replicated.claimable);
            // Names are looked up only when it has been put somewhere else.
            let parent = world.parent_of(entry.target);
            if entry.anchored_under != Some(parent) {
                entry.anchored_under = Some(parent);
                entry.anchor = anchor_of(world, parent);
            }
            if let Some(anchor) = &entry.anchor {
                if let Some((translation, rotation)) = pose_on(world, anchor.part, entry.target) {
                    let sample = Sample {
                        translation,
                        rotation,
                        linear: [0.0; 3],
                        acceleration: [0.0; 3],
                        angular: [0.0; 3],
                    };
                    self.table
                        .sample(component, sample, Some(&anchor.place), claimable);
                }
                continue;
            }
            let Some(probe) = entry
                .probe
                .and_then(|probe| world.get_component_by_id_as::<MotionProbeComponent>(probe))
            else {
                continue;
            };
            // None until the probe's first pass.
            let Some((translation, rotation)) = probe.previous else {
                continue;
            };
            self.table.sample(
                component,
                Sample {
                    translation,
                    rotation,
                    linear: probe.linear,
                    acceleration: probe.acceleration,
                    angular: probe.angular,
                },
                None,
                claimable,
            );
        }
    }

    /// `due`: whether to look again for what isn't in the scene yet.
    fn show_received(
        &mut self,
        world: &mut World,
        grabs: &GrabbableSystem,
        emit: &mut dyn SignalEmitter,
        due: bool,
    ) {
        for (&component, entry) in &mut self.entries {
            if !entry.following {
                continue;
            }
            let received = self.table.take_received(component);
            let fresh = received.is_some();
            let mut in_the_open = None;
            if let Some(received) = received {
                if let Some(place) = received.place {
                    let missing = entry
                        .attached
                        .as_ref()
                        .is_some_and(|known| known.missing && known.place == place);
                    entry.attached = Some(Attached {
                        place,
                        sample: received.sample,
                        part: None,
                        missing,
                    });
                } else {
                    entry.attached = None;
                    in_the_open = Some(received.sample);
                }
            }
            if entry.attached.is_some() {
                if !grabs.is_held(entry.target) {
                    attach(world, emit, entry, fresh || due);
                }
                continue;
            }
            let Some(sample) = in_the_open else {
                continue;
            };
            detach(world, emit, entry);
            let Some(blend) = entry
                .blend
                .and_then(|blend| world.get_component_by_id_as_mut::<MotionBlendComponent>(blend))
            else {
                continue;
            };
            blend.set_enabled(true);
            blend.pending = Some(MotionCorrection {
                translation: sample.translation,
                rotation_quat_xyzw: sample.rotation,
                linear: Some(sample.linear),
                acceleration: Some(sample.acceleration),
                angular: Some(sample.angular),
            });
        }
    }
}

fn add_helper(
    world: &mut World,
    emit: &mut dyn SignalEmitter,
    target: ComponentId,
    name: &str,
    component: Box<dyn Component>,
) -> ComponentId {
    let helper = world.add_component_boxed_named(name, component);
    let serialize = world.add_component(SerializeComponent::off());
    let _ = world.add_child(helper, serialize);
    if world.add_child(target, helper).is_ok() {
        world.init_component_tree(helper, emit);
    }
    helper
}

/// Hang a followed object where its owner has it. It stays there by itself:
/// after that this only notices that something else took it off.
fn attach(world: &mut World, emit: &mut dyn SignalEmitter, entry: &mut Entry, look: bool) {
    let target = entry.target;
    let parent = world.parent_of(target);
    let Some(attached) = &mut entry.attached else {
        return;
    };
    if !look || (attached.part.is_some() && attached.part == parent) {
        return;
    }
    let Some(part) = find_place(world, &attached.place) else {
        if !attached.missing {
            attached.missing = true;
            eprintln!(
                "[replication] '{}' is attached to '{}' of '{}', which isn't here (yet)",
                entry.id, attached.place.part, attached.place.on
            );
        }
        return;
    };
    let Some((translation, rotation)) = pose_from(
        world,
        part,
        attached.sample.translation,
        attached.sample.rotation,
    ) else {
        return;
    };
    if parent != Some(part) && reparent_preserving_world(world, target, Some(part), emit).is_err()
    {
        return;
    }
    attached.part = Some(part);
    if let Some(blend) = entry
        .blend
        .and_then(|blend| world.get_component_by_id_as_mut::<MotionBlendComponent>(blend))
    {
        blend.pending = None;
        blend.pending_snap = None;
        blend.set_enabled(false);
    }
    emit.push_intent_now(
        target,
        IntentValue::PatchTransformTrs {
            component_id: target,
            space: TransformSpace::World,
            translation: Some(translation),
            rotation: Some(rotation),
        },
    );
}

/// Its owner has it in the open: take it off the vehicle it's on here.
fn detach(world: &mut World, emit: &mut dyn SignalEmitter, entry: &Entry) {
    if !is_attached(world, world.parent_of(entry.target)) {
        return;
    }
    let home = entry.home.filter(|&home| {
        world.get_component_record(home).is_some() && !is_attached(world, Some(home))
    });
    if reparent_preserving_world(world, entry.target, home, emit).is_err() {
        let _ = reparent_preserving_world(world, entry.target, None, emit);
    }
}

/// Let another machine move the object, or this one again.
fn set_following(world: &mut World, entry: &mut Entry, following: bool) {
    if entry.following == following {
        return;
    }
    entry.following = following;
    entry.attached = None;
    if let Some(blend) = entry
        .blend
        .and_then(|blend| world.get_component_by_id_as_mut::<MotionBlendComponent>(blend))
    {
        blend.pending = None;
        blend.pending_snap = None;
        blend.set_enabled(following);
    }
    let Some(velocity) = entry
        .velocity
        .and_then(|velocity| world.get_component_by_id_as_mut::<VelocityComponent>(velocity))
    else {
        return;
    };
    if following && entry.physics == ReplicatedPhysics::Engine && velocity.enabled {
        velocity.enabled = false;
        velocity.linear_local_mps = [0.0; 3];
        velocity.angular_local_radps = [0.0; 3];
        velocity.spring_tilt = [0.0; 2];
        entry.velocity_stopped = true;
    } else if !following && std::mem::take(&mut entry.velocity_stopped) {
        velocity.enabled = true;
    }
}

fn nearest_scope(world: &World, component: ComponentId) -> Option<ComponentId> {
    let mut current = world.parent_of(component);
    while let Some(id) = current {
        if world
            .get_component_by_id_as::<ReplicationScopeComponent>(id)
            .is_some()
        {
            return Some(id);
        }
        current = world.parent_of(id);
    }
    None
}

fn described(world: &World, target: ComponentId) -> String {
    world
        .component_label(target)
        .map_or_else(|| format!("{target:?}"), |name| format!("'{name}'"))
}
