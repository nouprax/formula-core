//! The index of the token maps' constant tables: for each token, the
//! tables that have it and where. It is data made when the program is
//! built (`token_index_data.rs`, which [`TABLES`] is made into by
//! `FORMULA_CORE_UPDATE_TOKEN_INDEX=1 cargo test -p formula-core token_index`;
//! a test checks it is current), so that finding a token in the maps of a
//! handler hashes it once, not once for each map, and nothing is built
//! while the program runs.

use std::hash::{BuildHasher, BuildHasherDefault};

use super::token_map::{CharTable, EnvMethod, MacroMethod, MacroTable, TableHasher};

/// A constant table, of a character map, a macro map or an environment map.
#[derive(Clone, Copy)]
pub(crate) enum TableRef {
    Char(&'static CharTable),
    Macro(&'static MacroTable<MacroMethod>),
    Env(&'static MacroTable<EnvMethod>),
}

impl TableRef {
    /// Where the table's static is: which table it is (a static has an
    /// address of its own; the constant it holds may share one).
    fn place(self) -> *const () {
        match self {
            TableRef::Char(t) => std::ptr::from_ref(t).cast(),
            TableRef::Macro(t) => std::ptr::from_ref(t).cast(),
            TableRef::Env(t) => std::ptr::from_ref(t).cast(),
        }
    }

    /// The table's tokens, in order.
    #[cfg(test)]
    fn tokens(self) -> Vec<&'static str> {
        match self {
            TableRef::Char(t) => t.iter().map(|e| e.0).collect(),
            TableRef::Macro(t) => t.iter().map(|e| e.0).collect(),
            TableRef::Env(t) => t.iter().map(|e| e.0).collect(),
        }
    }
}

/// The tables the index has, numbered by their place here: every package's
/// (a test checks that none is missing).
pub(crate) static TABLES: &[TableRef] = &[
    TableRef::Macro(&crate::tex::action::mappings::ACTION_MACROS),
    TableRef::Macro(&crate::tex::ams::configuration::AMSMATH),
    TableRef::Char(&crate::tex::ams::mappings::AMSMATH_DELIMITER),
    TableRef::Env(&crate::tex::ams::mappings::AMSMATH_ENVIRONMENT),
    TableRef::Macro(&crate::tex::ams::mappings::AMSMATH_MACROS),
    TableRef::Char(&crate::tex::ams::mappings::AMSMATH_MATHCHAR0MO),
    TableRef::Char(&crate::tex::ams::mappings::AMSSYMBOLS_DELIMITER),
    TableRef::Macro(&crate::tex::ams::mappings::AMSSYMBOLS_MACROS),
    TableRef::Char(&crate::tex::ams::mappings::AMSSYMBOLS_MATHCHAR0MI),
    TableRef::Char(&crate::tex::ams::mappings::AMSSYMBOLS_MATHCHAR0MO),
    TableRef::Env(&crate::tex::amscd::mappings::AMSCD_ENVIRONMENT),
    TableRef::Macro(&crate::tex::amscd::mappings::AMSCD_MACROS),
    TableRef::Macro(&crate::tex::amscd::mappings::AMSCD_SPECIAL),
    TableRef::Char(&crate::tex::base::mappings::DELIMITER),
    TableRef::Env(&crate::tex::base::mappings::ENVIRONMENT),
    TableRef::Char(&crate::tex::base::mappings::LC_GREEK),
    TableRef::Macro(&crate::tex::base::mappings::MACROS),
    TableRef::Char(&crate::tex::base::mappings::MATHCHAR0MI),
    TableRef::Char(&crate::tex::base::mappings::MATHCHAR0MO),
    TableRef::Char(&crate::tex::base::mappings::MATHCHAR7),
    TableRef::Char(&crate::tex::base::mappings::NOT_REMAP),
    TableRef::Char(&crate::tex::base::mappings::REMAP),
    TableRef::Macro(&crate::tex::base::mappings::SPECIAL),
    TableRef::Char(&crate::tex::base::mappings::UC_GREEK),
    TableRef::Macro(&crate::tex::bbm::mappings::BBM),
    TableRef::Macro(&crate::tex::bboldx::mappings::BBOLDX),
    TableRef::Char(&crate::tex::bboldx::mappings::BBOLDX_DELIMITER_BOLD),
    TableRef::Char(&crate::tex::bboldx::mappings::BBOLDX_DELIMITER_NORMAL),
    TableRef::Char(&crate::tex::bboldx::mappings::BBOLDX_MATHCHAR0MI_BOLD),
    TableRef::Char(&crate::tex::bboldx::mappings::BBOLDX_MATHCHAR0MI_NORMAL),
    TableRef::Macro(&crate::tex::bbox::mappings::BBOX),
    TableRef::Macro(&crate::tex::begingroup::mappings::BEGINGROUP),
    TableRef::Macro(&crate::tex::boldsymbol::mappings::BOLDSYMBOL),
    TableRef::Macro(&crate::tex::braket::configuration::MACROS),
    TableRef::Macro(&crate::tex::bussproofs::configuration::BUSSPROOFS_STY),
    TableRef::Env(&crate::tex::bussproofs::mappings::BUSSPROOFS_ENVIRONMENTS),
    TableRef::Macro(&crate::tex::bussproofs::mappings::BUSSPROOFS_MACROS),
    TableRef::Macro(&crate::tex::cancel::mappings::CANCEL),
    TableRef::Env(&crate::tex::cases::mappings::CASES_ENV),
    TableRef::Macro(&crate::tex::cases::mappings::CASES_MACROS),
    TableRef::Macro(&crate::tex::centernot::configuration::CENTERNOT_TEX),
    TableRef::Macro(&crate::tex::centernot::mappings::CENTERNOT),
    TableRef::Macro(&crate::tex::color::mappings::COLOR),
    TableRef::Macro(&crate::tex::colortbl::configuration::COLORTBL),
    TableRef::Macro(&crate::tex::colorv2::configuration::COLORV2),
    TableRef::Macro(&crate::tex::dsfont::mappings::DSFONT),
    TableRef::Env(&crate::tex::empheq::mappings::EMPHEQ_ENV),
    TableRef::Macro(&crate::tex::empheq::mappings::EMPHEQ_MACROS),
    TableRef::Macro(&crate::tex::enclose::mappings::ENCLOSE),
    TableRef::Macro(&crate::tex::extpfeil::mappings::EXTPFEIL),
    TableRef::Macro(&crate::tex::fontsizev3::mappings::FONTSIZEV3_MACROS),
    TableRef::Char(&crate::tex::gensymb::mappings::GENSYMB_SYMBOLS),
    TableRef::Macro(&crate::tex::html::mappings::HTML_MACROS),
    TableRef::Macro(&crate::tex::mathtools::configuration::MATHTOOLS_TEX),
    TableRef::Macro(&crate::tex::mathtools::mappings::MATHTOOLS_CHARACTERS),
    TableRef::Char(&crate::tex::mathtools::mappings::MATHTOOLS_DELIMITERS),
    TableRef::Env(&crate::tex::mathtools::mappings::MATHTOOLS_ENVIRONMENTS),
    TableRef::Macro(&crate::tex::mathtools::mappings::MATHTOOLS_MACROS),
    TableRef::Macro(&crate::tex::mhchem::configuration::MHCHEM_TEXT_CHOICE),
    TableRef::Macro(&crate::tex::mhchem::mappings::MHCHEM),
    TableRef::Char(&crate::tex::mhchem::mappings::MHCHEM_CHARS),
    TableRef::Macro(&crate::tex::newcommand::mappings::NEWCOMMAND_MACROS),
    TableRef::Macro(&crate::tex::physics::mappings::PHYSICS_AUTOMATIC_BRACING_MACROS),
    TableRef::Env(&crate::tex::physics::mappings::PHYSICS_AUX_ENVS),
    TableRef::Macro(&crate::tex::physics::mappings::PHYSICS_BRA_KET_MACROS),
    TableRef::Macro(&crate::tex::physics::mappings::PHYSICS_CHARACTERS),
    TableRef::Macro(&crate::tex::physics::mappings::PHYSICS_DERIVATIVE_MACROS),
    TableRef::Macro(&crate::tex::physics::mappings::PHYSICS_EXPRESSIONS_MACROS),
    TableRef::Macro(&crate::tex::physics::mappings::PHYSICS_MATRIX_MACROS),
    TableRef::Macro(&crate::tex::physics::mappings::PHYSICS_QUICK_QUAD_MACROS),
    TableRef::Macro(&crate::tex::physics::mappings::PHYSICS_VECTOR_MACROS),
    TableRef::Char(&crate::tex::physics::mappings::PHYSICS_VECTOR_MI),
    TableRef::Char(&crate::tex::physics::mappings::PHYSICS_VECTOR_MO),
    TableRef::Macro(&crate::tex::physics::methods::PHYSICS_TEX),
    TableRef::Macro(&crate::tex::require::configuration::REQUIRE),
    TableRef::Macro(&crate::tex::setoptions::configuration::SET_OPTIONS),
    TableRef::Macro(&crate::tex::texhtml::mappings::TEX_HTML),
    TableRef::Macro(&crate::tex::textcomp::mappings::TEXTCOMP_MACROS),
    TableRef::Macro(&crate::tex::textmacros::text_base::mappings::TEXT_MACROS),
    TableRef::Macro(&crate::tex::textmacros::text_base::mappings::TEXT_SPECIAL),
    TableRef::Macro(&crate::tex::textmacros::text_bboldx::mappings::TEXT_BBOLDX),
    TableRef::Char(&crate::tex::textmacros::text_bboldx::mappings::TEXT_BBOLDX_DELIMITER_BOLD),
    TableRef::Char(&crate::tex::textmacros::text_bboldx::mappings::TEXT_BBOLDX_DELIMITER_NORMAL),
    TableRef::Char(&crate::tex::textmacros::text_bboldx::mappings::TEXT_BBOLDX_MATHCHAR0MI_BOLD),
    TableRef::Char(&crate::tex::textmacros::text_bboldx::mappings::TEXT_BBOLDX_MATHCHAR0MI_NORMAL),
    TableRef::Macro(&crate::tex::unicode::configuration::UNICODE),
    TableRef::Macro(&crate::tex::units::configuration::UNITS_TEX),
    TableRef::Macro(&crate::tex::units::mappings::UNITS),
    TableRef::Char(&crate::tex::upgreek::mappings::UPGREEK),
    TableRef::Macro(&crate::tex::verb::configuration::VERB),
];

/// The index's entries for a token: each table that has it (its number in
/// [`TABLES`]) and where in the table (the last place, as a map made from
/// the table keeps).
pub(crate) type Hits = &'static [(u16, u16)];

mod data {
    include!("token_index_data.rs");
}

/// A slot of [`data::SLOTS`] with no token.
const EMPTY: u16 = u16::MAX;

/// The slot `token` is looked for from: the hash's high bits (FxHash's
/// low bits are its weak ones).
fn slot(token: &str, slots: usize) -> usize {
    let hash = BuildHasherDefault::<TableHasher>::default().hash_one(token);
    match slots.trailing_zeros() {
        0 => 0,
        bits => (hash >> (64 - bits)) as usize,
    }
}

/// The tables that have `token`, and where.
pub(crate) fn hits(token: &str) -> Hits {
    let slots = data::SLOTS;
    let mask = slots.len() - 1;
    let mut at = slot(token, slots.len());
    loop {
        let entry = slots[at];
        if entry == EMPTY {
            return &[];
        }
        let (t, hits) = data::TOKENS[usize::from(entry)];
        if t == token {
            return hits;
        }
        at = (at + 1) & mask;
    }
}

/// `table`'s number in [`TABLES`], if the index has it.
pub(crate) fn id(table: TableRef) -> Option<u16> {
    let place = table.place();
    let first = match table {
        TableRef::Char(t) => t.first().map(|e| e.0),
        TableRef::Macro(t) => t.first().map(|e| e.0),
        TableRef::Env(t) => t.first().map(|e| e.0),
    }?;
    hits(first)
        .iter()
        .map(|&(id, _)| id)
        .find(|&id| TABLES[usize::from(id)].place() == place)
}

/// Whether `table` has `token`.
pub(crate) fn has(table: TableRef, token: &str) -> bool {
    id(table).is_some_and(|id| hits(token).iter().any(|&(t, _)| t == id))
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::fmt::Write;

    use super::*;

    /// What `token_index_data.rs` should hold, made from [`TABLES`].
    fn generate() -> String {
        let mut tokens: BTreeMap<&str, Vec<(u16, u16)>> = BTreeMap::new();
        for (id, table) in TABLES.iter().enumerate() {
            let id = u16::try_from(id).expect("fewer tables than u16::MAX");
            for (at, token) in table.tokens().into_iter().enumerate() {
                let at = u16::try_from(at).expect("tables shorter than u16::MAX");
                let hits = tokens.entry(token).or_default();
                match hits.iter_mut().find(|(t, _)| *t == id) {
                    Some(hit) => hit.1 = at,
                    None => hits.push((id, at)),
                }
            }
        }
        let size = (tokens.len() * 2).next_power_of_two();
        let mut slots = vec![EMPTY; size];
        for (i, token) in tokens.keys().enumerate() {
            let mut at = slot(token, size);
            while slots[at] != EMPTY {
                at = (at + 1) & (size - 1);
            }
            slots[at] = u16::try_from(i).expect("fewer tokens than u16::MAX");
        }
        let mut out = String::from(
            "// The index of the token maps' tables (`token_index.rs`), made from\n\
             // `TABLES` by `FORMULA_CORE_UPDATE_TOKEN_INDEX=1 cargo test -p formula-core\n\
             // token_index`; do not edit.\n\n\
             /// Each token, and the tables that have it and where.\n\
             pub(super) static TOKENS: &[(&str, super::Hits)] = &[\n",
        );
        for (token, hits) in &tokens {
            let hits: Vec<String> = hits.iter().map(|(t, at)| format!("({t}, {at})")).collect();
            writeln!(out, "    ({token:?}, &[{}]),", hits.join(", ")).expect("a string");
        }
        out.push_str("];\n\n/// The tokens by their hash: their places in `TOKENS`.\n");
        out.push_str("pub(super) static SLOTS: &[u16] = &[\n");
        for row in slots.chunks(16) {
            let row: Vec<String> = row.iter().map(u16::to_string).collect();
            writeln!(out, "    {},", row.join(", ")).expect("a string");
        }
        out.push_str("];\n");
        out
    }

    #[test]
    fn token_index_is_current() {
        let path = concat!(env!("CARGO_MANIFEST_DIR"), "/src/tex/token_index_data.rs");
        let generated = generate();
        if std::env::var_os("FORMULA_CORE_UPDATE_TOKEN_INDEX").is_some() {
            std::fs::write(path, &generated).expect("token_index_data.rs is written");
            return;
        }
        let current = std::fs::read_to_string(path).expect("token_index_data.rs is read");
        assert!(
            current == generated,
            "token_index_data.rs is not current: run \
             FORMULA_CORE_UPDATE_TOKEN_INDEX=1 cargo test -p formula-core token_index"
        );
    }

    #[test]
    fn token_index_has_every_packages_tables() {
        let mut registry = crate::tex::map_handler::MapHandler::default();
        for conf in crate::tex::packages::ALL {
            (conf.maps)(&mut registry);
        }
        let missing: Vec<_> = registry
            .maps()
            .filter(|m| {
                m.table()
                    .is_some_and(|t| !t.tokens().is_empty() && id(t).is_none())
            })
            .map(|m| m.name().to_string())
            .collect();
        assert!(
            missing.is_empty(),
            "maps whose tables are not in TABLES: {missing:?}"
        );
    }

    #[test]
    fn every_token_is_found_where_it_is() {
        for (id, table) in TABLES.iter().enumerate() {
            for (at, token) in table.tokens().into_iter().enumerate() {
                let hit = hits(token).iter().find(|(t, _)| usize::from(*t) == id);
                let last = table.tokens().iter().rposition(|t| *t == token);
                assert_eq!(
                    hit.map(|h| usize::from(h.1)),
                    last,
                    "{token} in table {id} ({at})"
                );
            }
        }
        assert!(hits("\\no-such-token").is_empty());
    }
}
