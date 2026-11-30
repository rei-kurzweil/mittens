//! `Actor`, `Player` and `Agent` vocabulary. All three share the builders and
//! methods; handles from `query_all("actor")` resolve to `Actor`.
use super::*;
pub(super) fn configure(
    component: &mut mms::ComponentBuilder<'_, MittensBinding>,
    canonical: &'static str,
) {
    use mms::{ValueSignature as S, ValueType as T};
    match canonical {
        "Player" => {
            component.constructor("local", component_signature([]));
        }
        "Agent" => {
            component.constructor("script", component_signature([]));
        }
        "Actor" => {
            component.constructor("replica", component_signature([T::U32]));
            constructor_and_builder(component, "represents", component_signature([T::String]));
        }
        _ => return,
    }
    constructor_and_builder(component, "label", component_signature([T::String]));
    constructor_and_builder(component, "avatar", component_signature([T::String]));
    constructor_and_builder(component, "order", component_signature([T::U32]));
    constructor_and_builder(component, "remember", component_signature([T::String]));
    for name in ["label", "avatar", "kind", "represents"] {
        host_method(component, canonical, name, S::new(vec![], T::String));
    }
    host_method(component, canonical, "order", S::new(vec![], T::U32));
    host_method(component, canonical, "peer", S::new(vec![], T::Any));
    host_method(component, canonical, "body", S::new(vec![], T::Any));
    for name in ["set_label", "set_avatar"] {
        host_method(component, canonical, name, S::new(vec![T::String], T::Null));
    }
    host_method(component, canonical, "set_body", S::new(vec![T::Any], T::Null));
}
