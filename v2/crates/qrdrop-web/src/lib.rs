use std::{cell::{Cell, RefCell}, num::NonZeroU32, ops::Range, rc::Rc};

use base64::{Engine, engine::general_purpose::STANDARD};
use futures_util::{StreamExt, stream::FuturesUnordered};
use gloo_net::http::{Request, Response};
use gloo_timers::future::TimeoutFuture;
use qrdrop_core::{BENCHMARK_CHUNK_SIZES, ChunkLayout, MIB, TransferWindow};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use wasm_bindgen::{JsCast, JsValue, prelude::wasm_bindgen};
use wasm_bindgen_futures::{JsFuture, spawn_local};
use web_sys::{Blob, Element, File, HtmlButtonElement, HtmlInputElement};

const PROTOCOL: &str = "1.0.0";
const PAYLOAD_BUDGET: usize = 16 * MIB as usize;
const RETRY_DELAYS_MS: [u32; 4] = [0, 400, 1_000, 2_500];

#[derive(Serialize)]
struct Offer {
    path: String,
    bytes: u64,
    sha256: [u8; 32],
}

#[derive(Clone, Deserialize, Serialize)]
struct Joined {
    ticket: String,
    chunk_bytes: u32,
    #[serde(default = "legacy_parallel_limit")]
    parallel_chunks: usize,
}

#[derive(Clone, Deserialize, Serialize)]
struct ResumeRecord {
    fingerprint: String,
    joined: Joined,
}

#[derive(Deserialize)]
struct Approved {
    grant: String,
}

fn legacy_parallel_limit() -> usize { 4 }

type Result<T> = std::result::Result<T, String>;

#[derive(Default)]
struct TransferState {
    paused_since: Cell<Option<f64>>,
    paused_ms: Cell<f64>,
    cancelled: Cell<bool>,
    ticket: RefCell<Option<String>>,
    resume: RefCell<Option<ResumeRecord>>,
}

struct Controls {
    state: TransferState,
    actions: Element,
    pause: HtmlButtonElement,
    cancel: HtmlButtonElement,
}

impl TransferState {
    fn check(&self) -> Result<()> {
        if self.cancelled.get() {
            Err("Đã dừng gửi tệp.".into())
        } else {
            Ok(())
        }
    }

    async fn ready(&self) -> Result<()> {
        while self.paused_since.get().is_some() {
            self.check()?;
            TimeoutFuture::new(100).await;
        }
        self.check()
    }
}

impl Controls {
    fn bind(document: &web_sys::Document, status: &Element) -> std::result::Result<Rc<Self>, JsValue> {
        let element = |id| document.get_element_by_id(id).ok_or_else(|| JsValue::from_str("missing transfer control"));
        let controls = Rc::new(Self {
            state: TransferState::default(),
            actions: element("transfer-actions")?,
            pause: element("pause")?.dyn_into()?,
            cancel: element("cancel")?.dyn_into()?,
        });
        let pause = {
            let controls = controls.clone();
            let status = status.clone();
            wasm_bindgen::closure::Closure::<dyn FnMut()>::new(move || {
                let now = js_sys::Date::now();
                if let Some(since) = controls.state.paused_since.take() {
                    controls.state.paused_ms.set(controls.state.paused_ms.get() + (now - since).max(0.0));
                    controls.pause.set_text_content(Some("Tạm dừng"));
                    status.set_text_content(Some("Đang tiếp tục gửi…"));
                } else {
                    controls.state.paused_since.set(Some(now));
                    controls.pause.set_text_content(Some("Tiếp tục"));
                    status.set_text_content(Some("Đã tạm dừng gửi. Chọn Tiếp tục khi sẵn sàng."));
                }
            })
        };
        controls.pause.add_event_listener_with_callback("click", pause.as_ref().unchecked_ref())?;
        pause.forget();
        let cancel = {
            let controls = controls.clone();
            let status = status.clone();
            wasm_bindgen::closure::Closure::<dyn FnMut()>::new(move || {
                controls.state.cancelled.set(true);
                controls.cancel.set_disabled(true);
                controls.pause.set_disabled(true);
                status.set_text_content(Some("Đang hủy lượt gửi…"));
            })
        };
        controls.cancel.add_event_listener_with_callback("click", cancel.as_ref().unchecked_ref())?;
        cancel.forget();
        Ok(controls)
    }

    fn begin(&self) {
        self.state.paused_since.set(None);
        self.state.paused_ms.set(0.0);
        self.state.cancelled.set(false);
        self.state.ticket.replace(None);
        self.pause.set_text_content(Some("Tạm dừng"));
        self.pause.set_disabled(false);
        self.cancel.set_disabled(false);
        let _ = self.actions.remove_attribute("hidden");
    }

    fn end(&self) {
        let _ = self.actions.set_attribute("hidden", "");
    }
}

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
    let controls = Controls::bind(&document, &status)?;
    let previous = load_resume(join);
    status.set_text_content(Some(if previous.is_some() {
        "Chọn lại đúng các tệp của lượt gửi trước để tiếp tục."
    } else if folder_supported {
        "Chọn tệp hoặc thư mục để gửi."
    } else {
        "Chọn các tệp bạn muốn gửi."
    }));
    controls.state.resume.replace(previous);
    bind_picker(&input, &folder, &status, join, folder_supported, controls.clone())?;
    if folder_supported {
        folder.set_disabled(false);
        bind_picker(&folder, &input, &status, join, true, controls)?;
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
    controls: Rc<Controls>,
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
            controls.begin();
            let status = status.clone();
            let join = join.clone();
            let input = input.clone();
            let other = other.clone();
            let controls = controls.clone();
            spawn_local(async move {
                let result = send(files, &join, &status, &controls.state).await;
                let ticket = controls.state.ticket.take();
                if controls.state.cancelled.get() {
                    let confirmed = if let Some(ticket) = &ticket {
                        Request::post("/api/cancel")
                            .header("Authorization", &format!("Bearer {ticket}"))
                            .send().await
                            .is_ok_and(|response| response.status() == 204)
                    } else {
                        true
                    };
                    let message = if confirmed {
                        if ticket.is_some() {
                            clear_resume(&join, &controls.state);
                        }
                        "Đã hủy lượt gửi. Tệp đã lưu vẫn được giữ lại."
                    } else {
                        "Chưa xác nhận được lượt hủy. Hãy tắt nhận tệp trên máy tính."
                    };
                    status.set_text_content(Some(message));
                } else {
                    match result {
                        Ok(()) => {
                            clear_resume(&join, &controls.state);
                            status.set_text_content(Some("Đã lưu tất cả tệp trên máy tính."));
                        }
                        Err(error) => {
                            input.set_value("");
                            other.set_value("");
                            input.set_disabled(false);
                            other.set_disabled(!enable_other);
                            status.set_text_content(Some(&error));
                        }
                    }
                }
                if controls.state.cancelled.get() && ticket.is_none() {
                    input.set_value("");
                    other.set_value("");
                    input.set_disabled(false);
                    other.set_disabled(!enable_other);
                }
                controls.end();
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

fn resume_storage() -> Option<web_sys::Storage> {
    web_sys::window()?.session_storage().ok().flatten()
}

fn resume_key(join: &str) -> String {
    format!("qrdrop-v2-resume:{}", STANDARD.encode(Sha256::digest(join.as_bytes())))
}

fn load_resume(join: &str) -> Option<ResumeRecord> {
    let data = resume_storage()?.get_item(&resume_key(join)).ok().flatten()?;
    let record: ResumeRecord = serde_json::from_str(&data).ok()?;
    (valid_secret(&record.joined.ticket) && BENCHMARK_CHUNK_SIZES.contains(&record.joined.chunk_bytes))
        .then_some(record)
}

fn store_resume(join: &str, record: &ResumeRecord) {
    if let (Some(storage), Ok(encoded)) = (resume_storage(), serde_json::to_string(record)) {
        let _ = storage.set_item(&resume_key(join), &encoded);
    }
}

fn clear_resume(join: &str, control: &TransferState) {
    control.resume.replace(None);
    if let Some(storage) = resume_storage() {
        let _ = storage.remove_item(&resume_key(join));
    }
}

async fn send(files: Vec<File>, join: &str, status: &Element, control: &TransferState) -> Result<()> {
    let mut offers = Vec::with_capacity(files.len());
    for file in &files {
        control.ready().await?;
        status.set_text_content(Some(&format!("Đang kiểm tra {}", file.name())));
        offers.push(Offer {
            path: selected_path(file),
            bytes: file.size() as u64,
            sha256: hash_file(file, control).await?,
        });
    }

    control.ready().await?;
    let manifest = serde_json::to_vec(&offers).map_err(|_| "Không thể tạo danh sách tệp.".to_owned())?;
    let fingerprint = STANDARD.encode(Sha256::digest(&manifest));
    let record = control.resume.borrow().clone();
    let joined = if let Some(record) = record {
        if record.fingerprint != fingerprint {
            return Err("Danh sách tệp đã thay đổi. Hãy chọn lại đúng các tệp để tiếp tục.".into());
        }
        record.joined
    } else {
        let joined: Joined = Request::post("/api/join")
            .header("Authorization", &format!("Bearer {join}"))
            .header("Content-Type", "application/json")
            .body(js_sys::Uint8Array::from(manifest.as_slice()))
            .map_err(network)?
            .send().await.map_err(network)
            .and_then(|response| expect(response, 201))?
            .json().await.map_err(network)?;
        if !valid_secret(&joined.ticket) || !BENCHMARK_CHUNK_SIZES.contains(&joined.chunk_bytes) {
            return Err("Máy tính trả về thông tin phiên không hợp lệ.".into());
        }
        let record = ResumeRecord { fingerprint, joined: joined.clone() };
        store_resume(join, &record);
        control.resume.replace(Some(record));
        joined
    };
    control.ticket.replace(Some(joined.ticket.clone()));
    control.check()?;
    status.set_text_content(Some("Đang chờ xác nhận trên máy tính…"));
    let approved = wait_for_approval(&joined.ticket, control).await?;
    control.ready().await?;
    let started = js_sys::Date::now();
    let paused_before = control.paused_ms.get();
    let grant = format!("Bearer {}", approved.grant);
    let chunk = NonZeroU32::new(joined.chunk_bytes).unwrap();
    let mut tasks = offers.iter().enumerate().flat_map(|(file, offer)| {
        let layout = ChunkLayout::new(offer.bytes, chunk);
        (0..layout.count()).map(move |index| (file, index, layout.range(index).unwrap()))
    });
    let total: u64 = offers.iter().map(|offer| offer.bytes).sum();
    let window = Cell::new(TransferWindow::new(chunk, joined.parallel_chunks, PAYLOAD_BUDGET));
    let mut sent = 0_u64;
    let mut pending = FuturesUnordered::new();
    loop {
        control.ready().await?;
        while pending.len() < window.get().limit() {
            let Some((file, index, range)) = tasks.next() else { break };
            pending.push(upload_part(&files[file], file, index, range, &grant, control, &window));
        }
        let Some(completed) = pending.next().await else { break };
        sent += completed?;
        let mut tuning = window.get();
        tuning.verified();
        window.set(tuning);
        if control.paused_since.get().is_none() && !control.cancelled.get() {
            let elapsed = ((js_sys::Date::now() - started - (control.paused_ms.get() - paused_before)) / 1000.0).max(0.1);
            let rate = sent as f64 / elapsed;
            let seconds = ((total - sent) as f64 / rate).ceil() as u64;
            let speed = format!("{:.1}", rate / f64::from(MIB)).replace('.', ",");
            status.set_text_content(Some(&format!(
                "Đã gửi {}% · {speed} MiB/s · còn khoảng {} phút {} giây",
                if total == 0 { 100 } else { (sent * 100) / total },
                seconds / 60,
                seconds % 60,
            )));
        }
    }

    control.ready().await?;
    status.set_text_content(Some("Máy tính đang kiểm tra và lưu tệp…"));
    for index in 0..offers.len() {
        control.ready().await?;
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

async fn hash_file(file: &File, control: &TransferState) -> Result<[u8; 32]> {
    let size = file.size() as u64;
    let mut hash = Sha256::new();
    let mut offset = 0;
    while offset < size {
        control.ready().await?;
        let end = (offset + u64::from(MIB)).min(size);
        let blob = slice(file, offset..end)?;
        hash.update(blob_bytes(&blob).await?);
        offset = end;
    }
    Ok(hash.finalize().into())
}

async fn wait_for_approval(ticket: &str, control: &TransferState) -> Result<Approved> {
    for _ in 0..36 {
        control.check()?;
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

async fn upload_part(file: &File, file_index: usize, index: u64, range: Range<u64>, grant: &str, control: &TransferState, window: &Cell<TransferWindow>) -> Result<u64> {
    let size = range.end - range.start;
    let mut last_error = String::new();
    for delay in RETRY_DELAYS_MS {
        if delay != 0 {
            TimeoutFuture::new(delay).await;
        }
        control.ready().await?;
        match attempt_part(file, file_index, index, range.clone(), grant).await {
            Ok(()) => return Ok(size),
            Err(error) => {
                let mut tuning = window.get();
                tuning.retry();
                window.set(tuning);
                last_error = error;
            }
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
    let offset = if created.headers().get("upload-offset").as_deref() == Some("0") {
        0
    } else {
        chunk_offset(&location, grant, size).await?
    };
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

async fn chunk_offset(location: &str, grant: &str, size: u64) -> Result<u64> {
    let head = Request::get(location).method("HEAD".parse().unwrap())
        .header("Tus-Resumable", PROTOCOL)
        .header("Authorization", grant)
        .send().await.map_err(network)?;
    if !matches!(head.status(), 200 | 204) {
        return Err(http_error(head.status()));
    }
    head.headers().get("upload-offset")
        .and_then(|header| header.parse().ok())
        .filter(|offset| *offset <= size)
        .ok_or_else(|| "Không thể tiếp tục lượt gửi. Hãy quét mã QR mới.".to_owned())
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
