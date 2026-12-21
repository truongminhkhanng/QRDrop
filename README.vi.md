# QRDrop

[English](README.md) · **Tiếng Việt**

QRDrop giúp bạn gửi ảnh, video và thư mục giữa điện thoại và máy tính, hoặc giữa hai máy tính trong cùng mạng nội bộ. Bạn chỉ cần cài QRDrop trên máy tính. Điện thoại quét mã QR để gửi hoặc tải tệp bằng trình duyệt. Dữ liệu truyền trực tiếp giữa hai thiết bị qua Wi-Fi hoặc Ethernet.

## Tải và cài đặt

Mở [trang phát hành QRDrop](https://github.com/truongminhkhanng/QRDrop/releases), chọn bản QRDrop hiện tại, rồi mở mục **Assets** để tải bộ cài. Các mục **Source code** dành cho người muốn tự biên dịch ứng dụng.

| Máy của bạn | Phần cuối tên bộ cài | Cách cài |
| --- | --- | --- |
| Windows 10 hoặc 11, chip Intel hoặc AMD 64-bit | `Windows-x64.exe` | Chạy bộ cài, rồi mở QRDrop từ menu Start. |
| Windows dùng chip ARM64 | `Windows-arm64.exe` | Chọn phiên bản có bộ cài riêng cho ARM64. |
| Mac dùng chip Apple silicon | `macOS-arm64.dmg` | Mở tệp DMG rồi kéo QRDrop vào Applications. |
| Ubuntu 24.04, chip Intel hoặc AMD 64-bit | `Ubuntu-amd64.deb` | Mở gói DEB bằng trình cài đặt phần mềm. |

Bản phát hành hiện tại có bộ cài Windows x64, Windows ARM64, macOS arm64 và Ubuntu amd64. Xem mục **Assets** để biết các bộ cài có thể tải và đối chiếu mã kiểm tra trong `SHA256SUMS.txt`.

**Tường lửa Windows.** Nếu bộ cài có mục **Allow file transfers on private networks (requires administrator approval)**, hãy giữ dấu chọn và xác nhận khi Windows hỏi quyền quản trị. Thực hiện trên từng máy tính dùng để nhận hoặc chia sẻ tệp. Quy tắc này cho phép các thiết bị cùng mạng con kết nối TCP đến QRDrop trên mạng **Private**. Nếu đã bỏ qua tùy chọn, bạn có thể chạy lại bộ cài.

## Gửi tệp từ điện thoại vào máy tính

1. Kết nối hai thiết bị vào cùng mạng nội bộ. Mở QRDrop trên máy nhận. Ứng dụng dùng thư mục Tải xuống nếu có. Để đổi nơi lưu cho lượt này, bấm **Chọn thư mục cho phiên này**.
2. Trên máy tính, bấm **Bật nhận tệp**. Dùng điện thoại quét mã QR. Nếu gửi từ máy tính khác, bạn có thể bấm **Sao chép liên kết nhận tệp** rồi mở liên kết đó trên máy gửi.
3. Đối chiếu bốn chữ số trên hai màn hình. Nếu khớp, bấm **Cho phép kết nối** trên máy nhận.
4. Trên điện thoại, chọn tệp rồi bấm **Gửi tệp**. Khi tiến trình đạt 100%, giữ trang mở trong lúc máy tính kiểm tra và lưu. Bạn có thể đóng trang khi thấy thông báo đã lưu tất cả tệp.

**Gửi từ hai điện thoại cùng lúc.** Sau khi điện thoại đầu tiên mở liên kết QR, máy tính hiện mã QR mới. Dùng điện thoại thứ hai cùng mạng quét mã mới này. Đối chiếu và duyệt mã riêng của từng điện thoại. Cả hai có thể gửi vào thư mục đã chọn cùng lúc. Máy tính hiển thị tiến trình của từng máy.

Trong lúc gửi, chọn thêm tệp hoặc thư mục rồi bấm **Thêm vào hàng chờ**. Giữ trang mở. Khi máy tính xác nhận đã lưu lượt hiện tại, QRDrop tự gửi lượt kế tiếp theo thứ tự đã thêm. Nếu mất kết nối, bấm **Gửi tiếp** sau khi có mạng trở lại. Các lượt chờ được giữ trong tab đang mở, trong thời hạn 30 phút của phiên đã duyệt.

Trước khi truyền, QRDrop kiểm tra dung lượng trống ở nơi lưu tạm và thư mục đích. Máy nhận đối chiếu kích thước và SHA-256 trước khi xác nhận lưu. Nếu trùng tên, tệp đã có vẫn được giữ nguyên.

## Gửi tệp từ máy tính sang thiết bị khác

1. Trong QRDrop, bấm **Chọn tệp để gửi** hoặc **Chọn thư mục để gửi**. Bạn vẫn có thể gửi khi chức năng nhận đang tắt.
2. Chờ mục **Tệp đang chia sẻ** xuất hiện. Cho người nhận quét mã QR ở mục này hoặc bấm **Sao chép liên kết tải tệp**. Giữ QRDrop mở cho đến khi người nhận tải xong.
3. Trên thiết bị nhận, mở liên kết bằng trình duyệt. Bấm tên một tệp để tải riêng hoặc **Tải tất cả (.zip)** để tải cả nhóm. Nếu máy nhận cũng có QRDrop, bạn có thể dán liên kết vào **Nhận từ máy tính khác**, bấm **Mở liên kết** rồi chọn tệp cần lưu.

Trong thời gian chia sẻ, ai có liên kết và kết nối được tới máy gửi đều có thể tải tệp. Bấm **Dừng chia sẻ** khi xong. QRDrop giữ nguyên dữ liệu do trình chọn tệp cung cấp. Với ảnh hoặc video, thư viện ảnh của điện thoại có thể xuất ra phiên bản khác bản gốc.

## Xử lý sự cố

| Hiện tượng | Cách xử lý |
| --- | --- |
| Điện thoại quét QR nhưng trang không mở | Kiểm tra hai thiết bị cùng mạng. Trong **Cài đặt** của QRDrop, chọn địa chỉ IPv4 nội bộ đang dùng. Wi-Fi dành cho khách có thể chặn kết nối giữa các thiết bị. Trên Windows, kiểm tra loại mạng và quyền tường lửa của QRDrop. |
| Wi-Fi mất kết nối giữa chừng | Giữ tab gửi mở và để máy tính tiếp tục nhận. Khi kết nối lại cùng mạng, bấm **Gửi tiếp** nếu phiên còn hiệu lực. Nếu phiên đã hết hạn, ghép đôi lại. |
| Máy nhận báo thiếu dung lượng | Dọn chỗ trên cả ổ chứa dữ liệu tạm và ổ lưu tệp, rồi bấm **Gửi tiếp**. Muốn đổi thư mục đích, chọn thư mục trước khi bật phiên nhận mới. |
| Hai máy ở hai địa điểm khác nhau | Mã QR chứa địa chỉ nội bộ của máy tính. QRDrop chưa có máy chủ trung chuyển qua Internet. Hai thiết bị cần kết nối được với nhau trong cùng mạng nội bộ. |

QRDrop dùng HTTP, nên dữ liệu truyền qua mạng chưa được mã hóa. Hãy dùng mạng riêng mà bạn tin cậy. Xem [chi tiết bảo mật](SECURITY.vi.md), [hướng dẫn cài đặt và cập nhật](docs/GUIDE.md#tiếng-việt) hoặc [hướng dẫn kiểm thử trên thiết bị thật](docs/QRDROP_DEVICE_TESTING.md).

## Chạy từ mã nguồn

Mở terminal ở thư mục gốc của dự án. Chuẩn bị Rust stable và bộ công cụ biên dịch của hệ điều hành. Windows dùng MSVC, macOS dùng Xcode Command Line Tools. Các gói cần cài cho Ubuntu được liệt kê trong [cấu hình build](.github/workflows/qrdrop.yml). Hãy tạo gói WebAssembly trước vì ứng dụng máy tính nhúng gói này để phục vụ trang gửi và tải tệp.

```sh
rustup target add wasm32-unknown-unknown --toolchain stable
cargo +stable build --locked --release --target wasm32-unknown-unknown --manifest-path crates/qrdrop-web/Cargo.toml
cargo +stable install wasm-bindgen-cli --version 0.2.130 --locked
wasm-bindgen --target web --out-dir crates/qrdrop-web/bundle crates/qrdrop-web/target/wasm32-unknown-unknown/release/qrdrop_web.wasm
cargo +stable run --locked --release --manifest-path crates/qrdrop-desktop/Cargo.toml
```

Phiên bản công cụ dòng lệnh phải khớp với `wasm-bindgen` trong [tệp khóa của phần web](crates/qrdrop-web/Cargo.lock). Chạy hai lệnh sau ở thư mục gốc để kiểm thử phần lõi và truyền tệp.

```sh
cargo +stable test --locked --manifest-path Cargo.toml
cargo +stable test --locked --manifest-path checks/tus-rs/Cargo.toml
```

Người quản lý dự án có thể dùng GitHub Actions để đóng gói từ `main`, kiểm tra từng bộ cài và tạo bản nháp kèm mã SHA-256. [Hướng dẫn phát hành](docs/GUIDE.md#tạo-bộ-cài-trên-github)
