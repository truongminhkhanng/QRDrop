# Kiểm thử QRDrop V2 trên thiết bị thật

Dùng bộ cài từ cùng một lượt CI V2. Ghi mã commit, phiên bản hệ điều hành, trình duyệt, mẫu thiết bị và cách mỗi máy kết nối mạng. Báo kết quả theo từng cặp thiết bị. Giữ mã QR và liên kết phiên ngoài báo cáo vì chúng dùng để cấp quyền kết nối.

## Thiết bị

- Máy tính chạy Windows x64, macOS Apple Silicon hoặc Ubuntu x64. Kiểm tra cài đặt và khởi động trên cả ba nền tảng.
- iPhone dùng Safari và Android dùng Chrome. Đặt điện thoại và máy tính trong cùng mạng. Kiểm tra cả máy tính dùng Ethernet và điện thoại dùng Wi‑Fi nếu mạng hỗ trợ.
- Hai máy tính chạy QRDrop V2 để kiểm tra phát hiện thiết bị và truyền thư mục.

## Luồng kiểm thử

| Ca | Thao tác | Kết quả cần thấy |
|---|---|---|
| Bật và tắt nhận | Mở QRDrop, bật nhận, làm mới QR rồi tắt nhận. Thử mở từng liên kết trên điện thoại. | Nhận tệp ban đầu đang tắt. Chỉ QR hiện tại kết nối được khi đang bật nhận. |
| Chọn nơi lưu | Đặt thư mục mặc định trong **Cài đặt**, chọn một thư mục khác cho phiên này, gửi một tệp rồi mở lại ứng dụng. | Tệp lưu vào thư mục của phiên. Ứng dụng nhớ thư mục mặc định cho phiên sau. |
| Điện thoại gửi tệp | Quét QR, chọn nhiều tệp từ Files trên iPhone hoặc trình quản lý tệp trên Android. Kiểm tra danh sách trên desktop rồi chọn **Cho phép**. | Tệp chỉ xuất hiện sau khi được duyệt và xác minh. Tốc độ, tiến độ và thời gian còn lại cập nhật trong lượt gửi. |
| Gián đoạn và tiếp tục | Dùng một tệp đủ lớn, ngắt Wi‑Fi giữa lượt gửi rồi kết nối lại. Thử tạm dừng và tiếp tục. Tải lại tab, rồi chọn lại đúng tệp. | Lượt gửi tiếp tục và lưu đúng một bản hoàn chỉnh. |
| Hủy hoặc từ chối | Từ chối một yêu cầu, rồi tạo phiên khác và hủy khi đang gửi nhiều tệp. | Yêu cầu bị từ chối không tạo tệp. Phiên đã hủy không ghi thêm tệp hoàn chỉnh, các tệp đã lưu vẫn còn. |
| Máy tính gửi tệp | Chọn hoặc kéo thả tệp vào QRDrop. Quét mã QR chia sẻ rồi tải trên Safari và Chrome. | Trình duyệt tải tệp và nội dung khớp tệp nguồn. |
| Máy tính gửi thư mục | Chọn thiết bị phát hiện được trong LAN hoặc dùng liên kết chia sẻ. Duyệt lượt gửi trên máy nhận. | Tệp nằm đúng thư mục con, các tệp trùng tên đã có được giữ nguyên. |

So sánh SHA-256 của nguồn và đích ở cả hai chiều. Với ảnh hoặc video cần giữ bản gốc, xuất bản gốc ra ứng dụng quản lý tệp trước khi chọn. Ghi riêng kết quả khi chọn trực tiếp từ thư viện ảnh vì trình chọn tệp của hệ điều hành có thể cung cấp một bản đã chuyển đổi.

## Ghi kết quả

Ghi mỗi ca là **Đạt**, **Lỗi** hoặc **Chưa thử**, kèm nền tảng và trình duyệt. Với ca lỗi, ghi bước xảy ra lỗi, thời điểm và thông báo trên màn hình. Với phép đo hiệu năng, ghi dung lượng, thời gian từ bắt đầu gửi đến khi tệp được lưu, cùng cấu hình mạng và ổ đĩa. Kết quả Chromium trên CI là bằng chứng riêng cho luồng tự động hóa. [Kết quả kiểm thử Chromium](https://github.com/truongminhkhanng/QRDrop/actions/runs/47512961472)
