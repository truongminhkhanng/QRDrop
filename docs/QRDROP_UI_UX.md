# Định hướng UI/UX QRDrop

**Trạng thái:** đã triển khai trong QRDrop ở lượt 2026-12-17. Các kiểm tra tự động đã đạt, còn kiểm tra iPhone Safari và Android Chrome thật.

## Phạm vi và cơ sở

- Phạm vi là ứng dụng desktop native trong `crates/qrdrop-desktop` và trang gửi trên điện thoại trong `crates/qrdrop-web`.
- Desktop đã có trạng thái nhận, QR, thư mục đích, gửi tệp, chia sẻ tải xuống và hộp thoại duyệt thiết bị. Nguồn chính là `crates/qrdrop-desktop/src/main.rs`.
- Trang điện thoại có hai bộ chọn tệp, nút gửi, tạm dừng, hủy và một vùng `aria-live` cho trạng thái. Nguồn là `crates/qrdrop-web/static/index.html` và `crates/qrdrop-web/src/lib.rs`.
- Luồng kiểm thử đã yêu cầu đối chiếu mã bốn chữ số, duyệt một lần rồi gửi nhiều lượt. Xem `docs/QRDROP_DEVICE_TESTING.md`.

Skill `ui-ux-pro-max` đã được cài trong `.agents/skills/ui-ux-pro-max` từ upstream commit `b8120d26abb98dd435d8fdc47f780e44475b357b`. Các truy vấn đã kiểm chứng cho QRDrop gồm `Flat Design`, `Progress Indicators`, `Contextual Live Badge Updates` và hướng dẫn kích thước vùng chạm theo từng nền tảng. Kết quả chỉ dùng làm cơ sở tham khảo, không tự động thay thế quyết định giao diện hiện có.

## Hướng hình ảnh và nguyên tắc

- Giữ bố cục phẳng, rõ, ít trang trí, không thêm gradient hoặc đổ bóng để QR, mã ghép đôi và trạng thái truyền được ưu tiên.
- Giữ nhận diện QR đen trắng và biểu tượng máy bay giấy. Dùng font native/system trên web và font Noto Sans đã đóng gói cho desktop để không phụ thuộc CDN.
- Dùng màu theo ngữ nghĩa cho trạng thái. Màu không được là tín hiệu duy nhất. Mọi trạng thái cần có chữ, biểu tượng có nhãn hoặc thay đổi bố cục tương ứng.
- Giữ hai chiều gửi và nhận hoạt động độc lập. Không biến giao diện thành công tắc độc quyền giữa hai chiều.
- Dùng câu chữ tiếng Việt hiện có của QRDrop. Nút gọi đúng hành động, lỗi nói việc xảy ra và bước tiếp theo. Mã ví dụ trong trao đổi không trở thành giá trị mặc định.

## Thứ tự cải thiện

### 1. Làm rõ điểm kiểm soát ghép đôi

Đây là lát cắt đầu tiên vì mọi lượt điện thoại gửi vào desktop đều đi qua bước này.

- Desktop đưa mã bốn chữ số, thiết bị đang chờ, thời gian còn lại và hai hành động `Từ chối` và `Cho phép kết nối` vào một khối dễ quét.
- Điện thoại tách mã thành vùng nổi bật có nhãn `Mã kết nối`, kèm câu `Đối chiếu mã trên hai thiết bị để tiếp tục.`
- Khi chưa được duyệt, giữ bộ chọn tệp bị khóa và giải thích ngắn rằng cần máy tính duyệt kết nối trước.
- Khi mã hết hạn hoặc bị từ chối, nêu rõ cần quét mã QR mới. Không cho tiến vào bước chọn tệp bằng trạng thái cũ.

Tiêu chí nghiệm thu

- Ở bề rộng 320 và 375 CSS px, mã và hướng dẫn không bị cắt hoặc tạo cuộn ngang.
- Trên desktop 560×620, mã, thiết bị, thời gian và hai nút nhìn thấy cùng nhau trong trạng thái chờ.
- Bấm từ chối hoặc để hết hạn không tạo tệp. Duyệt một lần cho phép gửi hai lượt liên tiếp mà không hỏi lại.

### 2. Tách rõ ý định nhận và gửi trên desktop

- Nhóm **Nhận tệp** giữ QR nhận, trạng thái bật/tắt, thư mục đích và tiến trình nhận.
- Nhóm **Gửi tệp** giữ chọn tệp, chọn thư mục, QR chia sẻ và liên kết tải.
- Chỉ hiển thị liên kết dưới đúng nhóm hành động của nó. Tắt nhận không khóa thao tác gửi.
- Giữ các kích thước cửa sổ Gọn, Vừa và Rộng. Không đặt nội dung quan trọng vào vùng chỉ xuất hiện sau cuộn trong cỡ Gọn.

Tiêu chí nghiệm thu

- Người dùng luôn phân biệt được đang cấp quyền nhận hay đang tạo lượt gửi.
- Có thể bật nhận, mở hộp thoại duyệt và đồng thời chuẩn bị một lượt gửi đi.
- Liên kết nhận và liên kết tải có nhãn riêng, sao chép đúng hành động.

### 3. Làm cho tiến trình phản ánh kết quả đã lưu

- Trên điện thoại và desktop, dùng các giai đoạn ngắn: chuẩn bị, đang gửi, máy tính đang kiểm tra và lưu, đã lưu.
- Hiển thị phần trăm hoặc byte trong lúc truyền. Sau khi hết byte, giữ trạng thái kiểm tra và lưu cho tới khi server xác nhận.
- Vùng trạng thái chỉ thông báo các thay đổi giai đoạn có ý nghĩa cho trình đọc màn hình. Không biến từng phần trăm thành một thông báo cạnh tranh.
- Tên tệp dài phải xuống dòng hoặc rút gọn có chủ đích. Không để tên phá bố cục.

Tiêu chí nghiệm thu

- Không hiện thành công trước khi tệp đã được xác minh và lưu.
- Tạm dừng, tiếp tục và hủy có phản hồi ngay, trạng thái nút nói đúng hành động tiếp theo.
- Lỗi hết hạn, lỗi xác minh và lỗi thư mục đều có bước khôi phục mà không lộ stack trace hoặc đường dẫn nội bộ.

## Cách triển khai theo lát cắt

1. Lát cắt ghép đôi, chỉ chạm `main.rs`, `index.html`, `lib.rs` và `style.css`. Không đổi API hoặc giao thức.
2. Lát cắt phân nhóm desktop, kiểm tra lại cả trường hợp nhận đang tắt và gửi đi đang hoạt động.
3. Lát cắt phản hồi tiến trình, sau đó chạy bộ kiểm thử trong `docs/QRDROP_DEVICE_TESTING.md` ở trình duyệt Chromium, Safari và Android Chrome khi có thiết bị.

## Kiểm tra trước khi chốt giao diện

- Keyboard focus nhìn thấy được trên desktop. Trên web, vùng chạm đủ lớn theo nền tảng và không dùng hover làm tín hiệu duy nhất.
- Bố cục không cuộn ngang ở 320, 375 và 768 CSS px. Kiểm tra dark/light mode và tương phản chữ.
- Trạng thái ghép đôi, đang truyền, đang lưu, thành công, hết hạn, bị từ chối, tạm dừng và hủy đều có câu chữ ngắn, nhất quán.
- Kiểm tra hai lượt gửi trong cùng một lần duyệt, gửi khi nhận đang tắt, tải lại trang và tên tệp dài.
- Chưa coi build hoặc test tự động là bằng chứng cho luồng điện thoại thật. Vẫn cần kiểm tra iPhone Safari và Android Chrome trên cùng mạng LAN.

## Kết quả triển khai 2026-12-17

- Giữ lựa chọn trình duyệt sau lỗi kết nối. Nút **Gửi tiếp** dùng lại manifest và ticket đã lưu, Tus đọc offset hiện có nên các phần đã nhận không truyền lại.
- Kiểm tra dung lượng trên thư mục tạm và thư mục đích trước khi tạo lượt gửi. Nếu hai thư mục cùng ổ đĩa, phép kiểm tra dành chỗ cho cả bản tạm và bản hoàn chỉnh. API trả lỗi 507 trước khi ghi dữ liệu.
- Tải xuống có thêm **Tải tất cả (.zip)**. Tải từng tệp vẫn giữ nguyên, ZIP giữ tên thư mục con và tên Unicode.
- Ghép đôi hiện mã bốn số nổi bật, giữ bộ chọn tệp khóa tới khi máy tính duyệt. Cùng một lần duyệt gửi được nhiều lượt.
- Desktop tách nhóm **Nhận tệp** và **Gửi tệp**. Tắt nhận không khóa chia sẻ tệp đi.
- Trạng thái truyền kết thúc bằng **Máy tính đang kiểm tra và lưu tệp…**, sau đó mới hiện **Đã lưu tất cả tệp trên máy tính**. Lỗi mạng và hết dung lượng có bước khôi phục bằng câu chữ sản phẩm.
- Kiểm tra tự động cuối cùng bao phủ chiều rộng 320 CSS px, 50 tệp, mất mạng giữa các phần, mất phản hồi api/join, lỗi 507, hai lượt sau một lần duyệt và ZIP. Chưa coi các kiểm tra này là thay thế cho thiết bị thật.
- Đo cục bộ 512 MiB trên Windows có dao động theo tải nền. Vì vậy mã giữ pipeline đọc/ghi tuần tự ổn định, có bộ đếm riêng cho thời gian đọc nguồn, SHA-256 và ghi đồng bộ. Không công bố một mức tăng tốc cố định từ các lần chạy khác máy hoặc khác tải nền.
