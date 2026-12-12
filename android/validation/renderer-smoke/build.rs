fn main() {
    let compiler = shaderc::Compiler::new().unwrap();
    let mut options = shaderc::CompileOptions::new().unwrap();
    options.set_target_env(
        shaderc::TargetEnv::Vulkan,
        shaderc::EnvVersion::Vulkan1_0 as u32,
    );
    for (path, kind, name, packed) in [
        ("../../shaders/triangle.vert", shaderc::ShaderKind::Vertex, "triangle.vert", false),
        ("../../shaders/triangle.frag", shaderc::ShaderKind::Fragment, "triangle.frag", false),
        ("../../shaders/surface.vert", shaderc::ShaderKind::Vertex, "surface.vert", false),
        ("../../shaders/surface-skinned.vert", shaderc::ShaderKind::Vertex, "surface-skinned.vert", false),
        ("../../../assets/shaders/mesh-deformation.comp", shaderc::ShaderKind::Compute, "mesh-deformation.comp", false),
        ("../../../assets/shaders/mesh-deformation.comp", shaderc::ShaderKind::Compute, "mesh-deformation-packed.comp", true),
        ("../../shaders/surface-wave-grid.vert", shaderc::ShaderKind::Vertex, "surface-wave-grid.vert", false),
        ("../../shaders/surface-splat.vert", shaderc::ShaderKind::Vertex, "surface-splat.vert", false),
    ] {
        let path = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join(path);
        println!("cargo:rerun-if-changed={}", path.display());
        let source = std::fs::read_to_string(path).unwrap();
        let mut variant = options.clone().unwrap();
        if packed {
            variant.add_macro_definition("PACKED_SKIN", Some("1"));
        }
        let binary = compiler
            .compile_into_spirv(&source, kind, name, "main", Some(&variant))
            .unwrap();
        let output = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
        std::fs::write(output.join(format!("{name}.spv")), binary.as_binary_u8()).unwrap();
    }
}
