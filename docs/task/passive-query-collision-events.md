# Passive collision events from immediate-mode queries

Status: idea (2026-12-14), not scheduled. Came out of the
[native room state](room-system-distance-streaming.md#revision-2026-12-13-room-state-first)
discussion. Rooms do not depend on it: they locate objects with their own
region-box methods.

## Idea

Zones learn about overlaps in two ways today:

- **Event handlers** (`ZoneEnter` / `ZoneExit`). The zone is watched every
  frame, which costs BVH work whether or not anyone cares that frame.
- **Immediate-mode queries.** A script asks the BVH "what does this overlap?"
  at the moment it cares, which is cheap, but only the asker learns the answer.

The idea is that an immediate-mode overlap query also tells the zones it hit,
as a passive event. Someone already paid for the query, so a zone that opted in
can notice an object without watching constantly. For example, a placed
object's room could learn about it from the query that placed it.

## Semantics to pin down

- **Results depend on who asks.** Whether a zone hears about an object depends
  on whether an unrelated script happened to query that spot, so two runs of
  the same scene can produce different events. That is fine for caches like
  room membership, but surprising for gameplay logic. Document it on the signal.
- **It is half an event.** A query can report "overlapping now" but never
  "left". Use a separate signal (for example `ZoneQueried { other }`), not a
  synthesized enter, so handlers never wait for an exit that can't come.
- **Volume.** Raycasts run constantly (aim lasers, NPC line of sight, pointer
  hover). Passive events should come only from overlap and volume queries,
  never rays, and only to zones that opt in (for example
  `Zone.passive_events()`).
- **Timing.** Deliver events deferred, at the next event dispatch, never as
  script callbacks in the middle of a query. Deduplicate per (zone, other) per
  frame.
- **Cost.** With no opted-in zones hit, a query does no extra work beyond a
  flag check per hit.

## Validation

- A zone with passive events on receives one `ZoneQueried` per frame for an
  object that a script's overlap query found inside it, and none for rays.
- Zones without the opt-in receive nothing, and query timing is unchanged
  (measure a query-heavy scene before and after).
- No handler runs during the query call itself.
