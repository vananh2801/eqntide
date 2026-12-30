//! TikZ workspace, preview jobs, template editing, and exports.
//!
//! Code and options --> worker --> event --> preview or save

mod catalog;
mod compile;
mod completion;
mod cwl_view;
mod editing;
mod export;
mod footer;
mod header;
mod highlight;
mod layout;
mod metrics;
mod scanner;
mod source;
mod state;
mod template_modal;
mod view;
mod vocab;

pub(crate) use compile::CompileCompletion;
pub(super) use source::{is_tikz_request, merge_tikz_window_payload};
pub(super) use state::TikzState;
pub(crate) use vocab::TikzVocabUpdate;

#[cfg(test)]
mod tests;
