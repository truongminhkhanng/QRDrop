# Bảo mật QRDrop

[English](SECURITY.md) · **Tiếng Việt**

Hãy dùng QRDrop trên mạng nội bộ riêng mà bạn tin cậy. QRDrop dùng HTTP, nên người có thể nghe lén lưu lượng mạng có thể đọc nội dung tệp hoặc thông tin xác thực. Ứng dụng lắng nghe trên địa chỉ IPv4 riêng đã chọn và không cấu hình chuyển tiếp cổng trên router.

## Nhận và chia sẻ tệp

Khi mở QRDrop, chức năng nhận tệp đang tắt. Sau khi thiết bị gửi mở liên kết nhận, hai màn hình hiện mã ghép đôi bốn chữ số. Hãy đối chiếu mã trước khi duyệt thiết bị trên máy tính. Máy nhận kiểm tra thông tin xác thực của phiên và địa chỉ IP của thiết bị đã duyệt. Mỗi lượt gửi có quyền tải lên riêng. Trình duyệt lưu trạng thái trong phiên của tab để có thể tiếp tục lượt gửi bị gián đoạn.

Trong thời gian chia sẻ, người có liên kết tải và kết nối được tới máy tính có thể tải các tệp đã chia sẻ. Chỉ gửi liên kết cho người bạn muốn chia sẻ tệp.

## Lưu tệp

Máy tính đối chiếu kích thước và SHA-256 khi đọc dữ liệu tạm và ghi bản sao vào thư mục đích. Máy tính đồng bộ bản sao xuống ổ đĩa rồi lưu với tên đã chọn. Nếu trùng tên, tệp đang có được giữ nguyên. SHA-256 giúp phát hiện dữ liệu sai lệch. HTTP không mã hóa lưu lượng và không ngăn người chặn kết nối sửa cả dữ liệu lẫn mã kiểm tra.

Khi báo lỗi, gửi kèm phiên bản QRDrop, hệ điều hành, các bước tái hiện và thông báo trên màn hình. Hãy bỏ liên kết QR, thông tin xác thực và tệp riêng tư khỏi báo cáo. Xem [hướng dẫn kiểm thử thiết bị](docs/QRDROP_DEVICE_TESTING.md).
