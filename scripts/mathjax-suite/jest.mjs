// A recording stand-in for @jest/globals: runs each test once, in order.
export const scopes = [{name: '', before: [], tests: [], children: []}];
let current = scopes[0];
export function describe(name, fn) {
  const scope = {name, before: [], tests: [], children: [], parent: current};
  current.children.push(scope);
  const saved = current; current = scope; fn(); current = saved;
}
export const beforeEach = (fn) => current.before.push(fn);
export const beforeAll = (fn) => fn();
export const afterAll = () => {};
export const afterEach = () => {};
export function it(name, fn) { current.children.push({test: name, fn}); }
export const test = it;
it.each = () => () => {};
const sink = new Proxy(function () {}, {get: (_, k) => k === 'then' ? undefined : sink, apply: () => sink});
export const expect = () => sink;
export const jest = sink;
export async function runAll(onTest) {
  const walk = async (scope, befores, path) => {
    for (const c of scope.children) {
      if (c.test !== undefined) {
        onTest([...path, c.test].join(' > '));
        try { for (const b of befores) await b(); await c.fn(); } catch (e) { onTest(null, e); }
      } else {
        await walk(c, [...befores, ...c.before], [...path, c.name]);
      }
    }
  };
  await walk(scopes[0], scopes[0].before, []);
}
