// Included in the renderer module. CubeCamera targets: one cube image per
// probe, filled a face at a time from the camera-capture views, and the black
// cube bound to a material's cube input until its probe has baked.

/// A probe's cube: six layers at the capture format, sampled through a cube
/// view. Recreated (and cleared black) only when the size or format changes.
struct CubeTarget {
    image: Arc<Image>,
    view: Arc<ImageView>,
}

fn cube_image(
    allocator: Arc<StandardMemoryAllocator>,
    format: Format,
    size: u32,
) -> Result<(Arc<Image>, Arc<ImageView>), Box<dyn std::error::Error>> {
    let image = Image::new(
        allocator,
        ImageCreateInfo {
            flags: vulkano::image::ImageCreateFlags::CUBE_COMPATIBLE,
            image_type: ImageType::Dim2d,
            format,
            extent: [size, size, 1],
            array_layers: 6,
            usage: ImageUsage::TRANSFER_DST | ImageUsage::SAMPLED,
            ..Default::default()
        },
        AllocationCreateInfo {
            memory_type_filter: MemoryTypeFilter::PREFER_DEVICE,
            ..Default::default()
        },
    )?;
    let view = ImageView::new(
        image.clone(),
        ImageViewCreateInfo {
            view_type: vulkano::image::view::ImageViewType::Cube,
            ..ImageViewCreateInfo::from_image(&image)
        },
    )
    .map_err(|e| -> Box<dyn std::error::Error> { format!("{e:?}").into() })?;
    Ok((image, view))
}

fn clear_cube_black(
    cbb: &mut AutoCommandBufferBuilder<vulkano::command_buffer::PrimaryAutoCommandBuffer>,
    image: Arc<Image>,
) -> Result<(), Box<dyn std::error::Error>> {
    cbb.clear_color_image(vulkano::command_buffer::ClearColorImageInfo {
        clear_value: vulkano::format::ClearColorValue::Float([0.0, 0.0, 0.0, 1.0]),
        ..vulkano::command_buffer::ClearColorImageInfo::image(image)
    })?;
    Ok(())
}

impl VulkanoState {
    /// Copy one rendered face into its layer of the probe's cube, after the
    /// face's own commands on the submission chain.
    fn publish_cube_face(
        &mut self,
        key: &str,
        layer: u32,
        src_view: Arc<ImageView>,
    ) -> Result<(), Box<dyn std::error::Error>> {
        let src = src_view.image().clone();
        let size = src.extent()[0];
        let mut cbb = AutoCommandBufferBuilder::primary(
            self.command_buffer_allocator.clone(),
            self.context.graphics_queue().queue_family_index(),
            CommandBufferUsage::OneTimeSubmit,
        )?;
        let current = self.cube_targets.get(key).filter(|target| {
            target.image.extent()[0] == size && target.image.format() == src.format()
        });
        let dst = match current {
            Some(target) => target.image.clone(),
            None => {
                // New (or resized): skipped faces must read black, not garbage.
                let (image, view) =
                    cube_image(self.context.memory_allocator().clone(), src.format(), size)?;
                clear_cube_black(&mut cbb, image.clone())?;
                self.cube_targets
                    .insert(key.to_owned(), CubeTarget { image: image.clone(), view });
                image
            }
        };
        let layers = |array_layers| vulkano::image::ImageSubresourceLayers {
            aspects: ImageAspects::COLOR,
            mip_level: 0,
            array_layers,
        };
        cbb.copy_image(CopyImageInfo {
            regions: smallvec::smallvec![vulkano::command_buffer::ImageCopy {
                src_subresource: layers(0..1),
                dst_subresource: layers(layer..layer + 1),
                extent: [size, size, 1],
                ..Default::default()
            }],
            ..CopyImageInfo::images(src, dst)
        })?;
        let device = self.context.device().clone();
        let prior = self
            .submission_future
            .take()
            .unwrap_or_else(|| sync::now(device).boxed());
        let future = chain_primary(prior, self.context.graphics_queue().clone(), cbb.build()?)?
            .then_signal_fence_and_flush()?;
        self.perf_queue_submissions += 1;
        self.submission_future = Some(future.boxed());
        Ok(())
    }

    /// The cube a material's cube input samples: its probe's, once baked,
    /// else a black cube.
    fn environment_cube(
        &mut self,
        key: Option<&str>,
    ) -> Result<Arc<ImageView>, Box<dyn std::error::Error>> {
        if let Some(target) = key.and_then(|key| self.cube_targets.get(key)) {
            return Ok(target.view.clone());
        }
        if let Some(view) = &self.black_cube {
            return Ok(view.clone());
        }
        // Once per renderer, waited on like a texture upload.
        let (image, view) = cube_image(
            self.context.memory_allocator().clone(),
            Format::R8G8B8A8_UNORM,
            1,
        )?;
        let mut cbb = AutoCommandBufferBuilder::primary(
            self.command_buffer_allocator.clone(),
            self.context.graphics_queue().queue_family_index(),
            CommandBufferUsage::OneTimeSubmit,
        )?;
        clear_cube_black(&mut cbb, image)?;
        cbb.build()?
            .execute(self.context.graphics_queue().clone())?
            .then_signal_fence_and_flush()?
            .wait(None)?;
        self.black_cube = Some(view.clone());
        Ok(view)
    }
}
