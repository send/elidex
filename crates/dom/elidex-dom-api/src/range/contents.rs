//! DOM §5.6, extract and clone the contents of a live range.
use super::containment::{boundary_after_removal, contained_roots, resolve, Span};
use super::mutation::invalid_range;
use super::LiveRangeRef;
use crate::node_methods::clone_node_with_shadow_honor;
use elidex_ecs::{CommentData, EcsDom, Entity, NodeKind, TextContent};
use elidex_plugin::DomString;
use elidex_script_session::{
    apply_insertion, apply_replace_data, DomApiError, DomApiErrorKind, MutationRecord,
};

type Result<T> = std::result::Result<T, DomApiError>;

#[derive(PartialEq)]
enum Mode {
    Clone,
    Extract,
}

struct Output<'a> {
    dom: &'a mut EcsDom,
    records: &'a mut Vec<MutationRecord>,
    mode: Mode,
}

struct Cut {
    source: Entity,
    from: usize,
    old: DomString,
    data: DomString,
}

fn cut(
    dom: &EcsDom,
    source: Entity,
    from: usize,
    to: Option<usize>,
    collapsed: bool,
) -> Result<Option<Cut>> {
    let kind = dom.node_kind(source).ok_or_else(invalid_range)?;
    match kind {
        NodeKind::ProcessingInstruction => {
            return Err(DomApiError {
                kind: DomApiErrorKind::NotSupportedError,
                message: "ProcessingInstruction endpoints are unsupported".into(),
            })
        }
        NodeKind::Text | NodeKind::CdataSection | NodeKind::Comment => {}
        _ => return Ok(None),
    }
    // get_char_data accepts either component. The cloner follows the node kind.
    let text = dom.world().get::<&TextContent>(source).is_ok();
    let comment = dom.world().get::<&CommentData>(source).is_ok();
    if text == comment || comment != (kind == NodeKind::Comment) {
        return Err(invalid_range());
    }
    if collapsed {
        return Ok(None);
    }
    let old = crate::char_data::get_char_data(source, dom)?;
    let data = old
        .slice(from..to.unwrap_or(old.len()))
        .ok_or_else(invalid_range)?;
    Ok(Some(Cut {
        source,
        from,
        old,
        data,
    }))
}

impl LiveRangeRef {
    /// DOM §5.6 cloneContents. The source and its boundaries stay in place.
    ///
    /// # Errors
    /// Rejects invalid intervals, PI endpoints, contained doctypes and failed
    /// tree edits. The buffer retains completed mutations even on error.
    pub fn clone_contents(
        &self,
        dom: &mut EcsDom,
        records: &mut Vec<MutationRecord>,
    ) -> Result<Entity> {
        Output {
            dom,
            records,
            mode: Mode::Clone,
        }
        .run(self)
    }

    /// DOM §5.6 extractContents. Move contained nodes and copy partial ancestors.
    ///
    /// # Errors
    /// As for [`Self::clone_contents`]. Completed moves are not rolled back.
    pub fn extract_contents(
        &self,
        dom: &mut EcsDom,
        records: &mut Vec<MutationRecord>,
    ) -> Result<Entity> {
        Output {
            dom,
            records,
            mode: Mode::Extract,
        }
        .run(self)
    }
}

impl Output<'_> {
    fn run(&mut self, live: &LiveRangeRef) -> Result<Entity> {
        let range = live.read(self.dom).ok_or_else(invalid_range)?;
        let resolved = resolve((&range).into(), self.dom).ok_or_else(invalid_range)?;
        let (start, from) = resolved.bounds.start;
        let (end, to) = resolved.bounds.end;
        let collapsed = resolved.bounds.start == resolved.bounds.end;
        let first = cut(
            self.dom,
            start,
            from,
            (start == end).then_some(to),
            collapsed,
        )?;
        let last = if start == end {
            None
        } else {
            cut(self.dom, end, 0, Some(to), false)?
        };
        let roots = contained_roots(&resolved);
        // Step 11 in both algorithms. Do not publish the collapse on rejection.
        if roots
            .iter()
            .any(|&n| self.dom.node_kind(n) == Some(NodeKind::DocumentType))
        {
            return Err(DomApiError {
                kind: DomApiErrorKind::HierarchyRequestError,
                message: "Range contains a document type".into(),
            });
        }
        let fragment = self.fragment(start);
        if collapsed {
            return Ok(fragment);
        }
        if start == end {
            if let Some(cut) = first {
                self.data(fragment, cut)?;
                return Ok(fragment);
            }
        }
        // Extract 12–15. Same-data replacement above adjusts its own endpoints.
        if self.mode == Mode::Extract {
            let (node, offset) = boundary_after_removal(&resolved);
            live.set_start_and_end(node, offset);
        }
        self.side(fragment, &resolved.first, roots, first, Some(start))?;
        self.middle(fragment, &resolved.partition.contained)?;
        self.side(fragment, &resolved.last, roots, last, None)?;
        Ok(fragment)
    }

    fn fragment(&mut self, start: Entity) -> Entity {
        let owner = self.dom.node_document_for_new_nodes(start);
        self.dom.create_document_fragment_with_owner(owner)
    }

    fn append(&mut self, parent: Entity, child: Entity) -> Result<()> {
        let (ok, records) = apply_insertion(self.dom, parent, child, None);
        self.records.extend(records);
        ok.then_some(()).ok_or_else(invalid_range)
    }

    fn copy(&mut self, source: Entity, deep: bool) -> Result<Entity> {
        clone_node_with_shadow_honor(source, self.dom, deep).ok_or_else(invalid_range)
    }

    // Extract 4, 16, 19 / clone 4, 12, 15. Even an empty cut contributes
    // a copy and extract performs the zero-count source replacement.
    fn data(&mut self, fragment: Entity, cut: Cut) -> Result<()> {
        let copy = self.copy(cut.source, false)?;
        let len = cut.data.len();
        // The new copy is still private. Its initialization record is discarded.
        apply_replace_data(
            self.dom,
            copy,
            0,
            cut.old.len(),
            &cut.data,
            DomString::default(),
        )
        .ok_or_else(invalid_range)?;
        self.append(fragment, copy)?;
        if self.mode == Mode::Extract {
            let record = apply_replace_data(
                self.dom,
                cut.source,
                cut.from,
                len,
                &DomString::default(),
                cut.old,
            )
            .ok_or_else(invalid_range)?;
            self.records.push(record);
        }
        Ok(())
    }

    // Extract 18 / clone 14.
    fn middle(&mut self, fragment: Entity, roots: &[Entity]) -> Result<()> {
        for &source in roots {
            let node = if self.mode == Mode::Clone {
                self.copy(source, true)?
            } else {
                source
            };
            self.append(fragment, node)?;
        }
        Ok(())
    }

    // Extract 17, 20 / clone 13, 16. Below the common ancestor each
    // level has only one partial child. Prefix siblings precede descent,
    // suffix siblings follow it. Transfer the completed batch on return.
    fn side(
        &mut self,
        mut fragment: Entity,
        spans: &[Span],
        roots: &[Entity],
        data: Option<Cut>,
        start: Option<Entity>,
    ) -> Result<()> {
        let mut stack = Vec::new();
        for span in spans {
            let wrapper = self.copy(span.source, false)?;
            self.append(fragment, wrapper)?;
            fragment = self.fragment(start.unwrap_or(span.source));
            let children = &roots[span.children.clone()];
            if start.is_none() {
                self.middle(fragment, children)?;
            }
            stack.push((wrapper, fragment, children));
        }
        if let Some(cut) = data {
            self.data(fragment, cut)?;
        }
        for (wrapper, subfragment, children) in stack.into_iter().rev() {
            if start.is_some() {
                self.middle(subfragment, children)?;
            }
            self.append(wrapper, subfragment)?;
        }
        Ok(())
    }
}
