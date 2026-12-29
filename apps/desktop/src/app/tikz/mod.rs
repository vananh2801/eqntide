//! TikZ workspace, preview jobs, template editing, and exports.
//!
//! Code and options --> worker --> event --> preview or save

mod compile;
mod export;
mod footer;
mod header;
mod source;
mod state;
mod template_modal;
mod view;

pub(crate) use compile::CompileCompletion;
pub(super) use source::{is_tikz_request, merge_tikz_window_payload};
pub(super) use state::TikzState;

#[cfg(test)]
mod tests;
