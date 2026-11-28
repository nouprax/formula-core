// Maps each function MathJax's TeX input exports to where it is defined.
import * as fs from 'fs';
import * as path from 'path';
const root = new URL('../node_modules/@mathjax/src/mjs/input/tex/', import.meta.url).pathname;
export async function owners() {
  const owner = new Map();
  const files = [];
  const walk = d => { for (const f of fs.readdirSync(d)) { const p = path.join(d, f); fs.statSync(p).isDirectory() ? walk(p) : p.endsWith('.js') && files.push(p); } };
  walk(root);
  const rank = (f) => { const r = path.relative(root, f); return r.startsWith('ParseMethods') ? 0 : r.startsWith('base/') ? 1 : r.includes('/') ? 3 : 2; };
  files.sort((a, b) => rank(a) - rank(b) || a.localeCompare(b));
  for (const f of files) {
    const rel = path.relative(root, f).replace(/\.js$/, '');
    let mod; try { mod = await import(f); } catch { continue; }
    for (const [ex, val] of Object.entries(mod)) {
      if (typeof val === 'function' && !owner.has(val)) owner.set(val, rel + '#' + (ex === 'default' ? val.name : ex));
      else if (val && typeof val === 'object') for (const [k, v] of Object.entries(val)) if (typeof v === 'function' && !owner.has(v)) owner.set(v, rel + '.' + (ex === 'default' ? '' : ex + '.') + k);
    }
  }
  return owner;
}
