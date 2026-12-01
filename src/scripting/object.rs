//! The engine's script value: plain data that crosses from the MMS evaluator
//! into engine code (component arguments, method calls, signal payloads).
//!
//! The evaluator's own `meow_meow_script::Value` holds heap tables, closures
//! and component trees; `host.rs` converts at the boundary, copying tables to
//! maps and mapping component handles to `ComponentId`s. Component trees are
//! the crate's `meow_meow_script::MaterializedCE`.

use std::collections::HashMap;

use crate::engine::ecs::ComponentId;
use crate::engine::transform::TransformTrs;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BuiltinTableKind {
    Math,
    MusicNote,
}

// ---------------------------------------------------------------------------
// Runtime values
// ---------------------------------------------------------------------------

/// A script value as engine code sees it.
#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Null,
    Bool(bool),
    Number(f64),
    /// Shared language type identity; never converted to a numeric ordinal.
    TypeTag(meow_meow_script::TypeTag),
    RecordType(meow_meow_script::RecordType),
    /// Numeric value tagged with a source-level unit suffix (e.g. `50%`,
    /// `20gu`, `30deg`). Produced by `Expression::Dimension`. Consumers
    /// such as the Style setters use this to disambiguate `Percent` vs
    /// `GlyphUnits` at the boundary between MMS values and engine types.
    Dimension {
        value: f64,
        unit: crate::scripting::token::Unit,
    },
    String(String),
    Array(Vec<Value>),
    Map(HashMap<String, Value>),

    /// Copied transform channels with no component identity or source
    /// relationship. Initially opaque to MMS: scripts may store/copy this
    /// value and pass it between `trs()` accessors, but cannot inspect its
    /// individual channels yet.
    TransformTrs(TransformTrs),

    /// Receiver-bound world-space transform methods. This is a view of an
    /// existing component, not a cloned or newly registered transform.
    TransformWorld {
        id: ComponentId,
    },

    /// A live engine component (already spawned). Holds the engine-side
    /// `ComponentId` and the MMS component type name (e.g. `"Anim"`, `"T"`).
    /// Produced when `let x = CE` is evaluated with a live reply channel
    /// (`eval_with_world`). The `component_type` drives method dispatch.
    ComponentObject {
        id: ComponentId,
        component_type: String,
    },

    /// Symbolic identifier value (e.g. enum-like flags passed to constructors).
    Identifier(String),

    /// Host-provided built-in namespace/table.
    BuiltinTable(BuiltinTableKind),
}
