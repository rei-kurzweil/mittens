# Contact deformation sources

Date: 2026-12-10
Status: proposed. Epic: [tactile deformation](epic/tactile-deformation.md).
It feeds the [cache stage](contact-deformation-cache-stage.md).

## Outcome

Contacts (spheres, capsules and planes, each with a depth) are produced for
soft renderables from:

1. hands and controllers touching them, including other players' hands;
2. surfaces they press against, such as the seat under Mitten, the floor, or
   a wall leaned on;
3. desktop click and drag on a soft surface;
4. other soft things, such as a plush on a pillow or an avatar on a bed.

Pressing into a soft region lets the body come closer to the surface, by up
to that region's squish depth. Hair can be grabbed.

## Soft proxies

Nothing about a renderable's vertices is queried on the CPU. Each soft
region has a few **proxy shapes** placed on its bones:

- for an avatar, about 10 capsules (each thigh, the hips and buttocks, each
  upper arm, each calf, the chest);
- for a pillow or plush, one or two boxes or capsules.

A proxy has a **rigid core** and a **soft shell** of that region's depth. A
contact source that overlaps the shell but not the core makes a contact with
`depth = overlap`.

Proxies come from the softness table: one capsule per listed joint, sized
from the bind-pose vertices of that joint. They can be overridden in MMS.

## 1. Hands and controllers

- Each hand gets touch spheres: the palm and five fingertips with tracked
  hands, the grip sphere with controllers, and the desktop hand.
- Each touch sphere is tested against nearby soft proxies, using the zone
  broadphase and not a full scan. At 30 Hz this is a handful of
  sphere–capsule tests.
- Remote players' hands come from their replicated poses
  (`peer_players.mms`). Each machine computes contacts itself and **nothing
  extra is replicated**: both see the same squish from the same poses.
- **Grab to stretch.** Gripping while touching a soft region pins a contact
  at the grab point, and moving the hand away gives a negative depth along
  the pull. The stretch limit and softness cap it, and it springs back on
  release. Grabbing an avatar's soft region doesn't move the avatar. In
  multiplayer, the grab becomes a replicated event
  ([multiplayer shared grabbing](multiplayer-shared-grabbing.md)) so the
  other side sees the pull without guessing.

## 2. Surfaces: sitting, leaning, lying

- Avatar proxies are tested against static colliders and zones near them
  (`static_contact_system`, `collision_geometry`). Each overlap of the soft
  shell gives a plane contact (the surface's point and normal) on that
  region.
- **Sitting:** seat colliders under the hips give plane contacts on the
  buttocks and thigh proxies. The shorts and the skin flatten together (see
  the masks ticket).
- **The physics allowance**, the "moves slightly closer" part, comes last
  because it changes collision response:
  - seats (`seat_rider_walking`, vehicle seats) lower the sitting height by
    the shell's eased depth;
  - IK foot and knee support targets may sink into a soft surface (a bed or a
    pillow) by the surface's depth, not the avatar's;
  - the locomotion capsule doesn't change. Its radius stays the rigid
    clearance, so walking and collisions behave as today.
- Soft furniture works the same way the other way round. An avatar proxy or a
  rigid body (a plush, a dropped item) pressing the mattress's or pillow's
  proxy gives contacts on the furniture.

## 3. Desktop click and drag

A pointer press that hits a soft renderable (raycasts see the undeformed mesh,
which is fine at these depths) makes a contact at the hit point:

- dragging into the surface (scroll wheel or a modifier) presses it;
- dragging away stretches it;
- releasing springs it back.

It goes through the existing pointer grab events. Hits that already grab an
object (a pickup, a grabbable) keep doing so. Soft drag is the fallback.

## 4. Soft on soft

A plush resting on a pillow is two soft proxies overlapping. The overlap is
shared between them by their depths: each gets a contact whose depth is its
share. Self-contact, such as thighs pressing together, is out of scope for
the first slices (epic question).

## Hair

Hair isn't dented. It's secondary motion. Grabbing hair:

- finds the nearest `J_Sec_Hair*` chain joint within reach of the hand;
- pins that joint to the hand, as the rope's pinned end does
  ([rope pinned ends](secondary-motion-rope-pinned-ends.md)). The chain above
  follows and the chain below swings;
- it releases on ungrip or past a pull limit, and the hair slips out. It
  never drags the avatar's head.

In multiplayer, a hair grab is a replicated grab event naming the avatar,
the chain and the joint. Both machines pin the same joint to the grabbing
hand's replicated pose. Needs [the secondary motion split](secondary-motion-system-split.md).

## Performance

- Gathering runs at 30 Hz, round-robin per avatar like the raiders, and only
  for soft renderables that have something within reach. Event-driven where
  possible: a grab starts a contact without polling.
- Profile marks: `deform.sources.hands`, `deform.sources.surfaces`,
  `deform.sources.drag`.

## Validation

- Headless: a touch sphere overlapping a thigh proxy gives a contact with the
  overlap depth; a seat plane under the hips gives plane contacts. Without
  soft renderables, the gather costs nothing. A hair grab pins and releases.
- Two-player, in the style of
  [remote avatar crouch support](remote-avatar-crouch-support.md):
  - touch the other avatar's upper arm and both machines show the same dent;
  - sit, and the watcher sees the shorts flatten;
  - grab hair and the watcher sees it pulled.
