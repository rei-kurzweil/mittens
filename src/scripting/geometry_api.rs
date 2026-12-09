use super::MittensHost;
use crate::engine::ecs::ComponentId;
use crate::engine::ecs::component::{TransformComponent, material::MaterialComponent};
use crate::engine::ecs::system::geometry_bake::{GeometryBakes, SurfaceBinding};
use crate::engine::graphics::box_shell::{BoxVolume, Opening, Surface};
use crate::scripting::runtime_config::{MittensApi, MittensBinding};
use meow_meow_script::{self as mms, TransportValue as V};

pub(crate) fn register(builder: &mut mms::RuntimeSpecBuilder<MittensBinding>) {
    builder.namespace("Geometry", |namespace| {
        for (name, api) in [
            ("box_shell", MittensApi::GeometryBoxShell),
            ("bake_vertex_ao", MittensApi::GeometryVertexAo),
        ] {
            namespace.api(
                name,
                mms::ValueSignature::new(
                    [mms::ValueType::Component, mms::ValueType::Any],
                    mms::ValueType::Null,
                ),
                MittensBinding::Api(api),
            );
        }
    });
}

type Table = [(String, V)];

fn table<'a>(value: &'a V, label: &str) -> Result<&'a Table, String> {
    match value {
        V::Table(fields) => Ok(fields),
        _ => Err(format!("{label} must be a table")),
    }
}

fn array<'a>(value: &'a V, label: &str) -> Result<&'a [V], String> {
    match value {
        V::Array(items) => Ok(items),
        _ => Err(format!("{label} must be an array")),
    }
}

fn field<'a>(fields: &'a Table, key: &str) -> &'a V {
    fields
        .iter()
        .find(|(name, _)| name == key)
        .map_or(&V::Null, |(_, value)| value)
}

fn number(value: &V, label: &str) -> Result<f64, String> {
    match *value {
        V::Number(n) if n.is_finite() && (n as f32).is_finite() => Ok(n),
        _ => Err(format!(
            "{label} must be a finite number in the mesh coordinate range"
        )),
    }
}

fn vector<const N: usize>(value: &V, label: &str) -> Result<[f64; N], String> {
    let entries = array(value, label)?;
    if entries.len() != N {
        return Err(format!("{label} must contain {N} numbers"));
    }
    let mut out = [0.0; N];
    for (value, out) in entries.iter().zip(&mut out) {
        *out = number(value, label)?;
    }
    Ok(out)
}

fn boolean(value: &V, label: &str, default: bool) -> Result<bool, String> {
    match *value {
        V::Null => Ok(default),
        V::Bool(value) => Ok(value),
        _ => Err(format!("{label} must be a boolean")),
    }
}

fn tag(value: &V, bindings: &[SurfaceBinding]) -> Result<usize, String> {
    if let V::String(name) = value {
        bindings
            .iter()
            .position(|binding| binding.name == *name)
            .ok_or_else(|| format!("unknown surface {name:?}"))
    } else {
        Err("face tags must be strings".into())
    }
}

fn box_volume(value: &V, bindings: &[SurfaceBinding]) -> Result<BoxVolume, String> {
    let fields = table(value, "box")?;
    let min = vector(field(fields, "min"), "box.min")?;
    let max = vector(field(fields, "max"), "box.max")?;
    if (0..3).any(|axis| min[axis] as f32 >= max[axis] as f32) {
        return Err("each box.min coordinate must be smaller than box.max".into());
    }
    let face_tags: &[V; 6] = array(field(fields, "faces"), "box.faces")?
        .try_into()
        .map_err(|_| "box.faces must supply six tags in -X,+X,-Y,+Y,-Z,+Z order")?;
    let mut faces = [0; 6];
    for (value, face) in face_tags.iter().zip(&mut faces) {
        *face = tag(value, bindings)?;
    }
    let mut backs = [None; 6];
    let back_tags = field(fields, "backs");
    if !matches!(back_tags, V::Null) {
        let tags: &[V; 6] = array(back_tags, "box.backs")?
            .try_into()
            .map_err(|_| "box.backs must supply six tags or null entries")?;
        for (value, back) in tags.iter().zip(&mut backs) {
            if !matches!(value, V::Null) {
                *back = Some(tag(value, bindings)?);
            }
        }
    }
    Ok(BoxVolume {
        min,
        max,
        faces,
        backs,
    })
}

fn opening(value: &V) -> Result<Opening, String> {
    let fields = table(value, "opening")?;
    let axis = match number(field(fields, "axis"), "opening.axis")? {
        0.0 => 0,
        1.0 => 1,
        2.0 => 2,
        _ => return Err("opening.axis must be 0 (X), 1 (Y), or 2 (Z)".into()),
    };
    let plane = number(field(fields, "plane"), "opening.plane")?;
    let rect = vector(field(fields, "rect"), "opening.rect")?;
    if rect[0] >= rect[1] || rect[2] >= rect[3] {
        return Err("opening.rect must have positive area".into());
    }
    Ok(Opening { axis, plane, rect })
}

impl MittensHost<'_, '_> {
    fn geometry_owner(&self, value: &V, operation: &str) -> Result<ComponentId, mms::HostError> {
        let (V::Component(handle) | V::TypedComponent { handle, .. }) = value else {
            return Err(mms::HostError::failure(
                operation,
                "owner must be a transform component",
            ));
        };
        let owner = self.existing_id(*handle, operation)?;
        if self
            .world
            .get_component_by_id_as::<TransformComponent>(owner)
            .is_none()
        {
            return Err(mms::HostError::failure(
                operation,
                "owner must be a transform component",
            ));
        }
        Ok(owner)
    }

    fn surface_binding(&self, name: &str, value: &V) -> Result<SurfaceBinding, String> {
        let fields = table(value, "surface binding")?;
        let material = match field(fields, "material") {
            V::Null => None,
            V::Component(handle) | V::TypedComponent { handle, .. } => {
                let id = self
                    .existing_id(*handle, "Geometry.box_shell")
                    .map_err(|err| err.message)?;
                if self
                    .world
                    .get_component_by_id_as::<MaterialComponent>(id)
                    .is_none()
                {
                    return Err(format!("surface {name:?} expects a Material component"));
                }
                Some(id)
            }
            _ => return Err(format!("surface {name:?} expects a Material component")),
        };
        let texture = match field(fields, "texture") {
            V::Null => None,
            V::String(uri) => Some(uri.clone()),
            _ => return Err(format!("texture for surface {name:?} must be a URI string")),
        };
        let color = match field(fields, "color") {
            V::Null => [1.0; 4],
            value => vector::<4>(value, "surface.color")?.map(|v| v as f32),
        };
        let shape = Surface {
            uv_x: boolean(field(fields, "uv_x"), "surface.uv_x", false)?,
            collision: boolean(field(fields, "collision"), "surface.collision", true)?,
        };
        Ok(SurfaceBinding {
            name: name.to_string(),
            material,
            texture,
            color,
            shape,
        })
    }

    pub(super) fn invoke_box_shell(
        &mut self,
        args: &[V],
    ) -> Result<mms::HostResponse, mms::HostError> {
        let operation = "Geometry.box_shell";
        let error = |msg: String| mms::HostError::failure(operation, msg);
        let [owner, options] = args else {
            return Err(error("expected owner and options".into()));
        };
        let owner = self.geometry_owner(owner, operation)?;
        let options = table(options, "options").map_err(error)?;
        let bindings = table(field(options, "surfaces"), "options.surfaces").map_err(error)?;
        let bindings = bindings
            .iter()
            .map(|(name, value)| self.surface_binding(name, value))
            .collect::<Result<Vec<_>, _>>()
            .map_err(error)?;
        let boxes = array(field(options, "boxes"), "options.boxes").map_err(error)?;
        if boxes.is_empty() || boxes.len() > 256 {
            return Err(error("expected 1 to 256 boxes".into()));
        }
        let boxes = boxes
            .iter()
            .map(|value| box_volume(value, &bindings))
            .collect::<Result<Vec<_>, _>>()
            .map_err(error)?;
        let openings = match field(options, "openings") {
            V::Null => Vec::new(),
            values => array(values, "options.openings")
                .map_err(error)?
                .iter()
                .map(opening)
                .collect::<Result<Vec<_>, _>>()
                .map_err(error)?,
        };
        if self.world.geometry_bakes.is_none() {
            self.world.geometry_bakes = Some(Box::new(GeometryBakes::new().map_err(error)?));
        }
        self.world
            .geometry_bakes
            .as_mut()
            .unwrap()
            .box_shell(owner, boxes, openings, bindings)
            .map_err(error)?;
        Ok(mms::HostResponse::Unit)
    }

    pub(super) fn invoke_vertex_ao(
        &mut self,
        args: &[V],
    ) -> Result<mms::HostResponse, mms::HostError> {
        let operation = "Geometry.bake_vertex_ao";
        let error = |msg: String| mms::HostError::failure(operation, msg);
        let [owner, options] = args else {
            return Err(error("expected owner and options".into()));
        };
        let owner = self.geometry_owner(owner, operation)?;
        let options = table(options, "options").map_err(error)?;
        if !matches!(field(options, "channel"), V::String(channel) if channel == "uv_x") {
            return Err(error("channel must be uv_x".into()));
        }
        let width = number(field(options, "width"), "options.width").map_err(error)?;
        if width <= 0.0 {
            return Err(error("width must be positive".into()));
        }
        self.world
            .geometry_bakes
            .as_mut()
            .ok_or_else(|| error("vertex AO requires a completed box shell".into()))?
            .vertex_ao(owner, width)
            .map_err(error)?;
        Ok(mms::HostResponse::Unit)
    }
}
