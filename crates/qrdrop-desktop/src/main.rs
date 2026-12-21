#![cfg_attr(all(target_os = "windows", not(debug_assertions)), windows_subsystem = "windows")]

mod discovery;
mod folder;
mod receiver;
mod settings;
mod update;

use std::{net::{Ipv4Addr, SocketAddr}, path::PathBuf, thread::JoinHandle};

use eframe::egui::{self, ColorImage, TextureHandle};
use qrcode::{QrCode, types::Color};
use qrdrop_tus_rs_check::DeviceApproval;
use receiver::{Command, Event, Snapshot};
use settings::{Settings, WindowSize};
use tokio::sync::mpsc;

fn main() -> eframe::Result {
    if std::env::args_os().nth(1).is_some_and(|argument| argument == "--version") {
        println!("QRDrop {}", env!("CARGO_PKG_VERSION"));
        return Ok(());
    }
    let icon = eframe::icon_data::from_png_bytes(include_bytes!("../assets/icon-256.png"))
        .expect("QRDrop application icon must be a valid PNG");
    let logo = ColorImage::from_rgba_unmultiplied([icon.width as usize, icon.height as usize], &icon.rgba);
    let settings = Settings::open();
    let window_size = settings.window_size();
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size(window_size.dimensions())
            .with_min_inner_size([420.0, 520.0])
            .with_icon(icon),
        ..Default::default()
    };
    eframe::run_native(
        "QRDrop",
        options,
        Box::new(move |context| {
            context.egui_ctx.set_fonts(desktop_fonts());
            Ok(Box::new(Desktop::new(&context.egui_ctx, settings, window_size, logo)))
        }),
    )
}

fn desktop_fonts() -> egui::FontDefinitions {
    const NOTO_SANS: &str = "Noto Sans";
    let mut fonts = egui::FontDefinitions::default();
    fonts.font_data.insert(
        NOTO_SANS.to_owned(),
        egui::FontData::from_static(include_bytes!("../assets/NotoSans-Regular.ttf")).into(),
    );
    fonts
        .families
        .entry(egui::FontFamily::Proportional)
        .or_default()
        .insert(0, NOTO_SANS.to_owned());
    fonts
}

struct Desktop {
    logo: TextureHandle,
    addresses: Vec<Ipv4Addr>,
    address: Option<Ipv4Addr>,
    folder: Option<PathBuf>,
    settings: Settings,
    window_size: WindowSize,
    settings_open: bool,
    checking_update: bool,
    update_status: Option<Result<Option<update::Available>, ()>>,
    default_folder: Option<PathBuf>,
    snapshot: Snapshot,
    receive_started: std::collections::HashMap<u64, std::time::Instant>,
    qr: Option<TextureHandle>,
    qr_url: Option<String>,
    share_qr: Option<TextureHandle>,
    share_url: Option<String>,
    peer_link: String,
    peer_files: Vec<String>,
    devices: Vec<SocketAddr>,
    downloading: bool,
    download_paused: bool,
    download_progress: Option<(u64, u64, f64)>,
    sharing: bool,
    busy: bool,
    message: Option<&'static str>,
    commands: mpsc::UnboundedSender<Command>,
    events: std::sync::mpsc::Receiver<Event>,
    worker: Option<JoinHandle<()>>,
}

impl Desktop {
    fn new(context: &egui::Context, settings: Settings, window_size: WindowSize, logo: ColorImage) -> Self {
        let logo = context.load_texture("app-logo", logo, egui::TextureOptions::LINEAR);
        let addresses = lan_addresses();
        let default_folder = settings.default_folder();
        let (commands, command_rx) = mpsc::unbounded_channel();
        let (event_tx, events) = std::sync::mpsc::channel();
        let context = context.clone();
        let worker = std::thread::spawn(move || receiver::run(command_rx, event_tx, context));
        Self {
            logo,
            address: addresses.first().copied(),
            addresses,
            folder: default_folder.clone(),
            settings,
            window_size,
            settings_open: false,
            checking_update: false,
            update_status: None,
            default_folder,
            snapshot: Snapshot::default(),
            receive_started: Default::default(),
            qr: None,
            qr_url: None,
            share_qr: None,
            share_url: None,
            peer_link: String::new(),
            peer_files: Vec::new(),
            devices: Vec::new(),
            downloading: false,
            download_paused: false,
            download_progress: None,
            sharing: false,
            busy: false,
            message: None,
            commands,
            events,
            worker: Some(worker),
        }
    }

    fn request(&mut self, command: Command) {
        self.message = None;
        self.busy = self.commands.send(command).is_ok();
        if !self.busy {
            self.message = Some("QRDrop không phản hồi. Hãy đóng rồi mở lại ứng dụng.");
        }
    }

    fn start_share(&mut self, files: Vec<PathBuf>) {
        if let Some(address) = self.address.filter(|_| !self.sharing && !self.busy) {
            self.message = None;
            self.sharing = self.commands.send(Command::Share { address, files }).is_ok();
        } else {
            self.message = Some("Chưa thể chia sẻ. Kiểm tra kết nối mạng hoặc chờ lượt gửi hiện tại.");
        }
    }

    fn receive_events(&mut self, context: &egui::Context) {
        while let Ok(event) = self.events.try_recv() {
            match event {
                Event::Snapshot(snapshot) => {
                    self.receive_started.retain(|id, _| snapshot.phones.iter().any(|phone| phone.generation == *id && phone.receive_progress.is_some()));
                    for phone in &snapshot.phones {
                        if phone.receive_progress.is_some() {
                            self.receive_started.entry(phone.generation).or_insert_with(std::time::Instant::now);
                        }
                    }
                    if snapshot.qr_url != self.qr_url {
                        self.qr = snapshot.qr_url.as_deref().and_then(|url| qr_texture(context, url));
                        self.qr_url.clone_from(&snapshot.qr_url);
                    }
                    if !snapshot.sharing_live && !self.sharing {
                        self.share_qr = None;
                        self.share_url = None;
                    }
                    if !snapshot.enabled {
                        if self.snapshot.receiving {
                            self.folder.clone_from(&self.default_folder);
                        }
                        self.share_qr = None;
                        self.share_url = None;
                        self.sharing = false;
                    }
                    self.snapshot = snapshot;
                }
                Event::Shared(result) => {
                    self.sharing = false;
                    match result {
                        Ok((url, address)) => {
                            self.share_qr = qr_texture(context, &url);
                            self.share_url = Some(url);
                            let _ = self.commands.send(Command::Advertise(address));
                        }
                        Err(message) => self.message = Some(message),
                    }
                }
                Event::Devices(devices) => self.devices = devices,
                Event::Update(result) => {
                    self.checking_update = false;
                    self.update_status = Some(result);
                }

                Event::PeerOpened(result) => {
                    self.busy = false;
                    match result {
                        Ok(peer) => {
                            self.peer_files = peer.files().iter().map(|file| file.path.clone()).collect();
                            self.message = Some("Chọn tệp cần lưu.");
                            let _ = self.commands.send(Command::StorePeer(peer));
                        }
                        Err(()) => {
                            self.peer_files.clear();
                            self.message = Some("Chưa được phép tải tệp. Kiểm tra máy gửi rồi thử lại.");
                        }
                    }
                }
                Event::Peer(files) => self.peer_files = files,
                Event::PeerProgress { received, total, bytes_per_second } => {
                    if self.downloading {
                        self.download_progress = Some((received, total, bytes_per_second));
                    }
                }
                Event::PeerDone(message) => {
                    self.downloading = false;
                    self.download_paused = false;
                    self.download_progress = None;
                    self.busy = false;
                    self.message = Some(message);
                }

                Event::Ready(message) => {
                    self.message = message;
                    self.busy = false;
                }
            }
        }
    }
}

impl eframe::App for Desktop {
    fn update(&mut self, context: &egui::Context, _frame: &mut eframe::Frame) {
        self.receive_events(context);
        let dropped: Vec<_> = context.input(|input| {
            input.raw.dropped_files.iter().filter_map(|file| file.path.clone()).collect()
        });
        if !dropped.is_empty() {
            self.start_share(dropped);
        }
        let green = egui::Color32::from_rgb(24, 91, 60);
        egui::TopBottomPanel::bottom("actions").show(context, |ui| {
            ui.add_space(8.0);
            if let Some(message) = self.message {
                ui.label(message);
            }
            ui.horizontal_wrapped(|ui| {
                if ui.button("Cài đặt").clicked() {
                    self.settings_open = true;
                }
            });
            ui.add_space(8.0);
        });

        egui::CentralPanel::default().show(context, |ui| {
            ui.horizontal(|ui| {
                ui.image((self.logo.id(), egui::vec2(40.0, 40.0)));
                ui.vertical(|ui| {
                    ui.heading("QRDrop");
                    ui.label("Mạng nội bộ");
                });
            });
            ui.add_space(10.0);
            egui::ScrollArea::vertical().show(ui, |ui| {
                egui::Frame::group(ui.style()).show(ui, |ui| {
                    ui.heading("Nhận tệp");
                    ui.vertical_centered(|ui| {
                        if self.snapshot.receiving {
                            let mut decision = None;
                            for phone in &self.snapshot.phones {
                                ui.strong(format!("Điện thoại {}", phone.slot + 1));
                                if let Some(DeviceApproval::Pending { peer, code, time_left }) = &phone.device {
                                    ui.heading("Cho phép thiết bị kết nối?");
                                    ui.label(format!("Địa chỉ mạng: {peer}"));
                                    ui.label("Mã kết nối");
                                    ui.label(egui::RichText::new(code).size(38.0).strong());
                                    ui.label(format!("Kiểm tra mã khớp trước khi duyệt. Còn {} giây.", time_left.as_secs() + 1));
                                    ui.horizontal_wrapped(|ui| {
                                        for (label, accept) in [("Từ chối", false), ("Cho phép kết nối", true)] {
                                            if ui.add_enabled(!self.busy, egui::Button::new(label)).clicked() {
                                                decision = Some(Command::DecideDevice { generation: phone.generation, accept });
                                            }
                                        }
                                    });
                                } else if let Some(expected) = phone.expected {
                                    ui.heading(match phone.receive_progress {
                                        None => "Thiết bị đang chuẩn bị tệp",
                                        Some((received, total)) if received == total => "Đang kiểm tra và lưu tệp…",
                                        Some(_) => "Đang nhận tệp",
                                    });
                                    ui.label(format!("Đã lưu {} / {} tệp.", phone.saved, expected));
                                    if let Some((received, total)) = phone.receive_progress.filter(|(_, total)| *total > 0) {
                                        ui.add(egui::ProgressBar::new(received as f32 / total as f32).show_percentage());
                                        if received < total && received > 0 && let Some(start) = self.receive_started.get(&phone.generation) {
                                            let speed = received as f64 / start.elapsed().as_secs_f64().max(0.001);
                                            let seconds = ((total - received) as f64 / speed).ceil() as u64;
                                            ui.label(format!("{:.1} MB/s · Còn khoảng {seconds} giây", speed / 1_000_000.0));
                                        }
                                    }
                                } else if matches!(phone.device, Some(DeviceApproval::Approved)) {
                                    ui.heading(if phone.completed { "Đã lưu tất cả tệp trên máy tính" } else { "Thiết bị đã được duyệt" });
                                    ui.label("Bạn có thể gửi thêm tệp từ thiết bị đã duyệt.");
                                }
                            }
                            if let Some(command) = decision { self.request(command); }
                            if let Some(qr) = &self.qr {
                                ui.heading(if self.snapshot.phones.is_empty() { "Quét mã QR để gửi tệp" } else { "Quét mã bằng điện thoại thứ hai" });
                                ui.image((qr.id(), egui::vec2(240.0, 240.0)));
                                if let Some(url) = &self.qr_url {
                                    if ui.button("Sao chép liên kết nhận tệp").clicked() {
                                        context.copy_text(url.clone());
                                        self.message = Some("Đã sao chép liên kết nhận tệp.");
                                    }
                                }
                                ui.label("Quét QR hoặc mở liên kết trên thiết bị cùng mạng.");
                            } else if self.snapshot.phones.is_empty() {
                                ui.heading("Mã QR đã hết hạn");
                                ui.label("Đang chờ mã mới. Bạn có thể chọn Làm mới QR.");
                            }
                        } else {
                            ui.heading("Đang tắt nhận tệp");
                            ui.label(if self.snapshot.enabled {
                                "Dừng chia sẻ tệp để bật nhận."
                            } else { "Bật nhận tệp để tạo mã QR và liên kết nhận." });
                        }
                        ui.add_space(8.0);
                    });
                    ui.horizontal_wrapped(|ui| {
                        if self.snapshot.receiving {
                            let text = if self.snapshot.sharing_live { "Dừng nhận và chia sẻ" } else { "Tắt nhận tệp" };
                            if ui.add_enabled(!self.busy, egui::Button::new(text)).clicked() {
                                self.request(Command::Disable);
                            }
                        } else {
                            let ready = !self.snapshot.enabled && self.address.is_some()
                                && self.folder.as_ref().is_some_and(|path| path.is_dir())
                                && !self.busy;
                            let receive = egui::Button::new(egui::RichText::new("Bật nhận tệp").color(egui::Color32::WHITE))
                                .fill(green);
                            if ui.add_enabled(ready, receive).clicked() {
                                if let (Some(address), Some(folder)) = (self.address, self.folder.clone()) {
                                    self.request(Command::Enable { address, folder });
                                }
                            }
                        }
                        if ui.add_enabled(!self.busy && self.snapshot.receiving && self.snapshot.phones.iter().all(|phone| phone.expected.is_none()) && !self.snapshot.sharing_live && !self.sharing, egui::Button::new("Làm mới QR nhận")).clicked() {
                            if let (Some(address), Some(folder)) = (self.address, self.folder.clone()) {
                                self.request(Command::Refresh { address, folder });
                            }
                        }
                        if ui.add_enabled(self.folder.is_some(), egui::Button::new("Mở thư mục nhận")).clicked()
                            && let Some(path) = &self.folder
                        {
                            self.message = folder::open(path).err().map(|_| {
                                "Không mở được thư mục nhận. Kiểm tra thư mục hoặc chọn thư mục khác."
                            });
                        }
                    });
                    ui.label("Thư mục nhận phiên này");
                    ui.horizontal(|ui| {
                        if ui.add_enabled(!self.snapshot.receiving && !self.busy, egui::Button::new("Chọn thư mục cho phiên này")).clicked() {
                            if let Some(folder) = choose_folder(self.folder.as_deref()) {
                                self.folder = Some(folder);
                                self.message = None;
                            }
                        }
                        folder_label(ui, self.folder.as_deref());
                    });
                    if self.folder.as_ref().is_some_and(|path| !path.is_dir()) {
                        ui.label("Thư mục nhận không còn khả dụng. Hãy chọn thư mục khác.");
                    }
                });
                ui.add_space(12.0);
                egui::Frame::group(ui.style()).show(ui, |ui| {
                    ui.heading("Gửi tệp");
                    ui.horizontal_wrapped(|ui| {
                        if self.snapshot.enabled && !self.snapshot.receiving
                            && ui.add_enabled(!self.busy, egui::Button::new("Dừng chia sẻ")).clicked() {
                            self.request(Command::Disable);
                        }
                        if ui.add_enabled(self.address.is_some() && !self.sharing && !self.busy, egui::Button::new("Chọn tệp để gửi")).clicked() {
                            if let Some(files) = rfd::FileDialog::new().pick_files() {
                                self.start_share(files);
                            }
                        }
                        if ui.add_enabled(self.address.is_some() && !self.sharing && !self.busy, egui::Button::new("Chọn thư mục để gửi")).clicked() {
                            if let Some(folder) = rfd::FileDialog::new().pick_folder() {
                                self.start_share(vec![folder]);
                            }
                        }
                    });
                    if self.address.is_none() {
                        ui.label("Chưa có kết nối mạng nội bộ. Kiểm tra kết nối trong Cài đặt.");
                    }
                    if self.sharing {
                        ui.label("Đang chuẩn bị tệp để gửi…");
                    }
                    if let Some(url) = &self.share_url {
                        ui.strong("Tệp đang chia sẻ");
                        if ui.button("Sao chép liên kết tải tệp").clicked() {
                            context.copy_text(url.clone());
                            self.message = Some("Đã sao chép liên kết tải tệp.");
                        }
                        ui.label("Quét mã QR hoặc mở liên kết để tải tệp từ máy tính này.");
                        if let Some(qr) = &self.share_qr {
                            ui.image((qr.id(), egui::vec2(210.0, 210.0)));
                        }
                    }
                    if let Some(access) = self.snapshot.nearby.clone() {
                        ui.label(format!("Thiết bị {} muốn tải tệp đang chia sẻ.", access.peer));
                        if ui.add_enabled(!self.busy, egui::Button::new("Cho phép tải tệp")).clicked() {
                            self.request(Command::ApproveNearby(access));
                        }
                    }
                });
                ui.add_space(12.0);
                ui.collapsing("Nhận từ máy tính khác", |ui| {
                    if ui.add_enabled(!self.busy, egui::Button::new("Tìm thiết bị")).clicked() {
                        self.request(Command::Browse);
                    }
                    let devices = self.devices.clone();
                    for address in devices {
                        if ui.add_enabled(!self.busy, egui::Button::new(format!("Yêu cầu tải tệp từ {}", address.ip()))).clicked() {
                            self.request(Command::RequestNearby(address));
                            self.message = Some("Đang chờ máy gửi cho phép…");
                        }
                    }
                    ui.label("Liên kết chia sẻ");
                    ui.add(egui::TextEdit::singleline(&mut self.peer_link).password(true));
                    if ui.add_enabled(!self.busy && !self.peer_link.trim().is_empty(), egui::Button::new("Mở liên kết")).clicked() {
                        self.request(Command::OpenPeer(self.peer_link.clone()));
                    }
                    let mut selected = None;
                    egui::ScrollArea::vertical().id_salt("peer-files").max_height(120.0).show(ui, |ui| {
                        for (index, file) in self.peer_files.iter().enumerate() {
                            if ui.add_enabled(!self.busy && self.folder.is_some(), egui::Button::new(format!("Lưu {file}"))).clicked() {
                                selected = Some(index);
                            }
                        }
                    });
                    if let (Some(file), Some(folder)) = (selected, self.folder.clone()) {
                        self.request(Command::SavePeer { file, folder });
                        self.downloading = self.busy;
                    }
                    if self.downloading && ui.button("Hủy tải tệp").clicked() {
                        self.request(Command::CancelPeer);
                    }
                    if self.downloading {
                        if let Some((received, total, bytes_per_second)) = self.download_progress {
                            let fraction = received as f32 / total.max(1) as f32;
                            ui.add(egui::ProgressBar::new(fraction).show_percentage());
                            if received == total {
                                ui.label("Đang kiểm tra và lưu tệp…");
                            } else if !self.download_paused && bytes_per_second > 0.0 {
                                let seconds = ((total - received) as f64 / bytes_per_second).ceil() as u64;
                                ui.label(format!("{:.1} MB/s · Còn khoảng {seconds} giây", bytes_per_second / 1_000_000.0));
                            }
                        }
                        let label = if self.download_paused { "Tiếp tục tải" } else { "Tạm dừng tải" };
                        if ui.button(label).clicked()
                            && self.commands.send(Command::PausePeer(!self.download_paused)).is_ok()
                        {
                            self.download_paused = !self.download_paused;
                            if let Some((_, _, speed)) = self.download_progress.as_mut() {
                                *speed = 0.0;
                            }
                        }
                    }
                });
                ui.add_space(12.0);
                ui.weak("Kết nối HTTP chưa mã hóa. Chỉ dùng trên mạng bạn tin cậy.");
            });
        });

        if self.settings_open {
            let mut open = self.settings_open;
            egui::Window::new("Cài đặt").open(&mut open).collapsible(false).show(context, |ui| {
                ui.label("Kích thước cửa sổ");
                ui.horizontal_wrapped(|ui| {
                    for size in WindowSize::CHOICES {
                        if ui.selectable_label(self.window_size == size, size.label()).clicked() {
                            match self.settings.save_window_size(size) {
                                Ok(()) => {
                                    self.window_size = size;
                                    let zoom = context.zoom_factor();
                                    let mut dimensions = egui::Vec2::from(size.dimensions()) / zoom;
                                    if let Some(monitor) = ui.input(|input| input.viewport().monitor_size) {
                                        dimensions = dimensions.min(monitor - egui::vec2(32.0, 64.0) / zoom);
                                    }
                                    if ui.input(|input| input.viewport().maximized == Some(true)) {
                                        context.send_viewport_cmd(egui::ViewportCommand::Maximized(false));
                                    }
                                    context.send_viewport_cmd(egui::ViewportCommand::InnerSize(dimensions));
                                }
                                Err(_) => self.message = Some("Không lưu được kích thước cửa sổ."),
                            }
                        }
                    }
                });
                ui.separator();
                ui.label("Thư mục nhận mặc định");
                folder_label(ui, self.default_folder.as_deref());
                if ui.add_enabled(!self.snapshot.receiving && !self.busy, egui::Button::new("Đổi thư mục mặc định")).clicked() {
                    if let Some(folder) = choose_folder(self.default_folder.as_deref()) {
                        match self.settings.save_default_folder(&folder) {
                            Ok(folder) => {
                                self.default_folder = Some(folder.clone());
                                self.folder = Some(folder);
                                self.message = Some("Đã lưu thư mục nhận mặc định.");
                            }
                            Err(_) => self.message = Some("Chưa lưu được thư mục mặc định. Kiểm tra quyền truy cập và thử lại."),
                        }
                    }
                }
                ui.separator();
                ui.label("Kết nối mạng");
                ui.add_enabled_ui(!self.snapshot.enabled && !self.busy, |ui| {
                    egui::ComboBox::from_id_salt("lan-address")
                        .selected_text(self.address.map_or_else(|| "Chưa có kết nối".into(), |ip| ip.to_string()))
                        .show_ui(ui, |ui| {
                            for ip in &self.addresses {
                                ui.selectable_value(&mut self.address, Some(*ip), ip.to_string());
                            }
                        });
                    if ui.button("Kiểm tra lại mạng").clicked() {
                        self.addresses = lan_addresses();
                        if self.address.is_none_or(|ip| !self.addresses.contains(&ip)) {
                            self.address = self.addresses.first().copied();
                        }
                    }
                });
                ui.separator();
                ui.label(format!("Phiên bản {}", env!("CARGO_PKG_VERSION")));
                if ui.add_enabled(!self.checking_update, egui::Button::new("Kiểm tra cập nhật")).clicked() {
                    self.checking_update = self.commands.send(Command::CheckUpdate).is_ok();
                    if !self.checking_update {
                        self.update_status = Some(Err(()));
                    }
                }
                if self.checking_update {
                    ui.label("Đang kiểm tra bản cập nhật…");
                } else if let Some(result) = &self.update_status {
                    match result {
                        Ok(Some(update)) => {
                            ui.label(format!("Đã có phiên bản {}.", update.version));
                            ui.hyperlink_to("Xem bản cập nhật", &update.release_url);
                        }
                        Ok(None) => { ui.label("Chưa có bản cập nhật cho máy này."); }
                        Err(()) => {
                            ui.label("Chưa kiểm tra được cập nhật. Hãy thử lại.");
                            ui.hyperlink_to("Xem các bản phát hành", "https://github.com/truongminhkhanng/QRDrop/releases");
                        }
                    }
                }
                if ui.button("Xong").clicked() {
                    self.settings_open = false;
                }
            });
            self.settings_open &= open;
        }
    }
}

impl Drop for Desktop {
    fn drop(&mut self) {
        let _ = self.commands.send(Command::Shutdown);
        if let Some(worker) = self.worker.take() {
            let _ = worker.join();
        }
    }
}

fn choose_folder(current: Option<&std::path::Path>) -> Option<PathBuf> {
    let mut picker = rfd::FileDialog::new();
    if let Some(folder) = current.filter(|path| path.is_dir()) {
        picker = picker.set_directory(folder);
    }
    picker.pick_folder()
}

fn folder_label(ui: &mut egui::Ui, folder: Option<&std::path::Path>) {
    if let Some(folder) = folder {
        ui.add(egui::Label::new(folder.display().to_string()).truncate());
    } else {
        ui.label("Chưa chọn thư mục");
    }
}

fn lan_addresses() -> Vec<Ipv4Addr> {
    let mut addresses: Vec<_> = if_addrs::get_if_addrs()
        .unwrap_or_default()
        .into_iter()
        .filter_map(|interface| match interface.ip() {
            std::net::IpAddr::V4(ip) if ip.is_private() => Some(ip),
            _ => None,
        })
        .collect();
    addresses.sort_unstable();
    addresses.dedup();
    addresses
}

fn qr_texture(context: &egui::Context, url: &str) -> Option<TextureHandle> {
    let code = QrCode::new(url.as_bytes()).ok()?;
    let width = code.width();
    let side = width + 8;
    let mut pixels = vec![255; side * side];
    for y in 0..width {
        for x in 0..width {
            if code[(x, y)] == Color::Dark {
                pixels[(y + 4) * side + x + 4] = 0;
            }
        }
    }
    Some(context.load_texture(
        "receive-qr",
        ColorImage::from_gray([side, side], &pixels),
        egui::TextureOptions::NEAREST,
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn proportional_font_supports_vietnamese_labels() {
        let context = egui::Context::default();
        context.set_fonts(desktop_fonts());
        let _ = context.run(egui::RawInput::default(), |context| {
            let font = egui::FontId::proportional(14.0);
            context.fonts_mut(|fonts| {
                assert!(fonts.has_glyphs(
                    &font,
                    "Đang tắt nhận tệp · Bật nhận tệp · Làm mới QR · Cài đặt · Đổi thư mục mặc định",
                ));
            });
        });
    }
}
