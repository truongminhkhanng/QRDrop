# Các phiên triển khai QRDrop

Các bảng so sánh với V1 dưới đây ghi lại kết quả tại thời điểm đo. Từ 2026-12-18, workflow benchmark chỉ chạy QRDrop.

| Phiên | Bàn giao và cách kiểm | Model đề xuất |
|---|---|---|
| 1. Transfer engine và lưu trữ | Cargo workspace, tích hợp tus, truyền song song có giới hạn, resume, SHA-256 và lưu an toàn. Test ngắt mạng, retry trùng, dữ liệu lỗi, file nguồn thay đổi, hết dung lượng và hủy đồng thời. | GPT-6.2 Astra |
| 2. Server LAN và ghép nối | Axum, discovery mDNS, QR, manifest được duyệt, token có hạn, shutdown thu hồi phiên. Kiểm tra qua socket thật và xác minh ranh giới HTTP/TLS trên trình duyệt. Dùng engine phiên 1. | GPT-6.2 Astra |
| 3. Desktop Rust Native và mobile WASM | Slint sau khi xác nhận giấy phép phù hợp. Rust WASM với Web APIs và tải xuống streaming. Kiểm thao tác gửi hai chiều, thư mục, kéo thả, lịch sử, tốc độ và ETA trên thiết bị thật. Dùng API phiên 2. | GPT-6.1 Terra |
| 4. Benchmark và phát hành | So V1/V2 trên cùng máy, mạng và tập file. Đo throughput, thời gian, RAM, CPU, I/O, startup và quét ma trận concurrency/chunk size. GitHub Actions build installer Windows, macOS arm64, Linux. Xác minh lockfile, giấy phép, lỗ hổng và đường nâng cấp. Dùng ứng dụng tích hợp phiên 3. | GPT-6.2 Sol |

Model trên là đề xuất theo năng lực có trong danh sách của phiên hiện tại. Việc chia phiên không đặt điều kiện phê duyệt giữa các bước.

## Lựa chọn thư viện cần xác minh

- [Fileloft](https://github.com/sound-systems/fileloft) là lựa chọn thử nghiệm đầu tiên. Upstream công bố Axum adapter, checksum, concatenation và termination. Concatenation cho phép truyền song song các upload con theo đặc tả tus. Axum phải kiểm quyền trên từng upload con và giới hạn chúng trong đúng manifest trước khi cấp quyền ghép. Cần đo lượng I/O khi ghép trên filesystem và xác minh checksum SHA-256 qua API thực tế.
- [Tus-RS](https://github.com/sagikazarmark/tus-rs) là lựa chọn thứ hai, có hooks, filesystem backend và hỗ trợ checksum/concatenation theo upstream. Cần kiểm tra phiên bản Cargo có thể khóa, cách kiểm quyền mọi thao tác và khả năng thu hồi transfer đang chạy.
- Dùng Cargo dependencies và ghi nguồn trong tài liệu dependency sau khi chốt. Nếu cần fork, giữ nguyên thông báo giấy phép và ghi commit upstream, lý do fork, bài test tích hợp và quy trình đồng bộ.
- Dùng mã QR cho luồng điện thoại và chỉ bind vào interface LAN đã chọn. HTTP trình duyệt cần ghi rõ giới hạn bảo mật. Nếu bật HTTPS, chứng chỉ phải được kiểm tra thành công trên trình duyệt điện thoại. File được truyền nguyên byte theo file picker của hệ điều hành.

## Kết quả kiểm tra Fileloft 0.3.0

Bài kiểm tra chạy Axum router trong tiến trình với filesystem tạm, dùng grant giả lập. Fixture không mở listener. SHA-256 của PATCH được đối chiếu trước khi chấp nhận offset mới. HEAD phục vụ resume trả HTTP 204 và offset đã xác nhận. Grant giả lập chỉ xác minh vị trí middleware trước adapter.

Upstream giữ toàn bộ body của PATCH có checksum trong RAM rồi mới ghi. Khi tích hợp, wrapper phải giới hạn dữ liệu đọc thực tế theo kích thước chunk của manifest, giới hạn số request đang chạy, và có timeout. Giới hạn tổng kích thước upload của Fileloft không thay thế được giới hạn body. Filesystem backend sao chép các phần khi ghép, nên phải đo I/O và dung lượng tạm trước khi chọn làm backend mặc định.

Fileloft 0.3.0 không đạt bài kiểm tra resume sau lỗi checksum. CI nhận HTTP 460 cho PATCH sai SHA-256, sau đó HEAD báo offset 2 thay vì giữ offset 1. Mã nguồn upstream [0.3.1](https://github.com/sound-systems/fileloft/commit/980a906a2648692a67064659896b25e8fe6894b8) chuyển checksum lên trước thao tác ghi. Fixture giữ bài test lỗi để kiểm lại trên gói phát hành.

Revision Fileloft 0.3.1 nói trên chưa có gói tương ứng trên crates.io tại thời điểm CI chạy. CI khóa trực tiếp commit upstream qua Cargo và xác nhận bài checksum đã qua. Bài ghép vẫn thất bại: HTTP POST báo tạo thành công nhưng GET trả về zero byte thay vì `abcd`. Fileloft chưa được chọn cho app. Bài tái hiện đó được giữ ở trạng thái ignore với lý do cụ thể, có thể chạy riêng bằng `cargo test --locked --manifest-path checks/fileloft/Cargo.toml -- --ignored`.

Bộ kiểm tra Tus-RS dùng filesystem backend cùng bộ tình huống và thêm giới hạn request PATCH. Grant cố định chỉ tồn tại trong test. Các fixture chạy router trong tiến trình, không đo mạng thật hay hiệu năng ổ đĩa.

Tus-RS đã qua cả ba bài kiểm tra trên CI 47505542692. Chọn Tus-RS làm backend ứng viên cho tích hợp V2. Revision thử nghiệm được khóa trong Cargo.toml và Cargo.lock. Khi cập nhật, kiểm tra thay đổi của Axum adapter, filesystem, checksum và concatenation, cập nhật revision cùng lockfile rồi chạy lại fixture trên CI. Tus-RS dùng giấy phép MIT hoặc Apache-2.0.

## Số đo TCP loopback

Một lượt trên cùng runner Ubuntu, fixture tổng hợp và các API nhận thật. Thời gian tính từ yêu cầu gửi đến khi file đã được xác minh và lưu. V1 là mã bộ nhận hiện tại ở nhánh V1 (1.1.0 đang phát triển), dùng chunk 8 MiB và gửi tuần tự. V2 dùng chunk 2 MiB, tối đa 4 yêu cầu đồng thời. Bài đo V1 kiểm tra trạng thái hoàn tất với khoảng chờ 20 ms, có thể ảnh hưởng đáng kể tới phép đo nhiều tệp nhỏ.

| Dữ liệu | V1 | V2 |
|---|---:|---:|
| 1 tệp, 10 MiB | 0,107 giây · 93,19 MiB/s | 0,212 giây · 47,23 MiB/s |
| 100 tệp, 4 KiB mỗi tệp | 2,564 giây | 0,275 giây |

Số đo này không dự báo tốc độ trên điện thoại hoặc mạng Wi-Fi. Chưa dùng hai mẫu đơn để chọn cấu hình mặc định. [Log và số đo CI](https://github.com/truongminhkhanng/QRDrop/actions/runs/47511139491)

Lượt đầy đủ kế tiếp đã đo xong đến 1 GiB. Harness V1 dừng ở ca 5 GiB vì bộ test hết thời gian chờ xác minh. Đã tăng thời gian chờ riêng cho benchmark và cho các ca còn lại tiếp tục nếu một ca lỗi. [Lượt đo bị dừng](https://github.com/truongminhkhanng/QRDrop/actions/runs/47511783921)

### Ma trận TCP loopback đầy đủ

CI 47512157879 đã hoàn tất 39 phép đo, gồm bảy tập dữ liệu chạy qua mỗi bộ nhận và 25 cấu hình V2 trên tệp 512 MiB. Đây là một lượt chạy trên Ubuntu CI, không phải trung vị nhiều lượt hay số đo Wi-Fi.

| Dữ liệu | V1 (giây) | V2 (giây) |
|---|---:|---:|
| 10 MiB | 0,109 | 0,205 |
| 100 MiB | 0,767 | 1,814 |
| 1 GiB | 7,862 | 20,082 |
| 5 GiB | 31,866 | 84,144 |
| 100 tệp 4 KiB | 2,746 | 0,378 |
| 1.000 tệp 4 KiB | 31,029 | 4,556 |
| 4 tệp 100 MiB | 3,009 | 9,541 |

Trên tệp 512 MiB, cấu hình V2 2 MiB / 4 luồng đạt 56,7 MiB/s. Các cấu hình 4 MiB / 2 luồng và 8 MiB / 4 luồng lần lượt đạt 60,4 và 60,2 MiB/s. Mức cao nhất lần chạy này là 65,0 MiB/s với 8 MiB / 16 luồng. V2 còn chậm hơn V1 ở ca tệp lớn. Khoảng chờ polling của V1 cũng ảnh hưởng đến các ca nhiều tệp nhỏ. Chưa chốt cấu hình mặc định mới từ một lượt duy nhất. [CI và báo cáo đầy đủ](https://github.com/truongminhkhanng/QRDrop/actions/runs/47512157879)

### Lượt đo với bộ đệm ghi 512 KiB

Lượt CI 47513214720 hoàn thành cả 39 phép đo. V1 và V2 chạy cùng lượt trên runner Ubuntu này. Thời gian của V1 cũng giảm so với lượt CI trước, nên số liệu giữa hai lượt chưa xác định được mức cải thiện riêng của bộ đệm.

| Dữ liệu | V1 (giây) | V2 (giây) |
|---|---:|---:|
| 10 MiB | 0,043 | 0,102 |
| 100 MiB | 0,310 | 0,849 |
| 1 GiB | 5,974 | 13,861 |
| 5 GiB | 29,489 | 61,111 |
| 100 tệp 4 KiB | 2,181 | 0,166 |
| 1.000 tệp 4 KiB | 24,466 | 1,625 |
| 4 tệp 100 MiB | 1,167 | 4,445 |

Với tệp 512 MiB, cấu hình 2 MiB / 4 luồng đạt 74,4 MiB/s. Cấu hình 4 MiB / 2 luồng đạt 85,7 MiB/s. Hai cấu hình 4 MiB / 16 luồng và 8 MiB / 4 luồng đều đạt khoảng 90,9 MiB/s. Báo cáo còn có tài nguyên tiến trình do GNU time ghi lại. Dùng lượt đo theo từng giai đoạn để xác định phần tốn thời gian khi tải lên, xác minh và lưu. [Báo cáo CI](https://github.com/truongminhkhanng/QRDrop/actions/runs/47513214720/artifacts/15929713073)

## Khởi động và bộ cài thử

CI 47513795060 tạo bộ cài Windows x64, macOS Apple Silicon và Ubuntu x64, kèm tệp SHA-256. Trên Ubuntu, CI cài `.deb` bằng `apt` và mở ứng dụng trong Xvfb. Cửa sổ xuất hiện sau 1.157 ms với khoảng lấy mẫu 50 ms. Tại thời điểm đó, tiến trình QRDrop dùng 120.912 KiB RSS, đỉnh 122.560 KiB RSS và 0,12 giây CPU. Đây là một lần đo V2 trên CI. Cần đo V1 trên cùng môi trường để đối chiếu. [Số đo và ảnh cửa sổ](https://github.com/truongminhkhanng/QRDrop/actions/runs/47513795060/artifacts/15929438673)

Tải bộ cài thử từ CI rồi chạy các ca trong [hướng dẫn kiểm thử thiết bị thật](QRDROP_DEVICE_TESTING.md). [Windows](https://github.com/truongminhkhanng/QRDrop/actions/runs/47513795060/artifacts/15930417495) · [macOS](https://github.com/truongminhkhanng/QRDrop/actions/runs/47513795060/artifacts/15930277616) · [Ubuntu](https://github.com/truongminhkhanng/QRDrop/actions/runs/47513795060/artifacts/15930456359)

### Mốc đo theo giai đoạn

CI 47513627180 hoàn thành 39 ca. Bảng dưới đây là số đo V2 trên runner Ubuntu qua TCP loopback, với chunk 2 MiB và tối đa 4 tác vụ. Tổng thời gian còn gồm bước tạo yêu cầu và duyệt.

| Tệp | Tải lên | Xác minh và lưu | Tổng |
|---|---:|---:|---:|
| 1 GiB | 7,824 giây | 10,695 giây | 18,519 giây |
| 5 GiB | 49,981 giây | 36,218 giây | 86,200 giây |

[Số liệu đầy đủ](https://github.com/truongminhkhanng/QRDrop/actions/runs/47513627180/artifacts/15930127150)

### Bộ cài thử có phiên bản từ Cargo

CI 47514506006 hoàn thành kiểm tra bộ nhận, Chromium và đóng gói trên cả ba nền tảng. Các bộ cài sau được tạo từ commit `d2e6b508e06f`. Dùng [hướng dẫn nghiệm thu thiết bị thật](QRDROP_DEVICE_TESTING.md) khi thử trên mạng LAN.

- [Windows x64](https://github.com/truongminhkhanng/QRDrop/actions/runs/47514506006/artifacts/15930224466)
- [macOS Apple Silicon](https://github.com/truongminhkhanng/QRDrop/actions/runs/47514506006/artifacts/15930243935)
- [Ubuntu x64](https://github.com/truongminhkhanng/QRDrop/actions/runs/47514506006/artifacts/15930088153)

### Đọc chunk theo khối 512 KiB

CI 47610037373 chạy đủ 39 ca trên commit `c4275625aa73`. Bảng dưới đây dùng cùng runner TCP loopback. V2 truyền bằng chunk 2 MiB, tối đa 4 tác vụ. Cột xác minh và lưu là một phần của tổng thời gian V2.

| Dữ liệu | V1 tổng (giây) | V2 tổng (giây) | V2 xác minh và lưu (giây) |
|---|---:|---:|---:|
| 10 MiB | 0,044 | 0,048 | 0,016 |
| 100 MiB | 0,310 | 0,373 | 0,136 |
| 1 GiB | 5,498 | 9,029 | 5,027 |
| 5 GiB | 29,875 | 49,693 | 24,458 |
| 100 tệp 4 KiB | 2,191 | 0,145 | 0,045 |
| 1.000 tệp 4 KiB | 24,286 | 1,380 | 0,607 |
| 4 tệp 100 MiB | 1,158 | 3,615 | 1,879 |

V2 mất 25,234 giây tải lên ở ca 5 GiB. Lượt đo theo giai đoạn trước đó dùng runner khác, nên số liệu chưa xác định được mức cải thiện riêng của thay đổi này. Khoảng chờ polling của V1 vẫn ảnh hưởng tới các ca nhiều tệp nhỏ. Chưa đổi cấu hình chunk mặc định. [Báo cáo 39 ca và tài nguyên tiến trình](https://github.com/truongminhkhanng/QRDrop/actions/runs/47610037373/artifacts/15971505539)

CI 47610037388 đã qua cả mười job, gồm kiểm thử bộ nhận, trình duyệt và đóng gói. Ba bộ cài thử dưới đây chứa thay đổi ở commit `c4275625aa73`. [Kết quả CI](https://github.com/truongminhkhanng/QRDrop/actions/runs/47610037388)

- [Windows x64](https://github.com/truongminhkhanng/QRDrop/actions/runs/47610037388/artifacts/15971017319)
- [macOS Apple Silicon](https://github.com/truongminhkhanng/QRDrop/actions/runs/47610037388/artifacts/15970284015)
- [Ubuntu x64](https://github.com/truongminhkhanng/QRDrop/actions/runs/47610037388/artifacts/15970554899)

## Hiển thị tiếng Việt trên desktop

Bản cài mốc `c4275625aa73` khởi động trên macOS 15.7.5 Apple Silicon. Phông mặc định của egui thiếu một số ký tự tiếng Việt và hiển thị ô vuông trên màn hình chính.

Desktop nhúng Noto Sans Regular làm phông chữ tỷ lệ chính. Noto Sans được lấy nguyên bản từ [revision `ffebf8c1ee44`](https://github.com/notofonts/noto-fonts/tree/ffebf8c1ee449e544955a7e813c54f9b73848eac/hinted/ttf/NotoSans). Bộ cài đóng kèm [giấy phép OFL 1.1](../crates/qrdrop-desktop/assets/NotoSans-OFL.txt). Khi cập nhật phông, cập nhật tệp giấy phép cùng nguồn và chạy lại ca kiểm tra ký tự của desktop.
