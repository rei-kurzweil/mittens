use super::*;
use crate::utils::math::quat_from_axis_angle;

fn near(a: [f32; 3], b: [f32; 3]) -> bool {
    vec3_len(vec3_sub(a, b)) < 1e-4
}

#[test]
fn rotation_between_frames_maps_one_onto_the_other() {
    let from = frame([0.0, -1.0, 0.0], [1.0, 0.0, 0.0]).unwrap();
    let turn = quat_from_axis_angle([0.3, 1.0, -0.2], 1.1);
    let to = from.map(|axis| quat_rotate_vec3(turn, axis));
    let found = mat_to_quat(rotation_between(from, to));
    for axis in [[1.0, 0.0, 0.0], [0.0, 1.0, 0.0], [0.0, 0.0, 1.0]] {
        assert!(near(quat_rotate_vec3(found, axis), quat_rotate_vec3(turn, axis)));
    }
}

#[test]
fn frame_is_orthonormal_with_a_slanted_normal() {
    let f = frame([0.0, 0.0, 1.0], [1.0, 0.0, 0.5]).unwrap();
    assert!(near(f[1], [1.0, 0.0, 0.0]));
    assert!(near(f[2], vec3_cross(f[0], f[1])));
    assert!(frame([0.0, 1.0, 0.0], [0.0, 2.0, 0.0]).is_none());
}

#[test]
fn rigid_matrix_turns_about_a_moved_center() {
    let rotation = quat_from_axis_angle([0.0, 0.0, 1.0], std::f32::consts::FRAC_PI_2);
    let rest_center = [1.0, 0.0, 0.0];
    let center = [5.0, 1.0, 0.0];
    let m = rigid_matrix(rotation, vec3_sub(center, quat_rotate_vec3(rotation, rest_center)));
    assert!(near(transform_point(m, rest_center), center));
    // One metre along +X from the rest centre ends up one metre along +Y.
    assert!(near(transform_point(m, [2.0, 0.0, 0.0]), [5.0, 2.0, 0.0]));
    assert!(near(translation(mat4_mul(m, translation_matrix([2.0, 0.0, 0.0]))), [5.0, 2.0, 0.0]));
}

#[test]
fn rotation_matrix_matches_the_quaternion() {
    let q = quat_from_axis_angle([1.0, 2.0, 3.0], 0.7);
    let m = rotation_matrix(q);
    let p = [0.4, -1.2, 2.0];
    assert!(near(transform_point(m, p), quat_rotate_vec3(q, p)));
    let back = mat_to_quat(m);
    assert!(near(quat_rotate_vec3(back, p), quat_rotate_vec3(q, p)));
}
