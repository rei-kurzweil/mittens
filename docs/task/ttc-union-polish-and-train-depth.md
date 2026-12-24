# Union platform and train follow-ups

Done, unbuilt (verify on the GTX 1080 and the Focus 3):

- Union's halls are separate rooms. The east and west platform bakes,
  lights and tracks hang off `Union east` / `Union west`; the divider stays
  under the station root. The entrance rooms at each end link both halls,
  so the default depth of two shows both only there. Check the draw and
  light counts on each platform against the entrances.
- The divider's upper panels use the lit plastic finish instead of the
  camera-relative chrome matcap.
- Tunnel pieces (straight, line and bend) have bare 60 cm fluorescent
  tubes about every 8 m along both upper corners, each with a glow line.
  Each piece is lit by one lamp string along the ceiling's middle: a
  TubeLight with a frequency, a point light at each pair of tubes,
  1.6 intensity, 6 m reach (docs/task/tube-lights.md). Check the anime
  ramp's lit-to-shade gradient and the step at the midpoints.
- Line tunnels and bends have a 35 x 30 cm ledge along each wall's foot,
  below a car's underframe and clear of its bogies. Alcove floors are at
  ledge height. Flares and the twin bores have none yet.
- Union's signal is black, wall-mounted just inside the -Z flare on the
  east wall, showing red.
- Union is 90 m long, down 40% from 150 m. The other stations stay at
  STATION_LENGTH (90 m). The armory moved to z 22.5, halfway along the
  +Z half.
- The east alcove is two 75 cm floor tiles deeper.
- The stairs climb toward -Z (XR's initial heading) from 6 m inside the
  recess's +Z end. Both flights and the guarded landing end about 2 m
  short of the -Z return wall. The two alcove lights follow the stairs.
- The two outside alcove corners get a quarter-turn fan of floor border
  and cove pieces in the skirting batch: 4 steps, 8 quads per corner.
- Car windows beside each doorway moved so the 0.7 m leaf pockets are
  solid wall: [-6.8, -5.7, -1.8, -0.65, 0.65, 1.8, 5.7, 6.8]. Before,
  the open leaves ran 0.1 m and 0.4 m into the window spans and cut
  through the glass.
- The train's opaque materials are in the near bucket: shell, floor,
  seats, velvet, door leaves, chrome poles and grip plastic. The stations
  stay in the middle bucket and the glass stays translucent.

Still to check:

- Heading at spawn. XR starts facing -Z, so the stairs climb ahead. The
  desktop rig uses forward_z, so check whether it starts facing +Z
  instead. The spawn comment says "facing the tracks" (-X), but the spawn
  sets no yaw. Decide whether the player should face the tracks and set
  a yaw on the spawn transform.
- Door clipping. If leaves still flicker at the doorway, look at the
  leaf's top face, which sits on the lintel's bottom face at DOOR_TOP.
  Also check the meeting gaskets at t = 0.
- Near-bucket train. Compare GPU time from inside the car and from the
  platform. From far away the near bucket draws the train before
  scenery that hides it, which is the cost of this choice. If that
  shows up, switch the far LOD boxes (subway_car.mms `far`) to a
  middle-bucket material.
- The fan corners at the alcove mouth: look for slivers or visible
  overlap where the fan meets the straight runs.

Later the same day (unbuilt):

- Stations other than Union are 54 m, down from 90 m. Real Line 1
  platforms are about 152 m for a 137 m six-car train; the three-car train
  here is about 47 m.
- Every station's platform ceiling is 0.85 m above the track ceiling.
  Along each platform edge beside a track or divider, a 30-degree bevel
  (1.47 m wide) slopes down to the track ceiling, and the tube light rows
  run along the middle of it. Check that the rows read from the platform
  and stay mostly hidden from a train. Check the bevel ends where they
  meet the end walls and the flares, and Union's divider tops.
- Playtest (2026-12-23): stations look good. The tunnel's adapter pieces
  read flat, with almost no shading: the flares
  (`subway_station_flare.mms`) have no lights, and the twin bore
  (`ttc/twin_bore.mms`) has a single point light. Give them tubes and a
  lamp string like the line tunnels.
  Done (2026-12-23, unbuilt): the flares get a tube every TUBE_SPACING
  along each wall's top, on the S and turned along it, under the pitched
  ceiling, and a lamp string pitched along the ceiling's middle (the work
  lamps are gone); the twin bore's adapters get the same, and each bore a
  row of tubes on its outer upper lining and a lamp string along its crown,
  replacing its point light.
