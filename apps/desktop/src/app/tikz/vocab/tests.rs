use super::{
    cwl::{default_cwl_dir, import_cwl_files_into, parse_cwl, remove_cwl_file_in},
    extract::{extract_dependencies, extract_symbols, ExtractMode},
    tex_probe::{
        probe_targets_with, scan_tex_file, KpsewhichOutcome, ProbeTarget, TikzVocabUpdate,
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
use eframe::egui::{Event as EguiEvent, Key, Modifiers};
use std::collections::HashMap;
use std::fs;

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
    assert!(!update.kpsewhich_unavailable);
    assert_eq!(update.entries.len(), 1);

    let entry = &update.entries[0].1;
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

    vocab.apply_probe_update(update);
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
    assert!(update.kpsewhich_unavailable);
    vocab.apply_probe_update(update);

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
        .send(Event::TikzVocabLoaded(Box::new(TikzVocabUpdate {
            kpsewhich_unavailable: false,
            entries: vec![(ProbeTarget::Package("mylivepkg".into()), probed_entry)],
        })))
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
    stable_frame(&mut app, &ctx);

    app.tx
        .send(Event::TikzCwlPaths(vec![cwl_path]))
        .expect("send cwl event");
    app.process_events(&ctx);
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
    let _ = stable_frame(&mut app, &ctx);
    let code_id = app.tikz.code_editor_id.expect("code editor id");

    // Opening CWL manager when empty shows header Add/Save in TikzHeader and omits empty TikzCode.
    app.open_tikz_cwl_manager(&ctx);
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
    app.handle_tikz_cwl_paths(vec![beta.clone(), alpha.clone()]);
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
    ctx.memory_mut(|mem| mem.request_focus(list_controls[0]));
    press_tikz_key(&mut app, &ctx, Key::Enter, Modifiers::NONE);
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
