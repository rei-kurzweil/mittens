# Replicated transforms

Status: steps 1 to 3 of the [order](#order) are written; 2 and 3 have not been
compiled or run yet. One component replicates one transform, for objects that
exist on both machines. Spawning, removing and reparenting objects over the
network come later. How to use it: [sharing objects](../how_to/multiplayer.md#share-objects).

Code: `src/engine/replication/` (packets, ownership; no ECS or sockets) and
`ReplicationSystem` (grabs, physics, blending, events).

Today every shared object is wired by hand in MMS: `shared_grabbable.mms` for
props and weapons, `pickup_replication.mms` for trucks. Each has its own channel,
ownership rules, 20 Hz pump, and connect and disconnect functions the scene must
call.

## Components

```mms
let scope = ReplicationScope {
    garage
    T {
        name = "book"
        Replicated.id("readme_book") {}
        Grabbable {}
        R.cube() {}
    }
}
on(scope, "ReplicatedAdded", fn(event) { print("sharing " + event.id) })
```

- `Replicated` is a direct child of the transform it replicates, as
  `MotionBlend` and `MotionProbe` are. It wraps nothing, so code that looks for
  a transform's parent or direct children is unaffected. What hangs under the
  transform moves with it and isn't replicated itself.
- `ReplicationScope` wraps the shared part of the scene once, near the top. It
  needs no socket or port: packets travel on the `MultiplayerSession`'s
  connection, which already knows who is here and who sent what. A `Replicated`
  registers
  with its nearest scope ancestor, once, when it's added; without a scope it
  does nothing, so a prefab can carry one and still work in single player.
- Ids are written by the scene and must be the same on both machines. Component
  ids never go over the network. Two objects with one id is an error naming
  both; as there's one session, that holds across scopes too.

## Events on the scope

The scope is the one place to listen; its handlers also see objects made later
by prefabs the scene doesn't know the inside of.

| Event | When | Carries |
| --- | --- | --- |
| `ReplicatedAdded` | an object here registered | id, target |
| `ReplicatedRemoved` | an object here was removed or left the scope | id |
| `ReplicatedMatched` | an object is known to exist on the peer too | id, target, peer |
| `ReplicatedUnknown` | a peer announced an id that isn't here | id, peer |
| `ReplicatedOwnerChanged` | someone took it over | id, target, owner, previous owner, whether that's us |

- `ReplicatedAdded` is local: it says nothing about the other machine. That is
  what `ReplicatedMatched` is for.
- `ReplicatedUnknown` is normal for a moment while the other scene is still
  loading or a prefab is about to make the object, so the scope keeps the
  announcement and matches it when the id registers. Later this is where
  spawning hooks in: a handler, or the engine, builds the missing object.
- `ReplicatedOwnerChanged` also goes to the `Replicated` itself, for a prefab
  that cares only about its own object.
- A handler added after objects registered would miss them, so the scope also
  has a method listing its objects, `objects()`. Handlers added by the same
  script do see its objects: they register on the next network pass.
- Poses don't raise events: at 20 Hz per object that is what `MotionBlend` is
  for.

## Ownership

"Send when the transform changes" doesn't work alone: physics moves an object
on both machines, and applying a received pose is a change too.

- Each object has one owner. The host starts with all of them.
- Grabbing, driving, or a script's `claim()` takes an object over. The new owner
  keeps it after letting go, so its machine simulates the throw.
- Ownership has a revision. The host takes the first claim to reach it and
  refuses the rest, so every machine ends up agreeing. The loser's grab ends as
  `shared_grabbable` ends it.
- `set_claimable(false)` keeps others from taking an object: an occupied truck
  can't be claimed. A switch, because a callback would answer too late.
- When the owner leaves, the host takes their objects where they were.

## Sending

- One stream per scope with many objects in a packet, not a channel per object:
  a socket has at most 256 channels (`MAX_CHANNELS`), and each repeats its
  declaration. Typed channels hold fixed records of up to 32 fields, so this
  probably needs its own packet kind. Packets stay within 1,200 bytes.
- The string id is sent, repeated until acknowledged, when an object is matched.
  After that a small number stands for it. No string ids in pose packets.
- Only the owner sends, and only while the object moves. Once it settles, the
  final pose repeats until acknowledged, then nothing. A peer who joins gets every
  object's current pose and owner.
- A pose has translation, rotation, velocity, acceleration and spin (as
  `MotionProbe` measures), and what it's relative to: the world, a vehicle, or a
  hand. A held or riding object sent relative to the world shakes when its
  carrier moves.
- Scale isn't sent, unless something turns out to need it.

## Objects on something that moves

Proposed 2026-12-31, not built. First case: an STA rocket on another player's
thigh. In `ttc_line_1.mms` a peer flies with no rockets visible, because rounds
aren't shared at all: each machine has its own cabinets, and only the peer's
pose and an `avatar.flight` flag are sent.

With `Replicated` alone a worn round would show, but in world poses: sent 20
times a second for as long as the wearer moves, trailing the leg, and unknown to
the slot (`worn_slot`) on the peer.

- **Mounts.** A named frame that exists on every machine: an avatar's slots and
  hands, a truck's bed. Names say whose it is, as `player_2/left_thigh`. They
  get numbers the way object ids do.
- **Sending.** The owner's machine looks for the nearest mount above the object
  and sends its number with a pose relative to it, in metres. No script reports
  attaching or letting go; the tree already says it. A worn round doesn't move
  on its thigh, so it settles and sends nothing, however fast the wearer flies.
- **Following.** The object is hung under this machine's copy of the mount at
  that pose, with its blend off, so it moves exactly as the leg does. Hanging,
  not blending: avatars' bones are solved after blends run. A mount that isn't
  here yet (an avatar loading) is waited for.
- **Leaving.** A mount that goes away (an avatar swap, a player leaving) must
  first put what hangs on it back in the scene, or the object is deleted with
  it. `detach_avatar_equipment` does this for a swap. An object
  grabbed off a peer's copy must not return there when it's let go.
- **Events.** `ReplicatedMounted` with the mount, so the equipment script can set
  `worn_slot` and send `EquipmentAdded` / `EquipmentRemoved` on both machines.

This is also slice 4's "relative to hands and vehicles": a hand and a truck bed
are mounts. `shared_grabbable` with `shared_mounts` does the same by hand today,
with number ranges each scene has to hand out.

What rockets need besides:

- **Being used up.** A round loaded or shot on one machine stays on the other.
  An object needs a replicated "gone", sent like a final pose. Cabinets refill
  by timer under a new name (`_restock_1`, ...), counted separately on each
  machine, so a late joiner counts differently; the slot should keep one id and
  bring its object back.
- **Flames.** `avatar.flight` already arrives; the peer's copy can burn the
  rounds on that avatar's thighs. Hover or thrust isn't sent.
- **Cost.** Every shared object gets a `MotionProbe` once a peer joins. With
  cabinets of 10 to 20 rounds, make it only when an object is first held.
- **NPCs.** Raiders take rounds from the same shelves on the host. Their thighs
  need mounts too, or their rounds stay unshared with the silver models peers
  already show.

Wrist slots shrink what they hold and scale isn't sent, so they come later.

Order: mounts, with the garage's book on a thigh and in the truck bed; then a
round in the garage, with flames; then "gone" and refills, and the cabinets.

## Receiving

- Followers move through the same motion blending as `MotionBlend`. The first
  pose, one after a pause, and one with a new carrier snap.
- Local physics must not move a followed object: the engine stops its `Velocity`
  while following. `.physics("script")` opts out, leaving that to a handler of
  `ReplicatedOwnerChanged`.
- A follower's blend at rest compares poses each frame and writes nothing.

## The server is its own process

Everyone who plays is a client, including whoever hosts. The server has no
player, window or renderer; it can run on the host's PC or elsewhere, and others
join it over a LAN or Tailscale. Single player starts no server and opens no
socket.

Why: the simulation runs almost entirely on one thread, shared with rendering's
CPU work, and must fit 11.1 ms at 90 fps. The minimum CPU is an i5-10400 (6
cores, 12 threads): spare cores, little to spare on any one.

- The server simulates what no player owns (parked trucks, loose props), runs
  NPCs, and has the newest state of every object. A player's machine still
  simulates what they hold or drive.
- Every client sends only to the server. Each tick the server packs what changed
  into as few packets as it can for each client, leaving out what that client
  owns. It shares its newest state rather than forwarding packets, so late
  joiners need nothing special and rates can differ per client
  ([per-client rates](multiplayer-per-client-update-rates.md)).
- The server gives each object its number, and packets name the object, not the
  sender's address: today a channel's source is its address, so a forwarded
  sample would seem to be the server's own.
- Where this ticket says the host owns something, that is the server.

What it doesn't take off a client: drawing, posing and springs for every avatar
in view, which also grow with each player. A visible NPC was measured at about
0.55 ms per frame, of which at least 0.3 ms is that
([profile](npc-skinning-profile.md)). It doesn't help where the GPU is the limit.

### Starting it from the game

- "Host" starts this same program as a child process running the scene as the
  server, waits until it says it's listening, then joins 127.0.0.1.
- The child's stdin and stdout are pipes held by the game. A reader thread
  prints its lines in the same terminal with `[server]` in front. The game keeps
  its REPL; a line starting with `server` goes to the server's REPL instead of
  the game's. Only one of them reads the terminal.
- The server's output also goes to its own log file (`MITTENS_RUN_LOG` does this
  now), for reading with `tail -f`.
- When its stdin closes, a server started this way says goodbye and exits, so a
  crashed game leaves none behind. No process id file, which can go stale.
- Started by hand in a terminal, it is an ordinary program with its own REPL and
  runs until it is stopped.

What exists: with `window_visible(false)` and `XR.off()` the engine runs the
simulation without a renderer, at up to about 100 updates a second
(`windowing_no_window.rs`). Missing: a server role; scenes that don't create a
local player as the server; and a check that GLTF skeletons, collision shapes
and NPCs load without a renderer.

## Not the old MultiplayerSync

`MultiplayerSync` also replicated its parent transform, and was removed
(`72cd9592`) in favour of channels applied by scripts, because it tied
replication to disabling client physics. It had fixed owners and no smoothing.
This one must leave scripts able to claim, refuse claims, and react to the owner
changing.

## What moves over

- `shared_grabbable` for plain props.
- The motion and ownership half of `pickup_replication`.

Staying in scripts: ammo, restocks, damage, engine state, hydraulics, seats,
avatars and ragdolls. They can follow `ReplicatedOwnerChanged` instead of
keeping their own ownership.

## Order

1. The garage with two players (`multiplayer_player.mms`,
   `seat_adjustment.mms`). Works.
2. Scope, `Replicated`, registration, ids, events. Written, unbuilt.
3. Ownership and poses in the world, with blending, on the garage's book.
   Written, unbuilt.
4. Poses relative to hands and vehicles, then trucks, then retire what's
   replaced.
5. More than two players: avatars, voice and the older grab scripts.
6. The dedicated server and starting it from the game. First check that a shared
   scene runs without a renderer, and measure what it takes off a client.
7. Later, separately: spawning, removing and reparenting.

Until step 6 the host's game does the server's work. Two rules keep that move
from changing scenes: clients send only to the host, and nothing in steps 2 to 4
assumes two players or that the host is one of them.

## Open questions

- Bumping into something you don't own, such as kicking a ball. First version:
  nothing until it's grabbed. Claiming on contact feels better, but two people
  pushing one box would keep swapping it.
- Moving players over: `peer_players` handles one other player, and the grab and
  truck scripts take the other side to be `3 - rank`. Voice too: through the
  server, or straight between players?
- Can a client leave out NPC and unowned-prop simulation without each prefab
  checking for it?

## Checks

- Two worlds in one test: registering, matching when the ids arrive before or
  after the object, duplicate ids, removal, and a late join.
- Both grab at once; the owner leaves while holding; old packets after a change
  of owner; a lost final pose.
- A settled object sends nothing; a single-player scene opens no socket and does
  no per-frame work.
- `Profile` marks around the scope's send and receive.
