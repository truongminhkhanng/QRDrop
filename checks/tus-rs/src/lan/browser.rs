//! Exercise the browser bundle against a real TCP receiver and ChromeDriver.

use std::{
    net::TcpListener as PortReservation,
    path::PathBuf,
    process::{Child, Command, Stdio},
};

use reqwest::Client;
use serde_json::{Value, json};

use super::*;

struct Driver(Child);

impl Drop for Driver {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

struct Browser {
    _driver: Driver,
    client: Client,
    base: String,
    id: String,
}

impl Browser {
    async fn start(download_dir: &Path) -> Self {
        let socket = PortReservation::bind((Ipv4Addr::LOCALHOST, 0)).unwrap();
        let port = socket.local_addr().unwrap().port();
        drop(socket);
        let driver = std::env::var_os("CHROMEWEBDRIVER")
            .map(PathBuf::from)
            .map_or_else(|| PathBuf::from("chromedriver"), |dir| dir.join("chromedriver"));
        let child = Command::new(driver)
            .args([format!("--port={port}"), "--allowed-ips=127.0.0.1".into(), "--log-level=OFF".into()])
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn().expect("ChromeDriver should be installed");
        let mut browser = Self {
            _driver: Driver(child),
            client: Client::builder().no_proxy().timeout(Duration::from_secs(45)).build().unwrap(),
            base: format!("http://127.0.0.1:{port}"),
            id: String::new(),
        };
        let until = Instant::now() + Duration::from_secs(10);
        loop {
            if browser.client.get(format!("{}/status", browser.base)).send().await.is_ok() {
                break;
            }
            assert!(Instant::now() < until, "ChromeDriver did not start");
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
        let session = browser.post("/session", json!({"capabilities": {"alwaysMatch": {
            "browserName":"chrome",
            "goog:chromeOptions": {
                "args":["--headless=new","--disable-dev-shm-usage","--no-sandbox","--window-size=390,844"],
                "prefs":{"download.default_directory":download_dir,"download.prompt_for_download":false}
            }
        }}})).await;
        browser.id = session["sessionId"].as_str().unwrap().to_owned();
        browser
    }

    async fn post(&self, path: &str, body: Value) -> Value {
        let response = self.client.post(format!("{}{path}", self.base))
            .header("Content-Type", "application/json")
            .body(body.to_string()).send().await.unwrap();
        assert!(response.status().is_success(), "WebDriver command failed with {}", response.status());
        let json: Value = serde_json::from_slice(&response.bytes().await.unwrap()).unwrap();
        json["value"].clone()
    }

    async fn visit(&self, url: &str) {
        self.post(&format!("/session/{}/url", self.id), json!({"url":url})).await;
    }

    async fn script(&self, script: &str) -> Value {
        self.post(&format!("/session/{}/execute/sync", self.id), json!({"script":script,"args":[]})).await
    }

    async fn element(&self, selector: &str) -> String {
        let value = self.post(
            &format!("/session/{}/element", self.id),
            json!({"using":"css selector","value":selector}),
        ).await;
        value["element-6066-11e4-a52e-4f735466cecf"].as_str().unwrap().to_owned()
    }

    async fn upload(&self, file: &Path) {
        let element = self.element("#files").await;
        self.post(&format!("/session/{}/element/{element}/value", self.id), json!({"text":file})).await;
    }

    async fn click(&self, selector: &str) {
        let element = self.element(selector).await;
        self.post(&format!("/session/{}/element/{element}/click", self.id), json!({})).await;
    }

    async fn close(&self) {
        let _ = self.client.delete(format!("{}/session/{}", self.base, self.id)).send().await;
    }

    async fn wait_for(&self, stage: &str, script: &str) {
        let until = Instant::now() + Duration::from_secs(15);
        loop {
            if self.script(script).await == Value::Bool(true) {
                return;
            }
            if Instant::now() >= until {
                let status = self.script("return document.querySelector('#status')?.textContent || ''").await;
                panic!("browser stage {stage} timed out; status: {status}");
            }
            tokio::time::sleep(Duration::from_millis(100)).await;
        }
    }
}

#[tokio::test]
#[ignore = "requires generated browser assets and ChromeDriver"]
async fn wasm_browser_upload_and_download() {
    let bundle = PathBuf::from(std::env::var_os("QRDROP_WEB_BUNDLE").expect("browser bundle path"));
    let assets = WebAssets {
        module: std::fs::read(bundle.join("qrdrop_web.js")).unwrap().leak(),
        wasm: std::fs::read(bundle.join("qrdrop_web_bg.wasm")).unwrap().leak(),
    };
    let workspace = tempfile::tempdir().unwrap();
    let incoming = workspace.path().join("incoming-output");
    let downloaded = workspace.path().join("downloaded");
    std::fs::create_dir(&incoming).unwrap();
    std::fs::create_dir(&downloaded).unwrap();
    let upload = workspace.path().join("fixture.dng");
    let data = vec![0x5A; 2 * 1024 * 1024 + 53];
    std::fs::write(&upload, &data).unwrap();

    let server = LanReceiver::bind(
        Ipv4Addr::LOCALHOST, workspace.path(), true, Some(assets), Some(&incoming), true,
    ).await.unwrap();
    let browser = Browser::start(&downloaded).await;
    browser.post(&format!("/session/{}/goog/cdp/execute", browser.id), json!({
        "cmd":"Emulation.setDeviceMetricsOverride",
        "params":{"width":320,"height":640,"deviceScaleFactor":1,"mobile":true}
    })).await;
    browser.visit(&server.qr_url().await.unwrap()).await;
    browser.wait_for("request device approval", "return /^\\d{4}$/.test(document.querySelector('#pair-code')?.textContent) && !document.querySelector('#pairing').hidden").await;
    assert_eq!(browser.script("return document.querySelector('#files').disabled").await, Value::Bool(true));
    assert_eq!(browser.script("return document.querySelector('header img').naturalWidth").await, json!(256));
    assert!(server.active_batch_size().await.is_none());
    let Some(DeviceApproval::Pending { code, .. }) = server.device_approval().await else {
        panic!("the desktop should display the device request");
    };
    assert_eq!(browser.script("return document.querySelector('#pair-code').textContent").await, json!(code));
    assert_eq!(browser.script("return innerWidth === 320 && document.documentElement.scrollWidth <= 320 && document.querySelector('#pickers').hidden").await, json!(true));
    browser.script("setTimeout(() => location.reload(), 0); return true").await;
    browser.wait_for("restore device approval", "return /^\\d{4}$/.test(document.querySelector('#pair-code')?.textContent) && !document.querySelector('#pairing').hidden").await;
    assert!(server.decide_device(true).await);
    browser.wait_for("initialize upload page", "return !document.querySelector('#files').disabled").await;
    let watch_reads = "window.fileReads = 0; const read = Blob.prototype.arrayBuffer; \
        Blob.prototype.arrayBuffer = function () { window.fileReads++; return read.call(this); };";
    browser.script(watch_reads).await;
    browser.upload(&upload).await;
    browser.wait_for("add file locally", "return !document.querySelector('#send').disabled").await;
    assert!(server.active_batch_size().await.is_none());
    assert_eq!(browser.script("return window.fileReads").await, json!(0));
    browser.script(r#"
        const timer = window.setTimeout.bind(window);
        window.setTimeout = (cb, ms, ...args) => timer(cb, ms === 30000 ? 800 : ms, ...args);
        Blob.prototype.arrayBuffer = () => new Promise(() => {});
    "#).await;
    browser.click("#send").await;
    browser.wait_for("prepare immediately after send", "return document.querySelector('#status').textContent.startsWith('Đang chuẩn bị tệp')").await;
    assert_eq!(server.active_batch_size().await, Some(1));
    assert!(!incoming.join("fixture.dng").exists());
    browser.wait_for("offer resume after a stalled file read", "return document.querySelector('#status').textContent.includes('Chưa đọc được tệp') && !document.querySelector('#send').disabled && document.querySelector('#send').textContent === 'Gửi tiếp'").await;

    browser.script("setTimeout(() => location.reload(), 0); return true").await;
    browser.wait_for("restore active transfer after reload", "return document.querySelector('#status').textContent.startsWith('Chọn lại đúng')").await;
    browser.script(watch_reads).await;
    browser.upload(&upload).await;
    browser.click("#send").await;
    browser.wait_for("verify and save upload", "return document.querySelector('#status').textContent.startsWith('Đã lưu tất cả tệp')").await;
    assert_eq!(browser.script("return window.fileReads > 0").await, Value::Bool(true));
    assert_eq!(std::fs::read(incoming.join("fixture.dng")).unwrap(), data);

    let second = workspace.path().join("second.dng");
    std::fs::write(&second, b"second batch").unwrap();
    browser.upload(&second).await;
    browser.click("#send").await;
    browser.wait_for("send a second batch without a new QR", "return document.querySelector('#status').textContent.startsWith('Đã lưu tất cả tệp')").await;
    assert_eq!(std::fs::read(incoming.join("second.dng")).unwrap(), b"second batch");
    assert!(server.active_batch_size().await.is_none());

    browser.script(r#"
        const selection = new DataTransfer();
        for (let i = 0; i < 50; ++i) {
            selection.items.add(new File([String(i)], 'photo-' + i + '.jpg'));
        }
        const input = document.querySelector('#files');
        input.files = selection.files;
        input.dispatchEvent(new Event('change'));
        const send = window.fetch.bind(window);
        window.patched = new Set();
        window.duplicate = false;
        window.offline = false;
        window.interrupt = true;
        window.spaceWarning = true;
        window.dropJoin = true;
        window.holdAlbum = true;
        window.queuedJoins = [];
        window.fetch = async request => {
            const path = new URL(request.url).pathname;
            if (path === '/api/join') {
                const [first] = await request.clone().json();
                if (first.path.startsWith('queued-')) window.queuedJoins.push(first.path);
            }
            if (path === '/api/join' && window.spaceWarning) {
                window.spaceWarning = false;
                return new Response(null, {status: 507});
            }
            if (window.offline) throw new TypeError('offline');
            if (path === '/api/complete' && window.holdAlbum) {
                window.holdAlbum = false;
                await new Promise(resolve => { window.confirmSave = resolve; });
            }
            const response = await send(request);
            if (path === '/api/join' && response.status === 201 && window.dropJoin) {
                window.dropJoin = false;
                throw new TypeError('join response lost');
            }
            if (request.method === 'PATCH' && response.status === 204) {
                if (window.patched.has(path)) window.duplicate = true;
                window.patched.add(path);
                if (window.interrupt) window.offline = true;
            }
            return response;
        };
    "#).await;
    browser.click("#send").await;
    browser.wait_for("retain selection after storage warning", "return document.querySelector('#status').textContent.includes('dung lượng') && !document.querySelector('#send').disabled").await;
    browser.click("#send").await;
    browser.wait_for("recover lost join response", "return !window.dropJoin && !document.querySelector('#send').disabled && document.querySelector('#send').textContent === 'Gửi tiếp'").await;
    browser.click("#send").await;
    browser.wait_for("retain 50 files after exhausted retries", "return window.offline && !document.querySelector('#send').disabled && document.querySelector('#send').textContent === 'Gửi tiếp' && document.querySelector('#queue-info').textContent.includes('50 tệp')").await;
    assert_eq!(browser.script("return window.patched.size > 0 && window.patched.size < 50").await, json!(true));
    let queued_one = workspace.path().join("queued-one.txt");
    std::fs::write(&queued_one, b"after the album").unwrap();
    browser.upload(&queued_one).await;
    browser.click("#enqueue").await;
    assert_eq!(browser.script("return document.querySelector('#queue-info').textContent.includes('1 lượt gửi, 1 tệp') && window.queuedJoins.length === 0").await, json!(true));
    browser.script("window.offline = false; window.interrupt = false").await;
    browser.click("#send").await;
    browser.wait_for("await receiver confirmation", "return !!window.confirmSave && document.querySelector('#status').textContent.includes('đang kiểm tra và lưu')").await;
    let queued_two = workspace.path().join("queued-two.txt");
    std::fs::write(&queued_two, b"last batch").unwrap();
    browser.upload(&queued_two).await;
    browser.click("#enqueue").await;
    assert_eq!(browser.script("return document.querySelector('#queue-info').textContent").await, json!("Đang chờ: 2 lượt gửi, 2 tệp."));
    assert_eq!(browser.script("return [window.queuedJoins.length, window.patched.size, window.duplicate, document.documentElement.scrollWidth]").await,
        json!([0, 50, false, 320]));
    browser.script("window.confirmSave()").await;
    browser.wait_for("resume album in one click", "return document.querySelector('#status').textContent.startsWith('Đã lưu tất cả tệp')").await;
    assert_eq!(browser.script("return window.queuedJoins").await, json!(["queued-one.txt", "queued-two.txt"]));
    assert_eq!(browser.script("return document.querySelector('#queue-info').textContent === '' && !window.duplicate").await, json!(true));
    assert_eq!(std::fs::read(incoming.join("queued-one.txt")).unwrap(), b"after the album");
    assert_eq!(std::fs::read(incoming.join("queued-two.txt")).unwrap(), b"last batch");
    for i in 0..50 {
        assert_eq!(std::fs::read_to_string(incoming.join(format!("photo-{i}.jpg"))).unwrap(), i.to_string());
    }
    assert_eq!(std::fs::read_dir(&incoming).unwrap().count(), 54);

    browser.script("setTimeout(() => location.reload(), 0)").await;
    browser.wait_for("open a fresh upload page", "return !document.querySelector('#files').disabled").await;
    let large = workspace.path().join("large.bin");
    let large_data: Vec<_> = (0..40 * 1024 * 1024).map(|n| (n % 251) as u8).collect();
    std::fs::write(&large, &large_data).unwrap();
    browser.script(r#"
        const send = window.fetch.bind(window);
        const timer = window.setTimeout.bind(window);
        window.setTimeout = (cb, ms, ...args) => timer(cb, ms === 30000 ? 800 : ms, ...args);
        const written = new Set();
        window.uploadFault = { blocked: false, aborts: 0, duplicate: false, slowPath: null, partial: false };
        const fault = window.uploadFault;
        function hang(request) {
            return new Promise((_, reject) => {
                const aborted = () => { fault.aborts++; reject(new DOMException('aborted', 'AbortError')); };
                if (request.signal.aborted) aborted();
                else request.signal.addEventListener('abort', aborted, {once:true});
            });
        }
        window.fetch = async request => {
            const path = new URL(request.url).pathname;
            if (fault.blocked && path === '/files') return hang(request);
            if (fault.slowPath === 'next' && request.method === 'PATCH') fault.slowPath = path;
            if (request.method === 'PATCH' && path === fault.slowPath) {
                const bytes = await request.clone().arrayBuffer();
                if (bytes.byteLength > 1024 * 1024) return new Response(null, {status:408});
            }
            const response = await send(request);
            if (request.method === 'PATCH' && response.status === 204) {
                const offset = request.headers.get('Upload-Offset');
                const part = path + ':' + offset;
                if (written.has(part)) fault.duplicate = true;
                written.add(part);
                if (path === fault.slowPath && Number(offset) > 0) fault.partial = true;
                if (written.size === 1) fault.blocked = true;
                else if (fault.blocked) return hang(request);
            }
            return response;
        };
    "#).await;
    browser.upload(&large).await;
    browser.click("#send").await;
    browser.wait_for("stall after the first 2 MiB", "return window.uploadFault.blocked && document.querySelector('#progress').textContent.startsWith('Đã gửi 5%')").await;
    browser.wait_for("offer resume after unresponsive requests", "return !document.querySelector('#send').disabled && document.querySelector('#send').textContent === 'Gửi tiếp'").await;
    assert_eq!(browser.script("return window.uploadFault.aborts > 0").await, json!(true));
    browser.script("window.uploadFault.blocked = false; window.uploadFault.slowPath = 'next'").await;
    browser.click("#send").await;
    browser.wait_for("finish interrupted disk-backed file", "return document.querySelector('#status').textContent.startsWith('Đã lưu tất cả tệp')").await;
    assert_eq!(browser.script("return window.uploadFault.partial && !window.uploadFault.duplicate").await, json!(true));
    assert_eq!(std::fs::read(incoming.join("large.bin")).unwrap(), large_data);

    let album = workspace.path().join("thư-mục");
    std::fs::create_dir(&album).unwrap();
    std::fs::write(album.join("ảnh.txt"), b"contents").unwrap();
    let share = server.prepare_share(vec![upload, album]).await.unwrap();
    browser.visit(&share).await;
    browser.wait_for("load download list", "return !!document.querySelector('#downloads a')").await;
    browser.click("#downloads a").await;
    let until = Instant::now() + Duration::from_secs(15);
    while !downloaded.join("fixture.dng").is_file() {
        assert!(Instant::now() < until, "browser download did not finish");
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert_eq!(std::fs::read(downloaded.join("fixture.dng")).unwrap(), data);
    browser.click("#download-all").await;
    let until = Instant::now() + Duration::from_secs(15);
    let archive = downloaded.join("QRDrop.zip");
    while !archive.exists() {
        assert!(Instant::now() < until, "ZIP download did not finish");
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    let mut zip = zip::ZipArchive::new(std::fs::File::open(archive).unwrap()).unwrap();
    assert_eq!(zip.len(), 2);
    use std::io::Read;
    let mut contents = Vec::new();
    zip.by_name("fixture.dng").unwrap().read_to_end(&mut contents).unwrap();
    assert_eq!(contents, data);
    contents.clear();
    zip.by_name("thư-mục/ảnh.txt").unwrap().read_to_end(&mut contents).unwrap();
    assert_eq!(contents, b"contents");
    browser.close().await;
    server.disable().await.unwrap();
}
