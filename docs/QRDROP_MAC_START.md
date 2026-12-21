# Tiếp tục QRDrop trên Mac

Mở thư mục gốc đã giải nén trong trình soạn thảo hoặc Codex. Để tiếp tục cùng agent, gửi yêu cầu sau.

> Đọc @AGENT.md và @MEMORY.md trước, sau đó đọc @docs/QRDROP_HANDOFF.md. Tiếp tục QRDrop trên nhánh main từ checkpoint đã lưu. Xem docs/QRDROP_SESSIONS.md để biết kết quả CI và benchmark. Dùng docs/QRDROP_DEVICE_TESTING.md để nghiệm thu thiết bị thật. Chỉ dùng trong LAN. Không mở cổng ra Internet, dùng relay hay tunnel.

## Chạy bản thử đã build

Tải DMG macOS Apple Silicon từ [QRDrop 2.0.0](https://github.com/truongminhkhanng/QRDrop/releases/tag/qrdrop-v2.0.0). Trang phát hành cũng có bản Windows x64, Windows ARM64 và Ubuntu x64.

## Build và chạy từ mã nguồn

Cài Xcode Command Line Tools bằng `xcode-select --install` nếu máy chưa có. Cần Rust qua [rustup](https://rustup.rs/) và kết nối mạng để tải dependency lần đầu. Mở Terminal tại thư mục gốc chứa `AGENT.md` rồi chạy cả khối sau.

```sh
bash <<'QRDROP_BUILD'
set -euo pipefail
rustup toolchain install stable --profile minimal
rustup target add wasm32-unknown-unknown --toolchain stable

web_dir=crates/qrdrop-web
bindgen_version=$(awk '/^name = "wasm-bindgen"$/{getline; gsub(/"/,"",$3); print $3; exit}' "$web_dir/Cargo.lock")
test -n "$bindgen_version"
if ! wasm-bindgen --version 2>/dev/null | grep -Fxq "wasm-bindgen $bindgen_version"; then
  cargo +stable install wasm-bindgen-cli --version "$bindgen_version" --locked
fi

cargo +stable build --locked --release --target wasm32-unknown-unknown \
  --target-dir "$web_dir/target" --manifest-path "$web_dir/Cargo.toml"
wasm-bindgen --target web --out-dir "$web_dir/bundle" \
  "$web_dir/target/wasm32-unknown-unknown/release/qrdrop_web.wasm"
cargo +stable run --locked --release --manifest-path crates/qrdrop-desktop/Cargo.toml
QRDROP_BUILD
```

Sau khi sửa phần desktop, chạy lại lệnh `cargo +stable run` ở cuối. Khi sửa phần web, chạy lại cả khối để nhúng gói WASM mới.

## Tiếp tục với lịch sử Git

Khi mở bản bàn giao, chạy `git status -sb` để kiểm tra nhánh `main`. Nếu lấy dự án trực tiếp từ GitHub, dùng lệnh dưới đây.

```sh
git clone --branch main https://github.com/truongminhkhanng/QRDrop.git QRDrop
cd QRDrop
```

CI đã kiểm tra cả ba nền tảng. Việc còn mở là nghiệm thu iOS, Android và máy tính qua mạng LAN thật. [Ca kiểm thử thiết bị](QRDROP_DEVICE_TESTING.md)
