use super::super::*;
use super::helpers::{
    app, canvas_key, canvas_key_with_modifiers, parsed, source_request, type_canvas,
};
use crate::settings::DocumentTarget;

fn start_test_bridge() -> (eqntide_bridge::ServerHandle, String, String) {
    let server = eqntide_bridge::start_bridge_server(eqntide_bridge::BridgeServerConfig {
        window_callback: Some(std::sync::Arc::new(|_| {})),
        ..eqntide_bridge::BridgeServerConfig::new("127.0.0.1:0")
    })
    .expect("start isolated bridge");
    let base_url = format!("http://{}", server.addr());
    let token = server.auth_token().to_owned();
    (server, base_url, token)
}

fn save_via_bridge(
    base_url: &str,
    token: &str,
    editor_app: &App,
) -> (String, Vec<u8>, Vec<u8>, Option<String>) {
    let open = crate::runtime::post_with_base(
        base_url,
        "/session/open",
        &serde_json::json!({
            "data": "",
            "format": "latex",
            "target_mode": "mathtype",
            "font_pt": editor_app.font_pt(),
            "operation": "insert"
        }),
        token,
    )
    .unwrap();
    let session_id = open["session_id"].as_str().unwrap();
    crate::runtime::post_with_base(
        base_url,
        &format!("/session/{session_id}/update"),
        &serde_json::json!({
            "mathml": editor_app.document.editor.math().to_xml(),
            "latex": editor_app.document.editor.committed_source(),
            "target_mode": "mathtype",
            "font_pt": editor_app.font_pt(),
            "symbol_notation": editor_app.persisted.symbol_notation,
        }),
        token,
    )
    .unwrap();
    let wait = crate::runtime::get_with_base(
        base_url,
        &format!("/session/{session_id}/wait?timeout=1"),
        token,
    )
    .unwrap();
    let flat_opc = wait["flat_opc"].as_str().unwrap().to_owned();
    let emf_path = wait["emf_path"].as_str().unwrap();
    let emf_bytes = std::fs::read(emf_path).unwrap();
    let _ = std::fs::remove_file(emf_path);
    let ole_bytes = extract_ole_from_flat_opc(&flat_opc);
    let wait_latex = wait["latex"].as_str().map(str::to_owned);
    (flat_opc, ole_bytes, emf_bytes, wait_latex)
}

fn extract_ole_from_flat_opc(flat_opc: &str) -> Vec<u8> {
    const NS_PKG: &str = "http://schemas.microsoft.com/office/2006/xmlPackage";
    let root = eqntide::xml::parse(flat_opc.as_bytes()).unwrap();
    let part = root
        .iter()
        .into_iter()
        .find(|el| {
            el.local == "part"
                && el.attr(Some(NS_PKG), "contentType")
                    == Some("application/vnd.openxmlformats-officedocument.oleObject")
        })
        .expect("Flat OPC OLE part");
    let data = part
        .iter()
        .into_iter()
        .find(|el| el.local == "binaryData")
        .expect("OLE binaryData");
    eqntide::base64_decode(&data.text().split_whitespace().collect::<String>()).unwrap()
}

#[test]
fn task_4_1_desktop_bridge_integration_matrix() {
    let (_server, base_url, token) = start_test_bridge();

    // 1. Insert Equation (typed source with explicit scopes -> separate Source / Body / Preview checks).
    for source in [
        r"\mathit{ABC}",
        r"\mathrm{kg/m}",
        r"\mathbf{(c.g.c)}",
        r"\mathbf{x^2-2x+1=0}",
        r"\mathbf{a}\mathbf{b}",
        r"\mathbf{a+b}",
        r"\mathbf{a}+\mathbf{b}",
        r"\mathbf{a\mathit{b}c}",
        r"\triangle ABC \backsim \triangle DEF\text{ (c.g.c)}",
    ] {
        let mut insert_app = app();
        insert_app.persisted.target = DocumentTarget::Mathtype;
        let (generation, _) = source_request(&mut insert_app, source, Instant::now());
        parsed(
            &mut insert_app,
            generation,
            App::parse_desktop_latex(source),
        );
        assert_eq!(insert_app.document.editor.committed_source(), Some(source));

        let (flat_opc, ole_bytes, emf_bytes, wait_latex) =
            save_via_bridge(&base_url, &token, &insert_app);
        assert_eq!(wait_latex.as_deref(), Some(source), "{source}");

        let ole_mtef = eqntide::extract_mtef_from_ole(&ole_bytes).unwrap();
        let emf_mtef = eqntide::extract_mtef_from_emf(&emf_bytes).unwrap();
        assert_eq!(ole_mtef, emf_mtef, "{source}");

        let ole_decoded = eqntide::try_ole_to_decoded(&ole_bytes).unwrap().unwrap();
        let emf_decoded = eqntide::try_mtef_to_decoded(&emf_mtef).unwrap().unwrap();
        assert_eq!(ole_decoded.verified_source.as_deref(), Some(source));
        assert_eq!(emf_decoded.verified_source.as_deref(), Some(source));
        assert_eq!(ole_decoded.math, emf_decoded.math);
        assert!(eqntide::latex::is_verified_latex(source, &ole_decoded.math));

        // Toggle LaTeX & Edit Equation reopen preserve the explicit source verbatim.
        let toggled = eqntide::service::convert_snippet(&eqntide::service::ConvertSnippetRequest {
            data: flat_opc.as_str().into(),
            from: "flat_opc_mathtype".into(),
            to: "latex".into(),
            font_pt: 12.0,
            symbol_notation: eqntide::SymbolNotation::Textbook,
        })
        .unwrap();
        assert_eq!(toggled.result, source, "toggle {source}");

        let reopen = crate::runtime::post_with_base(
            &base_url,
            "/session/open",
            &serde_json::json!({
                "data": flat_opc,
                "format": "flat_opc_mathtype",
                "target_mode": "mathtype",
                "font_pt": 12.0,
                "operation": "edit"
            }),
            &token,
        )
        .unwrap();
        let mut edit_app = app();
        assert!(edit_app.load_math(
            reopen["mathml"].as_str().unwrap_or(""),
            reopen["latex"].as_str(),
            Some(12.0),
        ));
        assert_eq!(edit_app.document.editor.committed_source(), Some(source));
        assert_eq!(edit_app.source.latex, source);
    }

    // 2. Insert Equation from canvas + palette only (`\frac{1}{2}`).
    let mut canvas_app = app();
    canvas_app.persisted.target = DocumentTarget::Mathtype;
    canvas_app.insert_template(r"\frac{#?}{#?}");
    type_canvas(&mut canvas_app, "1");
    canvas_key_with_modifiers(
        &mut canvas_app,
        egui::Key::ArrowRight,
        egui::Modifiers::CTRL,
    );
    type_canvas(&mut canvas_app, "2");
    let (_, canvas_ole, canvas_emf, _) = save_via_bridge(&base_url, &token, &canvas_app);
    assert_eq!(
        eqntide::extract_mtef_from_ole(&canvas_ole).unwrap(),
        eqntide::extract_mtef_from_emf(&canvas_emf).unwrap()
    );
    assert_eq!(
        eqntide::try_ole_to_decoded(&canvas_ole)
            .unwrap()
            .unwrap()
            .verified_source
            .as_deref(),
        Some(r"\frac{1}{2}")
    );

    // 3. Insert Equation with Vietnamese text: safe comment omission (`None`), exact body + preview MTEF.
    for vi_source in [r"x\text{ (điều kiện 1)}", r"x\text{ Bước 1}"] {
        let mut vi_app = app();
        vi_app.persisted.target = DocumentTarget::Mathtype;
        let (generation, _) = source_request(&mut vi_app, vi_source, Instant::now());
        parsed(&mut vi_app, generation, App::parse_desktop_latex(vi_source));
        assert_eq!(vi_app.document.editor.committed_source(), Some(vi_source));

        let (flat_opc, ole_bytes, emf_bytes, _) = save_via_bridge(&base_url, &token, &vi_app);
        let ole_mtef = eqntide::extract_mtef_from_ole(&ole_bytes).unwrap();
        let emf_mtef = eqntide::extract_mtef_from_emf(&emf_bytes).unwrap();
        assert_eq!(ole_mtef, emf_mtef, "{vi_source}");

        let ole_decoded = eqntide::try_ole_to_decoded(&ole_bytes).unwrap().unwrap();
        let emf_decoded = eqntide::try_mtef_to_decoded(&emf_mtef).unwrap().unwrap();
        assert_eq!(ole_decoded.verified_source, None, "{vi_source}");
        assert_eq!(emf_decoded.verified_source, None, "{vi_source}");
        assert_eq!(ole_decoded.math, emf_decoded.math, "{vi_source}");
        assert_eq!(
            ole_decoded.math.to_latex(),
            App::parse_desktop_latex(vi_source).unwrap().to_latex(),
            "{vi_source}"
        );

        let toggled = eqntide::service::convert_snippet(&eqntide::service::ConvertSnippetRequest {
            data: flat_opc.as_str().into(),
            from: "flat_opc_mathtype".into(),
            to: "latex".into(),
            font_pt: 12.0,
            symbol_notation: eqntide::SymbolNotation::Textbook,
        })
        .unwrap();
        assert_eq!(toggled.result, ole_decoded.math.to_latex());
    }

    // 4. Edit Equation with partial canvas edit, undo, and invalid draft exclusion.
    let mut edit_app = app();
    edit_app.persisted.target = DocumentTarget::Mathtype;
    let base_source = r"\mathbf{x^2-2x+1=0}+\mathit{ABC}";
    let (generation, _) = source_request(&mut edit_app, base_source, Instant::now());
    parsed(
        &mut edit_app,
        generation,
        App::parse_desktop_latex(base_source),
    );
    let (bad_gen, bad_source) = source_request(&mut edit_app, r"\left(", Instant::now());
    parsed(
        &mut edit_app,
        bad_gen,
        App::parse_desktop_latex(&bad_source),
    );
    assert!(edit_app.source.draft_dirty);
    assert_eq!(
        edit_app.document.editor.committed_source(),
        Some(base_source)
    );
    edit_app.office.session = Some("guard-check".into());
    edit_app.finish_session(true);
    assert!(!edit_app.office.busy);

    canvas_key(&mut edit_app, egui::Key::End);
    type_canvas(&mut edit_app, "+3");
    assert!(!edit_app.source.draft_dirty);
    assert_eq!(
        edit_app.document.editor.committed_source(),
        Some(r"\mathbf{x^2-2x+1=0}+\mathit{ABC}+3")
    );
    let (_, edited_ole, edited_emf, _) = save_via_bridge(&base_url, &token, &edit_app);
    assert_eq!(
        eqntide::extract_mtef_from_ole(&edited_ole).unwrap(),
        eqntide::extract_mtef_from_emf(&edited_emf).unwrap()
    );
    assert_eq!(
        eqntide::try_ole_to_decoded(&edited_ole)
            .unwrap()
            .unwrap()
            .verified_source
            .as_deref(),
        Some(r"\mathbf{x^2-2x+1=0}+\mathit{ABC}+3")
    );

    edit_app.document.editor.undo();
    edit_app.document.editor.undo();
    edit_app.mark_canvas_changed();
    assert_eq!(edit_app.source.latex, base_source);
    edit_app.document.editor.redo();
    edit_app.document.editor.redo();
    edit_app.mark_canvas_changed();
    assert_eq!(edit_app.source.latex, r"\mathbf{x^2-2x+1=0}+\mathit{ABC}+3");
}
