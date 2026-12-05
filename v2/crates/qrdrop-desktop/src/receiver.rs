use std::{
    net::{IpAddr, Ipv4Addr, SocketAddr},
    path::PathBuf,
    sync::{Arc, mpsc::Sender},
    time::Duration,
};

use crate::{discovery::Discovery, settings::{RecentFile, Settings}};
use eframe::egui::Context;
use qrdrop_tus_rs_check::{LanReceiver, PeerShare, PendingManifest, SavedFile, WebAssets};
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
    Browse,
    CheckUpdate,
    RequestNearby(SocketAddr),
    Advertise(SocketAddr),
    StorePeer(Arc<PeerShare>),
    ApproveNearby(IpAddr),
    SavePeer { file: usize, folder: PathBuf },
    CancelPeer,
    Disable,
    Shutdown,
}

pub enum Event {
    Snapshot(Snapshot),
    Ready(Option<&'static str>),
    Shared(Option<(String, SocketAddr)>),
    Devices(Vec<SocketAddr>),
    History(Vec<RecentFile>),
    Update(Result<Option<crate::update::Available>, ()>),
    Peer(Vec<String>),
    PeerOpened(Result<Arc<PeerShare>, ()>),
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
    pub nearby: Option<IpAddr>,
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
        let mut discovery: Option<Discovery> = None;
        let mut nearby_open: Option<tokio::task::JoinHandle<()>> = None;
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
                                let address = listener.address();
                                let prepare = listener.prepare_share(files);
                                let events = events.clone();
                                let context = context.clone();
                                sharing = Some(tokio::spawn(async move {
                                    let _ = events.send(Event::Shared(prepare.await.ok().map(|url| (url, address))));
                                    context.request_repaint();
                                }));
                            }
                            None
                        }
                        Some(Command::Advertise(address)) => {
                            if running.as_ref().is_some_and(|listener| listener.address() == address) {
                                if let Some(discovery) = discovery.as_mut() {
                                    let _ = discovery.announce(address);
                                } else if let Ok(mut service) = Discovery::new() {
                                    let _ = service.announce(address);
                                    discovery = Some(service);
                                }
                            }
                            continue;
                        }
                        Some(Command::CheckUpdate) => {
                            let events = events.clone();
                            let context = context.clone();
                            tokio::spawn(async move {
                                let _ = events.send(Event::Update(crate::update::check().await));
                                context.request_repaint();
                            });
                            continue;
                        }
                        Some(Command::Browse) => {
                            if discovery.is_none() {
                                discovery = Discovery::new().ok();
                            }
                            if discovery.as_mut().is_some_and(|service| service.browse().is_ok()) {
                                Some("Đang tìm thiết bị trong mạng nội bộ…")
                            } else {
                                Some("Chưa tìm được thiết bị. Bạn vẫn có thể mở liên kết gửi.")
                            }
                        }
                        Some(Command::RequestNearby(address)) => {
                            if let Some(task) = nearby_open.take() {
                                task.abort();
                            }
                            let events = events.clone();
                            let context = context.clone();
                            nearby_open = Some(tokio::spawn(async move {
                                let peer = PeerShare::request_nearby(address).await.map(Arc::new).map_err(|_| ());
                                let _ = events.send(Event::PeerOpened(peer));
                                context.request_repaint();
                            }));
                            continue;
                        }
                        Some(Command::StorePeer(share)) => {
                            peer = Some(share);
                            continue;
                        }
                        Some(Command::ApproveNearby(address)) => {
                            if let Some(listener) = &running {
                                if !listener.approve_share_access(address).await {
                                    Some("Yêu cầu tải tệp đã hết hạn.")
                                } else {
                                    None
                                }
                            } else {
                                Some("Phiên chia sẻ đã kết thúc.")
                            }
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
                                        Ok(()) => {
                                            if let Some(file) = share.files().get(file) {
                                                record_saved(&events, vec![SavedFile { path: file.path.clone(), bytes: file.bytes }]);
                                            }
                                            "Đã lưu tệp trên máy tính."
                                        }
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
                            if let Some(discovery) = &mut discovery { discovery.withdraw(); }
                            if let Some(task) = sharing.take() {
                                task.abort();
                                let _ = task.await;
                            }
                            if let Some(listener) = running.take() {
                                if let Ok(saved) = listener.disable_and_collect().await { record_saved(&events, saved); }
                            }
                            approved = false;
                            expected = 0;
                            match LanReceiver::enable_with_web(address, &std::env::temp_dir(), WEB, &folder).await {
                                Ok(listener) => { running = Some(listener); None }
                                Err(_) => Some("Chưa tạo được mã QR mới. Kiểm tra mạng nội bộ rồi thử lại."),
                            }
                        }
                        Some(Command::Disable) => {
                            if let Some(discovery) = &mut discovery { discovery.withdraw(); }
                            if let Some(task) = sharing.take() {
                                task.abort();
                                let _ = task.await;
                            }
                            if let Some(listener) = running.take() {
                                if let Ok(saved) = listener.disable_and_collect().await { record_saved(&events, saved); }
                            }
                            None
                        }
                        Some(Command::Shutdown) | None => break,
                        Some(Command::Enable { .. }) => None,
                    }
                }
                _ = timer.tick(), if running.is_some() || discovery.is_some() => {
                    if let Some(discovery) = &mut discovery {
                        if let Some(listener) = &running {
                            if !listener.has_live_share().await {
                                discovery.withdraw();
                            }
                        }
                        if let Some(devices) = discovery.poll() {
                            let _ = events.send(Event::Devices(devices));
                        }
                    }
                    send_snapshot(&events, &context, running.as_ref(), approved, expected).await;
                    continue;
                }
            };
            send_snapshot(&events, &context, running.as_ref(), approved, expected).await;
            let _ = events.send(Event::Ready(message));
            context.request_repaint();
        }
        if let Some(task) = nearby_open { task.abort(); }
        if let Some(task) = pull {
            task.abort();
            let _ = task.await;
        }
        if let Some(task) = sharing {
            task.abort();
            let _ = task.await;
        }
        if let Some(listener) = running {
            if let Ok(saved) = listener.disable_and_collect().await { record_saved(&events, saved); }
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
        record_saved(events, listener.take_saved_files());
        snapshot = Snapshot {
            enabled: true,
            receiving: listener.is_receiving(),
            qr_url: listener.qr_url().await,
            pending: listener.pending().await,
            approved,
            saved: listener.saved_count(),
            expected,
            nearby: listener.pending_share_access().await,
        };
    }
    let _ = events.send(Event::Snapshot(snapshot));
    context.request_repaint();
}

fn record_saved(events: &Sender<Event>, saved: Vec<SavedFile>) {
    if saved.is_empty() {
        return;
    }
    let entries: Vec<_> = saved.into_iter().map(|file| RecentFile { path: file.path, bytes: file.bytes }).collect();
    if let Ok(recent) = Settings::open().record_files(entries) {
        let _ = events.send(Event::History(recent));
    }
}
