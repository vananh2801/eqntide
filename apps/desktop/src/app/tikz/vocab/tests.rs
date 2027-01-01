use super::{
    cwl::{default_cwl_dir, import_cwl_files_into, parse_cwl, remove_cwl_file_in},
    extract::{extract_dependencies, extract_symbols, ExtractMode},
    tex_probe::{
        probe_targets_with, scan_tex_file, KpsewhichOutcome, ProbeBatchUpdate, ProbeTarget,
        TikzVocabUpdate, TikzVocabUpdateKind,
    },
    TikzVocab,
};
use crate::{
    app::tikz::{
        catalog::{build_completion_edit, resolve_scanned_completion_with_extra},
        scanner,
        template_modal::TemplateAction,
        tests::{new_app, press_tikz_key, run_tikz_frame, setup_tikz_zone_ctx, stable_frame},
    },
    Event,
};
use eframe::egui::{self, Event as EguiEvent, Key, Modifiers};
use std::collections::HashMap;
use std::fs;
use std::sync::{mpsc, Arc, Mutex};
use std::time::{Duration, Instant};

#[test]
fn layer1_extracts_template_macros_environments_styles_and_ignores_comments() {
    let template = r"
\documentclass[tikz]{standalone}
\usepackage{tikz}
% \newcommand{\commentedOut}[1]{#1}
\newcommand{\myvec}[1]{\vec{#1}}
\newcommand*{\pair}[2]{(#1,#2)}
\renewcommand{\optcmd}[2][x]{#1 + #2}
\NewDocumentCommand{\xcmd}{o m m}{#2 #3}
\DeclareMathOperator*{\argmax}{arg\,max}
\def\radius{2}
\newenvironment{mybox}{}{}
\NewDocumentEnvironment{customenv}{m}{}{}
\tikzset{
    my thick/.style={line width=2pt, dashed},
    my scaled/.style={scale=#1},
    /tikz/my flag/.is if=myflag,
    \@hidden/.style={red},
}
\tikzstyle{legacy box}=[draw, rounded corners]
\newcommand{\@internalMacro}{secret}
";
    let symbols = extract_symbols(template, ExtractMode::User);

    let find_cmd = |name: &str| {
        symbols
            .commands
            .iter()
            .find(|item| item.match_text.as_ref() == name)
    };
    let myvec = find_cmd(r"\myvec").expect("myvec command");
    assert_eq!(myvec.display_title.as_ref(), r"\myvec{}");

    let pair = find_cmd(r"\pair").expect("pair command");
    assert_eq!(pair.display_title.as_ref(), r"\pair{}{}");

    let optcmd = find_cmd(r"\optcmd").expect("optcmd with optional first arg");
    assert_eq!(optcmd.display_title.as_ref(), r"\optcmd{}");

    let xcmd = find_cmd(r"\xcmd").expect("xparse command");
    assert_eq!(xcmd.display_title.as_ref(), r"\xcmd{}{}");

    let argmax = find_cmd(r"\argmax").expect("math operator");
    assert_eq!(argmax.display_title.as_ref(), r"\argmax");

    assert!(find_cmd(r"\radius").is_some());
    assert!(find_cmd(r"\commentedOut").is_none());
    assert!(find_cmd(r"\@internalMacro").is_none());

    let env_names: Vec<_> = symbols
        .environments
        .iter()
        .map(|item| item.match_text.as_ref())
        .collect();
    assert!(env_names.contains(&"mybox"));
    assert!(env_names.contains(&"customenv"));

    let find_key = |name: &str| {
        symbols
            .option_keys
            .iter()
            .find(|item| item.match_text.as_ref() == name)
    };
    let my_thick = find_key("my thick").expect("flag style");
    assert!(!my_thick.takes_equals);
    assert_eq!(my_thick.display_title.as_ref(), "my thick");

    let my_scaled = find_key("my scaled").expect("parameterized style");
    assert!(my_scaled.takes_equals);
    assert_eq!(my_scaled.display_title.as_ref(), "my scaled=");

    let my_flag = find_key("my flag").expect("stripped /tikz/ prefix");
    assert!(!my_flag.takes_equals);

    let legacy = find_key("legacy box").expect("tikzstyle");
    assert!(!legacy.takes_equals);

    assert!(find_key("@hidden").is_none());
}

#[test]
fn layer2_activates_package_and_library_bundles_dynamically_with_template() {
    let base_template = r"\documentclass[tikz]{standalone}
\usepackage{tikz}
\begin{document}
{{TIKZ_CODE}}
\end{document}";
    let mut vocab = TikzVocab::default();
    vocab.sync(base_template, "", 1);
    assert!(vocab
        .extra()
        .environments
        .iter()
        .all(|item| item.match_text.as_ref() != "circuitikz"));
    assert!(vocab
        .extra()
        .option_keys
        .iter()
        .all(|item| item.match_text.as_ref() != "on grid"));

    let enriched_template = r"\documentclass[tikz]{standalone}
\usepackage{tikz, circuitikz, pgfplots}
\usetikzlibrary{positioning, decorations.pathmorphing}
\usepgfplotslibrary{groupplots}
\begin{document}
{{TIKZ_CODE}}
\end{document}";
    let pending = vocab.sync(enriched_template, "", 1);
    assert!(pending.contains(&ProbeTarget::Package("circuitikz".into())));
    assert!(pending.contains(&ProbeTarget::Package("pgfplots".into())));
    assert!(pending.contains(&ProbeTarget::TikzLibrary("positioning".into())));
    assert!(pending.contains(&ProbeTarget::PgfplotsLibrary("groupplots".into())));
    assert!(!pending.contains(&ProbeTarget::Package("tikz".into())));

    let extra = vocab.extra();
    assert!(extra
        .environments
        .iter()
        .any(|item| item.match_text.as_ref() == "circuitikz"));
    assert!(extra
        .commands
        .iter()
        .any(|item| item.match_text.as_ref() == r"\ctikzset"));
    assert!(extra
        .option_keys
        .iter()
        .any(|item| item.match_text.as_ref() == "on grid"));
    assert!(extra
        .option_keys
        .iter()
        .any(|item| item.match_text.as_ref() == "zigzag"));
    assert!(extra
        .option_keys
        .iter()
        .any(|item| item.match_text.as_ref() == "horizontal sep"));

    // Removing the packages removes their bundled suggestions immediately.
    vocab.sync(base_template, "", 1);
    assert!(vocab
        .extra()
        .environments
        .iter()
        .all(|item| item.match_text.as_ref() != "circuitikz"));
}

#[test]
fn layer3_probes_sty_and_sibling_inputs_filters_internals_and_caches_results() {
    let temp = tempfile::tempdir().expect("tempdir");
    let sty_path = temp.path().join("mycustompkg.sty");
    let sibling_path = temp.path().join("mycustompkg-extra.tex");
    fs::write(
        &sty_path,
        r"
\ProvidesPackage{mycustompkg}
\newcommand{\pkgDrawArrow}[2]{#1 -> #2}
\newcommand{\@privateHelper}{internal}
\newcommand{\__expl_internal:nn}{l3}
\newenvironment{pkgdiagram}{}{}
\tikzset{pkg highlight/.style={red, thick}, pkg width/.code={#1}}
\input{mycustompkg-extra}
",
    )
    .expect("write sty");
    fs::write(
        &sibling_path,
        r"
\newcommand{\pkgSiblingMacro}[1]{#1}
",
    )
    .expect("write sibling");

    let target = ProbeTarget::Package("mycustompkg".into());
    let update = probe_targets_with(vec![target.clone()], |filenames| {
        assert_eq!(filenames, ["mycustompkg.sty"]);
        let mut map = HashMap::new();
        map.insert("mycustompkg.sty".to_owned(), sty_path.clone());
        KpsewhichOutcome::Resolved(map)
    });
    let TikzVocabUpdateKind::Probes(batch) = update.kind else {
        panic!("expected probe batch update");
    };
    assert!(!batch.kpsewhich_unavailable);
    assert!(!batch.timed_out);
    assert_eq!(batch.entries.len(), 1);

    let entry = &batch.entries[0].1;
    assert_eq!(entry.path.as_deref(), Some(sty_path.as_path()));
    let cmd_names: Vec<_> = entry
        .symbols
        .commands
        .iter()
        .map(|item| item.match_text.as_ref())
        .collect();
    assert!(cmd_names.contains(&r"\pkgDrawArrow"));
    assert!(cmd_names.contains(&r"\pkgSiblingMacro"));
    assert!(!cmd_names.contains(&r"\@privateHelper"));
    assert!(!cmd_names.contains(&r"\__expl_internal:nn"));

    let mut vocab = TikzVocab::default();
    let template = r"\usepackage{mycustompkg}";
    let pending = vocab.sync(template, "", 1);
    assert_eq!(pending, vec![target.clone()]);
    // Already in flight: second sync does not duplicate the probe request.
    assert!(vocab.sync(template, "", 1).is_empty());

    vocab.apply_probe_batch(batch);
    // Cached: subsequent syncs and figure resets reuse the cached scan without re-probing.
    assert!(vocab.sync(template, "", 1).is_empty());
    vocab.reset_for_figure();
    assert!(vocab.sync(template, "", 2).is_empty());

    let code = r"\pkgDraw";
    let context = resolve_scanned_completion_with_extra(
        code,
        &scanner::scan(code),
        code.chars().count(),
        vocab.extra(),
    )
    .expect("completion context");
    assert_eq!(context.candidates[0].match_text.as_ref(), r"\pkgDrawArrow");
    assert_eq!(
        context.candidates[0].display_title.as_ref(),
        r"\pkgDrawArrow{}{}"
    );
    let edit = build_completion_edit(code, &context, &context.candidates[0]);
    assert_eq!(edit.replacement, r"\pkgDrawArrow{}{}");
}

#[test]
fn layer3_missing_kpsewhich_disables_further_probes_gracefully() {
    let mut vocab = TikzVocab::default();
    let template = r"\usepackage{somepkg}";
    let pending = vocab.sync(template, "", 1);
    assert_eq!(pending, vec![ProbeTarget::Package("somepkg".into())]);

    let update = probe_targets_with(pending, |_| KpsewhichOutcome::MissingTool);
    let TikzVocabUpdateKind::Probes(batch) = update.kind else {
        panic!("expected probe batch update");
    };
    assert!(batch.kpsewhich_unavailable);
    vocab.apply_probe_batch(batch);

    let next_template = r"\usepackage{anotherpkg}";
    assert!(vocab.sync(next_template, "", 1).is_empty());
}

#[test]
fn extract_dependencies_handles_multiline_lists_and_options() {
    let template = r"
\usepackage[utf8]{inputenc}
\usepackage[siunitx, RPvoltages]{circuitikz,
  pgfplots}
\RequirePackage{tkz-euclide}
\usetikzlibrary{
  calc,
  arrows.meta, % comment
  positioning
}
\usepgfplotslibrary{groupplots, fillbetween}
";
    let deps = extract_dependencies(template);
    assert_eq!(
        deps.packages,
        ["inputenc", "circuitikz", "pgfplots", "tkz-euclide"]
    );
    assert_eq!(deps.tikz_libraries, ["calc", "arrows.meta", "positioning"]);
    assert_eq!(deps.pgfplots_libraries, ["groupplots", "fillbetween"]);
}

#[test]
fn probe_skips_option_like_names_without_losing_valid_packages() {
    let mut vocab = TikzVocab::default();
    let pending = vocab.sync(r"\usepackage{--help,tkz-tab,-version}", "", 1);
    assert_eq!(pending, [ProbeTarget::Package("tkz-tab".into())]);
}

#[test]
fn desktop_tikz_tab_completes_template_package_and_probed_symbols() {
    let ctx = setup_tikz_zone_ctx(false);
    let mut app = new_app();
    app.activate_tikz_tab();
    stable_frame(&mut app, &ctx);

    app.open_tikz_template_editor(&ctx);
    app.tikz.template_draft = Some(
        r"\documentclass[tikz]{standalone}
\usepackage{tikz, circuitikz, mylivepkg}
\newcommand{\myCustomVec}[1]{\vec{#1}}
\tikzset{accent line/.style={thick, dashed}}
\begin{document}
{{TIKZ_CODE}}
\end{document}"
            .into(),
    );
    app.apply_tikz_template_action(TemplateAction::Save, |_| Ok(()), || Ok(String::new()));

    let temp = tempfile::tempdir().expect("tempdir");
    let sty_path = temp.path().join("mylivepkg.sty");
    fs::write(&sty_path, r"\newcommand{\livePkgCmd}[1]{#1}").expect("write sty");
    let probed_entry = scan_tex_file(&sty_path);
    app.tx
        .send(Event::TikzVocabLoaded(Box::new(
            TikzVocabUpdate::from_probes(ProbeBatchUpdate {
                generation: app.tikz.vocab.probe_request_gen(),
                kpsewhich_unavailable: false,
                timed_out: false,
                entries: vec![(ProbeTarget::Package("mylivepkg".into()), probed_entry)],
            }),
        )))
        .expect("send vocab event");
    app.process_events(&ctx);

    let id = app.tikz_code_input_id().unwrap();
    ctx.memory_mut(|mem| mem.request_focus(id));

    // 1. Complete user-defined template macro with argument frame.
    app.tikz.source.code = String::new();
    stable_frame(&mut app, &ctx);
    run_tikz_frame(&mut app, &ctx, vec![EguiEvent::Text(r"\myCustom".into())]);
    press_tikz_key(&mut app, &ctx, Key::Enter, Modifiers::NONE);
    assert_eq!(app.tikz.source.code, r"\myCustomVec{}");

    // 2. Complete bundled circuitikz environment and template style key inside it.
    app.tikz.source.code = r"\begin{circui".into();
    let end = app.tikz.source.code.chars().count();
    crate::app::completion::keys::set_text_cursor(&ctx, id, end);
    stable_frame(&mut app, &ctx);
    run_tikz_frame(&mut app, &ctx, vec![EguiEvent::Text("t".into())]);
    press_tikz_key(&mut app, &ctx, Key::Enter, Modifiers::NONE);
    assert_eq!(app.tikz.source.code, r"\begin{circuitikz}");

    run_tikz_frame(&mut app, &ctx, vec![EguiEvent::Text("[accent l".into())]);
    press_tikz_key(&mut app, &ctx, Key::Enter, Modifiers::NONE);
    assert_eq!(app.tikz.source.code, r"\begin{circuitikz}[accent line");

    // 3. Complete Layer-3 probed package command delivered through Event::TikzVocabLoaded.
    app.tikz.source.code = String::new();
    stable_frame(&mut app, &ctx);
    run_tikz_frame(&mut app, &ctx, vec![EguiEvent::Text(r"\livePkg".into())]);
    press_tikz_key(&mut app, &ctx, Key::Enter, Modifiers::NONE);
    assert_eq!(app.tikz.source.code, r"\livePkgCmd{}");
}

#[test]
fn cwl_parser_extracts_commands_environments_and_keyvals_while_skipping_hidden_entries() {
    let sample = r"
# comment line
#include:xcolor
\cwlCommand[opt]{arg1}{arg2}
\cwlPlain#n
\cwlStar*#*
\cwlHidden{arg}#S
\cwlInternal@macro#n
\begin{cwldiagram}[options]
\end{cwldiagram}

#keyvals:\cwlCommand,\begin{cwldiagram}
cwl width=%<dimen%>
cwl flag
/tikz/cwl scoped=%<val%>
hidden key#S
#endkeyvals

#keyvals:\usepackage
ignoredpkgopt
#endkeyvals
";
    let symbols = parse_cwl(sample);

    let find_cmd = |name: &str| {
        symbols
            .commands
            .iter()
            .find(|item| item.match_text.as_ref() == name)
    };
    assert_eq!(
        find_cmd(r"\cwlCommand").unwrap().display_title.as_ref(),
        r"\cwlCommand{}{}"
    );
    assert_eq!(
        find_cmd(r"\cwlPlain").unwrap().display_title.as_ref(),
        r"\cwlPlain"
    );
    assert!(find_cmd(r"\cwlStar").is_none());
    assert!(find_cmd(r"\cwlHidden").is_none());
    assert!(find_cmd(r"\cwlInternal@macro").is_none());

    assert!(symbols
        .environments
        .iter()
        .any(|item| item.match_text.as_ref() == "cwldiagram"));

    let find_key = |name: &str| {
        symbols
            .option_keys
            .iter()
            .find(|item| item.match_text.as_ref() == name)
    };
    assert!(find_key("cwl width").unwrap().takes_equals);
    assert!(!find_key("cwl flag").unwrap().takes_equals);
    assert!(find_key("cwl scoped").unwrap().takes_equals);
    assert!(find_key("hidden key").is_none());
    assert!(find_key("ignoredpkgopt").is_none());
}

#[test]
fn desktop_add_cwl_event_imports_files_atomically_and_activates_suggestions() {
    let source_dir = tempfile::tempdir().expect("source tempdir");
    let managed_dir = tempfile::tempdir().expect("managed cwl tempdir");
    let cwl_path = source_dir.path().join("custom-shapes.cwl");
    fs::write(
        &cwl_path,
        r"
\customCwlDraw[opt]{first}{second}
\begin{cwlcanvas}
\end{cwlcanvas}
#keyvals:\draw,\begin{cwlcanvas}
cwl stroke=%<width%>
cwl dotted
#endkeyvals
",
    )
    .expect("write cwl");

    if let Some(dir) = default_cwl_dir() {
        assert_eq!(dir.file_name().and_then(|name| name.to_str()), Some("cwl"));
    }
    assert_eq!(
        import_cwl_files_into(managed_dir.path(), std::slice::from_ref(&cwl_path)).expect("import"),
        1
    );
    assert!(managed_dir.path().join("custom-shapes.cwl").is_file());

    let ctx = setup_tikz_zone_ctx(false);
    let mut app = new_app();
    app.activate_tikz_tab();
    let app_cwl_dir = tempfile::tempdir().expect("app cwl tempdir");
    app.tikz.vocab.set_cwl_dir(app_cwl_dir.path().to_path_buf());
    let before_load = app.tikz.vocab.vocab_events_applied;
    stable_frame(&mut app, &ctx);
    wait_for_vocab_events_since(&mut app, &ctx, before_load, 1);

    let before_import = app.tikz.vocab.vocab_events_applied;
    app.tx
        .send(Event::TikzCwlPaths(vec![cwl_path]))
        .expect("send cwl event");
    app.process_events(&ctx);
    wait_for_vocab_events_since(&mut app, &ctx, before_import, 1);
    assert!(app_cwl_dir.path().join("custom-shapes.cwl").is_file());

    let id = app.tikz_code_input_id().unwrap();
    ctx.memory_mut(|mem| mem.request_focus(id));

    app.tikz.source.code = String::new();
    stable_frame(&mut app, &ctx);
    run_tikz_frame(&mut app, &ctx, vec![EguiEvent::Text(r"\customCwl".into())]);
    press_tikz_key(&mut app, &ctx, Key::Enter, Modifiers::NONE);
    assert_eq!(app.tikz.source.code, r"\customCwlDraw{}{}");

    app.tikz.source.code = r"\draw[cwl st".into();
    let end = app.tikz.source.code.chars().count();
    crate::app::completion::keys::set_text_cursor(&ctx, id, end);
    stable_frame(&mut app, &ctx);
    run_tikz_frame(&mut app, &ctx, vec![EguiEvent::Text("r".into())]);
    press_tikz_key(&mut app, &ctx, Key::Enter, Modifiers::NONE);
    assert_eq!(app.tikz.source.code, r"\draw[cwl stroke=");
}

#[test]
fn desktop_inline_cwl_manager_lists_removes_and_restores_code_focus() {
    let source_dir = tempfile::tempdir().expect("source tempdir");
    let managed_dir = tempfile::tempdir().expect("managed cwl tempdir");
    let outside_file = source_dir.path().join("outside.cwl");
    fs::write(&outside_file, r"\outsideCmd").expect("write outside");
    assert!(
        remove_cwl_file_in(managed_dir.path(), &outside_file).is_err(),
        "must refuse deleting a CWL file outside the managed directory"
    );

    let alpha = source_dir.path().join("alpha-pkg.cwl");
    let beta = source_dir.path().join("beta-pkg.cwl");
    fs::write(&alpha, r"\alphaOnlyCmd{arg}").expect("write alpha");
    fs::write(&beta, r"\betaOnlyCmd").expect("write beta");

    let ctx = setup_tikz_zone_ctx(false);
    let mut app = new_app();
    app.activate_tikz_tab();
    app.tikz.vocab.set_cwl_dir(managed_dir.path().to_path_buf());
    let before_load = app.tikz.vocab.vocab_events_applied;
    let _ = stable_frame(&mut app, &ctx);
    wait_for_vocab_events_since(&mut app, &ctx, before_load, 1);
    let code_id = app.tikz.code_editor_id.expect("code editor id");

    // Opening CWL manager when empty shows header Add/Save in TikzHeader and omits empty TikzCode.
    let before_refresh = app.tikz.vocab.vocab_events_applied;
    app.open_tikz_cwl_manager(&ctx);
    wait_for_vocab_events_since(&mut app, &ctx, before_refresh, 1);
    let empty_output = stable_frame(&mut app, &ctx);
    assert!(app.tikz.cwl_manager_open);
    assert_eq!(
        app.navigation
            .zone_nav
            .snapshot
            .zone(crate::app::zone_nav::ZoneKind::TikzHeader)
            .unwrap()
            .control_ids
            .len(),
        2
    );
    assert!(
        app.navigation
            .zone_nav
            .snapshot
            .zone(crate::app::zone_nav::ZoneKind::TikzCode)
            .is_none(),
        "empty CWL list omits the lower TikzCode zone"
    );
    assert!(empty_output.shapes.iter().any(|clipped| matches!(
        &clipped.shape,
        eframe::egui::Shape::Text(shape) if shape.galley.text() == app.tr(crate::i18n::TextKey::TikzCwlEmpty)
    )));
    assert!(empty_output.shapes.iter().any(|clipped| matches!(
        &clipped.shape,
        eframe::egui::Shape::Text(shape) if shape.galley.text() == app.tr(crate::i18n::TextKey::TikzCwlAddButton)
    )));
    assert!(empty_output.shapes.iter().any(|clipped| matches!(
        &clipped.shape,
        eframe::egui::Shape::Text(shape) if shape.galley.text() == app.tr(crate::i18n::TextKey::CommonSave)
    )));

    // Importing two CWL files populates TikzHeader [Add, Save] and TikzCode [alpha trash, beta trash].
    let before_import = app.tikz.vocab.vocab_events_applied;
    app.handle_tikz_cwl_paths(vec![beta.clone(), alpha.clone()]);
    wait_for_vocab_events_since(&mut app, &ctx, before_import, 1);
    let populated_output = stable_frame(&mut app, &ctx);
    for expected in ["alpha-pkg.cwl", "beta-pkg.cwl"] {
        assert!(populated_output.shapes.iter().any(|clipped| matches!(
            &clipped.shape,
            eframe::egui::Shape::Text(shape) if shape.galley.text() == expected
        )));
    }
    let header_zone = app
        .navigation
        .zone_nav
        .snapshot
        .zone(crate::app::zone_nav::ZoneKind::TikzHeader)
        .unwrap();
    let list_zone = app
        .navigation
        .zone_nav
        .snapshot
        .zone(crate::app::zone_nav::ZoneKind::TikzCode)
        .unwrap();
    assert!(header_zone.rect.bottom() < list_zone.rect.top());
    let header_controls = header_zone.control_ids.clone();
    let list_controls = list_zone.control_ids.clone();
    assert_eq!(header_controls.len(), 2);
    assert_eq!(list_controls.len(), 2);

    // Activating alpha's trash control deletes alpha-pkg.cwl and drops its commands immediately.
    let before_remove = app.tikz.vocab.vocab_events_applied;
    ctx.memory_mut(|mem| mem.request_focus(list_controls[0]));
    press_tikz_key(&mut app, &ctx, Key::Enter, Modifiers::NONE);
    wait_for_vocab_events_since(&mut app, &ctx, before_remove, 1);
    let after_delete = stable_frame(&mut app, &ctx);
    assert!(!managed_dir.path().join("alpha-pkg.cwl").exists());
    assert!(managed_dir.path().join("beta-pkg.cwl").exists());
    assert!(!after_delete.shapes.iter().any(|clipped| matches!(
        &clipped.shape,
        eframe::egui::Shape::Text(shape) if shape.galley.text() == "alpha-pkg.cwl"
    )));
    assert!(after_delete.shapes.iter().any(|clipped| matches!(
        &clipped.shape,
        eframe::egui::Shape::Text(shape) if shape.galley.text() == "beta-pkg.cwl"
    )));
    assert!(app
        .tikz
        .vocab
        .extra()
        .commands
        .iter()
        .all(|item| item.match_text != r"\alphaOnlyCmd"));
    assert!(app
        .tikz
        .vocab
        .extra()
        .commands
        .iter()
        .any(|item| item.match_text == r"\betaOnlyCmd"));

    // Activating Save in TikzHeader closes the CWL manager and restores focus to the TikZ code input.
    ctx.memory_mut(|mem| mem.request_focus(header_controls[1]));
    press_tikz_key(&mut app, &ctx, Key::Enter, Modifiers::NONE);
    let _ = stable_frame(&mut app, &ctx);
    assert!(!app.tikz.cwl_manager_open);
    assert!(ctx.memory(|mem| mem.has_focus(code_id)));
}

#[test]
fn local_commands_override_shared_math_frames_and_rank_with_standard_commands() {
    let template = r"\newcommand{\underhat}[2]{#1#2}";
    let code = r"\newcommand{\underdot}[2]{#1#2}\under";
    let mut vocab = TikzVocab::default();
    vocab.sync(template, code, 1);
    let context = resolve_scanned_completion_with_extra(
        code,
        &scanner::scan(code),
        code.len(),
        vocab.extra(),
    )
    .unwrap();
    let titles: Vec<_> = context
        .candidates
        .iter()
        .map(|item| item.display_title.as_ref())
        .collect();
    let fallback = titles
        .iter()
        .position(|title| *title == r"\underbracket{}")
        .unwrap();
    for title in [r"\underhat{}{}", r"\underdot{}{}", r"\underline{}"] {
        let position = titles.iter().position(|entry| *entry == title).unwrap();
        assert!(position < fallback, "{titles:?}");
    }
    assert!(!titles.contains(&r"\underhat{}"));
    assert!(!titles.contains(&r"\underdot{}"));
}

#[test]
fn loaded_math_bundles_keep_entries_outside_the_shared_catalog() {
    let mut vocab = TikzVocab::default();
    vocab.sync(r"\usepackage{amsmath,mathtools}", "", 1);
    let extra = vocab.extra();
    for name in [r"\substack", r"\cfrac", r"\coloneqq", r"\eqqcolon"] {
        assert!(extra.commands.iter().any(|item| item.match_text == name));
    }
    for name in ["gather*", "multline", "dcases", "smallmatrix"] {
        assert!(extra
            .environments
            .iter()
            .any(|item| item.match_text == name));
    }
    for name in [r"\mathscr", r"\implies"] {
        assert!(extra.commands.iter().all(|item| item.match_text != name));
    }
}

#[test]
fn coordinate_edits_reuse_vocabulary_until_symbols_change() {
    let mut vocab = TikzVocab::default();
    let template = r"\usepackage{pgfplots}";
    vocab.sync(template, r"\draw (0,0);", 1);
    let generation = vocab.generation();
    let merges = vocab.merge_count;
    let template_extracts = vocab.template_extract_count;
    assert!(vocab.sync(template, r"\draw (2,0);", 2).is_empty());
    assert_eq!(vocab.merge_count, merges);
    assert_eq!(vocab.template_extract_count, template_extracts);
    assert_eq!(vocab.generation(), generation);

    vocab.sync(template, r"\newcommand{\plotCustom}{x}", 3);
    assert_eq!(vocab.template_extract_count, template_extracts);
    assert_ne!(vocab.generation(), generation);
    assert!(vocab
        .extra()
        .commands
        .iter()
        .any(|item| item.match_text == r"\plotCustom"));

    // Replacing a code definition removes the old symbol and adds the new one without probes.
    let gen_before_replace = vocab.generation();
    assert!(vocab
        .sync(template, r"\newcommand{\plotRenamed}[2]{#1#2}", 4)
        .is_empty());
    assert_ne!(vocab.generation(), gen_before_replace);
    assert!(vocab
        .extra()
        .commands
        .iter()
        .all(|item| item.match_text != r"\plotCustom"));
    assert!(vocab
        .extra()
        .commands
        .iter()
        .any(|item| item.display_title == r"\plotRenamed{}{}"));
}

#[test]
fn template_mode_toggle_and_package_edits_update_only_affected_entries() {
    let ctx = setup_tikz_zone_ctx(false);
    let mut app = new_app();
    app.activate_tikz_tab();
    app.tikz.source.code = r"\draw (0,0);".into();
    stable_frame(&mut app, &ctx);

    let code_extracts = app.tikz.vocab.code_extract_count;
    let merges = app.tikz.vocab.merge_count;
    app.open_tikz_template_editor(&ctx);
    stable_frame(&mut app, &ctx);
    app.close_tikz_template_editor(&ctx);
    stable_frame(&mut app, &ctx);
    assert_eq!(app.tikz.vocab.code_extract_count, code_extracts);
    assert_eq!(app.tikz.vocab.merge_count, merges);

    // Changing template packages updates Layer 2 without re-extracting code.
    let mut vocab = TikzVocab::default();
    vocab.sync(r"\usepackage{tikz}", r"\draw (0,0);", 1);
    let code_extracts = vocab.code_extract_count;
    let pending = vocab.sync(r"\usepackage{tikz, circuitikz}", r"\draw (0,0);", 1);
    assert_eq!(vocab.code_extract_count, code_extracts);
    assert_eq!(pending, vec![ProbeTarget::Package("circuitikz".into())]);
    assert!(vocab
        .extra()
        .environments
        .iter()
        .any(|item| item.match_text == "circuitikz"));
}

#[test]
fn async_cwl_delayed_read_cannot_revive_removed_symbols_and_failed_ops_keep_ui_responsive() {
    let source_dir = tempfile::tempdir().expect("source tempdir");
    let managed_dir = tempfile::tempdir().expect("managed tempdir");
    let alpha_path = managed_dir.path().join("alpha.cwl");
    let keep_path = managed_dir.path().join("keep.cwl");
    fs::write(&alpha_path, "\\alphaDelayedCmd{arg}\n").expect("write alpha");
    fs::write(&keep_path, "\\keepCmd\n").expect("write keep");

    let (started_tx, started_rx) = mpsc::channel();
    let (release_tx, release_rx) = mpsc::channel();
    let release_rx = Arc::new(Mutex::new(release_rx));

    let ctx = setup_tikz_zone_ctx(false);
    let mut app = new_app();
    app.activate_tikz_tab();
    app.tikz.vocab.set_cwl_dir(managed_dir.path().to_path_buf());
    app.tikz.vocab.set_cwl_read_hook(Arc::new(move |_| {
        let _ = started_tx.send(());
        let _ = release_rx.lock().unwrap().recv();
    }));

    // Trigger initial background CWL load and wait until the worker is inside the hook.
    stable_frame(&mut app, &ctx);
    started_rx
        .recv_timeout(Duration::from_secs(5))
        .expect("delayed CWL read started");

    // UI remains responsive and accepts typing while the background CWL read is blocked.
    let id = app.tikz_code_input_id().unwrap();
    ctx.memory_mut(|mem| mem.request_focus(id));
    app.tikz.source.code.clear();
    stable_frame(&mut app, &ctx);
    run_tikz_frame(&mut app, &ctx, vec![EguiEvent::Text(r"\draw".into())]);
    assert_eq!(app.tikz.source.code, r"\draw");

    // Remove alpha.cwl off-thread before the delayed initial read completes.
    let before_remove = app.tikz.vocab.vocab_events_applied;
    app.remove_tikz_cwl_file(&alpha_path);
    wait_for_vocab_events_since(&mut app, &ctx, before_remove, 1);
    assert!(!alpha_path.exists());
    assert_eq!(
        app.tikz
            .vocab
            .cwl_files()
            .iter()
            .map(|entry| entry.name.as_str())
            .collect::<Vec<_>>(),
        ["keep.cwl"]
    );
    assert!(app
        .tikz
        .vocab
        .extra()
        .commands
        .iter()
        .all(|item| item.match_text != r"\alphaDelayedCmd"));
    assert!(app
        .tikz
        .vocab
        .extra()
        .commands
        .iter()
        .any(|item| item.match_text == r"\keepCmd"));

    // Release the delayed read snapshot (which saw alpha.cwl before removal) and deliver it.
    let before_delayed = app.tikz.vocab.vocab_events_applied;
    release_tx.send(()).expect("release delayed read");
    wait_for_vocab_events_since(&mut app, &ctx, before_delayed, 1);
    assert_eq!(
        app.tikz
            .vocab
            .cwl_files()
            .iter()
            .map(|entry| entry.name.as_str())
            .collect::<Vec<_>>(),
        ["keep.cwl"]
    );
    assert!(app
        .tikz
        .vocab
        .extra()
        .commands
        .iter()
        .all(|item| item.match_text != r"\alphaDelayedCmd"));

    // Failed import (missing source) reports an error and leaves existing CWL entries intact.
    let before_failed_import = app.tikz.vocab.vocab_events_applied;
    let missing = source_dir.path().join("missing.cwl");
    app.handle_tikz_cwl_paths(vec![missing]);
    wait_for_vocab_events_since(&mut app, &ctx, before_failed_import, 1);
    assert!(app.tikz.cwl_error.is_some());
    assert!(app
        .tikz
        .vocab
        .extra()
        .commands
        .iter()
        .any(|item| item.match_text == r"\keepCmd"));

    // Failed removal (outside managed dir) reports an error without deleting outside file.
    let before_failed_remove = app.tikz.vocab.vocab_events_applied;
    let outside = source_dir.path().join("outside.cwl");
    fs::write(&outside, "\\outsideCmd\n").expect("write outside");
    app.remove_tikz_cwl_file(&outside);
    wait_for_vocab_events_since(&mut app, &ctx, before_failed_remove, 1);
    assert!(app.tikz.cwl_error.is_some());
    assert!(outside.is_file());

    // Subsequent valid atomic import clears the error and immediately updates list & suggestions.
    let before_valid_import = app.tikz.vocab.vocab_events_applied;
    let added = source_dir.path().join("fresh.cwl");
    fs::write(&added, "\\freshCwlCmd{arg}\n").expect("write fresh");
    app.tx
        .send(Event::TikzCwlPaths(vec![added]))
        .expect("send valid cwl");
    app.process_events(&ctx);
    wait_for_vocab_events_since(&mut app, &ctx, before_valid_import, 1);
    assert!(app.tikz.cwl_error.is_none());
    assert_eq!(
        app.tikz
            .vocab
            .cwl_files()
            .iter()
            .map(|entry| entry.name.as_str())
            .collect::<Vec<_>>(),
        ["fresh.cwl", "keep.cwl"]
    );
    assert!(app
        .tikz
        .vocab
        .extra()
        .commands
        .iter()
        .any(|item| item.match_text == r"\freshCwlCmd"));
}

#[test]
fn probe_coalescing_late_updates_lru_eviction_and_timeouts_with_controlled_resolver() {
    let temp = tempfile::tempdir().expect("tempdir");
    let mut paths = HashMap::new();
    for (name, cmd) in [
        ("pkgone", r"\pkgOneCmd"),
        ("pkgtwo", r"\pkgTwoCmd"),
        ("pkgthree", r"\pkgThreeCmd"),
        ("pkgfour", r"\pkgFourCmd"),
    ] {
        let sty = temp.path().join(format!("{name}.sty"));
        fs::write(&sty, format!("\\newcommand{{{cmd}}}{{x}}\n")).expect("write sty");
        paths.insert(format!("{name}.sty"), sty);
    }

    let (started_tx, started_rx) = mpsc::channel();
    let (release_tx, release_rx) = mpsc::channel();
    let release_rx = Arc::new(Mutex::new(release_rx));
    let calls: Arc<Mutex<Vec<Vec<String>>>> = Arc::new(Mutex::new(Vec::new()));
    let force_timeout = Arc::new(Mutex::new(false));
    let force_missing = Arc::new(Mutex::new(false));

    let calls_ref = Arc::clone(&calls);
    let timeout_ref = Arc::clone(&force_timeout);
    let missing_ref = Arc::clone(&force_missing);
    let paths_ref = paths.clone();

    let ctx = setup_tikz_zone_ctx(false);
    let mut app = new_app();
    app.activate_tikz_tab();
    app.tikz.vocab.set_max_inactive_probes(2);
    app.tikz
        .vocab
        .set_probe_resolver(Arc::new(move |filenames| {
            calls_ref.lock().unwrap().push(filenames.to_vec());
            if *missing_ref.lock().unwrap() {
                return KpsewhichOutcome::MissingTool;
            }
            if *timeout_ref.lock().unwrap() {
                return KpsewhichOutcome::TimedOut;
            }
            if filenames == ["pkgone.sty"] {
                let _ = started_tx.send(());
                let _ = release_rx.lock().unwrap().recv();
            }
            let mut resolved = HashMap::new();
            for name in filenames {
                if let Some(path) = paths_ref.get(name) {
                    resolved.insert(name.clone(), path.clone());
                }
            }
            KpsewhichOutcome::Resolved(resolved)
        }));

    // 1. Start batch 1 for pkgone and hold it; rapid dep changes coalesce to latest (pkgfour).
    app.tikz.source.template = r"\usepackage{pkgone}".into();
    stable_frame(&mut app, &ctx);
    started_rx
        .recv_timeout(Duration::from_secs(5))
        .expect("batch 1 started");
    assert_eq!(app.tikz.vocab.probe_dispatch_count, 1);

    for pkg in ["pkgtwo", "pkgthree", "pkgfour"] {
        app.tikz.source.template = format!(r"\usepackage{{{pkg}}}");
        stable_frame(&mut app, &ctx);
    }
    assert_eq!(app.tikz.vocab.probe_dispatch_count, 1);

    let before_batch1 = app.tikz.vocab.vocab_events_applied;
    release_tx.send(()).expect("release batch 1");
    wait_for_vocab_events_since(&mut app, &ctx, before_batch1, 1);
    // Late pkgone result must not surface while active deps are pkgfour; follow-up probes pkgfour only.
    assert!(app
        .tikz
        .vocab
        .extra()
        .commands
        .iter()
        .all(|item| item.match_text != r"\pkgOneCmd"));
    assert_eq!(app.tikz.vocab.probe_dispatch_count, 2);

    wait_for_vocab_events_since(&mut app, &ctx, before_batch1, 2);
    assert!(app
        .tikz
        .vocab
        .extra()
        .commands
        .iter()
        .any(|item| item.match_text == r"\pkgFourCmd"));
    {
        let recorded = calls.lock().unwrap();
        assert_eq!(recorded.len(), 2);
        assert_eq!(recorded[0], ["pkgone.sty"]);
        assert_eq!(recorded[1], ["pkgfour.sty"]);
    }

    // 2. LRU eviction of inactive probes (limit = 2).
    // Cached currently: pkgone (inactive, use=1), pkgfour (active, use=2).
    let before_pkgtwo = app.tikz.vocab.vocab_events_applied;
    app.tikz.source.template = r"\usepackage{pkgtwo}".into();
    stable_frame(&mut app, &ctx);
    wait_for_vocab_events_since(&mut app, &ctx, before_pkgtwo, 1);
    // Touch pkgone so pkgtwo/pkgfour are older than pkgone, then switch to pkgthree.
    release_tx.send(()).expect("unblock any pkgone if needed");
    app.tikz.source.template = r"\usepackage{pkgone}".into();
    stable_frame(&mut app, &ctx);
    // pkgone was already cached -> zero new dispatches.
    assert_eq!(app.tikz.vocab.probe_dispatch_count, 3);
    let before_pkgthree = app.tikz.vocab.vocab_events_applied;
    app.tikz.source.template = r"\usepackage{pkgthree}".into();
    stable_frame(&mut app, &ctx);
    wait_for_vocab_events_since(&mut app, &ctx, before_pkgthree, 1);
    assert_eq!(app.tikz.vocab.cached_probe_count(), 3);
    assert!(app
        .tikz
        .vocab
        .has_cached_probe(&ProbeTarget::Package("pkgone".into())));
    assert!(app
        .tikz
        .vocab
        .has_cached_probe(&ProbeTarget::Package("pkgtwo".into())));
    assert!(app
        .tikz
        .vocab
        .has_cached_probe(&ProbeTarget::Package("pkgthree".into())));
    assert!(!app
        .tikz
        .vocab
        .has_cached_probe(&ProbeTarget::Package("pkgfour".into())));

    // 3. Timeout does not poison cache or disable future probes.
    *force_timeout.lock().unwrap() = true;
    let before_timeout = app.tikz.vocab.vocab_events_applied;
    app.tikz.source.template = r"\usepackage{pkgtimeout}".into();
    stable_frame(&mut app, &ctx);
    wait_for_vocab_events_since(&mut app, &ctx, before_timeout, 1);
    assert!(!app
        .tikz
        .vocab
        .has_cached_probe(&ProbeTarget::Package("pkgtimeout".into())));

    *force_timeout.lock().unwrap() = false;
    let before_pkgfour = app.tikz.vocab.vocab_events_applied;
    app.tikz.source.template = r"\usepackage{pkgfour}".into();
    stable_frame(&mut app, &ctx);
    wait_for_vocab_events_since(&mut app, &ctx, before_pkgfour, 1);
    assert!(app
        .tikz
        .vocab
        .extra()
        .commands
        .iter()
        .any(|item| item.match_text == r"\pkgFourCmd"));

    // 4. MissingTool disables subsequent probes gracefully.
    *force_missing.lock().unwrap() = true;
    let before_missing = app.tikz.vocab.vocab_events_applied;
    app.tikz.source.template = r"\usepackage{pkgmissing}".into();
    stable_frame(&mut app, &ctx);
    wait_for_vocab_events_since(&mut app, &ctx, before_missing, 1);
    let dispatches_after_missing = app.tikz.vocab.probe_dispatch_count;
    app.tikz.source.template = r"\usepackage{pkganother}".into();
    stable_frame(&mut app, &ctx);
    assert_eq!(
        app.tikz.vocab.probe_dispatch_count,
        dispatches_after_missing
    );
}

fn wait_for_vocab_events_since(
    app: &mut crate::app::App,
    ctx: &egui::Context,
    before: usize,
    expected_delta: usize,
) {
    let target = before + expected_delta;
    let deadline = Instant::now() + Duration::from_secs(5);
    while app.tikz.vocab.vocab_events_applied < target {
        app.process_events(ctx);
        if app.tikz.vocab.vocab_events_applied >= target {
            break;
        }
        let remaining = deadline
            .checked_duration_since(Instant::now())
            .expect("timed out waiting for background TikZ vocabulary event");
        if let Ok(event) = app
            .rx
            .recv_timeout(remaining.min(Duration::from_millis(50)))
        {
            app.tx.send(event).expect("requeue event");
            app.process_events(ctx);
        }
    }
}

#[test]
fn physics_packages_keep_literal_commands_and_local_signatures() {
    let mut vocab = TikzVocab::default();
    for (index, (packages, code, name, expected)) in [
        ("siunitx", r"\qt", r"\qty", r"\qty{}{}"),
        ("siunitx", r"\SI", r"\SI", r"\SI{}{}"),
        ("siunitx", r"\si", r"\si", r"\si{}"),
        ("siunitx", r"\unit", r"\unit", r"\unit{}"),
        ("siunitx", r"\qtylist", r"\qtylist", r"\qtylist{}{}"),
        ("siunitx", r"\numrange", r"\numrange", r"\numrange{}{}"),
        ("siunitx", r"\qtyrange", r"\qtyrange", r"\qtyrange{}{}{}"),
        ("siunitx", r"\siset", r"\sisetup", r"\sisetup{}"),
        ("siunitx", r"\qty{5}{\perc", r"\percent", r"\percent"),
        ("siunitx", r"\unit{\bar", r"\bar", r"\bar"),
        ("siunitx", r"\bar", r"\bar", r"\bar{}"),
        ("siunitx", r"\node {$\qty{5}{\ki", r"\kilo", r"\kilo"),
        ("physics", r"\va", r"\va", r"\va{}"),
        ("physics", r"\vu", r"\vu", r"\vu{}"),
        ("physics", r"\va*", r"\va*", r"\va*{}"),
        ("physics", r"\vu*", r"\vu*", r"\vu*{}"),
        ("physics", r"\dv*{5}{m}", r"\dv*", r"\dv*"),
        ("physics", r"\dv*", r"\dv*", r"\dv*{}{}"),
        ("physics", r"\pdv*", r"\pdv*", r"\pdv*{}{}"),
        ("physics", r"\dv", r"\dv", r"\dv{}{}"),
        ("physics", r"\div", r"\div", r"\div"),
        ("physics", r"\diver", r"\divergence", r"\divergence"),
        ("physics", r"\qt", r"\qty", r"\qty"),
        ("physics", r"\quan", r"\quantity", r"\quantity()"),
        ("physics", r"\quan(x)", r"\quantity", r"\quantity"),
        ("physics,siunitx", r"\qt", r"\qty", r"\qty"),
        ("siunitx,physics", r"\SI", r"\SI", r"\SI{}{}"),
        ("physics", r"\brak", r"\braket", r"\braket{}{}"),
        ("braket", r"\brak", r"\braket", r"\braket{}"),
        ("braket", r"\Brak", r"\Braket", r"\Braket{}"),
        ("braket,physics", r"\brak", r"\braket", r"\braket"),
        ("bm", r"\bm", r"\bm", r"\bm{}"),
        ("mhchem", r"\ce", r"\ce", r"\ce{}"),
        (
            "siunitx",
            r"\newcommand{\qty}[3]{#1#2#3}\qt",
            r"\qty",
            r"\qty{}{}{}",
        ),
        ("siunitx", r"\qt{5}{m}", r"\qty", r"\qty"),
    ]
    .into_iter()
    .enumerate()
    {
        vocab.sync(
            &format!(r"\usepackage{{{packages}}}"),
            code,
            index as u64 + 1,
        );
        let cursor = code
            .find("{5}{m}")
            .or_else(|| code.find("(x)"))
            .unwrap_or(code.len());
        let context = resolve_scanned_completion_with_extra(
            code,
            &scanner::scan(code),
            cursor,
            vocab.extra(),
        )
        .unwrap();
        let entries: Vec<_> = context
            .candidates
            .iter()
            .filter(|item| item.match_text == name)
            .collect();
        assert_eq!(entries.len(), 1, "{packages} {code}");
        let edit = build_completion_edit(code, &context, entries[0]);
        assert_eq!(edit.replacement, expected, "{packages} {code}");
        assert_eq!(edit.replace_byte_range.end, cursor);
    }
    vocab.sync("", r"\qt", 100);
    assert!(!vocab
        .extra()
        .commands
        .iter()
        .any(|item| matches!(item.match_text.as_ref(), r"\qty" | r"\kilo" | r"\dv")));
}

#[test]
fn physics_completion_only_edits_code_and_can_be_undone() {
    let ctx = setup_tikz_zone_ctx(false);
    let mut app = new_app();
    app.activate_tikz_tab();
    app.tikz.source.template = r"\documentclass{article}
\usepackage{tikz,siunitx}
\begin{document}
{{TIKZ_CODE}}
\end{document}"
        .into();
    let template = app.tikz.source.template.clone();
    app.tikz.source.code.clear();
    stable_frame(&mut app, &ctx);
    let id = app.tikz_code_input_id().unwrap();
    ctx.memory_mut(|memory| memory.request_focus(id));
    run_tikz_frame(&mut app, &ctx, vec![EguiEvent::Text(r"\qt".into())]);
    press_tikz_key(&mut app, &ctx, Key::Enter, Modifiers::NONE);
    assert_eq!(app.tikz.source.code, r"\qty{}{}");
    assert_eq!(app.tikz.source.template, template);
    assert!(app.tikz.job.is_none());
    press_tikz_key(&mut app, &ctx, Key::Z, Modifiers::COMMAND);
    assert_eq!(app.tikz.source.code, r"\qt");
}

#[test]
fn local_command_frames_override_cwl_until_removed() {
    let mut vocab = TikzVocab {
        cwl_symbols: parse_cwl(r"\qty{first}{second}{third}"),
        ..Default::default()
    };
    for (revision, template, code, expected) in [
        (
            1,
            r"\usepackage{siunitx}\newcommand{\qty}[2]{#1#2}",
            r"\renewcommand{\qty}[1]{#1}\qt",
            r"\qty{}",
        ),
        (
            2,
            r"\usepackage{siunitx}\newcommand{\qty}[2]{#1#2}",
            r"\qt",
            r"\qty{}{}",
        ),
        (3, r"\usepackage{siunitx}", r"\qt", r"\qty{}{}{}"),
    ] {
        vocab.sync(template, code, revision);
        let context = resolve_scanned_completion_with_extra(
            code,
            &scanner::scan(code),
            code.len(),
            vocab.extra(),
        )
        .unwrap();
        let matches: Vec<_> = context
            .candidates
            .iter()
            .filter(|item| item.match_text == r"\qty")
            .collect();
        assert_eq!(matches.len(), 1);
        assert_eq!(
            build_completion_edit(code, &context, matches[0]).replacement,
            expected
        );
    }
}

#[test]
fn built_in_template_resolves_measurement_and_physics_signatures() {
    let mut vocab = TikzVocab::default();
    for (index, (source, name, replacement)) in [
        (r"\qt", r"\qty", r"\qty{}{}"),
        (r"\un", r"\unit", r"\unit{}"),
        (r"\SI", r"\SI", r"\SI{}{}"),
        (r"\quan", r"\quantity", r"\quantity()"),
        (r"\dv", r"\dv", r"\dv{}{}"),
        (r"\bm", r"\bm", r"\bm{}"),
        (r"\ce", r"\ce", r"\ce{}"),
        (r"\Brak", r"\Braket", r"\Braket{}"),
        (r"\newcommand{\qty}[1]{#1}\qt", r"\qty", r"\qty{}"),
    ]
    .into_iter()
    .enumerate()
    {
        vocab.sync(
            eqntide::tikz::DEFAULT_TIKZ_TEMPLATE,
            source,
            index as u64 + 1,
        );
        let context = resolve_scanned_completion_with_extra(
            source,
            &scanner::scan(source),
            source.len(),
            vocab.extra(),
        )
        .unwrap();
        let matches: Vec<_> = context
            .candidates
            .iter()
            .filter(|entry| entry.match_text == name)
            .collect();
        assert_eq!(matches.len(), 1, "{name}");
        assert_eq!(
            build_completion_edit(source, &context, matches[0]).replacement,
            replacement,
            "{source}"
        );
    }
}
