//! A small LaTeX math parser.
//!
//! Supported today: literal characters, `{...}` groups, `^` / `_`, `\frac`,
//! `\sqrt`, spacing commands and the symbol table in [`crate::symbols`].

use crate::ast::Node;
use crate::error::Error;
use crate::symbols;

pub fn parse(src: &str) -> Result<Node, Error> {
    let mut p = Parser { src, pos: 0 };
    let items = p.parse_row(false)?;
    Ok(Node::Row(items))
}

struct Parser<'a> {
    src: &'a str,
    pos: usize,
}

impl<'a> Parser<'a> {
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

    /// Parses a sequence of atoms until end of input, or until the matching
    /// `}` when `in_group` is set (the `}` is consumed).
    fn parse_row(&mut self, in_group: bool) -> Result<Vec<Node>, Error> {
        let mut items: Vec<Node> = Vec::new();
        loop {
            self.skip_ws();
            let at = self.pos;
            match self.peek() {
                None if in_group => return Err(Error::parse("unclosed group: expected '}'", at)),
                None => return Ok(items),
                Some('}') if in_group => {
                    self.bump();
                    return Ok(items);
                }
                Some('}') => return Err(Error::parse("unexpected '}'", at)),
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
            Some('{') => Ok(Node::Row(self.parse_row(true)?)),
            Some('\\') => self.parse_command(start),
            Some(c @ ('}' | '^' | '_')) => Err(Error::parse(format!("unexpected '{c}'"), start)),
            Some(c) => {
                let (ch, class) = symbols::classify_char(c);
                Ok(Node::Symbol { ch, class })
            }
        }
    }

    fn parse_command(&mut self, start: usize) -> Result<Node, Error> {
        let src = self.src;
        let name_start = self.pos;
        while self.peek().is_some_and(|c| c.is_ascii_alphabetic()) {
            self.bump();
        }
        if self.pos == name_start {
            // Control symbol such as `\,` or `\{`.
            if self.bump().is_none() {
                return Err(Error::parse("expected a command name after '\\'", start));
            }
        }
        let name = &src[name_start..self.pos];

        match name {
            "frac" => {
                let num = Box::new(self.parse_atom()?);
                let den = Box::new(self.parse_atom()?);
                Ok(Node::Frac { num, den })
            }
            "sqrt" => Ok(Node::Sqrt(Box::new(self.parse_atom()?))),
            _ => {
                if let Some(em) = symbols::space_command(name) {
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
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ast::AtomClass;

    fn sym(ch: char, class: AtomClass) -> Node {
        Node::Symbol { ch, class }
    }

    #[test]
    fn parses_scripts_in_either_order() {
        let a = parse("x_1^2").unwrap();
        let b = parse("x^2_1").unwrap();
        assert_eq!(a, b);
        let Node::Row(items) = a else { panic!() };
        assert!(matches!(
            &items[0],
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
        let Node::Row(items) = parse(r"\frac12").unwrap() else {
            panic!()
        };
        assert_eq!(
            items[0],
            Node::Frac {
                num: Box::new(sym('1', AtomClass::Ord)),
                den: Box::new(sym('2', AtomClass::Ord)),
            }
        );
    }

    #[test]
    fn maps_minus_and_commands() {
        let Node::Row(items) = parse(r"a - \alpha \leq b").unwrap() else {
            panic!()
        };
        assert_eq!(items[1], sym('\u{2212}', AtomClass::Bin));
        assert_eq!(items[0], sym('\u{1D44E}', AtomClass::Ord), "math italic a");
        assert_eq!(
            items[2],
            sym('\u{1D6FC}', AtomClass::Ord),
            "math italic alpha"
        );
        assert_eq!(items[3], sym('≤', AtomClass::Rel));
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
    }
}
