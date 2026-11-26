//! Math AST produced by the parser and consumed by layout.

/// TeX atom classes; they drive inter-atom spacing.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AtomClass {
    Ord,
    Op,
    Bin,
    Rel,
    Open,
    Close,
    Punct,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Node {
    Symbol {
        ch: char,
        class: AtomClass,
    },
    /// Explicit horizontal space, in em (at the current style's scale).
    Space(f32),
    /// A sequence of nodes; also what a `{...}` group parses to.
    Row(Vec<Node>),
    Scripts {
        base: Box<Node>,
        sup: Option<Box<Node>>,
        sub: Option<Box<Node>>,
    },
    Frac {
        num: Box<Node>,
        den: Box<Node>,
    },
    Sqrt(Box<Node>),
}

impl Node {
    /// The atom class used for spacing, or `None` for nodes that do not take
    /// part in inter-atom spacing (explicit spaces).
    pub fn class(&self) -> Option<AtomClass> {
        match self {
            Node::Symbol { class, .. } => Some(*class),
            Node::Space(_) => None,
            Node::Scripts { base, .. } => base.class(),
            // In TeX a braced group is an Ord atom; fractions/radicals are close enough to Ord.
            Node::Row(_) | Node::Frac { .. } | Node::Sqrt(_) => Some(AtomClass::Ord),
        }
    }
}
