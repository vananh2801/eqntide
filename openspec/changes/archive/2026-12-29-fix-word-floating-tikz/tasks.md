# Tasks

## 1. Word shape handling

- [x] 1.1 Route floating selections through Edit, double-click and Toggle with guarded replacement and layout transfer. Add packaged VBA regression tests and verify the rebuilt Word template with the Word suite.

## 2. Integration

- [x] 2.1 Exercise inline alignment, dragging, wrapped edits, source conversion and failure handling in Word on Windows 10. Record observed placement and body text checks.
- [x] 2.2 Run Python discovery, workspace checks and strict OpenSpec validation with no failures.

## Windows 10 verification

- Reproduced on Word with a newly inserted blue rectangle. After changing from inline to Square and dragging, the old add-in could neither edit nor toggle the selected picture.
- Used the Ribbon, double-click, keyboard and mouse drag to change the code and move the picture. Word automation additionally compared placement values and document text before and after each conversion.
- Verified inline left, center and right alignment. For floating objects, checked Square, Tight, Through, Top and Bottom, Behind Text and In Front of Text. Checked paragraph-relative offsets (111.6 pt, 60.7 pt), page-relative vertical positioning, alignment relative to margins, wrap distances, anchor lock and stacking order.
- Edited a multiline source box, moved it and toggled it back beside an ordinary image. Only the TikZ object changed. An undefined TeX command raised a diagnostic and left the source intact.
- Saved and reopened a document with an inline green circle and a floating red circle. Each retained its own source. All three original paragraphs matched character for character.
