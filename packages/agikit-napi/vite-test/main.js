import { buildProject, formatLogicScript } from '../browser.js';

const source = {
  'agikit-project.json': '{ "agiVersion": { "major": 2, "minor": 936 }, "gameId": "POC" }',
  'words.txt': '0: a the\n1: anyword\n2: look',
  'object.json': '{"objects": [], "maxAnimatedObjects": 23}',
  'src/logic/0.agilogic': 'if (said("look")) {\n  print("You see nothing.");\n}\nreturn();\n',
};
const files = new Map(
  Object.entries(source).map(([f, c]) => [`/mem/${f}`, new TextEncoder().encode(c)]),
);
const under = (p) => [...files.keys()].filter((f) => f.startsWith(`${p}/`));
const missing = (p) => Object.assign(new Error(`ENOENT: ${p}`), { code: 'ENOENT' });
const fileSystem = {
  existsSync: (p) => files.has(p) || under(p).length > 0,
  readFileSync: (p) => {
    if (!files.has(p)) throw missing(p);
    return files.get(p);
  },
  readdirSync: (p) => {
    const names = under(p).map((f) => f.slice(p.length + 1).split('/')[0]);
    if (!names.length) throw missing(p);
    return [...new Set(names)];
  },
  writeFileSync: (p, data) => files.set(p, new Uint8Array(data)),
  mkdirSync: () => {},
};

const result = { crossOriginIsolated };
try {
  result.formatted = formatLogicScript(source['src/logic/0.agilogic']).length;
  buildProject(fileSystem, '/mem');
  result.built = under('/mem/build')
    .map((f) => f.slice('/mem/build/'.length))
    .sort();
  fileSystem.writeFileSync = () => {
    throw new Error('EROFS: read-only');
  };
  try {
    buildProject(fileSystem, '/mem');
  } catch (error) {
    result.writeError = error.message;
  }
} catch (error) {
  result.error = String(error?.stack ?? error);
}
document.getElementById('out').textContent = JSON.stringify(result, null, 2);
