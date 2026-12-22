//! Palette rendering, ribbon input and wheel handling.

mod ribbon;
mod view;
mod wheel;

#[cfg(test)]
pub(super) use ribbon::{
    MATRIX_ACTION_BUTTON_HEIGHT, MATRIX_CUSTOM_BUTTON_HEIGHT, MATRIX_TOOL_BLOCK_WIDTH,
};
