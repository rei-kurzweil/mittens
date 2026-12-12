//! Bones palettes shared by several instances: every primitive skinned by one
//! skeleton (with the same mesh transform) reads one palette range, written
//! and uploaded once instead of once per primitive.
use super::*;

impl VisualWorld {
    pub fn skinning_influences(&self) -> SkinningInfluences {
        self.skinning_influences
    }

    pub fn set_skinning_influences(&mut self, value: SkinningInfluences) {
        if self.skinning_influences == value {
            return;
        }
        self.skinning_influences = value;
        // Even a stationary rig needs a fresh output when its blend changes.
        for instance in &mut self.instances {
            if instance.deformed_count != 0 && instance.bones_count != 0 {
                instance.deformation_dirty = true;
            }
        }
    }

    /// Let go of one instance's use of a bones range; the range is freed with
    /// its last user.
    pub(super) fn bones_release(&mut self, base: u32, count: u32) {
        if count == 0 {
            return;
        }
        if let Some(refs) = self.bones_shared_refs.get_mut(&base) {
            *refs -= 1;
            if *refs > 0 {
                return;
            }
            self.bones_shared_refs.remove(&base);
        }
        self.bones_free_range(base, count);
    }

    /// Point every known instance in `handles` at one palette range holding
    /// `bones`. The range stays put while the same instances share it; it
    /// moves when the group changes (an instance joins, or one was given a
    /// range of its own). `handles` must not repeat. Returns how many of
    /// `handles` are known (the rest aren't flushed yet).
    pub fn set_shared_skin_matrices(
        &mut self,
        handles: &[InstanceHandle],
        bones: &[TransformMatrix],
    ) -> usize {
        if bones.is_empty() {
            return handles
                .iter()
                .filter(|&&handle| self.set_skin_matrices(handle, &[]))
                .count();
        }
        let want_count = bones.len() as u32;

        let mut known = 0u32;
        let mut first: Option<(u32, u32)> = None;
        let mut same = true;
        for handle in handles {
            let Some(&idx) = self.handle_to_index.get(handle) else {
                continue;
            };
            known += 1;
            let range = (
                self.instances[idx].bones_base,
                self.instances[idx].bones_count,
            );
            match first {
                None => first = Some(range),
                Some(seen) if seen != range => same = false,
                _ => {}
            }
        }
        let Some((first_base, first_count)) = first else {
            return 0;
        };

        // Keep the range when exactly these instances already share it.
        let users = self
            .bones_shared_refs
            .get(&first_base)
            .copied()
            .unwrap_or(1);
        let keep = same && first_base != 0 && first_count == want_count && users == known;
        let base = if keep {
            first_base
        } else {
            for handle in handles {
                let Some(&idx) = self.handle_to_index.get(handle) else {
                    continue;
                };
                let (old_base, old_count) = (
                    self.instances[idx].bones_base,
                    self.instances[idx].bones_count,
                );
                self.bones_release(old_base, old_count);
            }
            let base = self.bones_alloc_range(want_count);
            if known > 1 {
                self.bones_shared_refs.insert(base, known);
            }
            for handle in handles {
                let Some(&idx) = self.handle_to_index.get(handle) else {
                    continue;
                };
                self.instances[idx].bones_base = base;
                self.instances[idx].bones_count = want_count;
                self.instances[idx].deformation_dirty = true;
            }
            self.mark_bones_dirty(base, want_count);
            visual_data_dirty!(self, SetSkinMatrices);
            base
        };

        let start = base as usize;
        let end = start + bones.len();
        if end > self.bones_palette.len() {
            self.bones_palette.resize(end, Self::bones_identity());
        }
        if self.bones_palette[start..end] != *bones {
            self.bones_palette[start..end].copy_from_slice(bones);
            self.mark_bones_dirty(base, want_count);
            for handle in handles {
                if let Some(&idx) = self.handle_to_index.get(handle) {
                    self.instances[idx].deformation_dirty = true;
                }
            }
        }
        known as usize
    }
}

#[cfg(test)]
mod tests {
    use super::VisualWorld;
    use crate::engine::ecs::Transform;
    use crate::engine::graphics::primitives::{
        GpuRenderable, InstanceHandle, MaterialHandle, MeshHandle, TransformMatrix,
    };
    use slotmap::KeyData;

    fn register(visuals: &mut VisualWorld, n: u64) -> InstanceHandle {
        visuals.register(
            KeyData::from_ffi(n).into(),
            GpuRenderable::new(MeshHandle::SQUARE, MaterialHandle::TOON_MESH),
            Transform::default(),
            [1.0; 4],
            1.0,
            false,
            false,
            false,
            false,
            false,
            0.0,
            None,
            3.0,
        )
    }

    fn pose(x: f32) -> TransformMatrix {
        [
            [1.0, 0.0, 0.0, 0.0],
            [0.0, 1.0, 0.0, 0.0],
            [0.0, 0.0, 1.0, 0.0],
            [x, 0.0, 0.0, 1.0],
        ]
    }

    fn range(visuals: &VisualWorld, handle: InstanceHandle) -> (u32, u32) {
        let instance = visuals.instance(handle).unwrap();
        (instance.bones_base, instance.bones_count)
    }

    #[test]
    fn instances_share_one_range_until_the_last_is_removed() {
        let mut visuals = VisualWorld::default();
        let a = register(&mut visuals, 201);
        let b = register(&mut visuals, 202);
        let bones = [pose(1.0), pose(2.0)];
        assert_eq!(visuals.set_shared_skin_matrices(&[a, b], &bones), 2);
        let shared = range(&visuals, a);
        assert_eq!(range(&visuals, b), shared);
        assert_eq!(shared.1, 2);

        // Same group again: the range stays and only changed values are dirty.
        visuals.take_dirty_bones_ranges();
        visuals.mark_deformations_clean();
        assert_eq!(visuals.set_shared_skin_matrices(&[a, b], &bones), 2);
        assert_eq!(range(&visuals, a), shared);
        assert!(visuals.take_dirty_bones_ranges().is_empty());
        assert!(!visuals.instance(a).unwrap().deformation_dirty);

        // Removing one keeps the other's palette.
        visuals.remove(a);
        let start = shared.0 as usize;
        assert_eq!(visuals.bones_palette()[start..start + 2], bones);

        // A third instance joining moves the group to a new range.
        let c = register(&mut visuals, 203);
        let moved = [pose(3.0), pose(4.0)];
        assert_eq!(visuals.set_shared_skin_matrices(&[b, c], &moved), 2);
        assert_eq!(range(&visuals, b), range(&visuals, c));
        let start = range(&visuals, b).0 as usize;
        assert_eq!(visuals.bones_palette()[start..start + 2], moved);

        // An instance given its own matrices leaves the shared range intact.
        assert!(visuals.set_skin_matrices(c, &[pose(5.0), pose(6.0)]));
        assert_ne!(range(&visuals, c), range(&visuals, b));
        assert_eq!(visuals.bones_palette()[start..start + 2], moved);
    }

    #[test]
    fn unknown_handles_are_skipped() {
        let mut visuals = VisualWorld::default();
        let a = register(&mut visuals, 211);
        let missing = InstanceHandle(9999);
        assert_eq!(visuals.set_shared_skin_matrices(&[a, missing], &[pose(1.0)]), 1);
        assert_eq!(range(&visuals, a).1, 1);
    }
}
