// Fresh presets for each wheel. IDs stay stable if labels or avatar targets change.
export fn vroid_facial_emotes() {
    return [
        { id = "happy" label = "Happy" target = "Fcl_ALL_Joy" color = [1.0, 0.77, 0.30] },
        { id = "smile" label = "Smile" target = "Fcl_ALL_Fun" color = [0.56, 0.89, 0.44] },
        { id = "surprised" label = "Surprised" target = "Fcl_ALL_Surprised" color = [0.37, 0.87, 0.94] },
        { id = "neutral" label = "Neutral" target = "Fcl_ALL_Neutral" color = [0.73, 0.79, 0.91] },
        { id = "sad" label = "Sad" target = "Fcl_ALL_Sorrow" color = [0.58, 0.61, 1.0] },
        { id = "angry" label = "Angry" target = "Fcl_ALL_Angry" color = [1.0, 0.43, 0.48] },
    ]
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
