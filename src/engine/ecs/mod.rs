mod batch_watch;
pub mod command_queue;
pub mod component;
pub mod signals;
pub mod system;
pub mod world_query_adapter;

#[cfg(test)]
mod world_graph_tests;

use crate::engine::graphics::{RenderAssets, VisualWorld};
use slotmap::{SlotMap, new_key_type};
use std::cell::RefCell;
use std::collections::HashMap;

new_key_type! {
    /// Global component identity (dense arena key).
    pub struct ComponentId;
}

/// Reference to one World-owned structural attachment, not a mount relationship.
/// Reattaching the same endpoints creates a new revision; stale references never
/// acquire ownership of that replacement. ComponentId also guards slot reuse.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AttachmentRef {
    parent: ComponentId,
    child: ComponentId,
    revision: u64,
}

impl AttachmentRef {
    pub fn parent(self) -> ComponentId {
        self.parent
    }

    pub fn child(self) -> ComponentId {
        self.child
    }
}

// Re-export these so other modules can use `crate::engine::ecs::Transform`
// and `crate::engine::ecs::Renderable` consistently.
#[allow(unused_imports)]
pub use crate::engine::graphics::primitives::{Renderable, Transform, TransformMatrix};

pub use command_queue::CommandQueue;
pub use signals::{
    EventSignal, IntentSignal, IntentValue, KeyboardEvent, ListenerGate, PointerActivationSource,
    PoseApplyMode, RxWorld, Signal, SignalEmitter, SignalHandler, SignalKind, SignalWhen,
};
pub use system::{System, SystemWorld};
pub use world_query_adapter::WorldQueryAdapter;

/// Bundle of mutable engine state passed to component mutation APIs.
///
/// This exists to avoid threading `&mut World`, `&mut SystemWorld`, and `&mut VisualWorld`
/// through every component call.
pub struct WorldContext<'a> {
    pub world: &'a mut World,
    pub systems: &'a mut SystemWorld,
    pub visuals: &'a mut VisualWorld,
    pub render_assets: &'a mut RenderAssets,
}

impl<'a> WorldContext<'a> {
    pub fn new(
        world: &'a mut World,
        systems: &'a mut SystemWorld,
        visuals: &'a mut VisualWorld,
        render_assets: &'a mut RenderAssets,
    ) -> Self {
        Self {
            world,
            systems,
            visuals,
            render_assets,
        }
    }
}

/// Bumped whenever any World removes a component, and whenever a World is
/// made (its components replace another's): while it holds, every component
/// a script has seen is alive, so scripts skip checking (component_removals).
static COMPONENT_REMOVALS: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);

pub fn component_removals() -> u64 {
    COMPONENT_REMOVALS.load(std::sync::atomic::Ordering::Relaxed)
}

fn bump_component_removals() {
    COMPONENT_REMOVALS.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
}

/// A new World counts as a removal (see COMPONENT_REMOVALS).
struct RemovalEpoch;
impl Default for RemovalEpoch {
    fn default() -> Self {
        bump_component_removals();
        Self
    }
}

/// Entries the topology log keeps; past this its older half is dropped and
/// readers still behind it rebuild in full.
const TOPOLOGY_LOG_LIMIT: usize = 32_768;
/// Changes a contact feed holds before it gives up and asks its reader for
/// a full refresh.
const CONTACT_CHANGE_LIMIT: usize = 65_536;

/// Note `id` in every contact feed (`World::contact_changes`). A function
/// of the field so typed writes can call it while holding their component.
fn note_contact_change(feeds: &mut [ContactFeed], id: ComponentId) {
    for feed in feeds.iter_mut() {
        feed.note(id);
    }
}

/// One collision index's unread contact changes.
#[derive(Debug)]
struct ContactFeed {
    /// `None` once it overflowed (`CONTACT_CHANGE_LIMIT`).
    changes: Option<std::collections::HashSet<ComponentId>>,
    /// The index keeps `CollisionContext` surfaces in their context's
    /// coordinates, so it needn't hear of parts that only rode along with
    /// their context's frame (`World::ridden_transform_mut`).
    context_local: bool,
}

impl ContactFeed {
    fn note(&mut self, id: ComponentId) {
        if let Some(changes) = &mut self.changes
            && changes.insert(id)
            && changes.len() > CONTACT_CHANGE_LIMIT
        {
            self.changes = None;
        }
    }
}

/// World: owns all global components.
#[derive(Default)]
pub struct World {
    _removal_epoch: RemovalEpoch,
    pub(crate) geometry_bakes: Option<Box<system::geometry_bake::GeometryBakes>>,
    /// Invalidates retained selector results on topology/label/GUID changes.
    query_revision: u64,
    transform_operator_ids: std::collections::HashSet<ComponentId>,
    transform_operator_revision: u64,
    spring_collider_ids: std::collections::HashSet<ComponentId>,
    spring_collider_revision: u64,
    /// Writes to what the combined meshes were baked from or are placed by.
    pub(crate) batch_watch: batch_watch::BatchWatch,
    /// Typed contact registry: discovery never walks unrelated scene components.
    collidable_ids: std::collections::HashSet<ComponentId>,
    drop_zone_ids: std::collections::BTreeSet<ComponentId>,
    damage_ids: std::collections::HashSet<ComponentId>,
    /// Damage impacts queued without creating components (`Damage.at` from
    /// scripts), drained once per frame by the destruction and integrity
    /// systems, in submission order.
    queued_damage: Vec<component::DamageComponent>,
    /// Subtrees whose rendering is switched off (`T.set_rendered(false)`):
    /// their components stay (state, collision, scripts) but nothing under
    /// them draws. The revision changes with every switch.
    render_hidden_roots: std::collections::HashSet<ComponentId>,
    /// Subtrees hidden because their room is unloaded (RoomSystem), kept
    /// apart from script switches so neither overrides the other. Shares
    /// `render_hidden_revision`.
    room_hidden_roots: std::collections::HashSet<ComponentId>,
    render_hidden_revision: u64,
    destroyable_ids: std::collections::HashSet<ComponentId>,
    lod_ids: std::collections::HashSet<ComponentId>,
    view_follow_ids: std::collections::HashSet<ComponentId>,
    armature_ids: std::collections::HashSet<ComponentId>,
    editor_ui_ids: std::collections::HashSet<ComponentId>,
    /// Every component by its concrete type, in id order (`ids_of`), so a
    /// system finds its few components without walking the whole world.
    ids_by_type: HashMap<std::any::TypeId, std::collections::BTreeSet<ComponentId>>,
    /// Components a collision index must re-resolve (`CollidableBvh::sync`),
    /// one set per index (`contact_feed`), so each sees every change however
    /// often the others sync. An overflowed set (`CONTACT_CHANGE_LIMIT`)
    /// makes that index refresh in full.
    contact_changes: RefCell<Vec<ContactFeed>>,
    /// Components whose record changed (added, reparented, children or
    /// label/GUID edited) or that were removed, in order with repeats, for
    /// the caches that patch themselves per change instead of rebuilding on
    /// every `query_revision` (transform tree, ancestor indexes, collision
    /// indexes). Each reader keeps a cursor (`topology_cursor`) and reads
    /// what came after it (`topology_changes_since`).
    topology_log: Vec<ComponentId>,
    /// Cursor of `topology_log[0]`; moves as old entries are dropped.
    topology_log_start: u64,
    /// The last REMOVED_MEMORY removed components, described (type, label and
    /// nearest labelled ancestor), so a stale script handle can say what it was.
    recently_removed: std::collections::VecDeque<(ComponentId, String)>,
    components: SlotMap<ComponentId, crate::engine::ecs::component::ComponentNode>,
    /// Additional incoming edges for shared leaf Shading declarations. Ordinary
    /// trees retain their inline parent and allocate no adjacency side storage.
    additional_parents: HashMap<ComponentId, Vec<AttachmentRef>>,
    attachment_sequence: u64,
    shading_topology_changes: std::collections::HashSet<ComponentId>,
    material_changes: std::collections::HashSet<ComponentId>,
    guid_index: HashMap<uuid::Uuid, ComponentId>,
    /// MMQ parser instance with per-instance AST cache. Behind a RefCell so
    /// `find_component(&self, ...)` can mutate the cache without forcing
    /// every caller to thread `&mut World`. Single-threaded — World lives
    /// on the main thread.
    mmq_parser: RefCell<mittens_query::mmq::MmqQuerySyntax>,
}

impl World {
    /// Fast GUID -> ComponentId lookup.
    pub fn component_id_by_guid(&self, guid: uuid::Uuid) -> Option<ComponentId> {
        self.guid_index.get(&guid).copied()
    }

    /// Replace the GUID of an already-inserted component, keeping its
    /// ComponentId stable. Used by spawn paths that restore an authored
    /// `guid = "..."` property after `create_component` has already minted
    /// a fresh GUID.
    ///
    /// Returns Err if the target id is missing, or if the new guid is
    /// already taken by another component (would silently overwrite the
    /// reverse index otherwise).
    pub fn set_component_guid(
        &mut self,
        id: ComponentId,
        new_guid: uuid::Uuid,
    ) -> Result<(), String> {
        let Some(node) = self.get_component_record(id) else {
            return Err(format!("set_component_guid: component {id:?} missing"));
        };
        let old_guid = node.guid;
        if old_guid == new_guid {
            return Ok(());
        }
        if let Some(&existing) = self.guid_index.get(&new_guid) {
            if existing != id {
                return Err(format!(
                    "set_component_guid: guid {new_guid} already in use by {existing:?}"
                ));
            }
        }
        self.guid_index.remove(&old_guid);
        self.guid_index.insert(new_guid, id);
        if let Some(node) = self.get_component_record_mut(id) {
            node.guid = new_guid;
        }
        Ok(())
    }

    /// Add a new component to the world (no parent) and return its id.
    ///
    /// Note: this currently does *not* call `Component::init`. That should happen via a
    /// higher-level API that has access to `SystemWorld` and `VisualWorld`.
    pub fn add_component<T: crate::engine::ecs::component::Component>(
        &mut self,
        c: T,
    ) -> ComponentId {
        // We set the id after insertion so components that cache their id can do so.
        let id = self.add_component_boxed(Box::new(c));
        if let Some(node) = self.get_component_record_mut(id) {
            node.component.set_id(id);
        }
        id
    }

    /// Register a new component in the world and return its id.
    ///
    /// This is intentionally a storage/identity operation only: it does *not* call
    /// `Component::init`.
    pub fn register<T: crate::engine::ecs::component::Component>(&mut self, c: T) -> ComponentId {
        self.add_component(c)
    }

    /// Whether this component has had `Component::init` invoked.
    pub fn is_initialized(&self, c: ComponentId) -> bool {
        self.get_component_record(c)
            .map(|n| n.initialized)
            .unwrap_or(false)
    }

    /// Add a new component to the world (no parent). Returns its global id.
    pub fn add_component_boxed(
        &mut self,
        c: Box<dyn crate::engine::ecs::component::Component>,
    ) -> ComponentId {
        let node = crate::engine::ecs::component::ComponentNode::new(c);
        let guid = node.guid;
        let id = self.components.insert(node);
        self.track_component_dependencies(id);
        let _old = self.guid_index.insert(guid, id);
        if let Some(node) = self.get_component_record_mut(id) {
            node.component.set_id(id);
        }
        id
    }

    /// Add a new boxed component with an explicit stored name.
    pub fn add_component_boxed_named(
        &mut self,
        name: impl Into<String>,
        c: Box<dyn crate::engine::ecs::component::Component>,
    ) -> ComponentId {
        let node = crate::engine::ecs::component::ComponentNode::new_named(name, c);
        let guid = node.guid;
        let id = self.components.insert(node);
        self.track_component_dependencies(id);
        let _old = self.guid_index.insert(guid, id);
        if let Some(node) = self.get_component_record_mut(id) {
            node.component.set_id(id);
        }
        id
    }

    /// Add a new boxed component with a restored GUID and explicit stored name.
    ///
    /// This is intended for deserialization.
    pub fn add_component_boxed_with_guid_named(
        &mut self,
        guid: uuid::Uuid,
        name: impl Into<String>,
        c: Box<dyn crate::engine::ecs::component::Component>,
    ) -> ComponentId {
        if self.guid_index.contains_key(&guid) {
            panic!("duplicate component guid inserted into World: {}", guid);
        }

        let node = crate::engine::ecs::component::ComponentNode::new_with_guid_named(guid, name, c);
        let guid = node.guid;
        let id = self.components.insert(node);
        self.track_component_dependencies(id);
        self.guid_index.insert(guid, id);
        if let Some(node) = self.get_component_record_mut(id) {
            node.component.set_id(id);
        }
        id
    }

    /// Temporary alias during migration.
    pub fn spawn_component_boxed(
        &mut self,
        c: Box<dyn crate::engine::ecs::component::Component>,
    ) -> ComponentId {
        self.add_component_boxed(c)
    }

    pub fn get_component_record(
        &self,
        id: ComponentId,
    ) -> Option<&crate::engine::ecs::component::ComponentNode> {
        self.components.get(id)
    }

    /// Alias for `get_component_record`.
    pub fn get_component_node(
        &self,
        id: ComponentId,
    ) -> Option<&crate::engine::ecs::component::ComponentNode> {
        self.get_component_record(id)
    }

    pub fn query_revision(&self) -> u64 {
        self.query_revision
    }

    pub(crate) fn damage_ids(&self) -> impl Iterator<Item = ComponentId> + '_ {
        self.damage_ids.iter().copied()
    }
    /// Queue a damage impact. Unlike a Damage component, this changes no
    /// topology or query revision, so collision indexes are not refreshed.
    pub fn queue_damage(&mut self, impact: component::DamageComponent) {
        self.queued_damage.push(impact);
    }
    pub(crate) fn take_queued_damage(&mut self) -> Vec<component::DamageComponent> {
        std::mem::take(&mut self.queued_damage)
    }
    /// Switch rendering of the subtree under `root` off (false) or back on.
    pub fn set_subtree_rendered(&mut self, root: ComponentId, rendered: bool) {
        let changed = if rendered {
            self.render_hidden_roots.remove(&root)
        } else {
            self.render_hidden_roots.insert(root)
        };
        if changed {
            self.render_hidden_revision = self.render_hidden_revision.wrapping_add(1);
        }
    }
    pub(crate) fn render_hidden_roots(&self) -> impl Iterator<Item = ComponentId> + '_ {
        self.render_hidden_roots
            .iter()
            .chain(self.room_hidden_roots.iter())
            .copied()
    }
    pub(crate) fn is_render_hidden_root(&self, id: ComponentId) -> bool {
        self.render_hidden_roots.contains(&id) || self.room_hidden_roots.contains(&id)
    }
    /// Replace the subtrees hidden by unloaded rooms.
    pub(crate) fn set_room_hidden_roots(&mut self, roots: std::collections::HashSet<ComponentId>) {
        if roots != self.room_hidden_roots {
            self.room_hidden_roots = roots;
            self.render_hidden_revision = self.render_hidden_revision.wrapping_add(1);
        }
    }
    /// Whether `id` or any ancestor is hidden by an unloaded room.
    pub(crate) fn room_hidden_under(&self, id: ComponentId) -> bool {
        if self.room_hidden_roots.is_empty() {
            return false;
        }
        let mut node = Some(id);
        while let Some(current) = node {
            if self.room_hidden_roots.contains(&current) {
                return true;
            }
            node = self.parent_of(current);
        }
        false
    }
    pub(crate) fn render_hidden_revision(&self) -> u64 {
        self.render_hidden_revision
    }
    pub(crate) fn destroyable_ids(&self) -> impl Iterator<Item = ComponentId> + '_ {
        self.destroyable_ids.iter().copied()
    }
    /// Every LodComponent (LODs and their levels).
    pub(crate) fn lod_ids(&self) -> impl Iterator<Item = ComponentId> + '_ {
        self.lod_ids.iter().copied()
    }
    /// Every ViewFollowComponent.
    pub(crate) fn view_follow_ids(&self) -> impl Iterator<Item = ComponentId> + '_ {
        self.view_follow_ids.iter().copied()
    }
    /// Whether `id` or any ancestor has its drawing switched off.
    pub(crate) fn render_hidden_under(&self, id: ComponentId) -> bool {
        let mut node = Some(id);
        while let Some(current) = node {
            if self.render_hidden_roots.contains(&current)
                || self.room_hidden_roots.contains(&current)
            {
                return true;
            }
            node = self.parent_of(current);
        }
        false
    }
    pub(crate) fn armature_ids(&self) -> impl Iterator<Item = ComponentId> + '_ {
        self.armature_ids.iter().copied()
    }

    pub(crate) fn editor_ui_ids(&self) -> impl Iterator<Item = ComponentId> + '_ {
        self.editor_ui_ids.iter().copied()
    }
    fn track_component_dependencies(&mut self, id: ComponentId) {
        if let Some(node) = self.components.get(id) {
            let type_id = std::any::Any::type_id(node.component.as_any());
            self.ids_by_type.entry(type_id).or_default().insert(id);
        }
        if self
            .get_component_by_id_as::<component::ArmatureComponent>(id)
            .is_some()
        {
            self.armature_ids.insert(id);
        }
        if self
            .get_component_by_id_as::<component::EditorUIComponent>(id)
            .is_some()
        {
            self.editor_ui_ids.insert(id);
        }
        if self
            .get_component_by_id_as::<component::DamageComponent>(id)
            .is_some()
        {
            self.damage_ids.insert(id);
        }
        if self
            .get_component_by_id_as::<component::DestroyableComponent>(id)
            .is_some()
        {
            self.destroyable_ids.insert(id);
        }
        if self
            .get_component_by_id_as::<component::LodComponent>(id)
            .is_some()
        {
            self.lod_ids.insert(id);
        }
        if self
            .get_component_by_id_as::<component::ViewFollowComponent>(id)
            .is_some()
        {
            self.view_follow_ids.insert(id);
        }
        if self
            .get_component_by_id_as::<component::CollidableComponent>(id)
            .is_some()
        {
            self.collidable_ids.insert(id);
        }
        self.refresh_drop_zone_index(id);
        if self
            .get_component_by_id_as::<component::TransformOperatorComponent>(id)
            .is_some()
        {
            self.transform_operator_ids.insert(id);
        }
        if self
            .get_component_by_id_as::<component::SpringColliderComponent>(id)
            .is_some()
        {
            self.spring_collider_ids.insert(id);
        }
        note_contact_change(self.contact_changes.get_mut(), id);
    }

    /// Every component of type `T`, in id order (the order
    /// `all_components` visits them in).
    pub(crate) fn ids_of<T: 'static>(&self) -> impl Iterator<Item = ComponentId> + '_ {
        self.ids_by_type
            .get(&std::any::TypeId::of::<T>())
            .into_iter()
            .flatten()
            .copied()
    }

    pub(crate) fn transform_operator_ids(&self) -> impl Iterator<Item = ComponentId> + '_ {
        self.transform_operator_ids.iter().copied()
    }

    pub(crate) fn transform_dependency_revision(&self) -> (u64, u64) {
        (self.query_revision, self.transform_operator_revision)
    }

    pub(crate) fn spring_collider_ids(&self) -> impl Iterator<Item = ComponentId> + '_ {
        self.spring_collider_ids.iter().copied()
    }

    pub(crate) fn spring_collision_revision(&self) -> (u64, u64) {
        (self.query_revision, self.spring_collider_revision)
    }

    pub(crate) fn collidable_ids(&self) -> impl Iterator<Item = ComponentId> + '_ {
        self.collidable_ids.iter().copied()
    }

    pub(crate) fn refresh_drop_zone_index(&mut self, id: ComponentId) {
        let Some(zone) = self.get_component_by_id_as::<component::ZoneComponent>(id) else {
            return;
        };
        if zone.drop_index.is_some() {
            self.drop_zone_ids.insert(id);
        } else {
            self.drop_zone_ids.remove(&id);
        }
    }

    pub(crate) fn drop_zone_ids(&self) -> impl Iterator<Item = ComponentId> + '_ {
        self.drop_zone_ids.iter().copied()
    }

    /// A new reader of contact changes, starting from now; see
    /// `take_contact_changes`. `context_local`: see `ContactFeed`.
    pub(crate) fn contact_feed(&self, context_local: bool) -> usize {
        let mut feeds = self.contact_changes.borrow_mut();
        feeds.push(ContactFeed {
            changes: Some(std::collections::HashSet::new()),
            context_local,
        });
        feeds.len() - 1
    }

    /// Swap `feed`'s changes since its last take into `out` (whose capacity
    /// the feed keeps for the next ones). False when the feed overflowed or
    /// is unknown: the reader should refresh everything.
    pub(crate) fn take_contact_changes(
        &self,
        feed: usize,
        out: &mut std::collections::HashSet<ComponentId>,
    ) -> bool {
        out.clear();
        let mut feeds = self.contact_changes.borrow_mut();
        match feeds.get_mut(feed).map(|feed| &mut feed.changes) {
            Some(Some(changes)) => {
                std::mem::swap(changes, out);
                true
            }
            Some(slot) => {
                *slot = Some(std::mem::take(out));
                false
            }
            None => false,
        }
    }

    pub fn get_component_record_mut(
        &mut self,
        id: ComponentId,
    ) -> Option<&mut crate::engine::ecs::component::ComponentNode> {
        // Raw record access can change selector metadata or topology. Ordinary
        // typed component writes bypass this conservative invalidation.
        self.query_revision = self.query_revision.wrapping_add(1);
        note_contact_change(self.contact_changes.get_mut(), id);
        self.note_topology_change(id);
        self.components.get_mut(id)
    }

    fn note_topology_change(&mut self, id: ComponentId) {
        if self.topology_log.len() >= TOPOLOGY_LOG_LIMIT {
            let dropped = TOPOLOGY_LOG_LIMIT / 2;
            self.topology_log.drain(..dropped);
            self.topology_log_start += dropped as u64;
        }
        self.topology_log.push(id);
    }

    /// The topology log's end: a reader that took this has seen every change
    /// so far.
    pub(crate) fn topology_cursor(&self) -> u64 {
        self.topology_log_start + self.topology_log.len() as u64
    }

    /// The components noted since `cursor` (see `topology_log`), with
    /// repeats; `None` when some were already dropped, so the reader must
    /// rebuild in full.
    pub(crate) fn topology_changes_since(&self, cursor: u64) -> Option<&[ComponentId]> {
        let offset = cursor.checked_sub(self.topology_log_start)?;
        self.topology_log.get(usize::try_from(offset).ok()?..)
    }

    /// Returns the engine type identifier for this component (e.g. `"transform"`).
    /// What a removed component was, while it's among the last few hundred
    /// removed: its type, label and nearest labelled ancestor at removal.
    pub fn removed_description(&self, id: ComponentId) -> Option<&str> {
        self.recently_removed
            .iter()
            .rev()
            .find(|(removed, _)| *removed == id)
            .map(|(_, description)| description.as_str())
    }

    fn describe_for_removal(&self, id: ComponentId) -> String {
        let Some(node) = self.get_component_record(id) else {
            return String::new();
        };
        let mut ancestor = self.parent_of(id);
        let mut under = None;
        while let Some(parent) = ancestor {
            match self.get_component_record(parent) {
                Some(record) if !record.name.is_empty() => {
                    under = Some(record.name.clone());
                    break;
                }
                Some(_) => ancestor = self.parent_of(parent),
                None => break,
            }
        }
        format!(
            "{} '{}' under '{}'",
            node.component_type,
            node.name,
            under.as_deref().unwrap_or("")
        )
    }

    pub fn component_name(&self, id: ComponentId) -> Option<&str> {
        self.get_component_record(id)
            .map(|node| node.component_type.as_str())
    }

    /// Returns the user-assigned label for this component (empty string if unset).
    pub fn component_label(&self, id: ComponentId) -> Option<&str> {
        self.get_component_record(id).map(|node| node.name.as_str())
    }

    // --- Topology helpers (component-graph) ---
    /// Unique incoming parent. Returns None for roots and ambiguous shared
    /// declarations; use parents_of for attachment-aware traversal.
    pub fn parent_of(&self, c: ComponentId) -> Option<ComponentId> {
        // There is no implicit "first parent" for a shared declaration.
        let node = self.get_component_record(c)?;
        if node.has_additional_parents {
            return None;
        }
        node.parent
    }

    /// All attachment parents, without allocating. Shared declarations do not
    /// inherit a transform or scope from an arbitrarily selected parent.
    pub fn parents_of(&self, c: ComponentId) -> impl Iterator<Item = ComponentId> + '_ {
        let node = self.get_component_record(c);
        let additional = node
            .filter(|n| n.has_additional_parents)
            .and_then(|_| self.additional_parents.get(&c));
        node.and_then(|n| n.parent)
            .into_iter()
            .chain(additional.into_iter().flatten().map(|edge| edge.parent))
    }

    pub fn attachment_between(
        &self,
        parent: ComponentId,
        child: ComponentId,
    ) -> Option<AttachmentRef> {
        let node = self.get_component_record(child)?;
        if node.parent == Some(parent) {
            return Some(AttachmentRef {
                parent,
                child,
                revision: node.attachment_revision,
            });
        }
        if !node.has_additional_parents {
            return None;
        }
        self.additional_parents
            .get(&child)?
            .iter()
            .find(|edge| edge.parent == parent)
            .copied()
    }

    pub(crate) fn take_shading_topology_changes(
        &mut self,
    ) -> std::collections::HashSet<ComponentId> {
        std::mem::take(&mut self.shading_topology_changes)
    }

    pub(crate) fn is_material_declaration(&self, c: ComponentId) -> bool {
        self.get_component_by_id_as::<component::material::MaterialComponent>(c)
            .is_some()
    }

    pub(crate) fn mark_material_changed(&mut self, component: ComponentId) {
        self.material_changes.insert(component);
    }

    pub(crate) fn mark_material_scope_changed(&mut self, component: ComponentId) {
        let parents: Vec<_> = self.parents_of(component).collect();
        self.shading_topology_changes.extend(parents);
        self.shading_topology_changes.insert(component);
    }

    pub(crate) fn take_material_changes(&mut self) -> std::collections::HashSet<ComponentId> {
        std::mem::take(&mut self.material_changes)
    }

    /// Allocation-free reference to the current incoming attachment.
    pub fn attachment_of(&self, child: ComponentId) -> Option<AttachmentRef> {
        let node = self.get_component_record(child)?;
        if node.has_additional_parents {
            return None;
        }
        Some(AttachmentRef {
            parent: node.parent?,
            child,
            revision: node.attachment_revision,
        })
    }

    /// All World mutation paths invalidate references at the storage boundary,
    /// including direct mutations that do not emit runtime ParentChanged events.
    pub fn attachment_is_live(&self, attachment: AttachmentRef) -> bool {
        self.attachment_between(attachment.parent, attachment.child) == Some(attachment)
    }

    /// Iterator over all component IDs in the world.
    pub fn all_components(&self) -> impl Iterator<Item = ComponentId> + '_ {
        self.components.keys()
    }

    pub fn component_count(&self) -> usize {
        self.components.len()
    }

    pub fn children_of(&self, c: ComponentId) -> &[ComponentId] {
        static EMPTY: [ComponentId; 0] = [];
        self.get_component_record(c)
            .map(|n| n.children.as_slice())
            .unwrap_or(&EMPTY)
    }

    // --- Typed component access ---
    pub fn get_component_by_id_as<T: 'static>(&self, c: ComponentId) -> Option<&T> {
        let node = self.get_component_record(c)?;
        node.component.as_any().downcast_ref::<T>()
    }

    /// A GLTF instance's morph targets and writable morph factors. Unlike
    /// `get_component_by_id_as_mut::<GLTFComponent>`, this does not advance the
    /// spring collision revision: morph weights change every frame (blink,
    /// mouth, scripts) and do not affect collider targets.
    pub(crate) fn gltf_morph_factors_mut(
        &mut self,
        c: ComponentId,
    ) -> Option<(
        &[component::MorphTargetInfo],
        &mut std::collections::BTreeMap<component::MorphTargetKey, component::MorphFactorState>,
    )> {
        let node = self.components.get_mut(c)?;
        let gltf = node.component.as_any_mut().downcast_mut::<component::GLTFComponent>()?;
        Some((&gltf.morph_targets, &mut gltf.morph_factors))
    }

    /// A transform whose world matrix is being brought up to date after it
    /// rode along with its `CollisionContext`'s frame: its place in the
    /// context hasn't changed, so only the indexes that keep every surface in
    /// the world are told.
    pub(crate) fn ridden_transform_mut(
        &mut self,
        c: ComponentId,
    ) -> Option<&mut component::TransformComponent> {
        let node = self.components.get_mut(c)?;
        let transform = node
            .component
            .as_any_mut()
            .downcast_mut::<component::TransformComponent>()?;
        for feed in self.contact_changes.get_mut() {
            if !feed.context_local {
                feed.note(c);
            }
        }
        self.batch_watch.carried(c);
        Some(transform)
    }

    /// A transform whose world matrix is being brought up to date because
    /// something above it moved. Its own place hasn't changed, so a combined
    /// mesh it is baked into needn't look at it.
    pub(crate) fn carried_transform_mut(
        &mut self,
        c: ComponentId,
    ) -> Option<&mut component::TransformComponent> {
        let node = self.components.get_mut(c)?;
        let transform = node
            .component
            .as_any_mut()
            .downcast_mut::<component::TransformComponent>()?;
        note_contact_change(self.contact_changes.get_mut(), c);
        self.batch_watch.carried(c);
        Some(transform)
    }

    pub fn get_component_by_id_as_mut<T: 'static>(&mut self, c: ComponentId) -> Option<&mut T> {
        let node = self.components.get_mut(c)?;
        let typed = node.component.as_any_mut().downcast_mut::<T>()?;
        let kind = std::any::TypeId::of::<T>();
        if kind == std::any::TypeId::of::<component::TransformComponent>()
            || kind == std::any::TypeId::of::<component::ZoneComponent>()
            || kind == std::any::TypeId::of::<component::CollidableComponent>()
        {
            note_contact_change(self.contact_changes.get_mut(), c);
        }
        if kind == std::any::TypeId::of::<component::TransformOperatorComponent>() {
            self.transform_operator_revision = self.transform_operator_revision.wrapping_add(1);
        }
        if kind == std::any::TypeId::of::<component::SpringColliderComponent>()
            || kind == std::any::TypeId::of::<component::GLTFComponent>()
        {
            self.spring_collider_revision = self.spring_collider_revision.wrapping_add(1);
        }
        if kind == std::any::TypeId::of::<component::TransformComponent>()
            || kind == std::any::TypeId::of::<component::RenderableComponent>()
        {
            self.batch_watch.edit(c);
        }
        if kind == std::any::TypeId::of::<component::UVComponent>()
            || kind == std::any::TypeId::of::<component::MeshComponent>()
            || kind == std::any::TypeId::of::<component::destroyable::DestroyedSourceComponent>()
            || kind == std::any::TypeId::of::<component::AmbientOcclusionComponent>()
            || kind == std::any::TypeId::of::<component::CombineMeshComponent>()
        {
            self.batch_watch.input(c);
        }
        Some(typed)
    }

    /// Find the first component under `root` matching `selector`.
    ///
    /// `selector` is parsed as MMQ — `#name`, `Type`, `Type#name`, `[name='...']`, etc.
    /// See `crates/mittens-query/src/mmq/parser.rs`.
    #[track_caller]
    pub fn find_component(&self, root: ComponentId, selector: &str) -> Option<ComponentId> {
        let adapter = crate::engine::ecs::world_query_adapter::WorldQueryAdapter::new(self);
        self.with_query(root, selector, |ast| {
            mittens_query::QueryEvaluator::first(&adapter, root, ast)
        })
        .flatten()
    }

    /// Find all components under `root` matching `selector` (DFS pre-order).
    #[track_caller]
    pub fn find_all_components(&self, root: ComponentId, selector: &str) -> Vec<ComponentId> {
        self.run_query(root, selector)
    }

    /// Roots searched by a live scripting query scoped to `component`.
    ///
    /// Imported glTF nodes are physically attached beneath the asset's transform anchor rather
    /// than the `GLTFComponent` itself. Include the top-level imported nodes recorded in runtime
    /// metadata so `gltf.query(...)` still has the expected asset-instance scope.
    pub fn scripting_query_roots(&self, component: ComponentId) -> Vec<ComponentId> {
        let Some(gltf) =
            self.get_component_by_id_as::<crate::engine::ecs::component::GLTFComponent>(component)
        else {
            return vec![component];
        };

        let spawned: std::collections::HashSet<_> =
            gltf.spawned_node_transforms.iter().copied().collect();
        let mut roots = vec![component];
        roots.extend(gltf.spawned_node_transforms.iter().copied().filter(|node| {
            self.parent_of(*node)
                .is_none_or(|parent| !spawned.contains(&parent))
        }));
        roots
    }

    /// Whether `component` itself matches `selector` (rooted at `component`);
    /// its subtree is not walked.
    #[track_caller]
    pub fn component_matches_selector(&self, component: ComponentId, selector: &str) -> bool {
        let adapter = crate::engine::ecs::world_query_adapter::WorldQueryAdapter::new(self);
        self.with_query(component, selector, |ast| {
            mittens_query::QueryEvaluator::matches_root(&adapter, component, ast)
        })
        .unwrap_or(false)
    }

    pub fn world_roots(&self) -> Vec<ComponentId> {
        self.all_components()
            .filter(|&cid| self.parents_of(cid).next().is_none())
            .collect()
    }

    /// Parse `selector` and run `query` on it; `None` when `root` is gone or
    /// the selector does not parse.
    #[track_caller]
    fn with_query<R>(
        &self,
        root: ComponentId,
        selector: &str,
        query: impl FnOnce(&mittens_query::QueryAst) -> R,
    ) -> Option<R> {
        use mittens_query::QuerySyntax;

        let site = std::panic::Location::caller();
        let started = crate::engine::update_cpu_profile::world_query_begin();
        let result = self.get_component_record(root).and_then(|_| {
            let ast = self.mmq_parser.borrow_mut().parse(selector).ok()?;
            Some(query(&*ast))
        });
        crate::engine::update_cpu_profile::world_query_site(site, started, selector);
        result
    }

    #[track_caller]
    fn run_query(&self, root: ComponentId, selector: &str) -> Vec<ComponentId> {
        use crate::engine::ecs::world_query_adapter::WorldQueryAdapter;
        use mittens_query::QueryEvaluator;

        let adapter = WorldQueryAdapter::new(self);
        let Some(matches) =
            self.with_query(root, selector, |ast| QueryEvaluator::evaluate(&adapter, root, ast))
        else {
            return Vec::new();
        };
        if self.additional_parents.is_empty() {
            return matches;
        }
        let mut seen = std::collections::HashSet::new();
        matches.into_iter().filter(|id| seen.insert(*id)).collect()
    }

    pub fn get_parent_as<T: 'static>(&self, c: ComponentId) -> Option<(ComponentId, &T)> {
        let parent = self.parent_of(c)?;
        let typed = self.get_component_by_id_as::<T>(parent)?;
        Some((parent, typed))
    }

    pub fn get_parent_as_mut<T: 'static>(
        &mut self,
        c: ComponentId,
    ) -> Option<(ComponentId, &mut T)> {
        let parent = self.parent_of(c)?;
        // Avoid borrowing self twice by doing the downcast via the node.
        let typed = self.get_component_by_id_as_mut::<T>(parent)?;
        Some((parent, typed))
    }

    // --- Graph mutation ---
    fn is_ancestor_of(&self, maybe_ancestor: ComponentId, mut node: ComponentId) -> bool {
        while let Some(p) = self.parent_of(node) {
            if p == maybe_ancestor {
                return true;
            }
            node = p;
        }
        false
    }

    /// Attach `child` under `parent`.
    ///
    /// This is a lower-level graph mutation API.
    ///
    /// It updates only the parent/child links in the world graph. It does not
    /// emit `ParentChanged`, does not refresh topology-dependent systems, and
    /// does not route through runtime helpers like routers/scroll ownership.
    ///
    /// Prefer `IntentValue::Attach` or `Universe::attach(...)` when attaching a
    /// subtree into an already-live parent and you expect normal runtime side
    /// effects.
    ///
    /// `add_child(...)` is appropriate for offline subtree assembly before init,
    /// tests, and internal structural building where the caller intentionally
    /// manages any needed follow-up work.
    ///
    /// Safety rules:
    /// - Both ids must exist.
    /// - Structural children are reparented; leaf Shading declarations share.
    /// - Cycles are rejected.
    pub fn add_child(
        &mut self,
        parent: ComponentId,
        child: ComponentId,
    ) -> Result<(), &'static str> {
        let parent_node = self
            .get_component_record(parent)
            .ok_or("parent does not exist")?;
        if self.get_component_record(child).is_none() {
            return Err("child does not exist");
        }
        if parent_node.has_additional_parents {
            return Err("shared Shading declarations must remain leaves");
        }
        if parent == child {
            return Err("cannot parent component to itself");
        }
        if self.is_ancestor_of(child, parent) {
            return Err("cycle detected");
        }
        let shared_declaration = self.is_material_declaration(child);
        if shared_declaration && self.parents_of(child).next().is_some() {
            if !self.children_of(child).is_empty() {
                return Err("only leaf Shading declarations support multiple parents");
            }
            if self.attachment_between(parent, child).is_some() {
                return Err("attachment already exists");
            }
        } else {
            self.detach_from_parent(child);
        }

        self.attachment_sequence = self
            .attachment_sequence
            .checked_add(1)
            .expect("attachment revision exhausted");
        let revision = self.attachment_sequence;
        if shared_declaration && self.get_component_record(child).unwrap().parent.is_some() {
            self.additional_parents
                .entry(child)
                .or_default()
                .push(AttachmentRef {
                    parent,
                    child,
                    revision,
                });
            self.get_component_record_mut(child)
                .unwrap()
                .has_additional_parents = true;
        } else {
            // Set child's parent.
            {
                let child_node = self
                    .get_component_record_mut(child)
                    .ok_or("child missing")?;
                child_node.parent = Some(parent);
                child_node.attachment_revision = revision;
            }
        }
        // Push into parent's children list.
        {
            let parent_node = self
                .get_component_record_mut(parent)
                .ok_or("parent missing")?;
            if !parent_node.children.contains(&child) {
                parent_node.children.push(child);
            }
        }

        if shared_declaration
            || self
                .get_component_by_id_as::<component::UnlitComponent>(child)
                .is_some()
        {
            self.shading_topology_changes.insert(parent);
        }
        if self.is_initialized(child) {
            self.shading_topology_changes.insert(child);
        }

        Ok(())
    }

    /// Change a component's parent.
    ///
    /// Equivalent to `detach_from_parent(child)` when `new_parent` is None.
    pub fn set_parent(
        &mut self,
        child: ComponentId,
        new_parent: Option<ComponentId>,
    ) -> Result<(), &'static str> {
        if self
            .get_component_record(child)
            .is_some_and(|node| node.has_additional_parents)
        {
            return Err(
                "set_parent is ambiguous for a shared declaration; use detach_child or detach_all_parents",
            );
        }
        match new_parent {
            None => {
                self.detach_from_parent(child);
                Ok(())
            }
            Some(parent) => {
                // Explicit structural movement never adds another attachment.
                if self.is_material_declaration(child) {
                    let parent_node = self
                        .get_component_record(parent)
                        .ok_or("parent does not exist")?;
                    if parent == child || self.is_ancestor_of(child, parent) {
                        return Err("cycle detected");
                    }
                    if parent_node.has_additional_parents {
                        return Err("shared Shading declarations must remain leaves");
                    }
                    self.detach_from_parent(child);
                }
                self.add_child(parent, child)
            }
        }
    }

    /// Detach `child` from its current parent.
    ///
    /// This does *not* delete anything.
    /// Ambiguous shared declarations are unchanged; use detach_child or
    /// detach_all_parents instead.
    pub fn detach_from_parent(&mut self, child: ComponentId) {
        let Some(old_parent) = self.parent_of(child) else {
            return;
        };
        self.detach_child(old_parent, child);
    }

    /// Remove exactly one edge, preserving the component and every other edge.
    pub fn detach_child(&mut self, parent: ComponentId, child: ComponentId) -> bool {
        if self.attachment_between(parent, child).is_none() {
            return false;
        }
        let node = self.get_component_record(child).unwrap();
        let inline = node.parent == Some(parent);
        let has_additional_parents = node.has_additional_parents;
        if inline {
            let replacement = if has_additional_parents {
                self.additional_parents
                    .get_mut(&child)
                    .and_then(|edges| edges.pop())
            } else {
                None
            };
            if let Some(node) = self.get_component_record_mut(child) {
                node.parent = replacement.map(|edge| edge.parent);
                if let Some(edge) = replacement {
                    node.attachment_revision = edge.revision;
                }
            }
        } else if let Some(edges) = self.additional_parents.get_mut(&child) {
            edges.retain(|edge| edge.parent != parent);
        }
        if has_additional_parents
            && self
                .additional_parents
                .get(&child)
                .is_some_and(Vec::is_empty)
        {
            self.additional_parents.remove(&child);
            self.get_component_record_mut(child)
                .unwrap()
                .has_additional_parents = false;
        }
        if let Some(node) = self.get_component_record_mut(parent) {
            node.children.retain(|&c| c != child);
        }
        if self.is_material_declaration(child)
            || self
                .get_component_by_id_as::<component::UnlitComponent>(child)
                .is_some()
        {
            self.shading_topology_changes.insert(parent);
        }
        if self.is_initialized(child) {
            self.shading_topology_changes.insert(child);
        }
        true
    }

    pub fn detach_all_parents(&mut self, child: ComponentId) {
        while let Some(parent) = self
            .get_component_record(child)
            .and_then(|node| node.parent)
        {
            self.detach_child(parent, child);
        }
    }

    /// Remove a component from the world.
    ///
    /// This is a *leaf-only* removal: it fails if the component still has children.
    /// Use `remove_component_subtree` when you want to delete a whole branch.
    pub fn remove_component_leaf(&mut self, c: ComponentId) -> Result<(), &'static str> {
        let guid = {
            let Some(node) = self.get_component_record(c) else {
                return Err("component does not exist");
            };
            if !node.children.is_empty() {
                return Err(
                    "component has children; use remove_component_subtree or detach children first",
                );
            }
            node.guid
        };
        let description = self.describe_for_removal(c);

        self.guid_index.remove(&guid);

        self.detach_all_parents(c);
        if let Some(node) = self.components.remove(c) {
            let type_id = std::any::Any::type_id(node.component.as_any());
            if let Some(ids) = self.ids_by_type.get_mut(&type_id) {
                ids.remove(&c);
            }
        }
        self.collidable_ids.remove(&c);
        self.drop_zone_ids.remove(&c);
        self.damage_ids.remove(&c);
        self.destroyable_ids.remove(&c);
        self.lod_ids.remove(&c);
        self.view_follow_ids.remove(&c);
        self.render_hidden_roots.remove(&c);
        self.room_hidden_roots.remove(&c);
        self.armature_ids.remove(&c);
        self.editor_ui_ids.remove(&c);
        self.transform_operator_ids.remove(&c);
        self.spring_collider_ids.remove(&c);
        note_contact_change(self.contact_changes.get_mut(), c);
        self.note_topology_change(c);
        self.query_revision = self.query_revision.wrapping_add(1);
        const REMOVED_MEMORY: usize = 512;
        if self.recently_removed.len() == REMOVED_MEMORY {
            self.recently_removed.pop_front();
        }
        self.recently_removed.push_back((c, description));
        bump_component_removals();
        Ok(())
    }

    /// Remove a component and all its descendants.
    pub fn remove_component_subtree(&mut self, root: ComponentId) -> Result<(), &'static str> {
        if self.get_component_record(root).is_none() {
            return Err("component does not exist");
        }

        let nodes = self.owned_subtree(root);
        // Unlink outgoing shared edges even when the source survives elsewhere.
        for c in nodes.into_iter().rev() {
            let children = self.children_of(c).to_vec();
            for child in children {
                self.detach_child(c, child);
            }
            self.remove_component_leaf(c)?;
        }

        Ok(())
    }

    /// Destruction owns structural descendants, but shared declaration leaves
    /// survive when an incoming attachment originates outside this subtree.
    pub(crate) fn owned_subtree(&self, root: ComponentId) -> Vec<ComponentId> {
        let mut stack = vec![root];
        let mut nodes = Vec::new();
        let mut seen = std::collections::HashSet::new();
        while let Some(node) = stack.pop() {
            if !seen.insert(node) {
                continue;
            }
            nodes.push(node);
            stack.extend(self.children_of(node).iter().copied());
        }
        nodes.retain(|&node| node == root || self.parents_of(node).all(|p| seen.contains(&p)));
        nodes
    }

    /// Initialize a component tree starting from the given root component.
    ///
    /// This recursively initializes the root component and all its descendants by calling
    /// `Component::init` on each component in the tree.
    pub fn init_component_tree(
        &mut self,
        root: ComponentId,
        emit: &mut dyn crate::engine::ecs::SignalEmitter,
    ) {
        use std::collections::HashSet;

        // Iterative traversal prevents stack overflows on large init expansions.
        let mut stack: Vec<ComponentId> = vec![root];
        let mut visited: HashSet<ComponentId> = HashSet::new();

        // Log only a small number of cycle detections to avoid spam.
        let mut cycle_logs_left: usize = 8;

        while let Some(node_id) = stack.pop() {
            if !visited.insert(node_id) {
                // A shared leaf (one Material on many renderables) is reached
                // once per parent; only an unshared revisit is a real cycle.
                let shared = self
                    .get_component_record(node_id)
                    .is_some_and(|node| node.has_additional_parents);
                if !shared && cycle_logs_left > 0 {
                    cycle_logs_left -= 1;
                    println!(
                        "[World::init_component_tree] cycle/revisit detected at component={:?}",
                        node_id
                    );
                }
                continue;
            }

            // Initialize the component (idempotent).
            if let Some(node) = self.get_component_record_mut(node_id) {
                if !node.initialized {
                    node.component.init(emit, node_id);
                    node.initialized = true;
                }
            }

            // Push children (reverse so first child is processed first in LIFO order).
            let children: Vec<ComponentId> = self.children_of(node_id).to_vec();
            for child in children.into_iter().rev() {
                stack.push(child);
            }
        }
    }
}
