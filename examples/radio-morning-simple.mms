// Radio Morning with less by the spawn: the centre platform and the east
// block's passage only, no tall blocks, the radio towers further west along
// the road, one weapon cabinet by the spawn and one by the low-rises (and the
// security room's rack). The indoor facility, road, low-rises and train
// stations are as in radio-morning.mms.
// XR by default; set MITTENS_VIEW=desktop for a preview.
// MITTENS_MULTIPLAYER_ROLE=host|client and MITTENS_MULTIPLAYER_ADDR on the client.
// Gameplay uses UDP 7041 (host) and 7042 (client).
// Raiders killed on foot fall as ragdolls (docs/draft/particle-ragdolls.md).
import { radio_tower_scene } from "../assets/components/radio_tower_scene.mms"

radio_tower_scene({ morning = true simple = true ragdoll_deaths = true })
