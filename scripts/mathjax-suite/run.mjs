// Runs the MathJax TeX testsuite with recording helpers; writes one JSON line per input.
import * as fs from 'fs';
// A test that loads an extension leaves MathJax's loader waiting on it;
// the recording is done without it.
process.on('unhandledRejection', () => {});
process.on('uncaughtException', () => {});
import {state} from './helpers.mjs';
import {runAll, scopes} from './jest.mjs';
const dir = process.argv[2], out = process.argv[3];
const files = fs.readdirSync(dir).filter(f => f.endsWith('.test.ts')).sort();
const G = new URL('./gen/', import.meta.url).pathname; fs.mkdirSync(G, {recursive: true});
const failures = [];
for (const f of files) {
  let src = fs.readFileSync(dir + '/' + f, 'utf8')
    .replace(/from '@jest\/globals'/g, "from '../jest.mjs'")
    .replace(/'#helpers'/g, "'../helpers.mjs'")
    .replace(/'#js\/([^']*?)(\.js)?'/g, "'@mathjax/src/js/$1.js'");
  fs.writeFileSync(G + f, src);
  scopes[0].children = []; scopes[0].before = [];
  state.file = f;
  try { await import('./gen/' + f); } catch (e) { failures.push(f + ': import: ' + e.message); continue; }
  await runAll((name, err) => { if (name) state.test = name; else failures.push(f + ' ' + state.test + ': ' + err?.message); });
}
fs.writeFileSync(out, state.records.map(r => JSON.stringify(r)).join('\n') + '\n');
console.log('records', state.records.length, 'failures', failures.length);
console.log(failures.slice(0, 30).join('\n'));
process.exit(0);
