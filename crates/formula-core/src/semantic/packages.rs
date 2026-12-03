//! Stateful TeX / MathJax package & option engine (`RenderEngine`) for
//! `render_latex`, `render_document`, and the MathJax compatibility test suite.

#[cfg(test)]
#[path = "suite_tests.rs"]
mod suite_tests;

use std::sync::Arc;

use crate::cst::parse_cst;
use crate::error::Error;
use crate::ir::PaintToken;
use crate::options::OptionList;
use crate::render::RenderOptions;

use super::lower::lower_cst_with_env;
use super::pkg_catalog::EngineState;
use super::{
    FontChoice, LoweredFormula, MacroEnv, SemAtomClass, SemDim, SemanticCache, SemanticItem,
    SemanticKind, SemanticNode, StrictParseError, TagFormSpec, TaggingSpec,
};

/// Stateful formula compilation engine tracking loaded packages, package options,
/// persistent macros/environments/colors, `\DeclareMathOperator`, `\newcolumntype`,
/// `\newtagform`/`\usetagform`, `begingroup`, and `setoptions` policy across formulas.
#[derive(Clone, Debug)]
pub(crate) struct RenderEngine {
    pub(crate) state: EngineState,
    #[allow(dead_code)]
    pub(crate) cache: SemanticCache,
}

impl RenderEngine {
    pub(crate) fn from_render_options(options: &RenderOptions) -> Result<Self, Error> {
        let state = EngineState::from_render_options(options)?;
        Ok(Self {
            state,
            cache: SemanticCache::new(),
        })
    }

    #[allow(dead_code)]
    pub(crate) fn from_option_list(options: &OptionList) -> Result<Self, String> {
        let state = EngineState::from_option_list(options)?;
        Ok(Self {
            state,
            cache: SemanticCache::new(),
        })
    }

    pub(crate) fn compile_strict(
        &mut self,
        latex: &str,
        display: bool,
    ) -> Result<LoweredFormula, StrictParseError> {
        super::compile_cst_strict(latex, display, &mut self.state)
    }

    pub(crate) fn format_noerrors(
        &self,
        _message: &str,
        _id: &str,
        latex: &str,
    ) -> Option<LoweredFormula> {
        if !self.state.noerrors_enabled() {
            return None;
        }
        let src_len = latex.len() as u32;
        let flat = latex.replace('\n', " ");
        let mut items = Vec::with_capacity(flat.len());
        for ch in flat.chars() {
            let kind = if ch == ' ' {
                SemanticKind::WordSpace { breakable: true }
            } else if ch == '\u{a0}' {
                SemanticKind::WordSpace { breakable: false }
            } else {
                SemanticKind::Sym {
                    raw_ch: ch,
                    styled_ch: ch,
                    font: FontChoice::Roman,
                    bold_mode: false,
                    in_text: true,
                    class: SemAtomClass::Ord,
                }
            };
            items.push(SemanticItem {
                rel_src_start: 0,
                src_len,
                node: Arc::new(SemanticNode::new(src_len, kind)),
            });
        }
        let text_node = Arc::new(SemanticNode::new(
            src_len,
            SemanticKind::Row {
                items: items.into(),
                is_brace_scope: true,
                edit_zone: false,
            },
        ));
        let boxed = Arc::new(SemanticNode::new(
            src_len,
            SemanticKind::Boxed {
                body: SemanticItem {
                    rel_src_start: 0,
                    src_len,
                    node: text_node,
                },
                ink: PaintToken::FixedSrgb(255, 0, 0, 255),
                surface: PaintToken::FixedSrgb(255, 255, 0, 255),
                border_ink: PaintToken::Inherit,
                border_thickness: SemDim::ZERO,
                border_dashed: false,
                border_sides: 0,
                padding: SemDim::ZERO,
                width_override: None,
                placement: super::ColPlacement::Mid,
                class: SemAtomClass::Ord,
            },
        ));
        let root = Arc::new(SemanticNode::new(
            src_len,
            SemanticKind::Row {
                items: Arc::from([SemanticItem {
                    rel_src_start: 0,
                    src_len,
                    node: boxed,
                }]),
                is_brace_scope: false,
                edit_zone: false,
            },
        ));
        Some(LoweredFormula {
            root,
            equation: None,
            tagging: TaggingSpec {
                form: self.state.current_tag_form(),
                number_template: self.state.number_template(),
                side_left: self.state.side_left(),
            },
            env_after: self.state.env.clone(),
        })
    }
}

/// Formats equation number `n` with `tagformat`'s `number` template (`"{n}"` default).
pub(crate) fn format_tag_number(template: Option<&str>, n: u32) -> String {
    match template {
        Some(t) => t.replace("{n}", &n.to_string()),
        None => n.to_string(),
    }
}

/// Builds the default `(tag)` [`TagFormSpec`].
#[allow(dead_code)]
pub(crate) fn default_tag_form_spec() -> TagFormSpec {
    let left_node = lower_plain_text_symbols("(", FontChoice::Roman, false);
    let right_node = lower_plain_text_symbols(")", FontChoice::Roman, false);
    TagFormSpec {
        left_source: "(".to_string(),
        left: SemanticItem {
            rel_src_start: 0,
            src_len: 1,
            node: left_node,
        },
        right_source: ")".to_string(),
        right: SemanticItem {
            rel_src_start: 0,
            src_len: 1,
            node: right_node,
        },
        format: String::new(),
    }
}

/// Lowers a text-mode fragment (`text`, which may contain `$...$` inline math)
/// with optional wrapper command `format_cmd` (e.g. `\textbf`) under `env`.
pub(crate) fn lower_text_fragment(
    text: &str,
    format_cmd: &str,
    env: &MacroEnv,
) -> Arc<SemanticNode> {
    let trimmed = format_cmd.trim();
    let src = match trimmed {
        "" => format!(r"\text{{{text}}}"),
        r"\textbf" | r"\textit" | r"\emph" | r"\textsf" | r"\texttt" | r"\textrm" | r"\textup" => {
            format!(r"{trimmed}{{{text}}}")
        }
        other => {
            if let Some(cs) = other.strip_prefix('\\')
                && env.lookup_macro(cs).is_some()
            {
                format!(r"{other}{{\text{{{text}}}}}")
            } else {
                format!(r"\text{{{text}}}")
            }
        }
    };
    let (cst, _) = parse_cst(&src);
    let mut cache = SemanticCache::new();
    let (node, issues, _) = lower_cst_with_env(&cst, env.clone(), &mut cache);
    if issues.is_empty() {
        node
    } else if !trimmed.is_empty() {
        let fallback_src = format!(r"\text{{{text}}}");
        let (cst2, _) = parse_cst(&fallback_src);
        let mut cache2 = SemanticCache::new();
        let (node2, issues2, _) = lower_cst_with_env(&cst2, env.clone(), &mut cache2);
        if issues2.is_empty() {
            node2
        } else {
            lower_plain_text_symbols(text, FontChoice::Roman, false)
        }
    } else {
        lower_plain_text_symbols(text, FontChoice::Roman, false)
    }
}

pub(crate) fn lower_plain_text_symbols(
    text: &str,
    font: FontChoice,
    bold_mode: bool,
) -> Arc<SemanticNode> {
    let mut items = Vec::with_capacity(text.len());
    let mut offset = 0u32;
    for ch in text.chars() {
        let len = ch.len_utf8() as u32;
        let kind = if ch == ' ' {
            SemanticKind::WordSpace { breakable: true }
        } else if ch == '\u{a0}' {
            SemanticKind::WordSpace { breakable: false }
        } else {
            SemanticKind::Sym {
                raw_ch: ch,
                styled_ch: ch,
                font,
                bold_mode,
                in_text: true,
                class: SemAtomClass::Ord,
            }
        };
        items.push(SemanticItem {
            rel_src_start: offset,
            src_len: len,
            node: Arc::new(SemanticNode::new(len, kind)),
        });
        offset += len;
    }
    Arc::new(SemanticNode::new(
        offset,
        SemanticKind::Row {
            items: items.into(),
            is_brace_scope: false,
            edit_zone: false,
        },
    ))
}
