// Checks that the three builds behave the same: native, the same napi bindings as wasm, and the
// wasm-bindgen build that they are replacing. Build all three first, then run `yarn test:parity`.
const assert = require('assert');
const fs = require('fs');
const os = require('os');
const path = require('path');

const bindgen = require('../../core/dist/node/pkg/agikit_core.js');
const native = require('../index.js');
assert(!native.__napiBindingTarget?.startsWith('wasm'), 'the native module is not built: yarn build:native');

const extractors = {
  native: (fileSystem, from, to, only) =>
    native.extractGame(fileSystem, from, to, only && { onlyResources: only }),
  napiWasm: (fileSystem, from, to, only) =>
    require('../agikit.wasip1.cjs').extractGame(fileSystem, from, to, only && { onlyResources: only }),
  bindgen: (fileSystem, from, to, only) => {
    const config =
      only &&
      new bindgen.ExtractConfig(
        false,
        only.map(
          (r) => new bindgen.ResourceToExtract(bindgen.ResourceType[r.resourceType], r.resourceNumber),
        ),
      );
    bindgen.detectGame(fileSystem, from).extract(to, config);
  },
};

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
  // several resources, so that a random order in the volumes would show up as a difference
  ...Object.fromEntries([1, 2, 3, 4, 5].map((n) => [`src/logic/${n}.agilogic`, `print("${n}");\nreturn();\n`])),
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
const loggers = { native, napiWasm: backends.napiWasm, bindgen };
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

  // extraction of the game just built, with everything and with a filter, and what it logs
  const messages = [];
  const log = (level) => (message) => messages.push(`${level} ${message}`);
  loggers[name].setLogger({ error: log('error'), warn: log('warn'), log: log('log') });
  const game = new MemoryFs('/game');
  game.files = new Map(
    Object.entries(built(root)).map(([f, data]) => [`/game/${f}`, data]),
  ).set('/game/agikit-project.json', Buffer.from(source['agikit-project.json']));
  const extracted = (only) => {
    const before = new Set(game.files.keys());
    extractors[name](game, '/game', '/out', only);
    const added = [...game.files.keys()].filter((f) => !before.has(f)).sort();
    const files = Object.fromEntries(added.map((f) => [f, game.files.get(f).toString('base64')]));
    added.forEach((f) => game.files.delete(f));
    return files;
  };
  const everything = extracted();
  assert(everything['/out/src/logic/0.agilogic'], `${name}: extracted logic`);
  const pictureOnly = extracted([{ resourceType: 'PIC', resourceNumber: 0 }]);
  assert(!pictureOnly['/out/src/logic/0.agilogic'], `${name}: filtered by resource type`);
  const logicOnly = extracted([{ resourceType: 'LOGIC', resourceNumber: 0 }]);
  assert(logicOnly['/out/src/logic/0.agilogic'], `${name}: filtered by resource number`);
  assert(messages.some((m) => m.startsWith('log Extracting LOGIC 0')), `${name}: logging`);

  // a logger that throws must not stop the work or leave its exception behind
  if (name !== 'bindgen') {
    const fail = () => {
      throw new Error('logger failed');
    };
    loggers[name].setLogger({ error: fail, warn: fail, log: fail });
    assert.deepStrictEqual(extracted(), everything, `${name}: failing logger`);
  }

  results[name] = {
    built: built(root),
    formatted: backend.formatLogicScript(source['src/logic/0.agilogic']),
    extracted: { everything, pictureOnly, logicOnly },
    // resources are read in no fixed order
    messages: messages.sort(),
  };
}
assert.deepStrictEqual(results.native, results.bindgen);
assert.deepStrictEqual(results.napiWasm, results.bindgen);
// views go both ways, and the wasm-bindgen build has no equivalent to compare with
const view = {
  description: 'a view',
  loops: [
    {
      loopNumber: 0,
      cels: [
        { celNumber: 0, width: 3, height: 2, transparentColor: 0, mirrored: false, buffer: new Uint8Array([1, 1, 0, 0, 2, 3]) },
      ],
    },
    {
      loopNumber: 1,
      cels: [{ celNumber: 0, width: 3, height: 2, transparentColor: 0, mirrored: true, mirroredFromLoopNumber: 0 }],
    },
  ],
};
for (const name of ['native', 'napiWasm']) {
  const { buildView, readViewResource, renderViewCel } = backends[name];
  const read = readViewResource(buildView(view));
  assert.strictEqual(read.description, view.description, `${name}: view description`);
  assert.deepStrictEqual(Array.from(read.loops[0].cels[0].buffer), [1, 1, 0, 0, 2, 3], `${name}: view pixels`);
  assert.strictEqual(read.loops[1].cels[0].mirroredFromLoopNumber, 0, `${name}: mirrored loop`);
  const colors = Array.from({ length: 16 }, (_, i) => [i, i, i, 255]);
  assert.deepStrictEqual(Array.from(renderViewCel(new Uint8Array([0, 2]), 0, colors)), [0, 0, 0, 0, 2, 2, 2, 255]);
  const short = { ...view.loops[0].cels[0], buffer: new Uint8Array(1) };
  assert.throws(() => buildView({ loops: [{ loopNumber: 0, cels: [short] }] }), /wrong number of pixels/);
  assert.throws(() => readViewResource(new Uint8Array([1])), `${name}: truncated view`);
}

fs.rmSync(work, { recursive: true });
console.log(`all three builds agree on ${Object.keys(results.bindgen.built).join(', ')} and formatting, extraction and logging; views work`);
