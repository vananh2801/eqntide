# Spec Delta

## MODIFIED Requirements

### Requirement: Suppress Emacs/Readline deletion chords inside text inputs
Text inputs SHALL suppress Readline deletion via `Ctrl+H`, `Ctrl+K`, `Ctrl+U` and `Ctrl+W` while preserving standard editing and plain `Ctrl+Left/Right` placeholder navigation in LaTeX source and inline `\command` input. The editable TikZ code and inline template editors SHALL consume plain `Ctrl+U` for uncomment before suppression. All four shortcuts SHALL remain available on the Equation canvas and in the Settings shortcut recorder.

#### Scenario: Ctrl+H, Ctrl+K, Ctrl+U, and Ctrl+W do not mutate text inputs
- **WHEN** focus is inside the `LaTeX source` box, Settings shortcut search box, inline `\command` input, or an active numeric `DragValue` text field and the user presses `Ctrl+H`, `Ctrl+K`, `Ctrl+U`, or `Ctrl+W`
- **THEN** the text content and cursor selection remain unmodified

#### Scenario: Standard text-editing and clipboard chords remain functional
- **WHEN** focus is inside a text-editing control such as `LaTeX source` and the user presses `Ctrl+Shift+Arrow*`, `Ctrl+Backspace`, `Ctrl+Delete`, `Ctrl+Home`, `Ctrl+End`, or OS clipboard chords (`Ctrl/Shift+Insert`, `Shift+Delete`), or presses `Ctrl+Arrow*` inside ordinary text inputs such as the Settings shortcut search box
- **THEN** cursor movement, word selection, word deletion, and clipboard actions behave normally

#### Scenario: Ctrl+H, Ctrl+K, Ctrl+U, and Ctrl+W remain available on Equation canvas and in Settings recorder
- **WHEN** the user records `Ctrl+H`, `Ctrl+K`, `Ctrl+U`, or `Ctrl+W` in Settings or presses an assigned one on the focused **Equation canvas**
- **THEN** Settings records the chord normally and the Equation canvas dispatches the assigned palette template (such as `Ctrl+H` for `^{#?}`)

#### Scenario: Uncomment works in both TikZ code and inline Template editors
- **WHEN** the user presses `Ctrl+U` in the focused TikZ code or inline Template editor with the caret on a commented line or a selection across several lines
- **THEN** the active editor performs one uncomment operation without deleting preceding text, touching the other buffer, or invoking a palette binding
- **AND** an uncommented line stays intact and `Ctrl+H`, `Ctrl+K` and `Ctrl+W` remain suppressed

#### Scenario: Other text controls retain deletion suppression
- **WHEN** another text box outside the TikZ editor (such as LaTeX source or Settings search) has focus and the user presses `Ctrl+U`
- **THEN** its text remains unmodified
