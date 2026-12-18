# QRDrop — yêu cầu và điểm bàn giao

Người dùng yêu cầu tạm dừng. Đọc AGENT.md và MEMORY.md khi được gọi lại. Nhánh triển khai là `rewrite/rust-native-v2`. Giữ tên QRDrop, giữ nguyên main và các bản phát hành cũ.

## Phạm vi đã chốt

- Desktop Rust Native (Slint hoặc GUI Rust phù hợp, hiện dùng eframe/egui). Mobile web Rust WASM, quét QR bằng điện thoại và dùng trình duyệt. QRDrop không phụ thuộc React, TypeScript, Tauri, Python hoặc Node.js. Hỗ trợ Windows, macOS Apple Silicon và Linux. Giữ tính năng và trải nghiệm V1 trong phạm vi LAN mà người dùng chốt cho ứng dụng.
- Giao diện gọn theo phong cách macOS và giữ cách dùng của QRDrop cũ. Màn hình chính cho thấy bật/tắt nhận, mã QR khi bật, làm mới QR, chọn tệp hoặc thư mục để gửi, kéo thả và chọn nơi nhận cho phiên hiện tại. Thư mục mặc định nằm trong Cài đặt và được nhớ giữa các lần mở ứng dụng.
- Hỗ trợ điện thoại → máy tính, máy tính → điện thoại và máy tính → máy tính. Gửi nhiều tệp và thư mục, tìm thiết bị trong LAN, QR kết nối, tốc độ MB/s, thời gian còn lại, lịch sử, tạm dừng, tiếp tục và hủy.
- Ưu tiên thư viện phù hợp qua Cargo. Người dùng yêu cầu tham khảo LocalSend Core/Protocol, Fileloft, Tus-RS, tus-js-client, rusty-cat, ripget, Slint, Leptos, Tokio, Axum, Reqwest, Rustls, mdns-sd và RustCrypto theo danh sách người dùng cung cấp. Các ứng viên được chọn theo nhu cầu; xem tài liệu phiên để biết phần đã kiểm chứng. Ưu tiên Fileloft hoặc Tus-RS cho resume và kiểm tra concatenation, checksum, xác thực, truyền song song. Nếu fork hoặc lấy module, giữ giấy phép, ghi nguồn và cách cập nhật upstream.
- Cargo Workspace với các ranh giới core, desktop, web, server, transfer, network, security và storage theo nhu cầu thực tế. Tránh abstraction dư. Tài liệu phải mô tả kiến trúc, dependency và quy trình cập nhật upstream. Khóa phiên bản bằng Cargo.lock.
- Transfer engine truyền nhiều tệp và nhiều chunk của cùng một tệp song song, nhận chunk ngoài thứ tự, retry phần lỗi, giữ tiến độ qua gián đoạn, không gửi lại phần đã xác minh, và tải Range song song trên native khi được hỗ trợ. Dùng adaptive concurrency, streaming I/O, connection pooling, keep-alive và backpressure. Chỉ dùng buffer pool nếu đo được lợi ích. Kiểm tra SHA-256, giới hạn RAM, giảm đọc/ghi đĩa. Giữ nguyên byte do bộ chọn tệp cung cấp. Với bản gốc từ thư viện ảnh, kiểm tra hành vi thực tế trên điện thoại. Trình duyệt thiếu tải song song/ghi offset dùng streaming download.
- LAN được phép, không cloud relay, telemetry, public tunnel, UPnP hoặc mở cổng Internet. Máy nhận chỉ mở chức năng khi người dùng bật; tắt nhận hoặc thoát phải đóng dịch vụ liên quan. Cần duyệt trước khi nhận, token có hạn và được thu hồi, chống replay/traversal/symlink/ghi đè/DoS. Chỉ xuất tệp hoàn chỉnh sau xác minh. Nếu dùng HTTPS, giải quyết xác thực chứng chỉ thật trên mobile; không tắt kiểm tra TLS. HTTP LAN hiện tại không mã hóa.
- GitHub Actions build/test đa nền tảng, bộ cài Windows/macOS/Linux, kiểm tra dependency, giấy phép, advisory và đường cập nhật khi có phiên bản mới. Không phát hành hoặc chỉnh bản cũ để thay cho nghiệm thu ứng dụng.

## Phép đo và nghiệm thu

- Đo QRDrop với tệp 10 MiB, 100 MiB, 1 GiB, 5 GiB, nhóm 100 và 1.000 tệp nhỏ, và nhiều tệp lớn đồng thời. Bảng so sánh với V1 thuộc các lần đo trước. Thử ngắt kết nối, request trùng, chunk hỏng, nguồn thay đổi, đầy đĩa và hủy khi đang có nhiều tác vụ.
- Quét 1, 2, 4, 8, 16 tác vụ và chunk 2, 4, 8, 16, 32 MiB. Chọn cấu hình theo số đo mạng và thiết bị, không giả định thêm luồng sẽ nhanh hơn. Ghi MB/s, thời gian, RAM, CPU, disk I/O và khởi động. Chỉ công bố cải thiện có số đo phù hợp.
- Yêu cầu bàn giao là ứng dụng dùng được, có build/test/benchmark và bộ cài, cùng báo cáo rõ các mục chưa xác minh thiết bị thật. Tham chiếu [phiên triển khai, model, thư viện và số đo](QRDROP_SESSIONS.md) và [ca nghiệm thu thiết bị](QRDROP_DEVICE_TESTING.md).

## Quy tắc câu chữ và phiên làm việc

Áp dụng skill do người dùng cung cấp `user-facing-copy` cho UI và README. Dùng brief để hiểu chức năng, giữ ngôn ngữ và thuật ngữ hiện có, viết nhãn hành động ngắn, lỗi trung tính có cách khắc phục, giữ nguyên câu đã được duyệt, không đưa dữ liệu minh họa thành mặc định. Rà bố cục/locale và báo cáo vị trí cùng nội dung câu chữ đã đổi. Lưu phân công phiên theo model trong tài liệu phiên.

## Điểm dừng lịch sử trước ngày 2026-12-06

Mã ứng dụng ở commit `d2e6b508e06f40eb3244a97b5fb3c65bdfdb9b21` trước khi lưu tài liệu bàn giao. CI 47513795060 đã có ba bộ cài thử. CI 47514506006 dùng phiên bản bộ cài từ Cargo và cần kiểm tra lại. CI 47513627180 đã đo 5 GiB V2 mất 86,20 giây, gồm 49,98 giây upload và 36,22 giây xác minh/lưu. Cần ưu tiên I/O tệp lớn, kiểm tra lại so sánh V1/V2 và xác minh thiết bị thật. Chưa phát hành V2 ổn định.

Nguồn tham khảo do người dùng cung cấp gồm [LocalSend Core](https://github.com/localsend/localsend/tree/main/packages/core), [LocalSend Protocol](https://github.com/localsend/protocol), [Fileloft](https://github.com/sound-systems/fileloft), [Tus-RS](https://github.com/sagikazarmark/tus-rs), [Tus Client](https://github.com/tus/tus-js-client), [Rusty Cat](https://github.com/0barman/rusty-cat), [Ripget](https://docs.rs/ripget/), [Slint](https://github.com/slint-ui/slint), [Leptos](https://github.com/leptos-rs/leptos), [Tokio](https://github.com/tokio-rs/tokio), [Axum](https://github.com/tokio-rs/axum), [Reqwest](https://github.com/seanmonstar/reqwest), [Rustls](https://github.com/rustls/rustls), [mDNS](https://github.com/keepsimple1/mdns-sd) và [RustCrypto](https://github.com/RustCrypto/hashes).

## Tiếp tục ngày 2026-12-06

CI 47514506006 đã thành công. Tài liệu phiên có liên kết ba bộ cài thử và bảng phân tách thời gian tải lên, xác minh và lưu. Bộ nhận LAN đọc các chunk hoàn chỉnh bằng khối tối đa 512 KiB qua đường nội bộ, dựa trên trạng thái do Tus lưu. Đường đọc này dựa vào định dạng khóa của phiên bản Tus-RS đã ghim; kiểm tra lại khi cập nhật upstream. Build 47610037388 và benchmark 47610037373 đã qua. Bộ cài thử mới và số liệu nằm trong tài liệu phiên. Cần nghiệm thu mạng LAN trên iOS/Android và máy tính thật. Chưa phát hành V2 ổn định.
