use std::{
    net::Ipv4Addr,
    path::PathBuf,
    sync::{Arc, mpsc::Sender},
    time::Duration,
};

use eframe::egui::Context;
use qrdrop_tus_rs_check::{LanReceiver, PeerShare, PendingManifest, WebAssets};
use tokio::sync::mpsc::UnboundedReceiver;

const WEB: WebAssets = WebAssets {
    module: include_bytes!("../../qrdrop-web/bundle/qrdrop_web.js"),
    wasm: include_bytes!("../../qrdrop-web/bundle/qrdrop_web_bg.wasm"),
};

pub enum Command {
    Enable { address: Ipv4Addr, folder: PathBuf },
    Approve,
    Share { address: Ipv4Addr, files: Vec<PathBuf> },
    Refresh { address: Ipv4Addr, folder: PathBuf },
    OpenPeer(String),
    SavePeer { file: usize, folder: PathBuf },
    CancelPeer,
    Disable,
    Shutdown,
}

pub enum Event {
    Snapshot(Snapshot),
    Ready(Option<&'static str>),
    Shared(Option<String>),
    Peer(Vec<String>),
    PeerDone(&'static str),
}

#[derive(Default)]
pub struct Snapshot {
    pub enabled: bool,
    pub receiving: bool,
    pub qr_url: Option<String>,
    pub pending: Option<PendingManifest>,
    pub approved: bool,
    pub saved: usize,
    pub expected: usize,
}

pub fn run(mut commands: UnboundedReceiver<Command>, events: Sender<Event>, context: Context) {
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build();
    let Ok(runtime) = runtime else {
        let _ = events.send(Event::Ready(Some("Không thể mở QRDrop. Hãy thử mở lại ứng dụng.")));
        context.request_repaint();
        return;
    };
    runtime.block_on(async move {
        let mut running = None;
        let mut approved = false;
        let mut expected = 0;
        let mut peer: Option<Arc<PeerShare>> = None;
        let mut pull: Option<tokio::task::JoinHandle<()>> = None;
        let mut sharing: Option<tokio::task::JoinHandle<()>> = None;
        let mut timer = tokio::time::interval(Duration::from_millis(350));
        loop {
            let message = tokio::select! {
                command = commands.recv() => {
                    match command {
                        Some(Command::Enable { address, folder }) if running.is_none() => {
                            match LanReceiver::enable_with_web(address, &std::env::temp_dir(), WEB, &folder).await {
                                Ok(listener) => { running = Some(listener); approved = false; expected = 0; None }
                                Err(_) => Some("Không thể bật nhận tệp. Kiểm tra mạng nội bộ và thư mục nhận."),
                            }
                        }
                        Some(Command::Approve) => {
                            if let Some(listener) = &running {
                                if let Some(pending) = listener.pending().await {
                                    if listener.approve().await.is_ok() {
                                        approved = true;
                                        expected = pending.files.len();
                                        None
                                    } else {
                                        Some("Yêu cầu đã hết hạn. Hãy bật lại chế độ nhận tệp.")
                                    }
                                } else {
                                    Some("Yêu cầu đã hết hạn. Hãy bật lại chế độ nhận tệp.")
                                }
                            } else {
                                Some("Hãy bật nhận tệp trước.")
                            }
                        }
                        Some(Command::Share { address, files }) => {
                            if running.is_none() {
                                match LanReceiver::enable_sharing(address, &std::env::temp_dir(), WEB).await {
                                    Ok(listener) => { running = Some(listener); approved = false; expected = 0; }
                                    Err(_) => {
                                        let _ = events.send(Event::Shared(None));
                                        context.request_repaint();
                                        continue;
                                    }
                                }
                            }
                            if let Some(listener) = &running {
                                if let Some(previous) = sharing.take() {
                                    previous.abort();
                                }
                                let prepare = listener.prepare_share(files);
                                let events = events.clone();
                                let context = context.clone();
                                sharing = Some(tokio::spawn(async move {
                                    let _ = events.send(Event::Shared(prepare.await.ok()));
                                    context.request_repaint();
                                }));
                            }
                            None
                        }
                        Some(Command::OpenPeer(link)) => {
                            match PeerShare::connect(&link).await {
                                Ok(share) => {
                                    let files = share.files().iter().map(|file| file.path.clone()).collect();
                                    let _ = events.send(Event::Peer(files));
                                    peer = Some(Arc::new(share));
                                    None
                                }
                                Err(_) => {
                                    let _ = events.send(Event::Peer(Vec::new()));
                                    peer = None;
                                    Some("Không mở được liên kết. Kiểm tra mạng nội bộ rồi sao chép lại liên kết.")
                                }
                            }
                        }
                        Some(Command::SavePeer { file, folder }) => {
                            if let Some(share) = peer.clone() {
                                if let Some(previous) = pull.take() {
                                    previous.abort();
                                    let _ = previous.await;
                                }
                                let events = events.clone();
                                let context = context.clone();
                                pull = Some(tokio::spawn(async move {
                                    let message = match share.save(file, &folder).await {
                                        Ok(()) => "Đã lưu tệp trên máy tính.",
                                        Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => {
                                            "Thư mục nhận đã có tệp trùng tên. Hãy chọn thư mục khác."
                                        }
                                        Err(_) => "Chưa lưu được tệp. Kiểm tra kết nối và thư mục nhận rồi thử lại.",
                                    };
                                    let _ = events.send(Event::PeerDone(message));
                                    context.request_repaint();
                                }));
                                continue;
                            } else {
                                let _ = events.send(Event::PeerDone("Hãy mở liên kết chia sẻ trước."));
                                None
                            }
                        }
                        Some(Command::CancelPeer) => {
                            if let Some(task) = pull.take() {
                                task.abort();
                                let _ = task.await;
                            }
                            let _ = events.send(Event::PeerDone("Đã hủy tải tệp."));
                            None
                        }
                        Some(Command::Refresh { address, folder }) => {
                            if let Some(task) = sharing.take() {
                                task.abort();
                                let _ = task.await;
                            }
                            if let Some(listener) = running.take() {
                                let _ = listener.disable().await;
                            }
                            approved = false;
                            expected = 0;
                            match LanReceiver::enable_with_web(address, &std::env::temp_dir(), WEB, &folder).await {
                                Ok(listener) => { running = Some(listener); None }
                                Err(_) => Some("Chưa tạo được mã QR mới. Kiểm tra mạng nội bộ rồi thử lại."),
                            }
                        }
                        Some(Command::Disable) => {
                            if let Some(task) = sharing.take() {
                                task.abort();
                                let _ = task.await;
                            }
                            if let Some(listener) = running.take() {
                                let _ = listener.disable().await;
                            }
                            None
                        }
                        Some(Command::Shutdown) | None => break,
                        Some(Command::Enable { .. }) => None,
                    }
                }
                _ = timer.tick(), if running.is_some() => {
                    send_snapshot(&events, &context, running.as_ref(), approved, expected).await;
                    continue;
                }
            };
            send_snapshot(&events, &context, running.as_ref(), approved, expected).await;
            let _ = events.send(Event::Ready(message));
            context.request_repaint();
        }
        if let Some(task) = pull {
            task.abort();
            let _ = task.await;
        }
        if let Some(task) = sharing {
            task.abort();
            let _ = task.await;
        }
        if let Some(listener) = running {
            let _ = listener.disable().await;
        }
    });
}

async fn send_snapshot(
    events: &Sender<Event>,
    context: &Context,
    running: Option<&LanReceiver>,
    approved: bool,
    expected: usize,
) {
    let mut snapshot = Snapshot::default();
    if let Some(listener) = running {
        snapshot = Snapshot {
            enabled: true,
            receiving: listener.is_receiving(),
            qr_url: listener.qr_url().await,
            pending: listener.pending().await,
            approved,
            saved: listener.saved_count(),
            expected,
        };
    }
    let _ = events.send(Event::Snapshot(snapshot));
    context.request_repaint();
}
