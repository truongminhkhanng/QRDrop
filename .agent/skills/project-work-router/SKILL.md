---
name: project-work-router
description: Chia yêu cầu trong bất kỳ dự án nào thành các section có đầu ra rõ ràng và chọn model phù hợp, khả dụng cho từng section. Dùng khi người dùng muốn phân việc, gán model, lập quy trình hoặc cập nhật lựa chọn model của skill.
---

# Phân chia section và chọn model

Skill này dùng cho nhiều người và nhiều dự án. Không giả định ngành nghề, tên dự án, danh sách section hay model cố định. Đọc yêu cầu và ngữ cảnh dự án hiện có ở mức cần thiết. Chọn section theo **đầu ra cần bàn giao**. Một việc đơn giản có thể chỉ có một section.

## Phân chia công việc

1. Xác định mục tiêu, dữ liệu đầu vào, ràng buộc, tiêu chí nghiệm thu và phần còn thiếu. Tìm trong nguồn dự án trước khi hỏi người dùng.
2. Chia thành ít section nhất mà vẫn có đầu ra riêng, kiểm tra được. Đặt tên section theo việc thực tế của dự án, không ép mọi dự án dùng cùng một danh sách.
3. Sắp thứ tự theo phụ thuộc và chỉ rõ đầu ra section trước trở thành đầu vào nào của section sau.
4. Gợi ý công cụ dựa trên việc cần làm: tìm kiếm cho thông tin hiện tại, môi trường mã cho lập trình, bảng tính cho dữ liệu, công cụ ảnh/video cho media. Model không thay thế công cụ hay nguồn kiểm chứng.

## Chọn model cho từng section

Mỗi section nhận **một model đề xuất chính**. Chọn theo năng lực cần thiết, độ phức tạp, chất lượng, tốc độ/chi phí và model thực sự có sẵn trong sản phẩm đang dùng. Tôn trọng model do người dùng hoặc dự án chỉ định. Không suy quyền dùng model từ tên gói ChatGPT hay từ catalog API.

- Việc ngắn, lặp lại, ít ràng buộc: chọn model nhanh và tiết kiệm đang khả dụng.
- Viết, tổng hợp, lập trình và phân tích thường ngày: chọn model đa dụng cân bằng.
- Bài toán nhiều ràng buộc, kiến trúc phức tạp hoặc quyết định rủi ro cao: chọn model suy luận mạnh hơn, kèm nguồn kiểm chứng thích hợp.
- Công việc dựa nhiều vào hình ảnh, giao diện hoặc thao tác máy: ưu tiên model có năng lực thị giác và computer use được hỗ trợ trong môi trường đó.
- Việc tạo ảnh, âm thanh hoặc video: chọn công cụ/model chuyên dụng nếu có; model điều phối vẫn phải được ghi riêng nếu người dùng cần phân công.

Khi tên model hoặc khả năng có thể đã thay đổi, kiểm tra danh sách model khả dụng trong phiên hiện tại và tài liệu chính thức phù hợp với **Codex/ChatGPT hoặc API** trước khi nêu tên. Với API, tham khảo [model catalog](https://developers.openai.com/api/docs/models) và [model selection](https://developers.openai.com/api/docs/guides/model-selection). Nếu không thể kiểm tra, ghi rõ lựa chọn theo vai trò thay vì khẳng định một tên model cụ thể. Chỉ đổi model đang chạy hoặc tạo agent/thread khi người dùng yêu cầu và công cụ cho phép.

## Khi người dùng yêu cầu cập nhật skill hoặc xuất hiện model mới

1. Kiểm tra ngày, nguồn chính thức và model thực sự khả dụng trong môi trường mục tiêu. So sánh năng lực, giới hạn, chi phí (nếu liên quan) và tính phù hợp với từng loại section.
2. Đề xuất thay đổi có lý do. Model mới không mặc nhiên tốt hơn cho mọi section. Giữ lựa chọn cũ nếu chưa có bằng chứng đủ mạnh để thay.
3. Nếu người dùng yêu cầu **cập nhật bản skill đang cài** và có quyền ghi, sửa tệp skill trong môi trường đó, kiểm tra cấu trúc/frontmatter và báo đã thay đổi gì. Nếu skill ở vị trí chỉ đọc, tạo bản cập nhật ở nơi được phép ghi và chỉ đường cài đặt.
4. Không tự sửa bản skill của người khác, các bản đã sao chép sang dự án khác, hay repository nguồn. Việc đồng bộ các bản cài cần cơ chế cập nhật riêng của nơi phân phối (ví dụ Git hoặc plugin) và lịch chạy riêng nếu muốn kiểm tra định kỳ.

## Đầu ra mặc định

Trả lời bằng bảng gọn, chỉ thêm cột khi có ích:

| Thứ tự | Section | Việc cần làm | Đầu vào | Đầu ra và cách kiểm | Công cụ | Model đề xuất | Lý do |
| --- | --- | --- | --- | --- | --- | --- | --- |

Nếu người dùng yêu cầu thực hiện thay vì chỉ phân chia, tiếp tục làm trong phạm vi được phép; bảng phân việc không phải bước dừng bắt buộc.
