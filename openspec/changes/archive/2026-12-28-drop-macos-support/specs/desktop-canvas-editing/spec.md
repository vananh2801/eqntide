## MODIFIED Requirements

### Requirement: System clipboard integration across Linux and desktop backends
Desktop clipboard operations (`Copy`, `Cut`, and `Paste` on the Equation canvas, `LaTeX source` box, and text inputs) SHALL exchange text with the active operating-system clipboard—including Linux Wayland and Linux X11 sessions—rather than confining clipboard contents to an in-process fallback buffer.

#### Scenario: Copying from EqnTide populates the system clipboard for external applications
- **WHEN** the user copies or cuts content from the Equation canvas or `LaTeX source` box on Linux (Wayland or X11) or Windows
- **THEN** `egui_winit` dispatches `OutputCommand::CopyText` to an active platform clipboard backend (`smithay-clipboard` on Wayland or `arboard` on X11/Windows) so external applications can paste the copied text

#### Scenario: Pasting from external applications reads the system clipboard into EqnTide
- **WHEN** the user copies text in an external application and presses the paste shortcut inside EqnTide's Equation canvas or `LaTeX source` box
- **THEN** `egui_winit` reads the text from the operating-system clipboard and delivers `egui::Event::Paste` with that external text rather than returning stale in-process clipboard data
