fn vroid_preset(id, label, expression, color) {
    let upper = []
    // Neutral is authored entirely in the mouth target on these avatars.
    if expression != "Neutral" { upper = ["Fcl_BRW_" + expression, "Fcl_EYE_" + expression] }
    return {
        id = id label = label color = color target = "Fcl_ALL_" + expression
        upper = upper mouth = "Fcl_MTH_" + expression
    }
}

// Fresh presets for each wheel. IDs stay stable if labels or avatar targets change.
export fn vroid_facial_emotes() {
    return [
        vroid_preset("happy", "Happy", "Joy", [1.0, 0.77, 0.30]),
        vroid_preset("smile", "Smile", "Fun", [0.56, 0.89, 0.44]),
        vroid_preset("surprised", "Surprised", "Surprised", [0.37, 0.87, 0.94]),
        vroid_preset("neutral", "Neutral", "Neutral", [0.73, 0.79, 0.91]),
        vroid_preset("sad", "Sad", "Sorrow", [0.58, 0.61, 1.0]),
        vroid_preset("angry", "Angry", "Angry", [1.0, 0.43, 0.48]),
    ]
}

// Mix the mouth only. voice_amount is the avatar's normal amplitude gain.
export fn vroid_facial_emote_mixer(model, avatar, voice_amount) {
    let state = { active = null voice_share = 0.5 }
    fn apply_mouth_mix() {
        if state.active == null {
            avatar.set_mouth_open_amount(voice_amount)
            return
        }
        model.set_morph_weight(state.active.mouth, 1.0 - state.voice_share)
        avatar.set_mouth_open_amount(voice_amount * state.voice_share)
    }
    fn play(preset) {
        if preset == null && state.active == null { return }
        if preset != null && state.active != null && preset.id == state.active.id { return }
        if state.active != null {
            for target in state.active.upper { model.set_morph_weight(target, null) }
            model.set_morph_weight(state.active.mouth, null)
        }
        state.active = preset
        if preset != null {
            for target in preset.upper { model.set_morph_weight(target, 1.0) }
        }
        apply_mouth_mix()
    }
    fn set_voice_share(value) {
        state.voice_share = Math.clamp(value, 0.0, 1.0)
        apply_mouth_mix()
    }
    return { play = play set_voice_share = set_voice_share }
}

// Play once the GLTF has loaded. play(null) releases the current preset.
export fn facial_emote_player(model) {
    let state = { target = null }
    return fn(preset) {
        let target = null
        if preset != null { target = preset.target }
        if target == state.target { return }
        if target != null { model.set_morph_weight(target, 1.0) }
        if state.target != null { model.set_morph_weight(state.target, null) }
        state.target = target
    }
}
