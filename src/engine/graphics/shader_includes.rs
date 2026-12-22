//! `#include` for GLSL compiled at runtime (custom material fragments, on
//! desktop and Android). `#include <name>` reads the shared include folder
//! (`assets/shaders/include`); `#include "path"` reads beside the file that
//! includes it. Shaders opt in with
//! `#extension GL_GOOGLE_include_directive : require`.
//!
//! Build-time shaders resolve the same folder themselves: the
//! `vulkano_shaders::shader!` macros list it under `include`, and
//! `android/build.rs` has its own callback.
use std::path::{Path, PathBuf};

pub const INCLUDE_DIR: &str = "assets/shaders/include";

/// The include folder for a shader at `uri`: the `include` folder beside it
/// (every material shader lives in `assets/shaders`, so this also works for
/// Android's absolute asset paths), else `INCLUDE_DIR` from the working
/// directory (sources compiled without a file, such as tests).
pub fn include_root(uri: &str) -> PathBuf {
    match Path::new(uri).parent().map(|dir| dir.join("include")) {
        Some(dir) if dir.is_dir() => dir,
        _ => PathBuf::from(INCLUDE_DIR),
    }
}

pub fn resolve(
    root: &Path,
    requested: &str,
    kind: shaderc::IncludeType,
    requesting: &str,
) -> shaderc::IncludeCallbackResult {
    let path = match kind {
        shaderc::IncludeType::Standard => root.join(requested),
        shaderc::IncludeType::Relative => Path::new(requesting)
            .parent()
            .unwrap_or(Path::new(""))
            .join(requested),
    };
    let content = std::fs::read_to_string(&path)
        .map_err(|e| format!("#include {requested}: {}: {e}", path.display()))?;
    Ok(shaderc::ResolvedInclude {
        resolved_name: path.to_string_lossy().into_owned(),
        content,
    })
}

/// Compile options that resolve includes for the shader at `uri`.
pub fn compile_options(uri: &str) -> Result<shaderc::CompileOptions<'static>, String> {
    let root = include_root(uri);
    let mut options = shaderc::CompileOptions::new().ok_or("cannot create GLSL compile options")?;
    options.set_include_callback(move |requested, kind, requesting, _depth| {
        resolve(&root, requested, kind, requesting)
    });
    Ok(options)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn standard_includes_come_from_the_shared_folder() {
        let root = include_root("assets/shaders/anime-triplanar.frag");
        assert_eq!(root, Path::new("assets/shaders/include"));
        let found = resolve(
            &root,
            "mesh_surface_lights.glsl",
            shaderc::IncludeType::Standard,
            "assets/shaders/anime-triplanar.frag",
        )
        .unwrap();
        assert!(found.content.contains("LightsSSBO"));
    }

    #[test]
    fn sources_without_a_file_use_the_default_folder() {
        assert_eq!(include_root("inline-test"), Path::new(INCLUDE_DIR));
    }

    #[test]
    fn a_missing_include_names_the_file() {
        let error = resolve(
            Path::new(INCLUDE_DIR),
            "no_such_file.glsl",
            shaderc::IncludeType::Standard,
            "x.frag",
        )
        .err()
        .unwrap();
        assert!(error.contains("no_such_file.glsl"), "{error}");
    }
}
