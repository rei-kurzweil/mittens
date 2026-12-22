fn main() {
    for shader in [
        "shaders/triangle.vert",
        "shaders/triangle.frag",
        "shaders/surface.vert",
        "shaders/surface-skinned.vert",
        "shaders/surface-wave-grid.vert",
        "shaders/surface-splat.vert",
        "../assets/shaders/mesh-deformation.comp",
    ] {
        println!("cargo:rerun-if-changed={shader}");
    }
    // Shared GLSL includes (`#include <name>`); a directory reruns on any
    // change inside it.
    println!("cargo:rerun-if-changed={INCLUDE_DIR}");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("android")
        || std::env::var_os("CARGO_FEATURE_VULKAN_PROBE").is_none()
    {
        return;
    }
    let compiler = shaderc::Compiler::new().expect("initialize shader compiler");
    let mut options = shaderc::CompileOptions::new().expect("shader options");
    options.set_target_env(
        shaderc::TargetEnv::Vulkan,
        shaderc::EnvVersion::Vulkan1_0 as u32,
    );
    // The deformation kernel is shared with the desktop renderer; Android also
    // builds its 16-bit skin variant (PACKED_SKIN) for comparison.
    for (directory, name, kind, output, define) in [
        ("shaders", "triangle.vert", shaderc::ShaderKind::Vertex, "triangle.vert", None),
        ("shaders", "triangle.frag", shaderc::ShaderKind::Fragment, "triangle.frag", None),
        ("shaders", "surface.vert", shaderc::ShaderKind::Vertex, "surface.vert", None),
        ("shaders", "surface-skinned.vert", shaderc::ShaderKind::Vertex, "surface-skinned.vert", None),
        ("shaders", "surface-wave-grid.vert", shaderc::ShaderKind::Vertex, "surface-wave-grid.vert", None),
        ("shaders", "surface-splat.vert", shaderc::ShaderKind::Vertex, "surface-splat.vert", None),
        ("../assets/shaders", "mesh-deformation.comp", shaderc::ShaderKind::Compute, "mesh-deformation.comp", None),
        (
            "../assets/shaders",
            "mesh-deformation.comp",
            shaderc::ShaderKind::Compute,
            "mesh-deformation-packed.comp",
            Some("PACKED_SKIN"),
        ),
    ] {
        let source = std::fs::read_to_string(format!("{directory}/{name}")).expect("read shader");
        let mut variant = options.clone().expect("shader options");
        // A clone doesn't keep the include callback.
        variant.set_include_callback(include);
        if let Some(define) = define {
            variant.add_macro_definition(define, Some("1"));
        }
        let compiled = compiler
            .compile_into_spirv(&source, kind, &format!("{directory}/{name}"), "main", Some(&variant))
            .unwrap_or_else(|error| panic!("{output}: {error}"));
        let path = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
        std::fs::write(path.join(format!("{output}.spv")), compiled.as_binary_u8())
            .expect("write shader");
    }
}

const INCLUDE_DIR: &str = "../assets/shaders/include";

// `#include <name>` reads the shared include folder, `#include "path"`
// reads beside the including file (src/engine/graphics/shader_includes.rs
// does the same for runtime-compiled materials).
fn include(
    requested: &str,
    kind: shaderc::IncludeType,
    requesting: &str,
    _depth: usize,
) -> shaderc::IncludeCallbackResult {
    let path = match kind {
        shaderc::IncludeType::Standard => std::path::Path::new(INCLUDE_DIR).join(requested),
        shaderc::IncludeType::Relative => std::path::Path::new(requesting)
            .parent()
            .unwrap_or(std::path::Path::new(""))
            .join(requested),
    };
    let content = std::fs::read_to_string(&path)
        .map_err(|e| format!("#include {requested}: {}: {e}", path.display()))?;
    Ok(shaderc::ResolvedInclude {
        resolved_name: path.to_string_lossy().into_owned(),
        content,
    })
}
