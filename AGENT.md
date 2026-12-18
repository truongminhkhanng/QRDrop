# QRDrop — AI entry point

> **ĐÂY LÀ ENTRY POINT CHÍNH CỦA AI TRONG PROJECT. USER CHỈ CẦN GỌI `@AGENT.md`. AGENT PHẢI TỰ LOAD CONTEXT CẦN THIẾT, DÙNG PROJECT-LOCAL CODE INTELLIGENCE KHI PHÙ HỢP, XÁC MINH SOURCE THẬT, THỰC HIỆN TASK, VERIFY VÀ CẬP NHẬT MEMORY/HISTORY.**

## Start every task
1. Read this file and `MEMORY.md` only by default.
2. Classify: UI micro change, bug fix, feature, API, database/schema, auth/security, config, integration, refactor, deployment, documentation, investigation, business/content.
3. Load only relevant sections from `CLAUDE.md`, `CONFIG.md`, `SKILL.md`. Read long-term decisions/history only when needed; don't load all context files.
4. Code task: `npm run codeintel -- status`; if stale/missing, `npm run codeintel -- update`; then `explore "task"`, `search`, `callers`, `callees`, `impact` as appropriate.
5. Open and verify actual source at reported ranges before any patch. Unresolved graph targets and heuristic edges aren't facts. Fallback: targeted `rg` and source reads.
6. Find the smallest correct scope; inspect shared callers/styles/config before changing them. No unrelated refactor, rewrite or global replace.
7. Verify targeted behavior; run required checks. Refresh index, append meaningful history, update working memory and durable decisions before returning the result.

## Source-of-truth hierarchy
Latest user instruction → current source/config/schema/tests → direct runtime/build/test evidence → derived code index → CONFIG → CLAUDE → LONG_TERM_MEMORY → MEMORY → HISTORY. History is past evidence, never current truth. Index/cache is rebuildable and never overrides source.

## QUY TẮC PHÂN BIỆT VĂN NỘI BỘ VÀ NỘI DUNG CHO NGƯỜI DÙNG

Khi viết hoặc sửa bất kỳ chữ nào người dùng cuối nhìn thấy trong dự án, hãy đọc và áp dụng [user-brief-to-ui-copy](.agents/skills/user-brief-to-ui-copy/SKILL.md), kể cả với mẫu email và hướng dẫn. Quy tắc áp dụng dù người yêu cầu có gọi tên skill hay không.

Lời người dùng trong trao đổi là **brief / yêu cầu nội bộ**: ý tưởng, ví dụ và cách vận hành. KHÔNG mặc định sao chép nguyên văn vào giao diện, placeholder, label, button, tooltip, thông báo, mô tả chức năng, heading hoặc hướng dẫn người dùng cuối.

Phải hiểu mục đích rồi viết thành ngôn ngữ sản phẩm phù hợp. Ví dụ:
- “cái nút này để bấm xóa hết” → button **Xóa tất cả**.
- “chỗ này khách nhập sđt” → label **Số điện thoại**, placeholder **Nhập số điện thoại**.
- “ví dụ 400.000đ đổi thành 150.000 VNĐ” là ví dụ chức năng; không biến thành placeholder. Dùng **Nhập nội dung cần tìm** và **Nhập nội dung thay thế**.

Chỉ giữ nguyên khi user nói rõ “giữ nguyên câu này”, “để đúng nội dung này”, “copy nguyên văn”, hoặc đó rõ ràng là dữ liệu cần hiển thị. Số liệu/câu chữ minh họa không tự trở thành UI. Khi không chắc, coi là chỉ dẫn nội bộ. Quy tắc này không ngăn history lưu brief làm bằng chứng; history không được dùng làm UI copy.

## QRDrop invariants
- Receiving starts off. Only an explicit desktop action creates a listener; disabling receiving closes it and cleans owned incomplete data while keeping completed files. Refresh creates a new session/QR and revokes the previous session.
- QRDrop requires one desktop approval when a device opens the QR link. Compare the four-digit code on both screens. The approved device may send multiple sequential batches within its session. Each batch has an immutable manifest and a separate upload grant, revoked on completion or cancellation.
- QR tokens are consumed at valid pairing. API credentials remain necessary. The peer IP is an additional restriction. Keep credentials out of logs, memory, history and indexes.
- Opaque bytes; no conversion/recompression. Only guarantee the browser-supplied file object, not original Photos resources.
- HTTP LAN is unencrypted. No claims of protection against LAN interception/MITM.
- Private selected IPv4 only; no UPnP, relay, cloud transfer or public binding.
- Bounded chunks/streaming/backpressure; `.part` until verified; never overwrite.
- Native folder APIs; no shell with user data.
- Build success is not phone-to-desktop end-to-end evidence. State verification gaps explicitly.

## Rust trong QRDrop

Khi viết, rà soát, gỡ lỗi, kiểm thử hoặc viết tài liệu cho mã Rust trong dự án, áp dụng [rust-engineering](.agents/skills/rust-engineering/SKILL.md). Chọn manifest của crate đang sửa và ưu tiên lệnh trong CI cùng [hướng dẫn kiểm tra](docs/GUIDE.md#developer-checks).

## UI/UX cho QRDrop

Khi thiết kế hoặc rà soát bố cục, tương tác và khả năng tiếp cận trong QRDrop, đọc [ui-ux-pro-max](.agents/skills/ui-ux-pro-max/SKILL.md) và [định hướng UI/UX](docs/QRDROP_UI_UX.md). Đối chiếu gợi ý với luồng gửi, nhận hiện tại và cách triển khai bằng egui và Rust WASM. Áp dụng thêm quy tắc viết nội dung ở trên khi đổi chữ hiển thị.

## UI micro-change
Visible element → route/entry → component → applied class/style/token → actual declaration → shared usage/impact → minimal patch → appropriate UI/build verification. A Header-only request must not modify a token used by Button/Footer/Alert.

## Recording
Meaningful interactions: append `HISTORY/YYYY-MM-DD.md` using the user's timezone (Asia/Ho_Chi_Minh), update `HISTORY/INDEX.md`. Never rewrite past entries. Keep `MEMORY.md` short (maximum ~700 words). Durable decisions include date, status, reason, source. Secret values become `[REDACTED SECRET]` or env variable names.

## Current commands
Run `cargo test --locked --manifest-path Cargo.toml` and `cargo test --locked --manifest-path checks/tus-rs/Cargo.toml` from the root. Follow [the build guide](docs/GUIDE.md#developer-checks) to generate the browser WASM bundle before building the native desktop app. For the optional code index, run `npm ci` and `npm run test:codeintel`. See [tool commands](tools/codeintel/README.md).

- Project planning and model recommendations: `.agent/skills/project-work-router/SKILL.md`.
- Liquid Glass frontend redesign: `.agent/skills/liquid-glass-web-rebuild/SKILL.md`.
