use std::{cell::Cell, num::NonZeroU32, ops::Range};

use base64::{Engine, engine::general_purpose::STANDARD};
use futures_util::{StreamExt, TryStreamExt, stream};
use gloo_net::http::{Request, Response};
use gloo_timers::future::TimeoutFuture;
use qrdrop_core::{BENCHMARK_CHUNK_SIZES, ChunkLayout, MIB};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use wasm_bindgen::{JsCast, JsValue, prelude::wasm_bindgen};
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_sys::{Blob, Element, File, HtmlInputElement};

const PROTOCOL: &str = "1.0.0";
const CONCURRENCY: usize = 4;
const RETRY_DELAYS_MS: [u32; 4] = [0, 400, 1_000, 2_500];

#[derive(Serialize)]
struct Offer {
    path: String,
    bytes: u64,
    sha256: [u8; 32],
}

#[derive(Deserialize)]
struct Joined {
    ticket: String,
    chunk_bytes: u32,
}

#[derive(Deserialize)]
struct Approved {
    grant: String,
}

type Result<T> = std::result::Result<T, String>;

#[wasm_bindgen(start)]
pub fn start() -> std::result::Result<(), JsValue> {
    let window = web_sys::window().ok_or_else(|| JsValue::from_str("missing window"))?;
    let document = window.document().ok_or_else(|| JsValue::from_str("missing document"))?;
    let input = document
        .get_element_by_id("files")
        .ok_or_else(|| JsValue::from_str("missing file input"))?
        .dyn_into::<HtmlInputElement>()?;
    let folder = document
        .get_element_by_id("folder")
        .ok_or_else(|| JsValue::from_str("missing folder input"))?
        .dyn_into::<HtmlInputElement>()?;
    let folder_supported = js_sys::Reflect::has(folder.as_ref(), &JsValue::from_str("webkitdirectory"))?;
    if !folder_supported {
        hide_picker(&document, &folder, "folder-label");
    }
    let status = document
        .get_element_by_id("status")
        .ok_or_else(|| JsValue::from_str("missing transfer status"))?;
    let hash = window.location().hash()?;
    if let Some(share) = hash.strip_prefix("#share=").filter(|value| valid_secret(value)) {
        if let Some(title) = document.get_element_by_id("title") {
            title.set_text_content(Some("Tải tệp từ máy tính"));
        }
        hide_picker(&document, &input, "file-label");
        hide_picker(&document, &folder, "folder-label");
        let ticket = share.to_owned();
        spawn_local(async move {
            if let Err(error) = show_downloads(&ticket, &document, &status).await {
                status.set_text_content(Some(&error));
            }
        });
        return Ok(());
    }
    let Some(join) = hash.strip_prefix("#join=").filter(|value| valid_secret(value)) else {
        input.set_disabled(true);
        status.set_text_content(Some("Quét mã QR trên máy tính để gửi tệp."));
        return Ok(());
    };
    input.set_disabled(false);
    status.set_text_content(Some(if folder_supported { "Chọn tệp hoặc thư mục để gửi." } else { "Chọn các tệp bạn muốn gửi." }));
    bind_picker(&input, &folder, &status, join, folder_supported)?;
    if folder_supported {
        folder.set_disabled(false);
        bind_picker(&folder, &input, &status, join, true)?;
    }
    Ok(())
}

fn hide_picker(document: &web_sys::Document, input: &HtmlInputElement, label_id: &str) {
    let _ = input.set_attribute("hidden", "");
    if let Some(label) = document.get_element_by_id(label_id) {
        let _ = label.set_attribute("hidden", "");
    }
}

fn bind_picker(
    input: &HtmlInputElement,
    other: &HtmlInputElement,
    status: &Element,
    join: &str,
    enable_other: bool,
) -> std::result::Result<(), JsValue> {
    let callback = {
        let input = input.clone();
        let other = other.clone();
        let status = status.clone();
        let join = join.to_owned();
        wasm_bindgen::closure::Closure::<dyn FnMut()>::new(move || {
            let Some(selected) = input.files() else { return };
            if selected.length() == 0 {
                return;
            }
            let files: Vec<_> = (0..selected.length()).filter_map(|index| selected.get(index)).collect();
            input.set_disabled(true);
            other.set_disabled(true);
            let status = status.clone();
            let join = join.clone();
            let input = input.clone();
            let other = other.clone();
            spawn_local(async move {
                match send(files, &join, &status).await {
                    Ok(()) => status.set_text_content(Some("Đã lưu tất cả tệp trên máy tính.")),
                    Err(error) => {
                        status.set_text_content(Some(&error));
                        input.set_disabled(false);
                        other.set_disabled(!enable_other);
                    }
                }
            });
        })
    };
    input.add_event_listener_with_callback("change", callback.as_ref().unchecked_ref())?;
    callback.forget();
    Ok(())
}

fn selected_path(file: &File) -> String {
    js_sys::Reflect::get(file.as_ref(), &JsValue::from_str("webkitRelativePath"))
        .ok().and_then(|value| value.as_string()).filter(|path| !path.is_empty())
        .unwrap_or_else(|| file.name())
}

#[derive(Deserialize)]
struct Shared {
    files: Vec<SharedFile>,
}

#[derive(Deserialize)]
struct SharedFile {
    name: String,
    bytes: u64,
}

async fn show_downloads(ticket: &str, document: &web_sys::Document, status: &Element) -> Result<()> {
    let shared: Shared = Request::get("/api/share")
        .header("Authorization", &format!("Bearer {ticket}"))
        .send().await.map_err(network)
        .and_then(|response| expect(response, 200))?
        .json().await.map_err(network)?;
    let list = document.get_element_by_id("downloads").ok_or_else(render_error)?;
    for (index, file) in shared.files.into_iter().enumerate() {
        let row = document.create_element("li").map_err(|_| render_error())?;
        let link = document.create_element("a").map_err(|_| render_error())?;
        link.set_attribute("href", &format!("/api/download/{index}?ticket={ticket}")).map_err(|_| render_error())?;
        link.set_attribute("download", "").map_err(|_| render_error())?;
        link.set_text_content(Some(&file.name));
        row.append_child(&link).map_err(|_| render_error())?;
        let size = document.create_element("span").map_err(|_| render_error())?;
        size.set_text_content(Some(&format!(" · {} byte", file.bytes)));
        row.append_child(&size).map_err(|_| render_error())?;
        list.append_child(&row).map_err(|_| render_error())?;
    }
    status.set_text_content(Some("Chọn tệp để tải xuống."));
    Ok(())
}

fn render_error() -> String {
    "Không mở được danh sách tệp. Hãy tải lại trang.".into()
}

fn valid_secret(value: &str) -> bool {
    value.len() == 43 && value.bytes().all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
}

async fn send(files: Vec<File>, join: &str, status: &Element) -> Result<()> {
    let mut offers = Vec::with_capacity(files.len());
    for file in &files {
        status.set_text_content(Some(&format!("Đang kiểm tra {}", file.name())));
        offers.push(Offer {
            path: selected_path(file),
            bytes: file.size() as u64,
            sha256: hash_file(file).await?,
        });
    }

    let joined: Joined = Request::post("/api/join")
        .header("Authorization", &format!("Bearer {join}"))
        .json(&offers)
        .map_err(network)?
        .send().await.map_err(network)
        .and_then(|response| expect(response, 201))?
        .json().await.map_err(network)?;
    if !valid_secret(&joined.ticket) || !BENCHMARK_CHUNK_SIZES.contains(&joined.chunk_bytes) {
        return Err("Máy tính trả về thông tin phiên không hợp lệ.".into());
    }
    status.set_text_content(Some("Đang chờ xác nhận trên máy tính…"));
    let approved = wait_for_approval(&joined.ticket).await?;
    let grant = format!("Bearer {}", approved.grant);
    let chunk = NonZeroU32::new(joined.chunk_bytes).unwrap();
    let tasks = offers.iter().enumerate().flat_map(|(file, offer)| {
        let layout = ChunkLayout::new(offer.bytes, chunk);
        (0..layout.count()).map(move |index| (file, index, layout.range(index).unwrap()))
    });
    let total: u64 = offers.iter().map(|offer| offer.bytes).sum();
    let sent = Cell::new(0);
    stream::iter(tasks)
        .map(|(file, index, range)| upload_part(&files[file], file, index, range, &grant))
        .buffer_unordered(CONCURRENCY)
        .try_for_each(|bytes| {
            sent.set(sent.get() + bytes);
            status.set_text_content(Some(&format!(
                "Đã gửi {} / {} MiB",
                sent.get() / u64::from(MIB),
                total / u64::from(MIB)
            )));
            async { Ok(()) }
        })
        .await?;

    status.set_text_content(Some("Máy tính đang kiểm tra và lưu tệp…"));
    for index in 0..offers.len() {
        finish(index, &grant).await?;
    }
    Ok(())
}

async fn finish(file: usize, grant: &str) -> Result<()> {
    for delay in RETRY_DELAYS_MS {
        if delay != 0 {
            TimeoutFuture::new(delay).await;
        }
        match Request::post(&format!("/api/finish/{file}"))
            .header("Authorization", grant)
            .send()
            .await
        {
            Ok(response) if response.status() == 204 => return Ok(()),
            Ok(response) if response.status() == 409 => {
                return Err("Máy tính đã có tệp trùng tên. Tệp cũ vẫn được giữ nguyên.".into());
            }
            Ok(response) if matches!(response.status(), 401 | 403 | 410) => {
                return Err("Phiên đã kết thúc. Hãy quét mã QR mới.".into());
            }
            Ok(response) if response.status() == 422 => {
                return Err("Máy tính không xác minh được tệp. Hãy quét mã QR mới để gửi lại.".into());
            }
            _ => {}
        }
    }
    Err("Chưa lưu được tệp. Kiểm tra kết nối và thư mục nhận trên máy tính.".into())
}

async fn hash_file(file: &File) -> Result<[u8; 32]> {
    let size = file.size() as u64;
    let mut hash = Sha256::new();
    let mut offset = 0;
    while offset < size {
        let end = (offset + u64::from(MIB)).min(size);
        let blob = slice(file, offset..end)?;
        hash.update(blob_bytes(&blob).await?);
        offset = end;
    }
    Ok(hash.finalize().into())
}

async fn wait_for_approval(ticket: &str) -> Result<Approved> {
    for _ in 0..36 {
        let response = Request::get("/api/status")
            .header("Authorization", &format!("Bearer {ticket}"))
            .send().await;
        match response {
            Ok(response) if response.status() == 200 => {
                let approved: Approved = response.json().await.map_err(network)?;
                if valid_secret(&approved.grant) {
                    return Ok(approved);
                }
                return Err("Không xác nhận được lượt gửi. Hãy quét mã QR mới.".into());
            }
            Ok(response) if response.status() != 202 => return Err(http_error(response.status())),
            _ => TimeoutFuture::new(1000).await,
        }
    }
    Err("Đã hết thời gian xác nhận. Hãy quét mã QR mới.".into())
}

async fn upload_part(file: &File, file_index: usize, index: u64, range: Range<u64>, grant: &str) -> Result<u64> {
    let size = range.end - range.start;
    let mut last_error = String::new();
    for delay in RETRY_DELAYS_MS {
        if delay != 0 {
            TimeoutFuture::new(delay).await;
        }
        match attempt_part(file, file_index, index, range.clone(), grant).await {
            Ok(()) => return Ok(size),
            Err(error) => last_error = error,
        }
    }
    Err(last_error)
}

async fn attempt_part(file: &File, file_index: usize, index: u64, range: Range<u64>, grant: &str) -> Result<()> {
    let size = range.end - range.start;
    let created = Request::post("/files")
        .header("Tus-Resumable", PROTOCOL)
        .header("Authorization", grant)
        .header("QRDrop-File", &file_index.to_string())
        .header("QRDrop-Chunk", &index.to_string())
        .header("Upload-Length", &size.to_string())
        .send().await.map_err(network)
        .and_then(|response| expect(response, 201))?;
    let location = created.headers().get("location")
        .filter(|value| value.strip_prefix("/files/").is_some_and(|id| {
            !id.is_empty() && id.bytes().all(|n| n.is_ascii_alphanumeric() || n == b'-' || n == b'_')
        }))
        .ok_or_else(|| "Không mở được lượt gửi. Hãy quét mã QR mới.".to_owned())?;
    let head = Request::get(&location).method("HEAD".parse().unwrap())
        .header("Tus-Resumable", PROTOCOL)
        .header("Authorization", grant)
        .send().await.map_err(network)?;
    if !matches!(head.status(), 200 | 204) {
        return Err(http_error(head.status()));
    }
    let offset: u64 = head.headers().get("upload-offset")
        .and_then(|header| header.parse().ok())
        .filter(|offset| *offset <= size)
        .ok_or_else(|| "Không thể tiếp tục lượt gửi. Hãy quét mã QR mới.".to_owned())?;
    if offset == size {
        return Ok(());
    }

    let remaining = slice(file, range.start + offset..range.end)?;
    let checksum = STANDARD.encode(Sha256::digest(blob_bytes(&remaining).await?));
    let patched = Request::patch(&location)
        .header("Tus-Resumable", PROTOCOL)
        .header("Authorization", grant)
        .header("Content-Type", "application/offset+octet-stream")
        .header("Upload-Offset", &offset.to_string())
        .header("Upload-Checksum", &format!("sha256 {checksum}"))
        .body(remaining)
        .map_err(network)?
        .send().await.map_err(network)
        .and_then(|response| expect(response, 204))?;
    if patched.headers().get("upload-offset").and_then(|value| value.parse().ok()) != Some(size) {
        return Err("Máy tính chưa xác nhận đủ dữ liệu.".into());
    }
    Ok(())
}

fn slice(file: &File, span: Range<u64>) -> Result<Blob> {
    file.slice_with_f64_and_f64(span.start as f64, span.end as f64)
        .map_err(|_| "Không thể đọc tệp đã chọn.".into())
}

async fn blob_bytes(blob: &Blob) -> Result<Vec<u8>> {
    let buffer = JsFuture::from(blob.array_buffer()).await.map_err(|_| "Không thể đọc tệp đã chọn.".to_owned())?;
    Ok(js_sys::Uint8Array::new(&buffer).to_vec())
}

fn expect(response: Response, expected: u16) -> Result<Response> {
    if response.status() == expected {
        Ok(response)
    } else {
        Err(http_error(response.status()))
    }
}

fn network(_: gloo_net::Error) -> String {
    "Mất kết nối với máy tính. Kiểm tra mạng và thử lại.".into()
}

fn http_error(status: u16) -> String {
    match status {
        401 | 410 => "Phiên đã hết hạn. Hãy quét mã QR mới.".into(),
        422 => "Danh sách tệp vượt giới hạn hoặc có tên không hợp lệ.".into(),
        _ => "Chưa gửi được tệp. Kiểm tra QRDrop trên máy tính rồi quét mã QR mới.".into(),
    }
}
