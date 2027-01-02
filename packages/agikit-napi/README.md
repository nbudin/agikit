# @agikit/napi

The Node bindings for [agikit](https://github.com/nbudin/agikit)'s Rust core. It installs a native
binary for the platforms that have one, and falls back to wasm elsewhere. Set
`NAPI_RS_FORCE_WASI=true` to use the wasm build anyway.

## Releasing

The "Release" workflow builds and tests every platform. It publishes only when someone starts it by
hand with `publish` checked, from `main` or `wasm`, using the `NPM_TOKEN` secret of the `npm`
environment. Set the version in `package.json` first: the platform packages take the same one.
