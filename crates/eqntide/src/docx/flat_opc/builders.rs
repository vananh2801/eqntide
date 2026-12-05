//! Builders conversion stages.

use super::*;

pub(super) struct MathTypePartNames {
    pub(super) uid: String,
    pub(super) shape_id: String,
    pub(super) object_id: String,
    pub(super) ole_target: String,
    pub(super) image_target: String,
}

/// Internal conversion stage helper.
pub(super) fn make_mathtype_part_names() -> MathTypePartNames {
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

/// Internal conversion stage helper.
pub(super) fn make_xml_part(name: &str, content_type: &str, xml_root: Element) -> Element {
    let mut part = Element::new(Some(NS_PKG), Some("pkg"), "part");
    part.set_attr(Some(NS_PKG), Some("pkg"), "name", name);
    part.set_attr(Some(NS_PKG), Some("pkg"), "contentType", content_type);

    let mut xml_data = Element::new(Some(NS_PKG), Some("pkg"), "xmlData");
    xml_data.push(xml_root);
    part.push(xml_data);
    part
}

/// Internal conversion stage helper.
pub(super) fn make_binary_part(name: &str, content_type: &str, data: &[u8]) -> Element {
    let mut part = Element::new(Some(NS_PKG), Some("pkg"), "part");
    part.set_attr(Some(NS_PKG), Some("pkg"), "name", name);
    part.set_attr(Some(NS_PKG), Some("pkg"), "contentType", content_type);

    let mut bin_data = Element::new(Some(NS_PKG), Some("pkg"), "binaryData");
    bin_data.children.push(Node::Text(base64_encode(data)));
    part.push(bin_data);
    part
}

/// Internal conversion stage helper.
pub(super) fn build_root_rels() -> Element {
    let mut rels =
        Element::new(Some(NS_PKG_REL), None, "Relationships").with_nsdecl(None, NS_PKG_REL);
    let mut rel = Element::new(Some(NS_PKG_REL), None, "Relationship");
    rel.set_attr(None, None, "Id", "rId1");
    rel.set_attr(None, None, "Type", REL_OFFICE_DOCUMENT);
    rel.set_attr(None, None, "Target", "word/document.xml");
    rels.push(rel);
    rels
}

/// Internal conversion stage helper.
pub(super) fn build_document_rels(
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

/// Internal conversion stage helper.
pub(super) fn build_document_xml(mode: FlatOpcMode, content_element: Element) -> Element {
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

/// Internal conversion stage helper.
pub(super) fn build_omml_package_parts(pkg: &mut Element, math: &MathNode) -> Result<()> {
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

/// Internal conversion stage helper.
pub(super) fn serialize_flat_opc_package(pkg: &Element) -> String {
    let mut out = String::from(
        "<?xml version=\"1.0\" encoding=\"UTF-8\" standalone=\"yes\"?>\n<?mso-application progid=\"Word.Document\"?>\n",
    );
    out.push_str(&xml::to_string(pkg));
    out
}
