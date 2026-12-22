// Radio Morning with less by the spawn: the centre platform and the east
// block's passage only, no tall blocks, one weapon cabinet by the spawn and
// one at the crossing across from the halt (and the security room's rack).
// The spawn and the road stand 30 m further from the station; the road
// meets a four-way crossing across from the halt (two arms unfinished); two
// tile plinths stand across the road from the station, the radio towers
// behind them; the outdoor turret watches the track from the west tunnel
// mouth, and the track runs on west past the halt. No low-rises (yet). The
// indoor facility and train stations are as in radio-morning.mms.
// XR by default; set MITTENS_VIEW=desktop for a preview.
// MITTENS_MULTIPLAYER_ROLE=host|client and MITTENS_MULTIPLAYER_ADDR on the client.
// Gameplay uses UDP 7041 (host) and 7042 (client).
// Raiders killed on foot fall as ragdolls (docs/draft/particle-ragdolls.md).
import { radio_tower_scene } from "../assets/components/radio_tower_scene.mms"

radio_tower_scene({ morning = true simple = true ragdoll_deaths = true })
