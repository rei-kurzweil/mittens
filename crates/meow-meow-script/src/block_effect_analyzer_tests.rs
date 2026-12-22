use crate::KeyframeEffectProfile;
use crate::ast::{Expression, Statement};
use crate::block_effect_analyzer::{BlockEffectAnalyzer, EffectKind};
use crate::parser::MeowMeowParser;
use crate::runtime::{Catalog, Effect, RuntimeSpec, compile_catalog};
use crate::tokenizer::MeowMeowTokenizer;
use crate::ValueSignature;

fn parse(src: &str) -> Vec<Statement> {
    let tokens = MeowMeowTokenizer::new(src).tokenize().expect("tokenize ok");
    MeowMeowParser::new(tokens)
        .parse_program()
        .expect("parse ok")
}

// A host that tags a note table audio and set_intensity visual. (A lowercase
// receiver: with no registered names an uppercase one would parse as a
// component.)
fn catalog() -> Catalog {
    let mut builder = RuntimeSpec::builder::<()>();
    builder
        .with_standard_builtins()
        .pure_builtin("note", ValueSignature::any())
        .receiver_effect("note", Effect::Audio)
        .method_effect("set_intensity", Effect::Visual);
    let configured = builder.build().expect("spec builds");
    compile_catalog(configured.runtime().spec())
}

fn profile(src: &str, catalog: Option<&Catalog>) -> KeyframeEffectProfile {
    let program = parse(src);
    let Statement::Expression(Expression::Component(component)) = &program[0] else {
        panic!("expected keyframe component expression");
    };
    KeyframeEffectProfile::from(&BlockEffectAnalyzer::analyze_keyframe_block(
        &component.body,
        catalog,
    ))
}

#[test]
fn keyframe_effect_profiles_are_conservative_and_phase_specific() {
    let catalog = catalog();
    let catalog = Some(&catalog);
    assert_eq!(profile("Keyframe.at(0) { note.c(4, 1, lead) }", catalog), KeyframeEffectProfile::AudioOnly);
    assert_eq!(profile("Keyframe.at(0) { cube.set_intensity(0.5) }", catalog), KeyframeEffectProfile::VisualOnly);
    assert_eq!(profile("Keyframe.at(0) { let local = 1 }", catalog), KeyframeEffectProfile::None);
    assert_eq!(profile("Keyframe.at(0) { helper() }", catalog), KeyframeEffectProfile::Unknown);
}

#[test]
fn without_host_tags_every_call_is_unknown() {
    assert_eq!(profile("Keyframe.at(0) { cube.set_intensity(0.5) }", None), KeyframeEffectProfile::Unknown);
    assert_eq!(profile("Keyframe.at(0) { note.c(4, 1, lead) }", None), KeyframeEffectProfile::Unknown);
}

#[test]
fn keyframe_reassignment_and_effectful_bindings_are_never_skipped() {
    let catalog = catalog();
    // A cooldown that re-arms through a captured table must run.
    assert_eq!(
        profile("Keyframe.at(1) { state.ready = true }", Some(&catalog)),
        KeyframeEffectProfile::Unknown
    );
    assert_eq!(
        profile("Keyframe.at(1) { let x = helper() }", Some(&catalog)),
        KeyframeEffectProfile::Unknown
    );
}

#[test]
fn analyze_keyframe_block_marks_a_tagged_receiver_audio() {
    let catalog = catalog();
    let prog = parse("Keyframe.at(0.0) { note.e(4, 0.25, lead) }");
    let Statement::Expression(Expression::Component(ce)) = &prog[0] else {
        panic!("expected keyframe component expression");
    };
    let analysis = BlockEffectAnalyzer::analyze_keyframe_block(&ce.body, Some(&catalog));
    assert!(analysis.contains_audio_effects);
    assert_eq!(analysis.statements.len(), 1);
    assert_eq!(analysis.statements[0].effect_kind, EffectKind::Audio);
}
