# Remote avatars: legs through platforms while crouching

Date: 2026-12-09
Status: fix committed, unbuilt and untested with two players.

## Problem

In Radio Morning over Tailscale, each player saw the other's legs stick
through platforms when that player crouched. On their own machine the
player looked fine.

Crouching doesn't travel over the network. Each machine solves both rigs
from the root, head and hand poses it receives (`peer_players.mms`). The
other player's copy is a read-only avatar with no XR input. Its collision
capsule followed the body down as the head dropped. The floor search under
the feet starts at the capsule's bottom, which ended up below the platform,
so it found nothing (`NoSupport`). The legs stopped solving and hung there.
This was a known issue in
[body-solver-horizontal-mode.md](body-solver-horizontal-mode.md).

## Fix

`capsule_height_source` in `avatar_control_system/capsule.rs`: a read-only
avatar without an XR input samples its capsule's height from its movement
target. That is the replicated root at the feet, the same way an XR capsule
follows its locomotion root. Local sliding rigs and XR rigs are unchanged.
The same path covers scripted NPCs without physics (raiders on the train,
puppets). The unit test
`read_only_rig_without_xr_takes_capsule_height_from_its_movement_target`
checks only the routing, not a crouch.

## Two-player test

Both players pull, rebuild and run Radio Morning. One hosts with no
`MITTENS_MULTIPLAYER_ROLE`; the other joins as client (see
[multiplayer how-to](../how_to/multiplayer.md)). For each check, one
player does it and the other watches, then swap. Record the result next to
each one.

- [ ] Standing on the centre platform: feet on the floor on both screens.
- [ ] Crouching slowly to full depth and back up on the centre (y 0): the
  watcher sees bent knees, feet on the floor, nothing below it.
- [ ] The same on a raised platform (the west block, y 2, or the roofs block,
  y 1). That is where it failed.
- [ ] Crouching low enough for hands and knees: knees on the platform, not
  through it.
- [ ] Walking while crouched, and crossing from the centre onto a truss.
- [ ] Desktop crouch (`MITTENS_VIEW=desktop`) watched from XR, and XR
  crouch watched from desktop.
- [ ] Jumping or flying with leg rockets, then landing: the remote lands on
  the platform and its feet stop at it.
- [ ] Inside the station (platform, stairs): crouch on a stair.
- [ ] Raiders riding the train: feet on the car floor, not through it.

## If it still fails

- Run with `MITTENS_PROFILE=1` or the AVC logs and note whether the remote's
  capsule line (`[AVC][capsule][inferred]`) appears for `remote_avatar`.
- Note the avatars both players use (Mitten, Lumae, Miku): Miku has its own
  sole offsets.
- Note how far below the floor the feet go, and whether it depends on crouch
  depth or on the platform's height.
- Check whether the remote's root is at the floor at all: blend_root
  smoothing can lag a fast drop.
