//! Path bindings (docs/task/path-and-path-constraint.md).
use super::{ComponentId, Value, World, arg_f32, val_as_f32};
use crate::engine::ecs::component::PathComponent;
use crate::engine::ecs::system::path_samples::PathSegment;

pub(super) fn create(world: &mut World, ctor: Option<&str>, args: &[Value]) -> Result<ComponentId, String> {
    let mut path = PathComponent::new();
    if let Some(method) = ctor {
        apply(&mut path, method, args)?;
    }
    Ok(world.add_component(path))
}

/// `spacing(m)`, `up([x, y, z])`, `points([[x, y, z(, roll)], ...])`,
/// `segments([...])` (each `{ straight = m }`, `{ arc = radius angle = a }`,
/// `[m]` or `[radius, angle]`), `start([x, y, z], heading?)`.
pub(super) fn apply(path: &mut PathComponent, method: &str, args: &[Value]) -> Result<(), String> {
    match method {
        "spacing" => path.set_spacing(arg_f32(args, 0)?),
        "up" => path.set_up(vec3(args.first(), "Path.up")?),
        "points" => {
            let Some(Value::Array(items)) = args.first() else {
                return Err("Path.points: expected a list of points".into());
            };
            let points = items
                .iter()
                .map(|item| {
                    let Value::Array(values) = item else {
                        return Err("Path.points: each point is [x, y, z] or [x, y, z, roll]".into());
                    };
                    let numbers = values.iter().map(val_as_f32).collect::<Result<Vec<_>, _>>()?;
                    match numbers.as_slice() {
                        [x, y, z] => Ok([*x, *y, *z, 0.0]),
                        [x, y, z, roll] => Ok([*x, *y, *z, *roll]),
                        _ => Err("Path.points: each point is [x, y, z] or [x, y, z, roll]".into()),
                    }
                })
                .collect::<Result<Vec<_>, String>>()?;
            path.set_points(points);
        }
        "segments" => {
            let Some(Value::Array(items)) = args.first() else {
                return Err("Path.segments: expected a list of segments".into());
            };
            let segments = items.iter().map(segment).collect::<Result<Vec<_>, String>>()?;
            path.set_segments(segments);
        }
        "start" => {
            let heading = match args.get(1) {
                None | Some(Value::Null) => path.heading,
                Some(value) => val_as_f32(value)?,
            };
            path.set_start(vec3(args.first(), "Path.start")?, heading);
        }
        _ => return Err(format!("Path: unknown builder '{method}'")),
    }
    Ok(())
}

fn vec3(value: Option<&Value>, context: &str) -> Result<[f32; 3], String> {
    let Some(Value::Array(values)) = value else {
        return Err(format!("{context}: expected [x, y, z]"));
    };
    let numbers = values.iter().map(val_as_f32).collect::<Result<Vec<_>, _>>()?;
    match numbers.as_slice() {
        [x, y, z] => Ok([*x, *y, *z]),
        _ => Err(format!("{context}: expected [x, y, z]")),
    }
}

fn segment(value: &Value) -> Result<PathSegment, String> {
    match value {
        Value::Map(fields) => {
            if let Some(length) = fields.get("straight") {
                return Ok(PathSegment::Straight { length: val_as_f32(length)? });
            }
            if let Some(radius) = fields.get("arc") {
                let angle = fields
                    .get("angle")
                    .ok_or("Path.segments: an arc needs an angle")?;
                return Ok(PathSegment::Arc { radius: val_as_f32(radius)?, angle: val_as_f32(angle)? });
            }
            Err("Path.segments: expected { straight = m } or { arc = radius angle = a }".into())
        }
        Value::Array(values) => {
            let numbers = values.iter().map(val_as_f32).collect::<Result<Vec<_>, _>>()?;
            match numbers.as_slice() {
                [length] => Ok(PathSegment::Straight { length: *length }),
                [radius, angle] => Ok(PathSegment::Arc { radius: *radius, angle: *angle }),
                _ => Err("Path.segments: expected [length] or [radius, angle]".into()),
            }
        }
        _ => Err("Path.segments: expected a table or a list per segment".into()),
    }
}
