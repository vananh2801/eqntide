//! Shared modal presentation and keyboard handling.
//! Begin once per frame. Store enabled controls after drawing or clear focus on close.
//! Callers own cancellation effects and the destination for restored focus.

mod actions;
mod focus;
mod frame;

pub(crate) use actions::{
    action_button, add_vertical_gap, button_row, centered_button_row, DialogButtonColors,
    MODAL_ACTIONS_TOP_SPACE, MODAL_BUTTON_GAP, MODAL_BUTTON_MIN_WIDTH, MODAL_BUTTON_PADDING,
    MODAL_HEADING_SPACING,
};
#[cfg(test)]
pub(crate) use focus::read_focus_state;
pub(crate) use focus::{clear_focus_state, ModalFocusState, ModalInput};
pub(crate) use frame::{centered_modal, MODAL_INNER_MARGIN};

#[cfg(test)]
pub(crate) mod tests;
