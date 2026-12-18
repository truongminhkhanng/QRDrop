//! Native client for an explicitly shared LAN link.

use std::{io, net::{IpAddr, Ipv4Addr, SocketAddr}, num::NonZeroU32, path::Path, time::Duration};

use axum::body::Bytes;
use cap_std::{ambient_authority, fs::Dir};
use futures_util::{StreamExt, TryStreamExt, stream};
use qrdrop_core::{ChunkLayout, FileOffer, MIB, Manifest, ManifestLimits};
use reqwest::{Client, Response, StatusCode, Url, header};
use serde::Deserialize;
use tokio::sync::watch;

use crate::publish::{Destination, publish_at};

const RANGE_BYTES: NonZeroU32 = NonZeroU32::new(2 * MIB).unwrap();
const PARALLEL_RANGES: usize = 4;
const MAX_FILE: u64 = 64 * 1024 * 1024 * 1024;

pub struct PeerShare {
    client: Client,
    url: Url,
    ticket: String,
    manifest: Manifest,
}

#[derive(Deserialize)]
struct Listing {
    files: Vec<OfferedFile>,
}

#[derive(Deserialize)]
struct OfferedFile {
    name: String,
    bytes: u64,
    sha256: [u8; 32],
}

impl PeerShare {
    pub async fn request_nearby(address: SocketAddr) -> io::Result<Self> {
        if !matches!(address.ip(), IpAddr::V4(ip) if ip.is_private()) || address.port() == 0 {
            return Err(bad("expected a private IPv4 endpoint"));
        }
        let client = local_client()?;
        let origin = format!("http://{address}");
        let response = client.post(format!("{origin}/api/share/request")).send().await.map_err(offline)?;
        if response.status() != StatusCode::CREATED {
            return Err(bad("device is not accepting nearby requests"));
        }
        let ticket = response_secret(response, "ticket").await?;
        for _ in 0..32 {
            let response = client.get(format!("{origin}/api/share/access")).bearer_auth(&ticket)
                .send().await.map_err(offline)?;
            match response.status() {
                StatusCode::OK => {
                    let grant = response_secret(response, "grant").await?;
                    return Self::connect(&format!("{origin}/#share={grant}")).await;
                }
                StatusCode::ACCEPTED => tokio::time::sleep(Duration::from_secs(1)).await,
                _ => return Err(io::Error::new(io::ErrorKind::PermissionDenied, "nearby request expired")),
            }
        }
        Err(io::Error::new(io::ErrorKind::TimedOut, "nearby request expired"))
    }

    pub async fn connect(link: &str) -> io::Result<Self> {
        Self::connect_inner(link, false).await
    }

    pub(crate) async fn connect_inner(link: &str, loopback: bool) -> io::Result<Self> {
        let mut url = Url::parse(link.trim()).map_err(|_| bad("invalid LAN link"))?;
        let ipv4 = url.host_str().and_then(|host| host.parse::<Ipv4Addr>().ok());
        if url.scheme() != "http"
            || !ipv4.is_some_and(|ip| ip.is_private() || loopback && ip.is_loopback())
            || !url.username().is_empty()
            || url.password().is_some()
            || url.path() != "/"
            || url.query().is_some()
        {
            return Err(bad("expected a private IPv4 LAN share"));
        }
        let ticket = url.fragment()
            .and_then(|fragment| fragment.strip_prefix("share="))
            .filter(|token| token.len() == 43 && token.bytes().all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_')))
            .ok_or_else(|| bad("missing share token"))?
            .to_owned();
        url.set_fragment(None);
        let client = local_client()?;
        let listing = client.get(url.join("api/share").map_err(|_| bad("invalid LAN link"))?)
            .bearer_auth(&ticket)
            .send().await.map_err(offline)?;
        if listing.status() != StatusCode::OK {
            return Err(bad("could not open the share"));
        }
        let bytes = read_bounded(listing, u64::from(MIB)).await?;
        let listing: Listing = serde_json::from_slice(&bytes).map_err(|_| bad("invalid shared file list"))?;
        let manifest = Manifest::validate(
            listing.files.into_iter().map(|file| FileOffer {
                path: file.name,
                bytes: file.bytes,
                sha256: file.sha256,
            }).collect(),
            ManifestLimits {
                files: 1_000,
                bytes_per_file: MAX_FILE,
                bytes_per_transfer: MAX_FILE,
                path_bytes: 1024,
            },
        ).map_err(|_| bad("invalid shared file list"))?;
        Ok(Self { client, url, ticket, manifest })
    }

    pub fn files(&self) -> &[FileOffer] {
        self.manifest.files()
    }

    /// Receive a file into a desktop-selected directory.
    pub async fn save(&self, index: usize, directory: &Path) -> io::Result<()> {
        let (_control, paused) = watch::channel(false);
        self.save_with_progress(index, directory, paused, |_, _| {}).await
    }

    pub async fn save_with_progress(
        &self,
        index: usize,
        directory: &Path,
        paused: watch::Receiver<bool>,
        mut progress: impl FnMut(u64, u64),
    ) -> io::Result<()> {
        let file = self.files().get(index).ok_or_else(|| bad("invalid file index"))?;
        let directory = Dir::open_ambient_dir(directory.canonicalize()?, ambient_authority())?;
        let destination = Destination::relative(&directory, Path::new(&file.path))?;
        let mut url = self.url.join(&format!("api/download/{index}")).map_err(|_| bad("invalid LAN link"))?;
        url.query_pairs_mut().append_pair("ticket", &self.ticket);
        let layout = ChunkLayout::new(file.bytes, RANGE_BYTES);
        // Ordered delivery keeps the whole-file SHA-256 streaming while
        // later ranges download concurrently with a fixed memory ceiling.
        let mut received = 0u64;
        let contents = stream::iter(0..layout.count())
            .map(|index| {
                let client = self.client.clone();
                let url = url.clone();
                let paused = paused.clone();
                async move {
                    fetch_range(&client, url, layout.range(index).unwrap(), file.bytes, paused).await
                }
            })
            .buffered(PARALLEL_RANGES)
            .inspect_ok(|bytes| {
                received += bytes.len() as u64;
                progress(received, file.bytes);
            })
            .map_ok(Bytes::from);
        publish_at(contents, file, destination).await
    }
}

async fn fetch_range(
    client: &Client,
    url: Url,
    chunk: std::ops::Range<u64>,
    size: u64,
    mut paused: watch::Receiver<bool>,
) -> io::Result<Vec<u8>> {
    let range = format!("bytes={}-{}", chunk.start, chunk.end - 1);
    let expected = format!("bytes {}-{}/{size}", chunk.start, chunk.end - 1);
    let length = chunk.end - chunk.start;
    for delay in [0, 400, 1_000, 2_500] {
        if delay > 0 {
            tokio::time::sleep(Duration::from_millis(delay)).await;
        }
        paused.wait_for(|paused| !*paused).await
            .map_err(|_| io::Error::new(io::ErrorKind::Interrupted, "download cancelled"))?;
        let Ok(response) = client.get(url.clone()).header(header::RANGE, &range).send().await else {
            continue;
        };
        if response.status() == StatusCode::UNAUTHORIZED || response.status() == StatusCode::FORBIDDEN {
            return Err(io::Error::new(io::ErrorKind::PermissionDenied, "share expired"));
        }
        if response.status() != StatusCode::PARTIAL_CONTENT
            || response.headers().get(header::CONTENT_RANGE).and_then(|value| value.to_str().ok()) != Some(expected.as_str())
            || response.content_length() != Some(length)
        {
            continue;
        }
        if let Ok(bytes) = read_bounded(response, length).await {
            if bytes.len() as u64 == length {
                return Ok(bytes);
            }
        }
    }
    Err(io::Error::new(io::ErrorKind::ConnectionAborted, "could not complete a file range"))
}

async fn read_bounded(mut response: Response, limit: u64) -> io::Result<Vec<u8>> {
    let mut bytes = Vec::new();
    while let Some(chunk) = response.chunk().await.map_err(offline)? {
        if bytes.len() as u64 + chunk.len() as u64 > limit {
            return Err(bad("response exceeded its limit"));
        }
        bytes.extend_from_slice(&chunk);
    }
    Ok(bytes)
}

fn local_client() -> io::Result<Client> {
    Client::builder()
        .no_proxy()
        .redirect(reqwest::redirect::Policy::none())
        .connect_timeout(Duration::from_secs(5))
        .timeout(Duration::from_secs(30))
        .build()
        .map_err(offline)
}

async fn response_secret(response: Response, key: &str) -> io::Result<String> {
    let bytes = read_bounded(response, 2048).await?;
    let json: serde_json::Value = serde_json::from_slice(&bytes).map_err(|_| bad("invalid access response"))?;
    json.get(key).and_then(|value| value.as_str())
        .filter(|value| value.len() == 43 && value.bytes().all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_')))
        .map(str::to_owned)
        .ok_or_else(|| bad("invalid access credential"))
}

fn bad(message: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

fn offline(_: reqwest::Error) -> io::Error {
    io::Error::new(io::ErrorKind::NotConnected, "LAN connection failed")
}
