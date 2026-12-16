use super::*;
use crate::engine::ecs::component::{AudioClipComponent, Component};
use crate::engine::ecs::system::audio_system_fundsp::render_buffer;
use crate::engine::ecs::{CommandQueue, RxWorld};
use crate::scripting::runner::RuntimeSpecSession;

#[test]
fn audio_clip_lod_uses_one_voice_and_latches_the_asset_at_playback() {
    let mut world = World::default();
    let mut rx_world = RxWorld::default();
    let mut commands = CommandQueue::new();
    RuntimeSpecSession::start_at_path(
        r#"
        T {
            name = "ears"
            AudioObserver { name = "listener" }
        }
        let sound = AudioClip {
            name = "sound"
            LOD {
                AudioClip.wav("assets/audio/damage.wav") { name = "near" }
                LOD.level(15) { AudioClip.wav("assets/audio/shield_damage.wav") { name = "far" } }
                LOD.level(40) {}
            }
        };
        T {
            AudioOutput {
                name = "output"
                sound;
            }
        }
        "#,
        "examples/audio-clip-lod-test.mms",
        &mut world,
        &mut rx_world,
        None,
        &mut commands,
    )
    .unwrap();
    let [ears, listener, output, sound, near, far] =
        ["ears", "listener", "output", "sound", "near", "far"].map(|label| {
            world
                .all_components()
                .find(|&id| world.component_label(id) == Some(label))
                .unwrap()
        });
    let clip = world
        .get_component_by_id_as::<AudioClipComponent>(sound)
        .unwrap();
    assert!(clip.requires_lod());
    assert!(clip.to_mms_ast(&world).constructors.is_empty());
    assert_eq!(variant_owner(&world, near), Some(sound));
    assert_eq!(variant_owner(&world, far), Some(sound));

    let (mut tx, mut rx) = rtrb::RingBuffer::new(32);
    let assets = [near, far].map(|id| {
        clip_asset_key(
            &world
                .get_component_by_id_as::<AudioClipComponent>(id)
                .unwrap()
                .uri,
        )
    });
    for (asset_key, sample) in assets.into_iter().zip([0.5, -0.5]) {
        tx.push(AudioQueueItem::UploadClip {
            asset_key,
            samples: Arc::new(vec![sample; 8_192]),
            channels: 1,
            sample_rate: 48_000,
        })
        .unwrap();
    }
    let mut audio = AudioSystem::new();
    audio.audio_tx = Some(tx);
    audio.outputs.push(output);
    audio.register_audio_output(&mut world, listener);
    audio.register_audio_clip(&mut world, sound);
    audio.register_audio_clip(&mut world, near);
    audio.register_audio_clip(&mut world, far);
    audio.rebuild_dirty_audio_graphs(&world);
    audio.update_spatial(&world);

    let clock = Arc::new(AudioClockState {
        frames_played: AtomicU64::new(0),
        sample_rate_hz: 48_000,
    });
    let mut rt = AudioRtLocalState::default();
    let mut synth = SynthRtState::default();
    let mut render = |synth: &mut SynthRtState| {
        let mut buffer = [0.0; 256];
        render_buffer(
            &mut buffer,
            1,
            48_000,
            48_000.0,
            &clock,
            &mut rx,
            &mut rt,
            synth,
            |sample| sample,
        );
        buffer[255]
    };

    let key = sound.data().as_ffi();
    audio.schedule_audio_op(sound, 0.0, AudioOp::SetEnabled(true));
    assert!(render(&mut synth) > 0.0);
    assert_eq!(synth.clip_instances.len(), 1);
    assert_eq!(synth.clip_instances[&key].active_asset, Some(assets[0]));

    // Schedule while near. Move the observer before the scheduled start.
    audio.schedule_audio_op(sound, 0.025, AudioOp::SetEnabled(true));
    let mut matrix = TransformSystem::world_model(&world, ears).unwrap();
    matrix[3][2] = 16.0;
    assert!(TransformSystem::set_cached_world(&mut world, ears, matrix));
    audio.update_spatial(&world);
    assert!(render(&mut synth) > 0.0);
    assert_eq!(synth.clip_instances[&key].selected_asset, Some(assets[1]));
    assert_eq!(synth.clip_instances[&key].active_asset, Some(assets[0]));
    assert!(render(&mut synth) < 0.0);
    assert_eq!(synth.clip_instances[&key].active_asset, Some(assets[1]));

    matrix[3][2] = 43.0;
    assert!(TransformSystem::set_cached_world(&mut world, ears, matrix));
    audio.update_spatial(&world);
    audio.schedule_audio_op(sound, 0.0, AudioOp::SetEnabled(true));
    render(&mut synth);
    assert_eq!(synth.clip_instances[&key].selected_asset, None);
    assert_eq!(synth.clip_instances[&key].active_asset, Some(assets[1]));
}
