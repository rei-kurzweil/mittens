use super::mesh::{CpuMesh, CpuVertex};

const EPSILON: f64 = 0.0001;
const MAX_PANELS: usize = 50_000;
pub(crate) const COLLISION_SKIN: f64 = 0.18;
type Rect = [f64; 4];

#[derive(Debug)]
pub(crate) struct BoxVolume {
    pub min: [f64; 3],
    pub max: [f64; 3],
    pub faces: [usize; 6],
    pub backs: [Option<usize>; 6],
}

impl BoxVolume {
    fn project(&self, a: usize, b: usize) -> Rect {
        [self.min[a], self.max[a], self.min[b], self.max[b]]
    }
}

#[derive(Debug)]
pub(crate) struct Opening {
    pub axis: usize,
    pub plane: f64,
    pub rect: Rect,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Surface {
    pub collision: bool,
    pub uv_x: bool,
}

#[derive(Debug)]
struct Contact {
    rect: Rect,
    height: f64,
}

#[derive(Debug)]
struct Face {
    axis: usize,
    side: f64,
    plane: f64,
    front: usize,
    back: Option<usize>,
    panels: Vec<Rect>,
    contacts: Vec<Contact>,
}

#[derive(Debug)]
pub(crate) struct BoxShell {
    faces: Vec<Face>,
    surfaces: Vec<Surface>,
}

fn axis_cuts(lo: f64, hi: f64, lo_contact: f64, hi_contact: f64, width: f64) -> Vec<f64> {
    let mut cuts = vec![lo];
    for at in [
        lo_contact - width * 0.5,
        lo_contact,
        hi_contact,
        hi_contact + width * 0.5,
    ] {
        if at - lo >= EPSILON && hi - at >= EPSILON {
            cuts.push(at);
        }
    }
    cuts.push(hi);
    cuts
}

fn clip(panels: Vec<Rect>, cut: Rect, ao: Option<(Rect, f64)>) -> Result<Vec<Rect>, String> {
    let mut out = Vec::with_capacity(panels.len());
    for [a0, a1, b0, b1] in panels {
        let lo_a = a0.max(cut[0]);
        let hi_a = a1.min(cut[1]);
        let lo_b = b0.max(cut[2]);
        let hi_b = b1.min(cut[3]);
        if hi_a - lo_a < EPSILON || hi_b - lo_b < EPSILON {
            out.push([a0, a1, b0, b1]);
            continue;
        }
        for rect in [
            [a0, lo_a, b0, b1],
            [hi_a, a1, b0, b1],
            [lo_a, hi_a, b0, lo_b],
            [lo_a, hi_a, hi_b, b1],
        ] {
            if rect[1] > rect[0] && rect[3] > rect[2] {
                out.push(rect);
            }
        }
        if let Some((contact, width)) = ao {
            let a = axis_cuts(lo_a, hi_a, contact[0], contact[1], width);
            let b = axis_cuts(lo_b, hi_b, contact[2], contact[3], width);
            for along in a.windows(2) {
                for across in b.windows(2) {
                    out.push([along[0], along[1], across[0], across[1]]);
                }
            }
        }
        if out.len() > MAX_PANELS {
            return Err("geometry bake exceeded its panel budget".into());
        }
    }
    Ok(out)
}

impl BoxShell {
    pub fn build(
        boxes: &[BoxVolume],
        openings: &[Opening],
        surfaces: Vec<Surface>,
    ) -> Result<Self, String> {
        let mut faces = Vec::new();
        let mut total = 0;
        for (index, bounds) in boxes.iter().enumerate() {
            for axis in 0..3 {
                let a = (axis + 1) % 3;
                let b = (axis + 2) % 3;
                for high in [false, true] {
                    let slot = axis * 2 + usize::from(high);
                    let (plane, side) = if high {
                        (bounds.max[axis], 1.0)
                    } else {
                        (bounds.min[axis], -1.0)
                    };
                    let mut panels = vec![bounds.project(a, b)];
                    let mut contacts = Vec::new();
                    for (i, other) in boxes.iter().enumerate() {
                        if i == index {
                            continue;
                        }
                        let (inside, outside) = if high {
                            (other.min[axis], other.max[axis])
                        } else {
                            (other.max[axis], other.min[axis])
                        };
                        let height = (outside - plane) * side;
                        let crosses = (inside - plane) * side <= 0.0 && height > 0.0;
                        let footprint = other.project(a, b);
                        if crosses || (outside == plane && i < index) {
                            panels = clip(panels, footprint, None)?;
                        }
                        if crosses {
                            contacts.push(Contact {
                                rect: footprint,
                                height,
                            });
                        }
                    }
                    for opening in openings
                        .iter()
                        .filter(|opening| opening.axis == axis && opening.plane == plane)
                    {
                        panels = clip(panels, opening.rect, None)?;
                    }
                    total += panels.len();
                    if total > MAX_PANELS {
                        return Err("geometry bake exceeded its panel budget".into());
                    }
                    if !panels.is_empty() {
                        faces.push(Face {
                            axis,
                            side,
                            plane,
                            front: bounds.faces[slot],
                            back: bounds.backs[slot],
                            panels,
                            contacts,
                        });
                    }
                }
            }
        }
        Ok(Self { faces, surfaces })
    }

    pub fn supports_ao(&self) -> bool {
        self.faces.iter().all(|face| self.surfaces[face.front].uv_x)
    }

    pub fn collision_panels(&self) -> impl Iterator<Item = ([f32; 3], [f32; 3])> + '_ {
        self.faces
            .iter()
            .filter(|face| self.surfaces[face.front].collision)
            .flat_map(|face| {
                face.panels.iter().map(|&[a0, a1, b0, b1]| {
                    let axis = face.axis;
                    let a = (axis + 1) % 3;
                    let b = (axis + 2) % 3;
                    let direction = if axis == 1 { -1.0 } else { face.side };
                    let mut center = [0.0; 3];
                    let mut half = [0.0; 3];
                    center[axis] = (face.plane + direction * COLLISION_SKIN * 0.5) as f32;
                    center[a] = ((a0 + a1) * 0.5) as f32;
                    center[b] = ((b0 + b1) * 0.5) as f32;
                    half[axis] = (COLLISION_SKIN * 0.5) as f32;
                    half[a] = ((a1 - a0) * 0.5) as f32;
                    half[b] = ((b1 - b0) * 0.5) as f32;
                    (center, half)
                })
            })
    }

    pub fn meshes(&self, ao_width: Option<f64>) -> Result<Vec<(usize, CpuMesh)>, String> {
        let mut groups: Vec<_> = self
            .surfaces
            .iter()
            .map(|_| (Vec::new(), Vec::new()))
            .collect();
        let mut total = 0;
        for face in &self.faces {
            let mut panels = face.panels.clone();
            if let Some(width) = ao_width {
                for contact in &face.contacts {
                    let [a0, a1, b0, b1] = contact.rect;
                    panels = clip(
                        panels,
                        [a0 - width, a1 + width, b0 - width, b1 + width],
                        Some((contact.rect, width)),
                    )?;
                }
            }
            total += panels.len() + face.back.map_or(0, |_| face.panels.len());
            if total > MAX_PANELS {
                return Err("geometry bake exceeded its panel budget".into());
            }
            for rect in panels {
                let (vertices, indices) = &mut groups[face.front];
                face.quad(
                    rect,
                    face.side,
                    self.surfaces[face.front].uv_x,
                    ao_width,
                    vertices,
                    indices,
                );
            }
            if let Some(back) = face.back {
                let (vertices, indices) = &mut groups[back];
                for &rect in &face.panels {
                    face.quad(
                        rect,
                        -face.side,
                        self.surfaces[back].uv_x,
                        None,
                        vertices,
                        indices,
                    );
                }
            }
        }
        Ok(groups
            .into_iter()
            .enumerate()
            .filter_map(|(id, (vertices, indices))| {
                (!vertices.is_empty()).then(|| (id, CpuMesh::new(vertices, indices)))
            })
            .collect())
    }
}

impl Face {
    fn quad(
        &self,
        rect: Rect,
        side: f64,
        use_ao: bool,
        width: Option<f64>,
        vertices: &mut Vec<CpuVertex>,
        indices: &mut Vec<u32>,
    ) {
        let first = vertices.len() as u32;
        let a = (self.axis + 1) % 3;
        let b = (self.axis + 2) % 3;
        let mut normal = [0.0; 3];
        normal[self.axis] = side as f32;
        for (pa, pb, u, v) in [
            (rect[0], rect[2], 0.0, 1.0),
            (rect[1], rect[2], 1.0, 1.0),
            (rect[1], rect[3], 1.0, 0.0),
            (rect[0], rect[3], 0.0, 0.0),
        ] {
            let mut pos = [0.0; 3];
            pos[self.axis] = self.plane as f32;
            pos[a] = pa as f32;
            pos[b] = pb as f32;
            let u = if use_ao {
                width.map_or(0.0, |width| self.occlusion(pa, pb, width))
            } else {
                u
            };
            vertices.push(CpuVertex {
                pos,
                normal,
                uv: [u, v],
            });
        }
        let winding = if side > 0.0 {
            [0, 1, 2, 0, 2, 3]
        } else {
            [0, 2, 1, 0, 3, 2]
        };
        indices.extend(winding.map(|index| first + index));
    }

    fn occlusion(&self, a: f64, b: f64, width: f64) -> f32 {
        self.contacts
            .iter()
            .map(|contact| {
                let [a0, a1, b0, b1] = contact.rect;
                let da = (a0 - a).max(a - a1).max(0.0);
                let db = (b0 - b).max(b - b1).max(0.0);
                (1.0 - da.hypot(db) / width).max(0.0) * (contact.height / width).min(1.0)
            })
            .fold(0.0, f64::max) as f32
    }
}
