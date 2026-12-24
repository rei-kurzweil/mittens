use super::Component;
use crate::engine::ecs::system::path_samples::{PathSamples, PathSegment, segment_points};
use std::sync::Arc;

/// A path: one centreline in the coordinates of its nearest transform,
/// resampled every `spacing` metres of arc length
/// (docs/task/path-and-path-constraint.md). Authored as points
/// (`[x, y, z]`, or `[x, y, z, roll]` for cant; tangents from the points)
/// or as segments (straights and arcs from `start` along `heading`). The
/// source of truth for a line: the editor draws it ("show paths"), scripts
/// sample it to build along it, and constrained bodies ride it.
///
/// Not `PathGraph`, which is a waypoint graph for path finding.
#[derive(Debug, Clone)]
pub struct PathComponent {
    pub spacing: f32,
    pub up: [f32; 3],
    pub points: Vec<[f32; 4]>,
    pub segments: Vec<PathSegment>,
    pub start: [f32; 3],
    pub heading: f32,
    /// Built on first use and after any change.
    samples: Option<Arc<PathSamples>>,
}

impl Default for PathComponent {
    fn default() -> Self {
        Self::new()
    }
}

impl PathComponent {
    pub fn new() -> Self {
        Self {
            spacing: 0.5,
            up: [0.0, 1.0, 0.0],
            points: Vec::new(),
            segments: Vec::new(),
            start: [0.0; 3],
            heading: 0.0,
            samples: None,
        }
    }

    pub fn spacing(mut self, value: f32) -> Self {
        self.set_spacing(value);
        self
    }

    pub fn set_spacing(&mut self, value: f32) {
        if value.is_finite() && value > 0.0 {
            self.spacing = value;
            self.samples = None;
        }
    }

    pub fn set_up(&mut self, value: [f32; 3]) {
        self.up = value;
        self.samples = None;
    }

    /// Author by points; replaces any segments.
    pub fn set_points(&mut self, points: Vec<[f32; 4]>) {
        self.points = points;
        self.segments.clear();
        self.samples = None;
    }

    /// Author by segments; replaces any points.
    pub fn set_segments(&mut self, segments: Vec<PathSegment>) {
        self.segments = segments;
        self.points.clear();
        self.samples = None;
    }

    pub fn set_start(&mut self, start: [f32; 3], heading: f32) {
        self.start = start;
        self.heading = heading;
        self.samples = None;
    }

    /// The resampled path, built now if it changed since last asked.
    pub fn samples(&mut self) -> Arc<PathSamples> {
        if let Some(samples) = &self.samples {
            return samples.clone();
        }
        let samples = if self.segments.is_empty() {
            PathSamples::from_points(&self.points, self.spacing, self.up)
        } else {
            // Segments know their exact headings: samples on a junction face
            // along the path.
            let (points, headings) =
                segment_points(&self.segments, self.start, self.heading, self.spacing * 0.5);
            PathSamples::from_points_with_headings(&points, &headings, self.spacing, self.up)
        };
        let samples = Arc::new(samples);
        self.samples = Some(samples.clone());
        samples
    }

    /// The resampled path if it's built and current.
    pub fn built_samples(&self) -> Option<Arc<PathSamples>> {
        self.samples.clone()
    }
}

impl Component for PathComponent {
    fn name(&self) -> &'static str {
        "path"
    }

    fn as_any(&self) -> &dyn std::any::Any {
        self
    }

    fn as_any_mut(&mut self) -> &mut dyn std::any::Any {
        self
    }

    fn to_mms_ast(
        &self,
        _world: &crate::engine::ecs::World,
    ) -> crate::scripting::ast::ComponentExpression {
        use super::ce_helpers::*;
        use crate::scripting::ast::Expression;
        let list = |values: &[f32]| array(nums(values.iter().map(|v| *v as f64)));
        let mut expression = ce("Path");
        if self.spacing != 0.5 {
            expression = expression.with_call("spacing", vec![num(self.spacing as f64)]);
        }
        if self.up != [0.0, 1.0, 0.0] {
            expression = expression.with_call("up", vec![list(&self.up)]);
        }
        if !self.segments.is_empty() {
            if self.start != [0.0; 3] || self.heading != 0.0 {
                expression = expression.with_call(
                    "start",
                    vec![list(&self.start), num(self.heading as f64)],
                );
            }
            let segments = self
                .segments
                .iter()
                .map(|segment| match *segment {
                    // A straight as [length], an arc as [radius, angle].
                    PathSegment::Straight { length } => list(&[length]),
                    PathSegment::Arc { radius, angle } => list(&[radius, angle]),
                })
                .collect::<Vec<Expression>>();
            expression = expression.with_call("segments", vec![array(segments)]);
        } else if !self.points.is_empty() {
            let points = self
                .points
                .iter()
                .map(|p| if p[3] == 0.0 { list(&p[..3]) } else { list(p) })
                .collect::<Vec<Expression>>();
            expression = expression.with_call("points", vec![array(points)]);
        }
        expression
    }
}
