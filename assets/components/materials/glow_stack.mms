// Glow stacks: a run of glow layers (glow_splat.mms halos), such as a
// window's god ray stepping into a room, drawn with as many layers as the
// graphics settings ask for (GraphicsSettings.glow.layer_scale()).
//
// Author the stack at full quality: a list of layers, each
// { position = [x, y, z] size = [width, height, radius] color = [r, g, b, a] }
// (size as glow_rect: a rectangle in local XY, its edge radius soft). The
// stack draws round(len(layers) x scale) of them, at least one, resampled
// from the authored run so its total brightness stays put:
// - each drawn layer stands for an equal slice of the authored run;
// - its alpha is the authored alpha in that slice, so fewer layers are each
//   brighter and more layers each fainter;
// - it sits at that slice's alpha-weighted middle, its position, size and
//   colour interpolated between the authored layers either side.
// At scale 1 the authored layers draw exactly as written.
//
// Halos take their material from an ancestor (a gaussian_glow_material()
// or glow_material() above the stack), so every stack under one material
// stays one instanced draw at any layer count. A layer scale change
// rebuilds only the stacks whose count changed.
//
// glow_stack(layers): a T to place under the glow material.
// glow_layer_count(authored, scale) and resample_glow_layers(layers, count)
// are the counting and resampling on their own (tests, previews).

// Live stacks: { holder, layers, count, group }.
let stacks = { live = [] listening = false }

export fn glow_layer_count(authored, scale) {
    return Math.max(1, Math.round(authored * scale))
}

fn mix(a, b, f) { return a + (b - a) * f }

fn mix_all(a, b, f) {
    let out = []
    for i in range(len(a)) { out.push(mix(a[i], b[i], f)) }
    return out
}

export fn resample_glow_layers(layers, count) {
    let authored = len(layers)
    let last = authored - 1
    // Authored layer j spreads its alpha evenly over [j - 0.5, j + 0.5].
    let width = authored * 1.0 / count
    let out = []
    for i in range(count) {
        let lo = i * width - 0.5
        let hi = lo + width
        let mass = 0.0
        let moment = 0.0
        for j in range(authored) {
            let a = Math.max(lo, j - 0.5)
            let b = Math.min(hi, j + 0.5)
            if b > a {
                let m = layers[j].color[3] * (b - a)
                mass = mass + m
                moment = moment + m * (a + b) / 2.0
            }
        }
        let x = (lo + hi) / 2.0
        if mass > 0.0 { x = moment / mass }
        x = Math.min(Math.max(x, 0.0), last * 1.0)
        let k = Math.min(Math.floor(x), Math.max(last - 1, 0))
        let f = 0.0
        let next = k
        if last > 0 {
            f = x - k
            next = k + 1
        }
        let rgb = mix_all(layers[k].color, layers[next].color, f)
        out.push({ position = mix_all(layers[k].position, layers[next].position, f)
            size = mix_all(layers[k].size, layers[next].size, f)
            color = [rgb[0], rgb[1], rgb[2], mass] })
    }
    return out
}

fn build_group(layers) {
    return T {
        for layer in layers {
            T.position(layer.position[0], layer.position[1], layer.position[2])
                .scale(layer.size[0], layer.size[1], layer.size[2]) {
                R.octagon() { C.rgba(layer.color[0], layer.color[1], layer.color[2], layer.color[3]) }
            }
        }
    }
}

fn rebuild(stack, scale) {
    let count = glow_layer_count(len(stack.layers), scale)
    if count == stack.count { return }
    if stack.group { stack.group.remove_subtree() }
    let group = build_group(resample_glow_layers(stack.layers, count))
    stack.holder.attach(group)
    stack.group = group
    stack.count = count
}

fn listen() {
    if stacks.listening { return }
    stacks.listening = true
    on_global("DataEvent", fn(event) {
        if event == "GraphicsSettingsChanged" {
            let scale = GraphicsSettings.glow.layer_scale()
            let kept = []
            for stack in stacks.live {
                if stack.holder.is_alive() {
                    rebuild(stack, scale)
                    kept.push(stack)
                }
            }
            stacks.live = kept
        }
    })
}

export fn glow_stack(layers) {
    let holder = T { name = "glow_stack" }
    let stack = { holder = holder layers = layers count = 0 group = null }
    rebuild(stack, GraphicsSettings.glow.layer_scale())
    stacks.live.push(stack)
    listen()
    return holder
}
