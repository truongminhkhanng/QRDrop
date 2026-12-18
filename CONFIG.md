# QRDrop context map

## Current product

QRDrop is the only maintained application in this repository. The root Cargo workspace contains the shared core. The desktop and browser crates live in `crates/`, and the LAN receiver and transfer checks live in `checks/`.

QRDrop transfers files between phones and computers on the same reachable private IPv4 network. A computer starts receiving explicitly, the sender opens the QR link in a browser, and the computer approves the device by comparing the four-digit code shown on both screens.

## Product scope

- Rust native desktop application using eframe/egui.
- Rust WebAssembly browser frontend for phones and other computers.
- Phone → computer, computer → phone and computer → computer transfers on the LAN.
- Multiple sequential batches after one device approval.
- SHA-256 verification, bounded streaming, retry of an interrupted live batch, safe publication and no overwriting.
- ZIP download for a group of shared files.
- No accounts, cloud relay, UPnP, public binding or Internet transfer service.

The current UI and user-facing strings are implemented in `crates/qrdrop-desktop` and `crates/qrdrop-web`. Product behavior and limits are documented in [the MVP contract](docs/MVP.md).

## Pairing and storage

One desktop approval authorizes the browser to send sequential batches for 30 minutes. Each batch has its own manifest and upload grant. The receiver also checks the paired peer address. The browser keeps resume state in session storage.

Tus chunks use the application's staging cache. Before a batch starts, the receiver checks space on the cache volume and the destination volume, accounting for both copies when they share a volume. During publication it reads the staged chunks, checks their byte count and SHA-256, syncs the temporary output and links it at the requested destination. An existing destination causes a conflict.

## Build and release

- Workspace: `Cargo.toml`.
- Desktop crate: `crates/qrdrop-desktop/Cargo.toml`.
- Browser crate: `crates/qrdrop-web/Cargo.toml`.
- Transfer checks: `checks/tus-rs/Cargo.toml`.
- Packaging scripts: `packaging/`.
- CI: `.github/workflows/qrdrop.yml` and `.github/workflows/qrdrop-benchmark.yml`.

Run the commands in [docs/GUIDE.md](docs/GUIDE.md). CI builds Windows x64, macOS Apple Silicon and Ubuntu x64 artifacts. Build success does not replace physical phone and LAN acceptance.

## Tooling

The root npm project only provides optional code-intelligence tests. Its cache is rebuildable and is not part of the application runtime. Project instructions are in `AGENT.md` and `AGENTS.md`.
