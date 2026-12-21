//! Subway Station portal bake: renders, offscreen, the view out of each of
//! the line's two tunnel portals and the upper line's back portal (out of
//! the mountain onto the coast) from inside its tunnel, and writes it as
//! glow splats (positions, sizes and colours) for the scene's portal glow:
//! assets/components/towns/subway_portal_view.mms. Test-only.
//!
//! The scene (examples/subway-station.mms) loads with XR off, its portal
//! glow at zero intensity (so the capture sees only the outside), its
//! portals' dark films off (PORTAL_FILMS) and both its
//! inside and outside loaded (LOAD_EVERYTHING). Each camera
//! stands on the track SUBWAY_BAKE_DISTANCE metres before its portal at about
//! eye height in a car, looking along the track toward the opening. The
//! image (SUBWAY_BAKE_SIZE square, SUBWAY_BAKE_FOV degrees) is averaged into
//! SUBWAY_BAKE_GRID x SUBWAY_BAKE_GRID cells; each cell whose ray passes
//! through the portal opening becomes one splat on a plane just inside the
//! portal, where that ray crosses it, in the cell's average colour, sized to
//! overlap its neighbours. If the image came out upside down (the sky's blue
//! found at the bottom), rows are read bottom-up; if mirrored (the cells
//! whose rays go through the opening come out darker than their mirror
//! images), columns are read right to left. Both are decided on the east
//! capture (sky above grass) and kept for the others: the back view has the
//! sea, bluer than its sky, filling its lower half.
//!
//! Also saves each capture as PNG (SUBWAY_BAKE_PNG_DIR, default
//! target/subway-portal-bake) to check what was baked.
//!
//! cargo test --release --lib bake_subway_portal_views -- --ignored --nocapture
use super::*;
use std::fmt::Write as _;
use vulkano::command_buffer::CopyImageToBufferInfo;

const FRAME_SEC: f64 = 1. / 75.;
const SCENE: &str = "examples/subway-station.mms";
const OUTPUT: &str = "assets/components/towns/subway_portal_view.mms";
// From subway_loop_layout: the half circles' centres are at
// (+-STRAIGHT_HALF, 0) with radius CURVE_RADIUS, leaving the cliff (z = 0)
// heading straight out at x = +-(STRAIGHT_HALF + CURVE_RADIUS); the tunnel is
// 2 * TUNNEL_HALF_WIDTH wide and TUNNEL_HEIGHT tall.
const STRAIGHT_HALF: f32 = 30.0;
const CURVE_RADIUS: f32 = 30.0;
const TUNNEL_HALF_WIDTH: f32 = 3.0;
const TUNNEL_HEIGHT: f32 = 6.0;
// The splats' plane, just inside the cliff face (z from -1 to 0).
const SPLAT_PLANE_Z: f32 = -2.0;
// Eye height in a car above the tunnel floor: rail top 0.56 + floor 0.95 + 1.5.
const EYE_Y: f32 = 3.0;
// From subway_loop_layout's upper line: its tunnel (x 9 to 15, floor at the
// slab top 7, as tall as the lower one) ends at upper.min_z and runs on out
// of the back portal (subway_back_line: its dark film 1 m further out). The
// back splats' plane is just inside the film.
const UPPER_X: f32 = 12.0;
const UPPER_FLOOR: f32 = 7.0;
const UPPER_MIN_Z: f32 = -86.0;
const BACK_SPLAT_PLANE_Z: f32 = UPPER_MIN_Z - 0.3;

/// A portal opening: a rectangle in a plane of constant z, centred on x,
/// from floor up TUNNEL_HEIGHT.
#[derive(Clone, Copy)]
struct Opening {
    plane_z: f32,
    x: f32,
    floor: f32,
}

/// How the capture's pixels map to the view: read rows bottom-up, columns
/// right to left.
#[derive(Clone, Copy)]
struct Orientation {
    flipped: bool,
    mirrored: bool,
}

fn env_or<T: std::str::FromStr>(name: &str, default: T) -> T {
    std::env::var(name)
        .ok()
        .and_then(|value| value.parse().ok())
        .unwrap_or(default)
}

fn normalize(v: [f32; 3]) -> [f32; 3] {
    let length = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt().max(1e-6);
    [v[0] / length, v[1] / length, v[2] / length]
}

fn cross(a: [f32; 3], b: [f32; 3]) -> [f32; 3] {
    [a[1] * b[2] - a[2] * b[1], a[2] * b[0] - a[0] * b[2], a[0] * b[1] - a[1] * b[0]]
}

/// The camera on the east half circle, `distance` metres of track before
/// the portal, and its forward direction along the track toward it. The
/// west one is its mirror image in x.
fn east_camera(distance: f32) -> ([f32; 3], [f32; 3]) {
    // subway_loop_point's east half circle: angle a puts the track at
    // (half + r sin a, -r cos a), travelling (cos a, sin a); the portal is
    // at a = pi / 2.
    let a = std::f32::consts::FRAC_PI_2 - distance / CURVE_RADIUS;
    let position = [STRAIGHT_HALF + CURVE_RADIUS * a.sin(), EYE_Y, -CURVE_RADIUS * a.cos()];
    (position, normalize([a.cos(), 0.0, a.sin()]))
}

/// Both eyes at one point (only eye 0 is rendered).
fn cameras(position: [f32; 3], forward: [f32; 3], projection: [[f32; 4]; 4]) -> Vec<CameraData> {
    let target = std::array::from_fn(|i| position[i] + forward[i]);
    let rotation = TransformComponent::look_at_world_rotation(position, target).unwrap();
    let camera = TransformComponent::new()
        .with_position(position[0], position[1], position[2])
        .with_rotation_quat(quat_mul(rotation, quat_rotation_y(std::f32::consts::PI)));
    let eye = CameraData {
        view: mat4_inverse(camera.transform.model).unwrap(),
        proj: projection,
        transform: Default::default(),
    };
    vec![eye.clone(), eye]
}

struct Splat {
    position: [f32; 3],
    radius: f32,
    color: [f32; 3],
}

/// Average the capture into grid cells and keep those whose ray passes
/// through the portal opening, as splats on the plane inside it. The
/// orientation is found from this capture unless one is given, and returned.
#[allow(clippy::too_many_arguments)]
fn splats_from_capture(
    rgba: &[u8],
    size: u32,
    grid: u32,
    fov: f32,
    position: [f32; 3],
    forward: [f32; 3],
    opening: Opening,
    known: Option<Orientation>,
) -> (Vec<Splat>, Orientation) {
    let cell = size / grid;
    let mut averages = vec![[0f32; 3]; (grid * grid) as usize];
    for gy in 0..grid {
        for gx in 0..grid {
            let mut sum = [0f32; 3];
            for py in gy * cell..(gy + 1) * cell {
                for px in gx * cell..(gx + 1) * cell {
                    let i = ((py * size + px) * 4) as usize;
                    for c in 0..3 {
                        sum[c] += rgba[i + c] as f32 / 255.0;
                    }
                }
            }
            let n = (cell * cell) as f32;
            averages[(gy * grid + gx) as usize] = sum.map(|v| v / n);
        }
    }
    // Sky (bluer than green) belongs at the top: if the bottom half is
    // bluer, the image is upside down.
    let blueness = |rows: std::ops::Range<u32>| -> f32 {
        rows.flat_map(|gy| (0..grid).map(move |gx| (gy, gx)))
            .map(|(gy, gx)| {
                let c = averages[(gy * grid + gx) as usize];
                c[2] - c[1]
            })
            .sum()
    };
    let flipped = match known {
        Some(known) => known.flipped,
        None => blueness(grid / 2..grid) > blueness(0..grid / 2),
    };
    if flipped && known.is_none() {
        eprintln!("subway portal bake: image is upside down; reading rows bottom-up");
    }

    let right = normalize(cross(forward, [0.0, 1.0, 0.0]));
    let up = cross(right, forward);
    let half = (0.5 * fov.to_radians()).tan();
    let cell_angle = 2.0 * half / grid as f32;
    // The opening is brighter than the tunnel round it: read the columns
    // whichever way puts the brighter cells in it.
    let luminance = |c: [f32; 3]| 0.2126 * c[0] + 0.7152 * c[1] + 0.0722 * c[2];
    let opening_brightness = |mirrored: bool| -> f32 {
        let mut total = 0.0;
        for gy in 0..grid {
            for gx in 0..grid {
                let column = if mirrored { grid - 1 - gx } else { gx };
                if cell_hit(gx, gy, grid, half, flipped, right, up, forward, position, opening).is_some() {
                    total += luminance(averages[(gy * grid + column) as usize]);
                }
            }
        }
        total
    };
    let mirrored = match known {
        Some(known) => known.mirrored,
        None => opening_brightness(true) > opening_brightness(false),
    };
    if mirrored && known.is_none() {
        eprintln!("subway portal bake: image is mirrored; reading columns right to left");
    }
    let mut splats = Vec::new();
    for gy in 0..grid {
        for gx in 0..grid {
            let Some((hit, distance)) = cell_hit(gx, gy, grid, half, flipped, right, up, forward, position, opening) else {
                continue;
            };
            let column = if mirrored { grid - 1 - gx } else { gx };
            splats.push(Splat {
                position: hit,
                // Overlap the neighbouring cells' splats.
                radius: 1.6 * distance * cell_angle,
                color: averages[(gy * grid + column) as usize],
            });
        }
    }
    (splats, Orientation { flipped, mirrored })
}

/// Where cell (gx, gy)'s ray crosses the splat plane, and how far away, if
/// that's inside the portal opening.
#[allow(clippy::too_many_arguments)]
fn cell_hit(
    gx: u32,
    gy: u32,
    grid: u32,
    half: f32,
    flipped: bool,
    right: [f32; 3],
    up: [f32; 3],
    forward: [f32; 3],
    position: [f32; 3],
    opening: Opening,
) -> Option<([f32; 3], f32)> {
    let u = (gx as f32 + 0.5) / grid as f32 * 2.0 - 1.0;
    let mut v = 1.0 - (gy as f32 + 0.5) / grid as f32 * 2.0;
    if flipped {
        v = -v;
    }
    let ray: [f32; 3] = std::array::from_fn(|i| forward[i] + u * half * right[i] + v * half * up[i]);
    if ray[2].abs() < 1e-4 {
        return None;
    }
    let t = (opening.plane_z - position[2]) / ray[2];
    if t <= 0.0 {
        return None;
    }
    let hit: [f32; 3] = std::array::from_fn(|i| position[i] + t * ray[i]);
    let inside = (hit[0] - opening.x).abs() < TUNNEL_HALF_WIDTH - 0.3
        && hit[1] > opening.floor + 0.3
        && hit[1] < opening.floor + TUNNEL_HEIGHT - 0.3;
    if !inside {
        return None;
    }
    let distance = t * (ray[0] * ray[0] + ray[1] * ray[1] + ray[2] * ray[2]).sqrt();
    Some((hit, distance))
}

fn write_splats(out: &mut String, name: &str, splats: &[Splat]) {
    let _ = writeln!(out, "        {name} = [");
    for s in splats {
        let _ = writeln!(
            out,
            "            [{:.3}, {:.3}, {:.3}, {:.3}, {:.3}, {:.3}, {:.3}],",
            s.position[0], s.position[1], s.position[2], s.radius, s.color[0], s.color[1], s.color[2]
        );
    }
    let _ = writeln!(out, "        ]");
}

#[test]
#[ignore = "requires Vulkan; bakes examples/subway-station.mms's portal views"]
fn bake_subway_portal_views() -> Result<(), Box<dyn Error>> {
    let size: u32 = env_or("SUBWAY_BAKE_SIZE", 192u32);
    let grid: u32 = env_or("SUBWAY_BAKE_GRID", 16u32);
    let fov: f32 = env_or("SUBWAY_BAKE_FOV", 40.0);
    let distance: f32 = env_or("SUBWAY_BAKE_DISTANCE", 14.0);
    assert!(grid > 1 && size % grid == 0, "SUBWAY_BAKE_SIZE must be a multiple of SUBWAY_BAKE_GRID");
    let png_dir = PathBuf::from(
        std::env::var("SUBWAY_BAKE_PNG_DIR").unwrap_or_else(|_| "target/subway-portal-bake".into()),
    );
    std::fs::create_dir_all(&png_dir)?;

    let context = RendererContext::new(None, None, None)?;
    let mut renderer = VulkanoState::new(
        context.clone(),
        RendererOutput::Xr(Format::B8G8R8A8_UNORM),
        MsaaMode::Msaa4x,
    )?;
    let mut scene = Universe::new(Default::default());
    let clock = Arc::new(ProfileClock(std::sync::atomic::AtomicU64::new(0f64.to_bits())));
    scene.systems.clock.set_driver(clock.clone());

    let mut source = std::fs::read_to_string(SCENE)?;
    for (from, to) in [
        ("let use_xr = true", "let use_xr = false"),
        ("let PORTAL_GLOW = 1.2", "let PORTAL_GLOW = 0.0"),
        ("let PORTAL_FILMS = true", "let PORTAL_FILMS = false"),
        // Keep what's outside loaded though the player starts inside.
        ("let LOAD_EVERYTHING = false", "let LOAD_EVERYTHING = true"),
    ] {
        assert!(source.contains(from), "{SCENE} no longer contains `{from}`");
        source = source.replace(from, to);
    }
    scene.load_mms_source_at_path(&source, SCENE)?;

    let mut uploader = Uploader {
        renderer: &mut renderer,
        mesh: 1000,
        texture: 1000,
    };
    let prepare = |scene: &mut Universe, uploader: &mut Uploader<'_>| {
        scene.systems.prepare_render(
            &mut scene.world,
            &mut scene.visuals,
            &mut scene.render_assets,
            uploader,
            &mut scene.command_queue,
        );
    };
    let mut frame = 0u64;
    let mut step = |scene: &mut Universe, uploader: &mut Uploader<'_>| {
        clock.0.store(
            (frame as f64 * FRAME_SEC).to_bits(),
            std::sync::atomic::Ordering::Relaxed,
        );
        frame += 1;
        scene.update(FRAME_SEC as f32, &Default::default());
        prepare(scene, uploader);
    };
    // Settle: textures, implicit clouds and shaders. The train waits at the
    // station meanwhile, nowhere near the portals.
    for _ in 0..60 {
        step(&mut scene, &mut uploader);
    }
    for (_, instance) in scene.visuals.materials.instances() {
        if let Some(custom) = scene
            .visuals
            .materials
            .definition(instance.definition)
            .and_then(|d| d.custom.as_ref())
        {
            let started = Instant::now();
            while custom.compiled.get().is_none() && started.elapsed() < Duration::from_secs(30) {
                std::thread::sleep(Duration::from_millis(5));
            }
            custom
                .compiled
                .get()
                .ok_or("shader compile timeout")?
                .as_ref()
                .map_err(Clone::clone)?;
        }
    }
    for _ in 0..30 {
        step(&mut scene, &mut uploader);
    }

    let output = Image::new(
        context.memory_allocator().clone(),
        ImageCreateInfo {
            image_type: ImageType::Dim2d,
            format: Format::B8G8R8A8_UNORM,
            extent: [size, size, 1],
            array_layers: 2,
            usage: ImageUsage::COLOR_ATTACHMENT | ImageUsage::TRANSFER_SRC,
            ..Default::default()
        },
        Default::default(),
    )?;
    let eye = ImageView::new(
        output.clone(),
        ImageViewCreateInfo {
            view_type: vulkano::image::view::ImageViewType::Dim2d,
            subresource_range: ImageSubresourceRange {
                array_layers: 0..1,
                ..output.subresource_range()
            },
            ..ImageViewCreateInfo::from_image(&output)
        },
    )?;
    let mut projection = scene.visuals.camera_proj_for(CameraTarget::Window);
    let focal = (0.5 * fov.to_radians()).tan().recip();
    projection[1][1] = projection[1][1].signum() * focal;
    projection[0][0] = focal;

    let mut baked = Vec::new();
    let (east_position, east_forward) = east_camera(distance);
    let views = [
        ("east", east_position, east_forward, Opening { plane_z: SPLAT_PLANE_Z, x: STRAIGHT_HALF + CURVE_RADIUS, floor: 0.0 }),
        (
            "west",
            [-east_position[0], east_position[1], east_position[2]],
            [-east_forward[0], east_forward[1], east_forward[2]],
            Opening { plane_z: SPLAT_PLANE_Z, x: -(STRAIGHT_HALF + CURVE_RADIUS), floor: 0.0 },
        ),
        // The upper line's straight track, looking north out of the back.
        (
            "back",
            [UPPER_X, UPPER_FLOOR + EYE_Y, BACK_SPLAT_PLANE_Z + distance],
            [0.0, 0.0, -1.0],
            Opening { plane_z: BACK_SPLAT_PLANE_Z, x: UPPER_X, floor: UPPER_FLOOR },
        ),
    ];
    let mut orientation = None;
    for (name, position, forward, opening) in views {
        step(&mut scene, &mut uploader);
        scene.visuals.set_xr_camera(cameras(position, forward, projection));
        uploader
            .renderer
            .submit_xr_eye_to_view(&mut scene.visuals, 0, [size, size], 2, eye.clone())?;

        let readback = Buffer::new_slice::<u8>(
            context.memory_allocator().clone(),
            BufferCreateInfo {
                usage: BufferUsage::TRANSFER_DST,
                ..Default::default()
            },
            AllocationCreateInfo {
                memory_type_filter: MemoryTypeFilter::PREFER_HOST
                    | MemoryTypeFilter::HOST_RANDOM_ACCESS,
                ..Default::default()
            },
            (size * size * 4) as u64,
        )?;
        let mut commands = AutoCommandBufferBuilder::primary(
            uploader.renderer.command_buffer_allocator.clone(),
            context.graphics_queue().queue_family_index(),
            CommandBufferUsage::OneTimeSubmit,
        )?;
        let mut copy = CopyImageToBufferInfo::image_buffer(output.clone(), readback.clone());
        copy.regions[0].image_subresource.array_layers = 0..1;
        commands.copy_image_to_buffer(copy)?;
        let complete = uploader
            .renderer
            .submission_future
            .take()
            .ok_or("no submission to read back")?
            .then_execute(context.graphics_queue().clone(), commands.build()?)?
            .then_signal_fence_and_flush()?;
        complete.wait(None)?;
        uploader.renderer.submission_future = Some(complete.boxed());
        // BGRA to RGBA.
        let rgba: Vec<u8> = readback
            .read()?
            .chunks_exact(4)
            .flat_map(|p| [p[2], p[1], p[0], 255])
            .collect();
        let png = png_dir.join(format!("subway-portal-{name}.png"));
        image::save_buffer(&png, &rgba, size, size, image::ColorType::Rgba8)?;
        let (splats, found) =
            splats_from_capture(&rgba, size, grid, fov, position, forward, opening, orientation);
        orientation = Some(found);
        println!("subway portal bake: {name}: {} splats; capture {}", splats.len(), png.display());
        baked.push((name, splats));
    }

    let mut out = String::new();
    let _ = writeln!(out, "// Generated by bake_subway_portal_views");
    let _ = writeln!(out, "// (src/engine/graphics/vulkano_subway_portal_bake.rs); don't edit by hand:");
    let _ = writeln!(out, "//   cargo test --release --lib bake_subway_portal_views -- --ignored --nocapture");
    let _ = writeln!(out, "// The view out of each Subway Station portal (east, west, and the upper line's");
    let _ = writeln!(out, "// back portal) from inside its tunnel, as glow");
    let _ = writeln!(out, "// splats: [x, y, z, radius, r, g, b] (world metres, linear colour). Settings:");
    let _ = writeln!(out, "// {size} px, {grid} x {grid} cells, {fov} degrees, {distance} m from the portal.");
    let _ = writeln!(out, "export fn subway_portal_view() -> any {{");
    let _ = writeln!(out, "    return {{");
    let _ = writeln!(out, "        baked = true");
    for (name, splats) in &baked {
        write_splats(&mut out, name, splats);
    }
    let _ = writeln!(out, "    }}");
    let _ = writeln!(out, "}}");
    std::fs::write(OUTPUT, out)?;
    println!("subway portal bake: wrote {OUTPUT}");
    Ok(())
}
