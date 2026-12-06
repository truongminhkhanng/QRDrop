# Kiểm thử QRDrop V2 trên thiết bị thật

Dùng bộ cài từ cùng một lượt CI V2. Ghi mã commit, phiên bản hệ điều hành, trình duyệt, mẫu thiết bị và cách mỗi máy kết nối mạng. Báo kết quả theo từng cặp thiết bị. Giữ mã QR và liên kết phiên ngoài báo cáo vì chúng dùng để cấp quyền kết nối.

## Thiết bị

- Máy tính chạy Windows x64, macOS Apple Silicon hoặc Ubuntu x64. Kiểm tra cài đặt và khởi động trên cả ba nền tảng.
- iPhone dùng Safari và Android dùng Chrome. Đặt điện thoại và máy tính trong cùng mạng. Kiểm tra cả máy tính dùng Ethernet và điện thoại dùng Wi‑Fi nếu mạng hỗ trợ.
- Hai máy tính chạy QRDrop V2 để kiểm tra phát hiện thiết bị và truyền thư mục.

## Luồng kiểm thử

| Ca | Thao tác | Kết quả cần thấy |
|---|---|---|
| Hiển thị tiếng Việt | Mở QRDrop và vào **Cài đặt**. | Tiêu đề, nhãn và nút hiển thị đầy đủ dấu tiếng Việt. |
| Kích thước cửa sổ | Trong **Cài đặt**, chọn **Rộng**, rồi thoát và mở lại QRDrop. | Cửa sổ đổi kích thước và khôi phục lựa chọn khi mở lại. |
| Bật và tắt nhận | Mở QRDrop, bật nhận, làm mới QR rồi tắt nhận. Thử mở từng liên kết trên điện thoại. | Nhận tệp ban đầu đang tắt. Chỉ QR hiện tại kết nối được khi đang bật nhận. |
| Duyệt thiết bị | Quét và mở QR. Đối chiếu mã bốn chữ số trên điện thoại với mã trên máy tính rồi bấm **Cho phép kết nối**. Thử lại với **Từ chối** và với yêu cầu hết hạn. | Điện thoại chỉ chọn được tệp sau khi thiết bị được duyệt. Yêu cầu hết hạn hoặc bị từ chối cần mã QR mới. |
| Chọn nơi lưu | Đặt thư mục mặc định trong **Cài đặt**, chọn một thư mục khác cho phiên này rồi bấm **Mở thư mục nhận**. Gửi một tệp rồi mở lại ứng dụng. | Trình quản lý tệp mở đúng thư mục của phiên và tệp được lưu tại đó. Ứng dụng nhớ thư mục mặc định cho phiên sau. |
| Điện thoại gửi tệp | Quét QR và duyệt thiết bị. Chọn nhiều tệp từ Files trên iPhone hoặc trình quản lý tệp trên Android rồi bấm **Gửi tệp**. Khi lưu xong, chọn một tệp khác và gửi tiếp trên cùng trang. | Cả hai lượt tự chạy sau khi bấm **Gửi tệp**. Tệp chỉ xuất hiện sau khi xác minh. Lượt thứ hai dùng cùng phiên đã duyệt. |
| Gián đoạn và tiếp tục | Dùng một tệp đủ lớn, ngắt Wi‑Fi giữa lượt gửi rồi kết nối lại. Thử tạm dừng và tiếp tục. Tải lại tab, chọn lại đúng tệp rồi bấm **Gửi tệp**. | Lượt gửi tiếp tục và lưu đúng một bản hoàn chỉnh. |
| Hủy hoặc từ chối | Từ chối một thiết bị, rồi duyệt một phiên mới và hủy khi đang gửi nhiều tệp. | Thiết bị bị từ chối không tạo tệp. Lượt đã hủy không ghi thêm tệp hoàn chỉnh. Tệp đã lưu vẫn còn và thiết bị đã duyệt có thể gửi lượt mới. |
| Máy tính gửi tệp | Chọn hoặc kéo thả tệp vào QRDrop. Quét mã QR chia sẻ rồi tải trên Safari và Chrome. | Trình duyệt tải tệp và nội dung khớp tệp nguồn. |
| Mở liên kết trên máy tính khác | Sao chép liên kết nhận dưới QR rồi mở trong trình duyệt máy gửi. Ở chiều ngược lại, chọn một tệp để gửi và sao chép liên kết tải trong mục **Tệp đang chia sẻ**. | Liên kết nhận mở trang chọn tệp sau khi duyệt thiết bị. Liên kết tải mở danh sách tệp đã chia sẻ. |
| Máy tính gửi thư mục | Chọn thiết bị phát hiện được trong LAN hoặc dùng liên kết chia sẻ. Duyệt lượt gửi trên máy nhận. | Tệp nằm đúng thư mục con, các tệp trùng tên đã có được giữ nguyên. |

So sánh SHA-256 của nguồn và đích ở cả hai chiều. Với ảnh hoặc video cần giữ bản gốc, xuất bản gốc ra ứng dụng quản lý tệp trước khi chọn. Ghi riêng kết quả khi chọn trực tiếp từ thư viện ảnh vì trình chọn tệp của hệ điều hành có thể cung cấp một bản đã chuyển đổi.

Khi thấy chậm ở nút **Thêm** của trình chọn tệp, ghi riêng thời gian từ lúc bấm nút đến khi QRDrop hiện số tệp đã chọn. Đo riêng từ lúc bấm **Gửi tệp** đến khi máy tính hiện yêu cầu.

## Ghi kết quả

Ghi mỗi ca là **Đạt**, **Lỗi** hoặc **Chưa thử**, kèm nền tảng và trình duyệt. Với ca lỗi, ghi bước xảy ra lỗi, thời điểm và thông báo trên màn hình. Với phép đo hiệu năng, ghi dung lượng, thời gian từ bắt đầu gửi đến khi tệp được lưu, cùng cấu hình mạng và ổ đĩa. Kết quả Chromium trên CI là bằng chứng riêng cho luồng tự động hóa. [Kết quả kiểm thử Chromium](https://github.com/truongminhkhanng/QRDrop/actions/runs/47512961472)
