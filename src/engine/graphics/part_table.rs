//! Which triangles of a merged mesh came from which part.
//!
//! Merging appends one part's triangles after another's, so a part is one
//! range of the index list. A pass that keeps triangles in order (the AO
//! bake) can renumber vertices without invalidating the table.
use std::ops::Range;

use super::mesh::CpuMesh;
use crate::engine::ecs::ComponentId;

#[derive(Debug, Clone)]
struct Part {
    source: ComponentId,
    indices: Range<usize>,
    hidden: bool,
}

#[derive(Debug, Clone, Default)]
pub struct PartTable(Vec<Part>);

impl PartTable {
    /// `source`'s triangles are the mesh's `indices`.
    pub fn push(&mut self, source: ComponentId, indices: Range<usize>) {
        self.0.push(Part {
            source,
            indices,
            hidden: false,
        });
    }

    /// Mark a part as no longer drawn; its indices, unless there's no such
    /// part or it already was.
    pub fn hide(&mut self, source: ComponentId) -> Option<Range<usize>> {
        let part = self.0.iter_mut().find(|part| part.source == source)?;
        (!std::mem::replace(&mut part.hidden, true)).then(|| part.indices.clone())
    }

    /// Collapse the hidden parts' triangles to points, which draw nothing.
    /// The other parts keep their place in the mesh.
    pub fn blank_hidden(&self, mesh: &mut CpuMesh) {
        for part in self.0.iter().filter(|part| part.hidden) {
            if let Some(indices) = mesh.indices_u32.get_mut(part.indices.clone())
                && let Some(&first) = indices.first()
            {
                indices.fill(first);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::engine::ecs::World;
    use crate::engine::ecs::component::TransformComponent;
    use crate::engine::graphics::mesh::MeshFactory;

    #[test]
    fn hiding_a_part_collapses_only_its_triangles() {
        let mut world = World::default();
        let [left, right, other] =
            [(); 3].map(|()| world.add_component(TransformComponent::new()));
        let cube = MeshFactory::cube();
        let count = cube.indices_u32.len();
        let base = cube.vertices.len() as u32;
        let mut mesh = cube.clone();
        mesh.vertices.extend(cube.vertices.iter().copied());
        mesh.indices_u32.extend(cube.indices_u32.iter().map(|index| index + base));
        let mut parts = PartTable::default();
        parts.push(left, 0..count);
        parts.push(right, count..count * 2);

        assert_eq!(parts.hide(other), None);
        assert_eq!(parts.hide(right), Some(count..count * 2));
        assert_eq!(parts.hide(right), None, "already hidden");
        parts.blank_hidden(&mut mesh);
        assert_eq!(mesh.indices_u32[..count], cube.indices_u32[..]);
        assert_eq!(mesh.indices_u32.len(), count * 2);
        let first = mesh.indices_u32[count];
        assert!(first >= base);
        assert!(mesh.indices_u32[count..].iter().all(|&index| index == first));
    }
}
