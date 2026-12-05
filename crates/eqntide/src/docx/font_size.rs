//! Contextual DOCX equation sizing from run properties and document styles.

use super::consts::NS_W;
use super::options::DEFAULT_FONT_PT;
use crate::omml::decode::NS_M;
use crate::xml::Element;
use std::collections::{HashMap, HashSet};

/// Parsed document defaults and paragraph/table style inheritance.
#[derive(Default)]
pub(super) struct DocumentFontStyles {
    default_pt: Option<f32>,
    default_paragraph: Option<String>,
    styles: HashMap<String, (Option<String>, Option<f32>)>,
}

impl DocumentFontStyles {
    /// Parse the optional styles part once for the entire package.
    pub(super) fn from_root(root: Option<&Element>) -> Self {
        let mut styles = Self::default();
        let Some(root) = root else { return styles };
        styles.default_pt = root
            .find(NS_W, "docDefaults")
            .and_then(|defaults| defaults.find(NS_W, "rPrDefault"))
            .and_then(run_size);
        for style in root.elements().filter(|style| style.is(NS_W, "style")) {
            if !matches!(style.attr(Some(NS_W), "type"), Some("paragraph" | "table")) {
                continue;
            }
            let Some(style_id) = style.attr(Some(NS_W), "styleId") else {
                continue;
            };
            if style.attr(Some(NS_W), "type") == Some("paragraph")
                && matches!(style.attr(Some(NS_W), "default"), Some("1" | "true" | "on"))
            {
                styles.default_paragraph = Some(style_id.to_owned());
            }
            let parent = style
                .find(NS_W, "basedOn")
                .and_then(|parent| parent.attr(Some(NS_W), "val"))
                .map(str::to_owned);
            styles
                .styles
                .insert(style_id.to_owned(), (parent, run_size(style)));
        }
        styles
    }

    /// Resolve an equation against its enclosing paragraph, run, and table.
    pub(super) fn resolve(&self, root: &Element, path: &[usize]) -> f32 {
        let mut element = root;
        let mut paragraph = None;
        let mut run = None;
        let mut table = None;
        let mut paragraph_index = 0;
        for &index in path {
            if element.is(NS_W, "p") {
                paragraph = Some(element);
                paragraph_index = index;
            }
            if element.is(NS_W, "r") {
                run = Some(element);
            }
            if element.is(NS_W, "tbl") {
                table = Some(element);
            }
            let Some(crate::xml::Node::Element(child)) = element.children.get(index) else {
                return DEFAULT_FONT_PT;
            };
            element = child;
        }
        let direct = if element.is(NS_M, "oMath") {
            math_size(element)
        } else {
            run.and_then(run_size).or_else(|| run_size(element))
        };
        direct
            .or_else(|| paragraph.and_then(|paragraph| adjacent_size(paragraph, paragraph_index)))
            .or_else(|| {
                paragraph
                    .and_then(|paragraph| paragraph.find(NS_W, "pPr"))
                    .and_then(run_size)
            })
            .or_else(|| {
                let style_id = paragraph
                    .and_then(|paragraph| paragraph.find(NS_W, "pPr"))
                    .and_then(|properties| properties.find(NS_W, "pStyle"))
                    .and_then(|style| style.attr(Some(NS_W), "val"))
                    .or(self.default_paragraph.as_deref());
                self.style_size(style_id)
            })
            .or_else(|| {
                self.style_size(
                    table
                        .and_then(|table| table.find(NS_W, "tblPr"))
                        .and_then(|properties| properties.find(NS_W, "tblStyle"))
                        .and_then(|style| style.attr(Some(NS_W), "val")),
                )
            })
            .or(self.default_pt)
            .unwrap_or(DEFAULT_FONT_PT)
    }

    fn style_size<'a>(&'a self, mut style_id: Option<&'a str>) -> Option<f32> {
        let mut visited = HashSet::new();
        for _ in 0..32 {
            let current = style_id?;
            if !visited.insert(current) {
                return None;
            }
            let (parent, size) = self.styles.get(current)?;
            if size.is_some() {
                return *size;
            }
            style_id = parent.as_deref();
        }
        None
    }
}

fn run_size(element: &Element) -> Option<f32> {
    let properties = element.find(NS_W, "rPr")?;
    ["sz", "szCs"].into_iter().find_map(|name| {
        let size: f32 = properties
            .find(NS_W, name)?
            .attr(Some(NS_W), "val")?
            .parse()
            .ok()?;
        let points = size / 2.0;
        (points.is_finite() && points > 0.0).then(|| points.clamp(4.0, 72.0))
    })
}

fn math_size(element: &Element) -> Option<f32> {
    if element.is(NS_M, "r") || element.is(NS_M, "ctrlPr") {
        if let Some(size) = run_size(element) {
            return Some(size);
        }
    }
    element.elements().find_map(math_size)
}

fn adjacent_size(paragraph: &Element, index: usize) -> Option<f32> {
    let text_size = |child: &crate::xml::Node| match child {
        crate::xml::Node::Element(run) if run.is(NS_W, "r") && run.find(NS_W, "t").is_some() => {
            run_size(run)
        }
        _ => None,
    };
    paragraph.children[..index]
        .iter()
        .rev()
        .find_map(text_size)
        .or_else(|| paragraph.children[index + 1..].iter().find_map(text_size))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn resolve(body: &str, styles: &str) -> Vec<f32> {
        let root = crate::xml::parse(crate::docx::test_support::document(body).as_bytes()).unwrap();
        let styles = crate::xml::parse(
            format!(r#"<w:styles xmlns:w="{NS_W}">{styles}</w:styles>"#).as_bytes(),
        )
        .unwrap();
        let styles = DocumentFontStyles::from_root(Some(&styles));
        let mut items = Vec::new();
        fn visit(
            root: &Element,
            element: &Element,
            path: &mut Vec<usize>,
            styles: &DocumentFontStyles,
            items: &mut Vec<f32>,
        ) {
            if element.is(NS_M, "oMath") || element.is(NS_W, "object") {
                items.push(styles.resolve(root, path));
                return;
            }
            for (index, child) in element.children.iter().enumerate() {
                if let crate::xml::Node::Element(child) = child {
                    path.push(index);
                    visit(root, child, path, styles, items);
                    path.pop();
                }
            }
        }
        visit(&root, &root, &mut Vec::new(), &styles, &mut items);
        items
    }

    #[test]
    fn direct_paragraph_and_adjacent_runs_have_ordered_precedence() {
        let equation = crate::docx::test_support::NATIVE;
        let preceding = r#"<w:r><w:rPr><w:sz w:val="28"/></w:rPr><w:t>before</w:t></w:r>"#;
        let following = r#"<w:r><w:rPr><w:sz w:val="32"/></w:rPr><w:t>after</w:t></w:r>"#;
        assert_eq!(
            resolve(&format!("{preceding}{equation}{following}"), ""),
            [14.0]
        );
        assert_eq!(resolve(&format!("{equation}{following}"), ""), [16.0]);
        assert_eq!(
            resolve(
                &format!(
                    r#"<w:pPr><w:rPr><w:sz w:val="30"/></w:rPr></w:pPr>{preceding}{equation}"#
                ),
                ""
            ),
            [14.0]
        );
        assert_eq!(
            resolve(
                r#"<w:pPr><w:rPr><w:sz w:val="30"/></w:rPr></w:pPr><m:oMath><m:r><w:rPr><w:sz w:val="36"/></w:rPr><m:t>x</m:t></m:r></m:oMath>"#,
                ""
            ),
            [18.0]
        );
        assert_eq!(
            resolve(
                r#"<m:oMath><m:ctrlPr><w:rPr><w:sz w:val="38"/></w:rPr></m:ctrlPr><m:r><m:t>x</m:t></m:r></m:oMath>"#,
                ""
            ),
            [19.0]
        );
        assert_eq!(
            resolve(
                r#"<w:r><w:rPr><w:sz w:val="40"/></w:rPr><w:object><o:OLEObject ProgID="Equation.3"/></w:object></w:r>"#,
                ""
            ),
            [20.0]
        );
    }

    #[test]
    fn visible_text_overrides_stale_paragraph_size_but_equation_only_uses_it() {
        let equation = crate::docx::test_support::NATIVE;
        let properties = r#"<w:pPr><w:rPr><w:sz w:val="28"/></w:rPr></w:pPr>"#;
        let text = r#"<w:r><w:rPr><w:sz w:val="24"/></w:rPr><w:t>visible</w:t></w:r>"#;
        assert_eq!(
            resolve(&format!("{properties}{text}{equation}"), ""),
            [12.0]
        );
        assert_eq!(
            resolve(&format!("{properties}{equation}{text}"), ""),
            [12.0]
        );
        assert_eq!(resolve(&format!("{properties}{equation}"), ""), [14.0]);
    }

    #[test]
    fn inheritance_cycles_table_defaults_and_missing_styles_are_safe() {
        let equation = crate::docx::test_support::NATIVE;
        let styles = r#"<w:docDefaults><w:rPrDefault><w:rPr><w:szCs w:val="22"/></w:rPr></w:rPrDefault></w:docDefaults>
<w:style w:type="paragraph" w:styleId="Body" w:default="1"><w:basedOn w:val="Base"/></w:style>
<w:style w:type="paragraph" w:styleId="Base"><w:rPr><w:sz w:val="26"/></w:rPr></w:style>
<w:style w:type="paragraph" w:styleId="Cycle"><w:basedOn w:val="Cycle"/></w:style>
<w:style w:type="table" w:styleId="Table"><w:basedOn w:val="Base"/></w:style>"#;
        assert_eq!(resolve(equation, styles), [13.0]);
        let cycle = format!(r#"<w:pPr><w:pStyle w:val="Cycle"/></w:pPr>{equation}"#);
        assert_eq!(resolve(&cycle, styles), [11.0]);
        assert_eq!(
            resolve(
                &format!(
                    r#"<w:tbl><w:tblPr><w:tblStyle w:val="Table"/></w:tblPr><w:tr><w:tc><w:p>{cycle}</w:p></w:tc></w:tr></w:tbl>"#
                ),
                styles
            ),
            [13.0]
        );
        assert_eq!(resolve(equation, ""), [12.0]);
    }

    #[test]
    fn half_points_validate_fallback_and_clamp() {
        for (value, expected) in [
            ("0", 12.0),
            ("NaN", 12.0),
            ("inf", 12.0),
            ("bad", 12.0),
            ("-2", 12.0),
            ("2", 4.0),
            ("999", 72.0),
            ("27", 13.5),
        ] {
            assert_eq!(
                resolve(
                    &format!(
                        r#"<w:pPr><w:rPr><w:sz w:val="{value}"/></w:rPr></w:pPr>{}"#,
                        crate::docx::test_support::NATIVE
                    ),
                    ""
                ),
                [expected]
            );
        }
        assert_eq!(
            resolve(
                &format!(
                    r#"<w:pPr><w:rPr><w:sz w:val="bad"/><w:szCs w:val="28"/></w:rPr></w:pPr>{}"#,
                    crate::docx::test_support::NATIVE
                ),
                ""
            ),
            [14.0]
        );
    }
}
