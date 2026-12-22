use super::Component;
use crate::engine::ecs::ComponentId;

/// A line light: a segment `length` long along its transform's local Z,
/// centred on it (a fluorescent tube, a strip light). Each surface point is
/// lit from the nearest point on the segment, falling off with distance as
/// a point light does, so a row of lamps lights evenly along its length.
/// The transform's scale stretches the segment like any other geometry.
/// Shaders that don't know tubes light it as a point at its middle.
///
/// With a `frequency` above 0 it's a lamp string: `frequency` lamps per
/// metre (world units) along the segment, each lit as a point light, still
/// one light. A surface takes the lamp nearest it, which is exact while
/// `distance` is at most half the spacing (beyond that, where two lamps'
/// reach overlaps, the further one is left out). `phase` slides the lamps
/// along, in cycles (0..1 is one spacing): a lamp sits wherever metres from
/// the segment's start * frequency + phase is a whole number, inside the
/// segment (assets/shaders/include/mesh_surface_lights.glsl,
/// light_string_lamp). Shaders without the include light it as a point at
/// its middle, as they do any tube.
#[derive(Debug, Clone, Copy)]
pub struct TubeLightComponent {
    pub intensity: f32,
    pub distance: f32,
    /// Segment length along local Z, in local units.
    pub length: f32,
    /// Linear RGB color in 0..1.
    pub color: [f32; 3],
    /// Lamps per metre along the segment; 0 lights it evenly.
    pub frequency: f32,
    /// Where the lamps sit along the segment, in cycles.
    pub phase: f32,

    component: Option<ComponentId>,
}

impl TubeLightComponent {
    pub fn new() -> Self {
        Self {
            intensity: 1.0,
            distance: 10.0,
            length: 1.2,
            color: [1.0, 1.0, 1.0],
            frequency: 0.0,
            phase: 0.0,
            component: None,
        }
    }

    pub fn with_intensity(mut self, intensity: f32) -> Self {
        self.intensity = intensity;
        self
    }

    pub fn with_distance(mut self, distance: f32) -> Self {
        self.distance = distance;
        self
    }

    pub fn with_length(mut self, length: f32) -> Result<Self, String> {
        if !length.is_finite() || length < 0.0 {
            return Err("TubeLight.length expects a finite length >= 0".into());
        }
        self.length = length;
        Ok(self)
    }

    pub fn with_frequency(mut self, frequency: f32) -> Result<Self, String> {
        if !frequency.is_finite() || frequency < 0.0 {
            return Err("TubeLight.frequency expects a finite frequency >= 0".into());
        }
        self.frequency = frequency;
        Ok(self)
    }

    pub fn with_phase(mut self, phase: f32) -> Result<Self, String> {
        if !phase.is_finite() {
            return Err("TubeLight.phase expects a finite phase".into());
        }
        self.phase = phase;
        Ok(self)
    }

    pub fn with_color(mut self, r: f32, g: f32, b: f32) -> Self {
        self.color = [r, g, b];
        self
    }

    pub fn id(&self) -> Option<ComponentId> {
        self.component
    }
}

impl Default for TubeLightComponent {
    fn default() -> Self {
        Self::new()
    }
}

impl Component for TubeLightComponent {
    fn set_id(&mut self, component: ComponentId) {
        self.component = Some(component);
    }

    fn name(&self) -> &'static str {
        "tube_light"
    }

    fn init(&mut self, emit: &mut dyn crate::engine::ecs::SignalEmitter, component: ComponentId) {
        emit.push_intent_now(
            component,
            crate::engine::ecs::IntentValue::RegisterLight {
                component_id: component,
            },
        );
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
        let light = ce("TubeLight")
            .with_call("intensity", vec![num(self.intensity as f64)])
            .with_call("distance", vec![num(self.distance as f64)])
            .with_call("length", vec![num(self.length as f64)])
            .with_call("color", nums(self.color.iter().map(|&v| v as f64)));
        if self.frequency == 0.0 {
            return light;
        }
        light
            .with_call("frequency", vec![num(self.frequency as f64)])
            .with_call("phase", vec![num(self.phase as f64)])
    }
}
