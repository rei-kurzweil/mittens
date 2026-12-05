use crate::engine::ecs::ComponentId;
use crate::engine::ecs::component::Component;

/// A cube camera (an environment probe): renders its surroundings into a cube
/// texture when asked (`bake()`), from its parent transform's world position,
/// with world-aligned faces. Materials sample it through a `cube` input.
#[derive(Debug, Clone)]
pub struct CubeCameraComponent {
    /// Pixels per face.
    pub size: u32,
    /// Which faces render, by world direction: +x, -x, +y, -y, +z, -z (bits
    /// 0..6). Skipped faces stay black.
    pub faces: u8,
    pub z_near: f32,
    pub z_far: f32,
    /// A node whose renderable is left out of the bake (the reflecting
    /// surface itself).
    pub exclude: Option<ComponentId>,
    /// Bakes asked for since the last publication.
    pub bake_requests: u32,
}

impl Default for CubeCameraComponent {
    fn default() -> Self {
        Self {
            size: 256,
            faces: Self::ALL_FACES,
            z_near: 0.05,
            z_far: 100.0,
            exclude: None,
            bake_requests: 0,
        }
    }
}

impl CubeCameraComponent {
    pub const ALL_FACES: u8 = 0b11_1111;
    pub const FACE_NAMES: [&'static str; 6] = ["+x", "-x", "+y", "-y", "+z", "-z"];

    /// The cube a probe bakes into, by the probe component's guid.
    pub fn capture_selector(guid: impl std::fmt::Display) -> String {
        format!("capture.cube.{guid}")
    }

    /// `"+x -x +y +z -z"`: the faces to render, separated by spaces.
    pub fn parse_faces(text: &str) -> Result<u8, String> {
        let mut faces = 0;
        for name in text.split_whitespace() {
            let face = Self::FACE_NAMES
                .iter()
                .position(|&face| face == name)
                .ok_or_else(|| format!("unknown cube face '{name}' (expected +x -x +y -y +z -z)"))?;
            faces |= 1 << face;
        }
        if faces == 0 {
            return Err("CubeCamera.faces needs at least one face".into());
        }
        Ok(faces)
    }

    fn faces_text(&self) -> String {
        Self::FACE_NAMES
            .iter()
            .enumerate()
            .filter(|(face, _)| self.faces & (1 << face) != 0)
            .map(|(_, name)| *name)
            .collect::<Vec<_>>()
            .join(" ")
    }
}

impl Component for CubeCameraComponent {
    fn name(&self) -> &'static str {
        "cube_camera"
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }

    fn to_mms_ast(
        &self,
        _world: &crate::engine::ecs::World,
    ) -> crate::scripting::ast::ComponentExpression {
        use crate::engine::ecs::component::ce_helpers::*;
        let mut authored = ce_call("CubeCamera", "size", vec![num(self.size as f64)])
            .with_call("near", vec![num(self.z_near as f64)])
            .with_call("far", vec![num(self.z_far as f64)]);
        if self.faces != Self::ALL_FACES {
            authored = authored.with_call("faces", vec![s(&self.faces_text())]);
        }
        authored
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn faces_parse_by_world_direction_and_reject_unknown_names() {
        assert_eq!(
            CubeCameraComponent::parse_faces("+x -x +y +z -z").unwrap(),
            0b11_0111
        );
        assert!(CubeCameraComponent::parse_faces("+w").is_err());
        assert!(CubeCameraComponent::parse_faces("  ").is_err());
        let probe = CubeCameraComponent {
            faces: 0b11_0111,
            ..Default::default()
        };
        assert_eq!(probe.faces_text(), "+x -x +y +z -z");
    }
}
