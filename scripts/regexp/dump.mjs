// Lists the regular expressions of MathJax's TeX input (`ts/input/tex/`):
// for each literal, and each `new RegExp(...)`, where it is, its source
// and its flags, as `testdata/regexp/mathjax.tsv` holds them.
//
//   npm install && node dump.mjs > ../../crates/formula-core/testdata/regexp/mathjax.tsv

import fs from 'node:fs';
import path from 'node:path';
import { createRequire } from 'node:module';
import ts from 'typescript';

const require = createRequire(import.meta.url);
const root = path.join(
  path.dirname(require.resolve('@mathjax/src/package.json')),
  'ts/input/tex'
);

const rows = [];

function scan(file) {
  const text = fs.readFileSync(file, 'utf8');
  const source = ts.createSourceFile(file, text, ts.ScriptTarget.Latest, true);
  const at = (node) =>
    `${path.relative(root, file)}:${source.getLineAndCharacterOfPosition(node.getStart()).line + 1}`;
  const visit = (node) => {
    if (node.kind === ts.SyntaxKind.RegularExpressionLiteral) {
      const literal = node.getText();
      const end = literal.lastIndexOf('/');
      rows.push([at(node), 'literal', literal.slice(1, end), literal.slice(end + 1)]);
    } else if (ts.isNewExpression(node) && node.expression.getText() === 'RegExp') {
      rows.push([at(node), 'new', node.arguments.map((a) => a.getText()).join(', ').replace(/\s+/g, ' '), '']);
    }
    ts.forEachChild(node, visit);
  };
  visit(source);
}

function walk(dir) {
  for (const name of fs.readdirSync(dir).sort()) {
    const file = path.join(dir, name);
    if (fs.statSync(file).isDirectory()) {
      walk(file);
    } else if (name.endsWith('.ts')) {
      scan(file);
    }
  }
}

walk(root);
const escape = (s) => s.replace(/\\/g, '\\\\').replace(/\t/g, '\\t').replace(/\n/g, '\\n');
for (const row of rows) {
  console.log(row.map(escape).join('\t'));
}
