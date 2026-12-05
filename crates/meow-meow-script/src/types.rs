//! Language-owned primitive type identities exported by `"types"`.
//!
//! These identities are shared across sessions and hosts. They describe types,
//! not the values of those types: adding `F32` does not change the current
//! numeric representation or implement source annotations. Future nominal and
//! compound tags must retain their registry/declaration identities separately.

use std::collections::BTreeMap;
use std::fmt;

/// Immutable structural type for a closed record of primitive fields.
/// Sorted fields make structural equality independent of declaration order.
/// This is distinct from an ordinary table containing type-tag values.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordType(pub BTreeMap<String, TypeTag>);

/// An immutable type-tag identity, distinct from any ordinary numeric value.
///
/// The representation and discriminants are not a script-facing numeric API.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TypeTag {
    F32,
    Vec2,
    Vec3,
    Vec4,
    Str,
    /// A cube texture slot (a material input bound to a CubeCamera); it has
    /// no numeric value.
    Cube,
}

impl TypeTag {
    pub const fn name(self) -> &'static str {
        match self {
            Self::F32 => "f32",
            Self::Vec2 => "vec2",
            Self::Vec3 => "vec3",
            Self::Vec4 => "vec4",
            Self::Str => "str",
            Self::Cube => "cube",
        }
    }

    pub fn from_name(name: &str) -> Option<Self> {
        match name {
            "f32" => Some(Self::F32),
            "vec2" => Some(Self::Vec2),
            "vec3" => Some(Self::Vec3),
            "vec4" => Some(Self::Vec4),
            "str" => Some(Self::Str),
            "cube" => Some(Self::Cube),
            _ => None,
        }
    }
}

impl fmt::Display for TypeTag {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}
