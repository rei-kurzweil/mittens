use super::{MittensBinding, component_signature, host_method};
use meow_meow_script as mms;
pub(super) fn register(
    component: &mut mms::ComponentBuilder<'_, MittensBinding>,
    canonical: &'static str,
) {
    let floats = |count| component_signature(vec![mms::ValueType::F32; count]);
    component.constructor("ground", floats(1));
    component.builder_call("travel", floats(2));
    component.builder_call("bounce", floats(2));
    host_method(
        component,
        canonical,
        "draw",
        mms::ValueSignature::new(
            vec![mms::ValueType::Component, mms::ValueType::Component, mms::ValueType::F32],
            mms::ValueType::Null,
        ),
    );
}
