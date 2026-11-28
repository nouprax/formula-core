// Writes each package's token maps as Rust (src/tex/<package>/mappings.rs)
// from the JSON dump.mjs makes.
import * as fs from 'fs';
const [dumpFile, outDir, ...only] = process.argv.slice(2);
const dump = JSON.parse(fs.readFileSync(dumpFile, 'utf8'));

const snake = (name) => name.replace(/LaTeX/g, 'Latex').replace(/TeX/g, 'Tex')
  .replace(/([a-z0-9])([A-Z])/g, '$1_$2').replace(/([A-Z])([A-Z][a-z])/g, '$1_$2').toLowerCase();
const constName = (name) => name.replace(/[^A-Za-z0-9]+/g, '_').replace(/([a-z0-9])([A-Z])/g, '$1_$2').toUpperCase();
const rustStr = (s) => '"' + [...s].map(c => {
  const n = c.codePointAt(0);
  if (c === '"' || c === '\\') return '\\' + c;
  if (c === '\n') return '\\n'; if (c === '\t') return '\\t'; if (c === '\r') return '\\r';
  if (n < 0x20 || (n >= 0x7f && n < 0xa0) || n === 0xa0 || (n >= 0x2000 && n <= 0x200f) || (n >= 0x2028 && n <= 0x202f) || n === 0xfeff || n >= 0xe000 && n <= 0xf8ff)
    return '\\u{' + n.toString(16) + '}';
  return c;
}).join('') + '"';
// A MathJax function's Rust path: "base/BaseMethods.Open" -> crate::tex::base::methods::open.
const modOf = (file) => {
  const parts = file.split('/');
  const last = parts.pop();
  const rustFile = last === 'ParseMethods' ? 'parse_methods'
    : last.endsWith('Methods') ? 'methods' : last.endsWith('Configuration') ? 'configuration'
    : last.endsWith('Util') ? 'util' : snake(last);
  return ['crate::tex', ...parts.map(p => p.toLowerCase()), rustFile].join('::');
};
const packageDir = (name) => name.replace(/^text-/, 'textmacros/text_').replace(/-/g, '_');
// A function a module does not export is its package's configuration's.
let currentPackage = '';
const fnPath = (owner) => {
  if (!owner) return null;
  if (owner.startsWith('?')) return `crate::tex::${packageDir(currentPackage).replace(/\//g, '::')}::configuration::${snake(owner.slice(1))}`;
  const m = owner.match(/^([^.#]*)[.#](?:[A-Za-z]+\.)?([A-Za-z0-9_]+)$/);
  if (!m) return 'UNKNOWN_' + owner;
  // MathJax names two methods \`Rule\` and \`rule\`.
  const renames = {'base/BaseMethods.Rule': 'rule_box'};
  const id = renames[owner] ?? snake(m[2]);
  return modOf(m[1]) + '::' + (['break', 'macro', 'move', 'box', 'type', 'ref', 'self', 'use', 'mod', 'fn', 'let', 'loop', 'match', 'where', 'impl', 'in', 'as', 'struct', 'enum', 'trait', 'const', 'static', 'super', 'crate', 'mut', 'return', 'if', 'else', 'for', 'while', 'pub', 'true', 'false', 'dyn', 'async', 'await', 'yield', 'try', 'override', 'final', 'virtual', 'abstract', 'become', 'do', 'priv', 'typeof', 'unsized', 'gen'].includes(id) ? 'r#' + id : id);
};
const arg = (a) => a === null ? 'Arg::Null' : typeof a === 'boolean' ? `Arg::Bool(${a})`
  : typeof a === 'number' ? `Arg::Num(${Number.isInteger(a) ? a + '.0' : a})` : `Arg::Str(Cow::Borrowed(${rustStr(a)}))`;
const attrs = (o) => o ? `Some(&[${Object.entries(o).map(([k, v]) => `(${rustStr(k)}, ${arg(v)})`).join(', ')}])` : 'None';
const regexps = {'/^\\\\/': "|t| t.starts_with('\\\\')", '/[-*]/i': "|t| t.contains(['-', '*'])"};

for (const [pkg, conf] of Object.entries(dump)) {
  if (pkg.startsWith('@') || (only.length && !only.includes(pkg))) continue;
  currentPackage = pkg;
  const seen = new Set();
  const statics = [], registers = [];
  for (const [name, list] of Object.entries(conf.maps)) {
    for (const e of [list].flat()) {
      if (e.missing || seen.has(name)) continue;
      seen.add(name);
      const C = constName(name);
      const parser = fnPath(e.parser);
      switch (e.type) {
        case 'RegExpMap':
          registers.push(`r.register(Rc::new(RegExpMap::new(${rustStr(name)}, ${parser}, ${regexps[e.regexp] ?? 'UNKNOWN_REGEXP'})));`);
          break;
        case 'CharacterMap': case 'DelimiterMap': {
          statics.push(`/// \`${name}\`.\npub static ${C}: LazyLock<HashMap<&'static str, Token>> = LazyLock::new(|| {\n    char_map(&[\n${e.entries.map(([k, c, a]) => `        (${rustStr(k)}, ${c === null ? 'None' : 'Some(' + rustStr(c) + ')'}, ${attrs(a)}),`).join('\n')}\n    ])\n});`);
          const map = `CharacterMap::new(${rustStr(name)}, ${parser ? 'Some(' + parser + ')' : 'None'}, Some(&*${C}))`;
          registers.push(`r.register(Rc::new(${e.type === 'DelimiterMap' ? `DelimiterMap(${map})` : map}));`);
          break;
        }
        case 'MacroMap': case 'CommandMap': case 'EnvironmentMap': {
          const T = e.type === 'EnvironmentMap' ? 'EnvMacro' : 'Macro';
          statics.push(`/// \`${name}\`.\npub static ${C}: LazyLock<HashMap<&'static str, ${T}>> = LazyLock::new(|| {\n    macro_map(&[\n${e.entries.map(([k, f, a]) => `        (${rustStr(k)}, ${fnPath(f)} as _, &[${(a || []).map(arg).join(', ')}]),`).join('\n')}\n    ])\n});`);
          registers.push(e.type === 'EnvironmentMap'
            ? `r.register(Rc::new(EnvironmentMap::new(${rustStr(name)}, ${parser}, Some(&*${C}))));`
            : `r.register(Rc::new(${e.type}::new(${rustStr(name)}, Some(&*${C}))));`);
          break;
        }
      }
    }
  }
  if (pkg === 'base') {
    for (const extra of ['remap', 'not_remap']) {
      const C = constName(extra);
      statics.push(`/// \`${extra}\`.\npub static ${C}: LazyLock<HashMap<&'static str, Token>> = LazyLock::new(|| {\n    char_map(&[\n${dump['@' + extra].map(([k, c, a]) => `        (${rustStr(k)}, ${c === null ? 'None' : 'Some(' + rustStr(c) + ')'}, ${attrs(a)}),`).join('\n')}\n    ])\n});`);
      registers.push(`r.register(Rc::new(CharacterMap::new(${rustStr(extra)}, None, Some(&*${C}))));`);
    }
  }
  const dir = `${outDir}/${packageDir(pkg)}`;
  fs.mkdirSync(dir, {recursive: true});
  const src = `//! The token maps of MathJax's \`${pkg}\` package, generated from MathJax
//! 4.1.3 by \`scripts/gen-tex-maps.mjs\`; do not edit.

#![allow(clippy::all, unused_imports)]

use std::borrow::Cow;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::LazyLock;

use crate::tex::map_handler::MapHandler;
use crate::tex::token::{Macro, Token};
use crate::tex::token_map::*;
use crate::tex::types::Arg;

${statics.join('\n\n')}

/// Registers the package's maps.
pub fn register(r: &mut MapHandler) {
${registers.map(l => '    ' + l).join('\n')}
}
`;
  fs.writeFileSync(`${dir}/mappings.rs`, src);
  console.log(pkg, '->', `${dir}/mappings.rs`, statics.length, 'maps');
}
