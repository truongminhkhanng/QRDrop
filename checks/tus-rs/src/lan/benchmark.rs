use std::time::Instant;

use futures_util::{StreamExt, stream};
use qrdrop_core::{ChunkLayout, MIB};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use super::*;

fn param(name: &str, default: u64) -> u64 {
    std::env::var(name).ok().map_or(default, |value| value.parse().expect("numeric benchmark input"))
}

#[tokio::test]
#[ignore = "opt-in TCP benchmark"]
async fn tcp_upload_benchmark() {
    let size = param("QRDROP_BENCH_BYTES", 10 * u64::from(MIB));
    let count = param("QRDROP_BENCH_FILES", 1) as usize;
    let chunk_mib = param("QRDROP_BENCH_CHUNK_MIB", 2) as u32;
    let concurrency = param("QRDROP_BENCH_CONCURRENCY", 4) as usize;
    let profile = TransferProfile::new(chunk_mib * MIB, concurrency).expect("benchmark profile");
    let root = tempfile::tempdir().unwrap();
    let destination = root.path().join("received");
    std::fs::create_dir(&destination).unwrap();
    let server = LanReceiver::bind_profile(
        Ipv4Addr::LOCALHOST, root.path(), true, None, Some(&destination), true, profile,
    ).await.unwrap();
    let base = format!("http://{}", server.address());
    let qr = server.qr_url().await.unwrap();
    let ticket = qr.split_once("#join=").unwrap().1;
    let payload = vec![0xA5; profile.chunk_bytes.get() as usize];
    let mut expected = Sha256::new();
    let mut remaining = size;
    while remaining != 0 {
        let length = remaining.min(payload.len() as u64) as usize;
        expected.update(&payload[..length]);
        remaining -= length as u64;
    }
    let expected: [u8; 32] = expected.finalize().into();
    let manifest: Vec<_> = (0..count)
        .map(|file| json!({"path": format!("fixture-{file}.bin"), "bytes": size, "sha256": expected}))
        .collect();
    let client = reqwest::Client::builder().no_proxy().build().unwrap();
    let started = Instant::now();
    let response = client.post(format!("{base}/api/join")).bearer_auth(ticket)
        .header("Content-Type", "application/json")
        .body(serde_json::to_vec(&manifest).unwrap())
        .send().await.unwrap();
    assert_eq!(response.status(), StatusCode::CREATED);
    let joined: Value = serde_json::from_slice(&response.bytes().await.unwrap()).unwrap();
    server.approve().await.unwrap();
    let response = client.get(format!("{base}/api/status"))
        .bearer_auth(joined["ticket"].as_str().unwrap()).send().await.unwrap();
    assert_eq!(response.status(), StatusCode::OK);
    let info: Value = serde_json::from_slice(&response.bytes().await.unwrap()).unwrap();
    let grant = info["grant"].as_str().unwrap();
    let approved = Instant::now();
    let layout = ChunkLayout::new(size, profile.chunk_bytes);
    let tasks = (0..count).flat_map(|file| (0..layout.count()).map(move |chunk| (file, chunk)));
    stream::iter(tasks)
        .map(|(file, chunk)| {
            let client = &client;
            let base = &base;
            let payload = &payload;
            async move {
                let range = layout.range(chunk).unwrap();
                let length = (range.end - range.start) as usize;
                let created = client.post(format!("{base}/files")).bearer_auth(grant)
                    .header("Tus-Resumable", "1.0.0")
                    .header("QRDrop-File", file.to_string())
                    .header("QRDrop-Chunk", chunk.to_string())
                    .header("Upload-Length", length.to_string()).send().await.unwrap();
                assert_eq!(created.status(), StatusCode::CREATED);
                let path = created.headers()["location"].to_str().unwrap();
                let checksum = format!("sha256 {}", base64::Engine::encode(
                    &base64::engine::general_purpose::STANDARD, Sha256::digest(&payload[..length]),
                ));
                let uploaded = client.patch(format!("{base}{path}")).bearer_auth(grant)
                    .header("Tus-Resumable", "1.0.0")
                    .header("Content-Type", "application/offset+octet-stream")
                    .header("Upload-Offset", "0")
                    .header("Upload-Checksum", checksum)
                    .body(payload[..length].to_vec()).send().await.unwrap();
                assert_eq!(uploaded.status(), StatusCode::NO_CONTENT);
            }
        })
        .buffer_unordered(concurrency)
        .collect::<Vec<_>>().await;
    use crate::publish::timing::{SOURCE, HASH, WRITE};
    for counter in [&SOURCE, &HASH, &WRITE] {
        counter.store(0, Ordering::Relaxed);
    }
    let uploaded = Instant::now();
    for file in 0..count {
        let finished = client.post(format!("{base}/api/finish/{file}"))
            .bearer_auth(grant).send().await.unwrap();
        assert_eq!(finished.status(), StatusCode::NO_CONTENT);
    }
    let finished = Instant::now();
    let seconds = (finished - started).as_secs_f64();
    assert_eq!(server.saved_count(), count);
    let total = size * count as u64;
    println!("QRDROP_BENCH {}", json!({
        "engine":"qrdrop", "bytes":total, "files":count, "chunk_bytes":profile.chunk_bytes.get(),
        "concurrency":concurrency, "seconds":seconds, "mib_per_second":total as f64 / (f64::from(MIB) * seconds),
        "approval_seconds":(approved - started).as_secs_f64(),
        "upload_seconds":(uploaded - approved).as_secs_f64(),
        "source_wait_seconds":SOURCE.load(Ordering::Relaxed) as f64 / 1e9,
        "sha256_seconds":HASH.load(Ordering::Relaxed) as f64 / 1e9,
        "write_and_sync_seconds":WRITE.load(Ordering::Relaxed) as f64 / 1e9,
        "verification_and_save_seconds":(finished - uploaded).as_secs_f64(),
    }));
    server.disable().await.unwrap();
}
