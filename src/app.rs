//! Application state, background job orchestration and the main update loop.
use crate::ai::AiState;
use crate::bench;
use crate::gpu;
use crate::icons::{self, Icon};
use crate::installer::{self, InstStatus};
use crate::inv::{self, Inventory};
use crate::manual::{self, KbState, TouchState};
use crate::score::{self, Bench, Check, Verdict};
use crate::sensors::{self, CpuMeter, PowerState, Sensor};
use crate::stress::{self, StressSample};
use crate::util;
use crate::widgets::*;
use crate::Msg;
use eframe::egui::{self, vec2, Color32, RichText, Rounding, Stroke};
use std::collections::{HashMap, HashSet, VecDeque};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Overview,
    System,
    Storage,
    Battery,
    Bench,
    Stress,
    Hands,
    Ai,
    Software,
    Report,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Job {
    Cpu,
    Mem,
    Disk,
    Gpu,
    Stress,
}

pub struct Task {
    pub job: Job,
    pub frac: f32,
    pub detail: String,
    pub cancel: Arc<AtomicBool>,
    pub started: Instant,
}

#[derive(Default)]
pub struct InstallerState {
    pub selected: HashSet<String>,
    pub installed: HashSet<String>,
    pub winget: Option<bool>,
    pub detected: bool,
    pub status: HashMap<String, InstStatus>,
    pub log: Vec<String>,
    pub running: bool,
    pub filter: String,
    pub cancel: Option<Arc<AtomicBool>>,
    pub active_pid: Arc<Mutex<Option<u32>>>,
    pub confirm_winutil: bool,
    pub confirm_scoop: bool,
}

pub struct App {
    pub ctx: egui::Context,
    pub tx: Sender<Msg>,
    rx: Receiver<Msg>,
    pub page: Page,
    pub inv: Inventory,
    pub bench: Bench,
    pub manual: Vec<Check>,
    pub verdict: Verdict,
    pub dirty: bool,
    pub task: Option<Task>,
    pub queue: VecDeque<Job>,
    pub full_test: bool,
    // settings
    pub disk_letter: String,
    pub disk_size_mb: u64,
    pub stress_secs: u64,
    pub stress_gpu: bool,
    // live
    pub sensor: Sensor,
    pub cpu_now: f64,
    pub cpu_hist: VecDeque<f64>,
    pub temp_hist: VecDeque<f64>,
    pub gpu_temp_hist: VecDeque<f64>,
    pub watt_hist: VecDeque<f64>,
    pub mem: (f64, f64),
    pub power: PowerState,
    meter: CpuMeter,
    last_poll: Instant,
    pub stress_live: Vec<StressSample>,
    // installer
    pub inst: InstallerState,
    // hands-on
    pub kb: KbState,
    pub touch: TouchState,
    pub display_step: Option<usize>,
    pub display_started: Instant,
    pub hands_tab: usize,
    pub kb_active: bool,
    // ai
    pub ai: AiState,
    // theme
    pub dark: bool,
    // smartmontools bundled install state
    pub smart_installing: bool,
    // report
    pub client: String,
    pub notes: String,
    pub toast: Option<(String, Instant)>,
    pub admin: bool,
    pub admin_pending: bool,
    pub scan_started: Instant,
}

impl App {
    pub fn new(ctx: egui::Context) -> Self {
        let (tx, rx) = channel();
        let manual = vec![Check::Untested; score::MANUAL.len()];
        let inv = Inventory::default();
        let bench = Bench::default();
        let verdict = score::evaluate(&inv, &bench, &manual);
        let mut app = App {
            ctx: ctx.clone(),
            tx: tx.clone(),
            rx,
            page: Page::Overview,
            inv,
            bench,
            manual,
            verdict,
            dirty: false,
            task: None,
            queue: VecDeque::new(),
            full_test: false,
            disk_letter: std::env::var("SystemDrive").unwrap_or("C:".into()),
            disk_size_mb: 1024,
            stress_secs: 120,
            stress_gpu: true,
            sensor: Sensor::default(),
            cpu_now: 0.0,
            cpu_hist: VecDeque::new(),
            temp_hist: VecDeque::new(),
            gpu_temp_hist: VecDeque::new(),
            watt_hist: VecDeque::new(),
            mem: sensors::mem_status(),
            power: sensors::power_state(),
            meter: CpuMeter::default(),
            last_poll: Instant::now(),
            stress_live: vec![],
            inst: InstallerState::default(),
            kb: KbState::default(),
            touch: TouchState::default(),
            display_step: None,
            display_started: Instant::now(),
            hands_tab: 0,
            kb_active: false,
            ai: AiState::default(),
            dark: true,
            smart_installing: false,
            client: String::new(),
            notes: String::new(),
            toast: None,
            admin: util::is_admin(),
            admin_pending: false,
            scan_started: Instant::now(),
        };
        // preselect recommended apps
        for a in installer::CATALOG.iter().filter(|a| a.rec) {
            app.inst.selected.insert(a.id.to_string());
        }
        app.meter.sample();
        app.scan();
        sensors::spawn_monitor(tx, ctx);
        app
    }

    pub fn toast(&mut self, t: impl Into<String>) {
        self.toast = Some((t.into(), Instant::now()));
    }

    // ------------------------------------------------------------------ inventory
    pub fn scan(&mut self) {
        self.inv = Inventory::default();
        let (rf, w, h) = inv::display_modes();
        self.inv.max_refresh = rf;
        self.inv.native_w = w;
        self.inv.native_h = h;
        self.scan_started = Instant::now();
        self.dirty = true;
        macro_rules! go {
            ($variant:ident, $ty:ty, $script:expr, $tag:expr) => {{
                let tx = self.tx.clone();
                let ctx = self.ctx.clone();
                std::thread::spawn(move || {
                    let r = inv::run_json::<$ty>($script, $tag);
                    let _ = tx.send(Msg::$variant(r));
                    ctx.request_repaint();
                });
            }};
        }
        go!(Core, inv::Core, inv::SCRIPT_CORE, "core");
        go!(Storage, inv::Storage, inv::SCRIPT_STORAGE, "storage");
        go!(Battery, inv::Battery, inv::SCRIPT_BATTERY, "battery");
        go!(Devices, inv::Devices, inv::SCRIPT_DEVICES, "devices");
        go!(Security, inv::Security, inv::SCRIPT_SECURITY, "security");
    }

    // ------------------------------------------------------------------ jobs
    pub fn busy(&self) -> bool {
        self.task.is_some()
    }

    pub fn start_job(&mut self, job: Job) {
        if self.busy() {
            return;
        }
        self.spawn_job(job);
    }

    pub fn start_full_test(&mut self) {
        if self.busy() {
            return;
        }
        self.bench = Bench::default();
        self.dirty = true;
        self.queue = VecDeque::from([Job::Cpu, Job::Mem, Job::Disk, Job::Gpu, Job::Stress]);
        self.full_test = true;
        self.next_job();
    }

    fn next_job(&mut self) {
        if let Some(j) = self.queue.pop_front() {
            self.spawn_job(j);
        } else if self.full_test {
            self.full_test = false;
            self.toast("Full test finished — see the Overview");
            self.page = Page::Overview;
        }
    }

    pub fn cancel_task(&mut self) {
        self.queue.clear();
        self.full_test = false;
        if let Some(t) = &self.task {
            t.cancel.store(true, Ordering::Relaxed);
        }
    }

    fn spawn_job(&mut self, job: Job) {
        let tx = self.tx.clone();
        let ctx = self.ctx.clone();
        let cancel = Arc::new(AtomicBool::new(false));
        self.task = Some(Task { job, frac: 0.0, detail: "Starting…".into(), cancel: cancel.clone(), started: Instant::now() });
        let prog = {
            let tx = tx.clone();
            let ctx = ctx.clone();
            move |f: f32, s: &str| {
                let _ = tx.send(Msg::Progress(f, s.to_string()));
                ctx.request_repaint();
            }
        };
        use std::panic::{catch_unwind, AssertUnwindSafe};
        match job {
            Job::Cpu => {
                std::thread::spawn(move || {
                    let r = catch_unwind(AssertUnwindSafe(|| bench::bench_cpu(&cancel, &prog))).ok().filter(|_| !cancel.load(Ordering::Relaxed));
                    let _ = tx.send(Msg::CpuDone(r));
                    ctx.request_repaint();
                });
            }
            Job::Mem => {
                std::thread::spawn(move || {
                    let r = catch_unwind(AssertUnwindSafe(|| bench::bench_mem(&cancel, &prog))).ok().filter(|_| !cancel.load(Ordering::Relaxed));
                    let _ = tx.send(Msg::MemDone(r));
                    ctx.request_repaint();
                });
            }
            Job::Disk => {
                let letter = self.disk_letter.clone();
                let size = self.disk_size_mb;
                let sys = self.inv.storage.as_ref().map(|s| s.system_drive.clone()).filter(|s| !s.is_empty()).unwrap_or("C:".into());
                let free = self
                    .inv
                    .storage
                    .as_ref()
                    .and_then(|s| s.volumes.iter().find(|v| letter.to_uppercase().starts_with(&v.letter.to_uppercase())).map(|v| v.free))
                    .unwrap_or(1e12);
                std::thread::spawn(move || {
                    let r = catch_unwind(AssertUnwindSafe(|| bench::bench_disk(&letter, size, &sys, free, &cancel, &prog))).unwrap_or_else(|_| Err("Disk test crashed".into()));
                    let _ = tx.send(Msg::DiskDone(r));
                    ctx.request_repaint();
                });
            }
            Job::Gpu => {
                std::thread::spawn(move || {
                    let r = catch_unwind(AssertUnwindSafe(|| gpu::bench_all(&cancel, &prog))).unwrap_or_default();
                    let _ = tx.send(Msg::GpuDone(r));
                    ctx.request_repaint();
                });
            }
            Job::Stress => {
                self.stress_live.clear();
                let secs = self.stress_secs;
                let g = self.stress_gpu;
                std::thread::spawn(move || stress::run(secs, g, cancel, tx, ctx));
            }
        }
    }

    // ------------------------------------------------------------------ messages
    fn drain(&mut self) {
        while let Ok(m) = self.rx.try_recv() {
            match m {
                Msg::Core(r) => {
                    match r {
                        Ok(c) => self.inv.core = Some(c),
                        Err(e) => {
                            self.inv.errors.push(e);
                            self.inv.core = Some(Default::default());
                        }
                    }
                    self.dirty = true;
                }
                Msg::Storage(r) => {
                    match r {
                        Ok(s) => {
                            if !s.system_drive.is_empty() && self.disk_letter.is_empty() {
                                self.disk_letter = s.system_drive.clone();
                            }
                            let path = s.smartctl.clone();
                            self.inv.storage = Some(s);
                            if !path.is_empty() {
                                let tx = self.tx.clone();
                                let ctx = self.ctx.clone();
                                std::thread::spawn(move || {
                                    let d = inv::collect_smart(&path);
                                    let _ = tx.send(Msg::Smart(d));
                                    ctx.request_repaint();
                                });
                            }
                        }
                        Err(e) => {
                            self.inv.errors.push(e);
                            self.inv.storage = Some(Default::default());
                        }
                    }
                    self.dirty = true;
                }
                Msg::Smart(list) => {
                    if let Some(st) = &mut self.inv.storage {
                        for (id, smart) in list {
                            if let Some(d) = st.disks.iter_mut().find(|d| d.id == id) {
                                d.smart = Some(smart);
                            }
                        }
                    }
                    self.dirty = true;
                }
                Msg::SmartInstalled(res) => {
                    self.smart_installing = false;
                    match res {
                        Ok(()) => {
                            self.toast("Bundled smartmontools installed — re-scanning storage…");
                            let tx = self.tx.clone();
                            let ctx = self.ctx.clone();
                            std::thread::spawn(move || {
                                let r = inv::run_json::<inv::Storage>(inv::SCRIPT_STORAGE, "storage");
                                let _ = tx.send(Msg::Storage(r));
                                ctx.request_repaint();
                            });
                        }
                        Err(e) => self.toast(format!("smartmontools install failed: {e}")),
                    }
                }
                Msg::AiReply(msg) => {
                    self.ai.busy = false;
                    self.ai.messages.push(msg);
                }
                Msg::Battery(r) => {
                    match r {
                        Ok(b) => self.inv.battery = Some(b),
                        Err(e) => {
                            self.inv.errors.push(e);
                            self.inv.battery = Some(Default::default());
                        }
                    }
                    self.dirty = true;
                }
                Msg::Devices(r) => {
                    match r {
                        Ok(b) => self.inv.devices = Some(b),
                        Err(e) => {
                            self.inv.errors.push(e);
                            self.inv.devices = Some(Default::default());
                        }
                    }
                    self.dirty = true;
                }
                Msg::Security(r) => {
                    match r {
                        Ok(b) => self.inv.security = Some(b),
                        Err(e) => {
                            self.inv.errors.push(e);
                            self.inv.security = Some(Default::default());
                        }
                    }
                    self.dirty = true;
                }
                Msg::Sensor(s) => {
                    if let Some(t) = s.temp {
                        push(&mut self.temp_hist, t, 90);
                    }
                    if let Some(gt) = s.gpu_temp {
                        push(&mut self.gpu_temp_hist, gt, 90);
                    }
                    let w = if s.discharging { s.dis } else if s.charging { s.chg } else { None };
                    if let Some(w) = w {
                        push(&mut self.watt_hist, w / 1000.0, 90);
                    }
                    self.sensor = s;
                }
                Msg::Progress(f, d) => {
                    if let Some(t) = &mut self.task {
                        t.frac = f;
                        t.detail = d;
                    }
                }
                Msg::CpuDone(r) => {
                    if let Some(r) = r {
                        self.bench.cpu = Some(r);
                    }
                    self.job_finished(true);
                }
                Msg::MemDone(r) => {
                    if let Some(r) = r {
                        self.bench.mem = Some(r);
                    }
                    self.job_finished(true);
                }
                Msg::DiskDone(r) => {
                    match r {
                        Ok(r) => self.bench.disk = Some(r),
                        Err(e) if e == "Cancelled" => {}
                        Err(e) => self.toast(format!("Disk test: {e}")),
                    }
                    self.job_finished(true);
                }
                Msg::GpuDone(r) => {
                    if !self.task.as_ref().map_or(false, |t| t.cancel.load(Ordering::Relaxed)) {
                        self.bench.gpu = Some(r);
                    }
                    self.job_finished(true);
                }
                Msg::StressTick(s) => self.stress_live.push(s),
                Msg::StressDone(r) => {
                    if !r.cancelled {
                        self.bench.stress = Some(r);
                    }
                    self.job_finished(true);
                }
                Msg::Installed { winget, set } => {
                    self.inst.winget = Some(winget);
                    self.inst.installed = set;
                    self.inst.detected = true;
                }
                Msg::InstallLog(l) => {
                    self.inst.log.push(l);
                    if self.inst.log.len() > 600 {
                        self.inst.log.drain(0..100);
                    }
                }
                Msg::InstallStatus(id, st) => {
                    if st == InstStatus::Done || st == InstStatus::Already {
                        self.inst.installed.insert(id.clone());
                    }
                    self.inst.status.insert(id, st);
                }
                Msg::InstallDone => {
                    self.inst.running = false;
                    self.toast("Software installation finished");
                }
                Msg::AdminResult(ok) => {
                    self.admin_pending = false;
                    if ok {
                        sensors::kill_monitor();
                        std::process::exit(0);
                    } else {
                        self.toast("Administrator rights were not granted");
                    }
                }
            }
        }
    }

    fn job_finished(&mut self, _ok: bool) {
        self.task = None;
        self.dirty = true;
        self.next_job();
    }

    fn poll_live(&mut self) {
        if self.last_poll.elapsed() < Duration::from_millis(500) {
            return;
        }
        self.last_poll = Instant::now();
        self.cpu_now = self.meter.sample();
        push(&mut self.cpu_hist, self.cpu_now, 90);
        self.mem = sensors::mem_status();
        self.power = sensors::power_state();
    }

    pub fn request_admin(&mut self) {
        self.admin_pending = true;
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let ok = std::env::current_exe()
                .ok()
                .and_then(|exe| {
                    util::hidden_cmd(util::ps_exe())
                        .args(["-NoProfile", "-Command"])
                        .arg(format!("Start-Process -FilePath '{}' -Verb RunAs; if($?){{exit 0}}else{{exit 1}}", exe.display().to_string().replace('\'', "''")))
                        .status()
                        .ok()
                })
                .map(|s| s.success())
                .unwrap_or(false);
            let _ = tx.send(Msg::AdminResult(ok));
        });
    }

    pub fn recompute(&mut self) {
        if self.dirty {
            self.verdict = score::evaluate(&self.inv, &self.bench, &self.manual);
            self.dirty = false;
        }
    }

    pub fn ensure_installer_detected(&mut self) {
        if !self.inst.detected && self.inst.winget.is_none() {
            self.inst.winget = Some(true);
            installer::detect_installed(self.tx.clone(), self.ctx.clone());
        }
    }

    // ------------------------------------------------------------------ chrome
    fn sidebar(&mut self, ctx: &egui::Context) {
        let p = pal();
        egui::SidePanel::left("nav")
            .exact_width(218.0)
            .resizable(false)
            .frame(egui::Frame::none().fill(p.sidebar).inner_margin(egui::Margin::symmetric(14.0, 16.0)).stroke(Stroke::new(1.0_f32, p.line)))
            .show(ctx, |ui| {
                ui.horizontal(|ui| {
                    let (r, _) = ui.allocate_exact_size(vec2(34.0, 34.0), egui::Sense::hover());
                    ui.painter().rect_filled(r, Rounding::same(9.0), Color32::from_rgba_unmultiplied(p.accent.r(), p.accent.g(), p.accent.b(), 36));
                    ui.painter().rect_stroke(r, Rounding::same(9.0), Stroke::new(1.0_f32, Color32::from_rgba_unmultiplied(p.accent.r(), p.accent.g(), p.accent.b(), 110)));
                    icons::paint(ui.painter(), r.shrink(7.0), Icon::Search, p.accent);
                    ui.vertical(|ui| {
                        ui.spacing_mut().item_spacing.y = 0.0;
                        ui.label(RichText::new("Laptop Inspector").size(15.5).strong());
                        ui.label(RichText::new(format!("v2.0 · {}", util::arch_label())).size(11.0).color(p.muted));
                    });
                });
                ui.add_space(12.0);
                let items = [
                    (Page::Overview, Icon::Overview, "Overview"),
                    (Page::System, Icon::System, "System"),
                    (Page::Storage, Icon::Storage, "Storage"),
                    (Page::Battery, Icon::Battery, "Battery"),
                    (Page::Bench, Icon::Bench, "Benchmarks"),
                    (Page::Stress, Icon::Stress, "Stress & cooling"),
                    (Page::Hands, Icon::Hands, "Hands-on tests"),
                    (Page::Ai, Icon::Sparkle, "AI Inspector"),
                    (Page::Software, Icon::Software, "Software"),
                    (Page::Report, Icon::Report, "Report"),
                ];
                ui.spacing_mut().item_spacing.y = 3.0;
                for (pg, icon, name) in items {
                    if nav_item(ui, icon, name, self.page == pg) {
                        self.page = pg;
                    }
                }
                ui.with_layout(egui::Layout::bottom_up(egui::Align::LEFT), |ui| {
                    ui.spacing_mut().item_spacing.y = 6.0;
                    if self.admin {
                        pill(ui, "Administrator active", p.good);
                    } else {
                        if self.admin_pending {
                            ui.add_enabled(false, egui::Button::new("Waiting for UAC…"));
                        } else if ui.add_sized([ui.available_width(), 30.0], egui::Button::new("Restart as admin")).on_hover_text("Unlocks SSD wear / SMART, temperatures and TPM details").clicked() {
                            self.request_admin();
                        }
                        ui.label(RichText::new("Limited mode: some SSD & sensor\ndata needs admin rights").size(10.5).color(p.muted));
                    }
                    if ui.add_sized([ui.available_width(), 30.0], egui::Button::new("Re-scan hardware")).clicked() {
                        self.scan();
                    }
                    // Dark / Light mode toggle
                    let mode_label = if self.dark { "Light mode" } else { "Dark mode" };
                    let mode_icon = if self.dark { Icon::Sun } else { Icon::Moon };
                    let (rect, resp) = ui.allocate_exact_size(vec2(ui.available_width(), 32.0), egui::Sense::click());
                    ui.painter().rect(rect, Rounding::same(8.0), p.card2, Stroke::new(1.0_f32, if resp.hovered() { p.accent } else { p.line }));
                    let ir = egui::Rect::from_center_size(egui::pos2(rect.left() + 20.0, rect.center().y), vec2(15.0, 15.0));
                    icons::paint(ui.painter(), ir, mode_icon, p.accent);
                    ui.painter().text(egui::pos2(rect.left() + 38.0, rect.center().y), egui::Align2::LEFT_CENTER, mode_label, egui::FontId::proportional(13.5), p.text);
                    if resp.clicked() {
                        self.dark = !self.dark;
                        apply_theme(ctx, self.dark);
                    }
                });
            });
    }

    fn status_bar(&mut self, ctx: &egui::Context) {
        let p = pal();
        let show_toast = self.toast.as_ref().map_or(false, |(_, t)| t.elapsed() < Duration::from_secs(6));
        if self.task.is_none() && !show_toast {
            return;
        }
        egui::TopBottomPanel::bottom("status")
            .frame(egui::Frame::none().fill(p.sidebar).inner_margin(egui::Margin::symmetric(18.0, 10.0)).stroke(Stroke::new(1.0_f32, p.line)))
            .show(ctx, |ui| {
                if let Some(t) = &self.task {
                    let name = match t.job {
                        Job::Cpu => "CPU benchmark",
                        Job::Mem => "Memory benchmark",
                        Job::Disk => "Disk benchmark",
                        Job::Gpu => "GPU benchmark",
                        Job::Stress => "Stress test",
                    };
                    let frac = if t.job == Job::Stress { (t.started.elapsed().as_secs_f32() / self.stress_secs as f32).min(1.0) } else { t.frac };
                    let detail = if t.job == Job::Stress { format!("{} s of {} s", t.started.elapsed().as_secs(), self.stress_secs) } else { t.detail.clone() };
                    let step = if self.full_test { format!("   ·   {} queued", self.queue.len()) } else { String::new() };
                    let mut cancel = false;
                    ui.horizontal(|ui| {
                        ui.spinner();
                        ui.label(RichText::new(name).strong());
                        ui.label(RichText::new(format!("{detail}{step}")).color(p.muted));
                        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                            if ui.button("Cancel").clicked() {
                                cancel = true;
                            }
                            ui.add_sized([ui.available_width().min(420.0), 10.0], egui::ProgressBar::new(frac).fill(p.accent));
                        });
                    });
                    if cancel {
                        self.cancel_task();
                    }
                } else if let Some((m, _)) = &self.toast {
                    ui.label(RichText::new(m).color(p.accent));
                }
            });
    }
}

pub fn push(q: &mut VecDeque<f64>, v: f64, cap: usize) {
    q.push_back(v);
    while q.len() > cap {
        q.pop_front();
    }
}

impl eframe::App for App {
    fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
        self.drain();
        self.poll_live();
        self.recompute();

        // full-screen display test takes over the whole window
        if let Some(step) = self.display_step.as_mut() {
            if !manual::display_test(ctx, step, self.display_started) {
                self.display_step = None;
                ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(false));
            }
            ctx.request_repaint_after(Duration::from_millis(200));
            return;
        }

        // keyboard test captures keys only while its tab is visible
        self.kb_active = self.page == Page::Hands && self.hands_tab == 1;
        if self.kb_active {
            manual::feed_keyboard(ctx, &mut self.kb);
        }

        self.sidebar(ctx);
        self.status_bar(ctx);
        egui::CentralPanel::default()
            .frame(egui::Frame::none().fill(pal().bg).inner_margin(egui::Margin::symmetric(22.0, 16.0)))
            .show(ctx, |ui| {
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| {
                    let max_w = (ui.available_width() - 10.0).clamp(320.0, 1180.0);
                    ui.set_max_width(max_w);
                    match self.page {
                        Page::Overview => self.page_overview(ui),
                        Page::System => self.page_system(ui),
                        Page::Storage => self.page_storage(ui),
                        Page::Battery => self.page_battery(ui),
                        Page::Bench => self.page_bench(ui),
                        Page::Stress => self.page_stress(ui),
                        Page::Hands => self.page_hands(ui),
                        Page::Ai => self.page_ai(ui),
                        Page::Software => self.page_software(ui),
                        Page::Report => self.page_report(ui),
                    }
                });
            });
        let live = self.task.is_some() || matches!(self.page, Page::Overview | Page::Battery | Page::Stress);
        ctx.request_repaint_after(Duration::from_millis(if live { 500 } else { 1500 }));
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        self.cancel_task();
        if let Some(c) = &self.inst.cancel {
            c.store(true, Ordering::Relaxed);
        }
        installer::kill_active(&self.inst.active_pid);
        sensors::kill_monitor();
    }
}

#[allow(dead_code)]
fn _unused(_: egui::Vec2) -> egui::Vec2 {
    vec2(0.0, 0.0)
}
