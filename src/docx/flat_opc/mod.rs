//! Single-equation and batch Flat OPC (`pkg:package`) packager and parser.
//!
//! Provides conversion between [`MathNode`] (MathML) and Word Flat OPC XML
//! (`<pkg:package>`) as used by Word Add-ins (`Office.CoercionType.Ooxml`,
//! `getSelection().getOoxml()`) and WPS Office.
//!
//! ```text
//! Single equation:
//!   MathNode ──► mathml_to_flat_opc(_with_metrics) ──► <pkg:package> (OMML or OLE+EMF)
//!   <pkg:package> / snippet ──► flat_opc_to_mathml ──► MathNode
//!
//! Bulk document extraction (`batch_extract`):
//!   <pkg:package> ──► streaming part filter (skips styles/theme/docProps)
//!                 ──► document-order OMath / InlineShape collection
//!                 ──► Rayon parallel decode ──► FlatOpcBatchExtractOutcome
//! ```
//!
//! # Modes
//!
//! * [`FlatOpcMode::ModernOmml`]: Packages the equation as native Word OMML
//!   (`<m:oMath>`) inside `/word/document.xml`.
//! * [`FlatOpcMode::ModernMathtypeOleEmf`]: Packages the equation as a modern
//!   MathType 7 OLE object (`Equation.DSMT4`) with embedded MTEF 5.0 binary
//!   in `/word/embeddings/oleObject1.bin` and a vector EMF preview carrying
//!   an `EMR_COMMENT` MTEF payload in `/word/media/equation1.emf`.

mod batch_extract;

use std::collections::HashMap;

use crate::error::{Error, Result};
use crate::mathml::MathNode;
use crate::mtef::decode::{mtef_to_mathml, ole_to_mathml};
use crate::mtef::encode::mathml_to_mtef_bytes;
use crate::mtef::make_equation_native;
use crate::ole::{extract_mtef_from_emf, extract_mtef_from_wmf, make_ole};
use crate::omml::decode::{omml_to_mathml, NS_M};
use crate::omml::encode::{apply_math_font, mathml_to_omml};
use crate::render::emf::render_emf_with_mtef;
use crate::xml::{self, Element, Node};

use super::consts::*;
use super::ole_xml::{make_object_run, new_object_id};
use super::to_omml::{build_rel_map, collect_imagedata_rids};

pub use batch_extract::extract_flat_opc_equations_in_order;

/// Open Packaging Conventions (Flat OPC) XML namespace.
pub const NS_PKG: &str = "http://schemas.microsoft.com/office/2006/xmlPackage";

/// Legacy Open Packaging Conventions XML namespace emitted by older Word/WPS hosts.
pub const NS_PKG_LEGACY: &str = "http://schemas.microsoft.com/office/2006/xml/packaging";

/// Content type for package relationships XML.
pub const CT_RELATIONSHIPS: &str = "application/vnd.openxmlformats-package.relationships+xml";

/// Content type for main document XML.
pub const CT_DOCUMENT: &str =
    "application/vnd.openxmlformats-officedocument.wordprocessingml.document.main+xml";

/// Content type for vector EMF pictures.
pub const CT_EMF: &str = "image/x-emf";

/// Relationship type for main office document.
pub const REL_OFFICE_DOCUMENT: &str =
    "http://schemas.openxmlformats.org/officeDocument/2006/relationships/officeDocument";

const BASE64_ALPHABET: &[u8; 64] =
    b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// Target equation packaging mode for single-equation Flat OPC XML generation.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlatOpcMode {
    /// Modern native Word OMML equation (`<m:oMath>`).
    ModernOmml,
    /// Modern MathType 7 OLE object (`Equation.DSMT4`) + vector EMF with MTEF 5.0 comment.
    ModernMathtypeOleEmf,
}

impl FlatOpcMode {
    /// Alias for [`FlatOpcMode::ModernMathtypeOleEmf`].
    pub const MODERN_MATH_TYPE: FlatOpcMode = FlatOpcMode::ModernMathtypeOleEmf;
}

/// Target container kind for bulk Flat OPC equation extraction.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FlatOpcTargetKind {
    /// Native Word OMML equations (`<m:oMath>`).
    OMaths,
    /// Inline shape containers (`<w:object>`, `<w:pict>`, `<w:drawing>` with `<wp:inline>`).
    InlineShapes,
}

/// Explicit equation format preference when decoding a Flat OPC package or XML snippet.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum FlatOpcInputKind {
    /// Auto-detect using the legacy priority (`metafile -> ole -> omml` for packages).
    Auto,
    /// Extract native Word OMML (`<m:oMath>`), ignoring MathType binary/OLE parts.
    Omml,
    /// Extract MathType metafile/OLE (`Equation.DSMT4` / embedded MTEF), ignoring `<m:oMath>`.
    Mathtype,
}

/// Diagnostic payload captured when a confirmed equation inside a Flat OPC batch fails to decode.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FlatOpcDiagnosticPayload {
    /// Binary payload (`(filename, bytes)`, e.g. `("ole.bin", ...)` or `("equation.emf", ...)`).
    Binary(String, Vec<u8>),
    /// XML payload (`(label, xml_string)`, e.g. `("omml", ...)` or `("xml", ...)`).
    Text(String, String),
}

/// Per-container outcome produced by [`extract_flat_opc_equations_in_order`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FlatOpcExtractedItem {
    /// Whether the container was identified as an equation (vs ordinary picture/shape/OLE).
    pub is_equation: bool,
    /// Whether decoding to LaTeX succeeded.
    pub ok: bool,
    /// Decoded LaTeX expression when `ok == true`.
    pub latex: Option<String>,
    /// Diagnostic error message when `is_equation && !ok`.
    pub error: Option<String>,
    /// Optional binary or XML payload captured for diagnostic reporting when `is_equation && !ok`.
    pub diagnostic_payload: Option<FlatOpcDiagnosticPayload>,
}

/// Result of [`extract_flat_opc_equations_in_order`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FlatOpcBatchExtractOutcome {
    /// Extracted container count matched `expected_count` (or `expected_count` was `None`).
    Ok {
        /// Total containers extracted in document order.
        extracted_count: usize,
        /// Per-container classification and decode results in exact document order.
        items: Vec<FlatOpcExtractedItem>,
    },
    /// Extracted container count differed from `expected_count`; decoding was skipped.
    Mismatch {
        /// Number of containers extracted from `word/document.xml`.
        extracted_count: usize,
    },
}

/// Packaged Flat OPC XML paired with rendered equation dimensions when available.
#[derive(Debug, Clone)]
pub(crate) struct FlatOpcPackageOutput {
    pub xml: String,
    pub width_pt: Option<f32>,
    pub height_pt: Option<f32>,
    pub depth_pt: Option<f32>,
}

/// Parsed `<pkg:part>` payload shared between single-equation and batch Flat OPC extractors.
#[derive(Clone)]
pub(super) struct PartData {
    pub(super) content_type: String,
    pub(super) xml_data: Option<Element>,
    pub(super) binary_data: Option<Vec<u8>>,
}

/// Encode binary bytes to standard base64 string.
pub fn base64_encode(data: &[u8]) -> String {
    let mut out = String::with_capacity(data.len().div_ceil(3) * 4);
    let (chunks, remainder) = data.as_chunks::<3>();

    for chunk in chunks {
        let triple = ((chunk[0] as u32) << 16) | ((chunk[1] as u32) << 8) | (chunk[2] as u32);
        out.push(BASE64_ALPHABET[((triple >> 18) & 0x3F) as usize] as char);
        out.push(BASE64_ALPHABET[((triple >> 12) & 0x3F) as usize] as char);
        out.push(BASE64_ALPHABET[((triple >> 6) & 0x3F) as usize] as char);
        out.push(BASE64_ALPHABET[(triple & 0x3F) as usize] as char);
    }

    match remainder.len() {
        1 => {
            let triple = (remainder[0] as u32) << 16;
            out.push(BASE64_ALPHABET[((triple >> 18) & 0x3F) as usize] as char);
            out.push(BASE64_ALPHABET[((triple >> 12) & 0x3F) as usize] as char);
            out.push('=');
            out.push('=');
        }
        2 => {
            let triple = ((remainder[0] as u32) << 16) | ((remainder[1] as u32) << 8);
            out.push(BASE64_ALPHABET[((triple >> 18) & 0x3F) as usize] as char);
            out.push(BASE64_ALPHABET[((triple >> 12) & 0x3F) as usize] as char);
            out.push(BASE64_ALPHABET[((triple >> 6) & 0x3F) as usize] as char);
            out.push('=');
        }
        _ => {}
    }

    out
}

/// Decode standard base64 string, ignoring whitespace and newlines.
pub fn base64_decode(input: &str) -> Option<Vec<u8>> {
    let mut buf = Vec::with_capacity(input.len() * 3 / 4);
    let mut chunk = [0u8; 4];
    let mut chunk_len = 0;

    for byte in input.bytes() {
        if byte.is_ascii_whitespace() {
            continue;
        }
        let val = match byte {
            b'A'..=b'Z' => byte - b'A',
            b'a'..=b'z' => byte - b'a' + 26,
            b'0'..=b'9' => byte - b'0' + 52,
            b'+' => 62,
            b'/' => 63,
            b'=' => 64, // sentinel for padding
            _ => return None,
        };
        chunk[chunk_len] = val;
        chunk_len += 1;
        if chunk_len == 4 {
            let (c0, c1, c2, c3) = (chunk[0], chunk[1], chunk[2], chunk[3]);
            if c0 == 64 || c1 == 64 {
                return None; // padding cannot be in first two positions
            }
            let b0 = (c0 << 2) | (c1 >> 4);
            buf.push(b0);
            if c2 != 64 {
                let b1 = ((c1 & 0x0F) << 4) | (c2 >> 2);
                buf.push(b1);
                if c3 != 64 {
                    let b2 = ((c2 & 0x03) << 6) | c3;
                    buf.push(b2);
                }
            } else if c3 != 64 {
                return None; // cannot have data after padding
            }
            chunk_len = 0;
        }
    }
    if chunk_len != 0 {
        return None; // truncated input
    }
    Some(buf)
}

/// Package a single equation (`MathNode`) into a complete Flat OPC (`pkg:package`) XML string.
///
/// * `math`: The MathML intermediate tree representation of the equation.
/// * `mode`: Packaging mode ([`FlatOpcMode::ModernOmml`] or [`FlatOpcMode::ModernMathtypeOleEmf`]).
/// * `font_pt`: Point size used for rendering vector EMF dimensions (e.g. `12.0`).
pub fn mathml_to_flat_opc(math: &MathNode, mode: FlatOpcMode, font_pt: f32) -> Result<String> {
    mathml_to_flat_opc_with_metrics(math, mode, font_pt).map(|output| output.xml)
}

/// Package a single equation (`MathNode`) into Flat OPC XML and return any rendered EMF metrics.
pub(crate) fn mathml_to_flat_opc_with_metrics(
    math: &MathNode,
    mode: FlatOpcMode,
    font_pt: f32,
) -> Result<FlatOpcPackageOutput> {
    let mut pkg =
        Element::new(Some(NS_PKG), Some("pkg"), "package").with_nsdecl(Some("pkg"), NS_PKG);

    // 1. /_rels/.rels
    pkg.push(make_xml_part(
        "/_rels/.rels",
        CT_RELATIONSHIPS,
        build_root_rels(),
    ));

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
            let native_stream = make_equation_native(&mtef_bytes);
            let ole_bin = make_ole(&native_stream)?;
            // Template record tags (3/5) overlap MTEF version bytes.
            // Pass a complete stream, never let the renderer guess from raw records.
            let complete_mtef = crate::mtef::build_mtef(&mtef_bytes);
            let emf_pic = render_emf_with_mtef(math, font_pt, Some(&complete_mtef))?;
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
        }
    }

    Ok(FlatOpcPackageOutput {
        xml: serialize_flat_opc_package(&pkg),
        width_pt,
        height_pt,
        depth_pt,
    })
}

/// Parse a Flat OPC (`pkg:package`) XML string or raw Word XML selection snippet into MathML ([`MathNode`]).
///
/// Supports:
/// * Full Flat OPC packages with `<m:oMath>`.
/// * Full Flat OPC packages with MathType OLE (`oleObject*.bin`).
/// * Full Flat OPC packages with vector EMF or WMF images containing embedded MTEF (`AppsMFCC`).
/// * Direct `<m:oMath>` or `<w:p>` selection snippets as a fallback.
pub fn flat_opc_to_mathml(xml_str: &str) -> Result<MathNode> {
    flat_opc_to_mathml_with_kind(xml_str, FlatOpcInputKind::Auto)
}

/// Parse a Flat OPC (`pkg:package`) XML string or raw Word XML selection snippet into MathML
/// ([`MathNode`]), using `kind` to disambiguate mixed packages containing both OMML and MathType.
pub(crate) fn flat_opc_to_mathml_with_kind(
    xml_str: &str,
    kind: FlatOpcInputKind,
) -> Result<MathNode> {
    let root = xml::parse(xml_str.as_bytes())?;

    if root.is(NS_PKG, "package") || root.is(NS_PKG_LEGACY, "package") || root.local == "package" {
        extract_from_package(&root, kind)
    } else {
        extract_from_raw_snippet(&root, kind)
    }
}

/// Normalize a Flat OPC part name by stripping any leading `/`.
pub(super) fn normalize_part_name(name: &str) -> String {
    name.strip_prefix('/').unwrap_or(name).to_owned()
}

/// Return `true` when a lowercased normalized part path is non-content metadata skipped during extraction.
pub(super) fn is_bloated_part_name(normalized_lower_name: &str) -> bool {
    let file_name = normalized_lower_name
        .rsplit('/')
        .next()
        .unwrap_or(normalized_lower_name);
    matches!(
        file_name,
        "styles.xml"
            | "styleswitheffects.xml"
            | "numbering.xml"
            | "fonttable.xml"
            | "settings.xml"
            | "websettings.xml"
    ) || normalized_lower_name.starts_with("word/theme/")
        || normalized_lower_name.starts_with("docprops/")
        || normalized_lower_name.starts_with("customxml/")
}

/// Look up a package part by canonical lowercase path, falling back to a suffix match.
pub(super) fn find_package_part<'a>(
    parts: &'a HashMap<String, PartData>,
    canonical_name: &str,
    suffix: &str,
) -> Option<&'a PartData> {
    parts.get(canonical_name).or_else(|| {
        parts
            .iter()
            .find(|(name, _)| name.ends_with(suffix))
            .map(|(_, part)| part)
    })
}

/// Build the `rId -> target path` map from `word/_rels/document.xml.rels`.
pub(super) fn document_relationships(parts: &HashMap<String, PartData>) -> HashMap<String, String> {
    find_package_part(parts, "word/_rels/document.xml.rels", "document.xml.rels")
        .and_then(|part| part.xml_data.as_ref())
        .map(|rels| build_rel_map(rels, "word/document.xml"))
        .unwrap_or_default()
}

/// Resolve the decoded binary payload of a part referenced by `relationship_id`.
pub(super) fn related_binary<'a>(
    parts: &'a HashMap<String, PartData>,
    relationships: &HashMap<String, String>,
    relationship_id: &str,
) -> Option<&'a [u8]> {
    let target = relationships.get(relationship_id)?;
    let name = normalize_part_name(target).to_ascii_lowercase();
    parts.get(&name)?.binary_data.as_deref()
}

struct MathTypePartNames {
    uid: String,
    shape_id: String,
    object_id: String,
    ole_target: String,
    image_target: String,
}

fn make_mathtype_part_names() -> MathTypePartNames {
    let id = uuid::Uuid::new_v4();
    let uid = id.simple().to_string();
    MathTypePartNames {
        ole_target: format!("embeddings/oleObject{uid}.bin"),
        image_target: format!("media/equation{uid}.emf"),
        shape_id: format!("_x0000_i{uid}"),
        object_id: new_object_id(),
        uid,
    }
}

fn make_xml_part(name: &str, content_type: &str, xml_root: Element) -> Element {
    let mut part = Element::new(Some(NS_PKG), Some("pkg"), "part");
    part.set_attr(Some(NS_PKG), Some("pkg"), "name", name);
    part.set_attr(Some(NS_PKG), Some("pkg"), "contentType", content_type);

    let mut xml_data = Element::new(Some(NS_PKG), Some("pkg"), "xmlData");
    xml_data.push(xml_root);
    part.push(xml_data);
    part
}

fn make_binary_part(name: &str, content_type: &str, data: &[u8]) -> Element {
    let mut part = Element::new(Some(NS_PKG), Some("pkg"), "part");
    part.set_attr(Some(NS_PKG), Some("pkg"), "name", name);
    part.set_attr(Some(NS_PKG), Some("pkg"), "contentType", content_type);

    let mut bin_data = Element::new(Some(NS_PKG), Some("pkg"), "binaryData");
    bin_data.children.push(Node::Text(base64_encode(data)));
    part.push(bin_data);
    part
}

fn build_root_rels() -> Element {
    let mut rels =
        Element::new(Some(NS_PKG_REL), None, "Relationships").with_nsdecl(None, NS_PKG_REL);
    let mut rel = Element::new(Some(NS_PKG_REL), None, "Relationship");
    rel.set_attr(None, None, "Id", "rId1");
    rel.set_attr(None, None, "Type", REL_OFFICE_DOCUMENT);
    rel.set_attr(None, None, "Target", "word/document.xml");
    rels.push(rel);
    rels
}

fn build_document_rels(
    mode: FlatOpcMode,
    ole_rid: &str,
    img_rid: &str,
    ole_target: &str,
    img_target: &str,
) -> Element {
    let mut rels =
        Element::new(Some(NS_PKG_REL), None, "Relationships").with_nsdecl(None, NS_PKG_REL);
    if mode == FlatOpcMode::ModernMathtypeOleEmf {
        let mut rel1 = Element::new(Some(NS_PKG_REL), None, "Relationship");
        rel1.set_attr(None, None, "Id", ole_rid);
        rel1.set_attr(None, None, "Type", REL_OLEOBJECT);
        rel1.set_attr(None, None, "Target", ole_target);
        rels.push(rel1);

        let mut rel2 = Element::new(Some(NS_PKG_REL), None, "Relationship");
        rel2.set_attr(None, None, "Id", img_rid);
        rel2.set_attr(None, None, "Type", REL_IMAGE);
        rel2.set_attr(None, None, "Target", img_target);
        rels.push(rel2);
    }
    rels
}

fn build_document_xml(mode: FlatOpcMode, content_element: Element) -> Element {
    let mut doc = Element::new(Some(NS_W), Some("w"), "document")
        .with_nsdecl(Some("w"), NS_W)
        .with_nsdecl(Some("m"), NS_M)
        .with_nsdecl(Some("r"), NS_R);
    if mode == FlatOpcMode::ModernMathtypeOleEmf {
        doc = doc
            .with_nsdecl(Some("v"), NS_V)
            .with_nsdecl(Some("o"), NS_O);
    }
    let mut body = Element::new(Some(NS_W), Some("w"), "body");
    let mut para = Element::new(Some(NS_W), Some("w"), "p");
    // Place inline equation directly inside <w:p>
    para.push(content_element);

    body.push(para);
    doc.push(body);
    doc
}

fn build_omml_package_parts(pkg: &mut Element, math: &MathNode) -> Result<()> {
    pkg.push(make_xml_part(
        "/word/_rels/document.xml.rels",
        CT_RELATIONSHIPS,
        build_document_rels(FlatOpcMode::ModernOmml, "", "", "", ""),
    ));
    let mut omml_el = mathml_to_omml(math)?;
    apply_math_font(&mut omml_el, "Cambria Math");
    pkg.push(make_xml_part(
        "/word/document.xml",
        CT_DOCUMENT,
        build_document_xml(FlatOpcMode::ModernOmml, omml_el),
    ));
    Ok(())
}

fn serialize_flat_opc_package(pkg: &Element) -> String {
    let mut out = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<?mso-application progid=\"Word.Document\"?>\n",
    );
    out.push_str(&xml::to_string(pkg));
    out
}

fn all_text(element: &Element) -> String {
    let mut out = String::new();
    fn walk(node_el: &Element, out: &mut String) {
        for child in &node_el.children {
            match child {
                Node::Text(text) => out.push_str(text),
                Node::Element(el) => walk(el, out),
                _ => {}
            }
        }
    }
    walk(element, &mut out);
    out
}

fn parse_package_part(child: &Element) -> Option<(String, PartData)> {
    if !child.is(NS_PKG, "part") && !child.is(NS_PKG_LEGACY, "part") && child.local != "part" {
        return None;
    }
    let name = child
        .attrs
        .iter()
        .find(|attr| attr.local == "name")
        .map(|attr| attr.value.as_str())
        .or_else(|| child.attr(Some(NS_PKG), "name"))
        .or_else(|| child.attr(Some(NS_PKG_LEGACY), "name"))
        .or_else(|| child.attr(None, "name"))?;
    let norm_name = normalize_part_name(name).to_ascii_lowercase();
    if is_bloated_part_name(&norm_name) {
        return None;
    }
    let content_type = child
        .attrs
        .iter()
        .find(|attr| attr.local.eq_ignore_ascii_case("contenttype"))
        .map(|attr| attr.value.as_str())
        .or_else(|| child.attr(Some(NS_PKG), "contentType"))
        .or_else(|| child.attr(Some(NS_PKG_LEGACY), "contentType"))
        .or_else(|| child.attr(None, "contentType"))
        .unwrap_or("")
        .to_owned();
    let mut xml_data = None;
    let mut binary_data = None;
    for sub in child.elements() {
        if sub.local.eq_ignore_ascii_case("xmldata") {
            xml_data = sub.elements().next().cloned();
        } else if sub.local.eq_ignore_ascii_case("binarydata") {
            binary_data = base64_decode(&all_text(sub));
        }
    }
    Some((
        norm_name,
        PartData {
            content_type,
            xml_data,
            binary_data,
        },
    ))
}

fn mathml_from_metafile(data: &[u8]) -> Option<MathNode> {
    let mtef = extract_mtef_from_emf(data).or_else(|| extract_mtef_from_wmf(data))?;
    mtef_to_mathml(&mtef)
}

fn mathml_from_binary(data: &[u8]) -> Option<MathNode> {
    mathml_from_metafile(data).or_else(|| ole_to_mathml(data))
}

fn first_omml_math(root: &Element) -> Option<MathNode> {
    root.iter().into_iter().find_map(|element| {
        (element.is(NS_M, "oMath") || element.local == "oMath")
            .then(|| omml_to_mathml(element).ok())
            .flatten()
    })
}

fn ole_math_in_document(
    document: &Element,
    parts: &HashMap<String, PartData>,
    relationships: &HashMap<String, String>,
) -> Option<MathNode> {
    document.iter().into_iter().find_map(|element| {
        let is_candidate = element.is(NS_O, "OLEObject")
            || element.local == "OLEObject"
            || element.is(NS_W, "object")
            || element.local == "object";
        if !is_candidate {
            return None;
        }
        let relationship_id = element
            .attr(Some(NS_R), "id")
            .or_else(|| {
                element
                    .attrs
                    .iter()
                    .find(|attr| attr.local == "id")
                    .map(|attr| attr.value.as_str())
            })
            .or_else(|| element.attr(None, "id"))?;
        related_binary(parts, relationships, relationship_id).and_then(ole_to_mathml)
    })
}

fn metafile_math_in_document(
    document: &Element,
    parts: &HashMap<String, PartData>,
    relationships: &HashMap<String, String>,
) -> Option<MathNode> {
    let ole = document.iter().into_iter().find_map(|element| {
        if element.local != "OLEObject" {
            return None;
        }
        let id = element
            .attr(Some(NS_R), "id")
            .or_else(|| element.attr(None, "id"))?;
        related_binary(parts, relationships, id)
    });
    collect_imagedata_rids(document)
        .into_iter()
        .find_map(|relationship_id| {
            let data = related_binary(parts, relationships, &relationship_id)?;
            let mtef = extract_mtef_from_emf(data).or_else(|| extract_mtef_from_wmf(data))?;
            let mtef = crate::ole::repair_legacy_metafile_mtef(mtef, ole);
            mtef_to_mathml(&mtef)
        })
}

fn document_mathtype_math(
    document: &Element,
    parts: &HashMap<String, PartData>,
) -> Option<MathNode> {
    let relationships = document_relationships(parts);
    metafile_math_in_document(document, parts, &relationships)
        .or_else(|| ole_math_in_document(document, parts, &relationships))
}

fn fallback_binary_math(parts: &HashMap<String, PartData>) -> Option<MathNode> {
    let binaries: Vec<_> = parts
        .values()
        .filter_map(|part| part.binary_data.as_deref())
        .collect();
    binaries
        .iter()
        .find_map(|data| mathml_from_metafile(data))
        .or_else(|| binaries.iter().find_map(|data| ole_to_mathml(data)))
}

fn fallback_xml_math(parts: &HashMap<String, PartData>) -> Option<MathNode> {
    parts
        .values()
        .filter_map(|part| part.xml_data.as_ref())
        .find_map(first_omml_math)
}

fn extract_from_package(pkg_el: &Element, kind: FlatOpcInputKind) -> Result<MathNode> {
    let mut parts: HashMap<String, PartData> = HashMap::new();

    for child in pkg_el.elements() {
        if let Some((name, part)) = parse_package_part(child) {
            parts.insert(name, part);
        }
    }

    let document = find_package_part(&parts, "word/document.xml", "document.xml")
        .and_then(|part| part.xml_data.as_ref());

    let math = match kind {
        FlatOpcInputKind::Auto => document
            .and_then(|doc| document_mathtype_math(doc, &parts).or_else(|| first_omml_math(doc)))
            .or_else(|| fallback_binary_math(&parts))
            .or_else(|| fallback_xml_math(&parts)),
        FlatOpcInputKind::Omml => document
            .and_then(first_omml_math)
            .or_else(|| fallback_xml_math(&parts)),
        FlatOpcInputKind::Mathtype => document
            .and_then(|doc| document_mathtype_math(doc, &parts))
            .or_else(|| fallback_binary_math(&parts)),
    };

    if let Some(math_node) = math {
        return Ok(math_node);
    }

    let msg = match kind {
        FlatOpcInputKind::Auto => {
            "no math equation (<m:oMath>, OLE bin, or MTEF image) found in Flat OPC package"
        }
        FlatOpcInputKind::Omml => "no OMML equation (<m:oMath>) found in Flat OPC package",
        FlatOpcInputKind::Mathtype => {
            "no MathType equation (OLE bin or MTEF image) found in Flat OPC package"
        }
    };
    Err(Error::Xml(msg.into()))
}

fn raw_snippet_binary_math(root: &Element) -> Option<MathNode> {
    let mut binaries = Vec::new();
    for el in root.iter() {
        if el.local == "binData" || el.local == "binaryData" {
            if let Some(data) = base64_decode(all_text(el).trim()) {
                binaries.push(data);
            }
        } else {
            for child in &el.children {
                if let Node::Text(text) = child {
                    if text.trim().len() > 100 {
                        if let Some(data) = base64_decode(text.trim()) {
                            binaries.push(data);
                        }
                    }
                }
            }
        }
    }
    // The order of binary parts in a selection must not decide which copy wins.
    binaries
        .iter()
        .find_map(|data| mathml_from_metafile(data))
        .or_else(|| binaries.iter().find_map(|data| mathml_from_binary(data)))
}

fn extract_from_raw_snippet(root: &Element, kind: FlatOpcInputKind) -> Result<MathNode> {
    let math = match kind {
        FlatOpcInputKind::Auto => first_omml_math(root).or_else(|| raw_snippet_binary_math(root)),
        FlatOpcInputKind::Omml => first_omml_math(root),
        FlatOpcInputKind::Mathtype => raw_snippet_binary_math(root),
    };
    if let Some(math_node) = math {
        return Ok(math_node);
    }

    let msg = match kind {
        FlatOpcInputKind::Auto => {
            "no math equation (<m:oMath> or embedded MTEF) found in XML snippet"
        }
        FlatOpcInputKind::Omml => "no OMML equation (<m:oMath>) found in XML snippet",
        FlatOpcInputKind::Mathtype => {
            "no MathType equation (embedded MTEF or OLE) found in XML snippet"
        }
    };
    Err(Error::Xml(msg.into()))
}

#[cfg(test)]
mod tests;
