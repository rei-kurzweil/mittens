# Multiplayer full-body tracking

Date: 2026-12-07
Status: tracker; nothing implemented. Webcam legs work locally
([MediaPipe slices](mediapipe-body-tracking-first-slice.md)) but are not
replicated: peers send root, head, hands and blinks, and each machine solves
the rest of a remote body with its own IK, so the other player sees your legs
from their walking IK.

Related: [channel groups and hand detail](udp-channel-groups-and-hand-detail.md),
[typed channels](typed-udp-channels-and-mms-bindings.md),
[wire spec](../spec/typed-udp-channel-wire.md),
[multiplayer roadmap](multiplayer-roadmap.md).

## Design direction

Send the sender's **solved bones** as one **channel group** per player, members
identified by **canonical humanoid slot indices**, bound on the receiver
through its own avatar's `HumanoidBoneMap`.

- Slot indices: an explicit, append-only wire table over `HumanoidSlot::ALL`
  (56 slots), never Rust discriminants. The group declaration lists its slots
  once (one byte each); samples carry a member mask plus values.
- Values: rotation per slot relative to the rig's rest pose, plus the hips'
  translation relative to the avatar root. Rest-relative rotations let
  different avatar models share a stream.
- Solved bones, not raw tracker input: the remote copy matches what the sender
  sees, the receiver needs no camera code, and any full-body source (webcam,
  trackers, finger detail) uses the same group.
- Webcam legs: Hips plus Left/Right UpperLeg, LowerLeg, Foot, Toes (9 slots),
  about 170 bytes per sample unquantized, one datagram, sent only while the
  legs are tracked.

## Tracker

| # | Item | Needed for | Status |
| --- | --- | --- | --- |
| 1 | Channel groups: one declaration, one datagram per sample, member mask, native sampling and writes, no per-member MMS work | FBT works | Proposed in the hand-detail ticket; not started |
| 2 | Humanoid-slot binding: bind a group to slots of an avatar via its bone map; rebind on map generation change | FBT works | Not started |
| 3 | Receiver bone ownership: a fresh group owns its slots; local lower-body IK (and other leg writers) yields; 0.25 s fade back on stale/unbind, like local webcam legs | FBT works | Not started |
| 4 | Smoothing between samples: replaced by [motion blending](multiplayer-motion-blending.md) (velocity blending toward each correction, no render delay or timestamps) | FBT looks right; also smooths existing head/hands | Not started |
| 5 | Rest-relative rotation encoding (build on joint-basis retargeting) | Different avatar models | Not started |
| 6 | Quantized rotations (smallest-three) | Bandwidth; optional on LAN | Roadmap item 6; not started |
| 7 | MMS API (`socket.publish_group(...).bind_slots(avatar, "legs")`, `subscribe_group`) and wiring into the multiplayer player factory | Scenes use it | Not started |
| 8 | Sender gating: publish leg slots only while `MediaPipeTracking.legs(true)` is tracking; send a release on loss | Clean fallback | Not started |

Not needed for FBT (other roadmap items): reliable ordered channel,
replicated spawn/despawn and late join, sessions beyond two peers,
per-client update rates, voice, security/NAT.

## Slices

1. Items 1–3 and 8 with a fixed same-model encoding: two Universes on
   loopback, webcam legs (synthetic sidecar) on one, matching legs on the other,
   receiver walking IK suppressed while fresh and restored after loss.
2. Item 7 in the twilight/multiplayer-basic player factory; two-machine test.
3. Item 4 (benefits all remote poses), then 5 and 6.

Performance: no per-member MMS calls or per-frame allocation; bounded receive
work; binding resolution once per map generation; measure the multiplayer
network phase before and after.
