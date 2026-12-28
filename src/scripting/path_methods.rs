//! Script methods on a live Path (docs/task/path-and-path-constraint.md).
//! Frames are `[position, quaternion]` in the path's frame (its nearest
//! transform's coordinates), ready for `T.position(...).rotation_quat(...)`.

use std::collections::HashMap;

use crate::engine::ecs::component::PathComponent;
use crate::engine::ecs::{ComponentId, World};
use crate::scripting::object::Value;

/// Handle a PathConstraint method; `None` for anything else.
pub(crate) fn invoke_constraint(
    world: &mut World,
    id: ComponentId,
    component_type: &str,
    method: &str,
    args: &[Value],
) -> Option<Result<Value, String>> {
    use crate::engine::ecs::component::{PathCommand, PathConstraintComponent};
    if !matches!(component_type, "PathConstraint" | "path_constraint")
        || !CONSTRAINT_METHODS.contains(&method)
    {
        return None;
    }
    let result = (|| {
        let constraint = world
            .get_component_by_id_as_mut::<PathConstraintComponent>(id)
            .ok_or("PathConstraint: not a path constraint")?;
        Ok(match method {
            "s" => Value::Number(constraint.s),
            "speed" => Value::Number(f64::from(constraint.speed)),
            "velocity" => Value::Number(f64::from(constraint.speed * constraint.direction)),
            "arrived" => Value::Bool(constraint.arrived),
            "go_to" => {
                constraint.command(PathCommand::GoTo(f64::from(number(args, 0, method)?)));
                Value::Null
            }
            "run" => {
                constraint.command(PathCommand::Run(number(args, 0, method)?));
                Value::Null
            }
            "hold" => {
                constraint.command(PathCommand::Hold);
                Value::Null
            }
            "set_s" => {
                constraint.s = f64::from(number(args, 0, method)?);
                Value::Null
            }
            "set_speed" => {
                constraint.speed = number(args, 0, method)?.abs();
                Value::Null
            }
            "set_velocity" => {
                let velocity = number(args, 0, method)?;
                constraint.speed = velocity.abs();
                if velocity != 0.0 {
                    constraint.direction = velocity.signum();
                }
                Value::Null
            }
            "set_max_speed" => {
                constraint.max_speed = number(args, 0, method)?.max(0.0);
                Value::Null
            }
            _ => return Err(format!("PathConstraint: unknown method '{method}'")),
        })
    })();
    Some(result)
}

pub(crate) const CONSTRAINT_METHODS: &[&str] = &[
    "s",
    "speed",
    "velocity",
    "arrived",
    "go_to",
    "run",
    "hold",
    "set_s",
    "set_speed",
    "set_velocity",
    "set_max_speed",
];

/// Handle a Path method; `None` for anything else.
pub(crate) fn invoke(
    world: &mut World,
    id: ComponentId,
    component_type: &str,
    method: &str,
    args: &[Value],
) -> Option<Result<Value, String>> {
    if !matches!(component_type, "Path" | "path")
        || !matches!(
            method,
            "length" | "sample_count" | "frame" | "frame_at_t" | "sample" | "frames" | "closest"
        )
    {
        return None;
    }
    Some(path_method(world, id, method, args))
}

fn number(args: &[Value], index: usize, method: &str) -> Result<f32, String> {
    match args.get(index) {
        Some(Value::Number(n)) => Ok(*n as f32),
        other => Err(format!("Path.{method}: argument {index} should be a number, got {other:?}")),
    }
}

fn list(values: &[f32]) -> Value {
    Value::Array(values.iter().map(|v| Value::Number(f64::from(*v))).collect())
}

fn frame_value(frame: ([f32; 3], [f32; 4])) -> Value {
    Value::Array(vec![list(&frame.0), list(&frame.1)])
}

fn path_method(world: &mut World, id: ComponentId, method: &str, args: &[Value]) -> Result<Value, String> {
    let path = world
        .get_component_by_id_as_mut::<PathComponent>(id)
        .ok_or("Path: not a path")?;
    let samples = path.samples();
    match method {
        "length" => Ok(Value::Number(f64::from(samples.length))),
        "sample_count" => Ok(Value::Number(samples.len() as f64)),
        "frame" => Ok(frame_value(samples.frame(number(args, 0, method)?))),
        "frame_at_t" => Ok(frame_value(samples.frame(number(args, 0, method)? * samples.length))),
        "sample" => {
            let i = number(args, 0, method)?;
            if !(i >= 0.0) || i as usize >= samples.len() {
                return Err(format!("Path.sample: index {i} out of 0..{}", samples.len()));
            }
            let i = i as usize;
            Ok(frame_value((samples.positions[i], samples.rotations[i])))
        }
        "frames" => {
            let from = number(args, 0, method)?;
            let to = number(args, 1, method)?;
            let every = number(args, 2, method)?;
            if !(every > 0.0) {
                return Err("Path.frames: every must be positive".into());
            }
            let count = ((to - from) / every).floor().max(-1.0) as i64 + 1;
            if count > 1_000_000 {
                return Err(format!("Path.frames: {count} frames is too many"));
            }
            Ok(Value::Array(
                (0..count.max(0))
                    .map(|k| frame_value(samples.frame(from + k as f32 * every)))
                    .collect(),
            ))
        }
        "closest" => {
            let Some(Value::Array(values)) = args.first() else {
                return Err("Path.closest: expected [x, y, z]".into());
            };
            let point: Vec<f32> = values
                .iter()
                .map(|v| match v {
                    Value::Number(n) => Ok(*n as f32),
                    other => Err(format!("Path.closest: expected numbers, got {other:?}")),
                })
                .collect::<Result<_, String>>()?;
            let [x, y, z] = point.as_slice() else {
                return Err("Path.closest: expected [x, y, z]".into());
            };
            let closest = samples.closest([*x, *y, *z]);
            Ok(Value::Map(HashMap::from([
                ("s".into(), Value::Number(f64::from(closest.s))),
                ("position".into(), list(&closest.position)),
                ("distance".into(), Value::Number(f64::from(closest.distance))),
            ])))
        }
        _ => Err(format!("Path: unknown method '{method}'")),
    }
}
