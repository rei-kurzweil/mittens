// A receiver or sheet is a bounded face in its Transform's local XY plane.
export fn fastening_surface(node, width, height) {
    return { node = node width = width height = height }
}

fn rotate(q, v) {
    let cross = [q[1] * v[2] - q[2] * v[1], q[2] * v[0] - q[0] * v[2], q[0] * v[1] - q[1] * v[0]]
    let twice = [2.0 * cross[0], 2.0 * cross[1], 2.0 * cross[2]]
    return [v[0] + q[3] * twice[0] + q[1] * twice[2] - q[2] * twice[1],
        v[1] + q[3] * twice[1] + q[2] * twice[0] - q[0] * twice[2],
        v[2] + q[3] * twice[2] + q[0] * twice[1] - q[1] * twice[0]]
}

export fn fastening_local(pose, point) {
    let q = pose.rotation_quat_xyzw
    let v = rotate([-q[0], -q[1], -q[2], q[3]], [point[0] - pose.translation[0],
        point[1] - pose.translation[1], point[2] - pose.translation[2]])
    return [v[0] / pose.scale[0], v[1] / pose.scale[1], v[2] / pose.scale[2]]
}

export fn fastening_world(pose, point) {
    let v = rotate(pose.rotation_quat_xyzw, [point[0] * pose.scale[0], point[1] * pose.scale[1], point[2] * pose.scale[2]])
    return [v[0] + pose.translation[0], v[1] + pose.translation[1], v[2] + pose.translation[2]]
}

fn crossing(surface, base, tip) {
    let pose = surface.node.world_trs()
    let a = fastening_local(pose, base)
    let b = fastening_local(pose, tip)
    if a[2] < 0.0 || b[2] > 0.0 || a[2] - b[2] < 0.0001 { return null }
    let u = a[2] / (a[2] - b[2])
    let x = a[0] + u * (b[0] - a[0])
    let y = a[1] + u * (b[1] - a[1])
    if Math.abs(x) > surface.width / 2.0 || Math.abs(y) > surface.height / 2.0 { return null }
    return u
}

// The shank must cross the near face first and then the receiver. The
// receiver owns the bond, so both objects follow it without a physics joint.
export fn surface_fastener(node, base, tip, strength) {
    fn pierces(sheet, receiver) {
        if sheet.node == receiver.node || strength <= 0.0 { return false }
        let pose = node.world_trs()
        let a = fastening_world(pose, base)
        let b = fastening_world(pose, tip)
        let first = crossing(sheet, a, b)
        let second = crossing(receiver, a, b)
        return first != null && second != null && first < second
    }
    fn fasten(sheet, receiver) {
        if !pierces(sheet, receiver) { return null }
        let sheet_pose = sheet.node.world_trs()
        let tack_pose = node.world_trs()
        receiver.node.attach(sheet.node)
        sheet.node.world_trs(sheet_pose)
        sheet.node.attach(node)
        node.world_trs(tack_pose)
        return { sheet = sheet receiver = receiver fastener = node strength = strength }
    }
    return { pierces = pierces fasten = fasten strength = strength }
}
