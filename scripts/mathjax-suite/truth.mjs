// Runs each record of a suite file (see select.py) in MathJax and writes
// the file again with MathJax's result: OK, or ERR: and the message of the
// error it threw or of the merror it made.
//
// Usage: node truth.mjs in.tsv out.tsv
//
// As in run.mjs, every package MathJax has counts as loaded, so \require
// and autoload work at once; an extension MathJax does not have fails to
// load, as the testsuite expects.
import {mathjax} from '@mathjax/src/mjs/mathjax.js';
import {TeX} from '@mathjax/src/mjs/input/tex.js';
import {SVG} from '@mathjax/src/mjs/output/svg.js';
import {liteAdaptor} from '@mathjax/src/mjs/adaptors/liteAdaptor.js';
import {RegisterHTMLHandler} from '@mathjax/src/mjs/handlers/html.js';
import {SerializedMmlVisitor} from '@mathjax/src/mjs/core/MmlTree/SerializedMmlVisitor.js';
import {STATE} from '@mathjax/src/mjs/core/MathItem.js';
import {Package} from '@mathjax/src/mjs/components/package.js';
import {Configuration} from '@mathjax/src/mjs/input/tex/Configuration.js';
import {CommandMap} from '@mathjax/src/mjs/input/tex/TokenMap.js';
import fs from 'fs';
import path from 'path';
import {fileURLToPath} from 'url';

const here = path.dirname(fileURLToPath(import.meta.url));
const dir = path.join(here, 'node_modules/@mathjax/src/mjs/input/tex');
for (const d of fs.readdirSync(dir)) {
  const p = path.join(dir, d);
  if (!fs.statSync(p).isDirectory()) continue;
  for (const f of fs.readdirSync(p)) {
    if (f.endsWith('Configuration.js')) await import(path.join(p, f));
  }
}
const loaded = {isLoaded: true, hasFailed: false, checkNoLoad() {}};
const failed = {isLoaded: false, hasFailed: true, checkNoLoad() {}};
const known = new Set(
  fs.readFileSync(path.join(here, 'configs.txt'), 'utf8').trim().split('\n')
    .map((c) => '[tex]/' + c.split('/')[2])
);
for (const name of known) Package.packages.set(name, loaded);
const get = Package.packages.get.bind(Package.packages);
Package.packages.get = (name) => get(name) ?? (name.startsWith('[tex]/') ? failed : undefined);

// The testsuite's own `retry` package (Begingroup.test.ts): `\retry`
// asks for a retry, as `\require` would, the first time, and does nothing
// on the retry. Every input is converted with `mathjax.handleRetriesFor`,
// as those tests do: again after each retry, until it needs none.
new CommandMap('retry', {
  retry(parser) {
    if (!parser.options.retry) {
      parser.options.retry = true;
      mathjax.retryAfter(Promise.resolve());
    }
  },
});
Configuration.create('retry', {handler: {macro: ['retry']}});

RegisterHTMLHandler(liteAdaptor());
const visitor = new SerializedMmlVisitor();
const unescape = (s) => s.replace(/\\(.)/g, (m, c) => (c === 'n' ? '\n' : c === 't' ? '\t' : c));
const escape = (s) => s.replace(/\\/g, '\\\\').replace(/\n/g, '\\n').replace(/\t/g, '\\t');
const entities = (s) =>
  s.replace(/&lt;/g, '<').replace(/&gt;/g, '>').replace(/&quot;/g, '"').replace(/&amp;/g, '&');

// formula-core's tagformat templates as MathJax's functions: `number` with
// {n} for the number, `tag` ([left, tag, right]) and `ref` with {tag}.
const tagformat = (templates) => {
  const parts = (t) => [t.slice(0, t.indexOf('{tag}')), t.slice(t.indexOf('{tag}') + 5)];
  const out = {};
  if (templates.number) out.number = (n) => templates.number.replaceAll('{n}', String(n));
  if (templates.tag) {
    const [left, right] = parts(templates.tag);
    out.tag = (tag) => [left, tag, right];
  }
  if (templates.ref) {
    const [left, right] = parts(templates.ref);
    out.ref = (tag) => left + tag + right;
  }
  return out;
};

const [input, output] = process.argv.slice(2);
const lines = fs.readFileSync(input, 'utf8').split('\n').filter((l) => l);
const out = [];
for (const line of lines) {
  const f = line.split('\t');
  let options = {};
  try {
    options = JSON.parse(f[5] || '{}');
  } catch (e) {}
  if (typeof options.digits === 'string') options.digits = new RegExp(options.digits);
  // tagformat's templates (see select.py) as the functions MathJax takes.
  if (options.tagformat) options.tagformat = tagformat(options.tagformat);
  let result;
  try {
    const packages = f[0].split(',');
    const InputJax = new TeX({packages, ...options});
    // bussproofs measures its trees with the output jax.
    const doc = mathjax.document('', packages.includes('bussproofs') ? {InputJax, OutputJax: new SVG()} : {InputJax});
    const convert = () => doc.convert(unescape(f[2]), {display: f[1] === '1', end: STATE.CONVERT});
    const mml = visitor.visitTree(await mathjax.handleRetriesFor(convert));
    const m = mml.match(/data-mjx-error="([^"]*)"/);
    result = m ? 'ERR:' + entities(m[1]) : 'OK';
  } catch (e) {
    result = 'ERR:' + (e.message ?? String(e));
  }
  f[3] = escape(result);
  out.push(f.join('\t'));
}
fs.writeFileSync(output, out.join('\n') + '\n');
console.log('records', out.length);
