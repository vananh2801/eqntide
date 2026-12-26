# Design

## Context

See `proposal.md` for motivation and `specs/desktop-latex-typing/spec.md` for behavioral requirements.

Today, desktop command completion lives across three touchpoints:
1. `crates/eqntide/src/catalog/lookup.rs`: defines `SYMBOLS`, `ENTRIES`, `PALETTE`, and `COMMANDS`, where `COMMANDS` omits many structural, environment, big-operator, and quick-set recipes already present in `ENTRIES` and `crates/eqntide/src/latex/extensions/native.rs`.
2. `apps/desktop/src/commands.rs`: filters `COMMANDS` only against the entire canvas buffer via `Input::is_command_prefix()` (`starts_with`), so any `{`, `_`, `^`, whitespace, or second `\` turns off suggestions.
3. `apps/desktop/src/app/keyboard/completion.rs` and `apps/desktop/src/app/canvas/painting.rs`: the Equation canvas command popup couples suggestion acceptance and full-expression commit on `Enter`, while `draw_latex_panel` (`latex-source`) has caret-coordinate tracking (`sync_source_pin_caret`), caret-anchored popup positioning (`Placement::Source`), `TextEdit` undo integration (`apply_source_pin_edit`), and paced arrow navigation (`MenuNavigation`), but uses them only for `\pin`.

Constraints:
- Preserve `#![forbid(unsafe_code)]`, narrow visibility, and zero regressions to `\pin` immediate recall, `latex-command-standardization` canonical forms, and `desktop-custom-shortcuts` (`Ctrl+Space`, `Tab`, `Shift+Tab` are already disallowed as custom palette chords).
- Do not break `crates/eqntide` catalog invariants (`palette::template(source).is_ok()` for standalone commands; `to_latex` canonicalization).

## Goals / Non-Goals

**Goals:**
- Provide one shared active-`\token` extractor and `#?`-to-snippet expander used by both the Equation canvas command buffer and the LaTeX source box.
- Implement the deterministic two-state suggestion lifecycle (`list_open` vs `list_closed`) with `Ctrl+Space` manual re-triggering on a `\token` only, and no auto-reopen on caret navigation or clicks.
- Add caret-anchored LaTeX autocomplete and `Tab`/`Shift+Tab` empty `[]`/`{}` placeholder cycling to the LaTeX source box with full `TextEdit` undo/redo integration.
- Expand `COMMANDS` to cover the missing palette/parser templates and distinguish standalone vs contextual entries cleanly.

**Non-Goals:**
- Fuzzy/substring or case-insensitive command matching (prefix matching stays case-sensitive).
- Tab-stop session tracking inside filled `{...}` arguments (`Tab`/`Shift+Tab` on both the Equation canvas command buffer and the LaTeX source box navigates empty unescaped `[]` and `{}` slots only, matching Equation canvas `NextPlaceholder`/`PreviousPlaceholder`).
- Visual rendered glyph icons inside autocomplete rows (text rows remain lightweight and fast; can be considered separately later).
- Changing `latex-command-standardization` canonical serialization or allowing bare/empty non-structural commands (`\mathbb{}`, `\text{}`) to commit.

## Decisions

### 1. Shared Active `\token` Extraction (`apps/desktop/src/commands.rs`)
- **Decision**: Introduce `active_command_token(text: &str, cursor_chars: usize, implicit_leading_backslash: bool) -> Option<ActiveToken>` returning `{ start_byte, end_byte, replace_end_byte, prefix, is_leading, trailing_context }`.
  - Filtering `prefix` strictly uses `&text[prefix_start..end_byte]` (text before the caret). When computing `replace_end_byte`:
    - First check if any candidate (outermost first) spans the `#?`-stripped expanded text of a `#?` catalog command (allowing optional whitespace inside empty slots/fences/environments, and without trailing ASCII letters or continuing `_`/`^`/`\nolimits`/`\limits` scripts). If so, `replace_end_byte` spans the entire empty template frame and `trailing_context = TrailingContext::None` so `\int|_{}^{}`, `\int_{|}^{}`, `\sqrt[|]{}`, and `\fra|c{}{}` replace the whole empty frame cleanly.
    - Otherwise, prefer the innermost valid `\` candidate (unless an outer `\left\<delim>` prefix owns an unclosed opening fence delimiter like `\left\V` or `\left\{`) so nested contextual tokens such as `\int\nol`, `\left( \rig`, and `\left\langle \mid` are not hijacked by multi-token catalog entries. Reject non-alphabetic, non-control-symbol prefixes whose tail after the caret already closes or continues that frame (e.g., `\sqrt[|]{x}`, `\int_{|}^{2}`, `\left( |x \right)`, `\begin{pmat|rix}...\end{pmatrix}`).
    - For ASCII-alphabetic prefixes, `replace_end_byte` extends past contiguous trailing `is_ascii_alphabetic()` bytes in `&text[end_byte..]`, and `trailing_context` classifies `&text[replace_end_byte..]` into `NonEmptyScripts` (`_`, `^`, `\nolimits`, `\limits`), `NonEmptyDelimiters` (`{`, `[`, or filled `\left<delim>...\right`), or `None`.
  - Introduce `suggestions_for_token(token: &ActiveToken, allow_contextual: bool) -> Vec<Command>` used by both surfaces: `NonEmptyScripts` hides bound templates (`_` / `^` / `\nolimits` / `\limits` after the control word, or `_`/`^` in `name`), and `NonEmptyDelimiters` hides baked-in/multi-slot forms (`{`, `[`, `_`, `^`, or ` ` in `name`).
  - For **Canvas command buffer** (`implicit_leading_backslash = true`), the text stored in `Input.name` omits the leading `\`. Scanning backward from `cursor_chars` finds the nearest unescaped `\` at or before the cursor (or treats byte `0` as the implicit leading `\`), then validates that the slice from that `\` to `cursor_chars` is a valid command prefix: either empty (immediately after `\`), ASCII alphabetic letters (`\fra`, `\beg`), a single supported control symbol (`\,`, `\:`, `\;`, `\!`), or a prefix of any catalog command name containing punctuation/braces/spaces (such as `\left(`, `\sqrt[`, `\begin{pm`, `\mathbb{R`, `\int_{`).
  - For **LaTeX source box** (`implicit_leading_backslash = false`), the scan requires an explicit unescaped `\` before the cursor (skipping `\\` row breaks so `\\` followed by nothing does not falsely treat the second `\` as a command start unless another `\` begins a new command).
  - `is_leading` is `true` only on the Canvas command buffer when `start_byte == 0` and there is no preceding expression content — this controls whether contextual tokens (`\limits`, `\nolimits`, `\right`, `\middle`) are filtered out.
- **Alternative considered**: Keeping `is_command_prefix()` on Canvas and writing a separate regex/scanner for Source Box. Rejected because both surfaces share exact prefix rules (including `\left(`, `\sqrt[`, `\begin{...}`, and `\,`), and sharing one tested extractor prevents behavioral drift.

### 2. Deterministic Snippet Expansion from Catalog `#?` Recipes
- **Decision**: Derive text-buffer snippet expansion directly from each catalog entry's canonical `source` string via `expand_snippet(source: &str) -> SnippetExpansion { text: String, cursor_char_offset: usize }`, `expand_snippet_for_replace(source: &str, strip_leading_backslash: bool, trailing_text: &str) -> SnippetExpansion`, and `expand_command_for_replace(command: Command, strip_leading_backslash: bool, trailing_text: &str) -> SnippetExpansion`:
  - Find the first `#?` marker in `source`. Its character index in the `#?`-stripped output becomes `cursor_char_offset`.
  - Strip all `#?` markers. Collapse only redundant spaces left directly inside `{ #? }` or `[ #? ]` (preserving required spacing such as `\left(  \right)` -> `\left( | \right)`, `\lim_{#? \rightarrow #?}` -> `\lim_{| \rightarrow }`, and `\begin{pmatrix} #? & #? \\ #? & #? \end{pmatrix}` -> `\begin{pmatrix} | &  \\  &  \end{pmatrix}` with caret at the first cell).
  - For entries without `#?` (symbols like `\alpha`, `\int`, `\mathbb{R}`), `text` is `source` and `cursor_char_offset` is the end of `text`.
  - When replacing an existing token via `expand_command_for_replace` / `expand_snippet_for_replace`, if `source` contains `#?` (excluding nested wrapper commands like `doubleoverline`) or `command.name` matches the expanded control word with a default brace argument (`\operatorname{sgn}`, `\hspace{1em}`), and the expanded control word is immediately followed by `{` (with `trailing_text` starting with `{` or `[`), `[` (with `trailing_text` starting with `[`), or `_`/`^`/`\nolimits`/`\limits` (with `trailing_text` starting with `_`/`^`/`\nolimits`/`\limits`), emit only the control word with `cursor_char_offset` at the end of the word so existing arguments or bounds (e.g., `\fra|c{1}{2}` -> `\dfrac|{1}{2}`, `\sq|rt[3]{x}` -> `\sqrt|[3]{x}`, `\in|t_{1}^{2}` -> `\iint|_{1}^{2}`, `\in|t\nolimits_{1}^{2}` -> `\int|\nolimits_{1}^{2}`, `\opera|torname{foo}` -> `\operatorname|{foo}`) are preserved instead of duplicating slots.
  - Note: on the Canvas command buffer, when replacing the implicit leading token (`start_byte == 0`), strip the leading `\` from `text` (and decrement `cursor_char_offset` by 1) because `Input.name` omits the leading `\`; for nested tokens (`start_byte > 0`) and the LaTeX source box, keep the leading `\`.
  - Special case for `\textstyle` / `\displaystyle`: catalog source `{\textstyle #?}` -> in Source Box or nested token inserts `{\textstyle |}`; as leading Canvas command where the leading `\` is fixed outside `Input.name`, use `textstyle{|}` (`\textstyle{#?}`) so the leading `\` stays valid. (Standardize catalog `COMMANDS` entry for `textstyle`/`displaystyle` to `\textstyle{#?}` / `\displaystyle{#?}`, which `validate_desktop_latex` and `native.rs` already support natively!)
- **Alternative considered**: Storing a separate `snippet` field per entry in `lookup.rs`. Rejected because deriving from `source` guarantees 100% parity with palette templates and avoids duplicating hundreds of strings.

### 3. Two-State Suggestion Lifecycle & `Ctrl+Space` Across Both Surfaces
- **Decision**: Track explicit `suggestions_open: bool` on both `commands::Input` (Canvas) and a new `SourceCompletionState` (Source Box):
  - **Auto-open**: Set `suggestions_open = true` ONLY when text is inserted/edited (typing, Backspace, Delete) and an active `\token` exists at the new cursor with `!= "pin"` (for exact standalone `\pin`, existing pin navigation takes precedence). Note: pasting into the command buffer or source box should keep `suggestions_open = false` so pasting `\frac{1}{2}` doesn't unexpectedly pop up autocomplete.
  - **Manual open (`Ctrl+Space`)**: When `modifiers.ctrl && !modifiers.alt && !modifiers.shift && key == Key::Space` is pressed inside the Canvas command buffer or focused LaTeX source box, check `active_command_token(...)`. If `Some(token)` and matches exist, set `suggestions_open = true`, reset selection to `0`, and request scroll-to-selected; otherwise do nothing (and consume the chord so no space is inserted).
  - **Auto-close / No reopen on navigation**:
    - Accepting a suggestion (`Enter` or click on Equation canvas; `Enter`, `Tab`, or click on LaTeX source box) sets `suggestions_open = false`.
    - Pressing `Esc` while `suggestions_open == true` sets `suggestions_open = false` (leaving the Canvas command buffer open and keeping all text in both surfaces).
    - Pressing `Esc` on Canvas when `suggestions_open == false` dismisses the command popup and restores Canvas focus.
    - Moving the caret (`ArrowLeft`, `ArrowRight`, `ArrowUp`, `ArrowDown`, `Home`, `End`, pointer click, or `Tab`/`Shift+Tab` placeholder jumps on Canvas) NEVER flips `suggestions_open` from `false` to `true`; if `suggestions_open` is already `true` and the caret moves off a valid `\token` (e.g., clicking elsewhere in the source box, jumping into an empty `{}` slot, or moving past a closing `}`), close `suggestions_open = false`.
  - **Canvas `Tab`/`Shift+Tab` placeholder navigation**:
    - Inside the Equation canvas command popup (`handle_command_key` and `draw_command_popup`), `Tab` (`Modifiers::NONE`) and `Shift+Tab` (`Modifiers::SHIFT`) NEVER accept suggestions; instead, they jump forward/backward with wraparound across empty unescaped `[]` and `{}` slots in `input.name` via `next_empty_placeholder` / `previous_empty_placeholder`, strip any `\t` text events, keep focus in `cmd_id`, update `input.cursor` + `TextEdit` cursor state, and call `close_command_suggestions_if_off_token`. If no empty slot exists, `Tab`/`Shift+Tab` are consumed without changing the caret, accepting suggestions, inserting `\t`, or losing focus.
  - **Canvas `Enter` routing**:
    - If `suggestions_open` and candidates are non-empty: accept highlighted suggestion into `Input` and set `suggestions_open = false`.
    - Otherwise (`!suggestions_open` or no candidates): run `commit_command()` to validate and commit the full buffer onto the Canvas.
- **Alternative considered**: Auto-reopening on `Left`/`Right` cursor movement. Rejected after exploration because it conflicts with multiline navigation in the LaTeX source box and creates surprising popup churn; explicit `Ctrl+Space` gives uniform, predictable control on both surfaces.

### 4. Committing Empty Structural Templates on Canvas (`commit_command`)
- **Decision**: When `commit_command()` runs on the Canvas command buffer (with the suggestion list closed):
  1. If the entire buffer is an exact bare command name matching a structural catalog template (e.g., `\frac`, `\sqrt`, `\pmatrix`) — keep existing fallback (`palette::template(cmd.source)`).
  2. If the entire buffer matches the `#?`-stripped snippet of a structural catalog template (e.g., `\frac{}{}`, `\sqrt{}`, `\sqrt[]{}`, `\left(  \right)`, `\begin{pmatrix}  &  \\  &  \end{pmatrix}`, `\int_{}^{}`, `\lim_{ \rightarrow }`) — parse via `palette::template(cmd.source)` and call `editor.insert_template(&math)` so visible `#?` placeholder boxes appear and focus the first slot!
  3. Non-structural argument-requiring commands (`\text`, `\mathbb`, `\mathfrak`, `\mathcal`, `\mathscr`, `\mathrm`, `\mathbf`, `\mathit`, `\boldsymbol`, `\operatorname`, `\mathord`, `\hspace`, `\textstyle`, `\displaystyle`, `\enclose`) — both bare and empty-braced (`\mathbb{}`, `\text{}`) — MUST NOT take the empty-template shortcut and continue through `validate_desktop_latex`, blocking commit with the unified `LaTeX error: ...` status bar message.
  4. All other expressions parse verbatim via `Self::parse_desktop_latex(&format!("\\{}", input.name))` and commit via `editor.insert_math(&math)`. (If a general parsed expression still contains empty `<mrow/>` slots, such as `\frac{1}{}`, `insert_template` or `insert_math` handles it cleanly without error.)
- **Alternative considered**: Making `latex2mathml` accept empty `\left(  \right)` and empty `\sqrt[]{}` directly. Rejected as overly invasive to the core LaTeX parser and potentially allowing malformed empty delimiters in `LaTeX source` validation; matching expanded structural catalog snippets at the desktop commit boundary preserves strict `validate_desktop_latex` guarantees for both surfaces while making Canvas two-step `Enter` effortless.

### 5. LaTeX Source Box Autocomplete & `Tab`/`Shift+Tab` Placeholder Navigation
- **Decision**:
  - **Focus lock & key interception**: In `draw_latex_panel`, when `latex_id` has focus and pin navigation is closed, register `set_focus_lock_filter(latex_id, EventFilter { tab: true, vertical_arrows: source_completion_open, escape: source_completion_open, horizontal_arrows: false })`.
  - **When `source_completion.open` is `true`**:
    - Register `MenuOwner::SourceCommand(active_token_key)` with `MenuNavigation` so held `Up`/`Down` share the exact 350 ms / 100 ms pacing with Canvas suggestions and Pin picker.
    - Intercept `Enter`, `Tab`, `Esc`, and `Ctrl+Space` BEFORE `TextEdit::show` consumes them.
    - Apply accepted snippet replacements via the same `TextEdit` undoer pattern used in `apply_source_pin_edit` (recording pre-edit and post-edit `(CCursorRange, String)` snapshots so `Ctrl+Z` cleanly restores the typed `\prefix` or pre-trigger text, and setting the new caret to the snippet's first slot).
    - Render the popup using the existing caret-anchored positioning helper (shared with `Placement::Source` in `pins/placement.rs`, flipping above/below `source_caret` within viewport bounds).
  - **When `source_completion.open` is `false` (and pin picker is closed)**:
    - Intercept `Tab` (`Modifiers::NONE`) and `Shift+Tab` (`Modifiers::SHIFT`) BEFORE `TextEdit::show`.
    - Scan `self.latex` with `find_empty_placeholder_slots(source: &str) -> Vec<usize>` (char indices directly inside unescaped empty `{}` or `[]` pairs, skipping `\{`, `\}`, `\[`, `\]` by tracking backslash escape parity).
    - Jump to the next char index `> caret_char` (or wrap to `slots[0]`) on `Tab`, or previous char index `< caret_char` (or wrap to `slots.last()`) on `Shift+Tab`, updating `TextEdit`'s `CCursorRange` cleanly without modifying text or losing focus. If `slots.is_empty()`, consume the key and leave the caret unchanged.
- **Alternative considered**: Moving `TextEdit` focus to the next widget on `Tab` when no placeholders exist. Rejected per user decision to match Equation canvas `Tab`/`Shift+Tab` placeholder semantics and never lose focus or insert literal `\t`.

### 6. Catalog Organization (`crates/eqntide/src/catalog/lookup.rs`)
- **Decision**:
  - Add the 6 missing template families directly to `COMMANDS` in `lookup.rs` so every standalone entry satisfies the existing `palette::template(source).is_ok()` invariant:
    1. Roots: `("sqrt[]{}", "nth root", r"\sqrt[#?]{#?}")`.
    2. Big operators / integrals / limits with stacked & `\nolimits` bounds: e.g., `int_{}`, `int_{}^{}`, `int\nolimits_{}`, `int\nolimits_{}^{}` (and matching entries for `iint`, `iiint`, `oint`, `oiint`, `oiiint`, `varointclockwise`, `ointctrclockwise`, `sum`, `prod`, `coprod`, `bigcup`, `bigcap`, `bigwedge`, `bigvee`, `bigotimes`, `bigoplus`, `bigodot`, plus `lim_{ \rightarrow }` -> `\lim_{#? \rightarrow #?}`, `min_{}` -> `\min_{#?}`, `max_{}` -> `\max_{#?}`).
    3. Environments & matrix shorthands: full `\begin{...}` templates (`begin{matrix}`, `begin{pmatrix}`, `begin{bmatrix}`, `begin{vmatrix}`, `begin{Vmatrix}`, `begin{Bmatrix}`, `begin{cases}`, `begin{aligned}`, `begin{array}{l}`, `begin{gathered}` — with complete `\begin{...} ... \end{...}` recipes) plus missing shorthands (`matrix`, `vmatrix`, `Vmatrix`, `Bmatrix`, `aligned`).
    4. Quick number sets: `mathbb{R}`, `mathbb{Z}`, `mathbb{N}`, `mathbb{Q}`, `mathbb{C}`.
    5. Labeled braces/brackets/arrows/over-under: `overbrace{}^{}`, `underbrace{}_{}`, `overbracket{}^{}`, `underbracket{}_{}`, `xrightarrow[]{}`, `xleftarrow[]{}`, `overset{}{\underset{}{}}`, `overset{}{\overline{}}`, `underset{}{\underline{}}`.
    6. Enclosures & misc: `mathord` (`\mathord{#?}`), `enclose{longdiv}{}`, `enclose{roundedbox}{}`, `enclose{horizontalstrike}{}`.
  - Add a separate `CONTEXTUAL_COMMANDS: &[(&str, &str, &str)]` constant in `eqntide::catalog` for `limits`, `nolimits`, `right`, `middle` so `COMMANDS` keeps its strict standalone-insertable contract while `commands::suggestions_for_context(prefix, allow_contextual)` merges them whenever `!is_leading` (nested Canvas buffer tokens and LaTeX source box).
  - Keep exact-match-first sorting (`cmd.name != prefix`) and `\left` fence prioritization; when multiple templates share a base word (e.g., `int`, `int_{}^{}`, `int_{}`, `int\nolimits_{}^{}`, `int\nolimits_{}`), exact `int` naturally ranks first followed by its variants.

## Risks / Trade-offs

- **[Two-step Enter habit shift on Canvas]** -> Users accustomed to typing `\alpha` + single `Enter` will now press `Enter` to accept `\alpha` (closing the list) and `Enter` again to commit (or keep typing `\alpha + \beta` and press `Enter` once). Mitigation: Update popup footer hints clearly to reflect Canvas list-open (`↑↓ select · Enter complete · Esc hide`), Source list-open (`↑↓ select · Tab/Enter complete · Esc hide`), and Canvas list-closed (`Enter insert · Esc cancel`) states, and update existing tests in `apps/desktop/src/app/tests/canvas_input_tests/commands_cases.rs` to match the refined contract.
- **[Platform shortcut interference for `Ctrl+Space` on macOS/IME]** -> macOS or CJK IMEs may intercept `Ctrl+Space` at the OS level before egui receives it. Mitigation: Bind to `modifiers.ctrl && !modifiers.alt && !modifiers.shift && Key::Space` (never `Cmd+Space` on macOS which is always Spotlight) and ensure automatic trigger on typing a new `\token` works without needing `Ctrl+Space`.
- **[`TextEdit` cursor & undoer synchronization on frame boundaries]** -> Mutating `self.latex` and `TextEdit` state must happen before `TextEdit::show` renders in the same frame so the caret and galley stay in sync without flicker. Mitigation: Reuse the proven `SourceEdit` pre-frame application pattern already tested in `apps/desktop/src/app/pins/source.rs`.
- **[Large `COMMANDS` list with big-operator variants]** -> Adding stacked + `\nolimits` variants increases candidate count for broad prefixes like `\`. Mitigation: The suggestion list already uses a bounded scrollable viewport (`ScrollArea` when > 8 items) with no truncation and paced arrow navigation; verify benchmark/scroll responsiveness in tests.
