# QRDrop

**English** · [Tiếng Việt](README.vi.md)

Send files between a phone and a computer, or between two computers, on the same private network. Install QRDrop on the computer. A phone can send or download files by scanning a QR code in its browser. Transfers go directly between the devices over Wi-Fi or Ethernet.

## Download and install

Open [QRDrop Releases](https://github.com/truongminhkhanng/QRDrop/releases), choose the current QRDrop release and expand **Assets**. Choose the installer for your computer. The source archives are for building the app yourself.

| Computer | Package to look for | Installation |
| --- | --- | --- |
| Windows 10 or 11, 64-bit Intel or AMD | `Windows-x64.exe` | Run the installer and open QRDrop from Start. |
| Windows on ARM64 | `Windows-arm64.exe` | Select a release that includes the native ARM64 installer. |
| Mac with Apple silicon | `macOS-arm64.dmg` | Open the disk image and drag QRDrop to Applications. |
| Ubuntu 24.04 on 64-bit Intel or AMD | `Ubuntu-amd64.deb` | Open the downloaded package in the software installer. |

The filenames above show the platform suffix. The current release includes Windows x64, Windows ARM64, macOS arm64 and Ubuntu amd64 installers. Each release lists its available installers and their hashes in `SHA256SUMS.txt`.

**Windows firewall.** If the installer offers **Allow file transfers on private networks (requires administrator approval)**, leave it selected and approve the Windows prompt on each computer that will host transfers. The rule allows inbound TCP to the installed QRDrop app from the local subnet on a **Private** network. If you skipped this option, run the installer again.

## Send files to your computer

1. Connect both devices to the same trusted network. Open QRDrop on the receiving computer. The default destination is Downloads when available. Use **Chọn thư mục cho phiên này** to choose a different folder for this session.
2. Select **Bật nhận tệp** (Enable receiving). On the sending device, scan the QR code or open the link from **Sao chép liên kết nhận tệp**.
3. Compare the four digits on both screens. If they match, select **Cho phép kết nối** (Allow connection) on the computer.
4. In the browser, choose files and select **Gửi tệp** (Send files). At 100%, keep the page open while the computer verifies and saves the files. Wait for the saved confirmation before closing it.

**Send from two phones at once.** After the first phone opens the QR link, the computer displays a new QR code. Scan it with the second phone on the same network. Compare and approve each phone’s code separately. Both phones can send to the selected folder at the same time, and the computer shows each transfer’s progress.

During a transfer, select more files or a folder and choose **Thêm vào hàng chờ** (Add to queue). Keep the page open. Each batch starts in order after the computer confirms it saved the previous one. If the connection drops, reconnect and choose **Gửi tiếp** (Resume). Queued selections stay in the open tab during the 30-minute approved session.

The receiver checks space on the temporary and destination drives before the upload, verifies file sizes and SHA-256 before confirming a save, and preserves existing files with the same name.

## Share files from your computer

1. In QRDrop, select **Chọn tệp để gửi** (Choose files) or **Chọn thư mục để gửi** (Choose a folder). You can share while receiving is off.
2. Under **Tệp đang chia sẻ**, show the download QR code or select **Sao chép liên kết tải tệp** (Copy download link). Keep QRDrop open until the recipient finishes.
3. On the other device, open the link in a browser. Select one file or choose **Tải tất cả (.zip)** to download the group. A computer running QRDrop can also paste the link under **Nhận từ máy tính khác**, select **Mở liên kết**, then choose the file to save.

Anyone who can reach the sharing computer and has the download link can use it while sharing is active. Select **Dừng chia sẻ** when finished. QRDrop transfers the bytes supplied by the file picker. A phone’s photo library may export a different representation of the original.

## Troubleshooting

| What you see | What to do |
| --- | --- |
| The phone cannot open the QR link | Connect to the same LAN and select the computer’s active private IPv4 address in QRDrop settings. Guest Wi-Fi may isolate devices. On Windows, check the network profile and the QRDrop firewall rule. |
| Wi-Fi drops during an upload | Keep the sending tab open and receiving enabled. Reconnect to the same network and select **Gửi tiếp** (Resume) while the session is valid. If it has expired, start a new pairing. |
| The receiver reports insufficient space | Free space on the computer’s temporary and destination drives, then retry. To use another destination, choose it before starting a new receive session. |
| The devices are at different locations | QR links use a private network address. QRDrop has no Internet relay. Use it where the devices can reach each other on the same LAN. |

Transfers use unencrypted HTTP. Use a private network you trust. For details on pairing, link access and file integrity, see [Security](SECURITY.md). For update checks, settings and testing on real phones, see the [user guide](docs/GUIDE.md) and [device test guide](docs/QRDROP_DEVICE_TESTING.md).

## Build from source

From the repository root, use stable Rust with your platform’s native build tools. On Windows use the MSVC toolchain. On macOS install the Xcode Command Line Tools. The [build workflow](.github/workflows/qrdrop.yml) lists the system packages for Ubuntu. Build the browser bundle first because the desktop binary embeds it.

```sh
rustup target add wasm32-unknown-unknown --toolchain stable
cargo +stable build --locked --release --target wasm32-unknown-unknown --manifest-path crates/qrdrop-web/Cargo.toml
cargo +stable install wasm-bindgen-cli --version 0.2.130 --locked
wasm-bindgen --target web --out-dir crates/qrdrop-web/bundle crates/qrdrop-web/target/wasm32-unknown-unknown/release/qrdrop_web.wasm
cargo +stable run --locked --release --manifest-path crates/qrdrop-desktop/Cargo.toml
```

The CLI version must match `wasm-bindgen` in the [web lockfile](crates/qrdrop-web/Cargo.lock). To run the core and transfer checks from the same directory:

```sh
cargo +stable test --locked --manifest-path Cargo.toml
cargo +stable test --locked --manifest-path checks/tus-rs/Cargo.toml
```

Maintainers can build installers from `main` and collect their checksums in a draft GitHub release. [Release instructions](docs/GUIDE.md#prepare-a-github-release)
