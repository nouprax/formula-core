// Writes the inputs formula-core's mhchemParser translation is checked
// on, each with the TeX mhchemParser 4.2.1 (the version MathJax 4.1.3
// uses) writes for it, or the id of the error it throws:
//
//   node cases.mjs <mhchemparser/esm/mhchemParser.js> <manual.html> \
//     <test-dist.html> <Mhchem.test.ts> <out.tsv> [random count] [seed]
//
// The inputs: the examples of mhchem's manual (mhchem.github.io/MathJax-mhchem,
// its `::::` lines), mhchemParser's own tests (test/test-dist.html), the
// formulas of MathJax's mhchem testsuite (parsed as mhchemParser's `tex`
// machine reads TeX), and random strings of mhchem's tokens. Each line is
// `type TAB input TAB output`, with `\`, tab and newline written `\\`,
// `\t` and `\n`; an error's output is `!` and its id.
import * as fs from 'fs';
import {pathToFileURL} from 'url';

const [parserFile, manualFile, distFile, suiteFile, outFile, count = '3000', seed = '1'] =
  process.argv.slice(2);
const {mhchemParser} = await import(pathToFileURL(parserFile).href);

const cases = [];
const seen = new Set();
const add = (type, input) => {
  const key = type + '\t' + input;
  if (seen.has(key)) return;
  seen.add(key);
  cases.push([type, input]);
};

// The manual's examples: `:::: input`, `::::$ tex`, `::::pu input`, each
// with an optional ` % comment`.
const decode = (s) =>
  s.replace(/&lt;/g, '<').replace(/&gt;/g, '>').replace(/&quot;/g, '"').replace(/&amp;/g, '&');
for (const line of fs.readFileSync(manualFile, 'utf8').split('\n')) {
  const m = line.match(/^::::(\$|pu)? (.*)$/);
  if (!m) continue;
  const input = decode(m[2].replace(/\s+%.*$/, ''));
  add(m[1] === '$' ? 'tex' : m[1] === 'pu' ? 'pu' : 'ce', input);
}

// mhchemParser's tests: `test(type, input, expected)`.
const dist = fs.readFileSync(distFile, 'utf8');
for (const m of dist.matchAll(/^test\((.*)\);?\s*$/gm)) {
  const [type, input] = eval('[' + m[1] + ']');
  add(type, input);
}

// MathJax's testsuite: the TeX of each `tex2mml('...')`.
const suite = fs.readFileSync(suiteFile, 'utf8');
for (const m of suite.matchAll(/tex2mml\(\s*('(?:[^'\\]|\\.)*')/g)) {
  add('tex', eval(m[1]));
}

// Inputs at the edges: line terminators, characters outside the BMP,
// unclosed groups, every bond, errors, and deep nesting.
for (const [type, input] of [
  ['ce', 'A\rB'], ['ce', 'a b'], ['ce', '\u{1D400}2'], ['ce', 'H2O\u{1F600}'], ['pu', '12\u{1D400}'],
  ['ce', '${'], ['ce', '^{'], ['ce', '_{abc'], ['ce', '\\ce{'], ['ce', '\\frac{a}'], ['ce', '\\color{red}'],
  ['ce', ' '], ['pu', ' '], ['ce', '\t'], ['ce', 'A\nB'], ['ce', 'A−B'],
  ['ce', 'A…'], ['ce', '$a$-'], ['ce', '$a.$-'], ['ce', 'x-'], ['ce', '\\alpha-'], ['ce', '\\alpha -'],
  ['ce', 'A ->[$\\}$] B'], ['ce', '$\\}$'], ['ce', '\\bond{foo}'], ['ce', '\\bond{~-}'], ['ce', 'A~=B'],
  ['ce', 'A-~-B'], ['ce', 'A\\bond{~--}B'], ['ce', 'A\\bond{....}B'], ['ce', 'A\\bond{->}B'],
  ['pu', '1234567.1234567 kJ'], ['pu', '12345,67891e10 m'], ['pu', '1.2(34) x 10^{-3} m'],
  ['pu', '+-1e3'], ['pu', '+/-3^2'], ['pu', '\\pm 3 \\times 10^5 J'], ['pu', '^3 m'],
  ['ce', '{}^{14}_{6}C'], ['ce', 'H^{3}HO'], ['ce', 'NO_{(g)}'], ['ce', "A'"],
  ['ce', 'Fe^{II}Fe^{III}2O4'], ['ce', 'Fe^{+III}'], ['ce', 'Fe^{\\pm 0}'], ['ce', '-IV'],
  ['ce', 'A + B ->T[text][more] C'], ['ce', 'A ->M[x^2][y] C'], ['ce', 'A ->C[x][y] C'],
  ['ce', 'A \\longrightarrow B'], ['ce', '\\text{\\longleftrightarrows}'], ['pu', '\\rightarrow'],
  ['ce', 'H2O + '.repeat(100)], ['pu', '1'.repeat(200) + ' kJ'],
]) add(type, input);
for (const [open, close, depth] of [['^{\\ce{', '}}Y', 6], ['\\ce{', '}', 60], ['(', ')', 60]]) {
  let s = 'X';
  for (let i = 0; i < depth; i++) s = open + s + close;
  add('ce', s);
}

// Random strings of tokens, from a seeded generator.
let state = Number(seed) >>> 0 || 1;
const random = () => {
  state ^= state << 13;
  state >>>= 0;
  state ^= state >>> 17;
  state ^= state << 5;
  state >>>= 0;
  return state / 4294967296;
};
const pick = (list) => list[Math.floor(random() * list.length)];
const ceTokens = [
  'H', 'O', 'C', 'Cl', 'Fe', 'Hg', 'NH4', 'SO4', 'A', 'B', 'X', 'e', 'n', 'x', 'i', 'p', 's', 'd',
  'sp', '2p', '1s', 'pH', 'iPr', 'M', 'T', 'v', 'IV', 'II', '0', '1', '2', '3', '10', '99', '0.5',
  '1/2', 'n/2', ' ', ' ', ' ', '+', '-', '--', '=', '#', '~', '~-', '~=', '-~-', '^', '_', '^2+',
  '^-', '_2', '_{', '^{', '{', '}', '{}', '(', ')', '[', ']', '\\{', '\\}', '(aq)', '(s)', '(l)',
  '($c$)', '->', '<-', '<=>', '<->', '<-->', '<=>>', '<<=>', '->[', '<=>[', ']', '][', '.', '*',
  '...', '....', '$', '$x$', '$n$', '$2n-1$', '\\alpha', '\\mu', '\\pi ', '\\ce{', '\\pu{',
  '\\bond{', '\\frac{', '\\overset{', '\\underset{', '\\underbrace{', '}_{', '\\color{red}',
  '\\color{', 'red}{', '&', '\\\\', '\\hline', ',', ', ', ';', '/', '|', "'", '\\,', '\\;',
  '\\text{', '\\mathrm{', '\\ca', '\\approx', '\\pm', '+-', '<', '>', '<<', '>>', '+III', '-II',
  '\\cdot', '·', '•', '−', '…', '→', '⇌', 'Ag', 'K_c', 'K_{a1}', 'a', 'b',
];
const puTokens = [
  '1', '2', '12', '123', '1234', '12345', '123456', '0.5', '1.2', '1,2', '.5', '1.23456', '(12)',
  '(0.01)', 'e', 'E', 'e3', 'e-3', 'E{-3}', ' x 10^', ' \\times 10^', '*10^', '×10^', '10^3',
  '^3', '^{-1}', '^-1', '-1', '2', '-', '+', '+-', '+/-', '\\pm', ' ', ' ', ' ', 'kJ', 'mol', 'J',
  's', 'm', 'kg', 'K', 'mm2', 'mol-1', '/', '//', ' / ', ' // ', '*', '.', '°C', '^oC',
  '^{o}C', '°F', '{', '}', '(', ')', '[', ']', '\\mu', '\\Omega', '\\mu m', 'm/s', 'J*s',
  '{kJ}', '=', '<', '>',
];
const n = Number(count);
for (let i = 0; cases.length < 1e9 && i < n; i++) {
  const type = random() < 0.7 ? 'ce' : 'pu';
  const tokens = type === 'ce' ? ceTokens : puTokens;
  const len = 1 + Math.floor(random() * 8);
  let input = '';
  for (let k = 0; k < len; k++) input += pick(tokens);
  add(type, input);
}

const esc = (s) => s.replace(/\\/g, '\\\\').replace(/\t/g, '\\t').replace(/\n/g, '\\n');
const out = [];
let jsErrors = 0;
for (const [type, input] of cases) {
  let result;
  try {
    result = mhchemParser.toTex(input, type);
  } catch (err) {
    if (!Array.isArray(err)) {
      // A JavaScript error, not one of mhchemParser's.
      jsErrors++;
      continue;
    }
    result = '!' + err[0];
  }
  out.push([type, esc(input), result.startsWith('!') ? result : esc(result)].join('\t'));
}
fs.writeFileSync(outFile, out.join('\n') + '\n');
console.log(`${out.length} cases written, ${jsErrors} left out (JavaScript errors)`);
