//! Batch views, queue actions and transient run state.

mod actions;
mod details;
mod drop;
mod footer;
mod rows;
mod state;
mod view;

pub(super) use state::BatchRun;
