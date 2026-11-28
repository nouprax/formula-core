// Dumps MathJax's token maps (per configuration) as JSON.
import {MapHandler} from '@mathjax/src/js/input/tex/MapHandler.js';
import {ConfigurationHandler} from '@mathjax/src/js/input/tex/Configuration.js';
import * as TM from '@mathjax/src/js/input/tex/TokenMap.js';
import * as fs from 'fs';
const configs = fs.readFileSync(new URL('../suite/configs.txt', import.meta.url), 'utf8').trim().split('\n');
for (const c of configs) await import('@mathjax/src/js/' + c);
const out = {};
import {owners} from './owners.mjs';
const own = await owners();
const fname = f => f ? (own.get(f) ?? ('?' + (f.name || 'anon'))) : null;
for (const name of ConfigurationHandler.keys()) {
  const conf = ConfigurationHandler.get(name);
  const maps = {};
  for (const [kind, list] of Object.entries(conf.handler)) {
    for (const m of list) {
      const map = MapHandler.getMap(m);
      if (!map) { maps[m] = {missing: true, kind}; continue; }
      const entry = {type: map.constructor.name, kind, parser: fname(map._parser)};
      if (map.map) {
        entry.entries = [...map.map.entries()].map(([k, v]) => v.func !== undefined
          ? [k, fname(v.func), v.args]
          : [k, v.char, v.attributes]);
      } else if (map._regExp) entry.regexp = String(map._regExp);
      (maps[m] ??= []).push ? maps[m].push(entry) : (maps[m] = [maps[m], entry]);
    }
  }
  out[name] = {
    handler: conf.handler, fallback: Object.fromEntries(Object.entries(conf.fallback).map(([k, f]) => [k, fname(f)])),
    items: Object.keys(conf.items), tags: Object.keys(conf.tags), options: conf.options,
    priority: conf.priority, parser: conf.parser, init: fname(conf.init), config: fname(conf.config),
    pre: conf.preprocessors.map(([f, p]) => [fname(f), p]), post: conf.postprocessors.map(([f, p]) => [fname(f), p]),
    maps,
  };
}
for (const extra of ['remap', 'not_remap']) {
  const map = MapHandler.getMap(extra);
  out['@' + extra] = [...map.map.entries()].map(([k, v]) => [k, v.char, v.attributes]);
}
fs.writeFileSync(process.argv[2], JSON.stringify(out, (k, v) => v instanceof RegExp ? String(v) : typeof v === 'function' ? '<fn ' + v.name + '>' : v, 1));
