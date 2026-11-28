//! MathJax's `util/Options.ts`: nested option lists, their defaults and
//! the values a user gives.

use std::collections::BTreeMap;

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
    Str(String),
    List(Vec<OptValue>),
    Map(OptionList),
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

impl From<&str> for OptValue {
    fn from(s: &str) -> Self {
        OptValue::Str(s.to_string())
    }
}

impl From<String> for OptValue {
    fn from(s: String) -> Self {
        OptValue::Str(s)
    }
}

impl From<OptionList> for OptValue {
    fn from(m: OptionList) -> Self {
        OptValue::Map(m)
    }
}

/// `OptionList`.
pub(crate) type OptionList = BTreeMap<String, OptValue>;

/// The key that appends to a list (`[+]`).
pub(crate) const APPEND: &str = "[+]";
/// The key that marks a map of options as `expandable` (it takes keys it
/// has no defaults for); readers of the map's entries skip it.
pub(crate) const EXPANDABLE: &str = "[expandable]";

/// `expandable(map)`.
pub(crate) fn expandable(mut map: OptionList) -> OptValue {
    map.insert(EXPANDABLE.to_string(), OptValue::Bool(true));
    OptValue::Map(map)
}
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
        match (sval, dst.get_mut(key)) {
            (OptValue::Map(s), Some(OptValue::List(d))) if is_list_edit(s) => {
                if let Some(OptValue::List(remove)) = s.get(REMOVE) {
                    d.retain(|x| !remove.contains(x));
                }
                if let Some(OptValue::List(append)) = s.get(APPEND) {
                    d.extend(append.iter().cloned());
                }
            }
            (OptValue::Map(s), Some(OptValue::Map(d))) => insert(d, s, warn)?,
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
        $(list.insert(String::from($key), $crate::tex::options::OptValue::from($value));)*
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
            "list" => OptValue::List(vec!["x".into(), "y".into()]),
        };
        assert_eq!(
            user_options(&mut opts, &[&crate::options! { "b" => true }]),
            Err("Invalid option \"b\" (no default value).".to_string())
        );
        let edit = crate::options! {
            "list" => crate::options! {
                REMOVE => OptValue::List(vec!["x".into()]),
                APPEND => OptValue::List(vec!["z".into()]),
            },
        };
        user_options(&mut opts, &[&edit]).unwrap();
        assert_eq!(opts["list"], OptValue::List(vec!["y".into(), "z".into()]));
    }
}
