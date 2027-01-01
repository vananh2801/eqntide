//! Combine complementary scripts on one base, keeping parallel source scopes aligned.

use super::MathNode;

/// Slot rearrangement shared by MathML and the LaTeX scope tree.
pub(crate) struct ScriptMerge {
    wrapped: bool,
    action: MergeAction,
}

impl MathNode {
    /// Build a script decoded from an Office or MathType template.
    pub(crate) fn from_scripts(tag: &str, children: Vec<Self>) -> Self {
        let mut node = Self::with_children(tag, children);
        node.normalize_script_slots();
        node
    }

    /// Join complementary left and right scripts on the same base after filling a template.
    pub fn normalize_script_slots(&mut self) {
        if self.tag == "mo" {
            if let Some(mark) = super::prime_glyph(&self.text) {
                self.text = mark.into();
            }
            return;
        }
        self.combine_scripts();
        self.normalize_derivative();
    }

    /// Fold one left pair and one right pair in either nesting order.
    pub(crate) fn combine_scripts(&mut self) -> Option<ScriptMerge> {
        let outer_is_pre = match self.tag.as_str() {
            "mmultiscripts" => true,
            "msub" | "msup" | "msubsup" => false,
            _ => return None,
        };
        let inner = self.children.first()?;
        let wrapped = inner.tag == "mrow"
            && inner.attrs.is_empty()
            && inner.text.trim().is_empty()
            && inner.children.len() == 1;
        let inner = if wrapped { &inner.children[0] } else { inner };
        let (pre, post) = if outer_is_pre {
            (&*self, inner)
        } else {
            (inner, &*self)
        };
        if pre.tag != "mmultiscripts" || !inner.attrs.is_empty() || !inner.text.trim().is_empty() {
            return None;
        }
        let missing_post = match (post.tag.as_str(), post.children.len()) {
            ("msub", 2) => Some(2),
            ("msup", 2) => Some(1),
            ("msubsup", 3) => None,
            _ => return None,
        };
        let action = match pre.children.as_slice() {
            [_, marker, _, _] if marker.tag == "mprescripts" => MergeAction::Join {
                outer_is_pre,
                missing_post,
            },
            [_, sub, sup, marker, _, _] if !outer_is_pre && marker.tag == "mprescripts" => {
                match post.tag.as_str() {
                    "msup" if sup.tag == "none" => MergeAction::Fill(2),
                    "msub" if sub.tag == "none" => MergeAction::Fill(1),
                    _ => return None,
                }
            }
            _ => return None,
        };
        let merge = ScriptMerge { wrapped, action };
        merge.apply(
            &mut self.children,
            |child| child.children,
            || Self::new("none"),
        );
        self.tag = "mmultiscripts".into();
        Some(merge)
    }
}

impl ScriptMerge {
    /// Move children into base, post-sub, post-sup, marker, pre-sub, pre-sup order.
    pub(crate) fn apply<T>(
        &self,
        outer: &mut Vec<T>,
        children: impl Fn(T) -> Vec<T>,
        none: impl FnOnce() -> T,
    ) {
        let mut inner = children(outer.remove(0));
        if self.wrapped {
            inner = children(inner.remove(0));
        }
        match self.action {
            MergeAction::Fill(slot) => inner[slot] = outer.remove(0),
            MergeAction::Join {
                outer_is_pre,
                missing_post,
            } => {
                if outer_is_pre {
                    inner.append(outer);
                } else {
                    inner.splice(1..1, outer.drain(..));
                }
                if let Some(index) = missing_post {
                    inner.insert(index, none());
                }
            }
        }
        *outer = inner;
    }
}

enum MergeAction {
    Join {
        outer_is_pre: bool,
        missing_post: Option<usize>,
    },
    Fill(usize),
}
