//! Static Architecture Guardrail Suite (`docs/parse-lsp-architecture.md` §7.1).
//!
//! Enforces compile-time & source-level invariants across `crates/formula-core/src/parse/`:
//! 1. `parse/core/` (and future `lsp/`) is 100% syntax-free, zero-`unsafe`, and process-global-free.
//! 2. `parse/` & future `parse/elements/` are zero-`unsafe`, process-global-free (`0` `OnceLock` /
//!    `LazyLock` / `thread_local!` / `static mut`), and free of legacy dual-parser anti-patterns
//!    (`reconstruct_text`, `is_strict`).
//! 3. All public-destined diagnostic types, enum variants, struct fields, and methods in
//!    `parse/notice.rs` contain strictly zero `g`, `j`, or `y` letters.

use std::fs;
use std::path::{Path, PathBuf};

fn formula_core_src_dir() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("src")
}

fn collect_rs_files(dir: &Path, out: &mut Vec<PathBuf>) {
    if !dir.exists() {
        return;
    }
    let mut entries: Vec<PathBuf> = fs::read_dir(dir)
        .unwrap_or_else(|e| panic!("failed to read {}: {e}", dir.display()))
        .map(|res| res.expect("valid dir entry").path())
        .collect();
    entries.sort();
    for path in entries {
        if path.is_dir() {
            collect_rs_files(&path, out);
        } else if path.extension().is_some_and(|ext| ext == "rs") {
            out.push(path);
        }
    }
}

/// Strips `//` line comments and `/* ... */` nested block comments while preserving string literals
/// (including raw strings `r#"..."#`) and character literals, plus line structure (`\n`).
fn strip_comments_preserve_strings(src: &str) -> String {
    let bytes = src.as_bytes();
    let mut out = String::with_capacity(src.len());
    let mut i = 0;

    while i < bytes.len() {
        // Line comment `//...`
        if bytes[i] == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'/' {
            i += 2;
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        // Nested block comment `/* ... */`
        if bytes[i] == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'*' {
            let mut depth = 1usize;
            i += 2;
            while i < bytes.len() && depth > 0 {
                if bytes[i] == b'/' && i + 1 < bytes.len() && bytes[i + 1] == b'*' {
                    depth += 1;
                    i += 2;
                } else if bytes[i] == b'*' && i + 1 < bytes.len() && bytes[i + 1] == b'/' {
                    depth -= 1;
                    i += 2;
                } else {
                    if bytes[i] == b'\n' {
                        out.push('\n');
                    }
                    i += 1;
                }
            }
            out.push(' ');
            continue;
        }
        // Raw string literal `r"..."`, `r#"..."#`, `br#"..."#`
        if (bytes[i] == b'r' || (bytes[i] == b'b' && i + 1 < bytes.len() && bytes[i + 1] == b'r'))
            && let Some((end_idx, raw_slice)) = try_scan_raw_string(src, i)
        {
            out.push_str(raw_slice);
            i = end_idx;
            continue;
        }
        // Normal string literal `"..."`
        if bytes[i] == b'"' {
            out.push('"');
            i += 1;
            while i < bytes.len() {
                let ch = src[i..].chars().next().unwrap();
                out.push(ch);
                i += ch.len_utf8();
                if ch == '\\' && i < bytes.len() {
                    let esc = src[i..].chars().next().unwrap();
                    out.push(esc);
                    i += esc.len_utf8();
                    continue;
                }
                if ch == '"' {
                    break;
                }
            }
            continue;
        }
        let ch = src[i..].chars().next().unwrap();
        out.push(ch);
        i += ch.len_utf8();
    }
    out
}

fn try_scan_raw_string(src: &str, start: usize) -> Option<(usize, &str)> {
    let bytes = src.as_bytes();
    let mut i = start;
    if bytes[i] == b'b' {
        i += 1;
    }
    if i >= bytes.len() || bytes[i] != b'r' {
        return None;
    }
    // Must not be part of an identifier like `bar`
    if start > 0 && (bytes[start - 1].is_ascii_alphanumeric() || bytes[start - 1] == b'_') {
        return None;
    }
    i += 1;
    let mut hashes = 0usize;
    while i < bytes.len() && bytes[i] == b'#' {
        hashes += 1;
        i += 1;
    }
    if i >= bytes.len() || bytes[i] != b'"' {
        return None;
    }
    i += 1;
    while i < bytes.len() {
        if bytes[i] == b'"' {
            let mut close_hashes = 0usize;
            let mut j = i + 1;
            while j < bytes.len() && bytes[j] == b'#' && close_hashes < hashes {
                close_hashes += 1;
                j += 1;
            }
            if close_hashes == hashes {
                return Some((j, &src[start..j]));
            }
        }
        i += 1;
    }
    None
}

/// Extracts all string literal contents (`"..."` and `r#"..."#`) from comment-stripped Rust code.
fn extract_string_literals(code_no_comments: &str) -> Vec<String> {
    let bytes = code_no_comments.as_bytes();
    let mut literals = Vec::new();
    let mut i = 0;

    while i < bytes.len() {
        if (bytes[i] == b'r' || (bytes[i] == b'b' && i + 1 < bytes.len() && bytes[i + 1] == b'r'))
            && let Some((end_idx, raw_slice)) = try_scan_raw_string(code_no_comments, i)
        {
            let first_quote = raw_slice.find('"').unwrap();
            let last_quote = raw_slice.rfind('"').unwrap();
            literals.push(raw_slice[first_quote + 1..last_quote].to_owned());
            i = end_idx;
            continue;
        }
        if bytes[i] == b'"' {
            i += 1;
            let mut val = String::new();
            while i < bytes.len() {
                let ch = code_no_comments[i..].chars().next().unwrap();
                i += ch.len_utf8();
                if ch == '\\' && i < bytes.len() {
                    let esc = code_no_comments[i..].chars().next().unwrap();
                    i += esc.len_utf8();
                    match esc {
                        '\\' => val.push('\\'),
                        '"' => val.push('"'),
                        'n' => val.push('\n'),
                        'r' => val.push('\r'),
                        't' => val.push('\t'),
                        other => {
                            val.push('\\');
                            val.push(other);
                        }
                    }
                    continue;
                }
                if ch == '"' {
                    break;
                }
                val.push(ch);
            }
            literals.push(val);
            continue;
        }
        // Skip char literals `'x'` / `'\''` so `'"'` doesn't start a string literal!
        if bytes[i] == b'\'' {
            if i + 2 < bytes.len() && bytes[i + 1] != b'\\' && bytes[i + 2] == b'\'' {
                i += 3;
                continue;
            }
            if i + 3 < bytes.len() && bytes[i + 1] == b'\\' && bytes[i + 3] == b'\'' {
                i += 4;
                continue;
            }
        }
        let ch = code_no_comments[i..].chars().next().unwrap();
        i += ch.len_utf8();
    }
    literals
}

fn contains_ident_token(code: &str, target: &str) -> bool {
    code.split(|c: char| !(c.is_ascii_alphanumeric() || c == '_'))
        .any(|tok| tok == target)
}

#[test]
fn core_and_lsp_are_100_percent_syntax_free() {
    let src_root = formula_core_src_dir();
    let mut files = Vec::new();
    collect_rs_files(&src_root.join("parse/core"), &mut files);
    collect_rs_files(&src_root.join("lsp"), &mut files);
    assert!(
        !files.is_empty(),
        "expected parse/core/*.rs files to exist for architecture audit"
    );

    let forbidden_idents = [
        "unsafe",
        "OnceLock",
        "LazyLock",
        "thread_local",
        "RwLock",
        "Mutex",
        "RefCell",
        "Cell",
        "AtomicU64",
        "AtomicUsize",
        "AtomicU32",
        "AtomicBool",
        "reconstruct_text",
        "is_strict",
        "SemanticKind",
        "classify_char",
        "style_math_char",
    ];
    let forbidden_module_paths = [
        "crate::symbols",
        "super::symbols",
        "crate::variants",
        "super::variants",
        "parse::elements",
        "super::elements",
        "ErrorId::",
    ];
    let forbidden_literal_substrings = [
        r"\frac",
        r"\dfrac",
        r"\tfrac",
        r"\cfrac",
        r"\binom",
        r"\over",
        r"\choose",
        r"\atop",
        r"\sqrt",
        r"\verb",
        r"\left",
        r"\right",
        r"\middle",
        r"\begingroup",
        r"\endgroup",
        r"\begin",
        r"\end",
        r"\ce",
        r"\pu",
        r"\AxiomC",
        r"\UnaryInfC",
        r"\DisplayProof",
        "MathJax",
        "Undefined control sequence",
        "Extra close brace",
        "Extra open brace",
        "Missing argument",
        "Ambiguous use",
        "Runaway argument",
        "Misplaced &",
        "verbatim argument",
    ];
    let forbidden_exact_literals = [
        "align",
        "align*",
        "matrix",
        "pmatrix",
        "bmatrix",
        "array",
        "cases",
        "prooftree",
        "CD",
    ];

    for file in &files {
        let raw = fs::read_to_string(file)
            .unwrap_or_else(|e| panic!("failed to read {}: {e}", file.display()));
        let code = strip_comments_preserve_strings(&raw);

        for ident in forbidden_idents {
            assert!(
                !contains_ident_token(&code, ident),
                "forbidden identifier `{ident}` found in syntax-agnostic kernel file {}",
                file.display()
            );
        }
        assert!(
            !code.contains("static mut"),
            "forbidden `static mut` found in {}",
            file.display()
        );
        for mod_path in forbidden_module_paths {
            assert!(
                !code.contains(mod_path),
                "forbidden upward or syntax dependency `{mod_path}` found in {}",
                file.display()
            );
        }

        let literals = extract_string_literals(&code);
        for lit in &literals {
            for sub in forbidden_literal_substrings {
                assert!(
                    !lit.contains(sub),
                    "hardcoded TeX/MathJax literal substring {sub:?} inside {lit:?} leaked into kernel file {}",
                    file.display()
                );
            }
            for exact in forbidden_exact_literals {
                assert!(
                    lit != exact,
                    "hardcoded TeX environment literal {exact:?} leaked into kernel file {}",
                    file.display()
                );
            }
        }
    }
}

#[test]
fn parse_subsystem_and_elements_are_stateless_safe_and_single_path_unified() {
    let parse_dir = formula_core_src_dir().join("parse");
    let mut files = Vec::new();
    collect_rs_files(&parse_dir, &mut files);
    assert!(!files.is_empty(), "expected src/parse/*.rs files");

    for file in &files {
        // Skip test-only harness file when checking `reconstruct_text` / `is_strict`,
        // while STILL requiring zero `unsafe`, zero process globals, and zero oneshot
        // `BatchSink` / `parse_batch` / `drive_batch` paths everywhere in `src/parse/`!
        let is_test_file = file.file_name().is_some_and(|n| n == "tests.rs");
        let raw = fs::read_to_string(file)
            .unwrap_or_else(|e| panic!("failed to read {}: {e}", file.display()));
        let code = strip_comments_preserve_strings(&raw);

        for ident in [
            "unsafe",
            "OnceLock",
            "LazyLock",
            "thread_local",
            "BatchSink",
            "drive_batch",
            "drive_batch_with_reads",
            "drive_batch_probes_with_guard",
            "parse_batch",
            "parse_batch_with_reads",
            "probe_batch_reads_with_guard",
            "is_full_sink",
        ] {
            assert!(
                !contains_ident_token(&code, ident),
                "forbidden `{ident}` found in {}",
                file.display()
            );
        }
        assert!(
            !code.contains("static mut"),
            "forbidden `static mut` found in {}",
            file.display()
        );
        if !is_test_file {
            for anti_pattern in ["reconstruct_text", "is_strict"] {
                assert!(
                    !contains_ident_token(&code, anti_pattern),
                    "legacy dual-path anti-pattern `{anti_pattern}` found in {}",
                    file.display()
                );
            }
        }
        // `parse/elements/*.rs` (non-test production element modules) must never reach into
        // `parse::core` internals, spawn top-level sub-parsers (`parse_full` / `edit_parsed_formula`),
        // or depend on legacy `semantic::{commands, env_grid, extra_pkgs, lower, pkg_catalog}`!
        if !is_test_file && file.parent().is_some_and(|p| p.ends_with("elements")) {
            for subparser_call in ["parse_full", "edit_parsed_formula"] {
                assert!(
                    !contains_ident_token(&code, subparser_call),
                    "element module {} spawned top-level sub-parser `{subparser_call}` outside `Host`",
                    file.display()
                );
            }
            for forbidden_dep in [
                "parse::core",
                "super::core",
                "semantic::commands",
                "semantic::env_grid",
                "semantic::extra_pkgs",
                "semantic::lower",
                "semantic::pkg_catalog",
            ] {
                assert!(
                    !code.contains(forbidden_dep),
                    "forbidden internal/legacy dependency `{forbidden_dep}` found in syntax element module {}",
                    file.display()
                );
            }
        }
    }
}

#[test]
fn zero_g_j_y_public_identifier_audit() {
    let notice_path = formula_core_src_dir().join("parse/notice.rs");
    let raw = fs::read_to_string(&notice_path)
        .unwrap_or_else(|e| panic!("failed to read {}: {e}", notice_path.display()));
    let code = strip_comments_preserve_strings(&raw);

    // Public-destined diagnostic API section begins at `enum CodeUnit` (`docs/parse-lsp-architecture.md` §4.1, §7.1 #4).
    let public_section_idx = code
        .find("enum CodeUnit")
        .expect("expected `enum CodeUnit` in parse/notice.rs");
    let section = &code[public_section_idx..];

    let mut checked_idents = Vec::new();
    let mut in_enum_body: Option<String> = None;
    let mut brace_depth = 0i32;
    let mut enum_depth = 0i32;

    for line in section.lines() {
        let trimmed = line.trim();
        // Skip `ErrorId` internal string-constant table (`pub(crate) struct ErrorId` is internal-only;
        // `Notice.code` exposes `&'static str`).
        let prev_depth = brace_depth;
        for ch in trimmed.chars() {
            if ch == '{' {
                brace_depth += 1;
            } else if ch == '}' {
                brace_depth -= 1;
            }
        }

        if let Some(ref en_name) = in_enum_body {
            if brace_depth < enum_depth {
                in_enum_body = None;
            } else if en_name != "ErrorId"
                && !trimmed.starts_with('#')
                && !trimmed.is_empty()
                && prev_depth == enum_depth
            {
                let variant_ident: String = trimmed
                    .chars()
                    .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
                    .collect();
                if !variant_ident.is_empty() {
                    checked_idents.push(format!("{en_name}::{variant_ident}"));
                }
                // Also check named fields inside struct-like enum variants (`Strict { seq: u32, strict_offset: u32 }`):
                if let (Some(ob), Some(cb)) = (trimmed.find('{'), trimmed.find('}')) {
                    for field_part in trimmed[ob + 1..cb].split(',') {
                        if let Some((fname, _)) = field_part.split_once(':') {
                            let f = fname.trim();
                            if !f.is_empty() {
                                checked_idents.push(format!("{en_name}::{variant_ident}.{f}"));
                            }
                        }
                    }
                }
            }
        }

        // Check `pub` / `pub(crate)` struct, enum, field, and fn declarations (excluding internal `ErrorId` table):
        if (trimmed.starts_with("pub ") || trimmed.starts_with("pub(crate) "))
            && !trimmed.contains("ErrorId")
            && !trimmed.starts_with("pub(crate) const ")
        {
            let rest = trimmed
                .strip_prefix("pub(crate) ")
                .or_else(|| trimmed.strip_prefix("pub "))
                .unwrap()
                .trim();
            let rest = rest.strip_prefix("const ").unwrap_or(rest).trim();

            if let Some(after_kw) = rest.strip_prefix("struct ") {
                let name = take_ident(after_kw);
                checked_idents.push(name);
            } else if let Some(after_kw) = rest.strip_prefix("enum ") {
                let name = take_ident(after_kw);
                in_enum_body = Some(name.clone());
                enum_depth = brace_depth;
                checked_idents.push(name);
            } else if let Some(after_kw) = rest.strip_prefix("fn ") {
                let name = take_ident(after_kw);
                checked_idents.push(name);
            } else if let Some((field_name, _)) = rest.split_once(':') {
                let name = field_name.trim().to_owned();
                checked_idents.push(name);
            }
        }
    }

    assert!(
        checked_idents.len() >= 20,
        "expected to audit >= 20 public-destined diagnostic identifiers, got {checked_idents:?}"
    );
    for id in &checked_idents {
        let leaf = id.rsplit([':', '.']).next().unwrap_or(id);
        let lower = leaf.to_ascii_lowercase();
        assert!(
            !lower.contains(['g', 'j', 'y']),
            "public-destined diagnostic identifier `{id}` violates zero-`g/j/y` naming rule!"
        );
    }
}

fn take_ident(s: &str) -> String {
    s.trim()
        .chars()
        .take_while(|c| c.is_ascii_alphanumeric() || *c == '_')
        .collect()
}
