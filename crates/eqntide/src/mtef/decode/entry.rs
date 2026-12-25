//! Stream-version dispatch and final MathML assembly for the MTEF decoder.

use crate::error::{Error, Result};
use crate::mathml::MathNode;

use super::stream::ByteStream;
use super::templates::{apply_mover_to_list, convert_objs};
use super::{parse, v5, MtefObj};

/// Decode raw MTEF bytes (v5 or v3, falling back to the alternate version if
/// parsing the header's declared version yields no objects) into a `<math>` node.
pub(super) fn decode_to_mathml(data: &[u8]) -> Result<Option<MathNode>> {
    let Some(&version @ (3 | 5)) = data.first() else {
        return Ok(None);
    };
    let mut objects = parse_with_version(data, version)?;
    if objects.is_empty() {
        objects = parse_with_version(data, if version == 5 { 3 } else { 5 })?;
    }
    Ok((!objects.is_empty()).then(|| mathml_from_objects(objects)))
}

fn parse_with_version(data: &[u8], version: u8) -> Result<Vec<MtefObj>> {
    let mut stream = ByteStream::new(data);
    skip_stream_header(&mut stream, version);
    let objects = if version == 5 {
        v5::parse_v5_equation(&mut stream)
    } else {
        parse::parse_v3_object_list(&mut stream, 0)
    };
    if stream.exceeded_embellishment_limit() {
        return Err(Error::InvalidMtef(format!(
            "character exceeds the limit of {} embellishments",
            parse::MAX_EMBELLISHMENTS_PER_CHAR
        )));
    }
    Ok(objects)
}

pub(super) fn skip_stream_header(stream: &mut ByteStream<'_>, version: u8) {
    let _ = stream.uint8();
    let _ = stream.uint8();
    let _ = stream.uint8();
    let _ = stream.uint8();
    let _ = stream.uint8();
    if version == 5 {
        for _ in 0..64 {
            if stream.uint8().unwrap_or(0) == 0 {
                break;
            }
        }
        let _ = stream.uint8();
    }
}

fn mathml_from_objects(mut objects: Vec<MtefObj>) -> MathNode {
    apply_mover_to_list(&mut objects);
    let children = convert_objs(&objects);
    let root_children = if objects.len() == 1 && matches!(objects[0], MtefObj::Pile { .. }) {
        children
    } else {
        vec![MathNode::with_children("mrow", children)]
    };
    let mut math = MathNode::with_children("math", root_children);
    math.set_attr("display", "block");
    math
}
