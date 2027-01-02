// Loads the native module if there is one for this machine, and the wasm build otherwise.
const fs = require('fs');
const path = require('path');

function loadNative() {
  const modulePath = path.join(__dirname, 'agikit.node');
  // a native module that is there but does not load is an error, not a reason to fall back
  return fs.existsSync(modulePath) ? require(modulePath) : null;
}

function loadWasm() {
  const wasm = require('../core/dist/node/pkg/agikit_core.js');
  return {
    formatLogicScript: wasm.formatLogicScript,
    buildProject: (fileSystem, basePath) => new wasm.Project(fileSystem, basePath).build(),
  };
}

const native = process.env.AGIKIT_FORCE_WASM ? null : loadNative();

module.exports = { ...(native ?? loadWasm()), backend: native ? 'native' : 'wasm', loadWasm, loadNative };
