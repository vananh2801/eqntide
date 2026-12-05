//! Streaming bulk Flat OPC equation extractor for document-order batch conversion.

mod containers;
mod decode;
mod package;
mod xml_decode;
use containers::*;
use decode::*;
use package::*;
use xml_decode::*;

use std::borrow::Cow;
use std::collections::HashMap;

use quick_xml::events::{BytesStart, Event};
use quick_xml::Reader;
use rayon::prelude::*;

use crate::error::{Error, Result};
use crate::mtef::decode::{mtef_to_mathml, ole_to_mathml};
use crate::ole::{extract_mtef_from_emf, extract_mtef_from_wmf};
use crate::omml::decode::{omml_to_mathml, NS_M};
use crate::xml::{self, intern_ns, intern_prefix, Attr, Element, Node, XML_NS};

use super::super::consts::{NS_MC, NS_O, NS_W};
use super::super::to_omml::{collect_imagedata_rids, get_r_attr};
use super::{
    base64_decode, document_relationships, find_package_part, is_bloated_part_name,
    normalize_part_name, related_binary, FlatOpcBatchExtractOutcome, FlatOpcDiagnosticPayload,
    FlatOpcExtractedItem, FlatOpcTargetKind, PartData, NS_PKG, NS_PKG_LEGACY,
};

const NS_WP: &str = "http://schemas.openxmlformats.org/drawingml/2006/wordprocessingDrawing";
const MAX_XML_DEPTH: usize = 256;

type NsDecl = (Option<Cow<'static, str>>, Cow<'static, str>);

/// Extract and decode all equations or inline shape containers from a multi-equation
/// Flat OPC (`<pkg:package>`) document in exact document order.
///
/// Skips bloated non-content parts (`styles.xml`, `theme/*`, `docProps/*`, `customXml/*`, etc.)
/// while streaming the package, checks `expected_count` before decoding, and decodes matched
/// containers in parallel via Rayon.
pub fn extract_flat_opc_equations_in_order(
    xml_str: &str,
    target_kind: FlatOpcTargetKind,
    expected_count: Option<usize>,
) -> Result<FlatOpcBatchExtractOutcome> {
    let skip_binaries = target_kind == FlatOpcTargetKind::OMaths;
    let parts = parse_flat_opc_package_parts(xml_str, skip_binaries)?;
    let document = find_package_part(&parts, "word/document.xml", "document.xml")
        .and_then(|part| part.xml_data.as_ref())
        .ok_or_else(|| Error::Xml("missing word/document.xml in Flat OPC package".into()))?;

    let mut containers: Vec<&Element> = Vec::new();
    match target_kind {
        FlatOpcTargetKind::OMaths => collect_omaths_in_order(document, &mut containers),
        FlatOpcTargetKind::InlineShapes => {
            collect_inline_shapes_in_order(document, &mut containers)
        }
    }

    let extracted_count = containers.len();
    if expected_count.is_some_and(|expected| expected != extracted_count) {
        return Ok(FlatOpcBatchExtractOutcome::Mismatch { extracted_count });
    }

    let items = match target_kind {
        FlatOpcTargetKind::OMaths => {
            if containers.len() <= 1 {
                containers.into_iter().map(decode_omath_container).collect()
            } else {
                containers
                    .par_iter()
                    .map(|container| decode_omath_container(container))
                    .collect()
            }
        }
        FlatOpcTargetKind::InlineShapes => {
            let relationships = document_relationships(&parts);
            if containers.len() <= 1 {
                containers
                    .into_iter()
                    .map(|container| {
                        decode_inline_shape_container(container, &parts, &relationships)
                    })
                    .collect()
            } else {
                containers
                    .par_iter()
                    .map(|container| {
                        decode_inline_shape_container(container, &parts, &relationships)
                    })
                    .collect()
            }
        }
    };

    Ok(FlatOpcBatchExtractOutcome::Ok {
        extracted_count,
        items,
    })
}
