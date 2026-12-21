use std::{
    net::{Ipv4Addr, SocketAddr},
    path::PathBuf,
    sync::{Arc, mpsc::Sender},
    time::Duration,
};

use crate::{discovery::Discovery, settings::{RecentFile, Settings, StagingRoot}};
use eframe::egui::Context;
use qrdrop_tus_rs_check::{DeviceApproval, LanReceiver, NearbyAccess, PeerShare, SavedFile, WebAssets};
use tokio::sync::mpsc::UnboundedReceiver;

const WEB: WebAssets = WebAssets {
    module: include_bytes!("../../qrdrop-web/bundle/qrdrop_web.js"),
    wasm: include_bytes!("../../qrdrop-web/bundle/qrdrop_web_bg.wasm"),
};

pub enum Command {
    Enable { address: Ipv4Addr, folder: PathBuf },
    DecideDevice { generation: u64, accept: bool },
    Share { address: Ipv4Addr, files: Vec<PathBuf> },
    Refresh { address: Ipv4Addr, folder: PathBuf },
    OpenPeer(String),
    Browse,
    CheckUpdate,
    RequestNearby(SocketAddr),
    Advertise(SocketAddr),
    StorePeer(Arc<PeerShare>),
    ApproveNearby(NearbyAccess),
    SavePeer { file: usize, folder: PathBuf },
    PausePeer(bool),
    CancelPeer,
    Disable,
    Shutdown,
}

pub enum Event {
    Snapshot(Snapshot),
    Ready(Option<&'static str>),
    Shared(Result<(String, SocketAddr), &'static str>),
    Devices(Vec<SocketAddr>),
    Update(Result<Option<crate::update::Available>, ()>),
    Peer(Vec<String>),
    PeerOpened(Result<Arc<PeerShare>, ()>),
    PeerDone(&'static str),
    PeerProgress { received: u64, total: u64, bytes_per_second: f64 },
}

#[derive(Default)]
pub struct Snapshot {
    pub enabled: bool,
    pub receiving: bool,
    pub sharing_live: bool,
    pub qr_url: Option<String>,
    pub phones: Vec<PhoneSnapshot>,
    pub nearby: Option<NearbyAccess>,
}

pub struct PhoneSnapshot {
    pub generation: u64,
    pub slot: usize,
    pub device: Option<DeviceApproval>,
    pub saved: usize,
    pub completed: bool,
    pub expected: Option<usize>,
    pub receive_progress: Option<(u64, u64)>,
}

pub fn run(mut commands: UnboundedReceiver<Command>, events: Sender<Event>, context: Context) {
    let runtime = tokio::runtime::Builder::new_current_thread().enable_all().build();
    let Ok(runtime) = runtime else {
        let _ = events.send(Event::Ready(Some("Không thể mở QRDrop. Hãy thử mở lại ứng dụng.")));
        context.request_repaint();
        return;
    };
    let staging = match StagingRoot::open() {
        Ok(staging) => staging,
        Err(_) => {
            let _ = events.send(Event::Ready(Some("Không thể mở dữ liệu tạm. Hãy đóng cửa sổ QRDrop khác rồi thử lại.")));
            context.request_repaint();
            return;
        }
    };
    runtime.block_on(async move {
        let mut running = None;
        let mut generation = 0u64;
        let mut second = None;
        let mut second_generation = 1u64;
        let mut next_attempt = std::time::Instant::now();
        let mut receive_config: Option<(Ipv4Addr, PathBuf)> = None;
        let mut peer: Option<Arc<PeerShare>> = None;
        let mut discovery: Option<Discovery> = None;
        let mut nearby_open: Option<tokio::task::JoinHandle<()>> = None;
        let mut pull: Option<tokio::task::JoinHandle<()>> = None;
        let mut pull_control = None;
        let mut sharing: Option<tokio::task::JoinHandle<()>> = None;
        let mut timer = tokio::time::interval(Duration::from_millis(350));
        loop {
            let message = tokio::select! {
                biased;
                command = commands.recv() => {
                    match command {
                        Some(Command::Enable { address, folder }) if running.is_none() => {
                            match LanReceiver::enable_with_web(address, staging.path(), WEB, &folder).await {
                                Ok(listener) => {
                                    running = Some(listener);
                                    receive_config = Some((address, folder));
                                    generation = generation.wrapping_add(2);
                                    None
                                }
                                Err(_) => Some("Không thể bật nhận tệp. Kiểm tra mạng nội bộ và thư mục nhận."),
                            }
                        }
                        Some(Command::DecideDevice { generation: request, accept }) => {
                            let listener = if request == generation { running.as_ref() } else if request == second_generation { second.as_ref() } else { None };
                            match listener {
                                Some(listener) if listener.decide_device(accept).await => {
                                    (!accept).then_some("Đã từ chối thiết bị.")
                                }
                                _ => Some("Yêu cầu kết nối đã hết hạn."),
                            }
                        }
                        Some(Command::Share { address, files }) => {
                            if running.is_none() {
                                match LanReceiver::enable_sharing(address, staging.path(), WEB).await {
                                    Ok(listener) => { running = Some(listener); }
                                    Err(_) => {
                                        let _ = events.send(Event::Shared(Err(
                                            "Không tạo được liên kết. Kiểm tra kết nối mạng trong Cài đặt.",
                                        )));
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
                                    let result = prepare.await.map(|url| (url, address)).map_err(|error| {
                                        match error.kind() {
                                            std::io::ErrorKind::InvalidInput => "Không thể chia sẻ lựa chọn này. Hãy thử chọn một tệp riêng.",
                                            std::io::ErrorKind::PermissionDenied => "QRDrop không đọc được tệp đã chọn. Hãy kiểm tra quyền truy cập.",
                                            std::io::ErrorKind::NotFound => "Không tìm thấy tệp đã chọn. Hãy chọn lại.",
                                            std::io::ErrorKind::StorageFull => "Không đủ dung lượng để chuẩn bị tệp chia sẻ.",
                                            std::io::ErrorKind::InvalidData => "Tệp đã thay đổi trong lúc chuẩn bị. Hãy chọn lại.",
                                            _ => "Chưa tạo được liên kết tải tệp. Hãy chọn lại tệp để thử lại.",
                                        }
                                    });
                                    let _ = events.send(Event::Shared(result));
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
                                let (control, paused) = tokio::sync::watch::channel(false);
                                pull_control = Some(control);
                                pull = Some(tokio::spawn(async move {
                                    let mut last_update = std::time::Instant::now();
                                    let mut last_received = 0;
                                    let progress = |received, total| {
                                        let elapsed = last_update.elapsed();
                                        if elapsed < Duration::from_millis(250) && received != total {
                                            return;
                                        }
                                        let bytes_per_second = (received - last_received) as f64 / elapsed.as_secs_f64().max(0.001);
                                        last_update = std::time::Instant::now();
                                        last_received = received;
                                        let _ = events.send(Event::PeerProgress { received, total, bytes_per_second });
                                        context.request_repaint();
                                    };
                                    let message = match share.save_with_progress(file, &folder, paused, progress).await {
                                        Ok(()) => {
                                            if let Some(file) = share.files().get(file) {
                                                record_saved(vec![SavedFile { path: file.path.clone(), bytes: file.bytes }]);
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
                        Some(Command::PausePeer(paused)) => {
                            if let Some(control) = &pull_control {
                                let _ = control.send(paused);
                            }
                            continue;
                        }
                        Some(Command::CancelPeer) => {
                            if let Some(task) = pull.take() {
                                task.abort();
                                let _ = task.await;
                            }
                            pull_control = None;
                            let _ = events.send(Event::PeerDone("Đã hủy tải tệp."));
                            None
                        }
                        Some(Command::Refresh { address, folder }) => {
                            close_phone(second.take()).await;
                            next_attempt = std::time::Instant::now();
                            if let Some(discovery) = &mut discovery { discovery.withdraw(); }
                            if let Some(task) = sharing.take() {
                                task.abort();
                                let _ = task.await;
                            }
                            if let Some(listener) = running.take() {
                                if let Ok(saved) = listener.disable_and_collect().await { record_saved(saved); }
                            }
                            match LanReceiver::enable_with_web(address, staging.path(), WEB, &folder).await {
                                Ok(listener) => {
                                    running = Some(listener);
                                    receive_config = Some((address, folder));
                                    generation = generation.wrapping_add(2);
                                    None
                                }
                                Err(_) => {
                                    receive_config = None;
                                    Some("Chưa tạo được mã QR mới. Kiểm tra mạng nội bộ rồi thử lại.")
                                }
                            }
                        }
                        Some(Command::Disable) => {
                            close_phone(second.take()).await;
                            next_attempt = std::time::Instant::now();
                            receive_config = None;
                            if let Some(discovery) = &mut discovery { discovery.withdraw(); }
                            if let Some(task) = sharing.take() {
                                task.abort();
                                let _ = task.await;
                            }
                            if let Some(listener) = running.take() {
                                if let Ok(saved) = listener.disable_and_collect().await { record_saved(saved); }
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
                    let renew = match running.as_ref() {
                        Some(listener) => listener.should_renew_receive().await,
                        None => false,
                    };
                    let staging_is_active = sharing.as_ref().is_some_and(|task| !task.is_finished());
                    if renew && !staging_is_active && std::time::Instant::now() >= next_attempt {
                        if let Some((address, folder)) = receive_config.as_ref() {
                            match LanReceiver::enable_with_web(*address, staging.path(), WEB, folder).await {
                                Ok(listener) => {
                                    close_phone(running.take()).await;
                                    generation = generation.wrapping_add(2);
                                    running = Some(listener);
                                }
                                Err(_) => {
                                    next_attempt = std::time::Instant::now() + Duration::from_secs(5);
                                    let _ = events.send(Event::Ready(Some("Chưa tạo được mã QR mới. Kiểm tra mạng nội bộ rồi bật nhận tệp lại.")));
                                }
                            }
                        }
                    }
                    if let Some(phone) = &second && phone.should_renew_receive().await {
                        close_phone(second.take()).await;
                    }
                    if let Some(primary) = &running
                        && second.is_none() && std::time::Instant::now() >= next_attempt
                    {
                        match primary.invite_second_phone(staging.path(), WEB).await {
                            Ok(None) => {}
                            Ok(Some(phone)) => {
                                second_generation = second_generation.wrapping_add(2);
                                second = Some(phone);
                            }
                            Err(_) => {
                                next_attempt = std::time::Instant::now() + Duration::from_secs(5);
                                let _ = events.send(Event::Ready(Some("Chưa mở được kết nối cho điện thoại thứ hai. QRDrop sẽ thử lại.")));
                            }
                        }
                    }
                    send_snapshot(&events, &context, running.as_ref(), generation, second.as_ref(), second_generation).await;
                    continue;
                }
            };
            send_snapshot(&events, &context, running.as_ref(), generation, second.as_ref(), second_generation).await;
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
        close_phone(second).await;
        if let Some(listener) = running {
            if let Ok(saved) = listener.disable_and_collect().await { record_saved(saved); }
        }
    });
}

async fn send_snapshot(
    events: &Sender<Event>,
    context: &Context,
    running: Option<&LanReceiver>,
    generation: u64,
    second: Option<&LanReceiver>,
    second_generation: u64,
) {
    let mut snapshot = Snapshot::default();
    if let Some(listener) = running {
        snapshot.sharing_live = listener.has_live_share().await;
        snapshot.nearby = listener.pending_share_access().await;
    }
    for (slot, (listener, generation)) in [(running, generation), (second, second_generation)].into_iter().enumerate() {
        let Some(listener) = listener else { continue };
        snapshot.enabled = true;
        if !listener.is_receiving() { continue; }
        snapshot.receiving = true;
        record_saved(listener.take_saved_files());
        if let Some(url) = listener.qr_url().await {
            snapshot.qr_url.get_or_insert(url);
            continue;
        }
        let device = listener.device_approval().await;
        let expected = listener.active_batch_size().await;
        if device.is_some() || expected.is_some() {
            snapshot.phones.push(PhoneSnapshot {
                generation, slot, device, expected,
                saved: listener.saved_count(),
                completed: listener.last_batch_completed().await,
                receive_progress: listener.receive_progress().await,
            });
        }
    }
    let _ = events.send(Event::Snapshot(snapshot));
    context.request_repaint();
}

async fn close_phone(listener: Option<LanReceiver>) {
    if let Some(listener) = listener && let Ok(saved) = listener.disable_and_collect().await {
        record_saved(saved);
    }
}

fn record_saved(saved: Vec<SavedFile>) {
    if saved.is_empty() {
        return;
    }
    let entries: Vec<_> = saved.into_iter().map(|file| RecentFile { path: file.path, bytes: file.bytes }).collect();
    let _ = Settings::open().record_files(entries);
}
