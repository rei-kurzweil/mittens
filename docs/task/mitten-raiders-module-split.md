# Split the raider Mittens by responsibility

`assets/components/towns/subway_mitten_raiders.mms` (about 1000 lines) holds
the squad's bodies and lifecycle, targeting, travel (march, halt, train) and
the peer's copies. Proposed modules, one per responsibility:

- targeting: hostiles, grudges (`check_hurt`, `grudge`) and `retarget`;
- travel for the Subway Station and Radio Morning: `march_route`, the halt
  and boarding, behind the same `journey` interface as Line 1's
  (`ttc/line_mitten_journey.mms`), so the group has one way to move raiders;
- links: `shared_npc` pulses and puppet drawing.

`subway_raider_transport.mms` can then split its crew (roles, boarding, the
gunner) from its route driving, with Line 1's patrol
(`ttc/line_truck_patrol.mms`) and the road run as two drivers.

Keep: one FrameTick for the squad with one raider decided per frame, at most
four times a second each; one 20 Hz beat for the links; `Profile` marks as
they are. Compare `raiders.decide`, `raiders.transport` and `npc.tick` before
and after with four raiders out, and play all three maps' marches, the truck
run and a respawn on host and peer.

Keep train contact queries keyed by the existing squad slots so the strike
cooldown stays with the same raider when another slot empties. Read the local
NPC directly without creating a target list each frame. Validate with a
sparse squad and two raiders near the same train car.
