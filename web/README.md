# Miracle Dashboard WebUI

This directory contains the Svelte + TypeScript dashboard embedded by the Rust daemon.

## Commands

```sh
eval "$(fnm env --use-on-cd)"
fnm use
npm ci
npm run check
npm run build
```

From the repository root, use:

```sh
npm --prefix web ci
npm --prefix web run check
npm --prefix web run build
```

## Development

```sh
npm run dev
```

The Vite dev server is useful while editing the frontend. For end-to-end behavior, build the WebUI and run the daemon from the repository root:

```sh
npm --prefix web run build
cargo run -p daemon -- --bind 127.0.0.1:7319
```

The daemon embeds `web/dist` at compile time through `apps/daemon/build.rs`. If `web/dist` is missing, the daemon falls back to a minimal static page, so build the WebUI before release builds.
