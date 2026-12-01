//! Engine-built component trees in the crate's tree type
//! (`mms::MaterializedCE`), for panels and other trees the engine assembles
//! without evaluating a script. `component_registry::spawn_tree` builds them.
//!
//! ```ignore
//! tree("T")
//!     .ctor("position", [n(0.0), n(1.0), n(0.0)])
//!     .prop("name", s("panel_mount"))
//!     .child(tree("LayoutRoot").call("available_width", [n(40.0)]))
//! ```

use crate::engine::ecs::ComponentId;
use crate::scripting::host::MittensHost;
use meow_meow_script as mms;

pub(crate) fn tree(component_type: &str) -> mms::MaterializedCE {
    mms::MaterializedCE {
        component_type: component_type.to_string(),
        component_property_assignment_only:
            crate::scripting::component_registry::component_expr_uses_property_assignment_only(
                component_type,
            ),
        constructor: mms::MaterializedConstructor {
            name: None,
            operation_id: None,
            arguments: Vec::new(),
        },
        initializer_calls: Vec::new(),
        properties: Vec::new(),
        positionals: Vec::new(),
        deferred_block: None,
        deferred_callback: None,
        deferred_callback_effect_profile: None,
        children: Vec::new(),
    }
}

pub(crate) fn n(value: f64) -> mms::Value {
    mms::Value::Number(value)
}

pub(crate) fn s(text: impl Into<String>) -> mms::Value {
    mms::Value::String(text.into())
}

pub(crate) trait TreeBuild: Sized {
    fn ctor(self, name: &str, args: impl IntoIterator<Item = mms::Value>) -> Self;
    fn call(self, name: &str, args: impl IntoIterator<Item = mms::Value>) -> Self;
    fn prop(self, name: &str, value: mms::Value) -> Self;
    fn positional(self, value: mms::Value) -> Self;
    fn child(self, child: mms::MaterializedCE) -> Self;
    fn attach(self, existing: ComponentId) -> Self;
}

impl TreeBuild for mms::MaterializedCE {
    fn ctor(mut self, name: &str, args: impl IntoIterator<Item = mms::Value>) -> Self {
        self.constructor.name = Some(name.to_string());
        self.constructor.arguments = args.into_iter().collect();
        self
    }

    fn call(mut self, name: &str, args: impl IntoIterator<Item = mms::Value>) -> Self {
        self.initializer_calls.push(operation(name, args));
        self
    }

    fn prop(mut self, name: &str, value: mms::Value) -> Self {
        self.properties.push(mms::MaterializedProperty {
            name: name.to_string(),
            operation_id: None,
            value,
        });
        self
    }

    fn positional(mut self, value: mms::Value) -> Self {
        self.positionals.push(value);
        self
    }

    fn child(mut self, child: mms::MaterializedCE) -> Self {
        self.children.push(mms::CeChild::Spawn(child));
        self
    }

    fn attach(mut self, existing: ComponentId) -> Self {
        self.children
            .push(mms::CeChild::Attach(MittensHost::component_handle(existing)));
        self
    }
}

pub(crate) fn operation(
    name: &str,
    args: impl IntoIterator<Item = mms::Value>,
) -> mms::MaterializedOperation {
    mms::MaterializedOperation {
        name: name.to_string(),
        operation_id: None,
        arguments: args.into_iter().collect(),
    }
}

/// The tree's `name = "..."` property, if it is a string.
pub(crate) fn tree_name(tree: &mms::MaterializedCE) -> Option<&str> {
    tree.properties.iter().find_map(|property| match (&*property.name, &property.value) {
        ("name", mms::Value::String(name)) => Some(name.as_str()),
        _ => None,
    })
}
