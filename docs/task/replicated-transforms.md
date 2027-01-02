# Replicated transforms

Status: steps 1 to 3 of the [order](#order) are written; 2 and 3 have not been
compiled or run yet. One component replicates one transform, for objects that
exist on both machines. Spawning, removing and reparenting objects over the
network come later. Animations: [their own ticket](replicated-animations.md). How to use it: [sharing objects](../how_to/multiplayer.md#share-objects).

Code: `src/engine/replication/` (packets, ownership; no ECS or sockets) and
`ReplicationSystem` (grabs, physics, blending, events).

Most shared objects are still wired by hand in MMS, like the props and weapons
on `shared_grabbable.mms`. Each has its own channel,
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

## Attached objects: events, not poses

Attached and detached are written for vehicles, unbuilt (2027-01-02), and share
the garage's book on a truck's seat or bed. They aren't a message of their own: a
pose can be relative to a place, so owners, repeats and late joiners work as for
any pose, and one that stays where it is sends nothing. Code:
`replication_places.rs`. Still to do: players (legs, hands), gone, refills, flames;
and something on a vehicle that is destroyed goes with it.

First case: an STA rocket on another player's
thigh. In `ttc_line_1.mms` a peer flies with no rockets visible, because rounds
aren't shared at all: each machine has its own cabinets, and only the peer's
pose and an `avatar.flight` flag are sent.

A round never needs its position streamed. It only changes hands, so three
things are sent, each once, repeated until acknowledged:

| Sent | When | Carries |
| --- | --- | --- |
| attached | it's put on or in something: a thigh, a hand, a truck bed | what to, and where on it |
| detached | it's let go in the open | where in the world |
| gone | it's loaded, shot or removed | nothing |

The other machine hangs its copy on its own copy of the same thing, so it moves
exactly as the leg does and costs nothing until the next event. Rounds have no
physics: let go, they stay where they are, so a detached round doesn't stream
either. Things that do move by themselves keep streaming (`Replicated` as now).

**What to** can't be a component id: those are handed out by each machine in the
order it builds things, and the machines build different trees (your own player
there is a peer here). It is the nearest shared thing above it, by its number,
and the name of the component inside that: player 2, `equipment_left_thigh`.
The slots have those names already, so nobody makes up new ones; a player's root
needs an id. The name is sent only with the event, then a number can stand
for it, as object ids do now.

- The owner's machine notices the new parent in the tree. No script reports it.
- What it's attached to may not be here yet (an avatar loading): keep the event
  and apply it then. A late joiner is sent each object's current state.
- While held, a round eases into place and the wheel moves it: send the offset
  once it stops changing.
- What it hangs on may go away (an avatar swap, a player leaving): put it back in
  the scene first, or it's deleted too. One grabbed off a peer's leg must not
  return there when let go.
- The peer's copy of the slot sets `worn_slot` and sends `EquipmentAdded` /
  `EquipmentRemoved`, as a local drop does.
- Flames: `avatar.flight` already arrives; the peer's copy can burn the rounds
  on that avatar's thighs. Hover or thrust isn't sent.
- Refills: each machine counts its own (`_restock_1`, ...), so a late joiner's
  names differ. The slot should keep one id and bring its object back.
- No `MotionProbe` or `MotionBlend` for these: a full cabinet costs nothing.
- Raiders take rounds from the same shelves on the host, so their roots need ids
  too, or their rounds stay unshared.
- Wrist slots shrink what they hold and scale isn't sent, so they come later.

This is also slice 4's "relative to hands": it replaces the numbered mounts each
scene hands out for `shared_grabbable`.

Order: attached and detached, with a round in the garage; gone and refills; then
flames and the cabinets.

## Joining late: one snapshot

Idea, 2027-01-02, not built. Each system brings a joiner up to date by itself now:
this table repeats every object until acknowledged, scripts send their state again
when a peer connects, and damage isn't sent at all. Instead, the host gathers what
every system has to say into one snapshot and the joiner fetches it once.

- The host already knows who joined (`MultiplayerPeerJoined`). It answers with a
  key and a size over the session; the joiner fetches the snapshot with that key.
- Each system adds a named section it writes and reads itself: attachments and
  poses, [damage](replicated-damage-late-join.md), seats, engines, turrets,
  [animations](replicated-animations.md). A section nobody here knows is skipped.
- Live changes keep arriving while it downloads. Each thing in it carries the
  revision it had, and an older one never replaces a newer.
- HTTP over TCP suits it: large, rare, and nothing to write for lost packets. It
  would need one more open port, bytes instead of text (`HttpServer` and
  `HttpClient` only carry text now), and building and applying it in pieces, off
  the frame.
- Worth it once there's damage to send. The table alone is a few packets; to
  measure first.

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

Damage a late joiner should see has its own ticket:
[replicated damage](replicated-damage-late-join.md).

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
   replaced. Trucks are written, unbuilt (2027-01-02): `Replicated` has their
   motion and owner, and `pickup_replication.mms` only the engine, hydraulics
   and who is at the wheel, sent when they change. That part still goes to one
   other player.
5. More than two players: avatars, voice and the older grab scripts.
6. The dedicated server and starting it from the game. First check that a shared
   scene runs without a renderer, and measure what it takes off a client.
7. Later, separately: spawning, removing and reparenting.

Until step 6 the host's game does the server's work. Two rules keep that move
from changing scenes: clients send only to the host, and nothing in steps 2 to 4
assumes two players or that the host is one of them.

## Open questions

- Bumping into something you don't own, such as kicking a ball. A `Pushable` is
  taken over by pushing it, but only while it stands still, as two people
  pushing one box would keep swapping it. So a second pusher doesn't help yet.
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
