# Tiếp tục QRDrop V2 trên Mac

Mở thư mục gốc đã giải nén trong trình soạn thảo hoặc Codex. Để tiếp tục cùng agent, gửi yêu cầu sau.

> Đọc @AGENT.md và @MEMORY.md trước, sau đó đọc @docs/QRDROP_V2_HANDOFF.md. Tiếp tục QRDrop V2 trên nhánh rewrite/rust-native-v2 từ checkpoint đã lưu. Xem docs/QRDROP_V2_SESSIONS.md để biết kết quả CI và benchmark. Dùng docs/QRDROP_V2_DEVICE_TESTING.md để nghiệm thu thiết bị thật. Giữ main và các bản phát hành hiện có cho đến khi tôi yêu cầu thay đổi.

## Chạy bản thử đã build

Tải [bộ cài macOS Apple Silicon](https://github.com/truongminhkhanng/QRDrop/actions/runs/47610037388/artifacts/15970284015), giải nén ZIP rồi mở DMG. Bản thử được build từ commit `c4275625aa73`.

## Build và chạy từ mã nguồn

Cài Xcode Command Line Tools bằng `xcode-select --install` nếu máy chưa có. Cần Rust qua [rustup](https://rustup.rs/) và kết nối mạng để tải dependency lần đầu. Mở Terminal tại thư mục gốc chứa `AGENT.md` rồi chạy cả khối sau.

```sh
bash <<'QRDROP_BUILD'
set -euo pipefail
rustup toolchain install stable --profile minimal
rustup target add wasm32-unknown-unknown --toolchain stable

web_dir=v2/crates/qrdrop-web
bindgen_version=$(awk '/^name = "wasm-bindgen"$/{getline; gsub(/"/,"",$3); print $3; exit}' "$web_dir/Cargo.lock")
test -n "$bindgen_version"
if ! wasm-bindgen --version 2>/dev/null | grep -Fxq "wasm-bindgen $bindgen_version"; then
  cargo +stable install wasm-bindgen-cli --version "$bindgen_version" --locked
fi

cargo +stable build --locked --release --target wasm32-unknown-unknown \
  --target-dir "$web_dir/target" --manifest-path "$web_dir/Cargo.toml"
wasm-bindgen --target web --out-dir "$web_dir/bundle" \
  "$web_dir/target/wasm32-unknown-unknown/release/qrdrop_web.wasm"
cargo +stable run --locked --release --manifest-path v2/crates/qrdrop-desktop/Cargo.toml
QRDROP_BUILD
```

Sau khi sửa phần desktop, chạy lại lệnh `cargo +stable run` ở cuối. Khi sửa phần web, chạy lại cả khối để nhúng gói WASM mới.

## Tiếp tục với lịch sử Git

ZIP chứa mã nguồn và tài liệu. Để tiếp tục commit và đẩy thay đổi, clone nhánh làm việc từ GitHub vào thư mục mới rồi mở checkout đó.

```sh
git clone --branch rewrite/rust-native-v2 https://github.com/truongminhkhanng/QRDrop.git QRDrop-V2
cd QRDrop-V2
```

CI đã kiểm tra cả ba nền tảng. Việc còn mở là nghiệm thu iOS, Android và máy tính qua mạng LAN thật. [Ca kiểm thử thiết bị](QRDROP_V2_DEVICE_TESTING.md)
