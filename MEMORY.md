# Working memory

## QRDrop V2 — active development

The user resumed project work on 2026-12-06 through AGENT.md and MEMORY.md. Scope, acceptance, tool/library decisions, and restart details are in [handoff](docs/QRDROP_V2_HANDOFF.md), [sessions](docs/QRDROP_V2_SESSIONS.md), and [device testing](docs/QRDROP_V2_DEVICE_TESTING.md). Development branch is `rewrite/rust-native-v2`. Keep main and existing releases intact. No stable V2 release has been published.

V2 is LAN-only Rust native desktop (eframe/egui) and Rust WASM browser frontend. Strict desktop approval, immutable manifests, bounded chunk/Tus uploads and no-clobber SHA-256 publication apply. Phone → desktop, desktop → phone and desktop → desktop have automated coverage. Desktop receives off by default and supports a remembered default folder plus a session override; outbound sharing does not enable inbound receiving. Folder paths, browser reload resume, native pause/resume, progress, receipts, mDNS, user-initiated update detection and crash-safe staging are implemented. User-facing-copy guidance applies to UI and docs. See history for prior implementation evidence.

CI 47514506006 passed all ten jobs, including Chromium and Windows x64/macOS Apple Silicon/Ubuntu x64 packaging, at `d2e6b508e06f`. Installer links in sessions. CI 47513627180 completed 39 benchmark cases. V2 5 GiB took 86.200 s, with 49.981 s upload and 36.218 s verification/save; 1 GiB took 18.519 s, with 7.824 s upload and 10.695 s verification/save. Runner-to-runner variation prevents using separate runs as a controlled speed comparison.

Latest change reads completed Tus chunks in bounded 512 KiB blocks for LAN verification, with a regression check for premature finish. It depends on the pinned FileStorage storage-key format. Local core passed 13 tests. Local Rust integration and TypeScript/codeintel need dependencies unavailable in the shell. Complete real iOS/Android and physical LAN acceptance before calling V2 complete.

## PhoneDrop and earlier QRDrop

PhoneDrop is separate and LAN-only, requires explicit PC approval within 60s, preserves browser-supplied bytes, and must not be opened to the Internet. Latest verified PhoneDrop release is `phonedrop-v1.0.7`, published by CI 46891403073 from `d9cf1a4a47da`; Windows x64 and Ubuntu x86_64 packages passed smoke. Real iPhone picker and original connectivity report remain unverified. Existing standing release policy is in AGENT.md. Released QRDrop V1 is LAN-only; its earlier unreleased Internet relay scope remains separate from V2.

See [History](HISTORY/INDEX.md) for evidence and previous checkpoints.

Receiver change `c4275625aa73` is on the V2 branch. Build 47610037388 passed all ten jobs and generated all three updated test installers. Benchmark 47610037373 passed 39 cases: 5 GiB V1 29.875 s, V2 49.693 s (25.234 s upload, 24.458 s verify/save); 1,000 small files V1 24.286 s, V2 1.380 s. See sessions for artifacts and measurement limits.

For a machine transfer, use [Mac setup and resume instructions](docs/QRDROP_V2_MAC_START.md). It covers the tested Apple Silicon DMG and rebuilding from source.

On the Mac, the ZIP was restored to the tracked V2 branch at `bf03287525a3`. A local fix embeds Noto Sans for Vietnamese text and includes the OFL notice in installers. The rebuilt Apple Silicon DMG is in `v2/crates/qrdrop-desktop/dist/`. Its checksum, bundled license, main window and Settings were verified. Mac checks passed 13 core, 6 desktop and 11 receiver tests. Windows/Linux packaging for the font fix, physical iOS/Android and desktop LAN acceptance, and further controlled large-file benchmarking are open.

The user reaffirmed the [QRDrop repository](https://github.com/truongminhkhanng/QRDrop) and the ban on exposing ports to the Internet. The user chose the black-and-white QR and paper-plane image as the new V2 app icon.

V2 browser uploads require one device approval when the QR link opens. Compare the four-digit code shown on both screens. The approved device can send several sequential batches during a 30-minute session. Each batch pins paths, sizes and SHA-256 digests and gets its own upload grant. Completion/cancellation revokes that grant. The recent-receipts section is hidden. Local Chromium verified reload and two batches on one approval. Physical phone acceptance remains open.

For Mac → another computer, choose the files and copy the download link once staging finishes. The receiver can open it in a same-LAN browser. The Mac DMG also has a separate copy button for the receive link. Browser/native download tests pass on loopback.

V2 remembers the window preset (Gọn, Vừa or Rộng), uses native display scaling and opens the current receive folder from the main window. Resizing and folder opening were verified on Mac.

Published [2.0.0-alpha.1](https://github.com/truongminhkhanng/QRDrop/releases/tag/qrdrop-v2.0.0-alpha.1) from `0ff4a88`. CI build 47617595260 and audit 47617595294 passed. GitHub asset checksums match. PhoneDrop remains Latest.
