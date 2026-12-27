//! Which component each part of a batch's composed mesh came from, and
//! whether it is still drawn.
//!
//! A part is one range of the index list
//! ([`ComposedMesh`](super::composed_mesh::ComposedMesh)).
use std::ops::Range;

use super::composed_mesh::ComposedMesh;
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
    /// `sources` names `mesh`'s parts, in their order.
    pub fn new(mesh: &ComposedMesh, sources: &[ComponentId]) -> Self {
        debug_assert_eq!(mesh.parts().len(), sources.len());
        Self(
            sources
                .iter()
                .zip(mesh.parts())
                .map(|(&source, indices)| Part {
                    source,
                    indices: indices.clone(),
                    hidden: false,
                })
                .collect(),
        )
    }

    /// The same parts in `mesh`, which has them at other places.
    pub fn move_to(&mut self, mesh: &ComposedMesh) {
        debug_assert_eq!(mesh.parts().len(), self.0.len());
        for (part, indices) in self.0.iter_mut().zip(mesh.parts()) {
            part.indices = indices.clone();
        }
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
        let mut composed = ComposedMesh::default();
        for _ in 0..2 {
            let identity = crate::utils::math::mat4_identity();
            composed.push(identity, cube.vertices.iter().copied(), &cube.indices_u32);
        }
        let mut parts = PartTable::new(&composed, &[left, right]);
        let mut mesh = composed.into_mesh();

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
