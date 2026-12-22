//! Component short names for MMS (`T` for `Transform`, `PL` for
//! `PointLight`, ...). They are Mittens vocabulary, so they live with the
//! host: each is registered as an alias on its component
//! (`runtime_component_common.rs`) and expanded when resolving a type name
//! (`component_registry.rs`). The language crate knows no component names.
//! Short names are case-sensitive; two may not share a short name.

pub(crate) const COMPONENT_SHORTFORMS: &[(&str, &str)] = &[
    ("TOP", "TransformOperator"),
    // User-provided core set
    ("I", "Input"),
    ("T", "Transform"),
    ("R", "Renderable"),
    ("C", "Color"),
    ("RC", "Raycast"),
    ("A", "Animation"),
    ("KF", "Keyframe"),
    ("AC", "Action"),
    ("BG", "Background"),
    ("OV", "Overlay"),
    ("OP", "Opacity"),
    ("BGC", "BackgroundColor"),
    ("TXT", "Text"),
    ("C3D", "Camera3D"),
    ("C2D", "Camera2D"),
    ("PL", "PointLight"),
    ("DL", "DirectionalLight"),
    ("SL", "SpotLight"),
    ("TL", "TubeLight"),
    ("AL", "AmbientLight"),
    ("ED", "Editor"),
    ("GZM", "Gizmo"),
    // Proposed additions based on existing engine components
    ("GLTF", "GLTF"),
    ("UV", "UV"),
    ("EM", "Emissive"),
    ("CK", "Clock"),
    ("PTR", "Pointer"),
    ("GVT", "Gravity"),
    ("LQ", "LightQuantization"),
    ("TC", "TransparentCutout"),
    ("XR", "XR"),
    ("CXR", "CameraXR"),
    ("CTLXR", "ControllerXR"),
    ("AVC", "AvatarControl"),
    ("MESH", "Mesh"),
    ("NV", "NormalVis"),
    // Audio graph-ish components (optional; names kept explicit)
    ("AOUT", "AudioOutput"),
    ("AOSC", "AudioOscillator"),
    ("AG", "AudioGain"),
    ("AMIX", "AudioMix"),
    ("ALIM", "AudioLimiter"),
    ("ABUF", "AudioBufferSize"),
    ("ALPF", "AudioLowPassFilter"),
    ("AHPF", "AudioHighPassFilter"),
    ("ABPF", "AudioBandPassFilter"),
    // Routing
    ("SRU", "SignalRouteUpward"),
    // Music
    ("NOTE", "MusicNote"),
];

/// The component a short name stands for.
pub(crate) fn expand_component_shortform(ident: &str) -> Option<&'static str> {
    COMPONENT_SHORTFORMS
        .iter()
        .find(|(short, _)| *short == ident)
        .map(|(_, full)| *full)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn short_names_are_unique() {
        let mut seen = std::collections::HashSet::new();
        for (short, _) in COMPONENT_SHORTFORMS {
            assert!(seen.insert(*short), "duplicate short name {short}");
        }
    }

    #[test]
    fn short_names_expand() {
        assert_eq!(expand_component_shortform("T"), Some("Transform"));
        assert_eq!(expand_component_shortform("TL"), Some("TubeLight"));
        assert_eq!(expand_component_shortform("Transform"), None);
    }
}
