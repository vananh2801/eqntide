# Tasks

## 1. Implementation

- [x] 1.1 Carry optional initial picture width through the bridge with tests.
- [x] 1.2 Implement localized Office-only width control, dirty tracking and proportional Save with regression tests.
- [x] 1.3 Supply picture or page dimensions from all four hosts and rebuild macros.

## 2. Verification

- [x] 2.1 Verify initial and saved dimensions in Word and WPS Writer on Windows, including tables.
- [x] 2.2 Run strict OpenSpec, add-in and workspace checks.

## Windows 10 verification

- Word and WPS Writer each inserted a 156 pt picture into a 234 pt cell on a 612 pt page with 72 pt margins. Saved DOCX dimensions matched the session width.
- Word saved an inline circle at 4.50 cm and WPS Writer preserved a 168 pt width while restoring equal height. Dragging the WPS floating width to 5.15 cm retained its position and wrap.
- Both slide hosts initialized a 960 pt slide at 11.29 cm. Edit picked up manual resizes of 9.94 cm and 8.57 cm. Saved PPTX widths were 8 cm and 6.5 cm after keyboard input.
- Standalone TikZ displayed Zoom and no Image Width control.
