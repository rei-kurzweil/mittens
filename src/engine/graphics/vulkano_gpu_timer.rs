// Live GPU timing for Performance.get_timings_per_frame(): a timestamp before
// and after each view's commands, in small command buffers of their own so
// retained scene commands stay reusable. Both are written at the bottom of
// the pipe, so a span is the time from the queue's earlier work finishing
// to this view's finishing: its busy time when the GPU is the bottleneck,
// and no overlap between views. A pair is read back without waiting when
// it comes round again, SPANS views later (several frames); an unready
// span is skipped. Off (no pool, no extra submits) until asked for.
const GPU_TIMER_SPANS: u32 = 64;

#[derive(Default)]
struct GpuTimer {
    pool: Option<Arc<vulkano::query::QueryPool>>,
    next: u32,
    used: Vec<bool>,
    period_ns: f64,
    mask: u64,
    unsupported: bool,
}

impl VulkanoState {
    /// The view's commands bracketed by timestamps, when timing is on.
    fn timed_view_commands(
        &mut self,
        commands: ViewCommands,
    ) -> Result<ViewCommands, Box<dyn std::error::Error>> {
        crate::engine::frame_timings::add_view();
        if !crate::engine::frame_timings::gpu_wanted() || self.gpu_timer.unsupported {
            return Ok(commands);
        }
        if self.gpu_timer.pool.is_none() {
            let physical = self.context.device().physical_device();
            let Some(bits) = physical.queue_family_properties()
                [self.context.graphics_queue().queue_family_index() as usize]
                .timestamp_valid_bits
            else {
                self.gpu_timer.unsupported = true;
                return Ok(commands);
            };
            self.gpu_timer.pool = Some(vulkano::query::QueryPool::new(
                self.context.device().clone(),
                vulkano::query::QueryPoolCreateInfo {
                    query_count: GPU_TIMER_SPANS * 2,
                    ..vulkano::query::QueryPoolCreateInfo::query_type(vulkano::query::QueryType::Timestamp)
                },
            )?);
            self.gpu_timer.used = vec![false; GPU_TIMER_SPANS as usize];
            self.gpu_timer.period_ns = physical.properties().timestamp_period as f64;
            self.gpu_timer.mask = if bits >= 64 { u64::MAX } else { (1u64 << bits) - 1 };
        }
        let pool = self.gpu_timer.pool.clone().unwrap();
        let span = self.gpu_timer.next;
        self.gpu_timer.next = (span + 1) % GPU_TIMER_SPANS;
        let first = span * 2;
        // The span this pair last measured, if the GPU has written it.
        if self.gpu_timer.used[span as usize] {
            let mut times = [0u64; 2];
            if pool
                .get_results(first..first + 2, &mut times, vulkano::query::QueryResultFlags::empty())
                .unwrap_or(false)
            {
                let ticks = times[1].wrapping_sub(times[0]) & self.gpu_timer.mask;
                crate::engine::frame_timings::add_gpu_ms(ticks as f64 * self.gpu_timer.period_ns / 1e6);
            }
        }
        self.gpu_timer.used[span as usize] = true;
        let queue_family = self.context.graphics_queue().queue_family_index();
        let mut begin = AutoCommandBufferBuilder::primary(
            self.command_buffer_allocator.clone(),
            queue_family,
            CommandBufferUsage::OneTimeSubmit,
        )?;
        let mut end = AutoCommandBufferBuilder::primary(
            self.command_buffer_allocator.clone(),
            queue_family,
            CommandBufferUsage::OneTimeSubmit,
        )?;
        unsafe {
            begin.reset_query_pool(pool.clone(), first..first + 2)?;
            begin.write_timestamp(pool.clone(), first, vulkano::sync::PipelineStage::BottomOfPipe)?;
            end.write_timestamp(pool, first + 1, vulkano::sync::PipelineStage::BottomOfPipe)?;
        }
        let ViewCommands { preceding, final_commands } = commands;
        let mut ordered = Vec::with_capacity(preceding.len() + 2);
        ordered.push(begin.build()?);
        ordered.extend(preceding);
        ordered.push(final_commands);
        Ok(ViewCommands { preceding: ordered, final_commands: end.build()? })
    }
}
