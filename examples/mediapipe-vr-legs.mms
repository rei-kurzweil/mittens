// mediapipe-vr-legs.mms: headset and controllers drive head, body and arms as
// usual; a webcam drives the legs (hips down) through the MediaPipe sidecar.
//
//   tools/mediapipe/run.sh --preview     (PC VR: same machine; or run-web.sh)
//   tools/mediapipe/run.sh --engine <headset-ip>:7300 --bind 0.0.0.0:7301
//                                       (standalone headset: set .from() below
//                                        to this PC's LAN address)
//   cargo run --release -- load examples/mediapipe-vr-legs.mms
//
// Put the camera where it sees you head to toe (2-3 m away, about hip
// height). Only leg shape comes from the camera: feet are placed under the
// avatar's own XR-driven hips and planted on the floor, so the camera needs
// no alignment with the room. Look down or into the mirror; stepping, knee
// lifts and squats should follow. Losing your legs from view fades back to
// the normal walking IK within a quarter second.
import { bisket_humanoid_bone_map } from "../assets/components/humanoid_bone_maps/bisket.mms"
import { vroid_arm_ik } from "../assets/components/arm_ik/vroid.mms"
import { bisket_anime_shading } from "../assets/components/materials/bisket_anime_shading.mms"
import { bisket_colliders } from "../assets/components/colliders/bisket.mms"

let arm_ik = vroid_arm_ik(-0.35, 1)

RendererSettings { window_size(640, 480) }
BGC { C.rgba(0.16, 0.17, 0.2, 1.0) }
AL.rgb(0.35, 0.35, 0.4)

T.position(0.15, -0.45, 1.0) {
    DL { intensity(1.1) color(1.0, 0.98, 0.95) }
}

ED {
    T.position(0.0, -0.06, 0.0).scale(40.0, 0.12, 40.0) {
        Zone.cube([0.5, 0.5, 0.5]) { Collidable.static() {} }
        R.cube() { C.rgba(0.42, 0.43, 0.47, 1.0) Raycastable.enabled() }
    }
    T.position(0.0, 1.3, -2.5).scale(2.4, 2.6, 0.08) {
        R.plane() { Mirror.quality(1440) {} }
    }
}

ED {
    T {
      InputXR.on() {
        InputXRGamepad {
            locomotion()
            speed(1.5)
        }
        T {
            AVC {
                initial_yaw(3.14159)
                left_two_bone_ik(arm_ik.left)
                right_two_bone_ik(arm_ik.right)
                hand_rotation_smoothing(220.0)

                // Webcam legs. 127.0.0.1:7301 is the sidecar on this machine.
                MediaPipeTracking.on().from("127.0.0.1:7301").legs(true)

                T {
                    GLTF.new("assets/models/bisket.glb") {
                        bisket_humanoid_bone_map()
                        bisket_anime_shading()
                        EM.on()
                        bisket_colliders()
                    }
                }
                T.position(0.0, 0.08, 0.12) {
                    name = "xr_camera_wrapper"
                    CXR { Pointer {} }
                }
                XRHand(true, "Left", "GripAim").laser() {
                    T {
                        RestAttachment.new("[name='J_Bip_L_Hand']", "[name='J_Bip_L_Middle3']") {
                            Pointer {}
                        }
                    }
                }
                XRHand(true, "Right", "GripAim").laser() {
                    T {
                        RestAttachment.new("[name='J_Bip_R_Hand']", "[name='J_Bip_R_Middle3']") {
                            Pointer {}
                        }
                    }
                }
            }
        }
      }
    }
}

XR.on()
