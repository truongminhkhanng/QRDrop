use axum::body::{Body, to_bytes};
use axum::extract::Request;
use axum::http::{Response, StatusCode};
use axum::middleware::{self, Next};
use axum::{Router, response::IntoResponse};
use base64::{Engine, engine::general_purpose::STANDARD};
use sha2::{Digest, Sha256};
use tower::ServiceExt;
use tus_axum::{RouterOptions, TusState, create_router_with_download};
use tus_protocol::{
    Config, NoopHookExecutor, ProtocolHandle, locking::file::FileLocker,
    state::file::FileStateStore, storage::file::FileStorage,
};

const GRANT: &str = "Bearer fixture-approved";

async fn fixture_grant(request: Request, next: Next) -> axum::response::Response {
    if request.headers().get("authorization").and_then(|value| value.to_str().ok()) != Some(GRANT) {
        return StatusCode::UNAUTHORIZED.into_response();
    }
    next.run(request).await
}

async fn request(
    app: &Router,
    method: &str,
    path: &str,
    headers: &[(&str, &str)],
    body: &'static [u8],
    authorized: bool,
) -> Response<Body> {
    let mut request = Request::builder()
        .method(method)
        .uri(path)
        .header("host", "localhost")
        .header("tus-resumable", "1.0.0");
    if authorized {
        request = request.header("authorization", GRANT);
    }
    for (name, value) in headers {
        request = request.header(*name, *value);
    }
    app.clone()
        .oneshot(request.body(Body::from(body)).unwrap())
        .await
        .unwrap()
}

fn location(response: &Response<Body>) -> &str {
    assert_eq!(response.status(), StatusCode::CREATED);
    response.headers()["location"].to_str().unwrap()
}

async fn create_partial(app: &Router) -> String {
    let response = request(
        app,
        "POST",
        "/files",
        &[("upload-concat", "partial"), ("upload-length", "2")],
        b"",
        true,
    )
    .await;
    location(&response).to_owned()
}

async fn patch(
    app: &Router,
    url: &str,
    offset: &str,
    body: &'static [u8],
    checksum_of: &[u8],
) -> Response<Body> {
    let checksum = format!("sha256 {}", STANDARD.encode(Sha256::digest(checksum_of)));
    request(
        app,
        "PATCH",
        url,
        &[
            ("content-type", "application/offset+octet-stream"),
            ("upload-offset", offset),
            ("upload-checksum", &checksum),
        ],
        body,
        true,
    )
    .await
}

async fn fixture(root: &tempfile::TempDir) -> Router {
    let config = Config::all_extensions()
        .with_base_path("/files")
        .with_max_size(1024)
        .with_max_chunk_size(16)
        .with_max_intake_buffer(16);
    let protocol = ProtocolHandle::new(
        config,
        FileStorage::new(root.path().join("storage")).await.unwrap(),
        FileStateStore::new(root.path().join("state")).await.unwrap(),
        FileLocker::new(root.path().join("locks")).await.unwrap(),
        NoopHookExecutor::new(),
    );
    create_router_with_download(TusState::new(protocol), RouterOptions::default())
        .unwrap()
        .layer(middleware::from_fn(fixture_grant))
}

#[tokio::test]
async fn checksum_rejection_leaves_offset_unchanged() {
    let root = tempfile::tempdir().unwrap();
    let app = fixture(&root).await;
    let url = create_partial(&app).await;
    assert_eq!(patch(&app, &url, "0", b"a", b"a").await.status(), 204);
    assert_eq!(patch(&app, &url, "1", b"x", b"b").await.status(), 460);
    let response = request(&app, "HEAD", &url, &[], b"", true).await;
    assert_eq!(response.headers()["upload-offset"], "1");
}

#[tokio::test]
async fn authorized_parts_resume_and_concat_in_manifest_order() {
    let root = tempfile::tempdir().unwrap();
    let app = fixture(&root).await;
    let denied = request(
        &app,
        "POST",
        "/files",
        &[("upload-length", "2")],
        b"",
        false,
    )
    .await;
    assert_eq!(denied.status(), StatusCode::UNAUTHORIZED);

    let first = create_partial(&app).await;
    let second = create_partial(&app).await;

    assert_eq!(patch(&app, &second, "0", b"cd", b"cd").await.status(), 204);
    assert_eq!(patch(&app, &first, "0", b"a", b"a").await.status(), 204);
    assert_eq!(patch(&app, &first, "0", b"a", b"a").await.status(), 409);

    let resume = request(&app, "HEAD", &first, &[], b"", true).await;
    assert!(matches!(resume.status(), StatusCode::OK | StatusCode::NO_CONTENT));
    assert_eq!(resume.headers()["upload-offset"], "1");
    assert_eq!(patch(&app, &first, "1", b"b", b"b").await.status(), 204);

    let concat = format!("final;{first} {second}");
    let created = request(
        &app,
        "POST",
        "/files",
        &[("upload-concat", &concat)],
        b"",
        true,
    )
    .await;
    let download = request(&app, "GET", location(&created), &[], b"", true).await;
    assert_eq!(download.status(), StatusCode::OK);
    assert_eq!(to_bytes(download.into_body(), 4).await.unwrap(), &b"abcd"[..]);
}

#[tokio::test]
async fn oversized_patch_preserves_verified_offset() {
    let root = tempfile::tempdir().unwrap();
    let app = fixture(&root).await;
    let response = request(
        &app,
        "POST",
        "/files",
        &[("upload-length", "32")],
        b"",
        true,
    )
    .await;
    let url = location(&response);
    let oversized = b"00000000000000000";
    assert_eq!(patch(&app, url, "0", oversized, oversized).await.status(), 413);
    let response = request(&app, "HEAD", url, &[], b"", true).await;
    assert_eq!(response.headers()["upload-offset"], "0");
}

#[tokio::test]
async fn receiver_admission_prevents_writes_before_approval_and_after_revocation() {
    use std::{num::NonZeroUsize, sync::Arc, time::Duration};

    use qrdrop_core::{FileOffer, Manifest, ManifestLimits};
    use qrdrop_tus_rs_check::Receiver;

    let root = tempfile::tempdir().unwrap();
    let receiver = Arc::new(Receiver::new(NonZeroUsize::MIN));
    let protocol = ProtocolHandle::new(
        Config::all_extensions().with_base_path("/files"),
        FileStorage::new(root.path().join("storage")).await.unwrap(),
        FileStateStore::new(root.path().join("state")).await.unwrap(),
        FileLocker::new(root.path().join("locks")).await.unwrap(),
        NoopHookExecutor::new(),
    );
    let uploads = create_router_with_download(TusState::new(protocol), RouterOptions::default())
        .unwrap();
    let app = receiver.protect(uploads.clone());
    static FIRST: [u8; 2 * 1024 * 1024] = [23; 2 * 1024 * 1024];
    let mut whole = Sha256::new();
    whole.update(&FIRST[..]);
    whole.update(b"ab");
    let bytes = FIRST.len() as u64 + 2;
    let manifest = Manifest::validate(
        vec![FileOffer {
            path: "sample.dng".into(),
            bytes,
            sha256: whole.finalize().into(),
        }],
        ManifestLimits {
            files: 1,
            bytes_per_file: bytes,
            bytes_per_transfer: bytes,
            path_bytes: 32,
        },
    )
    .unwrap();
    receiver.submit(1, Duration::ZERO, manifest).await.unwrap();

    let unknown_grant = "Bearer AAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAAA";
    let headers = [("upload-length", "2"), ("authorization", unknown_grant)];
    let denied = request(&app, "POST", "/files", &headers, b"", false).await;
    assert_eq!(denied.status(), StatusCode::UNAUTHORIZED);
    assert_eq!(std::fs::read_dir(root.path().join("state")).unwrap().count(), 0);
    assert_eq!(std::fs::read_dir(root.path().join("storage")).unwrap().count(), 0);

    let grant = receiver.approve(1, Duration::ZERO).await.unwrap();
    let bearer = format!("Bearer {grant}");
    let denied = request(&app, "POST", "/files", &headers, b"", false).await;
    assert_eq!(denied.status(), StatusCode::UNAUTHORIZED);
    let wrong = [
        ("upload-length", "3"),
        ("authorization", &bearer),
        ("qrdrop-file", "0"),
        ("qrdrop-chunk", "1"),
    ];
    assert_eq!(
        request(&app, "POST", "/files", &wrong, b"", false).await.status(),
        StatusCode::BAD_REQUEST
    );
    let headers = [
        ("upload-length", "2"),
        ("authorization", &bearer),
        ("qrdrop-file", "0"),
        ("qrdrop-chunk", "1"),
    ];
    let created = request(&app, "POST", "/files", &headers, b"", false).await;
    let url = location(&created);
    let duplicate = request(&app, "POST", "/files", &headers, b"", false).await;
    assert_eq!(location(&duplicate), url);
    let invalid = request(&app, "HEAD", "/files/not-owned", &[("authorization", &bearer)], b"", false).await;
    assert_eq!(invalid.status(), StatusCode::NOT_FOUND);
    let unchecked = request(
        &app,
        "PATCH",
        url,
        &[
            ("authorization", &bearer),
            ("content-type", "application/offset+octet-stream"),
            ("upload-offset", "0"),
        ],
        b"ab",
        false,
    )
    .await;
    assert_eq!(unchecked.status(), StatusCode::BAD_REQUEST);
    let checksum = format!("sha256 {}", STANDARD.encode(Sha256::digest(b"ab")));
    let accepted = request(
        &app,
        "PATCH",
        url,
        &[
            ("authorization", &bearer),
            ("content-type", "application/offset+octet-stream"),
            ("upload-offset", "0"),
            ("upload-checksum", &checksum),
        ],
        b"ab",
        false,
    )
    .await;
    assert_eq!(accepted.status(), StatusCode::NO_CONTENT);
    let destination = root.path().join("received.dng");
    let incomplete = receiver.finish_file(1, 0, &uploads, &destination).await.unwrap_err();
    assert_eq!(incomplete.kind(), std::io::ErrorKind::UnexpectedEof);
    assert!(!destination.exists());

    let length = FIRST.len().to_string();
    let first = request(
        &app,
        "POST",
        "/files",
        &[
            ("authorization", &bearer),
            ("upload-length", &length),
            ("qrdrop-file", "0"),
            ("qrdrop-chunk", "0"),
        ],
        b"",
        false,
    )
    .await;
    let first = location(&first);
    let checksum = format!("sha256 {}", STANDARD.encode(Sha256::digest(&FIRST[..])));
    let patched = request(
        &app,
        "PATCH",
        first,
        &[
            ("authorization", &bearer),
            ("content-type", "application/offset+octet-stream"),
            ("upload-offset", "0"),
            ("upload-checksum", &checksum),
        ],
        &FIRST,
        false,
    )
    .await;
    assert_eq!(patched.status(), StatusCode::NO_CONTENT);
    receiver.finish_file(1, 0, &uploads, &destination).await.unwrap();
    let received = std::fs::read(destination).unwrap();
    assert_eq!(&received[..FIRST.len()], &FIRST);
    assert_eq!(&received[FIRST.len()..], b"ab");
    receiver.revoke().await;

    let denied = request(
        &app,
        "PATCH",
        url,
        &[
            ("authorization", &bearer),
            ("content-type", "application/offset+octet-stream"),
            ("upload-offset", "0"),
        ],
        b"ab",
        false,
    )
    .await;
    assert_eq!(denied.status(), StatusCode::UNAUTHORIZED);
}
