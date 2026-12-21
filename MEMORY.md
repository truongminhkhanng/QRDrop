# Working memory

## QRDrop — active development

The QRDrop application lives at the repository root. The working checkout is on local `main`. Build, audit and benchmark workflows target the root source tree. Root npm scripts support the optional code index. Project-local Graphify instructions are in AGENTS.md. [Scope and handoff](docs/QRDROP_HANDOFF.md) · [CI and historical measurements](docs/QRDROP_SESSIONS.md) · [Device testing](docs/QRDROP_DEVICE_TESTING.md).

QRDrop is LAN-only Rust native desktop (eframe/egui) and Rust WASM browser frontend. Strict desktop approval, immutable manifests, bounded chunk/Tus uploads and no-clobber SHA-256 publication apply. Phone → desktop, desktop → phone and desktop → desktop have automated coverage. Desktop receives off by default and supports a remembered default folder plus a session override; outbound sharing does not enable inbound receiving. Folder paths, browser reload resume, native pause/resume, progress, receipts, mDNS, user-initiated update detection and crash-safe staging are implemented. See [UI/UX priorities](docs/QRDROP_UI_UX.md) and the Rust and UI skills in AGENT.md. See history for prior implementation evidence.

Latest change reads completed Tus chunks in bounded protocol-sized blocks, preloads two chunks for LAN verification, and includes a regression check for premature finish. Browser resume, disk preflight, ZIP archive and staged progress are implemented. It depends on the pinned FileStorage storage-key format. Windows checkpoint (2026-12-17): 13 core, 9 Tus/LAN unit, 4 transfer and 7 desktop tests passed. The local Windows preview opened and responded. Resume with the physical phone test described in [the Windows handoff](HISTORY/2026-12-17.md#ban-giao-windows). Complete real iOS/Android and physical LAN acceptance before calling device testing complete.

See [History](HISTORY/INDEX.md) for evidence and previous checkpoints.

The 2026-12-07 transfer archive preserves the checkout and uncommitted checkpoint notes. See [Mac setup and resume instructions](docs/QRDROP_MAC_START.md) for the alpha installer and rebuild steps.

On the Mac, the ZIP was restored to the development branch at `bf03287525a3`. A local fix embeds Noto Sans for Vietnamese text and includes the OFL notice in installers. The rebuilt Apple Silicon DMG is in `crates/qrdrop-desktop/dist/`. Its checksum, bundled license, main window and Settings were verified. Mac checks passed 13 core, 6 desktop and 11 receiver tests. Windows/Linux packaging for the font fix, physical iOS/Android and desktop LAN acceptance, and further controlled large-file benchmarking are open. Windows local measurements vary with background load, so no fixed speedup is claimed.

The user reaffirmed the [QRDrop repository](https://github.com/truongminhkhanng/QRDrop) and the ban on exposing ports to the Internet. The user chose the black-and-white QR and paper-plane image as the new app icon.

QRDrop browser uploads require one device approval when the QR link opens. Compare the four-digit code shown on both screens. The approved device can send several sequential batches during a 30-minute session. Each batch pins paths, sizes and SHA-256 digests and gets its own upload grant. Completion/cancellation revokes that grant. The recent-receipts section is hidden. Local Chromium verified reload and two batches on one approval. Physical phone acceptance remains open.

For Mac → another computer, choose the files and copy the download link once staging finishes. The receiver can open it in a same-LAN browser. The Mac DMG also has a separate copy button for the receive link. Browser/native download tests pass on loopback.

QRDrop remembers the window preset (Gọn, Vừa or Rộng), uses native display scaling and opens the current receive folder from the main window. Resizing and folder opening were verified on Mac.

Published [2.0.0-alpha.1](https://github.com/truongminhkhanng/QRDrop/releases/tag/qrdrop-v2.0.0-alpha.1) from `0ff4a88`. CI build 47617595260 and audit 47617595294 passed. GitHub asset checksums match.

Checkpoint 2026-12-18: browser WASM test, Rust tests, Windows release build, Inno Setup installer smoke test and Graphify refresh all pass. Physical iPhone Safari/Android Chrome resume testing remains the final acceptance gap. The new Windows installer is in `crates/qrdrop-desktop/dist/QRDrop-Windows-x64.exe`.

Legacy app cleanup verified locally. The 1 MiB TCP benchmark passed. Codeintel and Graphify were refreshed. See [the cleanup checkpoint](HISTORY/2026-12-18.md).

New installs use QRDrop for desktop settings and cache, and the Ubuntu package is `qrdrop`. Existing settings and staging directories are reused on upgrade. [Naming checkpoint](HISTORY/2026-12-18.md#tên-gói-và-thư-mục-dữ-liệu).

Current Windows installer includes optional, administrator-approved private LAN access. The renamed build passed 34 Rust tests, the Chromium transfer case and a 1 MiB TCP benchmark. Verification with real UAC and physical phones is pending. [Rename and firewall checkpoint](HISTORY/2026-12-18.md#đổi-tên-dự-án-thành-qrdrop).

GitHub main includes the four-platform release workflow. The bilingual READMEs describe installation, pairing, sharing, recovery and building from source. Check GitHub Releases for published installers and GitHub Actions for the current build status.

The open browser tab can queue additional batches during a transfer and drains them in order after save confirmation. [Queue and logo verification](HISTORY/2026-12-21.md).

Browser uploads bound file reads and transfer requests, then retry from the receiver's offset with smaller PATCH bodies. A stalled 40 MiB transfer resumed in Chromium. Physical phone verification is pending. [Upload recovery](HISTORY/2026-12-21.md#khôi-phục-lượt-gửi-đang-đứng-ở-5).

The Windows desktop build embeds the app icon. Setup and its Start shortcut use the same multi-resolution ICO. [Windows packaging verification](HISTORY/2026-12-21.md#biểu-tượng-windows).

Desktop receiving supports two phones concurrently. Opening the first invitation creates a separate QR and desktop approval for the next phone. Both use the selected destination. See [two-phone verification](HISTORY/2026-12-21.md#nhận-từ-hai-điện-thoại).
