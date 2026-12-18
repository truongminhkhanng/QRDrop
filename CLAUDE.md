> **Đây là file luật nền để AI hiểu nguyên tắc và kiến trúc project. Không phải toàn bộ nội dung phải được load ở mọi task; chỉ đọc section liên quan khi cần.**

## Project overview
QRDrop transfers files over the LAN using a native desktop app and a browser. See [the user guide](docs/GUIDE.md) for device approval and transfers.
## Goals
Simple utility UI, opaque bytes, safe bounded-memory receiver, local-only operation, project-local agent context/index, native installers through CI.
## Non-goals
Cloud transfer/accounts; processing images; original Photos guarantee; background phone upload; durable resume; multiple senders; folder sync.
## Stack
Rust with eframe/egui on desktop and WebAssembly in the browser. The optional repository index uses Node >=24, TypeScript and SQLite.
## Architecture
The desktop controls device approval and embeds the generated browser bundle. The receiver, download and file publication logic lives in `checks/tus-rs/src/`. The shared protocol and validation code lives in `crates/qrdrop-core/`.
## Directory structure
`crates/` contains the desktop, browser and core crates. See `checks/` for receiver integration and storage checks, `packaging/` for installers, and `tools/codeintel/` for the optional repository index.
## Code style
Strict TS, no `any`; explicit boundary types. Rust handles `Result`; no unchecked panic for user input. No shell interpolation. Use small functions and error codes. No source/credentials uploaded for indexing.
## Naming conventions
Follow the conventions of the surrounding crate, file and wire protocol. Rust functions and local variables use snake_case.
## Testing rules
Run the core and receiver checks in [the build guide](docs/GUIDE.md#developer-checks). Run `npm run test:codeintel` for tool changes. Real phone and Wi-Fi checks are documented in [device testing](docs/QRDROP_DEVICE_TESTING.md).
## Deployment principles
The [build workflow](.github/workflows/qrdrop.yml) builds Windows, macOS and Ubuntu installers on native runners. Keep published tags and release assets intact. Publish a new version only at the user's request. Signing credentials stay outside the repository.
## Security principles
Trust boundary is HTTP on a trusted LAN; no encryption claim. 256-bit Rust-generated credentials; immutable approval; deadlines; same-origin mutation checks; bounded connections and requests; no filesystem APIs remotely; no overwrite, traversal or automatic execution. No secret values in docs/history/cache. Privileged local software running as the same OS user is outside the security boundary.
## Agent editing rules
Latest user instructions prevail. Source/config/test is truth. Query index before broad crawling; verify source before patch. No blind global replace, unrelated cleanup, stack/public API/database/deployment change without scope authorization. Never invent business facts. Apply internal brief → product copy rule from `AGENT.md`.
## Code intelligence rules
Cache is optional/rebuildable; source never depends on it. TypeScript declarations/ranges/imports/constant classes come from AST. Rust is lexical fallback, NOT an AST/type-resolved compiler graph. Rust declarations/calls/routes, global CSS matching, cross-file name resolution and test hints have reduced confidence. Macros, traits dispatch, aliases, dynamic imports/classes and complete framework resolution are unsupported. Use targeted rg/source/browser tooling when omitted or uncertain. Incremental update reparses changed files; relationship resolution is regenerated globally from saved drafts so deleted/renamed targets can't leave confirmed stale links. Source hashes detect same-size/same-mtime changes.
