// Included in the renderer module. Static and cached-deformed surfaces reuse
// their emitted radiance in a depth-tested extraction pass.
struct CustomGpuProgram {
    definition: std::sync::Arc<crate::engine::graphics::custom_material::CustomMaterialDefinition>,
    pipeline: Arc<GraphicsPipeline>,
    transparent_pipeline: Arc<GraphicsPipeline>,
    extraction_pipeline: Option<Arc<GraphicsPipeline>>,
}

struct CustomMaterialSnapshot {
    revision: u64,
    texture: TextureHandle,
    filtering: TextureFiltering,
    view: Arc<ImageView>,
    /// The cube bound at binding 2 (definitions with a cube input).
    environment: Option<Arc<ImageView>>,
    buffer: Subbuffer<[u8]>,
    set: Arc<DescriptorSet>,
}

fn compiled_program(
    programs: &HashMap<crate::engine::graphics::MaterialHandle, Result<CustomGpuProgram, String>>,
    material: crate::engine::graphics::MaterialHandle,
) -> Option<&crate::engine::graphics::custom_material::CompiledMaterial> {
    programs
        .get(&material)
        .and_then(|program| program.as_ref().ok())
        .and_then(|program| program.definition.compiled.get())
        .and_then(|compiled| compiled.as_ref().ok())
}

impl VulkanoState {
    fn prepare_custom_programs(&mut self, visuals: &VisualWorld) {
        let mut live = std::collections::HashSet::new();
        for (_, instance) in visuals.materials.instances() {
            let Some(definition) = visuals.materials.definition(instance.definition) else {
                continue;
            };
            let Some(custom) = &definition.custom else {
                continue;
            };
            for (handle, deformed) in std::iter::once((definition.static_program, false))
                .chain(definition.deformed_program.map(|handle| (handle, true)))
            {
                live.insert(handle);
                if self.custom_programs.contains_key(&handle) {
                    continue;
                }
                let Some(compilation) = custom.compiled.get() else {
                    continue;
                };
                let result = (|| -> Result<CustomGpuProgram, String> {
                    let compiled = compilation.as_ref().map_err(Clone::clone)?;
                    if compiled.byte_size
                        > self
                            .context
                            .device()
                            .physical_device()
                            .properties()
                            .max_uniform_buffer_range as usize
                    {
                        return Err(
                            "custom uniform block exceeds this device's uniform-buffer limit"
                                .into(),
                        );
                    }
                    let shader = unsafe {
                        vulkano::shader::ShaderModule::new(
                            self.context.device().clone(),
                            vulkano::shader::ShaderModuleCreateInfo::new(&compiled.words),
                        )
                    }
                    .map_err(|e| e.to_string())?;
                    let mut create = self.custom_pipeline_template.clone();
                    use crate::engine::graphics::materials::MaterialBaseKind;
                    let vertex = match custom.base {
                        MaterialBaseKind::Billboard => {
                            Some(billboard_mesh_vs::load(self.context.device().clone()))
                        }
                        MaterialBaseKind::AxialBillboard => {
                            Some(axial_billboard_mesh_vs::load(self.context.device().clone()))
                        }
                        MaterialBaseKind::VertexLambert => {
                            Some(vertex_lambert_mesh_vs::load(self.context.device().clone()))
                        }
                        MaterialBaseKind::Splat => {
                            Some(splat_mesh_vs::load(self.context.device().clone()))
                        }
                        MaterialBaseKind::WaveGrid => {
                            Some(wave_grid_mesh_vs::load(self.context.device().clone()))
                        }
                        _ => None,
                    };
                    if let Some(vertex) = vertex {
                        create.stages[0] = PipelineShaderStageCreateInfo::new(
                            vertex
                                .map_err(|error| error.to_string())?
                                .entry_point("main")
                                .ok_or("missing material base vertex entry point")?,
                        );
                    }
                    if deformed {
                        // Reuse the existing cached-geometry ABI and vertex shader;
                        // fragment inputs and material/global descriptor layouts match.
                        let vertex = skinned_toon_mesh_vs::load(self.context.device().clone())
                            .map_err(|error| error.to_string())?;
                        create.stages[0] = PipelineShaderStageCreateInfo::new(
                            vertex
                                .entry_point("main")
                                .ok_or("missing cached-deformation entry point")?,
                        );
                        create.vertex_input_state = self
                            .pipeline_skinned_anime_mesh
                            .vertex_input_state()
                            .cloned();
                    }
                    create.stages[1] = PipelineShaderStageCreateInfo::new(
                        shader
                            .entry_point("main")
                            .ok_or("missing fragment entry point")?,
                    );
                    if custom.base == MaterialBaseKind::Splat {
                        // Additive glow commutes, so halos draw unsorted with no
                        // depth write; both pass slots get the same state.
                        create.rasterization_state = Some(RasterizationState::default());
                        create.depth_stencil_state = Some(DepthStencilState {
                            depth: Some(DepthState {
                                write_enable: false,
                                ..DepthState::simple()
                            }),
                            ..Default::default()
                        });
                        create.color_blend_state = Some(ColorBlendState::with_attachment_states(
                            1,
                            ColorBlendAttachmentState {
                                blend: Some(AttachmentBlend {
                                    src_color_blend_factor: BlendFactor::One,
                                    dst_color_blend_factor: BlendFactor::One,
                                    color_blend_op: BlendOp::Add,
                                    src_alpha_blend_factor: BlendFactor::Zero,
                                    dst_alpha_blend_factor: BlendFactor::One,
                                    alpha_blend_op: BlendOp::Add,
                                }),
                                color_write_enable: true,
                                color_write_mask: ColorComponents::all(),
                            },
                        ));
                    }
                    let pipeline =
                        GraphicsPipeline::new(self.context.device().clone(), None, create.clone())
                            .map_err(|e| e.to_string())?;
                    let mut transparent_create = create.clone();
                    transparent_create.rasterization_state = Some(RasterizationState::default());
                    transparent_create.depth_stencil_state = Some(DepthStencilState {
                        depth: Some(DepthState {
                            write_enable: false,
                            ..DepthState::simple()
                        }),
                        ..Default::default()
                    });
                    let transparent_pipeline = GraphicsPipeline::new(
                        self.context.device().clone(),
                        None,
                        transparent_create,
                    )
                    .map_err(|e| e.to_string())?;
                    let extraction_pipeline =
                        if definition.capabilities.supports_emission_extraction() {
                            // Reuse exactly the same program and descriptor revision. Equal
                            // depth admits the visible surface without overwriting scene depth.
                            create.depth_stencil_state = Some(DepthStencilState {
                                depth: Some(DepthState {
                                    write_enable: false,
                                    compare_op: CompareOp::LessOrEqual,
                                    ..DepthState::simple()
                                }),
                                ..Default::default()
                            });
                            Some(
                                GraphicsPipeline::new(self.context.device().clone(), None, create)
                                    .map_err(|e| e.to_string())?,
                            )
                        } else {
                            None
                        };
                    Ok(CustomGpuProgram {
                        definition: custom.clone(),
                        pipeline,
                        transparent_pipeline,
                        extraction_pipeline,
                    })
                })();
                if let Err(error) = &result {
                    eprintln!("[Material pipeline] {}: {error}", custom.fragment_uri);
                }
                self.custom_programs.insert(handle, result);
            }
        }
        self.custom_programs
            .retain(|handle, _| live.contains(handle));
    }

    fn custom_material_set(
        &mut self,
        id: crate::engine::graphics::materials::MaterialInstanceId,
        material: crate::engine::graphics::MaterialHandle,
        texture: TextureHandle,
        filtering: TextureFiltering,
    ) -> Result<Option<Arc<DescriptorSet>>, Box<dyn std::error::Error>> {
        let wants_cube = compiled_program(&self.custom_programs, material)
            .ok_or("custom program not compiled")?
            .descriptor_bindings
            .contains(&(1, 2));
        // Looked up first: a first use creates the black cube.
        let environment = if wants_cube {
            let key = self
                .material_instances
                .get(id)
                .ok_or("stale custom material instance")?
                .record
                .environment
                .clone();
            Some(self.environment_cube(key.as_deref())?)
        } else {
            None
        };
        let compiled =
            compiled_program(&self.custom_programs, material).ok_or("custom program not compiled")?;
        let view = self
            .textures
            .get(&texture)
            .ok_or("missing custom material texture")?
            .view
            .clone();
        let sampler = self.sampler_for(filtering).clone();
        let same_environment = |slot: &CustomMaterialSnapshot| match (&slot.environment, &environment) {
            (Some(a), Some(b)) => Arc::ptr_eq(a, b),
            (None, None) => true,
            _ => false,
        };
        let cube_sampler = self.sampler_linear.clone();
        let writes = |buffer: &Subbuffer<[u8]>| {
            let mut writes = vec![
                WriteDescriptorSet::buffer(0, buffer.clone()),
                WriteDescriptorSet::image_view_sampler(1, view.clone(), sampler.clone()),
            ];
            if let Some(cube) = &environment {
                writes.push(WriteDescriptorSet::image_view_sampler(2, cube.clone(), cube_sampler.clone()));
            }
            writes
        };
        let entry = self
            .material_instances
            .get_mut(id)
            .ok_or("stale custom material instance")?;
        let revision = entry.record.revision;
        let key = (texture, filtering);
        if entry.custom_snapshots.get(&key).is_none() {
            entry.custom_snapshots.insert(key, Vec::new());
        }
        let slots = entry
            .custom_snapshots
            .get_mut(&key)
            .expect("binding inserted");
        if let Some(slot) = slots.iter().find(|slot| {
            slot.revision == revision
                && slot.texture == texture
                && slot.filtering == filtering
                && Arc::ptr_eq(&slot.view, &view)
                && same_environment(*slot)
        }) {
            self.material_upload_stats.snapshot_reuses += 1;
            return Ok(Some(slot.set.clone()));
        }
        let bytes = compiled.pack(&entry.record.values)?;
        if let Some(slot) = slots.iter_mut().find(|slot| {
            slot.texture == texture
                && slot.filtering == filtering
                && Arc::strong_count(&slot.set) == 1
        }) {
            slot.buffer.write()?.copy_from_slice(&bytes);
            if !Arc::ptr_eq(&slot.view, &view) || !same_environment(&*slot) {
                slot.set = DescriptorSet::new(
                    self.descriptor_set_allocator.clone(),
                    self.set_layouts.material.clone(),
                    writes(&slot.buffer),
                    [],
                )?;
                slot.view = view.clone();
                slot.environment = environment.clone();
            }
            slot.revision = revision;
            self.material_upload_stats.uploads += 1;
            return Ok(Some(slot.set.clone()));
        }
        if slots.len() == MATERIAL_SNAPSHOT_LIMIT {
            return Err("all custom material snapshots are retained by command buffers".into());
        }
        let buffer = Buffer::from_iter(
            self.context.memory_allocator().clone(),
            BufferCreateInfo {
                usage: BufferUsage::UNIFORM_BUFFER,
                ..Default::default()
            },
            AllocationCreateInfo {
                memory_type_filter: MemoryTypeFilter::PREFER_HOST
                    | MemoryTypeFilter::HOST_SEQUENTIAL_WRITE,
                ..Default::default()
            },
            bytes,
        )?;
        let set = DescriptorSet::new(
            self.descriptor_set_allocator.clone(),
            self.set_layouts.material.clone(),
            writes(&buffer),
            [],
        )?;
        slots.push(CustomMaterialSnapshot {
            revision,
            texture,
            filtering,
            view: view.clone(),
            environment,
            buffer,
            set: set.clone(),
        });
        self.material_upload_stats.allocations += 1;
        self.material_upload_stats.uploads += 1;
        Ok(Some(set))
    }
}

#[cfg(test)]
mod custom_snapshot_tests {
    include!(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/src/engine/graphics/vulkano_custom_material_snapshot_tests.rs"
    ));
}
