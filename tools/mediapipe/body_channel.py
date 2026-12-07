"""The `mediapipe.body.v1` record: what the sidecar sends and the engine expects.

Keep in step with BODY_LANDMARKS in
src/engine/ecs/system/mediapipe_tracking_system.rs.

Each landmark is a vec4 (x, y, z, visibility) in metres, centred on the hip
midpoint, Y up, +Z toward the camera, +X to the image right (an unmirrored
camera sees the subject's left side there). `age_ms` is how long the frame
waited between capture and sending.
"""
from mchn import F32, VEC4

CHANNEL = "mediapipe.body.v1"

# Name -> MediaPipe Pose Landmarker index (33-point topology).
LANDMARKS = {
    "nose": 0,
    "left_shoulder": 11,
    "right_shoulder": 12,
    "left_elbow": 13,
    "right_elbow": 14,
    "left_wrist": 15,
    "right_wrist": 16,
    "left_hip": 23,
    "right_hip": 24,
    "left_knee": 25,
    "right_knee": 26,
    "left_ankle": 27,
    "right_ankle": 28,
    "left_heel": 29,
    "right_heel": 30,
    "left_foot_index": 31,
    "right_foot_index": 32,
}

FIELDS = {name: VEC4 for name in LANDMARKS}
FIELDS["age_ms"] = F32


def from_mediapipe(x, y, z, visibility):
    """A MediaPipe world landmark (+Y down, +Z away from the camera) on the wire."""
    v = 1.0 if visibility is None else max(0.0, min(1.0, visibility))
    return (x, -y, -z, v)


def mirrored(name):
    if name.startswith("left_"):
        return "right_" + name[5:]
    if name.startswith("right_"):
        return "left_" + name[6:]
    return name


def lanes(points, age_ms, mirror=False):
    """Flatten `points` (name -> (x, y, z, visibility), already Y-up) into
    canonical field order. `mirror` undoes a camera that mirrors its image."""
    out = []
    for field in sorted(FIELDS):
        if field == "age_ms":
            out.append(float(age_ms))
            continue
        x, y, z, v = points[mirrored(field) if mirror else field]
        out.extend((-x if mirror else x, y, z, v))
    return out
