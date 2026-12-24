//! A path resampled by arc length (docs/task/path-and-path-constraint.md):
//! frames (a position and a rotation) every `spacing` metres from the start,
//! in the path's frame. A frame's rotation turns local +Z onto the path's
//! direction and local +Y as near the path's up as the direction allows,
//! then rolls about the direction by the authored roll. Lookups by distance
//! are an index and an interpolation (no search); `closest` scans the
//! samples' segments.
use crate::utils::math::{quat_normalize, vec3_cross, vec3_dot, vec3_len, vec3_normalize, vec3_sub};

#[derive(Debug, Clone, PartialEq)]
pub struct PathSamples {
    pub spacing: f32,
    pub length: f32,
    pub positions: Vec<[f32; 3]>,
    pub rotations: Vec<[f32; 4]>,
    /// For paths with known headings (authored as segments): the source
    /// points, their distances along the path and headings, so `frame` is
    /// exact anywhere, a junction between samples included (interpolating
    /// samples there blends a bend's heading into the straight after it).
    exact: Option<ExactSource>,
}

#[derive(Debug, Clone, PartialEq)]
struct ExactSource {
    points: Vec<[f32; 4]>,
    lengths: Vec<f32>,
    headings: Vec<f32>,
    up: [f32; 3],
}

/// The point on a path nearest some point: its distance along the path,
/// position there, and how far the point is from it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PathClosest {
    pub s: f32,
    pub position: [f32; 3],
    pub distance: f32,
}

impl PathSamples {
    /// Resample a polyline of `[x, y, z, roll]` points every `spacing`
    /// metres of its length. The last sample sits at the end, closer than
    /// `spacing` to the one before when the length isn't a multiple of it.
    /// Directions come from the neighbouring samples.
    pub fn from_points(points: &[[f32; 4]], spacing: f32, up: [f32; 3]) -> Self {
        Self::resample(points, None, spacing, up)
    }

    /// As `from_points`, with each point's exact heading (yaw about +Y, 0 on
    /// +Z), interpolated along the polyline: for paths authored as segments,
    /// whose headings are known. A sample on a junction (a straight meeting
    /// an arc) then faces exactly along the path, rather than along the
    /// average of its neighbours, which turned pieces placed there.
    pub fn from_points_with_headings(
        points: &[[f32; 4]],
        headings: &[f32],
        spacing: f32,
        up: [f32; 3],
    ) -> Self {
        let headings = (headings.len() == points.len()).then_some(headings);
        Self::resample(points, headings, spacing, up)
    }

    fn resample(points: &[[f32; 4]], headings: Option<&[f32]>, spacing: f32, up: [f32; 3]) -> Self {
        let spacing = if spacing.is_finite() && spacing > 0.0 { spacing } else { 0.5 };
        let mut lengths = Vec::with_capacity(points.len());
        let mut total = 0.0f32;
        for (i, p) in points.iter().enumerate() {
            if i > 0 {
                total += vec3_len(vec3_sub(xyz(*p), xyz(points[i - 1])));
            }
            lengths.push(total);
        }
        if points.len() < 2 || total <= 0.0 {
            let at = points.first().map(|p| xyz(*p)).unwrap_or([0.0; 3]);
            return Self {
                spacing,
                length: 0.0,
                positions: vec![at],
                rotations: vec![[0.0, 0.0, 0.0, 1.0]],
                exact: None,
            };
        }
        let count = (total / spacing).ceil() as usize + 1;
        let mut positions = Vec::with_capacity(count);
        let mut rolls = Vec::with_capacity(count);
        let mut yaws = Vec::with_capacity(count);
        let mut segment = 1;
        for k in 0..count {
            let s = (k as f32 * spacing).min(total);
            while segment < points.len() - 1 && lengths[segment] < s {
                segment += 1;
            }
            let (a, b) = (points[segment - 1], points[segment]);
            let span = lengths[segment] - lengths[segment - 1];
            let f = if span > 0.0 { (s - lengths[segment - 1]) / span } else { 0.0 };
            positions.push(std::array::from_fn(|i| a[i] + (b[i] - a[i]) * f));
            rolls.push(a[3] + (b[3] - a[3]) * f);
            if let Some(headings) = headings {
                let (ha, hb) = (headings[segment - 1], headings[segment]);
                yaws.push(ha + (hb - ha) * f);
            }
        }
        let last = positions.len() - 1;
        let rotations = (0..positions.len())
            .map(|k| {
                let forward = if yaws.is_empty() {
                    let ahead = positions[(k + 1).min(last)];
                    let behind = positions[k.saturating_sub(1)];
                    vec3_sub(ahead, behind)
                } else {
                    [yaws[k].sin(), 0.0, yaws[k].cos()]
                };
                frame_rotation(forward, up, rolls[k])
            })
            .collect();
        let exact = headings.map(|headings| ExactSource {
            points: points.to_vec(),
            lengths,
            headings: headings.to_vec(),
            up,
        });
        Self {
            spacing,
            length: total,
            positions,
            rotations,
            exact,
        }
    }

    pub fn len(&self) -> usize {
        self.positions.len()
    }

    pub fn is_empty(&self) -> bool {
        self.positions.is_empty()
    }

    /// The frame `s` metres along the path (clamped to its ends).
    pub fn frame(&self, s: f32) -> ([f32; 3], [f32; 4]) {
        let last = self.positions.len() - 1;
        if last == 0 || !s.is_finite() {
            return (self.positions[0], self.rotations[0]);
        }
        let s = s.clamp(0.0, self.length);
        if let Some(exact) = &self.exact {
            // The source segment holding s (its distances are sorted).
            let k = exact.lengths.partition_point(|&l| l < s).clamp(1, exact.points.len() - 1);
            let (a, b) = (exact.points[k - 1], exact.points[k]);
            let span = exact.lengths[k] - exact.lengths[k - 1];
            let f = if span > 0.0 { ((s - exact.lengths[k - 1]) / span).clamp(0.0, 1.0) } else { 0.0 };
            let position = std::array::from_fn(|i| a[i] + (b[i] - a[i]) * f);
            let (ha, hb) = (exact.headings[k - 1], exact.headings[k]);
            let yaw = ha + (hb - ha) * f;
            let roll = a[3] + (b[3] - a[3]) * f;
            return (position, frame_rotation([yaw.sin(), 0.0, yaw.cos()], exact.up, roll));
        }
        let i = ((s / self.spacing) as usize).min(last - 1);
        let start = i as f32 * self.spacing;
        let end = ((i + 1) as f32 * self.spacing).min(self.length);
        let f = if end > start { ((s - start) / (end - start)).clamp(0.0, 1.0) } else { 0.0 };
        let (a, b) = (self.positions[i], self.positions[i + 1]);
        let position = std::array::from_fn(|k| a[k] + (b[k] - a[k]) * f);
        (position, nlerp(self.rotations[i], self.rotations[i + 1], f))
    }

    /// The point on the path nearest `point`.
    pub fn closest(&self, point: [f32; 3]) -> PathClosest {
        let mut best = PathClosest {
            s: 0.0,
            position: self.positions[0],
            distance: vec3_len(vec3_sub(point, self.positions[0])),
        };
        for i in 0..self.positions.len().saturating_sub(1) {
            let (a, b) = (self.positions[i], self.positions[i + 1]);
            let ab = vec3_sub(b, a);
            let span = vec3_dot(ab, ab);
            let f = if span > 0.0 {
                (vec3_dot(vec3_sub(point, a), ab) / span).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let position = std::array::from_fn(|k| a[k] + ab[k] * f);
            let distance = vec3_len(vec3_sub(point, position));
            if distance < best.distance {
                let start = i as f32 * self.spacing;
                let end = ((i + 1) as f32 * self.spacing).min(self.length);
                best = PathClosest {
                    s: start + (end - start) * f,
                    position,
                    distance,
                };
            }
        }
        best
    }
}

/// Points of a path authored as segments, starting at `start` heading along
/// `heading` (yaw about +Y; 0 is +Z). A straight runs `length` metres; an
/// arc turns `angle` radians of yaw (positive turns toward +X from +Z) on a
/// circle of `radius`, as points every `step` metres.
/// Returns the points and each point's exact heading.
pub fn segment_points(
    segments: &[PathSegment],
    start: [f32; 3],
    heading: f32,
    step: f32,
) -> (Vec<[f32; 4]>, Vec<f32>) {
    let step = if step.is_finite() && step > 0.0 { step } else { 0.5 };
    let mut at = start;
    let mut yaw = heading;
    let mut points = vec![[at[0], at[1], at[2], 0.0]];
    let mut headings = vec![yaw];
    for segment in segments {
        match *segment {
            PathSegment::Straight { length } => {
                at = [at[0] + yaw.sin() * length, at[1], at[2] + yaw.cos() * length];
                points.push([at[0], at[1], at[2], 0.0]);
                headings.push(yaw);
            }
            PathSegment::Arc { radius, angle } => {
                let radius = radius.abs().max(1e-3);
                let n = ((radius * angle.abs()) / step).ceil().max(1.0) as usize;
                // The centre is to the side the arc turns towards.
                let side = angle.signum();
                let center = [
                    at[0] + yaw.cos() * radius * side,
                    at[1],
                    at[2] - yaw.sin() * radius * side,
                ];
                let from = [at[0] - center[0], at[2] - center[2]];
                for k in 1..=n {
                    let turn = angle * k as f32 / n as f32;
                    // Rotate the radius vector by the turn (yaw about +Y).
                    let (sin, cos) = turn.sin_cos();
                    let x = from[0] * cos + from[1] * sin;
                    let z = -from[0] * sin + from[1] * cos;
                    points.push([center[0] + x, at[1], center[2] + z, 0.0]);
                    headings.push(yaw + turn);
                }
                yaw += angle;
                let end = points.last().unwrap();
                at = [end[0], end[1], end[2]];
            }
        }
    }
    (points, headings)
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum PathSegment {
    Straight { length: f32 },
    Arc { radius: f32, angle: f32 },
}

fn xyz(p: [f32; 4]) -> [f32; 3] {
    [p[0], p[1], p[2]]
}

/// The rotation turning +Z onto `forward`, +Y towards `up`, rolled `roll`
/// radians about `forward`.
pub(crate) fn frame_rotation(forward: [f32; 3], up: [f32; 3], roll: f32) -> [f32; 4] {
    if vec3_len(forward) < 1e-9 {
        return [0.0, 0.0, 0.0, 1.0];
    }
    let z = vec3_normalize(forward);
    let mut x = vec3_cross(up, z);
    if vec3_len(x) < 1e-6 {
        x = vec3_cross([0.0, 0.0, 1.0], z);
    }
    let x = vec3_normalize(x);
    let y = vec3_cross(z, x);
    let basis = quat_from_basis(x, y, z);
    if roll == 0.0 {
        return basis;
    }
    let (sin, cos) = (roll * 0.5).sin_cos();
    // Roll about local +Z, applied after the basis.
    quat_normalize(quat_mul(basis, [0.0, 0.0, sin, cos]))
}

/// The quaternion of the rotation whose matrix has columns x, y, z.
fn quat_from_basis(x: [f32; 3], y: [f32; 3], z: [f32; 3]) -> [f32; 4] {
    let trace = x[0] + y[1] + z[2];
    let q = if trace > 0.0 {
        let s = (trace + 1.0).sqrt() * 2.0;
        [(y[2] - z[1]) / s, (z[0] - x[2]) / s, (x[1] - y[0]) / s, 0.25 * s]
    } else if x[0] > y[1] && x[0] > z[2] {
        let s = (1.0 + x[0] - y[1] - z[2]).sqrt() * 2.0;
        [0.25 * s, (y[0] + x[1]) / s, (z[0] + x[2]) / s, (y[2] - z[1]) / s]
    } else if y[1] > z[2] {
        let s = (1.0 + y[1] - x[0] - z[2]).sqrt() * 2.0;
        [(y[0] + x[1]) / s, 0.25 * s, (z[1] + y[2]) / s, (z[0] - x[2]) / s]
    } else {
        let s = (1.0 + z[2] - x[0] - y[1]).sqrt() * 2.0;
        [(z[0] + x[2]) / s, (z[1] + y[2]) / s, 0.25 * s, (x[1] - y[0]) / s]
    };
    quat_normalize(q)
}

fn quat_mul(a: [f32; 4], b: [f32; 4]) -> [f32; 4] {
    [
        a[3] * b[0] + a[0] * b[3] + a[1] * b[2] - a[2] * b[1],
        a[3] * b[1] - a[0] * b[2] + a[1] * b[3] + a[2] * b[0],
        a[3] * b[2] + a[0] * b[1] - a[1] * b[0] + a[2] * b[3],
        a[3] * b[3] - a[0] * b[0] - a[1] * b[1] - a[2] * b[2],
    ]
}

/// Normalized lerp along the shorter way round.
fn nlerp(a: [f32; 4], b: [f32; 4], f: f32) -> [f32; 4] {
    let dot: f32 = (0..4).map(|i| a[i] * b[i]).sum();
    let sign = if dot < 0.0 { -1.0 } else { 1.0 };
    quat_normalize(std::array::from_fn(|i| a[i] + (b[i] * sign - a[i]) * f))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::utils::math::quat_rotate_vec3;

    const UP: [f32; 3] = [0.0, 1.0, 0.0];

    fn close(a: [f32; 3], b: [f32; 3], tolerance: f32) -> bool {
        (0..3).all(|i| (a[i] - b[i]).abs() < tolerance)
    }

    #[test]
    fn a_straight_resamples_evenly_and_faces_along_itself() {
        let path = PathSamples::from_points(
            &[[0.0, 0.0, 0.0, 0.0], [0.0, 0.0, 3.0, 0.0], [0.0, 0.0, 10.0, 0.0]],
            0.5,
            UP,
        );
        assert_eq!(path.length, 10.0);
        assert_eq!(path.len(), 21);
        let (position, rotation) = path.frame(4.25);
        assert!(close(position, [0.0, 0.0, 4.25], 1e-5), "{position:?}");
        assert!(close(quat_rotate_vec3(rotation, [0.0, 0.0, 1.0]), [0.0, 0.0, 1.0], 1e-5));
        assert!(close(quat_rotate_vec3(rotation, [0.0, 1.0, 0.0]), UP, 1e-5));
        // Clamped to the ends.
        assert!(close(path.frame(-1.0).0, [0.0; 3], 1e-6));
        assert!(close(path.frame(99.0).0, [0.0, 0.0, 10.0], 1e-6));
    }

    #[test]
    fn an_arc_from_segments_stays_on_its_circle_within_the_chord_error() {
        let radius = 100.0;
        let (points, headings) = segment_points(
            &[PathSegment::Arc { radius, angle: std::f32::consts::FRAC_PI_2 }],
            [0.0; 3],
            0.0,
            0.25,
        );
        let path = PathSamples::from_points_with_headings(&points, &headings, 0.5, UP);
        // A quarter turn towards +X from +Z: centre at (radius, 0, 0).
        let quarter = radius * std::f32::consts::FRAC_PI_2;
        assert!((path.length - quarter).abs() < 0.01, "{}", path.length);
        for k in 0..=20 {
            let s = quarter * k as f32 / 20.0;
            let (position, rotation) = path.frame(s);
            let from_center = vec3_len(vec3_sub(position, [radius, 0.0, 0.0]));
            assert!((from_center - radius).abs() < 0.01, "s {s}: {from_center}");
            // Facing along the circle: perpendicular to the radius.
            let forward = quat_rotate_vec3(rotation, [0.0, 0.0, 1.0]);
            let radial = vec3_normalize(vec3_sub(position, [radius, 0.0, 0.0]));
            assert!(vec3_dot(forward, radial).abs() < 0.01, "s {s}");
        }
        let end = path.frame(quarter).0;
        assert!(close(end, [radius, 0.0, radius], 0.01), "{end:?}");
    }

    #[test]
    fn a_junction_between_a_straight_and_an_arc_faces_exactly_along_the_path() {
        // A straight, then a quarter turn: the sample at the junction faces
        // the straight's way (+Z), not halfway into the turn.
        let (points, headings) = segment_points(
            &[
                PathSegment::Straight { length: 10.0 },
                PathSegment::Arc { radius: 90.0, angle: std::f32::consts::FRAC_PI_2 },
            ],
            [0.0; 3],
            0.0,
            0.25,
        );
        let path = PathSamples::from_points_with_headings(&points, &headings, 0.5, UP);
        let (_, rotation) = path.frame(10.0);
        let forward = quat_rotate_vec3(rotation, [0.0, 0.0, 1.0]);
        assert!(close(forward, [0.0, 0.0, 1.0], 1e-4), "{forward:?}");
        // Between samples, just past the junction on a straight that follows
        // an arc, it faces exactly along the straight.
        let (points, headings) = segment_points(
            &[
                PathSegment::Arc { radius: 90.0, angle: std::f32::consts::FRAC_PI_2 },
                PathSegment::Straight { length: 60.0 },
            ],
            [0.0; 3],
            0.0,
            0.25,
        );
        let path2 = PathSamples::from_points_with_headings(&points, &headings, 0.5, UP);
        let junction = 90.0 * std::f32::consts::FRAC_PI_2;
        let (position, rotation) = path2.frame(junction + 0.01);
        let forward = quat_rotate_vec3(rotation, [0.0, 0.0, 1.0]);
        assert!(close(forward, [1.0, 0.0, 0.0], 1e-5), "{forward:?}");
        assert!((position[2] - 90.0).abs() < 1e-3, "{position:?}");
        // And the end of the arc faces +X exactly.
        let (_, rotation) = path.frame(path.length);
        let forward = quat_rotate_vec3(rotation, [0.0, 0.0, 1.0]);
        assert!(close(forward, [1.0, 0.0, 0.0], 1e-4), "{forward:?}");
    }

    #[test]
    fn closest_finds_the_distance_along_the_path() {
        let path = PathSamples::from_points(
            &[[0.0, 0.0, 0.0, 0.0], [0.0, 0.0, 10.0, 0.0], [10.0, 0.0, 10.0, 0.0]],
            0.5,
            UP,
        );
        let on = path.closest([0.0, 0.0, 6.0]);
        assert!((on.s - 6.0).abs() < 1e-4 && on.distance < 1e-5, "{on:?}");
        let off = path.closest([2.0, 1.0, 4.0]);
        assert!((off.s - 4.0).abs() < 1e-4, "{off:?}");
        assert!((off.distance - 5.0f32.sqrt()).abs() < 1e-4, "{off:?}");
        let around = path.closest([5.0, 0.0, 12.0]);
        assert!((around.s - 15.0).abs() < 1e-4, "{around:?}");
    }
}
