//! Math AST produced by the parser and consumed by layout.

/// TeX atom classes; they drive inter-atom spacing (TeXbook chapter 18).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AtomClass {
    Ord,
    Op,
    Bin,
    Rel,
    Open,
    Close,
    Punct,
    /// Fractions and `\left ... \right` groups.
    Inner,
}

/// The operator of a [`Node::Operator`].
#[derive(Debug, Clone, PartialEq)]
pub enum Operator {
    /// A large operator symbol such as `∑` or `∫`.
    Large(char),
    /// An operator name set in upright letters, such as `lim` or `sin`.
    Name(String),
}

/// Where the scripts of an operator go.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Limits {
    /// Above and below in display style, at the side otherwise (`\sum`, `\lim`).
    Display,
    /// Always above and below (`\limits`).
    Always,
    /// Always at the side (`\nolimits`, and the default for `\int`, `\sin`).
    Never,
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
    /// A large operator (`\sum`, `\int`) or an operator name (`\lim`, `\sin`).
    Operator {
        op: Operator,
        limits: Limits,
    },
    /// `\left( ... \right)`: delimiters stretched to the height of `body`.
    /// `None` is the null delimiter `.`.
    Delimited {
        open: Option<char>,
        body: Vec<Node>,
        close: Option<char>,
    },
    /// `\big(` and friends: a delimiter of a fixed total height, in em.
    SizedDelimiter {
        delim: Option<char>,
        height: f32,
        class: AtomClass,
    },
}

impl Node {
    /// The atom class used for spacing, or `None` for nodes that do not take
    /// part in inter-atom spacing (explicit spaces).
    pub fn class(&self) -> Option<AtomClass> {
        match self {
            Node::Symbol { class, .. } | Node::SizedDelimiter { class, .. } => Some(*class),
            Node::Space(_) => None,
            Node::Scripts { base, .. } => base.class(),
            Node::Operator { .. } => Some(AtomClass::Op),
            Node::Frac { .. } | Node::Delimited { .. } => Some(AtomClass::Inner),
            // In TeX a braced group is an Ord atom, and so is a radical.
            Node::Row(_) | Node::Sqrt(_) => Some(AtomClass::Ord),
        }
    }
}
