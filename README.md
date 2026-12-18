# QRDrop

**English** · [Tiếng Việt](README.vi.md)

QRDrop is a Rust desktop app for sending files between phones and computers on the same reachable private LAN. To send files to the computer, open its QR link in a browser and compare the four-digit code on both screens. Approve the connection on the computer.

QRDrop supports phone → computer, computer → phone and computer → computer transfers, multiple batches per approved session, SHA-256 verification, safe no-overwrite publication and ZIP download for shared groups.

[Download the alpha installer for your computer](https://github.com/truongminhkhanng/QRDrop/releases/tag/qrdrop-v2.0.0-alpha.1)

## Quick start

1. Open the desktop app and select **Bật nhận tệp**.
2. Scan the QR code or open the receive link on the sending device.
3. Compare the four-digit code and select **Cho phép kết nối** on the computer.
4. Select files on the sender and choose **Gửi tệp**.

[User guide, build commands and device testing](docs/GUIDE.md)
