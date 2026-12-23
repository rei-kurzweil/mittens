// Notes for examples/transform-fan-out.mms: what a transform write sets off.
// Card text only: this module registers no components. From a read of the
// code, 2026-12-23 (docs/task/transform-fan-out-map.md); paths are under
// src/engine/ecs/, update lines in system/system_world_update.rs.
// Each note: title, status, summary (on the card), detail, cost, source;
// planned = true draws a gold card (a proposed next step).
export fn transform_fan_out_notes() -> any {
    return {
        // 01: a write, and what runs at once.
        writers_intents = {
            title = "Intents"
            status = "WRITE / signals"
            summary = "UpdateTransform, SetTransformTrs, PatchTransformTrs, RegisterTransform."
            detail = "RxMutationExecutor applies them. UpdateTransform, SetTransformTrs, PatchTransformTrs and RemoveTransform go through SystemWorld::update_transform: a node with a Transition child starts a transition instead; otherwise apply_transform_immediate writes and calls transform_changed. RegisterTransform and UpdateTransformWorld call it directly. Attach, SetPosition and LookAt expand into these."
            cost = "One full transform_changed per intent, at the next command flush (many flushes a frame)."
            source = "signals/mutation_executor.rs\nsystem/system_world.rs: update_transform, apply_transform_immediate"
        }
        writers_systems = {
            title = "Systems"
            status = "WRITE / direct + batch"
            summary = "Contacts, carry, velocity, IK, springs, ragdoll, gizmos."
            detail = "These write the TransformComponent themselves and hand the roots to transform_changed_batch, which skips a root whose ancestor in the batch already covers it. Physics substeps run under transform_deferral: matrices only, then one full replay per moved root after the last step."
            cost = "One transform_changed per root not covered by an ancestor in the same batch."
            source = "system/system_world_transform.rs: transform_changed_batch\nsystem/transform_deferral.rs"
        }
        writers_scripts = {
            title = "Scripts"
            status = "WRITE / after the tick"
            summary = "MMS callbacks run after SystemWorld::tick; their writes are intents."
            detail = "FrameTick, Zone*, Ray*, Room* and other callbacks are queued during the tick and run after it (universe.rs). Their intents flush at the end of the frame: visuals update this frame, but contacts, the raycast index, zones, LOD and rooms see the move next frame."
            cost = "As intents, plus a frame of lag for physics and queries."
            source = "universe.rs: service_runtime_spec_callbacks, then process_commands"
        }
        transitions = {
            title = "Transitions"
            status = "WRITE / sampled"
            summary = "A Transition child turns a write into an eased one."
            detail = "update_transform starts a transition instead of writing; tick_transition_runtime samples every running one and applies it with apply_transform_immediate. It runs six times a frame, between phases."
            cost = "One full transform_changed per running transition per sampling point."
            source = "system/system_world.rs: tick_transition_runtime"
        }
        transform_changed = {
            title = "transform_changed"
            status = "AT ONCE / per write"
            summary = "The ancestor chain, then the subtree, lights and dependents."
            detail = "TransformSystem::transform_changed rewrites world matrices down the ancestor chain to the written node, then propagate_subtree over everything below. Operator nodes (sample, hinge, fit, inverse local, fork) take their own branches; transform-parent followers propagate from their target."
            cost = "Chain depth plus the whole subtree below the write, every write."
            source = "system/transform_system.rs: transform_changed, propagate_subtree"
        }
        propagate = {
            title = "propagate_subtree"
            status = "AT ONCE / every node below"
            summary = "Walks the compact transform tree under the write."
            detail = "The tree holds only transforms, operators, renderables and cameras, in walk order, so a node's subtree is one range. For each node: effective local, world matrix, camera and renderable updates, operator evaluation (panel 02). MITTENS_TRANSFORM_WALK=1 walks the world instead."
            cost = "Per node: a few typed lookups and a matrix multiply. The tree's upkeep shows in tree_rebuilds / tree_patches."
            source = "system/transform_tree.rs\nsystem/transform_system.rs: visit_child"
        }
        lights_dependents = {
            title = "Lights and dependents"
            status = "AT ONCE / indexed"
            summary = "Lights below the write; followers and inverse-local nodes."
            detail = "LightSystem updates only registered lights below the written node (an ancestor index, no subtree walk). Transform-parent followers of anything moved, and inverse-local operators depending on it, are propagated again with their own subtrees."
            cost = "Lights x depth; each dependent costs its own subtree."
            source = "system/light_system.rs: transform_changed\nsystem/transform_system.rs: update_transform_parent_dependents"
        }
        skin_bvh = {
            title = "Skinning and raycast index"
            status = "AT ONCE / mark only"
            summary = "Marks rigs dirty; queues raycast targets for refit."
            detail = "SkinnedMeshSystem flags rigs whose joints are below the write (palettes are computed later). The raycast index queues the targets a move changes: cached per moved node, skipping targets that ride their own RaycastContext."
            cost = "An index lookup for skinning; the cached target list for the raycast index."
            source = "system/skinned_mesh_system.rs: transform_subtree_changed\nsystem/bvh_system.rs: queue_moved_targets"
        }

        // 02: every node in propagation.
        matrix_world = {
            title = "World matrix"
            status = "PER NODE / write"
            summary = "Effective local x parent world, stored on the node."
            detail = "Layout placement adjusts the local first. The world matrix is cached on every transform, so a root move rewrites every transform below it."
            cost = "One matrix multiply and a mutable component access per node."
            source = "system/transform_system.rs: visit_child, effective_local_model"
        }
        contact_feed = {
            title = "Contact feed"
            status = "PER NODE / side effect"
            summary = "The mutable access notes every written node for collision."
            detail = "get_component_by_id_as_mut on a TransformComponent adds the id to every collision contact feed (static contacts and projectiles). The collidable index drains its feed in sync and follows the zones framed by those nodes."
            cost = "A set insert per propagated node per feed, then a lookup in sync. Grows with bones, not moved roots."
            source = "ecs/mod.rs: note_contact_change\nsystem/collidable_bvh.rs: sync"
        }
        visual_model = {
            title = "Renderable model"
            status = "PER NODE / visuals"
            summary = "A renderable's world matrix goes to VisualWorld."
            detail = "update_model stores the instance's model and sets one dirty flag. Render prep then rebuilds the instance buffers whole: opaque, outline, background, cutout and overlay."
            cost = "Cheap per node; one moved renderable makes the whole buffer rebuild that frame."
            source = "graphics/visual_world/instance_updates.rs: update_model\ngraphics/vulkano_frame_commands.rs"
        }
        camera_push = {
            title = "Window camera"
            status = "PER NODE / active camera"
            summary = "The active window camera is re-posed and published."
            detail = "A Camera2D or Camera3D under a moved transform updates from its parent. Only the active window camera is pushed; XR eyes are read later (publish_eye_cameras, twice a frame)."
            cost = "Only when the active camera is below the write."
            source = "system/camera_system.rs: update_camera_3d_from_parent_transform"
        }
        operators = {
            title = "Transform operators"
            status = "PER NODE / special"
            summary = "Fit, hinge, sample, inverse local, fork, camera anchors."
            detail = "Special nodes are evaluated where the walk pops them, so an operator can read siblings visited before it. Inverse-local operators register the dependency that later writes re-propagate."
            cost = "Per operator node; usually few."
            source = "system/transform_operator.rs: evaluate_operator"
        }
        deferral = {
            title = "Matrices only"
            status = "MODE / physics substeps"
            summary = "During substeps only matrices move; the rest replays once."
            detail = "transform_deferral turns off cameras, renderables, lights, skinning and the raycast index during velocity substeps (and IK with MITTENS_DEFER_IK_VISUALS=1), records the moved roots, and replays each once in full after the last step. Operators and dependents still run."
            cost = "Saves the visual work per substep; the matrix work still runs every substep."
            source = "system/transform_deferral.rs"
        }
        compact_tree = {
            title = "Compact tree upkeep"
            status = "INDEX / per topology change"
            summary = "Patched per changed root; rebuilt after big changes."
            detail = "World notes topology changes; the tree patches only the segments above them, at most PATCH_BUDGET components a frame, and rebuilds at most once a frame. While it can't serve a node, the world walk does."
            cost = "Shown live as tree_rebuilds, tree_patches and tree_nodes per frame."
            source = "system/transform_tree.rs"
        }
        no_signal = {
            title = "No transform event"
            status = "MISSING / by design so far"
            summary = "Nothing can listen for a transform change."
            detail = "There is no TransformChanged signal. Scripts see motion only by polling in FrameTick or through derived events: ZoneEntered, RoomChanged, Ray hits, ProjectileHit, ZoneContact. ParentChanged is topology only."
            cost = "None at runtime; consumers that need motion poll every frame instead."
            source = "signals/signal.rs: SignalKind"
        }

        // 03: read later in the frame.
        contacts_pull = {
            title = "Static contacts"
            status = "READ / several passes"
            summary = "Collidable index syncs from the feed; movers re-read."
            detail = "StaticContactSystem runs at line 266, every physics substep and at 387. CollidableBvh::sync drains the contact feed and follows posed frames; movers' shapes are read fresh every pass. Corrections go back through transform_changed_batch. Leg IK and secondary motion sync it again for support queries."
            cost = "Per feed entry; per mover per pass."
            source = "system/static_contact_system.rs: tick_contacts\nsystem/collidable_bvh.rs: sync"
        }
        carry_pull = {
            title = "Carry decks"
            status = "READ / every substep"
            summary = "Every deck's frame compared with the last step's."
            detail = "step_carries reads each carry deck's world matrix every fixed step, moves riders with the change and returns them to transform_changed_batch."
            cost = "Decks plus riders, every substep."
            source = "system/attachment_carry.rs: step_carries"
        }
        bvh_flush = {
            title = "Raycast index flush"
            status = "READ / twice a frame"
            summary = "Queued targets refitted at 257 and 406."
            detail = "flush_pending recomputes queued targets' bounds and refits the index; zones framed by a frame_source refit every flush. RaycastContexts keep their targets local, so a moving vehicle refits none. Pointer rays at 410 use the index as of 406."
            cost = "Per queued target. Three moving Line 1 cars: 374 targets, about 0.2 ms."
            source = "system/bvh_system.rs: flush_pending\nsystem/raycast_context.rs"
        }
        skin_palettes = {
            title = "Skin palettes"
            status = "READ / dirty rigs"
            summary = "Joint matrices of rigs marked dirty, at 250 and 665."
            detail = "skinned_mesh.tick computes palettes only for bindings the push side marked."
            cost = "Shown live as skins_updated and joints_updated."
            source = "system/skinned_mesh_system.rs: tick"
        }
        zone_observation = {
            title = "Zone observation"
            status = "READ / full rescan"
            summary = "Every sensor x every mover, every frame, no index."
            detail = "Resolves each event zone's geometry, AABB-tests every sensor against every non-static mover, then the narrow phase; emits ZoneEntered / ZoneExited."
            cost = "O(sensors x movers) a frame, moved or not. Shown live as zone_sensors, zone_movers, zone_pairs."
            source = "system/zone_observation_system.rs: tick"
        }
        lod_rooms = {
            title = "LOD and rooms"
            status = "READ / against the viewer"
            summary = "Every LOD and every room region, every frame."
            detail = "lod.tick compares the viewer with every LOD's world position. rooms.tick classifies the viewer against every room's region zones (resolution cached by query revision)."
            cost = "O(LODs) and O(rooms x regions) a frame, with no spatial index."
            source = "system/lod_system.rs\nsystem/room_system.rs"
        }
        effects_pull = {
            title = "Particles, mirrors, audio"
            status = "READ / every owner"
            summary = "Emitters, trails, mirrors and spatial audio poll their owners."
            detail = "Particles and tube trails read each owner's world model; mirrors rebuild capture requests from each mirror's transform; audio reads every spatial output against the listener (only changed gains are sent)."
            cost = "O(owners) each, every frame."
            source = "system/particle_system.rs, tube_trail_system.rs, mirror_system.rs, audio_system.rs"
        }
        view_follow = {
            title = "View follow"
            status = "READ + WRITE / every frame"
            summary = "Each follower reads its source and sends UpdateTransform."
            detail = "view_follow.tick sends an UpdateTransform for every follower every frame, so each pays a full transform_changed even when nothing moved."
            cost = "A full fan-out per follower per frame."
            source = "system/view_follow_system.rs: tick"
        }

        // 04: hotspots (proposed next steps).
        hot_contact_feed = {
            title = "Feed roots, not nodes"
            status = "PROPOSED / contacts"
            summary = "Note moved roots in the contact feed, not every node below."
            detail = "Propagation's mutable accesses put every written node in each feed. Writing world matrices through an accessor that doesn't note contacts, and noting the moved root once, lets sync walk the colliders under it from its own index."
            cost = "Saves a set insert per bone per feed per frame, and the overflow risk."
            source = "ecs/mod.rs: get_component_by_id_as_mut\nsystem/transform_system.rs: visit_child"
            planned = true
        }
        hot_instance_buffer = {
            title = "Partial instance uploads"
            status = "PROPOSED / renderer"
            summary = "Upload moved instances' rows, not the whole buffers."
            detail = "update_model sets one dirty flag for everything. Tracking dirty ranges (or keeping moving objects' instances in their own small buffer) lets a moving train upload its own rows."
            cost = "Saves rebuilding every instance buffer whenever anything moves."
            source = "graphics/visual_world/instance_updates.rs\ngraphics/vulkano_frame_commands.rs"
            planned = true
        }
        hot_view_follow = {
            title = "Follow only on change"
            status = "PROPOSED / view follow"
            summary = "Skip the UpdateTransform when the source didn't move."
            detail = "Compare the follower's target pose with the last one sent and write only when it differs."
            cost = "Saves a full fan-out per still follower per frame."
            source = "system/view_follow_system.rs"
            planned = true
        }
        hot_rescan = {
            title = "Index the rescanners"
            status = "PROPOSED / zones, LOD, rooms"
            summary = "Zone observation, LOD and rooms rescan everything every frame."
            detail = "Zone observation could reuse the collidable index's broad phase for sensor-mover pairs; LOD and rooms could test only near the viewer (the room graph already knows neighbours)."
            cost = "Turns O(sensors x movers), O(LODs) and O(regions) into work near what moved."
            source = "system/zone_observation_system.rs, lod_system.rs, room_system.rs"
            planned = true
        }
        hot_scripts_late = {
            title = "Scripts a frame late"
            status = "KNOWN / ordering"
            summary = "Script writes reach physics and queries next frame."
            detail = "Callbacks run after the tick. Moving script callbacks earlier, or flushing contacts and the raycast index after them, would make a script's move visible to queries the same frame."
            cost = "A frame of lag on everything scripts move (the Line 1 train)."
            source = "universe.rs"
            planned = true
        }
        hot_velocity_twice = {
            title = "Velocity writes twice"
            status = "KNOWN / velocity"
            summary = "A direct write, then an UpdateTransform with the same values."
            detail = "The intent goes through update_transform's transition check and a matrices-only change at the substep flush, on top of the direct write."
            cost = "A second transform_changed per moving body per substep."
            source = "system/velocity_system.rs"
            planned = true
        }
        hot_bvh_twice = {
            title = "Two index flushes"
            status = "KNOWN / raycast index"
            summary = "Writes after 406 reach pointer rays next frame."
            detail = "IK, ragdoll, secondary motion, layout, view follow and scripts write after the second flush. Flushing lazily before the first ray of a frame would always be current."
            cost = "A frame of lag on pointer hits for those writers."
            source = "system/system_world_update.rs: bvh.tick at 257 and 406"
            planned = true
        }
        hot_tick_noop = {
            title = "transform.tick does nothing"
            status = "KNOWN / clean-up"
            summary = "Called twice a frame; comments say it propagates."
            detail = "TransformSystem::tick is a no-op: propagation happens on every write. The calls and their comments mislead readers of the frame order."
            cost = "None at runtime."
            source = "system/transform_system.rs: tick"
            planned = true
        }
    }
}
