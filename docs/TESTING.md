# Kiểm thử QRDrop

Chạy các lệnh sau từ thư mục gốc của dự án.

```powershell
cargo test --locked --manifest-path Cargo.toml
cargo test --locked --manifest-path checks/tus-rs/Cargo.toml
cargo fmt --all --manifest-path Cargo.toml -- --check
```

Để kiểm tra desktop, tạo gói WASM theo [hướng dẫn build](GUIDE.md#developer-checks), rồi chạy lệnh sau.

```powershell
cargo test --locked --release --manifest-path crates/qrdrop-desktop/Cargo.toml
```

## Kiểm tra trên thiết bị thật

Dùng cùng một bản QRDrop cho các ca trong [hướng dẫn kiểm thử thiết bị](QRDROP_DEVICE_TESTING.md). Ghi mẫu máy, trình duyệt, mạng, thư mục đích và kết quả từng ca. Kiểm tra thêm các tình huống sau trên iPhone Safari và Android Chrome.

- Chọn 50 ảnh, ngắt Wi-Fi giữa lượt gửi, giữ tab mở rồi kết nối lại. Bấm **Gửi tiếp** một lần và kiểm tra máy tính lưu đủ 50 ảnh, mỗi ảnh đúng một bản.
- Thử khi ổ chứa dữ liệu tạm hoặc ổ đích thiếu chỗ. Máy tính phải báo thiếu dung lượng trước khi nhận nội dung tệp.
- Gửi tệp trùng tên với một tệp có sẵn. Xác nhận lượt gửi báo xung đột và nội dung tệp cũ còn nguyên.
- Chia sẻ một nhóm tệp từ máy tính, tải từng tệp rồi tải cả nhóm bằng **Tải tất cả (.zip)**. So sánh tên và nội dung với tệp nguồn.
