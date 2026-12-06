# Learning more about Effect

This repository uses the Effect Typescript library in `web/`.

Before writing any Effect code, first read `web/node_modules/effect/AGENTS.md`
**completely**, and follow the links in the file when required.

If you need to learn more about particular Effect apis and concepts that the
guide doesn't cover, search through the source code in `web/node_modules/effect/src`.

# Protocol Contract

`crates/protocol` is the single source of truth for all IPC / HTTP / WebSocket types.
Regenerate TypeScript bindings with:

```bash
cargo test -p todo-protocol --features ts export_typescript_bindings
```
