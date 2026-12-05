use crate::engine::ecs::component::{
    AvatarControlComponent, CameraXRComponent, ControllerHand, GLTFComponent, InputXRComponent,
    InputXRGamepadComponent, XRHandComponent,
};
use crate::engine::ecs::{ComponentId, World};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct EmoteRig {
    pub avatar: ComponentId,
    pub model: ComponentId,
    pub input: ComponentId,
}

#[derive(Debug, Default)]
pub(super) struct EmoteRigCache {
    revision: Option<(ComponentId, u64)>,
    rig: Option<EmoteRig>,
    gamepads: Vec<ComponentId>,
    hands: Vec<ComponentId>,
    supported_model: Option<(ComponentId, bool)>,
}

pub(super) fn ancestor<T: 'static>(world: &World, mut id: ComponentId) -> Option<ComponentId> {
    loop {
        if world.get_component_by_id_as::<T>(id).is_some() {
            return Some(id);
        }
        id = world.parent_of(id)?;
    }
}

impl EmoteRigCache {
    pub(super) fn resolve(&mut self, world: &World, camera: ComponentId) -> Option<EmoteRig> {
        let key = (camera, world.query_revision());
        if self.revision != Some(key) {
            self.revision = Some(key);
            self.discover(world, camera);
        }
        let rig = self.rig?;
        if self.gamepads.iter().any(|&id| {
            world
                .get_component_by_id_as::<InputXRGamepadComponent>(id)
                .is_some_and(|pad| !pad.enabled || !pad.emote_wheel_enabled)
        }) || self.hands.iter().any(|&id| {
            world
                .get_component_by_id_as::<XRHandComponent>(id)
                .is_some_and(|hand| {
                    !hand.externally_driven
                        && (!hand.emote_wheel_enabled
                            || (hand.hand == ControllerHand::Right && !hand.enabled))
                })
        }) {
            return None;
        }

        let model = world.get_component_by_id_as::<GLTFComponent>(rig.model)?;
        if !model.spawned {
            return None;
        }
        if self
            .supported_model
            .is_none_or(|(model, _)| model != rig.model)
        {
            const LABELS: [&str; 6] = [
                "Fcl_ALL_Joy",
                "Fcl_ALL_Fun",
                "Fcl_ALL_Surprised",
                "Fcl_ALL_Neutral",
                "Fcl_ALL_Sorrow",
                "Fcl_ALL_Angry",
            ];
            let supported = LABELS.iter().all(|label| {
                model
                    .morph_targets
                    .iter()
                    .any(|target| target.label.as_deref() == Some(*label))
            });
            self.supported_model = Some((rig.model, supported));
        }
        self.supported_model
            .filter(|&(_, supported)| supported)
            .map(|_| rig)
    }

    fn discover(&mut self, world: &World, camera: ComponentId) {
        self.rig = None;
        self.gamepads.clear();
        self.hands.clear();
        let Some(avatar) = world
            .get_component_by_id_as::<CameraXRComponent>(camera)
            .and_then(|camera| camera.avatar_view_owner)
            .or_else(|| ancestor::<AvatarControlComponent>(world, camera))
        else {
            return;
        };
        let Some(input) = ancestor::<InputXRComponent>(world, avatar) else {
            return;
        };
        let mut model = ancestor::<GLTFComponent>(world, camera);
        for id in world.owned_subtree(input) {
            if world
                .get_component_by_id_as::<InputXRGamepadComponent>(id)
                .is_some()
                && ancestor::<InputXRComponent>(world, id) == Some(input)
            {
                self.gamepads.push(id);
            }
            if world
                .get_component_by_id_as::<XRHandComponent>(id)
                .is_some()
                && ancestor::<InputXRComponent>(world, id) == Some(input)
            {
                self.hands.push(id);
            }
            if model.is_none()
                && world.get_component_by_id_as::<GLTFComponent>(id).is_some()
                && ancestor::<AvatarControlComponent>(world, id) == Some(avatar)
            {
                model = Some(id);
            }
        }
        self.rig = model.map(|model| EmoteRig {
            avatar,
            model,
            input,
        });
    }
}
