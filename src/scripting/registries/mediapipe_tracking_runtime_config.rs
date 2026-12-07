//! MediaPipe body-tracking vocabulary.
use super::*;
pub(super) fn configure(
    component: &mut mms::ComponentBuilder<'_, MittensBinding>,
    canonical: &'static str,
) {
    let method = |arguments, result| mms::ValueSignature::new(arguments, result);
    component.constructor("on", component_signature([]));
    constructor_and_builder(component, "listen", component_signature([mms::ValueType::String]));
    component.builder_call("from", component_signature([mms::ValueType::String]));
    component.builder_call("mirror", component_signature([mms::ValueType::Bool]));
    component.builder_call("scale", component_signature([mms::ValueType::F32]));
    component.builder_call(
        "smoothing",
        component_signature([mms::ValueType::F32, mms::ValueType::F32]),
    );
    component.builder_call("prediction_ms", component_signature([mms::ValueType::F32]));
    component.builder_call("debug", component_signature([mms::ValueType::Bool]));
    component.builder_call("legs", component_signature([mms::ValueType::Bool]));
    host_method(component, canonical, "calibrate", method(vec![], mms::ValueType::Null));
    for name in ["tracking", "calibrated"] {
        host_method(component, canonical, name, method(vec![], mms::ValueType::Bool));
    }
    host_method(component, canonical, "latency_ms", method(vec![], mms::ValueType::F32));
}
