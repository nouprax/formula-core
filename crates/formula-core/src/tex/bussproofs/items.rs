//! MathJax's `bussproofs/BussproofsItems.ts`.

use crate::ast::{Node, Span};
use crate::stack_item_basics;
use crate::tex::node_factory;
use crate::tex::parse_options::ParseOptions;
use crate::tex::stack::{Stack, Suspended};
use crate::tex::stack_item::{BaseItem, Check, EnvList, Pushed, StackItem};
use crate::tex::tex_error::TexError;

/// `ProofTreeItem`: a `prooftree` environment. Its nodes are the proofs
/// built so far, which the proof commands push and pop (axioms,
/// [`Node::Inference`]s); the properties `line`, `currentLine`,
/// `rootAtTop`, `left` and `right` are the settings for the next
/// inference. Any other item pushed onto it goes onto a stack of its own
/// (`innerStack`), whose result is set before the tree.
#[derive(Default)]
pub(crate) struct ProofTreeItem {
    base: BaseItem,
    /// How deep each proof among the nodes is, in inferences (not
    /// MathJax's: the proofs nest no deeper than the parser's bound).
    pub depths: Vec<usize>,
    /// `innerStack` (made when first used: MathJax's is made with the
    /// item).
    inner: Option<Suspended>,
}

impl ProofTreeItem {
    /// `toMml` (taking the item's nodes): the proofs, as a [`Node::ProofTree`], after what the inner
    /// stack has, if anything.
    fn take_mml(&mut self, options: &ParseOptions) -> Result<Node, TexError> {
        let tree = Node::ProofTree(self.base.take_nodes(), Span::NONE);
        let Some(saved) = self.inner.take() else {
            return Ok(tree);
        };
        let mut stack = Stack::resume(options, saved);
        if stack
            .top(1)
            .is_some_and(|start| start.is_kind("start") && start.size() == 0)
        {
            return Ok(tree);
        }
        stack.push(options.item_factory().create("stop"))?;
        let nodes = stack
            .top_mut(1)
            .map_or(Vec::new(), |top| top.base_mut().take_nodes());
        let prefix = node_factory::to_mml_inferred(nodes, false).into_node();
        Ok(Node::Row(vec![prefix, tree], Span::NONE))
    }
}

impl StackItem for ProofTreeItem {
    stack_item_basics!("proofTree");

    fn check_item(
        &mut self,
        item: &mut dyn StackItem,
        options: &ParseOptions,
    ) -> Result<Check, TexError> {
        if item.is_kind("end") && item.get_name() == "prooftree" {
            let mut node = self.take_mml(options)?;
            // From `\begin{prooftree}` to `\end{prooftree}`.
            *node.span_mut() = self.base.span.union(item.base().span);
            return Ok(Check::replace(vec![Pushed::Node(node), Pushed::Item]));
        }
        if item.is_kind("stop") {
            return Err(TexError::new(
                "EnvMissingEnd",
                "Missing \\end{%1}",
                &[&self.get_name()],
            ));
        }
        // `this.innerStack.Push(item)`, in `keep`.
        Ok(Check::KEEP)
    }

    fn keep(&mut self, item: Box<dyn StackItem>, options: &ParseOptions) -> Result<(), TexError> {
        let mut stack = match self.inner.take() {
            Some(saved) => Stack::resume(options, saved),
            None => Stack::new(options, Some(EnvList::new()), true),
        };
        let pushed = stack.push(item);
        self.inner = Some(stack.suspend());
        pushed
    }
}
