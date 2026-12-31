use super::*;

const STEP: f32 = 1.0 / 120.0;

fn close(a: f32, b: f32, tolerance: f32) -> bool {
    (a - b).abs() <= tolerance
}

#[test]
fn distance_corrections_are_mass_weighted() {
    let mut solver = ParticleConstraintSolver {
        gravity: [0.0; 3],
        damping: 0.0,
        iterations: 1,
        ..Default::default()
    };
    let light = solver.add_particle(Particle::new([0.0, 0.0, 0.0], 1.0, 0.0));
    let heavy = solver.add_particle(Particle::new([1.0, 0.0, 0.0], 3.0, 0.0));
    solver.add_distance(light, heavy);
    // Stretch by 0.4 m: the light end takes three quarters of the correction.
    solver.particles[heavy].position = [1.4, 0.0, 0.0];
    solver.particles[heavy].previous = [1.4, 0.0, 0.0];
    solver.step(STEP);
    assert!(close(solver.particles[light].position[0], 0.3, 1e-4));
    assert!(close(solver.particles[heavy].position[0], 1.3, 1e-4));
}

#[test]
fn pinned_particle_holds_a_hanging_chain() {
    let mut solver = ParticleConstraintSolver::default();
    let pin = solver.add_particle(Particle::new([0.0, 2.0, 0.0], 0.0, 0.0));
    let middle = solver.add_particle(Particle::new([0.5, 2.0, 0.0], 1.0, 0.0));
    let end = solver.add_particle(Particle::new([1.0, 2.0, 0.0], 1.0, 0.0));
    solver.add_distance(pin, middle);
    solver.add_distance(middle, end);
    solver.iterations = 8;
    // Heavily damped so it has settled hanging down.
    solver.damping = 1.0;
    for _ in 0..600 {
        solver.step(STEP);
    }
    assert_eq!(solver.particles[pin].position, [0.0, 2.0, 0.0]);
    let span = vec3_len(vec3_sub(solver.particles[end].position, solver.particles[pin].position));
    assert!(close(span, 1.0, 0.02), "span {span}");
    // Swung down under the pin.
    assert!(solver.particles[end].position[1] < 1.2);
}

#[test]
fn floor_stops_a_falling_particle_at_its_radius() {
    let mut solver = ParticleConstraintSolver {
        floor: Some(0.5),
        ..Default::default()
    };
    solver.add_particle(Particle::new([0.0, 3.0, 0.0], 1.0, 0.1));
    for _ in 0..240 {
        solver.step(STEP);
    }
    assert!(close(solver.particles[0].position[1], 0.6, 1e-4));
    assert!(vec3_len(solver.mean_velocity(STEP)) < 0.05);
}

#[test]
fn friction_stops_sliding_on_the_floor() {
    let mut solver = ParticleConstraintSolver {
        floor: Some(0.0),
        friction: 0.6,
        damping: 0.0,
        ..Default::default()
    };
    solver.add_particle(Particle::new([0.0, 0.1, 0.0], 1.0, 0.1));
    solver.set_velocity([3.0, 0.0, 0.0], STEP);
    for _ in 0..60 {
        solver.step(STEP);
    }
    assert!(solver.velocity(0, STEP)[0].abs() < 0.01);
    assert!(solver.particles[0].position[0] < 0.1);
}

#[test]
fn rigid_cluster_keeps_its_shape_and_turns_with_a_push() {
    let mut solver = ParticleConstraintSolver {
        gravity: [0.0; 3],
        damping: 0.0,
        ..Default::default()
    };
    let points = [[0.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.3, 0.5, 0.0], [-0.3, 0.5, 0.1]];
    let members: Vec<usize> = points
        .iter()
        .map(|&p| solver.add_particle(Particle::new(p, 1.0, 0.0)))
        .collect();
    let cluster = solver.add_cluster(members.clone());
    // Push the top sideways: the body turns rather than shears.
    solver.push([0.0, 1.0, 0.0], [1.0, 0.0, 0.0], 0.3, STEP);
    for _ in 0..30 {
        solver.step(STEP);
    }
    for i in 0..points.len() {
        for j in i + 1..points.len() {
            let rest = vec3_len(vec3_sub(points[j], points[i]));
            let now = vec3_len(vec3_sub(solver.particles[j].position, solver.particles[i].position));
            assert!(close(rest, now, 1e-3), "{i}-{j}: {rest} vs {now}");
        }
    }
    let rotation = solver.clusters[cluster].rotation;
    assert!(rotation[3] < 0.9999, "the cluster turned: {rotation:?}");
    // The fitted rotation maps the rest shape onto the particles.
    let center = solver.cluster_center(cluster);
    for (&i, rest) in members.iter().zip(points) {
        let fitted = solver.clusters[cluster].transform_point(center, rest);
        assert!(vec3_len(vec3_sub(fitted, solver.particles[i].position)) < 1e-3);
    }
}

#[test]
fn bend_limit_keeps_a_knee_from_bending_forward() {
    let mut solver = ParticleConstraintSolver {
        gravity: [0.0; 3],
        damping: 0.0,
        ..Default::default()
    };
    // A pinned two-point "pelvis" so the cluster has a frame.
    let hip = solver.add_particle(Particle::new([0.0, 1.0, 0.0], 0.0, 0.0));
    let other = solver.add_particle(Particle::new([0.2, 1.0, 0.0], 0.0, 0.0));
    let cluster = solver.add_cluster(vec![hip, other]);
    let knee = solver.add_particle(Particle::new([0.0, 0.5, 0.0], 0.0, 0.0));
    let ankle = solver.add_particle(Particle::new([0.0, 0.0, 0.0], 1.0, 0.0));
    solver.add_distance(knee, ankle);
    solver.bend_limits.push(BendLimit {
        root: hip,
        joint: knee,
        end: ankle,
        cluster,
        forward: [0.0, 0.0, 1.0],
        hinge: None,
        max_side: 0.3,
    });
    // Kick the shin forward and sideways.
    solver.set_velocity([0.0, 0.0, 0.0], STEP);
    solver.particles[ankle].previous = [-0.01, 0.0, -0.04];
    for _ in 0..60 {
        solver.step(STEP);
        let shin = vec3_sub(solver.particles[ankle].position, solver.particles[knee].position);
        assert!(shin[2] <= 1e-4, "bent forward: {shin:?}");
        assert!(shin[0].abs() <= 0.3 * vec3_len(shin) + 1e-4, "out of plane: {shin:?}");
    }
}

/// With the thigh raised past level, "forward" is behind the knee: the hinge
/// axis keeps the shin folding under the thigh, not up over it.
#[test]
fn a_hinged_knee_folds_the_same_way_with_the_thigh_raised() {
    for degrees in [0.0_f32, 45.0, 90.0, 115.0] {
        let mut solver = ParticleConstraintSolver {
            gravity: [0.0; 3],
            damping: 0.0,
            ..Default::default()
        };
        let (sin, cos) = degrees.to_radians().sin_cos();
        let along = [0.0, -cos, sin];
        // The knee's front: straight ahead when standing, up with a level thigh.
        let front = [0.0, sin, cos];
        let hip = solver.add_particle(Particle::new([0.0; 3], 0.0, 0.0));
        let other = solver.add_particle(Particle::new([0.2, 0.0, 0.0], 0.0, 0.0));
        let cluster = solver.add_cluster(vec![hip, other]);
        let knee = solver.add_particle(Particle::new(vec3_scale(along, 0.5), 0.0, 0.0));
        let ankle = solver.add_particle(Particle::new(along, 1.0, 0.0));
        solver.add_distance(knee, ankle);
        solver.bend_limits.push(BendLimit {
            root: hip,
            joint: knee,
            end: ankle,
            cluster,
            forward: [0.0, 0.0, 1.0],
            hinge: Some([-1.0, 0.0, 0.0]),
            max_side: 0.3,
        });
        for (kick, folds) in [(0.04, false), (-0.04, true)] {
            solver.particles[ankle].position = along;
            solver.particles[ankle].previous = vec3_sub(along, vec3_scale(front, kick));
            for _ in 0..10 {
                solver.step(STEP);
            }
            let shin = vec3_sub(solver.particles[ankle].position, solver.particles[knee].position);
            let ahead = vec3_dot(shin, front);
            assert!(ahead <= 1e-3, "{degrees}: bent forward {shin:?}");
            if folds {
                assert!(ahead < -0.1, "{degrees}: did not fold {shin:?}");
            }
        }
    }
}

#[test]
fn direction_and_min_distance_limits_hold() {
    let mut solver = ParticleConstraintSolver {
        gravity: [0.0; 3],
        damping: 0.0,
        ..Default::default()
    };
    let a = solver.add_particle(Particle::new([0.0, 0.0, 0.0], 0.0, 0.0));
    let b = solver.add_particle(Particle::new([0.1, 0.0, 0.0], 0.0, 0.0));
    let cluster = solver.add_cluster(vec![a, b]);
    let end = solver.add_particle(Particle::new([0.0, -1.0, 0.0], 1.0, 0.0));
    solver.direction_limits.push(DirectionLimit {
        root: a,
        end,
        cluster,
        axis: [0.0, 0.0, 1.0],
        min_dot: -0.5,
    });
    solver.min_distances.push(MinDistance { a, b: end, min: 0.8 });
    solver.particles[end].position = [0.0, -0.1, -0.5];
    solver.particles[end].previous = [0.0, -0.1, -0.5];
    solver.step(STEP);
    let p = solver.particles[end].position;
    let length = vec3_len(p);
    assert!(length >= 0.8 - 1e-3, "{p:?}");
    assert!(p[2] / length >= -0.5 - 1e-3, "{p:?}");
}

#[test]
fn coincident_particles_stay_finite() {
    let mut solver = ParticleConstraintSolver {
        floor: Some(0.0),
        ..Default::default()
    };
    let a = solver.add_particle(Particle::new([0.0, 1.0, 0.0], 1.0, 0.1));
    let b = solver.add_particle(Particle::new([0.0, 1.0, 0.0], 1.0, 0.1));
    let c = solver.add_particle(Particle::new([0.0, 1.0, 0.0], 1.0, 0.1));
    solver.add_distance(a, b);
    solver.distances[0].rest = 0.3;
    solver.add_cluster(vec![a, b, c]);
    solver.min_distances.push(MinDistance { a, b: c, min: 0.2 });
    for _ in 0..120 {
        solver.step(STEP);
    }
    assert!(solver.particles.iter().all(|p| p.position.iter().all(|v| v.is_finite())));
}

#[test]
fn same_inputs_give_the_same_result_at_any_render_rate() {
    fn run(frames: usize, frame_dt: f32) -> [f32; 3] {
        let mut solver = ParticleConstraintSolver {
            floor: Some(0.0),
            ..Default::default()
        };
        let a = solver.add_particle(Particle::new([0.0, 1.0, 0.0], 1.0, 0.05));
        let b = solver.add_particle(Particle::new([0.4, 1.2, 0.0], 1.0, 0.05));
        solver.add_distance(a, b);
        let mut accumulator = 0.0;
        for _ in 0..frames {
            accumulator += frame_dt;
            while accumulator >= STEP {
                solver.step(STEP);
                accumulator -= STEP;
            }
        }
        solver.particles[b].position
    }
    // One second at 72 and 90 frames per second: the same 120 steps.
    let at_72 = run(72, 1.0 / 72.0);
    let at_90 = run(90, 1.0 / 90.0);
    assert!(vec3_len(vec3_sub(at_72, at_90)) < 0.02, "{at_72:?} vs {at_90:?}");
}

#[test]
fn attachment_draws_a_held_particle_to_the_hand_and_drags_its_neighbour() {
    let mut solver = ParticleConstraintSolver {
        gravity: [0.0; 3],
        ..Default::default()
    };
    let held = solver.add_particle(Particle::new([0.0, 0.0, 0.0], 1.0, 0.0));
    let other = solver.add_particle(Particle::new([0.5, 0.0, 0.0], 1.0, 0.0));
    solver.add_distance(held, other);
    solver.attachments.push(Attachment {
        particle: held,
        target: [0.0, 1.0, 0.0],
        compliance: 2e-5,
        max_speed: 3.0,
    });
    for _ in 0..240 {
        solver.step(STEP);
    }
    let p = solver.particles[held].position;
    assert!(vec3_len(vec3_sub(p, [0.0, 1.0, 0.0])) < 0.05, "held at {p:?}");
    let q = solver.particles[other].position;
    assert!(close(vec3_len(vec3_sub(q, p)), 0.5, 0.02), "neighbour at {q:?}");
    assert!(q[1] > 0.3, "the neighbour was dragged up: {q:?}");
}

#[test]
fn attachment_caps_how_fast_a_held_particle_is_pulled() {
    let mut solver = ParticleConstraintSolver {
        gravity: [0.0; 3],
        damping: 0.0,
        ..Default::default()
    };
    let held = solver.add_particle(Particle::new([0.0, 0.0, 0.0], 1.0, 0.0));
    solver.attachments.push(Attachment {
        particle: held,
        target: [0.0, 1.0, 0.0],
        compliance: 0.0,
        max_speed: 3.0,
    });
    // A metre away: a tenth of a second at 3 m/s covers 0.3 m, not the metre.
    for _ in 0..12 {
        solver.step(STEP);
    }
    let y = solver.particles[held].position[1];
    assert!(close(y, 0.3, 0.01), "pulled to {y}");
    // Close by, it lands on the hand.
    for _ in 0..240 {
        solver.step(STEP);
    }
    let y = solver.particles[held].position[1];
    assert!(close(y, 1.0, 1e-3), "held at {y}");
}

#[test]
fn max_speed_trims_velocity_and_leaves_positions() {
    let mut solver = ParticleConstraintSolver {
        gravity: [0.0; 3],
        damping: 0.0,
        max_speed: 6.0,
        ..Default::default()
    };
    let p = solver.add_particle(Particle::new([0.0; 3], 1.0, 0.0));
    solver.set_velocity([30.0, 0.0, 0.0], STEP);
    solver.step(STEP);
    let x = solver.particles[p].position[0];
    assert!(close(x, 30.0 * STEP, 1e-4), "moved to {x}");
    assert!(close(solver.velocity(p, STEP)[0], 6.0, 1e-2));
}
