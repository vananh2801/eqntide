# Spec Delta

## MODIFIED Requirements

### Requirement: Full English, Vietnamese, and Russian desktop localization
The desktop application SHALL ship complete English (`en`, default), Vietnamese (`vi`), and Russian (`ru`) translations covering all user-facing UI strings (window title, navigation, equation canvas, LaTeX source box, popups, pinned formulas, batch DOCX, Settings and tooltips, Keyboard Shortcuts, About/updates, dialogs, standalone add-in notification dialogs, and status messages) as well as all palette category labels and catalog symbol, template, and command labels.

#### Scenario: Switching to Vietnamese or Russian translates the entire desktop UI immediately
- **WHEN** the user selects `Tiếng Việt` or `Русский` under **Language** in **Settings**
- **THEN** every visible desktop view, control label, tooltip, modal dialog, status message, palette group, catalog item label, and the window title updates immediately to the selected language without restarting the application

#### Scenario: Switching back to English restores canonical English text
- **WHEN** the user switches **Language** from `Tiếng Việt` or `Русский` back to `English`
- **THEN** all desktop UI strings, catalog labels, tooltips, and the window title immediately return to English

#### Scenario: Add-in notification dialogs follow the saved desktop language
- **WHEN** an Office or WPS add-in posts a structured notice while the saved desktop language is English, Vietnamese, or Russian
- **THEN** `eqntide-desktop --dialog` renders the notification title, message, conversion count labels, and action buttons in that language
