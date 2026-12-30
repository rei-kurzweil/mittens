//! When a ragdoll has stopped moving. Measured as how far any part has
//! strayed over a while rather than as speed: the joint limits keep a resting
//! body trembling, and a thrown one is momentarily still at the top.
use super::{PARTICLES, vec3_len, vec3_sub};
use crate::engine::ecs::system::particle_constraint_solver::Particle;

/// Still: no part strayed this far (m) for this long (s).
const STRAY: f32 = 0.015;
const SECONDS: f32 = 0.75;

#[derive(Debug, Default)]
pub(super) struct Stillness {
    from: [[f32; 3]; PARTICLES.len()],
    seconds: f32,
}

impl Stillness {
    pub(super) fn reset(&mut self) {
        self.seconds = 0.0;
    }

    /// Whether the body has now been still for long enough.
    pub(super) fn advance(&mut self, particles: &[Particle], dt: f32) -> bool {
        let strayed = self
            .from
            .iter()
            .zip(particles)
            .any(|(&from, particle)| vec3_len(vec3_sub(particle.position, from)) > STRAY);
        if strayed || self.seconds == 0.0 {
            for (from, particle) in self.from.iter_mut().zip(particles) {
                *from = particle.position;
            }
            self.seconds = 0.0;
        }
        if dt.is_finite() && dt > 0.0 {
            self.seconds += dt;
        }
        self.seconds >= SECONDS
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn body(offset: f32) -> Vec<Particle> {
        (0..PARTICLES.len())
            .map(|i| Particle::new([i as f32 + offset, 0.0, 0.0], 1.0, 0.05))
            .collect()
    }

    /// Frames at 60 Hz until still, or None within `frames`.
    fn frames_until_still(frames: usize, offset: impl Fn(usize) -> f32) -> Option<usize> {
        let mut stillness = Stillness::default();
        (0..frames).find(|&frame| stillness.advance(&body(offset(frame)), 1.0 / 60.0))
    }

    #[test]
    fn a_trembling_body_is_still_and_a_creeping_one_is_not() {
        let tremble = |frame: usize| if frame % 2 == 0 { 0.0 } else { 0.008 };
        let still = frames_until_still(120, tremble).expect("never still");
        assert!((40..=50).contains(&still), "{still}");
        // 5 cm/s.
        assert_eq!(frames_until_still(240, |frame| frame as f32 * 0.05 / 60.0), None);
    }
}
