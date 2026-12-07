"""MediaPipe body-tracking sidecar for Mittens.

Runs Pose Landmarker only (no face or hand models) on a webcam in LIVE_STREAM
mode and publishes one `mediapipe.body.v1` record per camera frame over UDP to
a scene's `MediaPipeTracking` component. `--synthetic` sends a moving test
figure instead, with no camera or MediaPipe needed.

    tools/mediapipe/run.sh                  # webcam 0 -> 127.0.0.1:7300
    tools/mediapipe/run.sh --synthetic      # test figure, no camera
    tools/mediapipe/run.sh --engine 192.168.1.40:7300 --bind 0.0.0.0:7301
"""
import argparse
import math
import pathlib
import sys
import threading
import time

import body_channel
import mchn

HERE = pathlib.Path(__file__).resolve().parent
MODELS = {
    "lite": HERE / "models" / "pose_landmarker_lite.task",
    "full": HERE / "models" / "pose_landmarker_full.task",
    "heavy": HERE / "models" / "pose_landmarker_heavy.task",
}


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--engine", default="127.0.0.1:7300", help="MediaPipeTracking listen address")
    parser.add_argument("--bind", default="127.0.0.1:7301", help="local address; the component's .from() must match")
    parser.add_argument("--camera", default="0", help="camera index or device path")
    parser.add_argument("--width", type=int, default=640)
    parser.add_argument("--height", type=int, default=480)
    parser.add_argument("--fps", type=int, default=60, help="requested camera rate; the camera may give less")
    parser.add_argument("--model", choices=sorted(MODELS), default="lite")
    parser.add_argument("--gpu", action="store_true", help="MediaPipe GPU delegate (Linux/macOS builds that support it)")
    parser.add_argument("--mirror-input", action="store_true", help="the camera delivers mirrored frames")
    parser.add_argument("--preview", action="store_true", help="show the camera with landmarks (adds a little CPU)")
    parser.add_argument("--synthetic", action="store_true", help="send a moving test figure, no camera")
    args = parser.parse_args()

    sock = mchn.bind(args.bind)
    publisher = mchn.RecordPublisher(
        sock, mchn.parse_address(args.engine), body_channel.CHANNEL, body_channel.FIELDS
    )
    print(f"[sidecar] {args.bind} -> {args.engine} ({body_channel.CHANNEL})", flush=True)
    try:
        if args.synthetic:
            run_synthetic(publisher)
        else:
            run_camera(publisher, args)
    except KeyboardInterrupt:
        pass
    finally:
        publisher.withdraw()


def run_synthetic(publisher, rate=30.0):
    start = time.monotonic()
    next_frame = start
    while True:
        now = time.monotonic()
        publisher.poll(now)
        if now >= next_frame:
            next_frame += 1.0 / rate
            publisher.write(body_channel.lanes(synthetic_pose(now - start), 0.0))
        time.sleep(max(0.0, min(next_frame - time.monotonic(), 0.01)))


def synthetic_pose(t):
    """A figure facing the camera: waving left arm, marching legs."""
    wave = math.sin(t * 2.0)
    step = math.sin(t * 3.0)
    p = {
        "nose": (0.0, 0.62, 0.08),
        "left_shoulder": (0.18, 0.48, 0.0),
        "right_shoulder": (-0.18, 0.48, 0.0),
        "left_hip": (0.1, 0.0, 0.0),
        "right_hip": (-0.1, 0.0, 0.0),
    }
    up = 0.5 + 0.5 * wave
    p["left_elbow"] = (0.18 + 0.28 * math.cos(up), 0.48 + 0.28 * math.sin(up) - 0.1, 0.0)
    p["left_wrist"] = (p["left_elbow"][0] + 0.06, p["left_elbow"][1] + 0.25, 0.02)
    p["right_elbow"] = (-0.22, 0.2, 0.0)
    p["right_wrist"] = (-0.24, -0.05, 0.05)
    for side, x, phase in (("left", 0.1, step), ("right", -0.1, -step)):
        lift = max(0.0, phase) * 0.25
        p[f"{side}_knee"] = (x, -0.42 + lift * 0.6, lift * 0.8)
        p[f"{side}_ankle"] = (x, -0.84 + lift, 0.0)
        p[f"{side}_heel"] = (x, -0.9 + lift, -0.05)
        p[f"{side}_foot_index"] = (x, -0.92 + lift, 0.14)
    return {name: (*xyz, 1.0) for name, xyz in p.items()}


def run_camera(publisher, args):
    import cv2
    import mediapipe as mp
    from mediapipe.tasks import python as mp_tasks
    from mediapipe.tasks.python import vision

    model = MODELS[args.model]
    if not model.exists():
        sys.exit(f"missing {model}; run tools/mediapipe/install.sh")

    camera = int(args.camera) if args.camera.isdigit() else args.camera
    capture = cv2.VideoCapture(camera, cv2.CAP_V4L2) if sys.platform.startswith("linux") else cv2.VideoCapture(camera)
    # MJPG lets most USB webcams reach 60 fps; a one-frame buffer keeps frames fresh.
    capture.set(cv2.CAP_PROP_FOURCC, cv2.VideoWriter_fourcc(*"MJPG"))
    capture.set(cv2.CAP_PROP_FRAME_WIDTH, args.width)
    capture.set(cv2.CAP_PROP_FRAME_HEIGHT, args.height)
    capture.set(cv2.CAP_PROP_FPS, args.fps)
    capture.set(cv2.CAP_PROP_BUFFERSIZE, 1)
    if not capture.isOpened():
        sys.exit(f"cannot open camera {args.camera}")
    print(
        f"[sidecar] camera {args.camera}: {int(capture.get(cv2.CAP_PROP_FRAME_WIDTH))}x"
        f"{int(capture.get(cv2.CAP_PROP_FRAME_HEIGHT))} @ {capture.get(cv2.CAP_PROP_FPS):.0f} fps, "
        f"model {args.model}",
        flush=True,
    )

    lock = threading.Lock()
    captured = {}  # MediaPipe timestamp_ms -> monotonic capture time
    latest = {"image": None}
    stats = {"frames": 0, "sent": 0, "since": time.monotonic()}

    def on_result(result, image, timestamp_ms):
        with lock:
            capture_time = captured.pop(timestamp_ms, None)
            for old in [t for t in captured if t < timestamp_ms]:
                del captured[old]
        if not result.pose_world_landmarks:
            return
        world = result.pose_world_landmarks[0]
        points = {}
        for name, index in body_channel.LANDMARKS.items():
            mark = world[index]
            visibility = mark.visibility if mark.visibility is not None else 1.0
            # MediaPipe: +Y down, +Z away from the camera. Wire: Y up, +Z toward it.
            points[name] = (mark.x, -mark.y, -mark.z, max(0.0, min(1.0, visibility)))
        age_ms = 0.0 if capture_time is None else (time.monotonic() - capture_time) * 1000.0
        with lock:
            if publisher.write(body_channel.lanes(points, age_ms, args.mirror_input)):
                stats["sent"] += 1
            if args.preview:
                latest["image"] = (result.pose_landmarks[0], age_ms)

    options = vision.PoseLandmarkerOptions(
        base_options=mp_tasks.BaseOptions(
            model_asset_path=str(model),
            delegate=mp_tasks.BaseOptions.Delegate.GPU if args.gpu else mp_tasks.BaseOptions.Delegate.CPU,
        ),
        running_mode=vision.RunningMode.LIVE_STREAM,
        num_poses=1,
        min_pose_detection_confidence=0.5,
        min_pose_presence_confidence=0.5,
        min_tracking_confidence=0.5,
        output_segmentation_masks=False,
        result_callback=on_result,
    )
    last_timestamp = 0
    with vision.PoseLandmarker.create_from_options(options) as landmarker:
        while True:
            ok, frame = capture.read()
            now = time.monotonic()
            with lock:
                publisher.poll(now)
            if not ok:
                time.sleep(0.01)
                continue
            # MediaPipe needs strictly increasing timestamps.
            timestamp = max(int(now * 1000), last_timestamp + 1)
            last_timestamp = timestamp
            with lock:
                captured[timestamp] = now
            rgb = cv2.cvtColor(frame, cv2.COLOR_BGR2RGB)
            landmarker.detect_async(mp.Image(image_format=mp.ImageFormat.SRGB, data=rgb), timestamp)
            stats["frames"] += 1
            if now - stats["since"] >= 5.0:
                span = now - stats["since"]
                state = "connected" if publisher.ready else "waiting for engine"
                print(
                    f"[sidecar] {stats['frames'] / span:.0f} fps camera, "
                    f"{stats['sent'] / span:.0f} fps sent, {state}",
                    flush=True,
                )
                stats.update(frames=0, sent=0, since=now)
            if args.preview:
                with lock:
                    shown = latest["image"]
                if shown is not None:
                    marks, age_ms = shown
                    h, w = frame.shape[:2]
                    for index in body_channel.LANDMARKS.values():
                        cv2.circle(frame, (int(marks[index].x * w), int(marks[index].y * h)), 4, (0, 255, 0), -1)
                    cv2.putText(frame, f"{age_ms:.0f} ms", (8, 24), cv2.FONT_HERSHEY_SIMPLEX, 0.7, (0, 255, 0), 2)
                cv2.imshow("mittens mediapipe", frame)
                if cv2.waitKey(1) & 0xFF == 27:
                    break
    capture.release()


if __name__ == "__main__":
    main()
