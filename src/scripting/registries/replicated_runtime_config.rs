//! Replicated object vocabulary.
use super::*;
pub(super) fn configure(
    component: &mut mms::ComponentBuilder<'_, MittensBinding>,
    canonical: &'static str,
) {
    let method = |arguments, result| mms::ValueSignature::new(arguments, result);
    match canonical {
        "Replicated" => {
            component.constructor("id", component_signature([mms::ValueType::String]));
            component.builder_call("physics", component_signature([mms::ValueType::String]));
            for name in ["enabled", "claimable"] {
                component.builder_call(name, component_signature([mms::ValueType::Bool]));
            }
            for name in ["set_enabled", "set_claimable"] {
                host_method(
                    component,
                    canonical,
                    name,
                    method(vec![mms::ValueType::Bool], mms::ValueType::Null),
                );
            }
            host_method(
                component,
                canonical,
                "claim",
                method(vec![], mms::ValueType::Null),
            );
            host_method(
                component,
                canonical,
                "is_mine",
                method(vec![], mms::ValueType::Bool),
            );
            host_method(
                component,
                canonical,
                "owner",
                method(vec![], mms::ValueType::Any),
            );
        }
        "ReplicationScope" => host_method(
            component,
            canonical,
            "objects",
            method(vec![], mms::ValueType::Any),
        ),
        _ => {}
    }
}
