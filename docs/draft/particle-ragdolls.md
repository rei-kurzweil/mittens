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
