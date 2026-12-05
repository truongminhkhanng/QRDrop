# QRDrop V2

**English** · [Tiếng Việt](#tiếng-việt)

QRDrop V2 lets a phone send files to a computer through its browser on the local network. The computer must enable receiving and approve the file list before an upload can start. QRDrop checks file integrity before saving. Existing files are preserved.

**Development status.** The native desktop app and Rust WebAssembly page are in development. V2 has no public installer yet. For the released app, see [QRDrop 1.0.0](../README.md).

## Local network and file quality

Use a network you trust. The current development receiver uses HTTP, which does not encrypt network traffic. File data stays on the local network. QRDrop keeps the bytes supplied by the file picker, which may differ from the original image or video in the phone's photo library.

## Check for updates

Open **Cài đặt** (Settings) and select **Kiểm tra cập nhật** (Check for updates). QRDrop checks GitHub for a newer V2 release with an installer for the current platform. If it finds one, select **Xem bản cập nhật** (View update) to open the release page and choose when to install it.

## Developer checks

Run these commands from the repository root.

```sh
cargo test --locked --manifest-path v2/Cargo.toml
cargo test --locked --manifest-path v2/checks/tus-rs/Cargo.toml
rustup target add wasm32-unknown-unknown
cargo build --locked --release --target wasm32-unknown-unknown --manifest-path v2/crates/qrdrop-web/Cargo.toml
```

### Build the desktop app

Generate the browser bundle before building the desktop binary. Install the version of the wasm-bindgen CLI under `wasm-bindgen` in `v2/crates/qrdrop-web/Cargo.lock`.

```sh
wasm-bindgen --target web --out-dir v2/crates/qrdrop-web/bundle \
  v2/crates/qrdrop-web/target/wasm32-unknown-unknown/release/qrdrop_web.wasm
cargo build --locked --release --manifest-path v2/crates/qrdrop-desktop/Cargo.toml
```

Open the development binary and choose a LAN address. QRDrop uses the system Downloads folder when available. In **Cài đặt** (Settings), select **Đổi thư mục mặc định** (Change default folder) to remember a different location, or **Chọn thư mục cho phiên này** (Choose folder for this session) for a one-time change. Then select **Bật nhận tệp** (Enable receiving). Scan the QR code and select the files to send. Review the file list on the computer and select **Cho phép** (Allow).

From the main screen, select **Chọn tệp để gửi** (Choose files to send), then scan the new QR code and choose a file to download. Keep QRDrop open on the computer until the download completes. To send to another computer, select **Sao chép liên kết gửi** (Copy share link), then open it under **Nhận từ liên kết chia sẻ** (Receive from a share link) in QRDrop on the receiving computer.

The web job generates the browser bundle with the wasm-bindgen CLI version from the web lockfile. See [development sessions and dependency verification](../docs/QRDROP_V2_SESSIONS.md).

To verify installers and transfers on phones, follow the [physical device test guide](../docs/QRDROP_V2_DEVICE_TESTING.md).

## Tiếng Việt

QRDrop V2 gửi tệp từ điện thoại sang máy tính qua trình duyệt trong cùng mạng nội bộ. Trên máy tính, bật nhận tệp và duyệt danh sách trước khi gửi. QRDrop kiểm tra dữ liệu trước khi lưu và giữ nguyên tệp đã có.

**Tình trạng phát triển.** Ứng dụng nhận tệp trên máy tính và trang gửi WebAssembly đang được phát triển. V2 chưa có bộ cài phát hành. Nếu cần dùng ngay, xem [QRDrop 1.0.0](../README.vi.md).

### Mạng nội bộ và chất lượng tệp

Chỉ sử dụng trên mạng bạn tin cậy. Bộ nhận đang dùng HTTP, nên dữ liệu truyền qua mạng chưa được mã hóa. QRDrop giữ nguyên dữ liệu do trình chọn tệp cung cấp. Ảnh hoặc video chọn từ thư viện điện thoại có thể khác bản gốc trong thư viện.

### Chọn nơi lưu tệp nhận

- Trong **Cài đặt**, **Đổi thư mục mặc định** lưu lựa chọn cho những lần mở QRDrop sau. Khi chưa đặt, QRDrop dùng thư mục **Tải xuống** của hệ điều hành nếu có.
- **Chọn thư mục cho phiên này** chỉ đổi nơi lưu của phiên nhận hiện tại. Tắt nhận tệp sẽ đưa lựa chọn về thư mục mặc định.

### Gửi tệp từ máy tính

Trên màn hình chính của QRDrop, chọn **Chọn tệp để gửi** hoặc **Chọn thư mục để gửi**. Bạn cũng có thể kéo tệp hoặc thư mục vào cửa sổ. Có thể gửi khi nhận tệp đang tắt. Quét mã QR mới trên điện thoại, rồi chọn tệp cần tải xuống. Giữ QRDrop mở đến khi tải xong. Điện thoại tải từng tệp bằng trình duyệt. Khi nhận bằng QRDrop trên máy tính, ứng dụng giữ cấu trúc thư mục. Nếu gửi sang máy tính khác, chọn **Sao chép liên kết gửi**, rồi mở liên kết trong **Nhận từ liên kết chia sẻ** trên máy nhận.

### Tệp đã nhận

Mục **Đã nhận gần đây** trên màn hình chính hiển thị tối đa 20 tệp đã lưu thành công trên máy này. Danh sách được giữ lại khi mở lại QRDrop.

### Kiểm tra cập nhật

Trong **Cài đặt**, chọn **Kiểm tra cập nhật**. Nếu có bản QRDrop V2 mới cho máy này, bấm **Xem bản cập nhật** để tải bộ cài từ trang phát hành. QRDrop chỉ liên hệ GitHub khi bạn yêu cầu kiểm tra.

### Kiểm thử bản phát triển

Chạy [các lệnh kiểm thử và build](#developer-checks) từ thư mục gốc của dự án. GitHub Actions tạo gói trình duyệt bằng phiên bản wasm-bindgen được khóa trong dự án. Xem [các phiên triển khai và kết quả kiểm tra thư viện](../docs/QRDROP_V2_SESSIONS.md).

Để xác minh bản cài và luồng truyền tệp trên điện thoại, dùng [hướng dẫn kiểm thử thiết bị thật](../docs/QRDROP_V2_DEVICE_TESTING.md).
