// Each fit directly holds one item. The hierarchy is the inventory.
export fn inventory_grid(name, size, offsets, spacing) {
    let root = T { name = name }
    let cells = []
    fn free_cell() {
        for cell in cells {
            if !cell.reserved && !cell.fit.query("transform") { return cell }
        }
        let index = len(cells)
        if index >= len(offsets) { return null }
        let fit = TOP.fit(size).shrink_only().on_top() { name = name + "_cell_" + index }
        let spot = T.position(offsets[index] * spacing, 0.0, 0.0) { fit }
        root.attach(spot)
        let cell = { fit = fit reserved = false }
        cells.push(cell)
        return cell
    }
    fn items() {
        let result = []
        for cell in cells {
            let item = cell.fit.query("transform")
            if item { result.push(item) }
        }
        return result
    }
    fn place(item, scale, on_leave) {
        if item.leave_inventory { return false }
        let cell = free_cell()
        if !cell { return false }
        // A second drop in the same frame must see the queued attachment.
        cell.reserved = true
        let reservation = { listener = null }
        reservation.listener = on_global("FrameTick", fn(event) {
            cell.reserved = false
            reservation.listener.remove()
        })
        cell.fit.attach(item)
        item.trs({ translation = [0.0, 0.0, 0.0]
            rotation_quat_xyzw = [-0.70710678, 0.0, 0.0, 0.70710678] scale = [1.0, 1.0, 1.0] })
        let watch = { listener = null }
        fn restore(pose) {
            if pose {
                item.world_trs({ translation = pose.translation rotation_quat_xyzw = pose.rotation_quat_xyzw scale = scale })
            }
            watch.listener.remove()
            item.leave_inventory = null
            on_leave()
        }
        item.leave_inventory = restore
        // GrabStart precedes native reparenting. PointerGrabbed is emitted
        // after reparenting, when the fitted transform can be written again.
        watch.listener = on_global("PointerGrabbed", fn(event) {
            if event.target == item { restore(item.world_trs()) }
        })
        return true
    }
    return { root = root items = items place = place }
}
