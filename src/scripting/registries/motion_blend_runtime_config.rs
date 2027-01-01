//! Motion blend and probe vocabulary.
use super::*;
pub(super) fn configure(
    component: &mut mms::ComponentBuilder<'_, MittensBinding>,
    canonical: &'static str,
) {
    let floats = |count| component_signature(vec![mms::ValueType::F32; count]);
    let strings = |count| component_signature(vec![mms::ValueType::String; count]);
    let method = |arguments, result| mms::ValueSignature::new(arguments, result);
    match canonical {
        "MotionBlend" => {
            for name in ["over", "snap", "settle"] {
                constructor_and_builder(component, name, floats(1));
            }
            constructor_and_builder(component, "space", strings(1));
            constructor_and_builder(
                component,
                "enabled",
                component_signature([mms::ValueType::Bool]),
            );
            for name in ["correct", "snap_to"] {
                host_method(
                    component,
                    canonical,
                    name,
                    method(vec![mms::ValueType::Any], mms::ValueType::Null),
                );
            }
            host_method(
                component,
                canonical,
                "set_enabled",
                method(vec![mms::ValueType::Bool], mms::ValueType::Null),
            );
            host_method(
                component,
                canonical,
                "error",
                method(vec![], mms::ValueType::F32),
            );
        }
        "MotionProbe" => {
            constructor_and_builder(component, "space", strings(1));
            for name in ["linear", "acceleration", "angular"] {
                host_method(
                    component,
                    canonical,
                    name,
                    method(vec![], mms::ValueType::Any),
                );
            }
            for name in ["carrier", "seat"] {
                host_method(
                    component,
                    canonical,
                    name,
                    method(vec![], mms::ValueType::String),
                );
            }
            for name in ["seat_lift", "seat_forward"] {
                host_method(
                    component,
                    canonical,
                    name,
                    method(vec![], mms::ValueType::F32),
                );
            }
            host_method(
                component,
                canonical,
                "pose",
                method(vec![], mms::ValueType::Any),
            );
        }
        _ => {}
    }
}
