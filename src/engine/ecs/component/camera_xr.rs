use crate::engine::ecs::ComponentId;
use crate::engine::ecs::component::Component;
use crate::engine::graphics::CameraTarget;

/// How a CameraXR without an InputXR ancestor (a surveillance camera, a
/// drone's) places the headset's eyes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum XrLensType {
    /// The camera is the tracking stage's origin: the tracked head (standing
    /// height included) moves the view about it.
    #[default]
    Stage,
    /// The eyes sit at the camera and head motion doesn't move them (only
    /// each eye's offset from the head remains): a first-person lens.
    Locked,
    /// The head starts at the camera and its tracked motion from there
    /// moves the view (re-centred each time the camera becomes active).
    Centered,
}

impl XrLensType {
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "stage" => Some(Self::Stage),
            "locked" => Some(Self::Locked),
            "centered" => Some(Self::Centered),
            _ => None,
        }
    }

    pub fn name(self) -> &'static str {
        match self {
            Self::Stage => "stage",
            Self::Locked => "locked",
            Self::Centered => "centered",
        }
    }
}

#[derive(Debug, Clone, Copy)]
pub struct CameraXRComponent {
    pub enabled: bool,
    /// Near plane in eye space; it shrinks with a scaled rig.
    pub z_near: f32,
    /// Far plane as a world distance, independent of the rig's scale.
    pub z_far: f32,

    // Cached ECS id (runtime-only). Filled in during init.
    pub component_id: Option<ComponentId>,
    pub(crate) avatar_view_owner: Option<ComponentId>,
    /// Where the headset's eyes go for a camera without an InputXR rig.
    pub lens_type: XrLensType,

    /// Which output this camera targets for activation.
    ///
    /// For XR, this is typically `CameraTarget::Xr` and represents the XR rig selection.
    pub target: CameraTarget,
}

impl CameraXRComponent {
    /// Keep nearby avatar surfaces and held objects inside the XR frustum.
    pub const DEFAULT_Z_NEAR: f32 = 0.01;
    pub const DEFAULT_Z_FAR: f32 = 100.0;

    pub fn new(enabled: bool) -> Self {
        Self {
            enabled,
            z_near: Self::DEFAULT_Z_NEAR,
            z_far: Self::DEFAULT_Z_FAR,
            component_id: None,
            avatar_view_owner: None,
            lens_type: XrLensType::Stage,
            target: CameraTarget::Xr,
        }
    }

    pub fn on() -> Self {
        Self::new(true)
    }

    pub fn off() -> Self {
        Self::new(false)
    }

    /// Ask the CameraSystem to make this the active XR camera rig.
    pub fn make_active_camera(&mut self, emit: &mut dyn crate::engine::ecs::SignalEmitter) {
        if let Some(component) = self.component_id {
            emit.push_intent_now(
                component,
                crate::engine::ecs::IntentValue::MakeActiveCamera {
                    component_id: component,
                },
            );
        }
    }
}

impl Default for CameraXRComponent {
    fn default() -> Self {
        Self::on()
    }
}

impl Component for CameraXRComponent {
    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }

    fn name(&self) -> &'static str {
        "camera_xr"
    }

    fn init(&mut self, _emit: &mut dyn crate::engine::ecs::SignalEmitter, component: ComponentId) {
        self.component_id = Some(component);
    }

    fn to_mms_ast(
        &self,
        _world: &crate::engine::ecs::World,
    ) -> crate::scripting::ast::ComponentExpression {
        use crate::engine::ecs::component::ce_helpers::*;
        let ctor = if self.enabled { "on" } else { "off" };
        let target_str = match self.target {
            CameraTarget::Window => "window",
            CameraTarget::Xr => "xr",
        };
        let mut ce = ce_call("CameraXR", ctor, vec![]);
        if !matches!(self.target, CameraTarget::Xr) {
            ce = ce.with_call("target", vec![s(target_str)]);
        }
        if self.lens_type != XrLensType::Stage {
            ce = ce.with_call("lens", vec![s(self.lens_type.name())]);
        }
        ce.with_call("near", vec![num(self.z_near as f64)])
            .with_call("far", vec![num(self.z_far as f64)])
    }
}
