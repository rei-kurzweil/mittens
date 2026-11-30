//! `Actor`, `Player` and `Agent` authoring and methods. All three create an
//! `ActorComponent` (docs/task/actors-and-agents.md).
use super::{ComponentId, Value, World, arg_str, arg_u32};
use crate::engine::ecs::component::actor::ACTOR_CHANGED;
use crate::engine::ecs::component::{ActorComponent, ActorKind, ActorRole};
use crate::engine::ecs::{EventSignal, SignalEmitter};
use crate::scripting::host::MittensHost;
use meow_meow_script as mms;

pub(super) fn create(
    world: &mut World,
    ty: &str,
    ctor: Option<&str>,
    args: &[Value],
) -> Result<ComponentId, String> {
    let no_args = |name: &str| {
        args.is_empty()
            .then_some(())
            .ok_or_else(|| format!("{ty}.{name}(): expected no arguments"))
    };
    let actor = match (ty, ctor) {
        ("Player", Some("local")) => no_args("local").map(|_| ActorComponent::player())?,
        ("Agent", Some("script")) => no_args("script").map(|_| ActorComponent::script_agent())?,
        ("Actor", Some("replica")) => ActorComponent::replica(arg_u32(args, 0)?),
        ("Player", _) => ActorComponent::player(),
        ("Agent", _) => ActorComponent::script_agent(),
        ("Actor", _) => ActorComponent::new(ActorKind::Actor),
        _ => unreachable!(),
    };
    let id = world.add_component(actor);
    // Any other first call is a builder (`Player.label("x")`).
    if let Some(method) = ctor
        && !matches!(method, "local" | "script" | "replica")
        && let Err(error) = apply(world, id, method, args)
    {
        let _ = world.remove_component_subtree(id);
        return Err(error);
    }
    Ok(id)
}

/// Builder calls; they set fields before the actor is registered, so they
/// push no `ActorChanged`.
pub(super) fn apply(
    world: &mut World,
    id: ComponentId,
    method: &str,
    args: &[Value],
) -> Result<(), String> {
    let actor = world
        .get_component_by_id_as_mut::<ActorComponent>(id)
        .ok_or("not an Actor component")?;
    match method {
        "label" => actor.label = arg_str(args, 0)?.to_string(),
        "avatar" => actor.avatar = arg_str(args, 0)?.to_string(),
        "order" => actor.order = arg_u32(args, 0)?,
        // Restores the avatar saved under the key, so it goes after avatar().
        "remember" => {
            let key = arg_str(args, 0)?.to_string();
            if let Some(avatar) = crate::engine::actor_avatars::remembered(&key) {
                actor.avatar = avatar;
            }
            actor.remember = Some(key);
        }
        "represents" => {
            let text = arg_str(args, 0)?;
            let role = ActorRole::parse(text)
                .ok_or_else(|| format!("represents(): expected actor, player or agent, got '{text}'"))?;
            actor.set_represents(role)?;
        }
        _ => return Err(format!("Actor: unknown builder '{method}'")),
    }
    Ok(())
}

/// Methods on an actor handle. Label and avatar changes push an
/// `ActorChanged` `DataEvent` scoped to the actor, which `on(actor, ...)`
/// and `on_global("DataEvent", ...)` handlers receive.
pub(crate) fn invoke(
    world: &mut World,
    emit: &mut dyn SignalEmitter,
    id: ComponentId,
    method: &str,
    args: &[mms::Value],
) -> Result<mms::Value, String> {
    let body_value = |world: &World, body: Option<ComponentId>| {
        body.and_then(|body| {
            let component_type = world.component_name(body)?.to_owned();
            Some(mms::Value::ComponentObject {
                id: MittensHost::component_handle(body),
                component_type,
            })
        })
        .unwrap_or(mms::Value::Null)
    };
    let text = |index: usize| match args.get(index) {
        Some(mms::Value::String(text)) => Ok(text.as_str()),
        _ => Err(format!("{method}(): expected a string")),
    };
    let actor = world
        .get_component_by_id_as_mut::<ActorComponent>(id)
        .ok_or("stale actor: the Actor was removed")?;
    let changed = match method {
        "label" => return Ok(mms::Value::String(actor.label.clone())),
        "avatar" => return Ok(mms::Value::String(actor.avatar.clone())),
        "kind" => return Ok(mms::Value::String(actor.kind_name().into())),
        "represents" => return Ok(mms::Value::String(actor.role().as_str().into())),
        "order" => return Ok(mms::Value::Number(actor.order as f64)),
        "peer" => {
            return Ok(actor
                .peer()
                .map_or(mms::Value::Null, |peer| mms::Value::Number(peer as f64)));
        }
        "set_label" => actor.set_label(text(0)?),
        "set_avatar" => {
            let changed = actor.set_avatar(text(0)?);
            if changed && let Some(key) = &actor.remember {
                crate::engine::actor_avatars::remember(key, &actor.avatar);
            }
            changed
        }
        "set_body" => {
            actor.body = match args.first() {
                Some(mms::Value::ComponentObject { id, .. }) => Some(MittensHost::component_id(*id)),
                Some(mms::Value::Null) => None,
                _ => return Err("set_body(): expected a component or null".into()),
            };
            return Ok(mms::Value::Null);
        }
        "body" => {
            let body = actor.body;
            return Ok(body_value(world, body));
        }
        _ => return Err(format!("unknown method '{method}'")),
    };
    if changed {
        emit.push_event(
            id,
            EventSignal::DataEvent {
                name: ACTOR_CHANGED.into(),
                payload: Some(id),
            },
        );
    }
    Ok(mms::Value::Null)
}
