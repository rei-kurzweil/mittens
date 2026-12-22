//! Splits a keyframe callback's statements between its audio and visual
//! passes. What counts as audio or visual comes from the host's runtime spec
//! (`ComponentBuilder::effect`, `RuntimeSpecBuilder::method_effect`); the
//! language names no components or methods. Without a catalog everything
//! that calls out is unknown and runs in both passes.
use crate::KeyframeEffectProfile;
use crate::ast::{BinOpKind, BlockStatement, Expression, Statement};
use crate::runtime::{Catalog, Effect};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum EffectKind {
    None,
    Audio,
    Visual,
    Mixed,
    Unknown,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StatementEffectSummary {
    pub effect_kind: EffectKind,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BlockEffectAnalysis {
    pub contains_audio_effects: bool,
    pub contains_visual_effects: bool,
    pub contains_unknown_effects: bool,
    pub statements: Vec<StatementEffectSummary>,
}

pub struct BlockEffectAnalyzer;

impl BlockEffectAnalyzer {
    pub(crate) fn analyze_keyframe_block(
        body: &BlockStatement,
        catalog: Option<&Catalog>,
    ) -> BlockEffectAnalysis {
        let statements: Vec<StatementEffectSummary> = body
            .statements
            .iter()
            .map(|stmt| StatementEffectSummary {
                effect_kind: classify_statement(stmt, catalog),
            })
            .collect();

        BlockEffectAnalysis {
            contains_audio_effects: statements
                .iter()
                .any(|s| matches!(s.effect_kind, EffectKind::Audio | EffectKind::Mixed)),
            contains_visual_effects: statements
                .iter()
                .any(|s| matches!(s.effect_kind, EffectKind::Visual | EffectKind::Mixed)),
            contains_unknown_effects: statements
                .iter()
                .any(|s| matches!(s.effect_kind, EffectKind::Unknown)),
            statements,
        }
    }
}

impl From<&BlockEffectAnalysis> for KeyframeEffectProfile {
    fn from(analysis: &BlockEffectAnalysis) -> Self {
        if analysis.contains_unknown_effects {
            Self::Unknown
        } else if analysis.contains_audio_effects && analysis.contains_visual_effects {
            Self::Mixed
        } else if analysis.contains_audio_effects {
            Self::AudioOnly
        } else if analysis.contains_visual_effects {
            Self::VisualOnly
        } else {
            Self::None
        }
    }
}

pub(crate) fn classify_statement(stmt: &Statement, catalog: Option<&Catalog>) -> EffectKind {
    let block = |statements: &[Statement]| {
        summarize(statements.iter().map(|stmt| classify_statement(stmt, catalog)))
    };
    match stmt {
        Statement::Expression(expr) => classify_expr(expr, catalog),
        Statement::Block(body) => block(&body.statements),
        Statement::If(if_stmt) => {
            let mut effects = vec![block(&if_stmt.then_branch.statements)];
            if let Some(else_branch) = &if_stmt.else_branch {
                let effect = match else_branch {
                    crate::ast::ElseBranch::Block(body) => block(&body.statements),
                    crate::ast::ElseBranch::If(next_if) => {
                        classify_statement(&Statement::If((**next_if).clone()), catalog)
                    }
                };
                effects.push(effect);
            }
            summarize(effects)
        }
        Statement::ForIn { body, .. } | Statement::While { body, .. } => block(&body.statements),
        // A local binding is effect-free only when computing its value is.
        Statement::Assignment(assignment) => classify_expr(&assignment.value, catalog),
        // Reassignment can change state that outlives the block (a captured
        // variable or a table field another callback reads), so it is never
        // safe to skip.
        Statement::Reassign { .. } => EffectKind::Unknown,
        Statement::Return(_)
        | Statement::Break
        | Statement::Continue
        | Statement::Import { .. }
        | Statement::TypeDecl { .. } => EffectKind::None,
    }
}

fn classify_expr(expr: &Expression, catalog: Option<&Catalog>) -> EffectKind {
    match expr {
        // Creating an audio component (a note) schedules audio.
        Expression::Component(component)
            if catalog.is_some_and(|catalog| catalog.is_audio_component(&component.component_type.0)) =>
        {
            EffectKind::Audio
        }
        Expression::Call(call) => match call.callee.as_ref() {
            Expression::BinaryOp {
                op: BinOpKind::Dot,
                lhs,
                rhs,
            } => match (lhs.as_ref(), rhs.as_ref()) {
                // Calls on a global the host tagged audio (a note table).
                (Expression::Identifier(receiver), _)
                    if catalog.and_then(|catalog| catalog.receiver_effect(&receiver.0)) == Some(Effect::Audio) =>
                {
                    EffectKind::Audio
                }
                // Only methods the host tagged as visual are phase-pure; a
                // lookalike table method or a helper function stays Unknown.
                (Expression::Identifier(_), Expression::Identifier(method))
                    if catalog.and_then(|catalog| catalog.method_effect(&method.0)) == Some(Effect::Visual) =>
                {
                    EffectKind::Visual
                }
                _ => EffectKind::Unknown,
            },
            _ => EffectKind::Unknown,
        },
        _ => EffectKind::None,
    }
}
fn summarize(effects: impl IntoIterator<Item = EffectKind>) -> EffectKind {
    let mut saw_audio = false;
    let mut saw_visual = false;
    let mut saw_unknown = false;

    for effect in effects {
        match effect {
            EffectKind::None => {}
            EffectKind::Audio => saw_audio = true,
            EffectKind::Visual => saw_visual = true,
            EffectKind::Mixed => {
                saw_audio = true;
                saw_visual = true;
            }
            EffectKind::Unknown => saw_unknown = true,
        }
    }

    if saw_unknown {
        EffectKind::Unknown
    } else if saw_audio && saw_visual {
        EffectKind::Mixed
    } else if saw_audio {
        EffectKind::Audio
    } else if saw_visual {
        EffectKind::Visual
    } else {
        EffectKind::None
    }
}
