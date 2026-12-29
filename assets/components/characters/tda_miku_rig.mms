import { install_avatar_equipment, install_wrist_slots } from "./avatar_equipment.mms"

// Runtime adaptation for the optional TDA export. Joint names are the names
// retained by its importer; the numeric suffixes distinguish the two sides.
export fn miku_secondary_motion() -> any {
    return SecondaryMotion {
        for root in ["[name='������.R_032']", "[name='������.L_041']"] {
            SpringBone.from_root(root).stiffness(2.4).drag_force(0.55)
                .colliders(["#miku_hand_colliders", "#miku_head_collider"])
                .hit_radius(0.025)
                .gravity(0.8, [0, -1, 0]).virtual_end_length_ratio(1.0)
        }
        // The exported skirt tips point up. Extend each chain downward from
        // its last weighted joint with a virtual endpoint. Limit the front
        // around +Z more tightly so it holds its flare over the inner layers.
        for panel in [
            { joints = ["0_0_0176", "1_0_0177", "2_0_0178"] swing = 3 },
            { joints = ["0_1_0179", "1_1_0180", "2_1_0181"] swing = 6 },
            { joints = ["0_2_0182", "1_2_0163", "2_2_0184"] swing = 12 },
            { joints = ["0_3_0185", "1_3_0186", "2_3_0187"] swing = 12 },
            { joints = ["0_4_0188", "1_4_0189", "2_4_0190"] swing = 12 },
            { joints = ["0_5_0191", "1_5_0192", "2_5_0193"] swing = 12 },
            { joints = ["0_6_0194", "1_6_0195", "2_6_0196"] swing = 12 },
            { joints = ["0_7_0197", "1_7_00", "2_7_0198"] swing = 6 },
        ] {
            SpringBone("miku_skirt_" + panel.joints[0]).virtual_end_length_ratio(1.0) {
                for joint in panel.joints {
                    SpringJoint("[name='������������_" + joint + "']")
                        .stiffness(4.0).drag_force(0.65).max_swing(panel.swing)
                }
            }
        }
    }
}

export fn miku_spring_colliders() -> any {
    return SpringColliders {
        SpringCollider.spheres(["[name='������.L_0104']", "[name='������.R_059']"], 0.11) {
            name = "miku_hand_colliders"
        }
        // The center bang root follows the head and sits above the eye line.
        SpringCollider.sphere("[name='���������_021']", 0.13) {
            name = "miku_head_collider"
        }
    }
}

export fn install_miku_equipment(model: any) {
    let down = -Math.pi / 2.0
    install_avatar_equipment(model, [
        ["���D.L_0162", [1.55, -2.0, 0.0], 2.05, down],
        ["���D.R_0172", [-1.55, -2.0, 0.0], 2.05, down],
        ["���������2_010", [0.0, 0.2, -3.35], 2.6, down],
        ["���_012", [0.0, 2.65, 0.0], 2.15, down]
    ])
    install_wrist_slots(model, [
        ["left", "������.L_0104", "���������.L_0115", "���������.L_0118", "���������.L_0109"],
        ["right", "������.R_059", "���������.R_070", "���������.R_073", "���������.R_064"],
    ])
}

// AVC splices the head away from the torso and solves shoulder/elbow/wrist as
// a direct chain. This export nests the right shoulder beneath the tongue
// and inserts twist joints before both elbows and wrists. Keep the weighted
// helpers on the arm while giving the solver direct parents. Each new local
// pose is inverse(new parent bind matrix) * joint bind matrix, in GLB units,
// so translations multiply by the import scale baked into the rig.
export fn prepare_miku_arms(model: any, import_scale: f32) -> bool {
    let links = [
        ["���������2_010", "���.R_054", [-0.234880, 2.184774, -0.003031], [-0.528596, 0.388626, 0.585067, 0.476710]],
        ["���.R_055", "������.R_057", [0, 2.742810, 0], [0.001809, -0.000006, 0.015105, 0.999884]],
        ["������.R_057", "������.R_059", [0, 2.411374, 0], [-0.019763, -0.000248, -0.030723, 0.999333]],
        ["���.L_0100", "������.L_0102", [0, 2.742811, 0], [-0.001809, 0.000002, 0.015105, 0.999884]],
        ["������.L_0102", "������.L_0104", [0, 2.411374, 0], [0.019763, 0.000253, -0.030723, 0.999333]],
    ]
    for link in links {
        let parent = model.query("[name='" + link[0] + "']")
        let child = model.query("[name='" + link[1] + "']")
        if !parent || !child { return false }
        parent.attach(child)
        let t = link[2]
        child.trs({ translation = [t[0] * import_scale, t[1] * import_scale, t[2] * import_scale]
            rotation_quat_xyzw = link[3] scale = [1, 1, 1] })
    }
    return true
}
