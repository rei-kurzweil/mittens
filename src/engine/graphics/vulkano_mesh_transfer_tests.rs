use super::*;
use vulkano::command_buffer::CopyImageToBufferInfo;

const EXTENT: [u32; 2] = [16, 16];
const RED: [u8; 4] = [0, 0, 255, 255];
const CLEAR: [u8; 4] = [255, 0, 0, 255];

/// Two quads, the left and right halves of the screen, drawn in frames that
/// follow each other without waiting: a mesh's indices are replaced between
/// them while the frame before may still be reading the buffer.
#[test]
#[ignore = "requires Vulkan; overwrites a mesh between frames and reads the pixels back"]
fn a_mesh_is_overwritten_between_frames_that_draw_it() -> Result<(), Box<dyn std::error::Error>> {
    let context = RendererContext::new(None, None, None)?;
    let format = Format::B8G8R8A8_UNORM;
    let mut renderer =
        VulkanoState::new(context.clone(), RendererOutput::Xr(format), MsaaMode::Off)?;
    let mut visuals = VisualWorld::new();
    let identity = Transform::default();
    visuals.set_xr_camera(vec![
        CameraData { view: identity.model, proj: identity.model, transform: identity };
        2
    ]);
    visuals.set_clear_color([0.0, 0.0, 1.0, 1.0]);

    let quad = MeshFactory::quad_2d();
    let half = |offset: f32| {
        quad.vertices.iter().copied().map(move |mut vertex| {
            vertex.pos = [vertex.pos[0] + offset, vertex.pos[1] * 2.0, vertex.pos[2]];
            vertex
        })
    };
    let count = quad.indices_u32.len();
    let right = quad.vertices.len() as u32;
    let mut both = CpuMesh::new(half(-0.5).chain(half(0.5)).collect(), quad.indices_u32.clone());
    both.indices_u32.extend(quad.indices_u32.iter().map(|index| index + right));
    let (shared, own) = (MeshHandle(0), MeshHandle(1));
    renderer.upload_mesh(shared, &both)?;
    let instance = visuals.register(
        crate::engine::ecs::ComponentId::default(),
        GpuRenderable::new(shared, MaterialHandle::UNLIT_MESH),
        identity,
        [1.0, 0.0, 0.0, 1.0],
        1.0,
        false,
        false,
        false,
        false,
        false,
        0.0,
        None,
        3.0,
    );

    let mut outputs = Vec::new();
    for frame in 0..5 {
        let mesh = match frame {
            0 => shared,
            1 => {
                let mut indices = both.indices_u32.clone();
                indices[..count].fill(0);
                renderer.upload_mesh_indices(own, shared, &indices)?;
                own
            }
            2 => own,
            3 => {
                renderer.write_mesh_indices(own, 0, &both.indices_u32[..count])?;
                renderer.write_mesh_indices(own, count, &vec![right; count])?;
                own
            }
            _ => shared,
        };
        visuals.update(instance, GpuRenderable::new(mesh, MaterialHandle::UNLIT_MESH), identity);
        let output = Image::new(
            context.memory_allocator().clone(),
            ImageCreateInfo {
                image_type: ImageType::Dim2d,
                format,
                extent: [EXTENT[0], EXTENT[1], 1],
                usage: ImageUsage::COLOR_ATTACHMENT | ImageUsage::TRANSFER_SRC,
                ..Default::default()
            },
            Default::default(),
        )?;
        let view = ImageView::new_default(output.clone())?;
        renderer.submit_xr_eye_to_view(&mut visuals, 0, EXTENT, 2, view)?;
        outputs.push(output);
    }

    let mut commands = AutoCommandBufferBuilder::primary(
        renderer.command_buffer_allocator.clone(),
        context.graphics_queue().queue_family_index(),
        CommandBufferUsage::OneTimeSubmit,
    )?;
    let mut readbacks = Vec::new();
    for output in outputs {
        let readback = Buffer::new_slice::<u8>(
            context.memory_allocator().clone(),
            BufferCreateInfo {
                usage: BufferUsage::TRANSFER_DST,
                ..Default::default()
            },
            AllocationCreateInfo {
                memory_type_filter: MemoryTypeFilter::PREFER_HOST
                    | MemoryTypeFilter::HOST_RANDOM_ACCESS,
                ..Default::default()
            },
            DeviceSize::from(EXTENT[0] * EXTENT[1] * 4),
        )?;
        commands
            .copy_image_to_buffer(CopyImageToBufferInfo::image_buffer(output, readback.clone()))?;
        readbacks.push(readback);
    }
    let prior = renderer.submission_future.take().unwrap();
    let done = chain_primary(prior, context.graphics_queue().clone(), commands.build()?)?
        .then_signal_fence_and_flush()?;
    done.wait(None)?;
    renderer.submission_future = Some(done.boxed());

    let expected = [[RED, RED], [CLEAR, RED], [CLEAR, RED], [RED, CLEAR], [RED, RED]];
    for (frame, (readback, halves)) in readbacks.iter().zip(expected).enumerate() {
        let pixels = readback.read()?;
        for (x, colour) in [4, 12].into_iter().zip(halves) {
            let at = (8 * EXTENT[0] as usize + x) * 4;
            assert_eq!(&pixels[at..at + 4], &colour, "frame {frame}, pixel {x}");
        }
    }
    Ok(())
}
