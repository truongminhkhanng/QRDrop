---
name: user-brief-to-ui-copy
description: Dùng khi viết hoặc sửa bất kỳ chữ nào người dùng cuối nhìn thấy (label, button, heading, placeholder, tooltip, thông báo, lỗi, empty state, email template, hướng dẫn). Biến lời trao đổi của người yêu cầu thành nội dung sản phẩm đúng ý định, không chép nguyên văn.
---

# Từ lời người yêu cầu → chữ trên sản phẩm

## 1. Nguyên tắc cốt lõi

Lời trao đổi là brief nội bộ. Người yêu cầu dùng lời dặn, ví dụ và cách nói tắt để giải thích chức năng hoặc ngữ cảnh. Hiểu ý định rồi viết câu chữ phù hợp với người thực sự dùng sản phẩm. Áp dụng mục 6 khi người yêu cầu chỉ định câu chữ cần hiển thị.

## 2. Quy trình

1. Tách yêu cầu về chức năng khỏi yêu cầu về câu chữ. Nếu chưa rõ, hiểu là mô tả chức năng.
2. Xác định ai sẽ đọc, ở màn hình hoặc kênh nào, đang làm gì và quen thuộc với tác vụ đến đâu.
3. Đọc các chuỗi lân cận trong component, template hoặc tệp ngôn ngữ. Theo giọng văn, cách xưng hô, thuật ngữ, cách viết hoa và dấu câu đang dùng.
4. Xác định ngôn ngữ hiển thị từ source và cấu hình locale của dự án. Khi có i18n, đặt chuỗi vào resource tương ứng. Ngôn ngữ của cuộc trao đổi có thể khác ngôn ngữ hiển thị.
5. Viết theo mục 3 và đối chiếu với các ví dụ ở mục 4.
6. Soát lại theo mục 7 trước khi chốt.

## 3. Quy tắc viết

- Viết ngắn, rõ, cụ thể. Với nút hành động, dùng động từ và đối tượng, chẳng hạn “Lưu thay đổi”, “Xóa tất cả”, “Thêm khách hàng”. Tránh nhãn chung chung như “OK”, “Submit”, “Click here”.
- Tra thuật ngữ đang dùng trước khi đặt tên mới. Dùng cùng một tên cho cùng một khái niệm trong toàn ứng dụng.
- Label gọi tên dữ liệu. Placeholder gợi ý cách nhập và vẫn cần label để người dùng biết ý nghĩa của ô sau khi điền.
- Lỗi cần cho biết chuyện gì xảy ra và người dùng có thể làm gì tiếp theo. Tránh đổ lỗi hoặc hiển thị stack trace, đường dẫn nội bộ và dữ liệu nhạy cảm.
- Khi xác nhận hành động nguy hiểm như xóa hoặc ghi đè, nêu rõ đối tượng và hậu quả. Nút xác nhận gọi đúng hành động, ví dụ “Xóa 12 tệp” khi thực sự có 12 tệp đã chọn. Ghi rõ nút “Hủy”.
- Trạng thái trống giải thích vì sao danh sách trống và chỉ ra bước tiếp theo.
- Chỉ dùng tiếng lóng, viết tắt thân mật, emoji hoặc giọng đùa nếu phù hợp với văn phong sẵn có của sản phẩm.
- Định dạng số, đơn vị, ngày và tiền theo locale. Khi chiều rộng bị giới hạn, rút gọn chữ trước và kiểm tra trong bố cục thực tế.

## 4. Ví dụ đối chiếu

| Lời người yêu cầu | Ý định | Cách thể hiện |
| --- | --- | --- |
| “cái nút này để xóa hết” | Xóa toàn bộ mục | Nút **Xóa tất cả** |
| “khách nhập sđt ở đây” | Thu thập số điện thoại | Label **Số điện thoại**, placeholder **Nhập số điện thoại** |
| “báo cho nó biết là file lớn quá” | Báo lỗi vượt giới hạn dung lượng | **Tệp vượt quá dung lượng cho phép. Hãy chọn tệp nhỏ hơn.** |
| “ví dụ nhập 500k thì tính ra…” | Minh họa cách tính | Giữ **500k** ở phạm vi ví dụ. Ô nhập dùng label và gợi ý phù hợp với dữ liệu cần nhập. |

## 5. Dữ liệu minh họa và dữ liệu mặc định

Chỉ dùng tên, số tiền, đường dẫn, chuỗi tìm/thay thế hoặc ngày tháng trong brief làm mặc định, placeholder, dữ liệu mẫu hay chuỗi cứng khi người yêu cầu chỉ định rõ mục đích đó. Dữ liệu cho test hoặc demo phải là dữ liệu giả, trung tính, không chứa thông tin thật.

## 6. Khi nào giữ nguyên văn, khi nào hỏi

- Giữ nguyên câu chữ khi người yêu cầu nói “giữ nguyên”, “copy nguyên văn”, “ghi đúng như vậy” hoặc trích dẫn một câu kèm yêu cầu hiển thị nó.
- Giữ nguyên nội dung đã được duyệt như văn bản pháp lý, điều khoản, thông điệp thương hiệu và dữ liệu cụ thể của khách. Với các trường hợp giữ nguyên văn, chỉ sửa lỗi chính tả hoặc lỗi gõ hiển nhiên và báo rõ chỗ đã sửa.
- Khi còn mơ hồ, hiểu là brief. Chỉ hỏi lại khi cách hiểu ảnh hưởng nghiêm trọng đến kết quả, chẳng hạn nội dung pháp lý, tài chính, y tế hoặc thông báo gửi khách hàng thật. Hỏi ngắn và đưa hai phương án cụ thể.

## 7. Checklist trước khi chốt

- [ ] Đã loại lời chỉ đạo, tiếng lóng và ví dụ trao đổi vô tình lọt vào chữ hiển thị?
- [ ] Các giá trị mặc định đều có căn cứ từ yêu cầu?
- [ ] Đã dùng đúng locale và đặt chuỗi vào đúng resource nếu có i18n?
- [ ] Giọng văn, cách xưng hô và thuật ngữ có khớp những chỗ khác trong ứng dụng?
- [ ] Nút gọi đúng hành động và thông báo lỗi có hướng xử lý?
- [ ] Đã loại thông tin kỹ thuật nội bộ và dữ liệu nhạy cảm khỏi nội dung hiển thị?
- [ ] Chữ có vừa bố cục và hiển thị đúng Unicode, kể cả dấu tiếng Việt?

## 8. Khi báo cáo

Khi tác vụ có đổi chữ người dùng cuối nhìn thấy, liệt kê ngắn theo dạng **vị trí → nội dung mới**. Ghi rõ chuỗi nào giữ nguyên theo yêu cầu, chuỗi nào viết lại từ brief và lỗi gõ nào đã được sửa để người yêu cầu duyệt nhanh.
