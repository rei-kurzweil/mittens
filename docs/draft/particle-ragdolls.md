# Particle ragdolls for skinned meshes

**Draft proposal.** The solver, components and MMS syntax below are proposed.
The first milestone is to load a mapped humanoid GLB, drop it onto a floor,
lift the whole body by either wrist in VR, and release it.

## Why a particle graph?

[Spring bones](../spec/t_pipeline-spring_bones.md) already simulate endpoints
and turn their motion into joint rotations. Their ordered chains work well for
hair and accessories because the character supplies a moving anchor. A ragdoll
needs forces to travel in both directions. Pulling a wrist should move the
elbow, shoulder, torso and eventually the feet. The pelvis must be free to fall.

Use a graph of shared particles with mass-weighted constraints. When a forearm
stretches, move both wrist and elbow toward each other in proportion to their
inverse masses. Repeated passes distribute the correction through the body.
A hand held by a controller becomes a temporary anchor anywhere in the graph.

Keep the existing spring solver for accessories. Build two cooperating pieces.

- **ParticleConstraintSolver** integrates particles and solves constraints in
  world space. It takes indexed arrays and contact data, with no knowledge of
  glTF, humanoids or ECS components.
- **RagdollSystem** binds a rig, builds the graph, samples pose and grab targets,
  obtains world contacts and writes the resulting skeleton pose. Start with a
  humanoid preset. Explicit graphs for creatures or props can follow once the
  binding requirements are clear.

## Building the body

Use the [humanoid bone map](../../src/engine/ecs/system/humanoid_bone_map_system.rs)
to locate joints within one imported instance. Measure lengths and joint axes
from the rig's rest pose at its effective scale. Store the offset from each
simulated frame to its imported bone frame. Diagnose missing required joints,
ambiguous mappings and degenerate segments before taking control of the rig.

Place particles at the head, neck, shoulders, elbows, wrists, hips, knees and
ankles. Add torso, pelvis and foot reference points as needed. Each particle
stores current and previous position, inverse mass and collision radius.
Distribute total mass by body region so the torso outweighs a hand.

| Constraint | Purpose |
| --- | --- |
| Distance | Preserve limb lengths using rest distances. |
| Shape | Brace the chest and pelvis with diagonals or rigid clusters so each maintains a stable orientation. |
| Joint limits | Use a preferred bending plane and signed flexion range for elbows and knees. Limit shoulder and hip swing and spine bending. |
| Contact | Keep joint spheres and limb capsules outside static geometry. Apply friction to resist sliding. |
| Attachment | Pull a particle toward a moving target with configurable compliance. Preserve the initial grab offset. |
| Pose target | Optionally drive relative joint orientations toward an animated pose in a later active mode. |

A bend angle alone allows a knee to bend backward. Derive its hinge frame
from the parent body and calibrated rest axes. Pure axial twist needs a frame
or an extra reference point before the solver can physically constrain it.

## Simulation step

Start with extended position-based dynamics (XPBD). Compliance controls how
much a constraint yields under load. Use a fixed simulation step with bounded
catch-up work and interpolate tracked targets across substeps.

```text
for each fixed substep:
    sample attachments and predict positions from velocity and gravity
    gather nearby collision candidates for swept particle and limb bounds
    reset XPBD multipliers for the substep
    repeat for the iteration budget:
        solve shape, distance and joint limits
        solve attachments and optional pose targets
        refresh contacts against candidates and resolve penetration
    derive velocities from corrected positions and apply friction and damping
once per rendered frame:
    reconstruct and publish the final skeleton pose
```

Start with eight iterations as a tuning experiment. Retain multipliers across
iterations within a substep. For the first demo, use a plane so solver and
binding errors are easy to isolate. Then evaluate existing world queries for
static geometry, excluding the avatar's own proxies. A capsule contact must
distribute corrections to both endpoints. Test fast wrist motion for tunneling
and expand or refresh candidate bounds if corrections leave the original region.

## From particles to the skinned mesh

On activation, seed particles from the current pose and estimate velocity from
recent pose samples when available. Clear stale history on teleport or rebind.
On release, remove the attachment while retaining the simulated velocity.

In the [frame update](../../src/engine/ecs/system/system_world_update.rs),
sample the propagated primary pose after animation, avatar control, IK and hand
tracking. Apply the ragdoll before secondary motion so hair and clothing follow
the simulated body. Give each joint one final writer and reject overlapping
spring and ragdoll bindings.

1. Build pelvis and chest frames from non-collinear points. Translate the
   pelvis relative to its parent so a free body can move away from its start.
2. Aim each limb along its solved segment. Use the limb's bend plane to recover
   roll. Near full extension, preserve the last stable twist, initialized from
   the input pose, to prevent sudden flips.
3. Apply the calibrated bone offsets and convert world orientations to local
   rotations in parent-first order. Preserve imported local lengths and scale.
   Leave unmapped fingers and helper joints in their input local pose.
4. Batch changed roots and propagate their transforms before accessory chains
   run. The existing [skinning path](../spec/skinned-mesh-system.md) consumes
   the final joint world matrices. No renderer or shader changes are expected.

Measure the gap between simulated wrists and rendered wrists. Residual
constraint error can accumulate down a rotation-only chain and become visible
at a grab point.

## Illustrative MMS

```mms
GLTF.new("assets/avatar.glb") {
    Ragdoll {
        RagdollHumanoid.new()
            .mass(60.0)
            .damping(0.05)
            .self_collision(false)
            .pose_strength(0.0)
    }
}
```

Start with animated and passive modes plus temporary wrist attachments.
Later, partial ragdolls could pin boundary joints to animation, puppet mode
could follow several tracked targets, and active ragdolls could use compliant
pose targets. Balance, walking and getting up need separate controllers.
Defer self-collision, moving supports and two-way interaction with dynamic
objects until passive contact is stable.

## Milestones and validation

| Work | Rough engineering time |
| --- | --- |
| Particle integration and distance constraints | 1–2 days |
| Binding and pose reconstruction | 1–3 days |
| Floor and static world contacts | 2–4 days |
| Anatomical joint limits | 2–4 days |
| Automatic humanoid preset | 1–2 days |
| VR grabbing and release | 1–2 days |
| Stability, sleeping, transitions and tests | 3–7 days |

Budget roughly 3–5 days for a first drop test on one known rig with a plane
and simple constraints. The wrist-grab milestone adds automatic binding and
controller integration. The full passive system is roughly 2–4 weeks, with
rig variation and collision support the largest uncertainties. These estimates
exclude active control and assume existing world queries can be reused.

- **Solver tests.** Check mass-weighted corrections, pinned points, hinge
  direction and finite results for coincident points. Replay the same inputs
  at different render rates with a fixed simulation step.
- **Rig tests.** Verify rest-pose round trips on rigs with different bone axes
  and a transformed parent. Check straight elbows, pelvis translation, teleport
  resets and same-frame accessory motion.
- **VR acceptance.** Drop, settle, lift by each wrist, swing and release.
  Record maximum length error, wrist drift, floor penetration and time to
  settle. Confirm release preserves momentum and grabbing wakes a sleeping body.
- **XR2 profiling.** Start with an estimated 20–30 particles and 40–80
  constraints per humanoid. Precompute indices, reuse packed buffers and avoid
  per-step allocations. Measure contact queries, constraint iterations and
  pose propagation separately for one and several bodies before choosing
  timestep, iteration and sleep defaults.

## First slices: raider deaths

The first target is a death animation for the raiders in
`examples/radio-morning-simple.mms`, ahead of the wrist grab. A death needs
the drop first, then joint limits and a time cap much earlier than the
milestone order above.

1. **Drop on death** (implemented, untested). `ParticleConstraintSolver`
   (`src/engine/ecs/system/particle_constraint_solver.rs`) has XPBD
   distances, one shape-matched rigid cluster, bend, direction and
   minimum-distance limits, and a floor plane with friction.
   `RagdollSystem` (`ragdoll_system.rs`) binds the mapped humanoid of the
   AvatarControl it sits under: 17 particles, a rigid torso (hips, chest,
   neck, head, shoulder and hip joints) and two-segment limbs. Knees bend
   back only. Elbows fold forward and inward. Thighs swing back, inward and
   up only so far. Head, spine, hands and feet stay rigid for now. It runs
   after hand tracking and before secondary motion. AvatarControl splices
   the head under its head target, so the ragdoll moves the head target,
   which carries the body, and writes the hips relative to it.
   `downed.mms` `ragdoll_down` replaces `lie_down` when the raider option
   `ragdoll_deaths` is set. It shoves the body back or to the side, sets the
   floor at the ground under the head, and keeps the death-time velocity.
   Riders on the train or truck keep `lie_down`, because their floor moves.
2. **8 s cap and handoff** (implemented with 1). After `max_seconds` the
   pose freezes. The root moves under the pelvis at the body's lowest
   point, and the body's mean velocity goes to the root's `Velocity`. A body
   still falling keeps going under the character physics. A grounded one is
   stopped by the NPC's downed movement. `get_up` removes the component,
   which puts the bones back. It also restores the head target's local pose.
3. **Hit impulses.** Push from the pistol, plasma or rocket hit point and
   direction instead of the fixed back/side shove.
4. **Floppy head and spine.** Split the torso cluster at the chest and give
   the head a swing cone. Until then the head is rigid with the torso, but
   an angle past its limits at death (turned backward, bent back from a
   crawl) is eased within them (`ragdoll_system/head_limit.rs`).
5. **Static world contacts.** Replace the plane with world queries (stairs,
   platform edges, walls).
6. **Multiplayer** (script prototype, unbuilt). The host's DOWN
   event says it's a ragdoll and carries the launch velocity and shove, and
   the client's puppet runs its own. `network/ragdoll_sync.mms` then corrects
   it: 10 Hz samples of 96 bytes with the hips, both shoulders and the head,
   plus two of the eight elbows, hands, knees and feet in turn (held ones
   every time), so the whole body goes out every 0.4 s with no burst. The
   client has `Ragdoll.grab` pull parts more than 6 cm off toward their
   reported places; it writes no bones. Once the body rests and the client
   has answered that it settled there, nothing is sent until a hand or an
   impact moves it, or the client asks (its copy was moved, or it has heard
   nothing). One record
   channel, not a channel group or `bind_transform`: the points aren't a
   subtree, they must arrive together, and they are targets for the solver
   rather than poses to write. Players' ragdolls use the same channel through
   `network/peer_ragdoll.mms`. Still to do: a client's hands on
   the body, which need a grab request to the owner.
7. **Hand grabs** (implemented, untested). `ParticleConstraintSolver` has
   `Attachment`s: a particle pulled toward a world point each iteration,
   mass-weighted, so a wrist follows a hand within a step or two and the
   hips lag behind. `RagdollComponent` keeps the hands holding it
   (`grab(part, anchor)`, `release(anchor)`, `grab_count()`). Each frame
   RagdollSystem pulls each held part to its anchor's world position. A held
   body never freezes, a frozen one wakes (carried to where its root moved
   it, as an impact wakes it), and `max_seconds` count again from the last
   release. `downed.mms` `ragdoll_down` hangs grab handles on eleven bones
   of an NPC's body (hips, chest, head, elbows, hands, knees, feet). A
   handle is a `Grabbable` zone, so grabbing one carries it in the hand and
   the body part follows. One hand or two both work, and so do several
   players' hands. 15 s after the last hand lets go, the body is hidden
   until it gets up. Host only so far: the client sees the body move but
   can't grab it (6). While held, the body gets extra damping and a speed cap
   (`HELD_DAMPING`, `HELD_MAX_SPEED`; unbuilt). In a Python port of the
   solver, the bend and direction limits added a median of 21-27 J to a body
   held by a still hand (about 1 J with the limits off), which showed as
   parts jittering and flying off. There is no limb-to-limb collision. The
   limits themselves still add energy; these two only contain it.

A body freezes once no part has strayed 1.5 cm in 0.75 s
(`ragdoll_system/stillness.rs`, unbuilt), or after `max_seconds`; a hand, a
bullet or a blast wakes it.

Each frozen body costs nothing until respawn. Profile up to four bodies
falling at once on the Focus 3 under the `ragdoll` update phase.
