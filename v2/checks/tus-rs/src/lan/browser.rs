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
    browser.visit(&server.qr_url().await.unwrap()).await;
    browser.wait_for("request device approval", "return document.querySelector('#status').textContent.startsWith('Mã kết nối:')").await;
    assert_eq!(browser.script("return document.querySelector('#files').disabled").await, Value::Bool(true));
    assert!(server.active_batch_size().await.is_none());
    let Some(DeviceApproval::Pending { code, .. }) = server.device_approval().await else {
        panic!("the desktop should display the device request");
    };
    assert!(browser.script("return document.querySelector('#status').textContent").await
        .as_str().unwrap().contains(&code));
    browser.script("setTimeout(() => location.reload(), 0); return true").await;
    browser.wait_for("restore device approval", "return document.querySelector('#status').textContent.startsWith('Mã kết nối:')").await;
    assert!(server.decide_device(true).await);
    browser.wait_for("initialize upload page", "return !document.querySelector('#files').disabled").await;
    let watch_reads = "window.fileReads = 0; const read = Blob.prototype.arrayBuffer; \
        Blob.prototype.arrayBuffer = function () { window.fileReads++; return read.call(this); };";
    browser.script(watch_reads).await;
    browser.upload(&upload).await;
    browser.wait_for("add file locally", "return !document.querySelector('#send').disabled").await;
    assert!(server.active_batch_size().await.is_none());
    assert_eq!(browser.script("return window.fileReads").await, json!(0));
    browser.script("Blob.prototype.arrayBuffer = () => new Promise(() => {});").await;
    browser.click("#send").await;
    browser.wait_for("prepare immediately after send", "return document.querySelector('#status').textContent.startsWith('Đang chuẩn bị tệp')").await;
    assert_eq!(server.active_batch_size().await, Some(1));
    assert!(!incoming.join("fixture.dng").exists());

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

    let share = server.prepare_share(vec![upload]).await.unwrap();
    browser.visit(&share).await;
    browser.wait_for("load download list", "return !!document.querySelector('#downloads a')").await;
    browser.click("#downloads a").await;
    let until = Instant::now() + Duration::from_secs(15);
    while !downloaded.join("fixture.dng").is_file() {
        assert!(Instant::now() < until, "browser download did not finish");
        tokio::time::sleep(Duration::from_millis(100)).await;
    }
    assert_eq!(std::fs::read(downloaded.join("fixture.dng")).unwrap(), data);
    browser.close().await;
    server.disable().await.unwrap();
}
