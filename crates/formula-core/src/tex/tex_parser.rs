//! MathJax's `TexParser.ts`: parses a string with the configured handlers
//! onto a stack of items.

use crate::ast::Span;
use std::rc::Rc;

use crate::ast::Node;

use super::map_handler::handler;
use super::node_factory::Mml;
use super::parse_options::ParseOptions;
use super::source::Source;
use super::stack::Stack;
use super::stack_item::{EnvList, EnvProp, StackItem};
use super::tex_error::TexError;
use super::token_map::Entry;
use super::types::{HandlerType, PResult, ParseResult};
use super::unit_util;
use crate::stack::Calls;
use crate::tex::regexp::re;

/// `TexParser`.
pub(crate) struct TexParser<'a> {
    pub stack: Stack<'a>,
    /// `i`: where the parser is in `string`, in bytes.
    pub i: usize,
    /// `currentCS`: the control sequence being parsed, for error messages.
    pub current_cs: String,
    pub(crate) save_i: usize,
    /// The span of the token being parsed (its first byte's), where the
    /// call that the nodes it makes come from starts.
    token_span: Span,
    string: Source,
    pub configuration: &'a ParseOptions,
    /// The stack of calls a parse of an argument goes on
    /// ([`crate::stack`]).
    pub calls: Calls,
    /// textmacros' `TextParser`: the parser parses text, with textmacros'
    /// handlers, and keeps what it makes here (its subclass's fields).
    pub text: Option<Box<super::textmacros::text_parser::TextState>>,
    /// Whether the parser has left the parsers running (`popParser`),
    /// which it does once: when its result is taken, or when it is dropped.
    released: bool,
}

/// JavaScript's `\s`: Unicode's white space and the byte-order mark.
pub(crate) fn is_space(c: char) -> bool {
    re!(r"\s").test_char(c)
}

impl<'a> TexParser<'a> {
    /// `new TexParser(string, env, configuration)`: parses `string`. An
    /// `isInner` setting in `env` says whether the parse is of a whole
    /// formula or of part of one (an argument; the default).
    pub(crate) async fn new(
        string: Source,
        env: EnvList,
        configuration: &'a ParseOptions,
        calls: Calls,
    ) -> Result<Self, TexError> {
        Self::new_parser(string, env, configuration, calls, None).await
    }

    /// textmacros' `new TextParser(text, env, configuration)`: parses text.
    pub(crate) async fn new_text(
        string: Source,
        env: EnvList,
        configuration: &'a ParseOptions,
        calls: Calls,
    ) -> Result<Self, TexError> {
        let state = Box::new(super::textmacros::text_parser::TextState::new());
        Self::new_parser(string, env, configuration, calls, Some(state)).await
    }

    async fn new_parser(
        string: Source,
        mut env: EnvList,
        configuration: &'a ParseOptions,
        calls: Calls,
        text: Option<Box<super::textmacros::text_parser::TextState>>,
    ) -> Result<Self, TexError> {
        let inner = match env.remove("isInner") {
            Some(EnvProp::Bool(b)) => b,
            Some(other) => other.truthy(),
            None => true,
        };
        if configuration.parser_too_deep(text.is_some()) {
            return Err(super::stack::too_deep());
        }
        configuration.push_parser(text.is_some());
        let stack = Stack::new(configuration, Some(env), inner);
        // `ENV`: the start item's environment, which the stack has again
        // at the end.
        let start_env = Rc::clone(stack.env());
        let mut parser = TexParser {
            stack,
            i: 0,
            current_cs: String::new(),
            save_i: 0,
            token_span: Span::NONE,
            string,
            configuration,
            calls,
            text,
            released: false,
        };
        let parsed = parser.parse_all().await;
        if let Err(mut e) = parsed {
            e.locate(parser.string.origin(parser.i.min(parser.string.len())));
            return Err(e);
        }
        let stop = parser.item_factory_create("stop");
        if let Err(mut e) = parser.push(stop) {
            e.locate(parser.string.origin(parser.string.len()));
            return Err(e);
        }
        parser.stack.set_env(start_env);
        Ok(parser)
    }

    /// `options`.
    pub(crate) fn options(&self) -> std::cell::Ref<'_, super::options::OptionList> {
        self.configuration.options()
    }

    /// `itemFactory.create(kind)`.
    pub(crate) fn item_factory_create(&self, kind: &str) -> Box<dyn StackItem> {
        self.configuration.item_factory().create(kind)
    }

    /// `string`.
    pub(crate) fn string(&self) -> &Source {
        &self.string
    }

    /// `string.slice(i)`: the text from `i` on, empty when `i` is past
    /// the end (as a control sequence at the end leaves it).
    pub(crate) fn rest(&self) -> &str {
        &self.string[self.at()..]
    }

    /// `parse(kind, input)`: has the handlers of `kind` parse `token`. A
    /// method that parses further is not run here but given back, a
    /// [`ParseResult::Deep`], for the caller to run
    /// ([`TexParser::parse_deep`] does both).
    pub(crate) fn parse(&mut self, kind: HandlerType, token: &str) -> PResult {
        let i = self.save_i;
        self.save_i = self.i
            - if kind == HandlerType::Character && token != "&" {
                token.len()
            } else {
                0
            };
        let handlers = self.handlers();
        let result = handler(&handlers, kind)
            .and_then(|h| h.parse_from(self, &handlers, kind, token, Some(0)));
        self.save_i = i;
        result
    }

    /// [`TexParser::parse`], and the call it gives run: the token's result.
    pub(crate) async fn parse_deep(&mut self, kind: HandlerType, token: &str) -> PResult {
        match self.parse(kind, token)? {
            ParseResult::Deep(call) => call.run(self, token).await,
            result => Ok(result),
        }
    }

    /// The handlers the parser parses with: textmacros' for text.
    fn handlers(&self) -> Rc<super::map_handler::SubHandlers> {
        match &self.text {
            Some(_) => self
                .configuration
                .text_handlers()
                .unwrap_or_else(|| self.configuration.handlers()),
            None => self.configuration.handlers(),
        }
    }

    /// `parse(kind, input)` with the math handlers (textmacros' `texParser`'s
    /// handlers, with this parser).
    pub(crate) async fn parse_math(&mut self, kind: HandlerType, token: &str) -> PResult {
        let handlers = self.configuration.handlers();
        match handler(&handlers, kind)?.parse_from(self, &handlers, kind, token, Some(0))? {
            ParseResult::Deep(call) => call.run(self, token).await,
            result => Ok(result),
        }
    }

    /// `lookup(kind, token)`.
    pub(crate) fn lookup(&self, kind: HandlerType, token: &str) -> Option<Entry> {
        self.handlers().get(kind)?.lookup(token)
    }

    /// `lookup(kind, token)` in the math handlers (textmacros' `texParser`).
    pub(crate) fn lookup_math(&self, kind: HandlerType, token: &str) -> Option<Entry> {
        self.configuration.handlers().get(kind)?.lookup(token)
    }

    /// `contains(kind, token)`.
    pub(crate) fn contains(&self, kind: HandlerType, token: &str) -> bool {
        self.handlers().get(kind).is_some_and(|h| h.contains(token))
    }

    /// `Parse`: parses the string, one character at a time.
    pub(crate) async fn parse_all(&mut self) -> Result<(), TexError> {
        while self.i < self.string.len() {
            self.token_span = self.string.byte_span(self.i);
            let c = self.get_code_point();
            self.i += c.len_utf8();
            let mut buf = [0; 4];
            let token = c.encode_utf8(&mut buf);
            if let ParseResult::Deep(call) = self.parse(HandlerType::Character, token)? {
                call.run(self, token).await?;
            }
        }
        Ok(())
    }

    /// `Push(item)`.
    pub(crate) fn push(&mut self, mut item: Box<dyn StackItem>) -> Result<(), TexError> {
        // `TextParser.Push`: what a macro makes is the text's; a style
        // item's switch (`\color`) applies to the rest of its group.
        if self.text.is_some() && !item.is_kind("stop") {
            self.save_text();
            if item.is_kind("style") {
                if let Some(super::stack_item::Prop::Node(switch)) =
                    item.base_mut().take_property("switch")
                {
                    self.push_text_node(switch);
                    if let Some(state) = self.text.as_mut() {
                        state.frames.last_mut().expect("a group").switched = true;
                    }
                }
                return Ok(());
            }
            if item.is_kind("mml") {
                for node in item.base_mut().take_nodes() {
                    self.push_text_node(node);
                }
            }
            return Ok(());
        }
        if self.text.is_some() {
            self.save_text();
        }
        let span = self.call_span();
        let base = item.base_mut();
        base.start_i = self.save_i;
        base.stop_i = self.i;
        base.span = span;
        self.stack.push(item)?;
        self.start_pending_entry()
    }

    /// Does the `StartEntry` an array item asked for when a cell ended
    /// (see [`ArrayItem::start_pending`](super::base::items::ArrayItem)).
    fn start_pending_entry(&mut self) -> Result<(), TexError> {
        use super::base::items::{ArrayItem, start_entry};
        let Some(array) = self
            .stack
            .top_mut(1)
            .and_then(|t| t.downcast_mut::<ArrayItem>())
            .filter(|a| a.start_pending)
        else {
            return Ok(());
        };
        array.start_pending = false;
        // A colorable array's first cell: it is open (for colortbl's
        // commands in arguments parsed apart).
        if array.color.is_some() && array.table.cells.is_empty() && array.row.is_empty() {
            use super::colortbl::configuration::Cells;
            self.configuration
                .formula_data("colortbl", Cells::default, |c| c.open += 1);
        }
        let mut state = std::mem::take(&mut array.entry);
        let result = start_entry(&mut state, self);
        if let Some(array) = self
            .stack
            .top_mut(1)
            .and_then(|t| t.downcast_mut::<ArrayItem>())
        {
            array.entry = state;
        }
        result
    }

    /// `Push(node)`.
    pub(crate) fn push_node(&mut self, mut node: Node) -> Result<(), TexError> {
        // A node the call makes has the call's span (one parsed apart, an
        // argument's, keeps its own).
        if node.span().is_none() {
            *node.span_mut() = self.call_span();
        }
        if self.text.is_some() {
            self.save_text();
            self.push_text_node(node);
            return Ok(());
        }
        self.stack.push_node(node)
    }

    /// `TextParser.saveText`: the characters so far as text, in the font
    /// set (`mathvariant`).
    pub(crate) fn save_text(&mut self) {
        let variant = self
            .stack
            .env_get("mathvariant")
            .and_then(|v| v.as_str().map(String::from));
        if let Some(state) = self.text.as_mut() {
            state.save_text(variant);
        }
    }

    /// A node a macro made, in the text.
    fn push_text_node(&mut self, node: Node) {
        if let Some(state) = self.text.as_mut() {
            state
                .pieces()
                .push(super::textmacros::text_parser::Piece::Node(node));
        }
    }

    /// textmacros' `TextParser.mml()`: the text parsed (`source`), as
    /// nodes.
    pub(crate) fn text_nodes(mut self, source: &str) -> Vec<Node> {
        self.release();
        self.text
            .take()
            .map_or(Vec::new(), |t| t.into_nodes(source))
    }

    /// `popParser`, once, with the levels of the text groups still open.
    fn release(&mut self) {
        if std::mem::replace(&mut self.released, true) {
            return;
        }
        if let Some(text) = &self.text {
            let open = text.frames.len().saturating_sub(1);
            let levels = &self.configuration.levels;
            levels.set(levels.get().saturating_sub(open));
        }
        self.configuration.pop_parser(self.text.is_some());
    }

    /// `Push(mml)`: a node, or an inferred row's nodes one by one.
    pub(crate) fn push_mml(&mut self, mml: Mml) -> Result<(), TexError> {
        match mml {
            Mml::Node(node) => self.push_node(node),
            Mml::Inferred(nodes) => self.push_all(nodes),
        }
    }

    /// `PushAll`.
    pub(crate) fn push_all(&mut self, nodes: Vec<Node>) -> Result<(), TexError> {
        for node in nodes {
            self.push_node(node)?;
        }
        Ok(())
    }

    /// `mml()`: what the parse made, if it made a node.
    pub(crate) fn mml(mut self) -> Option<Mml> {
        self.release();
        let top = self.stack.top_mut(1)?;
        if !top.is_kind("mml") {
            return None;
        }
        let nodes = top.base_mut().take_nodes();
        Some(match top.get_property("inferred") {
            Some(_) => Mml::Inferred(nodes),
            None => super::node_factory::to_mml_inferred(nodes, false),
        })
    }

    /// `convertDelimiter`: the character a delimiter stands for.
    pub(crate) fn convert_delimiter(&self, c: &str) -> Option<String> {
        self.lookup(HandlerType::Delimiter, c).and_then(|e| {
            e.as_token()
                .and_then(|t| t.char.as_ref().map(|c| c.to_string()))
        })
    }

    /// `getCodePoint`: the character at `i` (`'\0'` at the end, MathJax's
    /// empty string; callers test for the end first).
    pub(crate) fn get_code_point(&self) -> char {
        self.string[self.at()..].chars().next().unwrap_or('\0')
    }

    /// The character at `i`, if there is one.
    #[inline]
    pub(crate) fn peek_char(&self) -> Option<char> {
        self.string.char_at(self.i)
    }

    /// `nextIsSpace`.
    pub(crate) fn next_is_space(&self) -> bool {
        self.peek_char().is_some_and(is_space)
    }

    /// `GetNext`: skips spaces; the next character, if any.
    pub(crate) fn get_next(&mut self) -> Option<char> {
        while let Some(c) = self.peek_char().filter(|c| is_space(*c)) {
            self.i += c.len_utf8();
        }
        self.peek_char()
    }

    /// `GetCS`: the name of the control sequence at `i` (after its
    /// backslash): letters, and a space after them skipped, or one
    /// character. A line break (which `.` does not match) is a space.
    pub(crate) fn get_cs(&mut self) -> String {
        let rest = &self.string[self.at()..];
        // `CS[2] || CS[1]`: the letters, or the one character.
        if let Some(cs) = re!(r"^(([a-z]+) ?|[\uD800-\uDBFF].|.)", "i").find(rest)
            && let (Some((_, end)), Some((a, b))) = (cs[0], cs[2].or(cs[1]))
        {
            self.i += end;
            return rest[a..b].to_string();
        }
        self.i += rest.chars().next().map_or(1, char::len_utf8);
        " ".to_string()
    }

    /// `GetArgument(name, noneOK)`: the next argument, a group's contents
    /// or one token. At the end or at a `}`, an error, or `None` if
    /// `none_ok`.
    pub(crate) fn get_argument(
        &mut self,
        _name: &str,
        none_ok: bool,
    ) -> Result<Option<Source>, TexError> {
        match self.get_next() {
            None => {
                if !none_ok {
                    return Err(TexError::new(
                        "MissingArgFor",
                        "Missing argument for %1",
                        &[&self.current_cs],
                    ));
                }
                Ok(None)
            }
            Some('}') => {
                if !none_ok {
                    return Err(TexError::new(
                        "ExtraCloseMissingOpen",
                        "Extra close brace or missing open brace",
                        &[],
                    ));
                }
                Ok(None)
            }
            Some('\\') => {
                let start = self.i;
                self.i += 1;
                let name = format!("\\{}", self.get_cs());
                let name = self.cs_source(start, &name);
                Ok(Some(name))
            }
            Some('{') => {
                self.i += 1;
                let j = self.i;
                let mut parens = 1;
                while let Some(c) = self.peek_char() {
                    self.i += c.len_utf8();
                    match c {
                        '\\' => {
                            if let Some(n) = self.peek_char() {
                                self.i += n.len_utf8();
                            }
                        }
                        '{' => parens += 1,
                        '}' => {
                            parens -= 1;
                            if parens == 0 {
                                return Ok(Some(self.string.slice(j..self.i - 1)));
                            }
                        }
                        _ => {}
                    }
                }
                Err(TexError::new(
                    "MissingCloseBrace",
                    "Missing close brace",
                    &[],
                ))
            }
            Some(c) => {
                let start = self.i;
                self.i += c.len_utf8();
                Ok(Some(self.string.slice(start..self.i)))
            }
        }
    }

    /// `GetArgument(name)`: an argument that must be there.
    pub(crate) fn get_arg(&mut self, name: &str) -> Result<Source, TexError> {
        Ok(self
            .get_argument(name, false)?
            .expect("an argument or an error"))
    }

    /// A control sequence's name as `GetArgument` gives it: `\` and the
    /// name, without the space `GetCS` skipped, mapped to where it was.
    fn cs_source(&self, start: usize, name: &str) -> Source {
        // `GetCS` makes a line separator a space, so the name can be shorter
        // than what it read: then it is text made at `start`.
        let end = (start + name.len()).min(self.string.len());
        if self.string.is_char_boundary(end) && &self.string[start..end] == name {
            return self.string.slice(start..end);
        }
        Source::synthetic(name, self.string.byte_span(start))
    }

    /// `GetBrackets(name, def, matchBrackets)`: an optional argument in
    /// brackets, or `None` (MathJax's `def`) if there is none.
    pub(crate) fn get_brackets(
        &mut self,
        _name: &str,
        match_brackets: bool,
    ) -> Result<Option<Source>, TexError> {
        if self.get_next() != Some('[') {
            return Ok(None);
        }
        self.i += 1;
        let j = self.i;
        let mut braces = 0i32;
        let mut brackets = 0i32;
        while let Some(c) = self.peek_char() {
            self.i += c.len_utf8();
            match c {
                '{' => braces += 1,
                '\\' => {
                    if let Some(n) = self.peek_char() {
                        self.i += n.len_utf8();
                    }
                }
                '}' => {
                    if braces <= 0 {
                        return Err(TexError::new(
                            "ExtraCloseLooking",
                            "Extra close brace while looking for %1",
                            &["']'"],
                        ));
                    }
                    braces -= 1;
                }
                '[' => {
                    if braces == 0 {
                        brackets += 1;
                    }
                }
                ']' if braces == 0 => {
                    if !match_brackets || brackets == 0 {
                        return Ok(Some(self.string.slice(j..self.i - 1)));
                    }
                    brackets -= 1;
                }
                _ => {}
            }
        }
        Err(TexError::new(
            "MissingCloseBracket",
            "Could not find closing ']' for argument to %1",
            &[&self.current_cs],
        ))
    }

    /// `GetBrackets(name, def)` with a default.
    pub(crate) fn get_brackets_or(&mut self, name: &str, def: &str) -> Result<Source, TexError> {
        let at = self.call_span();
        Ok(self
            .get_brackets(name, false)?
            .unwrap_or_else(|| Source::synthetic(def, at)))
    }

    /// `GetDelimiter(name, braceOK)`: the character the next delimiter
    /// stands for.
    pub(crate) fn get_delimiter(&mut self, name: &str, brace_ok: bool) -> Result<String, TexError> {
        let c = self.get_next();
        let mut token = c.map(String::from).unwrap_or_default();
        self.i += c.map_or(0, char::len_utf8);
        if c.is_some() || self.i <= self.string.len() {
            if c == Some('\\') {
                token.push_str(&self.get_cs());
            } else if c == Some('{') && brace_ok {
                self.i -= 1;
                token = self.get_arg(name)?.trim().to_string();
            }
            if c.is_some() && self.contains(HandlerType::Delimiter, &token) {
                return Ok(self.convert_delimiter(&token).unwrap_or_default());
            }
        }
        Err(TexError::new(
            "MissingOrUnrecognizedDelim",
            "Missing or unrecognized delimiter for %1",
            &[&self.current_cs],
        ))
    }

    /// `GetDimen(name)`: a dimension, in braces or not, as MathJax writes
    /// it (`"1.5em"`).
    pub(crate) fn get_dimen(&mut self, name: &str) -> Result<String, TexError> {
        if self.get_next() == Some('{') {
            let dimen = self.get_arg(name)?;
            if let Some((value, unit, _)) = unit_util::match_dimen(&dimen, false) {
                return Ok(format!("{value}{unit}"));
            }
        } else {
            let rest = &self.string[self.at()..];
            if let Some((value, unit, length)) = unit_util::match_dimen(rest, true) {
                self.i += length;
                return Ok(format!("{value}{unit}"));
            }
        }
        Err(TexError::new(
            "MissingDimOrUnits",
            "Missing dimension or its units for %1",
            &[&self.current_cs],
        ))
    }

    /// `GetUpTo(name, token)`: the text up to `token` at the top level of
    /// braces.
    pub(crate) fn get_up_to(&mut self, _name: &str, token: &str) -> Result<Source, TexError> {
        while self.next_is_space() {
            self.i += self.get_code_point().len_utf8();
        }
        let j = self.i;
        let mut braces = 0;
        while self.i < self.string.len() {
            let k = self.i;
            let Some(c) = self.get_next() else { break };
            self.i += c.len_utf8();
            let mut t = c.to_string();
            match c {
                '\\' => t.push_str(&self.get_cs()),
                '{' => braces += 1,
                '}' => {
                    if braces == 0 {
                        return Err(TexError::new(
                            "ExtraCloseLooking",
                            "Extra close brace while looking for %1",
                            &[token],
                        ));
                    }
                    braces -= 1;
                }
                _ => {}
            }
            if braces == 0 && t == token {
                return Ok(self.string.slice(j..k));
            }
        }
        Err(TexError::new(
            "TokenNotFoundForCommand",
            "Could not find %1 for %2",
            &[token, &self.current_cs],
        ))
    }

    /// Parses `string` in a parser of its own, with the environment in
    /// effect (`new TexParser(string, this.stack.env, configuration).mml()`).
    /// (On the caller's frame: a method that parses in a parser of its own
    /// has a frame of its own, [`crate::tex::types::Deep`].)
    pub(crate) async fn sub_parse(&self, string: Source) -> Result<Option<Mml>, TexError> {
        let env = self.stack.env().borrow().clone();
        if self.text.is_some() {
            // `TextParser.ParseArg`: text, in a text parser.
            let source = string.as_str().to_string();
            let nodes = self.text_parser(string, env).await?.text_nodes(&source);
            return Ok(Some(super::node_factory::to_mml_inferred(nodes, false)));
        }
        Ok(self.parser(string, env).await?.mml())
    }

    /// A parser of its own for `string` (`new TexParser(string, env,
    /// configuration)`), on the same stack of calls.
    pub(crate) async fn parser(
        &self,
        string: Source,
        env: EnvList,
    ) -> Result<TexParser<'a>, TexError> {
        TexParser::new(string, env, self.configuration, self.calls.clone()).await
    }

    /// A text parser of its own for `string` (textmacros' `new
    /// TextParser(string, env, configuration)`), on the same stack of
    /// calls.
    pub(crate) async fn text_parser(
        &self,
        string: Source,
        env: EnvList,
    ) -> Result<TexParser<'a>, TexError> {
        TexParser::new_text(string, env, self.configuration, self.calls.clone()).await
    }

    /// `ParseArg(name)`.
    pub(crate) async fn parse_arg(&mut self, name: &str) -> Result<Mml, TexError> {
        let arg = self.get_arg(name)?;
        Ok(self
            .sub_parse(arg)
            .await?
            .unwrap_or(Mml::Inferred(Vec::new())))
    }

    /// `ParseUpTo(name, token)`.
    pub(crate) async fn parse_up_to(&mut self, name: &str, token: &str) -> Result<Mml, TexError> {
        let arg = self.get_up_to(name, token)?;
        Ok(self
            .sub_parse(arg)
            .await?
            .unwrap_or(Mml::Inferred(Vec::new())))
    }

    /// `GetDelimiterArg(name)`: a delimiter in braces; `None` for empty
    /// braces.
    pub(crate) fn get_delimiter_arg(&mut self, name: &str) -> Result<Option<String>, TexError> {
        let c = unit_util::trim_spaces(&self.get_arg(name)?);
        if c.is_empty() {
            return Ok(None);
        }
        if self.contains(HandlerType::Delimiter, &c) {
            return Ok(Some(c));
        }
        Err(TexError::new(
            "MissingOrUnrecognizedDelim",
            "Missing or unrecognized delimiter for %1",
            &[&self.current_cs],
        ))
    }

    /// `GetStar`.
    pub(crate) fn get_star(&mut self) -> bool {
        let star = self.get_next() == Some('*');
        if star {
            self.i += 1;
        }
        star
    }

    /// The offset in the formula of the parser's position.
    /// The span of the call being parsed: from the token that started it
    /// to what has been read of it.
    pub(crate) fn call_span(&self) -> Span {
        let read = match self.i {
            0 => Span::NONE,
            i => self.string.byte_span(i - 1),
        };
        self.token_span.union(read)
    }

    /// `i`, or the end of the string if it is past it (a command at the
    /// end can read past it, as MathJax's does).
    fn at(&self) -> usize {
        self.i.min(self.string.len())
    }

    /// `string = string.slice(0, at) + text + string.slice(at)`, for `at`
    /// at or just after `i`, in time in step with `text` and `at - i`.
    /// What is before `i` but the character just before it, which
    /// [`TexParser::call_span`] reads, is no longer kept (it is not read
    /// again).
    pub(crate) fn insert(&mut self, at: usize, text: &Source) {
        let i = self.at();
        let kept = self.string[..i]
            .char_indices()
            .next_back()
            .map_or(i, |(j, _)| j);
        let mut front = self.string.slice(kept..at);
        front.push(text);
        let i = i - kept;
        self.string.replace_front(at, &front);
        self.i = i;
    }

    /// `string = before + text` with `before = string.slice(0, i)` and
    /// `i` unchanged, until `f` is done, then the text that was after `i`,
    /// from its start (`string = rest; i = 0`): `text` parsed on its own,
    /// where the parser is. What was after `i` is put aside, not copied.
    /// After an error, the string is `text`'s, as it would be in MathJax.
    pub(crate) async fn parse_apart<T>(
        &mut self,
        text: Source,
        f: impl AsyncFnOnce(&mut Self) -> Result<T, TexError>,
    ) -> Result<T, TexError> {
        // The character before `i`, which [`TexParser::call_span`] reads.
        let at = self.at();
        let kept = self.string[..at]
            .char_indices()
            .next_back()
            .map_or(at, |(j, _)| j);
        let mut apart = self.string.slice(kept..at);
        apart.push(&text);
        let (string, i) = (std::mem::replace(&mut self.string, apart), self.i);
        self.i = at - kept;
        // An error is where the text has it: the string is left as it is,
        // for the error to be located in it.
        let result = f(self).await?;
        self.string = string;
        self.i = i;
        self.splice(Source::default());
        Ok(result)
    }

    /// Puts `text` in front of the text from `i` on, and parses on from
    /// its start (`string = text + string.slice(i); i = 0`, written
    /// `splice`), in time in step with `text`, not with the rest.
    pub(crate) fn splice(&mut self, mut text: Source) {
        // The text the call made (its bytes start where the call does; its
        // arguments' come after) has the whole call's span, arguments read.
        text.widen_from(self.call_span());
        self.string.replace_front(self.at(), &text);
        self.i = 0;
    }

    /// [`TexParser::splice`] as `addArgs` joins `text` to the rest
    /// (`string = addArgs(parser, text, string.slice(i)); i = 0`): a space
    /// between a control word and a letter, and an error past
    /// `maxBuffer`.
    pub(crate) fn splice_args(&mut self, text: &Source) -> Result<(), TexError> {
        let text = super::parse_util::joined(self, text, &self.string[self.at()..])?;
        self.splice(text);
        Ok(())
    }
}

impl Drop for TexParser<'_> {
    /// A parser whose result is never taken (it failed, or a reference's
    /// text was parsed with it) leaves the parsers running too.
    fn drop(&mut self) {
        self.release();
    }
}
