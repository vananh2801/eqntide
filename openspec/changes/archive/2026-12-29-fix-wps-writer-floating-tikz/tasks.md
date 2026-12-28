# Tasks

## 1. Writer integration

- [x] 1.1 Handle floating TikZ selections, preserve layout and guard replacements. Verify command routing, round trips and failures with WPS regression tests.

## 2. Verification

- [x] 2.1 Verify the installed Writer scripts on Windows 10 with insertion, selection, dragging, alignment, wrapping, editing, Toggle and save/reopen checks.
- [x] 2.2 Run WPS syntax and regression checks, workspace gates and strict OpenSpec validation with no failures.

## Windows 10 verification

- WPS Docs 12.1.0.30319 reproduced the old failure on both a Word diagram and a new WPS diagram after changing wrapping to Square and dragging it.
- Verified Insert at a caret and while a floating picture was selected. Checked Edit TikZ Image, Edit Equation, double-click, multiple selected pictures and toggling back from a moved source box. A failed TeX compilation left the code intact.
- Ran picture to code to picture checks for Square, Tight, Through, Top and Bottom, Behind Text and In Front of Text. Compared anchor paragraph, relative positions, offsets, wrapping side and distances, lock, overlap, stacking and body text.
- Checked left, center and right paragraph alignment and a caret on the middle line of a three-paragraph TikZ block.
- Reopened the saved DOCX with an inline circle and two floating diagrams in the same paragraph. Checked the separate source tags, edited again and compared the three original paragraphs (946 characters) with the saved result.
