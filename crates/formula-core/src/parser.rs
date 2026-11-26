//! A LaTeX math parser.
//!
//! Supported: literal characters, `{...}` groups, `^` / `_`, `\frac`,
//! `\sqrt`, `\left ... \right`, `\big`-style delimiters, large operators
//! with `\limits` / `\nolimits`, operator names (`\lim`, `\sin`,
//! `\operatorname`), spacing commands and the symbol tables in
//! [`crate::symbols`].

use crate::ast::{AtomClass, Limits, Node, Operator};
use crate::error::Error;
use crate::symbols;

pub fn parse(src: &str) -> Result<Node, Error> {
    let mut p = Parser { src, pos: 0 };
    let items = p.parse_row(End::Input)?;
    Ok(Node::Row(items))
}

/// What terminates a row.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum End {
    /// End of input.
    Input,
    /// A `}` closing a group (consumed).
    Brace,
    /// A `\right` closing a `\left` (not consumed).
    Right,
}

struct Parser<'a> {
    src: &'a str,
    pos: usize,
}

impl Parser<'_> {
    fn peek(&self) -> Option<char> {
        self.src[self.pos..].chars().next()
    }

    fn bump(&mut self) -> Option<char> {
        let c = self.peek()?;
        self.pos += c.len_utf8();
        Some(c)
    }

    fn skip_ws(&mut self) {
        while self.peek().is_some_and(char::is_whitespace) {
            self.bump();
        }
    }

    /// Whether the input continues with the control word `\name`.
    fn at_command(&self, name: &str) -> bool {
        let rest = &self.src[self.pos..];
        rest.strip_prefix('\\')
            .and_then(|r| r.strip_prefix(name))
            .is_some_and(|after| !after.starts_with(|c: char| c.is_ascii_alphabetic()))
    }

    fn eat_command(&mut self, name: &str) -> bool {
        let found = self.at_command(name);
        if found {
            self.pos += 1 + name.len();
        }
        found
    }

    /// Parses a sequence of atoms up to `end`.
    fn parse_row(&mut self, end: End) -> Result<Vec<Node>, Error> {
        let mut items: Vec<Node> = Vec::new();
        loop {
            self.skip_ws();
            let at = self.pos;
            match self.peek() {
                None => {
                    return match end {
                        End::Input => Ok(items),
                        End::Brace => Err(Error::parse("unclosed group: expected '}'", at)),
                        End::Right => Err(Error::parse(r"missing \right", at)),
                    };
                }
                Some('}') if end == End::Brace => {
                    self.bump();
                    return Ok(items);
                }
                Some('}') => return Err(Error::parse("unexpected '}'", at)),
                Some('\\') if self.at_command("right") => {
                    return match end {
                        End::Right => Ok(items),
                        _ => Err(Error::parse(r"\right without a matching \left", at)),
                    };
                }
                Some('\\') if self.at_command("limits") || self.at_command("nolimits") => {
                    let limits = if self.eat_command("limits") {
                        Limits::Always
                    } else {
                        self.eat_command("nolimits");
                        Limits::Never
                    };
                    // As in TeX, the modifier applies to the last operator
                    // even if scripts are already attached (`\int_0\limits^1`).
                    let last = match items.last_mut() {
                        Some(Node::Scripts { base, .. }) => Some(base.as_mut()),
                        other => other,
                    };
                    match last {
                        Some(Node::Operator { limits: l, .. }) => *l = limits,
                        _ => {
                            return Err(Error::parse(
                                r"\limits and \nolimits must follow an operator",
                                at,
                            ));
                        }
                    }
                }
                Some(c @ ('^' | '_')) => {
                    self.bump();
                    let arg = Box::new(self.parse_atom()?);
                    let base = items.pop().unwrap_or(Node::Row(Vec::new()));
                    let (base, mut sup, mut sub) = match base {
                        Node::Scripts { base, sup, sub } => (base, sup, sub),
                        other => (Box::new(other), None, None),
                    };
                    let (slot, what) = if c == '^' {
                        (&mut sup, "superscript")
                    } else {
                        (&mut sub, "subscript")
                    };
                    if slot.is_some() {
                        return Err(Error::parse(format!("double {what}"), at));
                    }
                    *slot = Some(arg);
                    items.push(Node::Scripts { base, sup, sub });
                }
                Some(_) => items.push(self.parse_atom()?),
            }
        }
    }

    /// Parses one atom: a character, a group, or a command with its arguments.
    fn parse_atom(&mut self) -> Result<Node, Error> {
        self.skip_ws();
        let start = self.pos;
        match self.bump() {
            None => Err(Error::parse("expected an argument", start)),
            Some('{') => Ok(Node::Row(self.parse_row(End::Brace)?)),
            Some('\\') => self.parse_command(start),
            Some(c @ ('}' | '^' | '_')) => Err(Error::parse(format!("unexpected '{c}'"), start)),
            Some(c) => {
                let (ch, class) = symbols::classify_char(c);
                Ok(Node::Symbol { ch, class })
            }
        }
    }

    /// Reads a command name after `\`: a run of letters, or one other character.
    fn command_name(&mut self, start: usize) -> Result<&str, Error> {
        let src = self.src;
        let name_start = self.pos;
        while self.peek().is_some_and(|c| c.is_ascii_alphabetic()) {
            self.bump();
        }
        if self.pos == name_start && self.bump().is_none() {
            return Err(Error::parse("expected a command name after '\\'", start));
        }
        Ok(&src[name_start..self.pos])
    }

    fn parse_command(&mut self, start: usize) -> Result<Node, Error> {
        let name = self.command_name(start)?;
        match name {
            "frac" => {
                let num = Box::new(self.parse_atom()?);
                let den = Box::new(self.parse_atom()?);
                Ok(Node::Frac { num, den })
            }
            "sqrt" => Ok(Node::Sqrt(Box::new(self.parse_atom()?))),
            "left" => {
                let open = self.parse_delimiter()?;
                let body = self.parse_row(End::Right)?;
                self.eat_command("right");
                let close = self.parse_delimiter()?;
                Ok(Node::Delimited { open, body, close })
            }
            "operatorname" => {
                let limits = if self.peek() == Some('*') {
                    self.bump();
                    Limits::Display
                } else {
                    Limits::Never
                };
                let name = self.parse_text_arg()?;
                Ok(Node::Operator {
                    op: Operator::Name(name),
                    limits,
                })
            }
            _ => {
                if let Some((height, class)) = big_delimiter(name) {
                    let delim = self.parse_delimiter()?;
                    Ok(Node::SizedDelimiter {
                        delim,
                        height,
                        class,
                    })
                } else if let Some((ch, limits)) = symbols::large_operator(name) {
                    Ok(Node::Operator {
                        op: Operator::Large(ch),
                        limits,
                    })
                } else if let Some(limits) = symbols::operator_name(name) {
                    Ok(Node::Operator {
                        op: Operator::Name(name.to_string()),
                        limits,
                    })
                } else if let Some(em) = symbols::space_command(name) {
                    Ok(Node::Space(em))
                } else if let Some((ch, class)) = symbols::symbol_command(name) {
                    let ch = symbols::math_italic(ch);
                    Ok(Node::Symbol { ch, class })
                } else {
                    Err(Error::parse(format!("unknown command '\\{name}'"), start))
                }
            }
        }
    }

    /// Parses the delimiter after `\left`, `\right` or `\big`. `None` is `.`.
    fn parse_delimiter(&mut self) -> Result<Option<char>, Error> {
        self.skip_ws();
        let start = self.pos;
        match self.bump() {
            None => Err(Error::parse("expected a delimiter", start)),
            Some('\\') => {
                let name = self.command_name(start)?;
                symbols::delimiter_command(name)
                    .map(Some)
                    .ok_or_else(|| Error::parse(format!("'\\{name}' is not a delimiter"), start))
            }
            Some(c) => symbols::delimiter_char(c)
                .ok_or_else(|| Error::parse(format!("'{c}' is not a delimiter"), start)),
        }
    }

    /// Parses a `{...}` argument as plain text (no nesting), e.g. for `\operatorname`.
    fn parse_text_arg(&mut self) -> Result<String, Error> {
        self.skip_ws();
        let start = self.pos;
        if self.bump() != Some('{') {
            return Err(Error::parse("expected '{'", start));
        }
        let text_start = self.pos;
        while let Some(c) = self.bump() {
            if c == '}' {
                return Ok(self.src[text_start..self.pos - 1].trim().to_string());
            }
        }
        Err(Error::parse("unclosed group: expected '}'", self.pos))
    }
}

/// `\big` and friends: total delimiter height in em, and the atom class the
/// `l` / `r` / `m` suffix selects.
fn big_delimiter(name: &str) -> Option<(f32, AtomClass)> {
    let (size, class) = match name.as_bytes().last() {
        Some(b'l') if name.len() > 3 => (&name[..name.len() - 1], AtomClass::Open),
        Some(b'r') => (&name[..name.len() - 1], AtomClass::Close),
        Some(b'm') => (&name[..name.len() - 1], AtomClass::Rel),
        _ => (name, AtomClass::Ord),
    };
    // Heights as in amsmath / KaTeX: 1.2, 1.8, 2.4 and 3.0 em.
    let height = match size {
        "big" => 1.2,
        "Big" => 1.8,
        "bigg" => 2.4,
        "Bigg" => 3.0,
        _ => return None,
    };
    Some((height, class))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ast::AtomClass;

    fn sym(ch: char, class: AtomClass) -> Node {
        Node::Symbol { ch, class }
    }

    fn row(src: &str) -> Vec<Node> {
        let Node::Row(items) = parse(src).unwrap() else {
            panic!()
        };
        items
    }

    #[test]
    fn parses_scripts_in_either_order() {
        let a = parse("x_1^2").unwrap();
        let b = parse("x^2_1").unwrap();
        assert_eq!(a, b);
        assert!(matches!(
            &row("x_1^2")[0],
            Node::Scripts {
                sup: Some(_),
                sub: Some(_),
                ..
            }
        ));
    }

    #[test]
    fn group_can_take_its_own_superscript() {
        assert!(parse("{x^2}^3").is_ok());
        assert_eq!(parse("x^2^3"), Err(Error::parse("double superscript", 3)));
    }

    #[test]
    fn parses_frac_with_single_char_args() {
        assert_eq!(
            row(r"\frac12")[0],
            Node::Frac {
                num: Box::new(sym('1', AtomClass::Ord)),
                den: Box::new(sym('2', AtomClass::Ord)),
            }
        );
    }

    #[test]
    fn maps_minus_and_commands() {
        let items = row(r"a - \alpha \leq b");
        assert_eq!(items[0], sym('\u{1D44E}', AtomClass::Ord), "math italic a");
        assert_eq!(items[1], sym('\u{2212}', AtomClass::Bin));
        assert_eq!(
            items[2],
            sym('\u{1D6FC}', AtomClass::Ord),
            "math italic alpha"
        );
        assert_eq!(items[3], sym('≤', AtomClass::Rel));
    }

    #[test]
    fn parses_left_right_with_null_and_command_delimiters() {
        let items = row(r"\left( x \right. + \left\langle y \right\rVert");
        assert_eq!(
            items[0],
            Node::Delimited {
                open: Some('('),
                body: vec![sym('\u{1D465}', AtomClass::Ord)],
                close: None,
            }
        );
        assert!(matches!(
            &items[2],
            Node::Delimited {
                open: Some('⟨'),
                close: Some('‖'),
                ..
            }
        ));
    }

    #[test]
    fn nested_left_right_and_scripts_on_the_group() {
        let items = row(r"\left[ \left( a \right) \right]^2");
        let Node::Scripts { base, sup, .. } = &items[0] else {
            panic!("{items:?}")
        };
        assert!(sup.is_some());
        let Node::Delimited { body, .. } = base.as_ref() else {
            panic!()
        };
        assert!(matches!(
            body[0],
            Node::Delimited {
                open: Some('('),
                ..
            }
        ));
    }

    #[test]
    fn parses_big_delimiters_with_class_suffixes() {
        let items = row(r"\big( \Bigl[ \biggr] \Biggm|");
        let expect = [
            (Some('('), 1.2, AtomClass::Ord),
            (Some('['), 1.8, AtomClass::Open),
            (Some(']'), 2.4, AtomClass::Close),
            (Some('|'), 3.0, AtomClass::Rel),
        ];
        for (item, (delim, height, class)) in items.iter().zip(expect) {
            assert_eq!(
                *item,
                Node::SizedDelimiter {
                    delim,
                    height,
                    class
                }
            );
        }
    }

    #[test]
    fn parses_operators_and_limits_modifiers() {
        let items = row(
            r"\sum \int \int\limits \sum\nolimits \lim \sin \operatorname{tr} \operatorname*{argmax}",
        );
        let ops: Vec<(Operator, Limits)> = items
            .into_iter()
            .map(|n| match n {
                Node::Operator { op, limits } => (op, limits),
                other => panic!("{other:?}"),
            })
            .collect();
        use Limits::*;
        assert_eq!(
            ops,
            [
                (Operator::Large('∑'), Display),
                (Operator::Large('∫'), Never),
                (Operator::Large('∫'), Always),
                (Operator::Large('∑'), Never),
                (Operator::Name("lim".into()), Display),
                (Operator::Name("sin".into()), Never),
                (Operator::Name("tr".into()), Never),
                (Operator::Name("argmax".into()), Display),
            ]
        );
    }

    #[test]
    fn limits_modifiers_apply_after_scripts_too() {
        for src in [r"\int_0\limits^1", r"\int_0^1\limits", r"\int\limits_0^1"] {
            let items = row(src);
            assert_eq!(items.len(), 1, "{src}");
            let Node::Scripts { base, sup, sub } = &items[0] else {
                panic!("{src}: {items:?}")
            };
            assert!(sup.is_some() && sub.is_some(), "{src}");
            assert_eq!(
                **base,
                Node::Operator {
                    op: Operator::Large('∫'),
                    limits: Limits::Always
                },
                "{src}"
            );
        }
        let Node::Scripts { base, .. } = &row(r"\sum_{i=1}^n\nolimits")[0] else {
            panic!()
        };
        assert!(matches!(
            **base,
            Node::Operator {
                limits: Limits::Never,
                ..
            }
        ));
        assert_eq!(
            parse(r"x^2\limits"),
            Err(Error::parse(
                r"\limits and \nolimits must follow an operator",
                3
            ))
        );
    }

    #[test]
    fn limits_apply_before_scripts() {
        let items = row(r"\int\limits_a^b");
        let Node::Scripts { base, .. } = &items[0] else {
            panic!()
        };
        assert_eq!(
            **base,
            Node::Operator {
                op: Operator::Large('∫'),
                limits: Limits::Always
            }
        );
    }

    #[test]
    fn reports_errors_with_offsets() {
        assert_eq!(
            parse("{a"),
            Err(Error::parse("unclosed group: expected '}'", 2))
        );
        assert_eq!(parse("a}"), Err(Error::parse("unexpected '}'", 1)));
        assert_eq!(
            parse(r"\foo"),
            Err(Error::parse("unknown command '\\foo'", 0))
        );
        assert_eq!(
            parse(r"\frac{a}"),
            Err(Error::parse("expected an argument", 8))
        );
        assert_eq!(parse(r"\left( a"), Err(Error::parse(r"missing \right", 8)));
        assert_eq!(
            parse(r"a \right)"),
            Err(Error::parse(r"\right without a matching \left", 2))
        );
        assert_eq!(
            parse(r"\left x \right)"),
            Err(Error::parse("'x' is not a delimiter", 6))
        );
        assert_eq!(
            parse(r"\left\alpha \right)"),
            Err(Error::parse("'\\alpha' is not a delimiter", 5))
        );
        assert_eq!(
            parse(r"x\limits"),
            Err(Error::parse(
                r"\limits and \nolimits must follow an operator",
                1
            ))
        );
    }
}
