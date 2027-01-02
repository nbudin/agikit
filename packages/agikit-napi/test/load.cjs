// Checks that a built or installed binding loads and works on this platform, using nothing but
// Node: `node test/load.cjs [module] [native|wasm]`
const assert = require('assert');
const fs = require('fs');
const os = require('os');
const path = require('path');

const [, , modulePath = path.join(__dirname, '..'), expected = 'native'] = process.argv;
const agikit = require(path.resolve(modulePath));
assert.strictEqual(agikit.__napiBindingTarget.startsWith('wasm') ? 'wasm' : 'native', expected);

const work = fs.mkdtempSync(path.join(os.tmpdir(), 'agikit-load-'));
const source = path.join(work, 'project');
const files = {
  'agikit-project.json': '{ "agiVersion": { "major": 2, "minor": 936 }, "gameId": "LOAD" }',
  'words.txt': '0: a the\n1: anyword\n2: look',
  'object.json': '{"objects": [], "maxAnimatedObjects": 23}',
  'src/logic/0.agilogic': 'if (said("look")) {\n  print("You see nothing.");\n}\nreturn();\n',
};
for (const [file, contents] of Object.entries(files)) {
  fs.mkdirSync(path.dirname(path.join(source, file)), { recursive: true });
  fs.writeFileSync(path.join(source, file), contents);
}

const messages = [];
const log = (message) => messages.push(message);
agikit.setLogger({ error: log, warn: log, log });
agikit.buildProject(fs, source);
fs.copyFileSync(path.join(source, 'agikit-project.json'), path.join(source, 'build', 'agikit-project.json'));
const extracted = path.join(work, 'extracted');
agikit.extractGame(fs, path.join(source, 'build'), extracted);

const logic = fs.readFileSync(path.join(extracted, 'src', 'logic', '0.agilogic'), 'utf-8');
assert(logic.includes('You see nothing.'));
assert(agikit.formatLogicScript(logic).includes('You see nothing.'));
assert(messages.length > 0);
fs.rmSync(work, { recursive: true });
console.log(`${agikit.__napiBindingTarget} binding works on ${process.platform}-${process.arch}`);
