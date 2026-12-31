//! Replicated object authoring bindings.
use super::{ComponentId, Value, World, arg_bool, arg_str};
use crate::engine::ecs::component::{
    ReplicatedComponent, ReplicatedPhysics, ReplicationScopeComponent,
};
use std::collections::HashMap;

pub(super) fn create(
    world: &mut World,
    ty: &str,
    ctor: Option<&str>,
    args: &[Value],
) -> Result<ComponentId, String> {
    match (ty, ctor) {
        ("ReplicationScope", None) => {
            Ok(world.add_component(ReplicationScopeComponent::default()))
        }
        ("ReplicationScope", Some(method)) => {
            Err(format!("ReplicationScope: unknown constructor '{method}'"))
        }
        ("Replicated", Some("id")) => {
            let id = arg_str(args, 0)?;
            if id.is_empty() {
                return Err("Replicated.id must not be empty".into());
            }
            Ok(world.add_component(ReplicatedComponent::new(id)))
        }
        _ => Err("Replicated.id(\"...\") expects the id every machine knows the object by".into()),
    }
}

/// Builder calls on `Replicated`.
pub(super) fn apply(
    world: &mut World,
    id: ComponentId,
    method: &str,
    args: &[Value],
) -> Result<(), String> {
    let replicated = world
        .get_component_by_id_as_mut::<ReplicatedComponent>(id)
        .ok_or("not a Replicated component")?;
    match method {
        "physics" => {
            replicated.physics = ReplicatedPhysics::parse(arg_str(args, 0)?)
                .ok_or("Replicated.physics expects 'engine' or 'script'")?
        }
        "enabled" => replicated.enabled = arg_bool(args, 0)?,
        "claimable" => replicated.claimable = arg_bool(args, 0)?,
        _ => return Err(format!("Replicated: unknown builder '{method}'")),
    }
    Ok(())
}

pub(crate) const METHODS: &[&str] = &["claim", "set_enabled", "set_claimable", "is_mine", "owner"];
pub(crate) const SCOPE_METHODS: &[&str] = &["objects"];

pub(crate) fn call(
    world: &mut World,
    id: ComponentId,
    method: &str,
    args: &[Value],
) -> Result<Value, String> {
    let no_args = || {
        args.is_empty()
            .then_some(())
            .ok_or_else(|| format!("{method}(): expected no arguments"))
    };
    if let Some(scope) = world.get_component_by_id_as::<ReplicationScopeComponent>(id) {
        no_args()?;
        return match method {
            "objects" => Ok(Value::Array(
                scope
                    .objects
                    .iter()
                    .map(|(name, target)| {
                        Value::Map(HashMap::from([
                            ("id".to_string(), Value::String(name.clone())),
                            (
                                "target".to_string(),
                                Value::ComponentObject {
                                    id: *target,
                                    component_type: "transform".into(),
                                },
                            ),
                        ]))
                    })
                    .collect(),
            )),
            _ => Err(format!("ReplicationScope: unknown method '{method}'")),
        };
    }
    let replicated = world
        .get_component_by_id_as_mut::<ReplicatedComponent>(id)
        .ok_or_else(|| format!("{method}(): not a Replicated component"))?;
    match method {
        // Only stored: the system takes it over on its next pass.
        "claim" => {
            no_args()?;
            replicated.claim_requested = !replicated.is_mine;
            Ok(Value::Null)
        }
        "set_enabled" => {
            replicated.enabled = arg_bool(args, 0)?;
            Ok(Value::Null)
        }
        "set_claimable" => {
            replicated.claimable = arg_bool(args, 0)?;
            Ok(Value::Null)
        }
        "is_mine" => no_args().map(|_| Value::Bool(replicated.is_mine)),
        "owner" => no_args().map(|_| {
            replicated
                .owner
                .map_or(Value::Null, |owner| Value::Number(owner as f64))
        }),
        _ => Err(format!("Replicated: unknown method '{method}'")),
    }
}
