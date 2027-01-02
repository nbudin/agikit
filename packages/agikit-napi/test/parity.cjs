// Checks that the three builds behave the same: native, the same napi bindings as wasm, and the
// wasm-bindgen build that they are replacing. Build all three first, then run `yarn test:parity`.
const assert = require('assert');
const fs = require('fs');
const os = require('os');
const path = require('path');

const bindgen = require('../../core/dist/node/pkg/agikit_core.js');
const native = require('../index.js');
assert(!native.__napiBindingTarget?.startsWith('wasm'), 'the native module is not built: yarn build:native');

const backends = {
  native,
  napiWasm: require('../agikit.wasip1.cjs'),
  bindgen: {
    formatLogicScript: bindgen.formatLogicScript,
    buildProject: (fileSystem, basePath) => new bindgen.Project(fileSystem, basePath).build(),
  },
};

const work = fs.mkdtempSync(path.join(os.tmpdir(), 'agikit-parity-'));
const source = {
  'agikit-project.json': '{ "agiVersion": { "major": 2, "minor": 936 }, "gameId": "POC" }',
  'words.txt': '0: a the\n1: anyword\n2: look',
  'object.json': '{"objects": [], "maxAnimatedObjects": 23}',
  'src/logic/0.agilogic': 'if (said("look")) {\n  print("You see nothing.");\n}\nreturn();\n',
};
function project(name) {
  const root = path.join(work, name);
  for (const [file, contents] of Object.entries(source)) {
    fs.mkdirSync(path.dirname(path.join(root, file)), { recursive: true });
    fs.writeFileSync(path.join(root, file), contents);
  }
  return root;
}
const built = (root) =>
  Object.fromEntries(
    fs.readdirSync(path.join(root, 'build')).sort().map((f) => [f, fs.readFileSync(path.join(root, 'build', f))]),
  );

// a file system with methods that need `this`, to check that both call them as methods
class MemoryFs {
  constructor(root) {
    this.files = new Map(Object.entries(source).map(([f, c]) => [`${root}/${f}`, Buffer.from(c)]));
  }
  missing(p) {
    return Object.assign(new Error(`ENOENT: no such file or directory, '${p}'`), { code: 'ENOENT' });
  }
  existsSync(p) {
    return this.files.has(p) || [...this.files.keys()].some((f) => f.startsWith(`${p}/`));
  }
  readFileSync(p) {
    if (!this.files.has(p)) throw this.missing(p);
    return this.files.get(p);
  }
  readdirSync(p) {
    const names = [...this.files.keys()].filter((f) => f.startsWith(`${p}/`)).map((f) => f.slice(p.length + 1).split('/')[0]);
    if (!names.length) throw this.missing(p);
    return [...new Set(names)];
  }
  writeFileSync(p, data) {
    this.files.set(p, Buffer.from(data));
  }
  mkdirSync() {}
}

const results = {};
for (const [name, backend] of Object.entries(backends)) {
  const root = project(name);
  backend.buildProject(fs, root);
  const memory = new MemoryFs('/mem');
  backend.buildProject(memory, '/mem');
  for (const [file, contents] of Object.entries(built(root))) {
    assert.deepStrictEqual(memory.files.get(`/mem/build/${file}`), contents, `${name}: ${file} in memory`);
  }

  const readOnly = new MemoryFs('/mem');
  readOnly.writeFileSync = () => {
    throw Object.assign(new Error('EROFS: read-only file system'), { code: 'EROFS' });
  };
  // wasm throws strings and native throws Errors, so only the message can be compared
  assert.throws(() => backend.buildProject(readOnly, '/mem'), (e) => /EROFS/.test(String(e)), `${name}: failed write`);
  assert.throws(() => backend.formatLogicScript('if ('), `${name}: syntax error`);

  results[name] = { built: built(root), formatted: backend.formatLogicScript(source['src/logic/0.agilogic']) };
}
assert.deepStrictEqual(results.native, results.bindgen);
assert.deepStrictEqual(results.napiWasm, results.bindgen);
fs.rmSync(work, { recursive: true });
console.log(`all three builds agree on ${Object.keys(results.bindgen.built).join(', ')} and formatting`);
