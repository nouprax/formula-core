import {TeX} from '@mathjax/src/js/input/tex.js';
import {HTMLDocument} from '@mathjax/src/js/handlers/html/HTMLDocument.js';
import {liteAdaptor} from '@mathjax/src/js/adaptors/liteAdaptor.js';
import {STATE} from '@mathjax/src/js/core/MathItem.js';
import {SerializedMmlVisitor} from '@mathjax/src/js/core/MmlTree/SerializedMmlVisitor.js';
import {Package} from '@mathjax/src/js/components/package.js';
import {SVG} from '@mathjax/src/js/output/svg.js';
import '@mathjax/src/js/input/tex/action/ActionConfiguration.js';
import '@mathjax/src/js/input/tex/ams/AmsConfiguration.js';
import '@mathjax/src/js/input/tex/amscd/AmsCdConfiguration.js';
import '@mathjax/src/js/input/tex/autoload/AutoloadConfiguration.js';
import '@mathjax/src/js/input/tex/base/BaseConfiguration.js';
import '@mathjax/src/js/input/tex/bbm/BbmConfiguration.js';
import '@mathjax/src/js/input/tex/bboldx/BboldxConfiguration.js';
import '@mathjax/src/js/input/tex/bbox/BboxConfiguration.js';
import '@mathjax/src/js/input/tex/begingroup/BegingroupConfiguration.js';
import '@mathjax/src/js/input/tex/boldsymbol/BoldsymbolConfiguration.js';
import '@mathjax/src/js/input/tex/braket/BraketConfiguration.js';
import '@mathjax/src/js/input/tex/bussproofs/BussproofsConfiguration.js';
import '@mathjax/src/js/input/tex/cancel/CancelConfiguration.js';
import '@mathjax/src/js/input/tex/cases/CasesConfiguration.js';
import '@mathjax/src/js/input/tex/centernot/CenternotConfiguration.js';
import '@mathjax/src/js/input/tex/color/ColorConfiguration.js';
import '@mathjax/src/js/input/tex/colortbl/ColortblConfiguration.js';
import '@mathjax/src/js/input/tex/colorv2/ColorV2Configuration.js';
import '@mathjax/src/js/input/tex/configmacros/ConfigMacrosConfiguration.js';
import '@mathjax/src/js/input/tex/dsfont/DsfontConfiguration.js';
import '@mathjax/src/js/input/tex/empheq/EmpheqConfiguration.js';
import '@mathjax/src/js/input/tex/enclose/EncloseConfiguration.js';
import '@mathjax/src/js/input/tex/extpfeil/ExtpfeilConfiguration.js';
import '@mathjax/src/js/input/tex/fontsizev3/FontSizeV3Configuration.js';
import '@mathjax/src/js/input/tex/gensymb/GensymbConfiguration.js';
import '@mathjax/src/js/input/tex/html/HtmlConfiguration.js';
import '@mathjax/src/js/input/tex/mathtools/MathtoolsConfiguration.js';
import '@mathjax/src/js/input/tex/mhchem/MhchemConfiguration.js';
import '@mathjax/src/js/input/tex/newcommand/NewcommandConfiguration.js';
import '@mathjax/src/js/input/tex/noerrors/NoErrorsConfiguration.js';
import '@mathjax/src/js/input/tex/noundefined/NoUndefinedConfiguration.js';
import '@mathjax/src/js/input/tex/physics/PhysicsConfiguration.js';
import '@mathjax/src/js/input/tex/require/RequireConfiguration.js';
import '@mathjax/src/js/input/tex/setoptions/SetOptionsConfiguration.js';
import '@mathjax/src/js/input/tex/tagformat/TagFormatConfiguration.js';
import '@mathjax/src/js/input/tex/texhtml/TexHtmlConfiguration.js';
import '@mathjax/src/js/input/tex/textcomp/TextcompConfiguration.js';
import '@mathjax/src/js/input/tex/textmacros/TextMacrosConfiguration.js';
import '@mathjax/src/js/input/tex/unicode/UnicodeConfiguration.js';
import '@mathjax/src/js/input/tex/units/UnitsConfiguration.js';
import '@mathjax/src/js/input/tex/upgreek/UpgreekConfiguration.js';
import '@mathjax/src/js/input/tex/verb/VerbConfiguration.js';
import {expect} from './jest.mjs';
import * as fs from 'fs';
for (const c of fs.readFileSync(new URL('./configs.txt', import.meta.url), 'utf8').trim().split('\n')) {
  Package.packages.set('[tex]/' + c.split('/')[2], {isLoaded: true, hasFailed: false, checkNoLoad() {}});
}
const adaptor = liteAdaptor();
const visitor = new SerializedMmlVisitor();
export const state = {file: '', test: '', records: []};
let setup = null;
const safe = (o) => JSON.parse(JSON.stringify(o, (k, v) =>
  typeof v === 'function' || v instanceof RegExp ? '__opaque__' : v) ?? 'null');
export function setupTex(packages = ['base'], options = {}, output = false) {
  const tex = new TeX(Object.assign({}, {packages}, {formatError(jax, err) { throw err; }}, options));
  // An output jax, for the packages that measure what they make
  // (bussproofs).
  const html = new HTMLDocument('', adaptor, output ? {InputJax: tex, OutputJax: new SVG()} : {InputJax: tex});
  setup = {packages: safe(packages), options: safe(options), html};
}
export const setupTexWithOutput = (packages, options) => setupTex(packages, options, true);
export const setupTexRender = setupTex;
export const setupTexTypeset = setupTex;
export const setupTexPage = setupTex;
export const setupComponents = async () => {};
function run(tex, display, expectError) {
  const rec = {file: state.file, test: state.test, packages: setup?.packages, options: setup?.options, tex, display, expectError};
  try {
    rec.mml = visitor.visitTree(setup.html.convert(tex, {display, end: STATE.CONVERT}));
  } catch (e) {
    rec.error = e.message ?? String(e); rec.errorId = e.id;
  }
  state.records.push(rec);
  return rec;
}
export function tex2mml(tex, display = true) { const r = run(tex, display, false); return r.mml ?? ''; }
export const render2mml = tex2mml;
export const typeset2mml = async (t, d) => tex2mml(t, d);
export const page2mml = async () => [];
export function expectTexError(tex, display = true) { const r = run(tex, display, true); return expect(r.error); }
export const expectTypesetError = expectTexError;
export const trapErrors = (code) => { try { code(); return ''; } catch (e) { return e.message; } };
export const trapOutput = (m, code) => { code(); return ''; };
export const getTokens = () => ({});
export const toMathML = (n) => visitor.visitTree(n);
export const throwTexErrors = {};
export const throwCompileErrors = {options: {}};
