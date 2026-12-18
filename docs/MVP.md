# QRDrop product contract

QRDrop sends files between phones and computers on a reachable private LAN. File contents come from the file picker and are transferred byte for byte. The browser uses HTTP. Use a trusted network.

## Receiving files

Receiving starts off. The computer user selects the destination and enables receiving. Opening the QR link starts pairing. Compare the four-digit code on both screens and approve the device on the computer. The browser can then send several batches within the 30-minute session.

Each batch has an immutable manifest and a separate upload grant. The receiver checks available space for the staging cache and destination before accepting the upload. If the connection drops while the tab stays open, the sender can use **Gửi tiếp** to resume. After a reload, resuming within the session requires selecting the matching files again.

The receiver reads staged chunks and verifies the byte count and SHA-256 while writing a temporary copy at the destination. It syncs and publishes the verified file. A name collision leaves the existing file intact and reports a conflict. The browser shows completion after the receiver confirms saving.

## Sharing files

The computer can share files while inbound receiving is off. Open the download link on another device on the LAN. In the browser, download individual files or the group as a ZIP. Keep the sharing app open until the transfer finishes.

See the [user and build guide](GUIDE.md) and [device acceptance cases](QRDROP_DEVICE_TESTING.md).
