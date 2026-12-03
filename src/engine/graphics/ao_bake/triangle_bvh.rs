//! Bounding volume hierarchy over a surface's triangles, for the bake's
//! "which triangles are near this point" queries. Nodes are visited nearest
//! first, and the caller can prune a node by its distance from the point.

use super::surface::Surface;

const LEAF_SIZE: usize = 4;

struct Node {
    min: [f32; 3],
    max: [f32; 3],
    /// Leaf: `count` triangles from `first` in `order`. Inner: children at
    /// `first` and `first + 1`, and `count` is 0.
    first: u32,
    count: u32,
}

pub(super) struct TriangleBvh {
    nodes: Vec<Node>,
    order: Vec<u32>,
}

fn bounds_of(boxes: &[([f32; 3], [f32; 3])], ids: &[u32]) -> ([f32; 3], [f32; 3]) {
    let mut min = [f32::INFINITY; 3];
    let mut max = [f32::NEG_INFINITY; 3];
    for &id in ids {
        let (lo, hi) = boxes[id as usize];
        for k in 0..3 {
            min[k] = min[k].min(lo[k]);
            max[k] = max[k].max(hi[k]);
        }
    }
    (min, max)
}

/// Squared distance from `p` to the box (0 inside it).
fn box_distance_sq(p: [f32; 3], min: [f32; 3], max: [f32; 3]) -> f32 {
    let mut sum = 0.0;
    for k in 0..3 {
        let d = (min[k] - p[k]).max(p[k] - max[k]).max(0.0);
        sum += d * d;
    }
    sum
}

impl TriangleBvh {
    /// Every non-degenerate triangle of `surface`.
    pub fn new(surface: &Surface) -> Self {
        let boxes: Vec<([f32; 3], [f32; 3])> = (0..surface.triangles.len())
            .map(|t| {
                let corners = surface.corners(t);
                let mut min = corners[0];
                let mut max = corners[0];
                for corner in &corners[1..] {
                    for k in 0..3 {
                        min[k] = min[k].min(corner[k]);
                        max[k] = max[k].max(corner[k]);
                    }
                }
                (min, max)
            })
            .collect();
        let mut order: Vec<u32> = (0..surface.triangles.len() as u32)
            .filter(|&t| !surface.degenerate[t as usize])
            .collect();
        let mut nodes = Vec::with_capacity(2 * order.len() / LEAF_SIZE + 1);
        let (min, max) = bounds_of(&boxes, &order);
        nodes.push(Node { min, max, first: 0, count: order.len() as u32 });
        // Split nodes breadth-first: each inner node's children are adjacent.
        let mut next = 0;
        while next < nodes.len() {
            let (first, count) = (nodes[next].first as usize, nodes[next].count as usize);
            if count > LEAF_SIZE {
                let (min, max) = (nodes[next].min, nodes[next].max);
                let axis = (0..3)
                    .max_by(|&a, &b| (max[a] - min[a]).total_cmp(&(max[b] - min[b])))
                    .unwrap();
                let ids = &mut order[first..first + count];
                let centre = |id: &u32| {
                    let (lo, hi) = boxes[*id as usize];
                    lo[axis] + hi[axis]
                };
                let half = count / 2;
                ids.select_nth_unstable_by(half, |a, b| centre(a).total_cmp(&centre(b)));
                let children = nodes.len() as u32;
                for (start, len) in [(first, half), (first + half, count - half)] {
                    let (min, max) = bounds_of(&boxes, &order[start..start + len]);
                    nodes.push(Node { min, max, first: start as u32, count: len as u32 });
                }
                nodes[next].first = children;
                nodes[next].count = 0;
            }
            next += 1;
        }
        Self { nodes, order }
    }

    /// Calls `visit` with each triangle in a node that `keep` accepts, nearer
    /// nodes first. `keep` gets the node's squared distance from `p` and is
    /// asked again as the search goes on, so it can tighten as `visit` finds
    /// closer triangles. `stack` is scratch space, reused between searches.
    pub fn search(
        &self,
        p: [f32; 3],
        stack: &mut Vec<(u32, f32)>,
        mut keep: impl FnMut(f32) -> bool,
        mut visit: impl FnMut(u32),
    ) {
        stack.clear();
        if self.order.is_empty() {
            return;
        }
        let root = &self.nodes[0];
        stack.push((0, box_distance_sq(p, root.min, root.max)));
        while let Some((index, distance_sq)) = stack.pop() {
            if !keep(distance_sq) {
                continue;
            }
            let node = &self.nodes[index as usize];
            if node.count > 0 {
                let first = node.first as usize;
                for &t in &self.order[first..first + node.count as usize] {
                    visit(t);
                }
                continue;
            }
            let (a, b) = (node.first, node.first + 1);
            let da = box_distance_sq(p, self.nodes[a as usize].min, self.nodes[a as usize].max);
            let db = box_distance_sq(p, self.nodes[b as usize].min, self.nodes[b as usize].max);
            // Push the farther child first so the nearer one is visited first.
            if da <= db {
                stack.push((b, db));
                stack.push((a, da));
            } else {
                stack.push((a, da));
                stack.push((b, db));
            }
        }
    }
}
