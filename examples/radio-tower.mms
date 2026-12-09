// Radio Tower at night. XR by default; set MITTENS_VIEW=desktop for a preview.
// MITTENS_MULTIPLAYER_ROLE=host|client and MITTENS_MULTIPLAYER_ADDR on the client.
// Gameplay uses UDP 7031 (host) and 7032 (client).
import { radio_tower_scene } from "../assets/components/radio_tower_scene.mms"

radio_tower_scene({ morning = false })
