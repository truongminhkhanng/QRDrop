# QRDrop

**English** · [Tiếng Việt](#tiếng-việt)

QRDrop receives files from a phone or another computer through a browser on the local network. Enable receiving and approve the device on the computer. The approved device can send multiple batches in the same session. QRDrop checks file integrity before saving and preserves existing files.

**Preview.** QRDrop is in development. Download test installers from [QRDrop 2.0.0-alpha.1](https://github.com/truongminhkhanng/QRDrop/releases/tag/qrdrop-v2.0.0-alpha.1).

## Local network and file quality

Use a network you trust. The current development receiver uses HTTP, which does not encrypt network traffic. File data stays on the local network. QRDrop keeps the bytes supplied by the file picker, which may differ from the original image or video in the phone's photo library.

## Windows firewall

In the Windows installer, leave **Allow file transfers on private networks (requires administrator approval)** selected and approve the Windows prompt. This grants inbound TCP access to the installed QRDrop executable from the local subnet on Private networks. If you skipped the option, run the installer again. An explicit block or an organization policy can still prevent transfers. For unattended installs, use `/ALLOWLAN=1 /TASKS=lanfirewall` in an administrator session to request the rule.

## Check for updates

Open **Cài đặt** (Settings) and select **Kiểm tra cập nhật** (Check for updates). QRDrop checks GitHub for a newer release with an installer for the current platform. If it finds one, select **Xem bản cập nhật** (View update) to open the release page and choose when to install it.

## Developer checks

Run these commands from the repository root.

```sh
cargo test --locked --manifest-path Cargo.toml
cargo test --locked --manifest-path checks/tus-rs/Cargo.toml
rustup target add wasm32-unknown-unknown
cargo build --locked --release --target wasm32-unknown-unknown --manifest-path crates/qrdrop-web/Cargo.toml
```

### Build the desktop app

Generate the browser bundle before building the desktop binary. Install the version of the wasm-bindgen CLI under `wasm-bindgen` in `crates/qrdrop-web/Cargo.lock`.

```sh
wasm-bindgen --target web --out-dir crates/qrdrop-web/bundle \
  crates/qrdrop-web/target/wasm32-unknown-unknown/release/qrdrop_web.wasm
cargo build --locked --release --manifest-path crates/qrdrop-desktop/Cargo.toml
```

Open the development binary and choose a LAN address. QRDrop uses the system Downloads folder when available. In **Cài đặt** (Settings), select **Đổi thư mục mặc định** (Change default folder) to remember a different location, or **Chọn thư mục cho phiên này** (Choose folder for this session) for a one-time change. Select **Bật nhận tệp** (Enable receiving) and open the QR link on your phone. Compare the four-digit code on both screens and select **Cho phép kết nối** (Allow connection) on the computer. On the phone, select files and tap **Gửi tệp** (Send files). When a batch finishes, you can select more files on the same page. If the connection drops, keep the tab open and choose **Gửi tiếp** (Resume sending) when reconnected. The session expires 30 minutes after device approval.

To let another device send you files, enable receiving and select **Sao chép liên kết nhận tệp** (Copy receive link). Open it in a browser on the sending device and approve the device on your computer.

To send files, select **Chọn tệp để gửi** (Choose files to send), then select **Sao chép liên kết tải tệp** (Copy download link) under **Tệp đang chia sẻ** (Shared files). Open the link in a browser on a device on the same network, or paste it under **Nhận từ máy tính khác** (Receive from another computer) in QRDrop. In the browser, select a file or choose **Tải tất cả (.zip)** (Download all) to download the group. Keep the sending app open until the download completes.

The web job generates the browser bundle with the wasm-bindgen CLI version from the web lockfile. See [development sessions and dependency verification](QRDROP_SESSIONS.md).

To verify installers and transfers on phones, follow the [physical device test guide](QRDROP_DEVICE_TESTING.md).

### Prepare a GitHub release

Once the workflow is on GitHub, open **Actions → QRDrop build → Run workflow** and select `main`. Select **Create a draft release with the four tested installers** to collect the Windows x64, Windows ARM64, macOS Apple Silicon and Ubuntu 24.04 amd64 installers and `SHA256SUMS.txt` in a draft. Review the draft under **Releases** before publishing. Leave the option unchecked to download the build artifacts without creating a release.

Each release needs a new version in `crates/qrdrop-desktop/Cargo.toml` and its adjacent lockfile. The workflow derives the tag from that version.

## Tiếng Việt

QRDrop nhận tệp từ điện thoại hoặc máy tính khác qua trình duyệt trong cùng mạng nội bộ. Bật nhận tệp và duyệt thiết bị trên máy tính. QRDrop kiểm tra dữ liệu trước khi lưu và giữ nguyên tệp đã có.

**Bản thử.** QRDrop đang được phát triển. Tải bộ cài tại [QRDrop 2.0.0-alpha.1](https://github.com/truongminhkhanng/QRDrop/releases/tag/qrdrop-v2.0.0-alpha.1).

### Mạng nội bộ và chất lượng tệp

Chỉ sử dụng trên mạng bạn tin cậy. Bộ nhận đang dùng HTTP, nên dữ liệu truyền qua mạng chưa được mã hóa. QRDrop giữ nguyên dữ liệu do trình chọn tệp cung cấp. Ảnh hoặc video chọn từ thư viện điện thoại có thể khác bản gốc trong thư viện.

### Cho phép nhận tệp trên Windows

Khi cài QRDrop cho Windows, giữ dấu chọn ở **Allow file transfers on private networks (requires administrator approval)** và xác nhận yêu cầu của Windows. Quyền này áp dụng cho QRDrop ở đúng nơi cài, với các thiết bị cùng mạng con khi mạng được đặt là **Private**. Nếu đã bỏ qua, chạy lại bộ cài và chọn mục này. Nếu vẫn bị chặn, kiểm tra quy tắc chặn dành cho QRDrop trong Windows Defender Firewall hoặc hỏi quản trị viên trên máy công ty.

### Chọn nơi lưu tệp nhận

- Trong **Cài đặt**, **Đổi thư mục mặc định** lưu lựa chọn cho những lần mở QRDrop sau. Khi chưa đặt, QRDrop dùng thư mục **Tải xuống** của hệ điều hành nếu có.
- **Chọn thư mục cho phiên này** chỉ đổi nơi lưu của phiên nhận hiện tại. Tắt nhận tệp sẽ đưa lựa chọn về thư mục mặc định.
- **Mở thư mục nhận** mở đúng nơi đang được chọn trên màn hình chính.

Trong **Cài đặt → Kích thước cửa sổ**, chọn **Gọn**, **Vừa** hoặc **Rộng**. Mặc định là **Vừa**. QRDrop nhớ lựa chọn cho lần mở sau.

### Gửi tệp từ điện thoại

Bật nhận tệp trên máy tính, rồi mở liên kết từ mã QR trên điện thoại. Đối chiếu mã bốn chữ số trên hai màn hình và bấm **Cho phép kết nối** trên máy tính. Chọn tệp trên điện thoại rồi bấm **Gửi tệp**. Khi gửi xong, bạn có thể chọn tệp khác và gửi tiếp trên cùng trang. Nếu mất kết nối, giữ tab mở. Khi có mạng trở lại, bấm **Gửi tiếp**. Phiên kéo dài 30 phút kể từ khi duyệt thiết bị.

Để máy tính khác gửi tệp cho bạn, chọn **Sao chép liên kết nhận tệp** ngay dưới QR. Mở liên kết bằng trình duyệt trên máy gửi và duyệt kết nối trên máy nhận.

### Gửi tệp từ máy tính

Trên màn hình chính của QRDrop, chọn **Chọn tệp để gửi**, **Chọn thư mục để gửi** hoặc kéo tệp vào cửa sổ. Có thể gửi khi nhận tệp đang tắt. Khi mục **Tệp đang chia sẻ** xuất hiện, chọn **Sao chép liên kết tải tệp**. Mở liên kết bằng trình duyệt trên thiết bị cùng mạng hoặc dán vào mục **Nhận từ máy tính khác** trong QRDrop. Điện thoại cũng có thể quét mã QR chia sẻ. Trong trình duyệt, chọn từng tệp hoặc bấm **Tải tất cả (.zip)** để tải cả nhóm. Giữ QRDrop mở trên máy gửi đến khi tải xong.

### Kiểm tra cập nhật

Trong **Cài đặt**, chọn **Kiểm tra cập nhật**. Nếu có bản QRDrop mới cho máy này, bấm **Xem bản cập nhật** để tải bộ cài từ trang phát hành. QRDrop chỉ liên hệ GitHub khi bạn yêu cầu kiểm tra.

### Kiểm thử bản phát triển

Chạy [các lệnh kiểm thử và build](#developer-checks) từ thư mục gốc của dự án. GitHub Actions tạo gói trình duyệt bằng phiên bản wasm-bindgen được khóa trong dự án. Xem [các phiên triển khai và kết quả kiểm tra thư viện](QRDROP_SESSIONS.md).

Để xác minh bản cài và luồng truyền tệp trên điện thoại, dùng [hướng dẫn kiểm thử thiết bị thật](QRDROP_DEVICE_TESTING.md).

### Tạo bộ cài trên GitHub

Khi cấu hình đã có trên GitHub, mở **Actions → QRDrop build → Run workflow**, chọn nhánh `main`. Đánh dấu **Create a draft release with the four tested installers** để tạo bản nháp gồm bốn bộ cài cho Windows Intel/AMD 64-bit, Windows ARM64, macOS Apple Silicon và Ubuntu 24.04 amd64, kèm tệp đối chiếu SHA-256. Kiểm tra bản nháp trong **Releases** rồi bấm **Publish release** khi muốn cho mọi người tải. Bỏ trống ô này nếu chỉ cần tải các bộ cài từ kết quả chạy.
