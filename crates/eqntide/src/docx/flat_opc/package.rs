//! Package conversion stages.

use super::*;

/// Package a single equation (`MathNode`) into a complete Flat OPC (`pkg:package`) XML string.
///
/// * `math`: The MathML intermediate tree representation of the equation.
/// * `mode`: Packaging mode ([`FlatOpcMode::ModernOmml`] or [`FlatOpcMode::ModernMathtypeOleEmf`]).
/// * `font_pt`: Point size used for rendering vector EMF dimensions (e.g. `12.0`).
pub fn mathml_to_flat_opc(math: &MathNode, mode: FlatOpcMode, font_pt: f32) -> Result<String> {
    mathml_to_flat_opc_with_notation(math, mode, font_pt, crate::SymbolNotation::Textbook)
}

/// Package a single equation (`MathNode`) into Flat OPC XML, applying `symbol_notation`
/// to the backsim font and rendered EMF preview of [`FlatOpcMode::ModernMathtypeOleEmf`].
///
/// Embedded OMML and MTEF binary payloads always preserve canonical standard characters.
pub fn mathml_to_flat_opc_with_notation(
    math: &MathNode,
    mode: FlatOpcMode,
    font_pt: f32,
    symbol_notation: crate::SymbolNotation,
) -> Result<String> {
    mathml_to_flat_opc_with_source(math, mode, font_pt, symbol_notation, None)
        .map(|output| output.xml)
}

/// Package a single equation (`MathNode`) into Flat OPC XML, embedding `committed_source`
/// as an MTEF `TeX Input Language` comment when verified and supported in `ModernMathtypeOleEmf` mode.
pub fn mathml_to_flat_opc_with_source(
    math: &MathNode,
    mode: FlatOpcMode,
    font_pt: f32,
    symbol_notation: crate::SymbolNotation,
    committed_source: Option<&str>,
) -> Result<FlatOpcPackageOutput> {
    let verified_source = match mode {
        FlatOpcMode::ModernOmml => None,
        FlatOpcMode::ModernMathtypeOleEmf => crate::mtef::select_tex_source(committed_source, math),
    };
    mathml_to_flat_opc_with_metrics_and_source(
        math,
        mode,
        font_pt,
        symbol_notation,
        verified_source.as_deref(),
    )
}

/// Package a single equation (`MathNode`) into Flat OPC XML, optionally embedding a verified
/// `TeX Input Language` source comment into the single MTEF stream shared by OLE and EMF.
pub(crate) fn mathml_to_flat_opc_with_metrics_and_source(
    math: &MathNode,
    mode: FlatOpcMode,
    font_pt: f32,
    symbol_notation: crate::SymbolNotation,
    source: Option<&str>,
) -> Result<FlatOpcPackageOutput> {
    let mut pkg =
        Element::new(Some(NS_PKG), Some("pkg"), "package").with_nsdecl(Some("pkg"), NS_PKG);

    // 1. /_rels/.rels
    pkg.push(make_xml_part(
        "/_rels/.rels",
        CT_RELATIONSHIPS,
        build_root_rels(),
    ));

    let mut emf = None;
    let mut width_pt = None;
    let mut height_pt = None;
    let mut depth_pt = None;

    // 2. /word/_rels/document.xml.rels & 3. /word/document.xml + binary parts
    match mode {
        FlatOpcMode::ModernOmml => {
            build_omml_package_parts(&mut pkg, math)?;
        }
        FlatOpcMode::ModernMathtypeOleEmf => {
            let names = make_mathtype_part_names();

            // Local relationship IDs inside Flat OPC snippet (Word/WPS remaps them into document.xml.rels)
            let ole_rid = format!("rIdOle{}", names.uid);
            let img_rid = format!("rIdImage{}", names.uid);

            let bin_part_name = format!("/word/{}", names.ole_target);
            let img_part_name = format!("/word/{}", names.image_target);

            pkg.push(make_xml_part(
                "/word/_rels/document.xml.rels",
                CT_RELATIONSHIPS,
                build_document_rels(
                    mode,
                    &ole_rid,
                    &img_rid,
                    &names.ole_target,
                    &names.image_target,
                ),
            ));

            let mtef_bytes = mathml_to_mtef_bytes(math)?;
            if mtef_bytes.is_empty() {
                return Err(Error::InvalidMtef("empty MTEF stream generated".into()));
            }
            // One MTEF stream feeds both the OLE object and the EMF preview.
            // Template record tags (3/5) overlap MTEF version bytes, so the renderer
            // always receives the complete stream and never guesses from raw records.
            let complete_mtef =
                crate::mtef::build_mtef_with_source(&mtef_bytes, symbol_notation, source);
            let ole_bin = make_ole(&crate::mtef::wrap_equation_native(&complete_mtef))?;
            let display_math = crate::apply_symbol_notation(math, symbol_notation);
            let emf_pic = render_emf_with_mtef(&display_math, font_pt, Some(&complete_mtef))?;
            width_pt = Some(emf_pic.width_pt);
            height_pt = Some(emf_pic.height_pt);
            depth_pt = Some(emf_pic.depth_pt);

            let obj_run = make_object_run(
                &ole_rid,
                &img_rid,
                &names.shape_id,
                &names.object_id,
                emf_pic.width_pt,
                emf_pic.height_pt,
                emf_pic.depth_pt,
            );
            let doc_el = build_document_xml(mode, obj_run);
            pkg.push(make_xml_part("/word/document.xml", CT_DOCUMENT, doc_el));

            pkg.push(make_binary_part(&bin_part_name, CT_OLEOBJECT, &ole_bin));
            pkg.push(make_binary_part(&img_part_name, CT_EMF, &emf_pic.emf));
            emf = Some(emf_pic.emf);
        }
    }

    Ok(FlatOpcPackageOutput {
        xml: serialize_flat_opc_package(&pkg),
        emf,
        width_pt,
        height_pt,
        depth_pt,
    })
}
