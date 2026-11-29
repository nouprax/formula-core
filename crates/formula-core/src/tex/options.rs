//! MathJax's `util/Options.ts`: nested option lists, their defaults and
//! the values a user gives.
//!
//! The defaults are static: each package's are built once, their keys and
//! strings are the program's own `&'static str`s, and their lists and
//! maps are shared, so that merging them into a parser's options copies
//! no strings and clones a list or map only where it is changed.

use std::borrow::Cow;
use std::collections::BTreeMap;
use std::sync::Arc;

/// An option's value.
#[derive(Debug, Clone, PartialEq)]
pub(crate) enum OptValue {
    #[cfg_attr(
        not(test),
        expect(dead_code, reason = "only the testsuite's JSON options have null")
    )]
    Null,
    Bool(bool),
    Num(f64),
    Str(Cow<'static, str>),
    List(Arc<Vec<OptValue>>),
    Map(Arc<OptionList>),
}

impl OptValue {
    pub(crate) fn as_str(&self) -> Option<&str> {
        match self {
            OptValue::Str(s) => Some(s),
            _ => None,
        }
    }

    pub(crate) fn as_num(&self) -> Option<f64> {
        match self {
            OptValue::Num(n) => Some(*n),
            _ => None,
        }
    }

    pub(crate) fn as_map(&self) -> Option<&OptionList> {
        match self {
            OptValue::Map(m) => Some(m),
            _ => None,
        }
    }

    pub(crate) fn as_list(&self) -> Option<&[OptValue]> {
        match self {
            OptValue::List(l) => Some(l),
            _ => None,
        }
    }

    /// JavaScript's truthiness.
    pub(crate) fn truthy(&self) -> bool {
        match self {
            OptValue::Null => false,
            OptValue::Bool(b) => *b,
            OptValue::Num(n) => *n != 0.0 && !n.is_nan(),
            OptValue::Str(s) => !s.is_empty(),
            OptValue::List(_) | OptValue::Map(_) => true,
        }
    }
}

impl From<bool> for OptValue {
    fn from(b: bool) -> Self {
        OptValue::Bool(b)
    }
}

impl From<f64> for OptValue {
    fn from(n: f64) -> Self {
        OptValue::Num(n)
    }
}

impl From<&'static str> for OptValue {
    fn from(s: &'static str) -> Self {
        OptValue::Str(Cow::Borrowed(s))
    }
}

impl From<String> for OptValue {
    fn from(s: String) -> Self {
        OptValue::Str(Cow::Owned(s))
    }
}

impl From<OptionList> for OptValue {
    fn from(m: OptionList) -> Self {
        OptValue::Map(Arc::new(m))
    }
}

impl From<Vec<OptValue>> for OptValue {
    fn from(l: Vec<OptValue>) -> Self {
        OptValue::List(Arc::new(l))
    }
}

/// An option's name: the program's own, or one a user gives.
pub(crate) type Key = Cow<'static, str>;

/// `OptionList`.
pub(crate) type OptionList = BTreeMap<Key, OptValue>;

/// The key that appends to a list (`[+]`).
pub(crate) const APPEND: &str = "[+]";
/// The key that marks a map of options as `expandable` (it takes keys it
/// has no defaults for); readers of the map's entries skip it.
pub(crate) const EXPANDABLE: &str = "[expandable]";

/// A default: an option's value as the program gives it, a constant (the
/// defaults are data in the program, not built while it runs; a parser's
/// options are made from them when it is).
#[derive(Debug, Clone, Copy)]
pub(crate) enum Def {
    Bool(bool),
    Num(f64),
    Str(&'static str),
    List(&'static [Def]),
    Map(Defaults),
}

/// A list of defaults, as an [`OptionList`] has them.
pub(crate) type Defaults = &'static [(&'static str, Def)];

impl Def {
    /// The option's value.
    pub(crate) fn value(self) -> OptValue {
        match self {
            Def::Bool(b) => OptValue::Bool(b),
            Def::Num(n) => OptValue::Num(n),
            Def::Str(s) => OptValue::Str(Cow::Borrowed(s)),
            Def::List(l) => OptValue::from(l.iter().map(|d| d.value()).collect::<Vec<_>>()),
            Def::Map(m) => OptValue::from(option_list(m)),
        }
    }
}

/// The option list `defaults` stand for.
pub(crate) fn option_list(defaults: Defaults) -> OptionList {
    defaults
        .iter()
        .map(|&(k, d)| (Cow::Borrowed(k), d.value()))
        .collect()
}

/// `defaultOptions(options, defaults)`: [`insert`] without warnings, from
/// constants (which have no list edits).
pub(crate) fn insert_defaults(dst: &mut OptionList, defaults: Defaults) {
    for &(key, def) in defaults {
        match (def, dst.get_mut(key)) {
            (Def::Map(s), Some(OptValue::Map(d))) => insert_defaults(Arc::make_mut(d), s),
            _ => {
                dst.insert(Cow::Borrowed(key), def.value());
            }
        }
    }
}

/// An empty map that takes keys it has no defaults for.
pub(crate) const EXPANDABLE_EMPTY: Defaults = &[(EXPANDABLE, Def::Bool(true))];

/// The key that removes from a list (`[-]`).
pub(crate) const REMOVE: &str = "[-]";

/// `insert(dst, src, warn)`: merges `src` into `dst`. With `warn`, a key
/// `dst` has no default for is an error (MathJax's `invalidOption` set to
/// `fatal`), and the message is MathJax's.
pub(crate) fn insert(dst: &mut OptionList, src: &OptionList, warn: bool) -> Result<(), String> {
    // An expandable map takes keys it has no default for.
    let warn = warn && !dst.contains_key(EXPANDABLE);
    for (key, sval) in src {
        if warn && !dst.contains_key(key) {
            return Err(format!("Invalid option \"{key}\" (no default value)."));
        }
        match (sval, dst.get_mut(key.as_ref())) {
            (OptValue::Map(s), Some(OptValue::List(d))) if is_list_edit(s) => {
                let d = Arc::make_mut(d);
                if let Some(OptValue::List(remove)) = s.get(REMOVE) {
                    d.retain(|x| !remove.contains(x));
                }
                if let Some(OptValue::List(append)) = s.get(APPEND) {
                    d.extend(append.iter().cloned());
                }
            }
            // A map with nothing to merge into it is shared, not copied.
            (OptValue::Map(s), Some(OptValue::Map(d))) if d.is_empty() && !warn => {
                *d = Arc::clone(s);
            }
            (OptValue::Map(s), Some(OptValue::Map(d))) => insert(Arc::make_mut(d), s, warn)?,
            _ => {
                dst.insert(key.clone(), sval.clone());
            }
        }
    }
    Ok(())
}

/// Whether `s` is `{'[+]': [...]}`, `{'[-]': [...]}` or both.
fn is_list_edit(s: &OptionList) -> bool {
    !s.is_empty()
        && s.len() <= 2
        && s.iter()
            .all(|(k, v)| (k == APPEND || k == REMOVE) && matches!(v, OptValue::List(_)))
}

/// `defaultOptions`.
pub(crate) fn default_options(options: &mut OptionList, defs: &[&OptionList]) {
    for def in defs {
        insert(options, def, false).expect("defaults do not warn");
    }
}

/// `userOptions`.
pub(crate) fn user_options(options: &mut OptionList, defs: &[&OptionList]) -> Result<(), String> {
    for def in defs {
        insert(options, def, true)?;
    }
    Ok(())
}

/// Builds an option list: `options! { "key" => value, ... }`.
#[macro_export]
macro_rules! options {
    ($($key:expr => $value:expr),* $(,)?) => {{
        #[allow(unused_mut)]
        let mut list = $crate::tex::options::OptionList::new();
        $(list.insert(::std::borrow::Cow::from($key), $crate::tex::options::OptValue::from($value));)*
        list
    }};
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn user_options_need_a_default_and_lists_can_be_edited() {
        let mut opts = crate::options! {
            "a" => 1.0,
            "list" => OptValue::from(vec!["x".into(), "y".into()]),
        };
        assert_eq!(
            user_options(&mut opts, &[&crate::options! { "b" => true }]),
            Err("Invalid option \"b\" (no default value).".to_string())
        );
        let edit = crate::options! {
            "list" => crate::options! {
                REMOVE => OptValue::from(vec!["x".into()]),
                APPEND => OptValue::from(vec!["z".into()]),
            },
        };
        user_options(&mut opts, &[&edit]).unwrap();
        assert_eq!(opts["list"], OptValue::from(vec!["y".into(), "z".into()]));
    }
}
