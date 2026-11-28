// Writes mhchemParser's patterns and its machines' transition tables as
// mhchemParser builds them, for formula-core's translation to be checked
// against:
//
//   node tables.mjs <mhchemparser/esm/mhchemParser.js> <out.tsv>
//
// mhchemParser does not export its parser, so the module is copied with
// an export added. Lines: `pattern TAB name TAB re|fn TAB source` and
// `transition TAB machine TAB state TAB pattern TAB actions TAB nextState
// TAB revisit TAB toContinue`, the actions `type` or `type=JSON option`,
// separated by `;`.
import * as fs from 'fs';
import * as os from 'os';
import * as path from 'path';
import {pathToFileURL} from 'url';

const [parserFile, outFile] = process.argv.slice(2);
const copy = path.join(fs.mkdtempSync(path.join(os.tmpdir(), 'mhchem-')), 'mhchemParser.mjs');
fs.writeFileSync(copy, fs.readFileSync(parserFile, 'utf8') + '\nexport { _mhchemParser };\n');
const {_mhchemParser} = await import(pathToFileURL(copy).href);

const out = [];
for (const [name, p] of Object.entries(_mhchemParser.patterns.patterns)) {
  const re = p instanceof RegExp;
  out.push(['pattern', name, re ? 're' : 'fn', re ? p.source : ''].join('\t'));
}
for (const [machine, m] of Object.entries(_mhchemParser.stateMachines)) {
  for (const [state, list] of Object.entries(m.transitions)) {
    for (const t of list) {
      const actions = t.task.action_
        .map((a) => a.type_ + (a.option === undefined ? '' : '=' + JSON.stringify(a.option)))
        .join(';');
      out.push(
        [
          'transition', machine, state, t.pattern, actions, t.task.nextState ?? '',
          t.task.revisit ? 1 : 0, t.task.toContinue ? 1 : 0,
        ].join('\t'),
      );
    }
  }
}
fs.writeFileSync(outFile, out.join('\n') + '\n');
