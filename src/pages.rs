//! All page layouts — crisp vector icons, live telemetry, charts and clean hierarchy.
use crate::app::{App, Job, Page};
use crate::icons::{self, Icon};
use crate::installer::{self, InstStatus};
use crate::inv::*;
use crate::manual;
use crate::report::{self, buy_label, ReportCtx};
use crate::score::{self, Check, Level, MANUAL};
use crate::util::{self, gb, opt_str};
use crate::widgets::*;
use eframe::egui::{self, Color32, RichText, Ui};
use egui_plot::{Line, Plot, PlotPoints};

fn loading(ui: &mut Ui, what: &str) {
    ui.horizontal(|ui| {
        ui.spinner();
        muted(ui, what);
    });
}

fn plot_line(pts: Vec<[f64; 2]>, color: Color32, name: &str) -> Line {
    Line::new(PlotPoints::from(pts)).color(color).width(2.0_f32).name(name)
}

fn fmt_opt(v: Option<f64>, f: impl Fn(f64) -> String) -> String {
    v.map(f).unwrap_or_else(|| "n/a (admin / not exposed)".to_string())
}

fn bitlocker_label(code: Option<f64>) -> String {
    match code.map(|c| c as i32) {
        Some(1) => "ON (encrypted — get recovery key!)".into(),
        Some(2) => "Off".into(),
        Some(3) => "Encrypting".into(),
        Some(4) => "Decrypting".into(),
        Some(5) => "Suspended".into(),
        Some(6) => "Locked".into(),
        _ => "Unknown".into(),
    }
}

impl App {
    // ============================================================ OVERVIEW
    pub fn page_overview(&mut self, ui: &mut Ui) {
        let p = pal();
        let v = self.verdict.clone();
        let inv = self.inv.clone();
        let core = inv.core();
        heading(ui, "Overview", "Everything the client needs to know — in one screen");

        // Hero verdict card
        card(ui, |ui| {
            ui.horizontal(|ui| {
                ui.vertical(|ui| {
                    gauge(ui, if inv.complete() { Some(v.health) } else { None }, "Health", 132.0, health_color);
                });
                ui.add_space(10.0);
                ui.vertical(|ui| {
                    ui.horizontal(|ui| {
                        pill(ui, buy_label(v.buy), buy_color(v.buy));
                        if v.is_laptop {
                            pill(ui, "Laptop", p.muted);
                        }
                    });
                    ui.label(RichText::new(&v.headline).size(24.0).strong());
                    if core.system.model.is_empty() {
                        loading(ui, "Reading hardware…");
                    } else {
                        let gpus: Vec<String> = core.gpus.iter().filter(|g| !g.is_virtual()).map(|g| g.name.clone()).collect();
                        ui.label(RichText::new(format!("{} {}", core.system.manufacturer, core.system.model)).size(15.5));
                        muted(ui, &format!("{}  ·  {}  ·  {}", core.cpu.name.trim(), gb(core.ram.total_bytes()), gpus.join(" + ")));
                    }
                    ui.add_space(6.0);
                    ui.horizontal_wrapped(|ui| {
                        let busy = self.busy();
                        ui.add_enabled_ui(!busy, |ui| {
                            if big_button(ui, "Run full test", p.accent).clicked() {
                                self.start_full_test();
                            }
                        });
                        if ui.button("AI Deep Check").clicked() {
                            self.page = Page::Ai;
                        }
                        if ui.add_enabled(!busy, egui::Button::new("Benchmarks")).clicked() {
                            self.page = Page::Bench;
                        }
                        if ui.button("Report").clicked() {
                            self.page = Page::Report;
                        }
                        if ui.button("Bulk install").clicked() {
                            self.page = Page::Software;
                        }
                    });
                    muted(ui, &format!("Full test = CPU, RAM, disk ({} MB), GPU and {} s stress test (~{} min).", self.disk_size_mb, self.stress_secs, (60 + self.stress_secs + self.disk_size_mb / 150) / 60 + 1));
                });
            });
            ui.add_space(6.0);
            ui.separator();
            ui.horizontal_wrapped(|ui| {
                let manual_done = self.manual.iter().filter(|c| **c != Check::Untested).count();
                for (name, done) in [
                    ("Inventory", inv.complete()),
                    ("CPU", self.bench.cpu.is_some()),
                    ("Memory", self.bench.mem.is_some()),
                    ("Disk", self.bench.disk.is_some()),
                    ("GPU", self.bench.gpu.is_some()),
                    ("Stress & fans", self.bench.stress.is_some()),
                ] {
                    pill(ui, &format!("{} {name}", if done { "✓" } else { "○" }), if done { p.good } else { p.muted });
                }
                pill(ui, &format!("Hands-on {manual_done}/{}", MANUAL.len()), if manual_done == MANUAL.len() { p.good } else if manual_done > 0 { p.accent } else { p.muted });
            });
        });

        // Score gauges — compact balanced row
        ui.add_space(4.0);
        card(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.spacing_mut().item_spacing.x = 12.0;
                ui.spacing_mut().item_spacing.y = 8.0;
                let gs = 82.0_f32;
                gauge(ui, v.performance, "Performance", gs, score_color);
                for u in &v.use_cases {
                    gauge(ui, u.score, u.name.split(',').next().unwrap_or(u.name), gs, score_color);
                }
                gauge(ui, v.cpu_single, "CPU 1-core", gs, score_color);
                gauge(ui, v.cpu_multi, "CPU multi", gs, score_color);
                gauge(ui, v.ram, "Memory", gs, score_color);
                gauge(ui, v.disk, "Storage", gs, score_color);
                gauge(ui, v.gpu, "Graphics", gs, score_color);
            });
        });

        // Use cases
        ui.add_space(4.0);
        ui.columns(2, |cols| {
            for (i, u) in v.use_cases.iter().enumerate() {
                let ui = &mut cols[i % 2];
                card(ui, |ui| {
                    ui.horizontal(|ui| {
                        icons::draw_inline(ui, u.icon, 26.0, u.score.map(score_color).unwrap_or(p.accent));
                        ui.add_space(4.0);
                        ui.vertical(|ui| {
                            ui.label(RichText::new(u.name).size(15.5).strong());
                            ui.label(RichText::new(&u.label).color(u.score.map(score_color).unwrap_or(p.muted)));
                            if !u.blurb.is_empty() {
                                muted(ui, &u.blurb);
                            }
                        });
                    });
                });
            }
        });

        // Findings
        ui.add_space(4.0);
        card_titled(ui, Icon::Search, "Findings", |ui| {
            if !inv.complete() {
                loading(ui, "Scanning… findings appear as soon as each part completes");
            }
            for err in &inv.errors {
                ui.horizontal_wrapped(|ui| {
                    icons::draw_inline(ui, Icon::Warn, 15.0, p.warn);
                    muted(ui, &format!("Collector warning: {err}"));
                });
            }
            for f in v.flags.iter().take(28) {
                ui.horizontal_wrapped(|ui| {
                    icons::draw_inline(ui, level_icon(f.level), 16.0, level_color(f.level));
                    ui.label(RichText::new(&f.title).strong());
                    pill(ui, f.area, p.muted);
                });
                if !f.detail.is_empty() {
                    ui.indent(f.title.as_str(), |ui| muted(ui, &f.detail));
                }
            }
        });

        // Live monitor (CPU + RAM + GPU/Temps)
        ui.add_space(4.0);
        card_titled(ui, Icon::Activity, "Live monitor", |ui| {
            let has_gpu = self.sensor.gpu_temp.is_some();
            ui.columns(if has_gpu { 4 } else { 3 }, |c| {
                c[0].label(RichText::new(format!("CPU  {:.0}%", self.cpu_now)).strong());
                let d: Vec<f64> = self.cpu_hist.iter().copied().collect();
                sparkline(&mut c[0], &d, 100.0, p.accent, 48.0);
                let clock = self.sensor.mhz.filter(|m| *m > 0.0);
                muted(&mut c[0], &format!("Clock  {}", clock.map(|m| format!("{:.2} GHz", m / 1000.0)).unwrap_or("—".into())));

                let used = (self.mem.0 - self.mem.1) / self.mem.0.max(1.0);
                c[1].label(RichText::new(format!("RAM  {} / {}", gb(self.mem.0 - self.mem.1), gb(self.mem.0))).strong());
                bar(&mut c[1], used, p.accent2, 12.0);
                muted(&mut c[1], &format!("{:.0}% used", used * 100.0));

                match self.sensor.temp {
                    Some(t) => {
                        c[2].label(RichText::new(format!("CPU temp  {:.0} °C", t)).strong());
                        let d: Vec<f64> = self.temp_hist.iter().copied().collect();
                        sparkline(&mut c[2], &d, 110.0, if t > 85.0 { p.bad } else { p.warn }, 48.0);
                    }
                    None => {
                        c[2].label(RichText::new("CPU temp  —").strong());
                        muted(&mut c[2], "Not exposed by Windows (use HWiNFO / LibreHardwareMonitor)");
                    }
                }
                if has_gpu {
                    let gt = self.sensor.gpu_temp.unwrap_or(0.0);
                    let gf = self.sensor.gpu_fan_pct.map(|f| format!(" · Fan {f:.0}%")).unwrap_or_default();
                    let gp = self.sensor.gpu_power_w.map(|w| format!("{w:.0} W")).unwrap_or_default();
                    let gl = self.sensor.gpu_load.map(|l| format!("Load {l:.0}%")).unwrap_or_default();
                    c[3].label(RichText::new(format!("GPU  {gt:.0} °C{gf}")).strong());
                    let d: Vec<f64> = self.gpu_temp_hist.iter().copied().collect();
                    sparkline(&mut c[3], &d, 100.0, if gt > 83.0 { p.bad } else { p.good }, 48.0);
                    muted(&mut c[3], &format!("{gl}  {gp}"));
                }
            });
        });
    }

    // ============================================================ SYSTEM
    pub fn page_system(&mut self, ui: &mut Ui) {
        let inv = self.inv.clone();
        heading(ui, "System", "Hardware identity, processor, memory, graphics, display, connectivity & security");
        let Some(c) = inv.core.clone() else {
            loading(ui, "Reading hardware…");
            return;
        };
        let dev = inv.devices.clone();
        let sec = inv.security.clone();
        let bench = self.bench.clone();
        ui.columns(2, |cols| {
            // ---- left
            {
                let ui = &mut cols[0];
                card_titled(ui, Icon::System, "Machine", |ui| {
                    kv_grid(ui, "machine", &[
                        ("Maker / model", format!("{} {}", c.system.manufacturer, c.system.model)),
                        ("Product family", opt_str(&c.system.family).to_string()),
                        ("Serial number", opt_str(&c.system.serial).to_string()),
                        ("Mainboard", opt_str(&c.system.board).to_string()),
                        ("BIOS", format!("{} {} ({})", c.system.bios_vendor, c.system.bios_version, c.system.bios_date)),
                        ("Boot mode", opt_str(&c.system.boot_mode).to_string()),
                        ("Chassis", if score::is_laptop(&c, &inv.battery) { "Laptop / portable".into() } else { "Desktop / other".into() }),
                    ]);
                });
                card_titled(ui, Icon::Cpu, "Processor", |ui| {
                    let mut rows = vec![
                        ("Model", c.cpu.name.trim().to_string()),
                        ("Cores / threads", format!("{:.0} / {:.0}", c.cpu.cores, c.cpu.threads)),
                        ("Base clock", format!("{:.2} GHz", c.cpu.max_mhz / 1000.0)),
                        ("Cache", format!("L2 {:.1} MB · L3 {:.0} MB", c.cpu.l2_kb / 1024.0, c.cpu.l3_kb / 1024.0)),
                        ("Virtualisation", if c.cpu.virtualization { "Enabled".into() } else { "Disabled in BIOS".into() }),
                    ];
                    if let Some(b) = &bench.cpu {
                        rows.push(("Benchmark", format!("{:.0} pts single · {:.0} pts multi", b.single_pts, b.multi_pts)));
                    }
                    kv_grid(ui, "cpu", &rows);
                });
                card_titled(ui, Icon::Memory, "Memory", |ui| {
                    muted(ui, &format!("{} installed · {:.0} slots", gb(c.ram.total_bytes()), c.ram.slots));
                    for (i, m) in c.ram.modules.iter().enumerate() {
                        kv_grid(ui, &format!("ram{i}"), &[(
                            if m.locator.is_empty() { "Module" } else { m.locator.as_str() },
                            format!("{} {} {} @ {:.0} MT/s · {} {}", gb(m.capacity), m.kind(), m.form_name(), if m.configured > 0.0 { m.configured } else { m.speed }, m.manufacturer, m.part),
                        )]);
                    }
                    if let Some(m) = &bench.mem {
                        muted(ui, &format!("Measured: read {:.1} GB/s · write {:.1} GB/s · latency {:.0} ns", m.read_gbs, m.write_gbs, m.latency_ns));
                    }
                });
                card_titled(ui, Icon::Gpu, "Graphics", |ui| {
                    for (i, g) in c.gpus.iter().enumerate() {
                        kv_grid(ui, &format!("gpu{i}"), &[
                            ("Adapter", format!("{}{}", g.name, if g.is_discrete() { "   (dedicated)" } else { "" })),
                            ("Video memory", if g.vram > 0.0 { gb(g.vram) } else { "Shared system memory".into() }),
                            ("Driver", format!("{} ({})", g.driver, g.driver_date)),
                        ]);
                        ui.add_space(4.0);
                    }
                    if let Some(list) = &bench.gpu {
                        for r in list {
                            muted(ui, &format!("Measured {}: {:.2} TFLOPS · {:.0} GB/s", r.name, r.tflops, r.bw_gbs));
                        }
                    }
                });
                card_titled(ui, Icon::Display, "Display", |ui| {
                    if c.displays.is_empty() {
                        muted(ui, "Panel details not reported");
                    }
                    for (i, d) in c.displays.iter().enumerate() {
                        kv_grid(ui, &format!("disp{i}"), &[
                            ("Panel", format!("{} {}", d.manufacturer, d.name)),
                            ("Size", if d.diag_in > 0.0 { format!("{:.1} inch", d.diag_in) } else { "—".into() }),
                            ("Made", if d.year > 0.0 { format!("week {:.0} of {:.0}", d.week, d.year) } else { "—".into() }),
                        ]);
                    }
                    kv_grid(ui, "res", &[
                        ("Resolution", format!("{:.0} × {:.0}", inv.native_w, inv.native_h)),
                        ("Refresh rate", format!("up to {:.0} Hz (now {:.0} Hz)", inv.max_refresh, c.gpus.first().map_or(0.0, |g| g.refresh))),
                    ]);
                });
            }
            // ---- right
            {
                let ui = &mut cols[1];
                card_titled(ui, Icon::Os, "Operating system", |ui| {
                    let mut rows = vec![
                        ("Windows", format!("{} {} (build {}, {})", c.os.name, c.os.display_version, c.os.build, c.os.arch)),
                        ("Installed on", c.os.installed.clone()),
                        ("Last boot", c.os.last_boot.clone()),
                    ];
                    if let Some(s) = &sec {
                        rows.push(("Activation", if s.activation == 1.0 { "Activated".into() } else { "NOT activated".into() }));
                        rows.push(("Licence in BIOS", if s.oem_key_in_bios { "Yes (OEM)".into() } else { "No".into() }));
                    }
                    kv_grid(ui, "os", &rows);
                });
                card_titled(ui, Icon::Shield, "Security & ownership", |ui| match &sec {
                    None => loading(ui, "Checking…"),
                    Some(s) => {
                        kv_grid(ui, "sec", &[
                            ("Autopilot lock", if !s.autopilot_tenant.is_empty() || s.autopilot_forced { format!("LOCKED ({})", s.autopilot_tenant) } else { "None".into() }),
                            ("Company / school", if s.azure_ad_joined || s.domain_joined { format!("JOINED ({})", if s.domain.is_empty() { "Azure AD" } else { &s.domain }) } else { "Not managed".into() }),
                            ("Device management", if s.mdm_providers.is_empty() { "None".into() } else { s.mdm_providers.join(", ") }),
                            ("BitLocker", bitlocker_label(s.bitlocker_code)),
                            ("TPM", match s.tpm_enabled { Some(true) => format!("Enabled {}", s.tpm_version), Some(false) => "Disabled".into(), None => "Unknown (needs admin)".into() }),
                            ("Secure Boot", match s.secure_boot { Some(true) => "On".into(), Some(false) => "Off".into(), None => "Unknown".into() }),
                            ("Antivirus", match s.defender_enabled { Some(true) => "Defender active".into(), Some(false) => "Defender off".into(), None => "Unknown".into() }),
                            ("Previous owner traces", format!("{:.0} user profile(s) · {:.0} programs installed", s.user_profiles, s.installed_apps)),
                        ]);
                    }
                });
                card_titled(ui, Icon::Wifi, "Connectivity & peripherals", |ui| match &dev {
                    None => loading(ui, "Checking…"),
                    Some(d) => {
                        let list = |v: &Vec<String>| if v.is_empty() { "None detected".to_string() } else { v.iter().take(3).cloned().collect::<Vec<_>>().join(" · ") };
                        let bt_label = if !d.bluetooth.is_empty() {
                            d.bluetooth.iter().take(2).cloned().collect::<Vec<_>>().join(" · ")
                        } else if d.bt_present {
                            format!("Present ({:.0} entries)", d.bt_devices)
                        } else {
                            "None detected".into()
                        };
                        kv_grid(ui, "dev", &[
                            ("Wi-Fi", d.wifi().map(|n| n.name.clone()).unwrap_or("None detected".into())),
                            ("Ethernet", d.ethernet().map(|n| n.name.clone()).unwrap_or("None".into())),
                            ("Bluetooth", bt_label),
                            ("Webcam", list(&d.cameras)),
                            ("Audio", list(&d.audio)),
                            ("Fingerprint / face", list(&d.biometric)),
                            ("Touch screen", if d.touchscreen.is_empty() { "No".into() } else { "Yes".into() }),
                            ("USB4 / Thunderbolt", if d.thunderbolt.is_empty() { "Not detected".into() } else { "Yes".into() }),
                            ("USB controllers", format!("{}", d.usb_controllers.len())),
                            ("Pointing devices", list(&d.pointing)),
                        ]);
                    }
                });
                card_titled(ui, Icon::Wrench, "Drivers", |ui| match &dev {
                    None => loading(ui, "Checking…"),
                    Some(d) if d.problems.is_empty() => {
                        ui.horizontal(|ui| {
                            icons::draw_inline(ui, Icon::Check, 16.0, pal().good);
                            ui.label(RichText::new("Every device has a working driver").color(pal().good));
                        });
                    }
                    Some(d) => {
                        for p in &d.problems {
                            ui.horizontal(|ui| {
                                icons::draw_inline(ui, Icon::Warn, 15.0, pal().warn);
                                ui.label(RichText::new(format!("{}  (error {:.0})", p.name, p.code)).color(pal().warn));
                            });
                        }
                        muted(ui, "Install missing drivers from the Software tab (Snappy Driver Installer Origin / Intel DSA).");
                    }
                });
            }
        });
    }

    // ============================================================ STORAGE
    pub fn page_storage(&mut self, ui: &mut Ui) {
        heading(ui, "Storage", "Drive type, health, wear, power-on time and capacity");
        let Some(st) = self.inv.storage.clone() else {
            loading(ui, "Reading drives…");
            return;
        };
        if st.smartctl.is_empty() {
            let p = pal();
            card(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    icons::draw_inline(ui, Icon::Bulb, 22.0, p.accent);
                    ui.vertical(|ui| {
                        ui.label(RichText::new("Deep SSD/HDD SMART report (TB written, spare blocks, bad sectors, unsafe shutdowns)").strong());
                        muted(ui, "smartmontools 7.5 is packed INSIDE this .exe — installs offline on first try with zero internet!");
                    });
                    ui.add_enabled_ui(!self.smart_installing, |ui| {
                        if big_button(ui, if self.smart_installing { "Installing…" } else { "Install smartmontools (offline)" }, p.accent).clicked() {
                            self.smart_installing = true;
                            installer::install_bundled_smartmontools(self.tx.clone(), self.ctx.clone());
                        }
                    });
                });
            });
        } else if !self.admin {
            card(ui, |ui| {
                ui.horizontal(|ui| {
                    icons::draw_inline(ui, Icon::Warn, 18.0, pal().warn);
                    ui.label(RichText::new("smartmontools found — restart as administrator (left menu) to read deep SMART data.").color(pal().warn));
                });
            });
        }
        for d in &st.disks {
            card(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    icons::draw_inline(ui, Icon::Storage, 22.0, pal().accent);
                    ui.label(RichText::new(&d.name).size(17.5).strong());
                    pill(ui, &d.kind(), pal().accent);
                    let ok = d.health.eq_ignore_ascii_case("healthy");
                    pill(ui, if d.health.is_empty() { "health unknown" } else { &d.health }, if ok { pal().good } else { pal().bad });
                    pill(ui, &gb(d.size), pal().muted);
                });
                ui.add_space(4.0);
                ui.columns(2, |c| {
                    kv_grid(&mut c[0], &format!("d{}a", d.id), &[
                        ("Interface", d.bus.clone()),
                        ("Firmware", opt_str(&d.firmware).to_string()),
                        ("Serial", opt_str(&d.serial).to_string()),
                        ("Temperature", fmt_opt(d.temperature(), |t| format!("{t:.0} °C"))),
                        ("Power-on time", fmt_opt(d.hours(), |h| format!("{h:.0} h  (≈ {:.0} days)", h / 24.0))),
                    ]);
                    let mut rows = vec![
                        ("Life used", fmt_opt(d.wear_used(), |w| format!("{w:.0} %"))),
                        ("Read / write errors", format!("{} / {}", d.read_errors.map_or("n/a".into(), |x| format!("{x:.0}")), d.write_errors.map_or("n/a".into(), |x| format!("{x:.0}")))),
                    ];
                    if d.read_errors_unc.is_some() || d.write_errors_unc.is_some() {
                        rows.push(("Uncorrected errors", format!("{} / {}", d.read_errors_unc.map_or("0".into(), |x| format!("{x:.0}")), d.write_errors_unc.map_or("0".into(), |x| format!("{x:.0}")))));
                    }
                    if let Some(s) = &d.smart {
                        if let Some(t) = s.tb_written {
                            rows.push(("Data written", format!("{t:.1} TB")));
                        }
                        if let Some(t) = s.tb_read {
                            rows.push(("Data read", format!("{t:.1} TB")));
                        }
                        if let Some(x) = s.power_cycles {
                            rows.push(("Power cycles", format!("{x:.0}")));
                        }
                        if let Some(x) = s.unsafe_shutdowns {
                            rows.push(("Unsafe shutdowns", format!("{x:.0}")));
                        }
                        if let Some(x) = s.spare_pct {
                            rows.push(("Spare blocks left", format!("{x:.0} %")));
                        }
                        if let Some(x) = s.media_errors {
                            rows.push(("Media errors", format!("{x:.0}")));
                        }
                        if let Some(x) = s.reallocated {
                            rows.push(("Reallocated sectors", format!("{x:.0}")));
                        }
                        if let Some(x) = s.pending {
                            rows.push(("Pending sectors", format!("{x:.0}")));
                        }
                        rows.push(("SMART verdict", match s.passed { Some(true) => "PASSED".into(), Some(false) => "FAILED".into(), None => "n/a".into() }));
                    }
                    kv_grid(&mut c[1], &format!("d{}b", d.id), &rows);
                });
                if let Some(w) = d.wear_used() {
                    ui.add_space(2.0);
                    muted(ui, &format!("Life remaining: {:.0}%", (100.0 - w).max(0.0)));
                    bar(ui, (100.0 - w) / 100.0, health_color(100.0 - w), 10.0);
                }
            });
        }
        card_titled(ui, Icon::Folder, "Volumes", |ui| {
            for v in st.volumes.iter().filter(|v| v.kind == "Fixed" || v.size > 0.0) {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(format!("{}:", v.letter)).strong());
                    ui.label(if v.label.is_empty() { "Local disk".into() } else { v.label.clone() });
                    muted(ui, &format!("{} · {} free of {}", v.fs, gb(v.free), gb(v.size)));
                });
                bar(ui, if v.size > 0.0 { 1.0 - v.free / v.size } else { 0.0 }, pal().accent, 8.0);
            }
        });
    }

    // ============================================================ BATTERY
    pub fn page_battery(&mut self, ui: &mut Ui) {
        heading(ui, "Battery", "Wear level, capacity history, cycles and live power draw");
        let Some(b) = self.inv.battery.clone() else {
            loading(ui, "Reading battery…");
            return;
        };
        let core = self.inv.core();
        if !b.present {
            card(ui, |ui| {
                ui.horizontal(|ui| {
                    if score::is_laptop(&core, &self.inv.battery) {
                        icons::draw_inline(ui, Icon::Error, 22.0, pal().bad);
                        ui.label(RichText::new("No battery detected on this laptop").color(pal().bad).size(18.0));
                    } else {
                        icons::draw_inline(ui, Icon::Info, 20.0, pal().accent);
                        ui.label(RichText::new("This PC has no battery (desktop). Battery checks are skipped.").size(16.0));
                    }
                });
            });
            return;
        }
        card(ui, |ui| {
            ui.horizontal(|ui| {
                gauge(ui, b.health_pct().map(|h| h.min(100.0)), "Battery health", 150.0, health_color);
                ui.add_space(14.0);
                ui.vertical(|ui| {
                    let h = b.health_pct();
                    ui.label(RichText::new(match h {
                        Some(h) if h >= 90.0 => "Excellent — like new",
                        Some(h) if h >= 80.0 => "Good",
                        Some(h) if h >= 60.0 => "Worn — shorter runtime",
                        Some(_) => "Badly degraded — replace",
                        None => "Capacity not reported",
                    }).size(22.0).strong());
                    kv_grid(ui, "batt", &[
                        ("Design capacity", format!("{:.1} Wh", b.design_mwh / 1000.0)),
                        ("Current full capacity", format!("{:.1} Wh", b.full_mwh / 1000.0)),
                        ("Charge cycles", if b.cycles > 0.0 { format!("{:.0}", b.cycles) } else { "Not reported by this laptop".into() }),
                        ("Chemistry", opt_str(&b.chemistry).to_string()),
                        ("Manufacturer", opt_str(&b.manufacturer).to_string()),
                        ("Manufacture date", opt_str(&b.manufacture_date).to_string()),
                        ("Serial", opt_str(&b.serial).to_string()),
                        ("Light-use runtime (est.)", if b.full_mwh > 0.0 { format!("≈ {:.1} h", b.full_mwh / 1000.0 / 9.0) } else { "—".into() }),
                    ]);
                });
            });
        });
        if b.history.len() >= 2 {
            card_titled(ui, Icon::Activity, "Capacity history (life cycle)", |ui| {
                let pts: Vec<[f64; 2]> = b
                    .history
                    .iter()
                    .enumerate()
                    .map(|(i, e)| [i as f64, (e.full_mwh / e.design_mwh.max(1.0) * 100.0).clamp(0.0, 110.0)])
                    .collect();
                Plot::new("batthist")
                    .height(160.0)
                    .allow_zoom(false)
                    .allow_drag(false)
                    .allow_scroll(false)
                    .include_y(0.0)
                    .include_y(105.0)
                    .show(ui, |p| p.line(plot_line(pts, pal().good, "Health %")));
                if let (Some(first), Some(last)) = (b.history.first(), b.history.last()) {
                    muted(ui, &format!("Tracked from {} ({:.1} Wh) to {} ({:.1} Wh)", first.date, first.full_mwh / 1000.0, last.date, last.full_mwh / 1000.0));
                }
            });
        }
        card_titled(ui, Icon::Bolt, "Live power", |ui| {
            let s = &self.sensor;
            let p = self.power;
            ui.horizontal(|ui| {
                pill(ui, match p.on_ac { Some(true) => "Plugged in (AC)", Some(false) => "On battery", None => "Power source unknown" }, if p.on_ac == Some(true) { pal().good } else { pal().warn });
                if let Some(pc) = p.percent {
                    pill(ui, &format!("{pc} %"), pal().accent);
                }
                if s.charging {
                    pill(ui, "Charging", pal().good);
                }
                if let Some(v) = s.volt.filter(|x| *x > 0.0) {
                    pill(ui, &format!("{:.2} V", v / 1000.0), pal().muted);
                }
            });
            let rate = if s.discharging { s.dis } else if s.charging { s.chg } else { None };
            ui.label(RichText::new(match rate {
                Some(r) if r > 0.0 => format!("{} {:.1} W", if s.discharging { "Drawing" } else { "Charging at" }, r / 1000.0),
                _ => "No live power-rate data (plug/unplug the charger to see it)".into(),
            }).size(18.0));
            if s.discharging {
                if let (Some(rem), Some(d)) = (s.rem, s.dis) {
                    if d > 500.0 {
                        muted(ui, &format!("Estimated remaining at this draw: {:.1} h", rem / d));
                    }
                }
            }
            let d: Vec<f64> = self.watt_hist.iter().copied().collect();
            sparkline(ui, &d, d.iter().cloned().fold(10.0, f64::max), pal().accent, 60.0);
            muted(ui, "Tip: unplug the charger and run the Stress test to see worst-case draw and battery stability.");
        });
    }

    // ============================================================ BENCHMARKS
    pub fn page_bench(&mut self, ui: &mut Ui) {
        heading(ui, "Benchmarks", "Measures real speed of CPU, memory, disk and GPU. Scores: 1000 pts ≈ AMD Ryzen 5 3600");
        let busy = self.busy();
        let vols: Vec<Volume> = self.inv.storage.as_ref().map(|s| s.volumes.iter().filter(|v| v.kind == "Fixed" && v.size > 0.0).cloned().collect()).unwrap_or_default();
        card(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.add_enabled_ui(!busy, |ui| {
                    if big_button(ui, "Run all (no stress)", pal().accent).clicked() {
                        self.bench = Default::default();
                        self.dirty = true;
                        self.queue = [Job::Cpu, Job::Mem, Job::Disk, Job::Gpu].into_iter().collect();
                        self.full_test = false;
                        if let Some(j) = self.queue.pop_front() {
                            self.start_job(j);
                        }
                    }
                    if ui.button("CPU").clicked() {
                        self.start_job(Job::Cpu);
                    }
                    if ui.button("Memory").clicked() {
                        self.start_job(Job::Mem);
                    }
                    if ui.button("Disk").clicked() {
                        self.start_job(Job::Disk);
                    }
                    if ui.button("GPU").clicked() {
                        self.start_job(Job::Gpu);
                    }
                });
                ui.separator();
                ui.label("Disk test on");
                egui::ComboBox::from_id_salt("disk_letter").selected_text(self.disk_letter.clone()).show_ui(ui, |ui| {
                    for v in &vols {
                        let l = format!("{}:", v.letter);
                        let label = format!("{l}  {}  ({} free)", if v.label.is_empty() { "Local disk" } else { &v.label }, gb(v.free));
                        ui.selectable_value(&mut self.disk_letter, l, label);
                    }
                });
                egui::ComboBox::from_id_salt("disk_size").selected_text(format!("{} GB", self.disk_size_mb / 1024)).show_ui(ui, |ui| {
                    for s in [512u64, 1024, 4096, 8192, 16384] {
                        ui.selectable_value(&mut self.disk_size_mb, s, if s < 1024 { "0.5 GB (fast)".to_string() } else { format!("{} GB{}", s / 1024, if s >= 8192 { " (reveals SSD cache limit)" } else { "" }) });
                    }
                });
            });
            muted(ui, "The disk test writes a temporary file (deleted afterwards). Larger sizes expose SSDs that slow down once their fast cache fills.");
        });

        let b = self.bench.clone();
        if let Some(c) = &b.cpu {
            card_titled(ui, Icon::Cpu, &format!("Processor  ·  {} threads{}", c.threads, if crate::bench::has_avx2() { "  ·  AVX2" } else { "" }), |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 30.0;
                    gauge(ui, Some(score::cpu_single_score(c)), "Single-core", 120.0, score_color);
                    gauge(ui, Some(score::cpu_multi_score(c)), "Multi-core", 120.0, score_color);
                    ui.vertical(|ui| {
                        kv_grid(ui, "cpub", &[
                            ("Single-core", format!("{:.0} pts", c.single_pts)),
                            ("Multi-core", format!("{:.0} pts", c.multi_pts)),
                            ("Integer", format!("{:.0} → {:.0} M ops/s (1 → all cores)", c.single_int, c.multi_int)),
                            ("Floating point", format!("{:.1} → {:.0} GFLOPS", c.single_float, c.multi_float)),
                            ("Sorting", format!("{:.0} → {:.0} M keys/s", c.single_sort, c.multi_sort)),
                            ("Multi-core scaling", format!("{:.1}× over single", c.multi_pts / c.single_pts.max(1.0))),
                        ]);
                    });
                });
            });
        }
        if let Some(m) = &b.mem {
            card_titled(ui, Icon::Memory, "Memory", |ui| {
                kv_grid(ui, "memb", &[
                    ("Read bandwidth", format!("{:.1} GB/s", m.read_gbs)),
                    ("Write bandwidth", format!("{:.1} GB/s", m.write_gbs)),
                    ("Copy bandwidth", format!("{:.1} GB/s", m.copy_gbs)),
                    ("Random access latency", format!("{:.0} ns", m.latency_ns)),
                    ("Tested", format!("{:.0} MB", m.tested_mb)),
                ]);
            });
        }
        if let Some(d) = &b.disk {
            card_titled(ui, Icon::Storage, &format!("Disk {}", d.drive), |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.spacing_mut().item_spacing.x = 30.0;
                    gauge(ui, Some(score::disk_score(d)), "Disk score", 120.0, score_color);
                    ui.vertical(|ui| {
                        kv_grid(ui, "diskb", &[
                            ("Sequential read", format!("{:.0} MB/s", d.seq_read)),
                            ("Sequential write", format!("{:.0} MB/s", d.seq_write)),
                            ("Random 4K read (QD1)", format!("{:.0} IOPS  ({:.0} µs)", d.rnd_read_iops, d.rnd_read_lat_us)),
                            ("Random 4K write (QD1)", format!("{:.0} IOPS", d.rnd_write_iops)),
                            ("Class", (if d.seq_read > 2800.0 { "Fast NVMe" } else if d.seq_read > 1200.0 { "NVMe" } else if d.seq_read > 350.0 { "SATA SSD" } else { "Hard disk / very slow" }).to_string()),
                        ]);
                        if let Some((f, s)) = d.cache_drop {
                            ui.horizontal(|ui| {
                                icons::draw_inline(ui, Icon::Warn, 15.0, pal().warn);
                                ui.label(RichText::new(format!("Write speed dropped from {f:.0} to {s:.0} MB/s once the fast cache filled")).color(pal().warn));
                            });
                        }
                    });
                });
                if d.write_curve.len() > 3 {
                    muted(ui, "Sequential write speed over time (MB/s)");
                    let pts: Vec<[f64; 2]> = d.write_curve.iter().enumerate().map(|(i, v)| [i as f64, *v]).collect();
                    Plot::new("wcurve").height(130.0).allow_zoom(false).allow_drag(false).allow_scroll(false).include_y(0.0).show(ui, |p| p.line(plot_line(pts, pal().accent, "MB/s")));
                }
            });
        }
        if let Some(g) = &b.gpu {
            card_titled(ui, Icon::Gpu, "Graphics (DirectX 12 compute)", |ui| {
                if g.is_empty() {
                    ui.label(RichText::new("No DirectX 12 GPU found. Install / update the graphics driver.").color(pal().warn));
                }
                for r in g {
                    ui.horizontal(|ui| {
                        gauge(ui, if r.error.is_none() { Some(score::gpu_score(r.tflops)) } else { None }, &r.kind, 100.0, score_color);
                        ui.vertical(|ui| {
                            ui.label(RichText::new(&r.name).size(16.0).strong());
                            match &r.error {
                                Some(e) => {
                                    ui.label(RichText::new(format!("Failed: {e}")).color(pal().bad));
                                }
                                None => {
                                    ui.label(format!("{:.2} TFLOPS FP32   ·   {:.0} GB/s memory bandwidth   ·   {}", r.tflops, r.bw_gbs, r.backend));
                                }
                            }
                        });
                    });
                }
            });
        }
        if b.cpu.is_none() && b.mem.is_none() && b.disk.is_none() && b.gpu.is_none() {
            muted(ui, "No benchmark results yet — press “Run all”.");
        }
    }

    // ============================================================ STRESS
    pub fn page_stress(&mut self, ui: &mut Ui) {
        heading(ui, "Stress & cooling", "Loads every core (and the GPU) to check temperature, throttling and fan behaviour");
        let running = self.task.as_ref().map_or(false, |t| t.job == Job::Stress);
        card(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.add_enabled_ui(!self.busy(), |ui| {
                    if big_button(ui, "Start stress test", pal().warn).clicked() {
                        self.start_job(Job::Stress);
                    }
                    ui.label("Duration");
                    egui::ComboBox::from_id_salt("stress_secs").selected_text(format!("{} min", self.stress_secs as f32 / 60.0)).show_ui(ui, |ui| {
                        for s in [60u64, 120, 300, 600, 900] {
                            ui.selectable_value(&mut self.stress_secs, s, format!("{} min", s as f32 / 60.0));
                        }
                    });
                    ui.checkbox(&mut self.stress_gpu, "Also load the GPU");
                });
                if running && ui.button("Stop").clicked() {
                    self.cancel_task();
                }
            });
            muted(ui, "Keep the laptop on a hard desk, plugged in, with the lid open. Listen to the fans: they should ramp up smoothly with no grinding, rattling or clicking.");
        });
        // Live fan & sensor strip
        if self.sensor.gpu_temp.is_some() || self.sensor.temp.is_some() || self.sensor.fan.is_some() {
            card_titled(ui, Icon::Fan, "Live cooling sensors", |ui| {
                ui.horizontal_wrapped(|ui| {
                    if let Some(t) = self.sensor.temp {
                        pill(ui, &format!("CPU {t:.0} °C"), if t > 88.0 { pal().bad } else { pal().accent });
                    }
                    if let Some(f) = self.sensor.fan {
                        pill(ui, &format!("System fan {f:.0} RPM"), pal().good);
                    }
                    if let Some(gt) = self.sensor.gpu_temp {
                        pill(ui, &format!("GPU {gt:.0} °C"), if gt > 85.0 { pal().bad } else { pal().good });
                    }
                    if let Some(gf) = self.sensor.gpu_fan_pct {
                        pill(ui, &format!("GPU fan {gf:.0}%"), pal().accent);
                    }
                    if let Some(gp) = self.sensor.gpu_power_w {
                        pill(ui, &format!("GPU power {gp:.0} W"), pal().muted);
                    }
                    if let Some(gl) = self.sensor.gpu_load {
                        pill(ui, &format!("GPU load {gl:.0}%"), pal().muted);
                    }
                });
            });
        }
        let samples = if running || self.bench.stress.is_none() { self.stress_live.clone() } else { self.bench.stress.as_ref().map(|s| s.samples.clone()).unwrap_or_default() };
        if samples.len() > 1 {
            card(ui, |ui| {
                let mhz: Vec<[f64; 2]> = samples.iter().filter_map(|s| s.mhz.map(|m| [s.t, m])).collect();
                let temp: Vec<[f64; 2]> = samples.iter().filter_map(|s| s.temp.map(|m| [s.t, m])).collect();
                let gtemp: Vec<[f64; 2]> = samples.iter().filter_map(|s| s.gpu_temp.map(|m| [s.t, m])).collect();
                let gfan: Vec<[f64; 2]> = samples.iter().filter_map(|s| s.gpu_fan.map(|m| [s.t, m])).collect();
                let cpu: Vec<[f64; 2]> = samples.iter().map(|s| [s.t, s.cpu]).collect();
                ui.columns(2, |c| {
                    c[0].label(RichText::new("CPU clock (MHz)").strong());
                    Plot::new("clk").height(165.0).allow_zoom(false).allow_drag(false).allow_scroll(false).show(&mut c[0], |p| p.line(plot_line(mhz.clone(), pal().accent, "MHz")));
                    c[1].label(RichText::new("Temperatures (°C)").strong());
                    if temp.is_empty() && gtemp.is_empty() {
                        muted(&mut c[1], "No temperature sensor exposed to Windows. Install HWiNFO or LibreHardwareMonitor (Software tab) for exact readings.");
                    } else {
                        Plot::new("tmp").height(165.0).allow_zoom(false).allow_drag(false).allow_scroll(false).show(&mut c[1], |p| {
                            if !temp.is_empty() {
                                p.line(plot_line(temp.clone(), pal().bad, "CPU °C"));
                            }
                            if !gtemp.is_empty() {
                                p.line(plot_line(gtemp.clone(), pal().warn, "GPU °C"));
                            }
                        });
                    }
                });
                ui.columns(if gfan.is_empty() { 1 } else { 2 }, |c| {
                    c[0].label(RichText::new("CPU load (%)").strong());
                    Plot::new("load").height(85.0).allow_zoom(false).allow_drag(false).allow_scroll(false).include_y(0.0).include_y(100.0).show(&mut c[0], |p| p.line(plot_line(cpu, pal().accent2, "%")));
                    if !gfan.is_empty() {
                        c[1].label(RichText::new("GPU fan (%)").strong());
                        Plot::new("gfan").height(85.0).allow_zoom(false).allow_drag(false).allow_scroll(false).include_y(0.0).include_y(100.0).show(&mut c[1], |p| p.line(plot_line(gfan, pal().good, "Fan %")));
                    }
                });
            });
        }
        if let (false, Some(s)) = (running, self.bench.stress.clone()) {
            card_titled(ui, Icon::Report, "Result", |ui| {
                let verdict = if s.throttled { ("Throttles or runs hot under sustained load", pal().warn) } else { ("Cooling holds up well", pal().good) };
                ui.label(RichText::new(verdict.0).size(20.0).strong().color(verdict.1));
                kv_grid(ui, "stressr", &[
                    ("Duration / load", format!("{:.0} s · CPU{}", s.secs, if s.gpu_load { " + GPU" } else { "" })),
                    ("Clock at start → end", format!("{} → {} MHz", s.start_mhz.map_or("?".into(), |x| format!("{x:.0}")), s.end_mhz.map_or("?".into(), |x| format!("{x:.0}")))),
                    ("Sustained performance", s.retention.map_or("n/a".into(), |r| format!("{r:.0} % of the initial clock"))),
                    ("Lowest clock", s.min_mhz.map_or("n/a".into(), |x| format!("{x:.0} MHz"))),
                    ("CPU peak temperature", s.max_temp.map_or("sensor not exposed".into(), |t| format!("{t:.0} °C"))),
                    ("GPU peak temperature", s.max_gpu_temp.map_or("n/a".into(), |t| format!("{t:.0} °C"))),
                    ("GPU peak fan / power", format!("{} / {}", s.max_gpu_fan.map_or("n/a".into(), |f| format!("{f:.0}%")), s.max_gpu_power.map_or("n/a".into(), |p| format!("{p:.0} W")))),
                    ("System fan RPM", self.sensor.fan.map_or("not exposed by Windows — check by ear or HWiNFO".into(), |f| format!("{f:.0}"))),
                ]);
            });
        } else if samples.is_empty() {
            muted(ui, "No stress test run yet.");
        }
        card_titled(ui, Icon::Wrench, "Deep fan & thermal tools", |ui| {
            ui.horizontal_wrapped(|ui| {
                muted(ui, "If Windows hides EC fan RPM or CPU temps on this laptop, install:");
                if ui.button("HWiNFO").clicked() {
                    self.inst.selected.insert("REALiX.HWiNFO".into());
                    self.page = Page::Software;
                }
                if ui.button("LibreHardwareMonitor (GitHub)").clicked() {
                    self.inst.selected.insert("LibreHardwareMonitor.LibreHardwareMonitor".into());
                    self.page = Page::Software;
                }
                if ui.button("FanControl (GitHub)").clicked() {
                    self.inst.selected.insert("Rem0o.FanControl".into());
                    self.page = Page::Software;
                }
            });
        });
    }

    // ============================================================ HANDS-ON
    pub fn page_hands(&mut self, ui: &mut Ui) {
        heading(ui, "Hands-on tests", "Things software cannot judge alone: keyboard, touchpad, screen, audio, ports and condition");
        ui.horizontal_wrapped(|ui| {
            for (i, n) in ["Checklist", "Keyboard", "Touchpad", "Screen & audio"].iter().enumerate() {
                ui.selectable_value(&mut self.hands_tab, i, *n);
            }
        });
        ui.add_space(6.0);
        match self.hands_tab {
            0 => {
                card(ui, |ui| {
                    let mut changed = false;
                    for (i, m) in MANUAL.iter().enumerate() {
                        ui.horizontal(|ui| {
                            let cur = self.manual[i];
                            if ui.selectable_label(cur == Check::Pass, RichText::new("  Pass  ").color(if cur == Check::Pass { pal().good } else { pal().muted })).clicked() {
                                self.manual[i] = if cur == Check::Pass { Check::Untested } else { Check::Pass };
                                changed = true;
                            }
                            if ui.selectable_label(cur == Check::Fail, RichText::new("  Fail  ").color(if cur == Check::Fail { pal().bad } else { pal().muted })).clicked() {
                                self.manual[i] = if cur == Check::Fail { Check::Untested } else { Check::Fail };
                                changed = true;
                            }
                            ui.vertical(|ui| {
                                ui.label(RichText::new(m.label).strong());
                                muted(ui, m.hint);
                            });
                        });
                        ui.separator();
                    }
                    if changed {
                        self.dirty = true;
                    }
                });
            }
            1 => {
                card(ui, |ui| {
                    ui.horizontal_wrapped(|ui| {
                        muted(ui, "Press every key (keep this window focused). Pressed keys turn green.");
                        ui.separator();
                        ui.selectable_value(&mut self.kb.azerty, false, "QWERTY");
                        ui.selectable_value(&mut self.kb.azerty, true, "AZERTY");
                    });
                    muted(ui, "Fn / Win / Caps Lock cannot always be detected by software — test them separately.");
                    ui.add_space(6.0);
                    let (done, total) = manual::draw_keyboard(ui, &self.kb);
                    ui.add_space(6.0);
                    ui.horizontal(|ui| {
                        pill(ui, &format!("{done} / {total} keys detected"), if done == total { pal().good } else { pal().accent });
                        if ui.button("Reset").clicked() {
                            let az = self.kb.azerty;
                            self.kb = Default::default();
                            self.kb.azerty = az;
                        }
                        if done == total && ui.button("Mark keyboard as passed").clicked() {
                            if let Some(i) = MANUAL.iter().position(|m| m.key == "keyboard") {
                                self.manual[i] = Check::Pass;
                                self.dirty = true;
                            }
                        }
                    });
                });
            }
            2 => {
                card(ui, |ui| {
                    manual::draw_touchpad(ui, &mut self.touch);
                    let t = &self.touch;
                    if t.moved && t.left && t.right && t.scroll && ui.button("Mark touchpad as passed").clicked() {
                        if let Some(i) = MANUAL.iter().position(|m| m.key == "touchpad") {
                            self.manual[i] = Check::Pass;
                            self.dirty = true;
                        }
                    }
                });
            }
            _ => {
                card_titled(ui, Icon::Display, "Display dead-pixel & bleed test", |ui| {
                    muted(ui, "Full-screen solid colours and patterns reveal dead / stuck pixels, backlight bleed and dirty spots. Click / Space to advance, Esc to exit.");
                    if big_button(ui, "Start full-screen display test", pal().accent).clicked() {
                        self.display_step = Some(0);
                        self.display_started = std::time::Instant::now();
                        self.ctx.send_viewport_cmd(egui::ViewportCommand::Fullscreen(true));
                    }
                });
                card_titled(ui, Icon::Speaker, "Stereo speaker test", |ui| {
                    muted(ui, "Listen for clear sound from each speaker with no rattling or crackling.");
                    ui.horizontal_wrapped(|ui| {
                        if ui.button("Left -> Right -> Both").clicked() {
                            manual::play_stereo_test("both");
                        }
                        if ui.button("Left only").clicked() {
                            manual::play_stereo_test("left");
                        }
                        if ui.button("Right only").clicked() {
                            manual::play_stereo_test("right");
                        }
                        if ui.button("Frequency sweep").clicked() {
                            manual::play_stereo_test("sweep");
                        }
                    });
                });
                card_titled(ui, Icon::Camera, "Camera, microphone & Windows tools", |ui| {
                    ui.horizontal_wrapped(|ui| {
                        if ui.button("Sound settings (mic level)").clicked() {
                            util::open_path("ms-settings:sound");
                        }
                        if ui.button("Open camera").clicked() {
                            util::open_path("microsoft.windows.camera:");
                        }
                        if ui.button("Display settings").clicked() {
                            util::open_path("ms-settings:display");
                        }
                        if ui.button("Device Manager").clicked() {
                            util::open_path("devmgmt.msc");
                        }
                        if ui.button("Battery report (HTML)").clicked() {
                            let p = std::env::temp_dir().join("battery-report.html");
                            let _ = util::hidden_cmd("powercfg").args(["/batteryreport", "/output"]).arg(&p).output();
                            util::open_path(&p.display().to_string());
                        }
                    });
                });
            }
        }
    }

    // ============================================================ SOFTWARE
    pub fn page_software(&mut self, ui: &mut Ui) {
        self.ensure_installer_detected();
        heading(ui, "Software", "Bulk-install missing essentials via winget or launch the top open-source GitHub bulk installers");
        if self.inst.winget == Some(false) {
            card(ui, |ui| {
                ui.label(RichText::new("winget (Windows Package Manager) was not found.").color(pal().warn).size(16.0));
                muted(ui, "Install “App Installer” from the Microsoft Store, or download winget from GitHub.");
                ui.horizontal(|ui| {
                    if ui.button("Open Microsoft Store page").clicked() {
                        util::open_path("ms-windows-store://pdp/?productid=9NBLGGH4NNS1");
                    }
                    if ui.button("winget on GitHub").clicked() {
                        util::open_path("https://github.com/microsoft/winget-cli/releases/latest");
                    }
                    if ui.button("Re-check").clicked() {
                        self.inst.winget = None;
                        self.inst.detected = false;
                    }
                });
            });
        }

        // Open-source GitHub bulk installer spotlight
        card_titled(ui, Icon::Download, "Best GitHub bulk-installer tools", |ui| {
            ui.columns(3, |c| {
                c[0].label(RichText::new("UniGetUI (WingetUI)").strong());
                muted(&mut c[0], "Top open-source GUI for bulk install & update across winget, Scoop & Chocolatey.");
                c[0].horizontal(|ui| {
                    if ui.button("Select to install").clicked() {
                        self.inst.selected.insert("Devolutions.UniGetUI".into());
                    }
                    if ui.link("GitHub").clicked() {
                        util::open_path("https://github.com/Devolutions/UniGetUI");
                    }
                });

                c[1].label(RichText::new("Chris Titus Tech WinUtil").strong());
                muted(&mut c[1], "Famous PowerShell bulk installer, Windows updater & debloat toolbox.");
                c[1].horizontal(|ui| {
                    if ui.button("Launch WinUtil").clicked() {
                        self.inst.confirm_winutil = true;
                    }
                    if ui.link("GitHub").clicked() {
                        util::open_path("https://github.com/ChrisTitusTech/winutil");
                    }
                });

                c[2].label(RichText::new("Scoop + Snappy Drivers").strong());
                muted(&mut c[2], "CLI portable installer & open-source bulk offline/online driver installer.");
                c[2].horizontal(|ui| {
                    if ui.button("Install Scoop").clicked() {
                        self.inst.confirm_scoop = true;
                    }
                    if ui.link("GitHub").clicked() {
                        util::open_path("https://github.com/ScoopInstaller/Scoop");
                    }
                });
            });
        });

        // Confirmation modals for external PowerShell launchers
        if self.inst.confirm_winutil {
            egui::Window::new("Launch Chris Titus Tech WinUtil")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ui.ctx(), |ui| {
                    ui.label("This opens a visible PowerShell window and runs the official WinUtil command:");
                    ui.code("irm https://christitus.com/win | iex");
                    muted(ui, "Review anything you run on a client PC. Internet connection required.");
                    ui.horizontal(|ui| {
                        if big_button(ui, "Launch", pal().accent).clicked() {
                            installer::launch_winutil();
                            self.inst.confirm_winutil = false;
                        }
                        if ui.button("Cancel").clicked() {
                            self.inst.confirm_winutil = false;
                        }
                    });
                });
        }
        if self.inst.confirm_scoop {
            egui::Window::new("Install Scoop")
                .collapsible(false)
                .resizable(false)
                .anchor(egui::Align2::CENTER_CENTER, [0.0, 0.0])
                .show(ui.ctx(), |ui| {
                    ui.label("This opens a visible PowerShell window and runs Scoop's official installer:");
                    ui.code("Invoke-RestMethod -Uri https://get.scoop.sh | Invoke-Expression");
                    ui.horizontal(|ui| {
                        if big_button(ui, "Install", pal().accent).clicked() {
                            installer::launch_scoop();
                            self.inst.confirm_scoop = false;
                        }
                        if ui.button("Cancel").clicked() {
                            self.inst.confirm_scoop = false;
                        }
                    });
                });
        }

        let running = self.inst.running;
        card(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                let n = self.inst.selected.iter().filter(|id| !self.inst.installed.contains(*id)).count();
                ui.add_enabled_ui(!running && self.inst.winget != Some(false), |ui| {
                    if big_button(ui, &format!("Install selected ({n})"), pal().good).clicked() && n > 0 {
                        let list: Vec<&'static installer::AppDef> = installer::CATALOG.iter().filter(|a| self.inst.selected.contains(a.id) && !self.inst.installed.contains(a.id)).collect();
                        let cancel = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
                        self.inst.cancel = Some(cancel.clone());
                        self.inst.running = true;
                        self.inst.log.clear();
                        installer::install_many(list, self.tx.clone(), self.ctx.clone(), cancel, self.inst.active_pid.clone());
                    }
                    if ui.button("Update all installed").clicked() {
                        let cancel = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
                        self.inst.cancel = Some(cancel.clone());
                        self.inst.running = true;
                        self.inst.log.clear();
                        installer::upgrade_all(self.tx.clone(), self.ctx.clone(), cancel, self.inst.active_pid.clone());
                    }
                });
                if running && ui.button("Stop").clicked() {
                    if let Some(c) = &self.inst.cancel {
                        c.store(true, std::sync::atomic::Ordering::Relaxed);
                    }
                    installer::kill_active(&self.inst.active_pid);
                }
                if ui.button("Export .json").on_hover_text("Reuse on any PC with: winget import -i file.json").clicked() {
                    let ids: Vec<&str> = installer::CATALOG.iter().filter(|a| self.inst.selected.contains(a.id)).map(|a| a.id).collect();
                    let p = std::env::var("USERPROFILE").map(|p| std::path::PathBuf::from(p).join("Desktop")).unwrap_or_default().join("winget-selection.json");
                    match installer::export_json(&p, &ids) {
                        Ok(_) => self.toast(format!("Saved {}", p.display())),
                        Err(e) => self.toast(format!("Could not save: {e}")),
                    }
                }
                if ui.button("Clear selection").clicked() {
                    self.inst.selected.clear();
                }
                ui.add(egui::TextEdit::singleline(&mut self.inst.filter).hint_text("Filter software…").desired_width(170.0));
            });
            ui.horizontal_wrapped(|ui| {
                muted(ui, "Client presets:");
                for pr in installer::PRESETS {
                    if ui.small_button(pr.label).clicked() {
                        self.inst.selected = pr.ids.iter().map(|s| s.to_string()).collect();
                    }
                }
            });
            if !self.inst.detected {
                loading(ui, "Scanning already-installed apps via winget…");
            } else {
                muted(ui, &format!("{} catalog apps already detected on this PC.", self.inst.installed.len()));
            }
        });

        let filter = self.inst.filter.to_lowercase();
        for cat in installer::CATS {
            let apps: Vec<&installer::AppDef> = installer::CATALOG
                .iter()
                .filter(|a| a.cat == *cat && (filter.is_empty() || a.name.to_lowercase().contains(&filter) || a.desc.to_lowercase().contains(&filter) || a.id.to_lowercase().contains(&filter)))
                .collect();
            if apps.is_empty() {
                continue;
            }
            egui::CollapsingHeader::new(RichText::new(format!("{cat}  ({})", apps.len())).size(15.5).strong())
                .default_open(*cat == "Essentials" || *cat == "Diagnostics & Benchmarks" || *cat == "Drivers & Bulk installers" || !filter.is_empty())
                .show(ui, |ui| {
                    for a in apps {
                        ui.horizontal(|ui| {
                            let installed = self.inst.installed.contains(a.id);
                            let mut sel = self.inst.selected.contains(a.id);
                            if ui.add_enabled(!installed, egui::Checkbox::new(&mut sel, "")).changed() {
                                if sel {
                                    self.inst.selected.insert(a.id.to_string());
                                } else {
                                    self.inst.selected.remove(a.id);
                                }
                            }
                            ui.label(RichText::new(a.name).strong());
                            muted(ui, a.desc);
                            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                                match self.inst.status.get(a.id) {
                                    Some(InstStatus::Running) => {
                                        ui.spinner();
                                        pill(ui, "installing", pal().accent);
                                    }
                                    Some(InstStatus::Queued) => pill(ui, "queued", pal().muted),
                                    Some(InstStatus::Failed(c)) => pill(ui, &format!("failed ({c})"), pal().bad),
                                    _ if installed => pill(ui, "installed", pal().good),
                                    _ => {}
                                }
                                if a.rec {
                                    pill(ui, "recommended", pal().accent2);
                                }
                            });
                        });
                    }
                });
        }
        if !self.inst.log.is_empty() {
            card_titled(ui, Icon::Report, "Installer log", |ui| {
                egui::ScrollArea::vertical().max_height(220.0).stick_to_bottom(true).show(ui, |ui| {
                    for l in &self.inst.log {
                        ui.label(RichText::new(l).monospace().size(12.0).color(pal().muted));
                    }
                });
            });
        }
    }

    // ============================================================ AI INSPECTOR
    pub fn page_ai(&mut self, ui: &mut Ui) {
        use crate::ai::{self, AiMessage, AiProvider};
        let p = pal();
        heading(ui, "AI Inspector", "Deep forensic analysis — works 100% offline, or connect Gemini / OpenAI / Groq / Ollama");

        let inv = self.inv.clone();
        let bench = self.bench.clone();
        let verdict = self.verdict.clone();
        let manual = self.manual.clone();
        let report = ai::analyze_offline(&inv, &bench, &verdict, &manual);

        // Top forensic summary
        card_titled(ui, Icon::Sparkle, "Forensic Deep Scan (instant · offline)", |ui| {
            if !inv.complete() {
                loading(ui, "Scanning hardware before running forensic checks…");
                return;
            }
            ui.horizontal_wrapped(|ui| {
                pill(ui, report.trust_grade, buy_color(verdict.buy));
                pill(ui, &report.age_summary, p.accent);
            });
            ui.add_space(6.0);
            ui.columns(2, |cols| {
                cols[0].set_max_width(cols[0].available_width() - 8.0);
                cols[0].label(RichText::new("Authenticity & usage cross-check").strong());
                if report.authenticity_notes.is_empty() {
                    muted(&mut cols[0], "No anomalies detected yet (install bundled smartmontools + run as Admin for drive hours).");
                } else {
                    for n in &report.authenticity_notes {
                        cols[0].label(format!("• {n}"));
                    }
                }
                cols[0].add_space(6.0);
                cols[0].label(RichText::new("Bottlenecks detected").strong());
                for b in &report.bottlenecks {
                    cols[0].label(format!("• {b}"));
                }

                cols[1].label(RichText::new("Best upgrade path").strong());
                for u in &report.upgrades {
                    cols[1].label(format!("• {u}"));
                }
                cols[1].add_space(6.0);
                cols[1].label(RichText::new("Seller negotiation points").strong());
                for n in &report.negotiation {
                    cols[1].label(format!("• {n}"));
                }
            });
            ui.add_space(6.0);
            ui.separator();
            ui.label(RichText::new("Real-world game & workload outlook").strong());
            egui::Grid::new("ai_workloads").num_columns(3).spacing([18.0, 6.0]).show(ui, |ui| {
                for (name, rating, desc) in &report.workloads {
                    ui.label(RichText::new(*name).strong());
                    let col = match *rating {
                        "Excellent" | "Great" => p.good,
                        "Good" | "Playable" | "Medium" | "1080p OK" => p.accent,
                        _ => p.warn,
                    };
                    pill(ui, rating, col);
                    muted(ui, desc);
                    ui.end_row();
                }
            });
        });

        // AI Provider settings + Chat
        card_titled(ui, Icon::Cpu, "Ask the AI Technician", |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label("Engine:");
                for prov in [AiProvider::Offline, AiProvider::Gemini, AiProvider::OpenAiCompat, AiProvider::Ollama] {
                    if ui.selectable_label(self.ai.provider == prov, prov.name()).clicked() {
                        self.ai.provider = prov;
                        self.ai.model = prov.default_model().to_string();
                        self.ai.endpoint = prov.default_endpoint().to_string();
                        self.ai.show_settings = prov != AiProvider::Offline;
                    }
                }
                if self.ai.provider != AiProvider::Offline {
                    if ui.small_button(if self.ai.show_settings { "Hide API settings" } else { "API settings" }).clicked() {
                        self.ai.show_settings = !self.ai.show_settings;
                    }
                }
                if ui.small_button("Copy JSON dossier").on_hover_text("Copy all deep specs as JSON to paste into ChatGPT / Gemini / Claude").clicked() {
                    let j = ai::build_dossier(&inv, &bench, &verdict, &manual);
                    ui.ctx().copy_text(j);
                    self.toast("Copied full diagnostic JSON dossier to clipboard");
                }
            });

            if self.ai.provider != AiProvider::Offline && self.ai.show_settings {
                egui::Frame::none()
                    .fill(p.chart_bg)
                    .stroke(egui::Stroke::new(1.0_f32, p.line))
                    .rounding(egui::Rounding::same(10.0))
                    .inner_margin(egui::Margin::same(12.0))
                    .show(ui, |ui| {
                        egui::Grid::new("ai_cfg").num_columns(2).spacing([14.0, 8.0]).show(ui, |ui| {
                            if self.ai.provider != AiProvider::Ollama {
                                ui.label("API Key");
                                ui.add(egui::TextEdit::singleline(&mut self.ai.api_key).password(true).desired_width(360.0).hint_text("kept in memory only — never saved to client PC"));
                                ui.end_row();
                            }
                            ui.label("Model");
                            ui.add(egui::TextEdit::singleline(&mut self.ai.model).desired_width(260.0).hint_text(self.ai.provider.default_model()));
                            ui.end_row();
                            ui.label("Endpoint");
                            ui.add(egui::TextEdit::singleline(&mut self.ai.endpoint).desired_width(380.0).hint_text(self.ai.provider.default_endpoint()));
                            ui.end_row();
                        });
                        if self.ai.provider == AiProvider::Gemini {
                            muted(ui, "Tip: get a free Gemini API key at aistudio.google.com. For private local AI with no internet, install Ollama.");
                        } else if self.ai.provider == AiProvider::OpenAiCompat {
                            muted(ui, "Works with OpenAI, Groq (api.groq.com/openai/v1/chat/completions), OpenRouter, DeepSeek, or LM Studio.");
                        } else {
                            muted(ui, "Runs locally via Ollama (http://localhost:11434/api/chat) — 100% free & offline.");
                        }
                    });
            }

            // Quick prompts
            ui.horizontal_wrapped(|ui| {
                muted(ui, "Quick questions:");
                for q in [
                    "Give a complete deep audit",
                    "Is it really new or used?",
                    "What games can it run?",
                    "What should I upgrade first?",
                    "What should I negotiate with the seller?",
                    "How is the battery?",
                ] {
                    if ui.small_button(q).clicked() && !self.ai.busy {
                        self.ai.prompt = q.to_string();
                    }
                }
            });

            // Input row
            let mut submit = false;
            ui.horizontal(|ui| {
                let edit = ui.add(
                    egui::TextEdit::singleline(&mut self.ai.prompt)
                        .desired_width((ui.available_width() - 165.0).max(160.0))
                        .hint_text("Ask anything about this laptop (any language for live AI)…"),
                );
                if edit.lost_focus() && ui.input(|i| i.key_pressed(egui::Key::Enter)) {
                    submit = true;
                }
                ui.add_enabled_ui(!self.ai.busy, |ui| {
                    if big_button(ui, if self.ai.busy { "Thinking…" } else { "Ask AI" }, p.accent).clicked() {
                        submit = true;
                    }
                });
                if !self.ai.messages.is_empty() && ui.button("Clear").clicked() {
                    self.ai.messages.clear();
                }
            });
            if submit && !self.ai.prompt.trim().is_empty() && !self.ai.busy {
                let q = self.ai.prompt.trim().to_string();
                self.ai.prompt.clear();
                self.ai.messages.push(AiMessage { role: "user", text: q.clone(), source: "You" });
                if self.ai.provider == AiProvider::Offline {
                    let ans = ai::answer_offline(&q, &inv, &bench, &verdict, &manual);
                    self.ai.messages.push(AiMessage { role: "assistant", text: ans, source: AiProvider::Offline.name() });
                } else {
                    self.ai.busy = true;
                    let dossier = ai::build_dossier(&inv, &bench, &verdict, &manual);
                    ai::ask_live_async(
                        self.ai.provider,
                        self.ai.api_key.clone(),
                        self.ai.endpoint.clone(),
                        self.ai.model.clone(),
                        q,
                        dossier,
                        self.tx.clone(),
                        self.ctx.clone(),
                    );
                }
            }

            if self.ai.busy {
                loading(ui, "Sending diagnostic dossier and waiting for AI reply…");
            }
            if !self.ai.messages.is_empty() {
                ui.add_space(4.0);
                egui::ScrollArea::vertical().id_salt("ai_chat").max_height(320.0).stick_to_bottom(true).show(ui, |ui| {
                    for m in &self.ai.messages {
                        let (bg, border, label_col) = match m.role {
                            "user" => (p.card2, p.line, p.accent),
                            "system" => (Color32::from_rgba_unmultiplied(p.bad.r(), p.bad.g(), p.bad.b(), 24), p.bad, p.bad),
                            _ => (p.chart_bg, p.line, p.good),
                        };
                        egui::Frame::none()
                            .fill(bg)
                            .stroke(egui::Stroke::new(1.0_f32, border))
                            .rounding(egui::Rounding::same(10.0))
                            .inner_margin(egui::Margin::same(10.0))
                            .show(ui, |ui| {
                                ui.set_width(ui.available_width());
                                ui.label(RichText::new(m.source).size(11.5).strong().color(label_col));
                                ui.add(egui::Label::new(m.text.as_str()).wrap());
                            });
                        ui.add_space(4.0);
                    }
                });
            }
        });
    }

    // ============================================================ REPORT
    pub fn page_report(&mut self, ui: &mut Ui) {
        heading(ui, "Report", "A client-ready summary: save as HTML (print to PDF), or copy for WhatsApp / e-mail");
        card(ui, |ui| {
            ui.horizontal(|ui| {
                ui.label("Client name");
                ui.add(egui::TextEdit::singleline(&mut self.client).desired_width(300.0).hint_text("optional"));
            });
            ui.label("Technician notes");
            ui.add(egui::TextEdit::multiline(&mut self.notes).desired_rows(4).desired_width(f32::INFINITY).hint_text("Price discussed, accessories, anything the client should know…"));
            let ctx_r = ReportCtx { inv: &self.inv, bench: &self.bench, manual: &self.manual, verdict: &self.verdict, client: &self.client, notes: &self.notes };
            let mut action = 0;
            ui.horizontal(|ui| {
                if big_button(ui, "Save HTML report & open", pal().accent).clicked() {
                    action = 1;
                }
                if ui.button("Copy summary").clicked() {
                    action = 2;
                }
            });
            match action {
                1 => match report::save(&ctx_r) {
                    Ok(p) => {
                        util::open_path(&p.display().to_string());
                        self.toast = Some((format!("Report saved: {}", p.display()), std::time::Instant::now()));
                    }
                    Err(e) => self.toast = Some((format!("Could not save report: {e}"), std::time::Instant::now())),
                },
                2 => {
                    let t = report::summary_text(&ctx_r);
                    ui.ctx().copy_text(t);
                    self.toast = Some(("Summary copied to clipboard".into(), std::time::Instant::now()));
                }
                _ => {}
            }
        });
        let ctx_r = ReportCtx { inv: &self.inv, bench: &self.bench, manual: &self.manual, verdict: &self.verdict, client: &self.client, notes: &self.notes };
        let text = report::summary_text(&ctx_r);
        card_titled(ui, Icon::Report, "Preview", |ui| {
            ui.label(RichText::new(text).monospace().size(12.5));
        });
        let _ = Level::Good;
    }
}
