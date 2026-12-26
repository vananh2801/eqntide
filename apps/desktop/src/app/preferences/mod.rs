//! Preferences own setting changes and persistence. Views compose shared controls.

mod appearance;
mod background;
mod persistence;
mod shortcuts;
mod view;
mod zoom_writer;

pub(super) use zoom_writer::ZoomWriter;
