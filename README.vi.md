# QRDrop

[English](README.md) · **Tiếng Việt**

Gửi tệp giữa điện thoại và máy tính cùng mạng nội bộ bằng mã QR hoặc liên kết. Ứng dụng máy tính viết bằng Rust. Điện thoại và máy tính khác có thể dùng trình duyệt.

## Bản thử QRDrop V2

[Tải QRDrop V2 2.0.0-alpha.1](https://github.com/truongminhkhanng/QRDrop/releases/tag/qrdrop-v2.0.0-alpha.1) cho Windows x64, Mac dùng chip Apple Silicon hoặc Ubuntu x64.

1. Trên máy tính nhận, bấm **Bật nhận tệp**.
2. Trên thiết bị gửi, quét mã QR hoặc mở liên kết nhận tệp bằng trình duyệt.
3. Đối chiếu mã bốn chữ số trên hai màn hình rồi bấm **Cho phép kết nối** trên máy nhận. Sau khi được duyệt, bạn có thể gửi nhiều lượt trên cùng trang trong phiên.

[Hướng dẫn sử dụng](v2/README.md#tiếng-việt) · [PhoneDrop 1.0.7](https://github.com/truongminhkhanng/QRDrop/releases/tag/phonedrop-v1.0.7)

## QRDrop V1

<details>
<summary>Các bản QRDrop trước và hướng dẫn</summary>

QRDrop 1.0.0 hỗ trợ gửi tệp trong mạng nội bộ. Mã nguồn phát triển riêng của V1.1 có máy chủ trung chuyển HTTPS chưa được triển khai và chưa có bộ cài phát hành.

## Nhận qua Internet trong 1.1.0

Khi máy chủ đã triển khai và bộ cài đã được cấu hình, giữ **Kết nối mạng** ở **Tự động chọn**, bật nhận rồi quét QR trên điện thoại. Máy tính có thể dùng mạng dây hoặc Wi-Fi; điện thoại có thể dùng mạng khác hoặc dữ liệu di động. Cả hai cần Internet và QRDrop phải đang mở trên máy tính. Người dùng không cần cấu hình cổng router hay cài công cụ tunnel.

Trình duyệt mới cần được cho phép trên máy tính trong **30 giây kể từ lúc gửi yêu cầu**. Hết hạn, yêu cầu mất hiệu lực và ứng dụng tự tạo QR mới khi nhận tệp vẫn bật. Tải lại hoặc thử lại không kéo dài thời gian xác nhận. Lần gửi đã được cho phép có thời gian chờ truyền riêng.

Để ghi nhớ trình duyệt, chọn **Tin cậy trình duyệt này cho những lần gửi sau** khi cho phép lần đầu. Những yêu cầu sau từ trình duyệt đó có thể được nhận tự động khi nhận tệp đang bật; mỗi lần gửi vẫn cần QR mới và danh sách tệp cố định. Thu hồi trong **Cài đặt → Thiết bị tin cậy → Xóa quyền tin cậy**. Đổi trình duyệt hoặc xóa dữ liệu trình duyệt cần xác nhận lại. Chọn địa chỉ mạng cụ thể sẽ dùng HTTP nội bộ và không hỗ trợ ghi nhớ quyền tin cậy.

Tệp gửi qua Internet đi qua máy chủ trung chuyển. **Đơn vị vận hành máy chủ có thể thấy nội dung tệp và thông tin xác thực.** HTTPS bảo vệ từng chặng kết nối; chưa có mã hóa đầu cuối chống lại máy chủ. HTTP nội bộ vẫn chưa mã hóa. Xem [thông tin bảo mật](SECURITY.vi.md) và [triển khai máy chủ](docs/RELAY_DEPLOYMENT.md). HTTPS công khai, cài đặt và truyền tệp giữa điện thoại/máy tính khác mạng vẫn cần kiểm tra trước khi phát hành.

## Tải và cài đặt

Mở [QRDrop 1.0.0](https://github.com/truongminhkhanng/QRDrop/releases/tag/v1.0.0), chọn bộ cài phù hợp với máy tính:

| Máy tính | Bộ cài | Cách cài |
|---|---|---|
| Windows 64-bit | `QRDrop_1.0.0_x64-setup.exe` | Mở tệp và làm theo hướng dẫn |
| Mac dùng chip Apple Silicon | `QRDrop_1.0.0_aarch64.dmg` | Mở tệp, kéo QRDrop vào Applications |
| Ubuntu/Debian 64-bit | `QRDrop_1.0.0_amd64.deb` | Mở bằng trình quản lý phần mềm để cài |
| Linux 64-bit | `QRDrop_1.0.0_amd64.AppImage` | Cấp quyền chạy cho tệp rồi mở |

**Không cần cài Node.js, npm hay Rust.** Chưa có bộ cài cho Mac Intel. Cấu hình macOS tối thiểu là 13.0.

Nếu repository còn riêng tư, hãy đăng nhập GitHub bằng tài khoản được cấp quyền để tải. Khi Release công khai, bạn có thể tải mà không cần đăng nhập.

Windows chưa có chữ ký nhà phát hành; macOS chưa notarize. Hệ điều hành có thể hiện cảnh báo khi mở bộ cài. Khả năng cài đặt và sử dụng trên từng thiết bị vẫn cần kiểm tra.

## Gửi tệp lần đầu

1. Kết nối điện thoại và máy tính vào cùng mạng Wi-Fi hoặc mạng nội bộ có thể truy cập nhau.
2. Mở QRDrop trên máy tính. Trong **Cài đặt**, chọn thư mục muốn lưu tệp.
3. Bấm **Bật nhận tệp**. Dùng camera điện thoại quét mã QR đang hiển thị.
4. Trên điện thoại, chọn tệp rồi bấm **Yêu cầu gửi tệp**.
5. Kiểm tra danh sách trên máy tính và bấm **Cho phép**.
6. Giữ trang gửi tệp mở và màn hình điện thoại hoạt động đến khi hoàn tất. Bấm **Mở thư mục** trên máy tính để xem tệp đã nhận.

QRDrop kiểm tra dữ liệu trước khi lưu hoàn tất và không ghi đè tệp đã có. Khi trùng tên, tệp mới được lưu với tên khác.

## Bật, tắt và làm mới QR

- Khi mở QRDrop, nhận tệp đang **tắt**. Bấm **Bật nhận tệp** để tạo mã QR.
- **Tắt nhận tệp** đóng kết nối nhận. Tệp đã lưu được giữ lại; phần gửi chưa hoàn tất bị hủy và dọn đi.
- **Làm mới QR** thay mã đang dùng. Mã cũ hết hiệu lực. Nếu đã có yêu cầu hoặc đang gửi, ứng dụng hỏi xác nhận trước khi kết thúc phiên.
- Sau khi một lần gửi kết thúc, bấm **Bật nhận tệp** để nhận tiếp.
- Đóng hoàn toàn QRDrop sẽ dừng nhận. Thu nhỏ cửa sổ vẫn giữ ứng dụng chạy.

## Nếu không kết nối được

- Kiểm tra hai thiết bị có thể truy cập nhau. Wi-Fi khách, VPN hoặc thiết lập cách ly thiết bị có thể chặn kết nối.
- Cho phép QRDrop truy cập mạng nội bộ khi hệ điều hành hỏi. Trong **Cài đặt**, chọn kết nối mạng phù hợp rồi tạo mã QR mới.
- Nếu mã đã hết hạn, đã dùng hoặc điện thoại đổi mạng, tạo mã QR mới và quét lại.
- Nếu gửi bị gián đoạn, giữ trang đang mở để thử lại. Khi tải lại trang hoặc mở lại ứng dụng, cần quét QR mới.
- Nếu không lưu được tệp, kiểm tra dung lượng trống và quyền ghi; thử chọn thư mục khác.

## Quyền riêng tư

Trong bản 1.0.0 dùng mạng nội bộ đã phát hành, tệp đi trực tiếp từ điện thoại đến máy tính, không qua máy chủ đám mây. Máy tính phải cho phép trước khi nhận dữ liệu. Đường truyền Internet và quyền tin cậy tùy chọn của 1.1.0 được mô tả phía trên.

**Kết nối HTTP chưa mã hóa. Chỉ dùng trên mạng bạn tin cậy.** Mã QR và quyền gửi không thay thế mã hóa mạng. Xem [thông tin bảo mật](SECURITY.vi.md) để biết thêm.

QRDrop giữ nguyên dữ liệu tệp do trình duyệt cung cấp. Với ảnh hoặc video chọn từ Photos, dữ liệu có thể khác bản gốc trong thư viện của điện thoại.

</details>
