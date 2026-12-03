use crate::engine::ecs::CommandQueue;
use crate::engine::ecs::ComponentId;
use crate::engine::ecs::SignalEmitter;
use crate::engine::ecs::World;
use crate::engine::ecs::component::{
    ColorComponent, EmissiveComponent, RendererStatsComponent, TextComponent,
};
use crate::engine::graphics::{CameraTarget, VisualWorld};

#[derive(Debug, Default)]
pub struct RendererStatsSystem;

impl RendererStatsSystem {
    pub fn tick_with_queue(
        &mut self,
        world: &mut World,
        visuals: &mut VisualWorld,
        queue: &mut CommandQueue,
        dt_sec: f32,
    ) {
        let stats_ids: Vec<ComponentId> = world
            .all_components()
            .filter(|&cid| {
                world
                    .get_component_by_id_as::<RendererStatsComponent>(cid)
                    .is_some()
            })
            .collect();

        for stats_id in stats_ids {
            let (should_update, config, subtree_ids) = {
                let Some(stats) =
                    world.get_component_by_id_as_mut::<RendererStatsComponent>(stats_id)
                else {
                    continue;
                };
                if !stats.enabled {
                    continue;
                }
                stats.accumulate_time(dt_sec);
                (
                    stats.should_update(),
                    StatsConfig::from_component(stats),
                    StatsSubtreeIds::from_component(stats),
                )
            };
            if !should_update {
                continue;
            }

            let fps = match config.target {
                CameraTarget::Window => visuals.window_frame_fps(),
                CameraTarget::Xr => visuals.xr_frame_fps().unwrap_or(0.0),
            };

            let smoothed = {
                let Some(stats) =
                    world.get_component_by_id_as_mut::<RendererStatsComponent>(stats_id)
                else {
                    continue;
                };
                stats.smooth_fps(fps)
            };

            let new_text = format_stats_text(smoothed);

            let (text_id, updated_ids) =
                ensure_stats_text_subtree(world, queue, stats_id, config, subtree_ids);

            {
                if let Some(stats) =
                    world.get_component_by_id_as_mut::<RendererStatsComponent>(stats_id)
                {
                    updated_ids.write_back(stats);
                    stats.reset_update_timer();
                }
            }

            let Some(text_id) = text_id else {
                continue;
            };

            // Avoid spamming SetText if it wouldn't change.
            let needs_update = world
                .get_component_by_id_as::<TextComponent>(text_id)
                .map(|t| t.text != new_text)
                .unwrap_or(true);

            if needs_update {
                queue.push_intent_now(
                    stats_id,
                    crate::engine::ecs::IntentValue::SetText {
                        component_id: text_id,
                        text: new_text,
                    },
                );
            }
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct StatsConfig {
    target: CameraTarget,
    color: [f32; 4],
    emissive: bool,
    sdf: Option<bool>,
}

impl StatsConfig {
    fn from_component(c: &RendererStatsComponent) -> Self {
        Self {
            target: c.target,
            color: c.color,
            emissive: c.emissive,
            sdf: c.sdf,
        }
    }
}

#[derive(Debug, Default, Clone, Copy)]
struct StatsSubtreeIds {
    text: Option<ComponentId>,
    text_color: Option<ComponentId>,
    text_emissive: Option<ComponentId>,
}

impl StatsSubtreeIds {
    fn from_component(c: &mut RendererStatsComponent) -> Self {
        let (t, c_id, e_id) = c.runtime_subtree_ids_mut();
        Self {
            text: *t,
            text_color: *c_id,
            text_emissive: *e_id,
        }
    }

    fn write_back(self, c: &mut RendererStatsComponent) {
        let (t, c_id, e_id) = c.runtime_subtree_ids_mut();
        *t = self.text;
        *c_id = self.text_color;
        *e_id = self.text_emissive;
    }
}

// Camera target selection is explicit via RendererStatsComponent.target.

// Only the number: static labels such as "fps" belong in separate text nodes
// so they are not rebuilt with it.
fn format_stats_text(fps: f32) -> String {
    if fps > 0.0 {
        format!("{fps:.1}")
    } else {
        "--".to_string()
    }
}

fn ensure_stats_text_subtree(
    world: &mut World,
    queue: &mut CommandQueue,
    stats_id: ComponentId,
    config: StatsConfig,
    mut ids: StatsSubtreeIds,
) -> (Option<ComponentId>, StatsSubtreeIds) {
    // Text.
    let text_id = match ids.text {
        Some(cid) if world.get_component_by_id_as::<TextComponent>(cid).is_some() => cid,
        _ => {
            let mut text = TextComponent::new("");
            text.sdf = config.sdf;
            let cid = world.add_component(text);
            let _ = world.add_child(stats_id, cid);
            ids.text = Some(cid);
            cid
        }
    };

    // Styling: immediate children of TextComponent.
    let has_color = match ids.text_color {
        Some(cid) => world
            .get_component_by_id_as::<ColorComponent>(cid)
            .is_some(),
        None => false,
    };
    if !has_color {
        let cid = world.add_component(ColorComponent { rgba: config.color });
        let _ = world.add_child(text_id, cid);
        ids.text_color = Some(cid);
    }
    if let Some(cid) = ids.text_color {
        if let Some(c) = world.get_component_by_id_as_mut::<ColorComponent>(cid) {
            c.rgba = config.color;
        }
    }

    let has_emissive = match ids.text_emissive {
        Some(cid) => world
            .get_component_by_id_as::<EmissiveComponent>(cid)
            .is_some(),
        None => false,
    };
    if !has_emissive {
        let cid = world.add_component(EmissiveComponent::new(if config.emissive {
            1.0
        } else {
            0.0
        }));
        let _ = world.add_child(text_id, cid);
        ids.text_emissive = Some(cid);
    }
    if let Some(cid) = ids.text_emissive {
        if let Some(e) = world.get_component_by_id_as_mut::<EmissiveComponent>(cid) {
            e.intensity = if config.emissive { 1.0 } else { 0.0 };
        }
    }

    // Initialize the whole subtree so the renderer/text system sees it.
    world.init_component_tree(text_id, queue);

    (Some(text_id), ids)
}

#[cfg(test)]
mod tests {
    use super::format_stats_text;

    #[test]
    fn renderer_stats_text_is_only_the_fps_number() {
        assert_eq!(format_stats_text(144.04), "144.0");
        assert_eq!(format_stats_text(0.0), "--");
    }
}
