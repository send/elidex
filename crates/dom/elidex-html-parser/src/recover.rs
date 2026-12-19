//! Running html5ever, and noticing which script elements ended.
//!
//! The finished tree does not tell whether a script element got to its end tag,
//! nor in which order the end tags came: foster parenting and declarative
//! shadow roots move nodes, and SVG scripts nest. html5ever reports the end of
//! an HTML script; for an SVG script it only pops the element.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

use elidex_ecs::{EcsDom, Entity};
use elidex_html_parser_strict::ParsedScripts;
use html5ever::buffer_queue::BufferQueue;
use html5ever::interface::Tracer;
use html5ever::tendril::StrTendril;
use html5ever::tokenizer::{
    Tag, TagKind, Token, TokenSink, TokenSinkResult, Tokenizer, TokenizerOpts,
};
use html5ever::tree_builder::TreeBuilder;
use html5ever::{ParseOpts, TokenizerResult};
use markup5ever_rcdom::{Handle, Node, RcDom};

/// The tree html5ever built, and the elements whose own `</script>` (or
/// self-closing start tag) ended them, in that order.
pub(crate) struct Tree {
    pub(crate) rc_dom: RcDom,
    ended_scripts: Vec<Handle>,
}

/// One run of html5ever.
pub(crate) struct Recovery {
    tokenizer: Tokenizer<ScriptEnds>,
    input: BufferQueue,
}

impl Recovery {
    pub(crate) fn document(opts: ParseOpts) -> Self {
        let tree_builder = TreeBuilder::new(RcDom::default(), opts.tree_builder);
        Self::new(tree_builder, opts.tokenizer)
    }

    /// `context` and `form` are elements of `sink`.
    pub(crate) fn fragment(
        sink: RcDom,
        opts: ParseOpts,
        context: Handle,
        scripting: bool,
        form: Option<Handle>,
    ) -> Self {
        let tree_builder = TreeBuilder::new_for_fragment(sink, context, form, opts.tree_builder);
        let initial_state = Some(tree_builder.tokenizer_state_for_context_elem(scripting));
        Self::new(
            tree_builder,
            TokenizerOpts {
                initial_state,
                ..opts.tokenizer
            },
        )
    }

    fn new(tree_builder: TreeBuilder<Handle, RcDom>, opts: TokenizerOpts) -> Self {
        let sink = ScriptEnds {
            tree_builder,
            ended: RefCell::default(),
        };
        Self {
            tokenizer: Tokenizer::new(sink, opts),
            input: BufferQueue::default(),
        }
    }

    pub(crate) fn feed(&self, text: StrTendril) {
        self.input.push_back(text);
        while !matches!(self.tokenizer.feed(&self.input), TokenizerResult::Done) {}
    }

    pub(crate) fn finish(self) -> Tree {
        self.tokenizer.end();
        let ScriptEnds {
            tree_builder,
            ended,
        } = self.tokenizer.sink;
        Tree {
            rc_dom: tree_builder.sink,
            ended_scripts: ended.into_inner(),
        }
    }

    /// Parse all of `text`.
    pub(crate) fn one(self, text: &str) -> Tree {
        self.feed(text.into());
        self.finish()
    }
}

/// html5ever's tree builder, watched for the ends of script elements.
struct ScriptEnds {
    tree_builder: TreeBuilder<Handle, RcDom>,
    ended: RefCell<Vec<Handle>>,
}

impl ScriptEnds {
    /// The handles html5ever keeps: the stack of open elements in its order,
    /// the active formatting elements, the head and form pointers, and the
    /// context element.
    ///
    /// `</script>` changes only the stack. In foreign content it pops
    /// elements or is processed as in HTML content; there it closes a script
    /// in the "text" mode, and elsewhere no HTML script can be open, so it is
    /// ignored after popping at most a `colgroup`. None of these steps
    /// touches the formatting elements or the pointers.
    fn open_handles(&self) -> Vec<Handle> {
        #[derive(Default)]
        struct Collect(RefCell<Vec<Handle>>);
        impl Tracer for Collect {
            type Handle = Handle;
            fn trace_handle(&self, node: &Handle) {
                self.0.borrow_mut().push(node.clone());
            }
        }
        let collect = Collect::default();
        self.tree_builder.trace_handles(&collect);
        collect.0.into_inner()
    }

    /// Process `</script>`. If it pops exactly one element, that was the
    /// current node and this is its own end tag. An SVG script with open
    /// children is popped together with them and has not ended
    /// (HTML §13.2.6.5, an end tag "script" against "any other end tag").
    fn script_end_tag(&self, token: Token, line_number: u64) -> TokenSinkResult<Handle> {
        let before = self.open_handles();
        let result = self.tree_builder.process_token(token, line_number);
        if let TokenSinkResult::Script(script) = &result {
            self.ended.borrow_mut().push(script.clone());
            return result;
        }
        let after = self.open_handles();
        if before.len() == after.len() + 1 {
            let popped = before
                .iter()
                .zip(&after)
                .position(|(before, after)| !Rc::ptr_eq(before, after))
                .unwrap_or(after.len());
            self.ended.borrow_mut().push(before[popped].clone());
        }
        result
    }
}

impl TokenSink for ScriptEnds {
    type Handle = Handle;

    fn process_token(&self, token: Token, line_number: u64) -> TokenSinkResult<Handle> {
        let tag = match &token {
            Token::TagToken(tag) if &*tag.name == "script" => tag,
            _ => return self.tree_builder.process_token(token, line_number),
        };
        if tag.kind == TagKind::EndTag {
            return self.script_end_tag(token, line_number);
        }
        // A self-closing SVG script acts as a start tag and its end tag.
        if !tag.self_closing || !self.adjusted_current_node_present_but_not_in_html_namespace() {
            return self.tree_builder.process_token(token, line_number);
        }
        let start = Tag {
            self_closing: false,
            ..tag.clone()
        };
        let end = Tag {
            kind: TagKind::EndTag,
            name: tag.name.clone(),
            self_closing: false,
            attrs: Vec::new(),
            had_duplicate_attributes: false,
        };
        let open = self.open_handles().len();
        let result = self
            .tree_builder
            .process_token(Token::TagToken(start), line_number);
        // At an integration point it was an HTML script, which is now open.
        if !matches!(result, TokenSinkResult::Continue) || self.open_handles().len() <= open {
            return result;
        }
        self.script_end_tag(Token::TagToken(end), line_number)
    }

    fn end(&self) {
        self.tree_builder.end();
    }

    fn adjusted_current_node_present_but_not_in_html_namespace(&self) -> bool {
        self.tree_builder
            .adjusted_current_node_present_but_not_in_html_namespace()
    }
}

/// The entities of the script elements converted so far.
#[derive(Default)]
pub(crate) struct ConvertedScripts(HashMap<*const Node, Entity>);

impl ConvertedScripts {
    /// Record that `handle` became the element `entity`.
    pub(crate) fn converted(&mut self, dom: &EcsDom, handle: &Handle, entity: Entity) {
        if dom.has_tag(entity, "script") {
            self.0.insert(Rc::as_ptr(handle), entity);
        }
    }

    /// Hand the converted scripts of `tree` to `parsed`.
    pub(crate) fn report(mut self, tree: &Tree, dom: &mut EcsDom, parsed: &mut ParsedScripts) {
        for &element in self.0.values() {
            parsed.element_created(dom, element);
        }
        for script in &tree.ended_scripts {
            if let Some(element) = self.0.remove(&Rc::as_ptr(script)) {
                parsed.element_ended(dom, element);
            }
        }
        for element in self.0.into_values() {
            parsed.cut_off(dom, element);
        }
    }
}
