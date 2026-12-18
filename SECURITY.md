# QRDrop security

**English** · [Tiếng Việt](SECURITY.vi.md)

Use QRDrop on a trusted private LAN. Transfers use HTTP, so someone who can intercept LAN traffic can read files or credentials. QRDrop binds to the selected private IPv4 address. The app does not configure port forwarding.

## Receiving and sharing

Receiving starts off. Opening the receive link displays a four-digit pairing code on both devices. Compare the codes and approve the device on the computer. The receiver checks session credentials and the approved device's IP address. Each batch has its own upload grant. The browser uses session storage to resume an interrupted transfer.

Anyone who can reach the sharing computer and has its download link can download the shared files while the share is active. Give the link only to the intended recipients.

## Saved files

The receiver checks the expected size and SHA-256 as it copies staged chunks into temporary output. It syncs and publishes the verified file without overwriting an existing file. SHA-256 checks integrity. HTTP provides no encryption or authentication of traffic against an interceptor.

When reporting a problem, include the QRDrop version, operating system, steps and error message. Omit QR links, credentials and private files. See the [device test guide](docs/QRDROP_DEVICE_TESTING.md).
