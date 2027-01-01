use super::{
    MittensBinding, component_signature, constructor_and_builder, host_method, mms,
    no_arg_constructors,
};

pub(super) fn configure(
    name: &'static str,
    component: &mut mms::ComponentBuilder<'_, MittensBinding>,
) {
    if name == "Climbable" {
        no_arg_constructors(component, &["off", "on"]);
    } else {
        no_arg_constructors(component, &["parent", "off", "on"]);
        constructor_and_builder(
            component,
            "to_hand",
            component_signature([mms::ValueType::Bool]),
        );
        component.builder_call("hand_offset", component_signature([mms::ValueType::Array]));
        component.builder_call("tool", component_signature([mms::ValueType::Bool]));
        constructor_and_builder(
            component,
            "while_mounted",
            component_signature([mms::ValueType::Bool]),
        );
        constructor_and_builder(
            component,
            "attachment_index",
            component_signature([mms::ValueType::I32]),
        );
        // Runtime switch: a disabled Grabbable starts no new grabs (one in
        // progress finishes). Enabling registers it, giving its owner a
        // generated Raycastable if it was built disabled.
        host_method(
            component,
            name,
            "set_enabled",
            mms::ValueSignature::new(vec![mms::ValueType::Bool], mms::ValueType::Null),
        );
        host_method(
            component,
            name,
            "is_enabled",
            mms::ValueSignature::new(vec![], mms::ValueType::Bool),
        );
    }
}
