//! Resolve authored LOD levels to recordings for a single playback voice.

use std::collections::hash_map::DefaultHasher;
use std::hash::{Hash, Hasher};

use crate::engine::ecs::component::{AudioClipComponent, LodComponent};
use crate::engine::ecs::{ComponentId, World};

use super::lod_system::{levels_of, pick_level};

pub(super) fn clip_asset_key(uri: &str) -> u64 {
    let mut hasher = DefaultHasher::new();
    uri.hash(&mut hasher);
    hasher.finish()
}

pub(crate) fn lod_child(world: &World, source: ComponentId) -> Option<ComponentId> {
    world.children_of(source).iter().copied().find(|&id| {
        world
            .get_component_by_id_as::<LodComponent>(id)
            .is_some_and(|lod| lod.level.is_none())
    })
}

/// The playable source that owns a recording declared inside an LOD level.
pub(crate) fn variant_owner(world: &World, clip: ComponentId) -> Option<ComponentId> {
    world.get_component_by_id_as::<AudioClipComponent>(clip)?;
    let mut lod = world.parent_of(clip)?;
    if world
        .get_component_by_id_as::<LodComponent>(lod)?
        .level
        .is_some()
    {
        lod = world.parent_of(lod)?;
    }
    let owner = world.parent_of(lod)?;
    world.get_component_by_id_as::<AudioClipComponent>(owner)?;
    (lod_child(world, owner) == Some(lod)).then_some(owner)
}

#[derive(Debug, PartialEq)]
struct ClipLodLevels {
    config: LodComponent,
    distances: Vec<f32>,
    assets: Vec<Option<u64>>,
}

#[derive(Debug)]
pub(super) struct ClipLod {
    levels: ClipLodLevels,
    level: Option<usize>,
    pub sent: Option<Option<u64>>,
}

impl ClipLod {
    pub fn compile(world: &World, source: ComponentId) -> Option<Self> {
        let clip = world.get_component_by_id_as::<AudioClipComponent>(source)?;
        let lod = lod_child(world, source)?;
        let config = *world.get_component_by_id_as::<LodComponent>(lod)?;
        let lod_levels = levels_of(world, lod);
        let recording = |children: &[ComponentId]| {
            children.iter().find_map(|&id| {
                let variant = world.get_component_by_id_as::<AudioClipComponent>(id)?;
                (!variant.uri.is_empty()).then(|| clip_asset_key(&variant.uri))
            })
        };
        let default = recording(&lod_levels.body)
            .or_else(|| (!clip.uri.is_empty()).then(|| clip_asset_key(&clip.uri)));
        let mut distances = Vec::with_capacity(lod_levels.levels.len());
        let mut assets = Vec::with_capacity(lod_levels.levels.len() + 1);
        assets.push(default);
        for (branch, distance) in lod_levels.levels {
            distances.push(distance);
            assets.push(recording(world.children_of(branch)));
        }
        Some(Self {
            levels: ClipLodLevels {
                config,
                distances,
                assets,
            },
            level: None,
            sent: None,
        })
    }

    pub fn retain_selection(&mut self, previous: &Self) {
        if self.levels == previous.levels {
            self.level = previous.level;
            self.sent = previous.sent;
        }
    }

    pub fn select(&mut self, distance: Option<f32>) -> Option<u64> {
        let levels = &self.levels;
        self.level = distance.filter(|d| d.is_finite()).map(|distance| {
            pick_level(
                &levels.config,
                &levels.distances,
                (distance - levels.config.radius).max(0.0),
                self.level,
            )
        });
        levels.assets[self.level.unwrap_or(0)]
    }
}
