// The explosion sound (rocket impacts, vehicle wrecks) from a small pool of
// world-space voices, each an AudioOutput at the blast. Each sound takes the
// next voice in turn (the oldest when all are busy), moves it there and
// restarts its clip. The recording is a distant one; a close version can
// later go in as the near level of an LOD on the clip.
// Heard from far: full volume (the clip's own level, so no louder than
// other sounds) within NEAR metres, then falling off as NEAR / distance
// (1/6 at 60 m, 1/15 at 150 m) and fading out by FAR, past the camera's
// 180 m view. Other sounds use the defaults, 1 m and 40 m.
let SOUND = "assets/audio/explosion.1.wav"
let GAIN = 1.0
let NEAR = 10.0
let FAR = 300.0
let POOL_SIZE = 4
let pool = { voices = [] next = 0 }

fn voice(index) {
    let clip = AudioClip.wav(SOUND) { name = "explosion_sound_" + index AudioGain.new(GAIN) }
    let root = T {
        name = "explosion_sound_voice_" + index
        AudioOutput.range(NEAR, FAR) { clip }
    }
    root
    return { root = root clip = clip }
}

export fn explosion_sound(position) {
    let index = pool.next
    pool.next = (pool.next + 1) % POOL_SIZE
    // The pool grows on first use, in order, up to POOL_SIZE.
    if index >= len(pool.voices) { pool.voices.push(voice(index)) }
    let v = pool.voices[index]
    v.root.world_trs({ translation = position rotation_quat_xyzw = [0.0, 0.0, 0.0, 1.0] scale = [1.0, 1.0, 1.0] })
    v.clip.play()
}
