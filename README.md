# QRDrop

**English** · [Tiếng Việt](README.vi.md)

Send files between phones and computers on the same local network using a QR code or link. The desktop app is built in Rust, and phones and other computers can use a browser.

## QRDrop V2 preview

[Download QRDrop V2 2.0.0-alpha.1](https://github.com/truongminhkhanng/QRDrop/releases/tag/qrdrop-v2.0.0-alpha.1) for Windows x64, Apple Silicon Macs, or Ubuntu x64.

1. On the receiving computer, select **Bật nhận tệp** (Enable receiving).
2. Scan the QR code or open the copied receive link in a browser on the sending device.
3. Compare the four-digit code on both screens and approve the device on the receiving computer. You can then send multiple batches from the same page during the session.

[User guide and build instructions](v2/README.md) · [PhoneDrop 1.0.7](https://github.com/truongminhkhanng/QRDrop/releases/tag/phonedrop-v1.0.7)

## QRDrop V1

<details>
<summary>Earlier QRDrop versions and documentation</summary>

[Download QRDrop 1.0.0](https://github.com/truongminhkhanng/QRDrop/releases/tag/v1.0.0)

QRDrop 1.0.0 supports local-network transfers. The separate V1.1 development code includes an HTTPS relay that was never deployed or released in an installer.

## Internet reception in 1.1.0

With a deployed relay and an installer configured for it, leave **Kết nối mạng** (Network connection) set to **Tự động chọn** (Automatic). Enable receiving and scan the QR from your phone. The computer can use Ethernet or Wi-Fi and the phone can use another network or mobile data. Both devices need Internet access, and QRDrop must remain open on the computer. Users do not configure router ports or tunnels.

New browsers need desktop approval within **30 seconds of the request**. Expiry revokes the request and creates a fresh QR while receiving remains enabled. Reloading or retrying does not extend approval time. An approved transfer has separate transfer timeouts.

To remember a browser, select **Tin cậy trình duyệt này cho những lần gửi sau** when approving its first request. Future requests from that browser can be approved automatically while receiving is enabled; each transfer still starts with a fresh QR and a fixed file list. Revoke permission under **Cài đặt → Thiết bị tin cậy → Xóa quyền tin cậy**. Another browser or cleared browser storage requires approval again. Selecting a physical network address uses local HTTP instead and does not support persistent browser trust.

Internet file traffic passes through the relay. **The relay operator can see file content and credentials.** HTTPS protects the network hops; end-to-end encryption against the operator is not implemented. Local HTTP remains unencrypted. See [security details](SECURITY.md) and [operator deployment](docs/RELAY_DEPLOYMENT.md). Live HTTPS, installation and cross-network phone transfers remain to be verified before release.

## Install

Choose the installer for your computer:

| Computer | Installer | Installation |
|---|---|---|
| Windows 64-bit | `QRDrop_1.0.0_x64-setup.exe` | Open the installer and follow the steps |
| Apple Silicon Mac | `QRDrop_1.0.0_aarch64.dmg` | Open the disk image and drag QRDrop into Applications |
| Ubuntu/Debian 64-bit | `QRDrop_1.0.0_amd64.deb` | Open with your software manager |
| Linux 64-bit | `QRDrop_1.0.0_amd64.AppImage` | Allow the file to run as a program, then open it |

**No Node.js, npm or Rust installation is needed.** The Mac installer is for Apple Silicon; Intel Macs are not supported. The configured minimum macOS version is 13.0.

If the repository is private, downloads require a GitHub account with repository access. A public release can be downloaded without signing in.

Windows installers do not yet have a publisher signature. macOS builds are ad-hoc signed and are not notarized, so your operating system may show a warning. Installation and phone transfers still need verification on real devices. The app interface currently uses Vietnamese; the button labels below match the app.

## Send your first files

1. Connect your phone and computer to the same Wi-Fi or local network where they can reach each other.
2. Open QRDrop on your computer. Choose a save folder in **Cài đặt** (Settings).
3. Select **Bật nhận tệp** (Enable receiving), then scan the QR code with your phone camera.
4. Choose files on your phone and select **Yêu cầu gửi tệp** (Request to send).
5. Review the file list on your computer and select **Cho phép** (Allow).
6. Keep the phone page open and its screen awake until the transfer finishes. Select **Mở thư mục** (Open folder) on your computer to find your files.

QRDrop checks the data before saving a completed file. Existing files are never overwritten; a new file with the same name gets a different name.

## Control receiving

| Control | What it does |
|---|---|
| **Bật nhận tệp** — Enable receiving | Creates a QR code and opens the receiving connection |
| **Tắt nhận tệp** — Disable receiving | Closes the connection, cancels unfinished files and keeps completed files |
| **Làm mới QR** — Refresh QR | Replaces the current QR code and invalidates the old one |

Receiving starts **off** when you open QRDrop. After a transfer ends, enable receiving again for the next transfer. Refreshing a code during a pending request or transfer asks for confirmation first.

Closing QRDrop completely stops receiving. Minimizing the window keeps the app running.

## Connection help

- Check that both devices can reach each other. Guest Wi-Fi, device isolation and VPNs can block the connection.
- Allow QRDrop to access your local network when your operating system asks. In Settings, choose the correct network connection and create a new QR code.
- If a code has expired, has already been used, or your phone changes networks, create a new code and scan it again.
- If a transfer is interrupted, keep the phone page open to retry. Reloading the page or reopening QRDrop requires a new QR code.
- If a file cannot be saved, check free disk space and folder permissions, or choose another folder.

## Privacy

In the published 1.0.0 local-network version, files travel directly from your phone to your computer, without a cloud relay. Your computer must approve the file list before any file data is received. The 1.1.0 Internet route and optional browser trust are described above.

**The HTTP connection is not encrypted. Use QRDrop only on a network you trust.** A QR code and transfer permission do not replace network encryption. See the [security details](SECURITY.md).

QRDrop preserves the file data supplied by the browser. Photos and videos chosen from a phone's photo library may differ from the original library resources.

</details>
