# Bàn giao PhoneDrop 1.0.7 cho agent

Giải nén ZIP vào thư mục riêng. Mở repo gốc trên máy nhà rồi đưa agent đường dẫn đến file này. ZIP chứa snapshot mã nguồn QRDrop và PhoneDrop, gồm workflow, lockfile và tài liệu. Đây là nguồn đối chiếu khi ghép vào repo gốc.

## Ghép thay đổi

1. Đọc `AGENT.md` và `MEMORY.md` ở repo đích trước, rồi đối chiếu với bản trong ZIP. Kiểm tra Git status, remote, nhánh và các release/tag PhoneDrop đã công bố. Giữ các thay đổi đang có ở repo đích.
2. So sánh toàn bộ `phonedrop/` theo từng file. Ghép các thay đổi cần thiết trong `app.py`, `desktop.py`, `viewmodel.py`, test mobile, công cụ tạo preview, README và changelog. Đối chiếu workflow `.github/workflows/phonedrop.yml` và chỉ ghép phần cần cho bản phát hành. Ghép quy tắc bảo toàn chất lượng ảnh từ `AGENT.md`. Các thư mục `src/`, `src-tauri/` và `mobile/` thuộc QRDrop, là dự án riêng.
3. Kiểm tra các hành vi cần giữ. Nút Bật nhận file trên desktop thấy ngay khi mở ở kích thước thường và 640×500, QR ẩn khi tắt nhận. Trên điện thoại nút Gửi ở trên danh sách, xem trước tối đa 30 dòng nhưng gửi đủ file sau khi bấm Gửi. Duyệt trên desktop, gửi tuần tự và chỉ dùng LAN. Giữ nguyên từng byte của file do bộ chọn trên điện thoại giao, gồm độ phân giải, định dạng và metadata.
4. Từ `phonedrop/`, chạy `python -m pytest -q`, `python tools/check_mobile.py` và `node --test tests/mobile-ui.test.cjs`. Chạy thêm `python app.py --self-test smoke-result.json` trong môi trường có Tk. Bản cục bộ 1.0.7 đã qua 13 test mobile và tự kiểm tra EXE Windows. Hiệu năng trên điện thoại thật và gói Linux của PhoneDrop còn cần kiểm chứng.

## Build và phát hành

- **Windows:** workflow PhoneDrop hiện build EXE bằng PyInstaller và tự kiểm tra chính EXE.
- **Linux:** workflow PhoneDrop hiện chạy test Linux. Muốn phát hành bản Linux, thêm job đóng gói trên Linux có Tk và chạy smoke test GUI dưới Xvfb hoặc trên desktop Linux. Tạo artifact và checksum riêng, ghi rõ kiến trúc và hệ điều hành đã kiểm thử. Workflow Linux của QRDrop/Tauri tạo gói cho QRDrop.
- Chọn phiên bản mới hơn bản đã công bố, đồng bộ `phonedrop/version.py` với changelog và tag `phonedrop-v<version>`. Xem chính sách phát hành ở repo đích. Chỉ công bố các artifact đã build và kiểm chứng thành công. Nếu cần phát hành cả Windows và Linux, kiểm chứng cả hai gói trước khi đặt release thành Latest.

Prompt để gọi agent: “Đọc file IMPORT_PHONEDROP.md trong thư mục ZIP đã giải nén. So sánh và ghép các cập nhật PhoneDrop vào repo gốc đang mở. Kiểm thử và chuẩn bị build Windows EXE và Linux theo hướng dẫn.”
