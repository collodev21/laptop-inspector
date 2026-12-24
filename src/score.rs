//! Turns raw inventory + benchmark numbers into scores, red flags and a buy / don't-buy verdict.
use crate::bench::{CpuResult, DiskResult, MemResult};
use crate::gpu::GpuResult;
use crate::icons::Icon;
use crate::inv::*;
use crate::stress::StressResult;

#[derive(Default, Clone, Debug)]
pub struct Bench {
    pub cpu: Option<CpuResult>,
    pub mem: Option<MemResult>,
    pub disk: Option<DiskResult>,
    pub gpu: Option<Vec<GpuResult>>,
    pub stress: Option<StressResult>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum Check {
    #[default]
    Untested,
    Pass,
    Fail,
}

pub struct ManualItem {
    pub key: &'static str,
    pub label: &'static str,
    pub hint: &'static str,
}

pub const MANUAL: &[ManualItem] = &[
    ManualItem { key: "screen_pixels", label: "Screen: no dead / stuck pixels, no scratches", hint: "Use the Display test (solid colours) in a dim room." },
    ManualItem { key: "screen_light", label: "Screen: even backlight, no bleed / yellow patches", hint: "Check the black and white full-screen tests; try brightness keys." },
    ManualItem { key: "keyboard", label: "Keyboard: every key works", hint: "Use the Keyboard test below." },
    ManualItem { key: "kb_light", label: "Keyboard backlight works (if equipped)", hint: "Toggle with the Fn key." },
    ManualItem { key: "touchpad", label: "Touchpad: move, click, scroll, gestures", hint: "Use the Touchpad test below." },
    ManualItem { key: "speakers", label: "Speakers: clear, left & right, no crackling", hint: "Play the test tone and a music video." },
    ManualItem { key: "mic", label: "Microphone works", hint: "Open Sound settings and watch the input level while talking." },
    ManualItem { key: "webcam", label: "Webcam works and is sharp", hint: "Use the Open camera button." },
    ManualItem { key: "wifi_bt", label: "Wi-Fi and Bluetooth connect properly", hint: "Join a network and pair a phone." },
    ManualItem { key: "ports", label: "All ports work: USB-A / USB-C / HDMI / audio jack / card reader", hint: "Test each with a USB stick, headphones, external screen." },
    ManualItem { key: "charger", label: "Charger fits firmly and the laptop charges", hint: "Wiggle the plug gently; check charging LED/percentage rises." },
    ManualItem { key: "fans", label: "Fans spin up under load, quiet at idle, no grinding", hint: "Listen during the Stress test." },
    ManualItem { key: "body", label: "Body & hinges: no cracks, loose hinge, stripped screws", hint: "Stripped/missing bottom screws can mean prior repair." },
    ManualItem { key: "locks", label: "No BIOS password / no account lock / not corporate-managed", hint: "Enter BIOS setup (F2/Del) and check Settings > Accounts > Access work or school." },
];

#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Debug)]
pub enum Level {
    Good,
    Info,
    Warn,
    Bad,
}

#[derive(Clone, Debug)]
pub struct Flag {
    pub level: Level,
    pub area: &'static str,
    pub title: String,
    pub detail: String,
    pub penalty: f64,
}

#[derive(Clone, Debug)]
pub struct UseCase {
    pub name: &'static str,
    pub icon: Icon,
    pub score: Option<f64>,
    pub label: String,
    pub blurb: String,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Buy {
    Great,
    Good,
    Caution,
    Avoid,
    Unknown,
}

#[derive(Clone, Debug)]
pub struct Verdict {
    pub buy: Buy,
    pub headline: String,
    pub health: f64,
    pub performance: Option<f64>,
    pub cpu_single: Option<f64>,
    pub cpu_multi: Option<f64>,
    pub ram: Option<f64>,
    pub disk: Option<f64>,
    pub gpu: Option<f64>,
    pub use_cases: Vec<UseCase>,
    pub flags: Vec<Flag>,
    pub is_laptop: bool,
}

fn interp(x: f64, pts: &[(f64, f64)]) -> f64 {
    if x <= pts[0].0 {
        return pts[0].1;
    }
    for w in pts.windows(2) {
        if x <= w[1].0 {
            let t = (x - w[0].0) / (w[1].0 - w[0].0);
            return w[0].1 + t * (w[1].1 - w[0].1);
        }
    }
    pts[pts.len() - 1].1
}

fn log_score(x: f64, lo: f64, hi: f64) -> f64 {
    if x <= 0.0 {
        return 0.0;
    }
    ((x / lo).log2() / (hi / lo).log2() * 100.0).clamp(0.0, 100.0)
}

pub fn cpu_single_score(c: &CpuResult) -> f64 {
    log_score(c.single_pts, 250.0, 2500.0)
}
pub fn cpu_multi_score(c: &CpuResult) -> f64 {
    log_score(c.multi_pts, 200.0, 4500.0)
}
pub fn gpu_score(tflops: f64) -> f64 {
    log_score(tflops, 0.3, 30.0)
}
pub fn ram_cap_score(bytes: f64) -> f64 {
    interp(bytes / 1_073_741_824.0, &[(2.0, 5.0), (4.0, 15.0), (8.0, 45.0), (16.0, 78.0), (32.0, 95.0), (64.0, 100.0)])
}
pub fn mem_bw_score(m: &MemResult) -> f64 {
    log_score(m.read_gbs, 6.0, 80.0)
}
pub fn disk_score(d: &DiskResult) -> f64 {
    let seq = interp(d.seq_read, &[(80.0, 4.0), (200.0, 18.0), (500.0, 48.0), (1500.0, 70.0), (3500.0, 88.0), (6500.0, 100.0)]);
    let rnd = interp(d.rnd_read_iops, &[(60.0, 4.0), (500.0, 12.0), (5000.0, 40.0), (12000.0, 62.0), (25000.0, 85.0), (50000.0, 100.0)]);
    let wr = interp(d.seq_write, &[(60.0, 4.0), (200.0, 25.0), (450.0, 50.0), (1500.0, 72.0), (3000.0, 90.0), (5000.0, 100.0)]);
    0.5 * seq + 0.25 * rnd + 0.25 * wr
}

fn weighted(parts: &[(Option<f64>, f64)]) -> Option<f64> {
    let (s, w) = parts.iter().filter_map(|(v, w)| v.map(|v| (v * w, *w))).fold((0.0, 0.0), |a, b| (a.0 + b.0, a.1 + b.1));
    if w > 0.0 {
        Some(s / w)
    } else {
        None
    }
}

pub fn label_for(score: f64, th: [f64; 3]) -> &'static str {
    if score >= th[0] {
        "Excellent"
    } else if score >= th[1] {
        "Good"
    } else if score >= th[2] {
        "Fair"
    } else {
        "Weak"
    }
}

pub fn is_laptop(core: &Core, battery: &Option<Battery>) -> bool {
    let types: Vec<u32> = core.system.chassis.split(',').filter_map(|s| s.trim().parse().ok()).collect();
    core.system.pc_type == 2.0
        || types.iter().any(|t| [8, 9, 10, 11, 12, 14, 18, 21, 30, 31, 32].contains(t))
        || battery.as_ref().map_or(false, |b| b.present)
}

fn flag(level: Level, area: &'static str, title: impl Into<String>, detail: impl Into<String>, penalty: f64) -> Flag {
    Flag { level, area, title: title.into(), detail: detail.into(), penalty }
}

pub fn evaluate(inv: &Inventory, b: &Bench, manual: &[Check]) -> Verdict {
    let core = inv.core();
    let mut flags: Vec<Flag> = vec![];
    let laptop = is_laptop(&core, &inv.battery);

    // ---------------- component scores
    let cpu_single = b.cpu.as_ref().map(cpu_single_score);
    let cpu_multi = b.cpu.as_ref().map(cpu_multi_score);
    let ram_total = core.ram.total_bytes();
    let ram = if ram_total > 0.0 {
        let cap = ram_cap_score(ram_total);
        Some(match &b.mem {
            Some(m) => 0.7 * cap + 0.3 * mem_bw_score(m),
            None => cap,
        })
    } else {
        None
    };
    let disk = match (&b.disk, &inv.storage) {
        (Some(d), _) => Some(disk_score(d)),
        (None, Some(s)) => s.disks.iter().filter(|d| !d.bus.eq_ignore_ascii_case("usb")).map(|d| if d.is_nvme() { 80.0 } else if d.is_hdd() { 10.0 } else { 52.0 }).fold(None, |m: Option<f64>, x| Some(m.map_or(x, |y| y.max(x)))),
        _ => None,
    };
    let gpu_best = b.gpu.as_ref().and_then(|g| g.iter().filter(|r| r.error.is_none()).map(|r| r.tflops).fold(None, |m: Option<f64>, x| Some(m.map_or(x, |y| y.max(x)))));
    let gpu = gpu_best.map(gpu_score);

    // battery
    let batt = inv.battery.as_ref().filter(|b| b.present);
    let batt_health = batt.and_then(|b| b.health_pct());
    let batt_score = batt.map(|bt| {
        let health = bt.health_pct().unwrap_or(85.0).min(100.0);
        let cap = interp(bt.design_mwh / 1000.0, &[(20.0, 20.0), (40.0, 50.0), (55.0, 75.0), (75.0, 95.0), (99.0, 100.0)]);
        0.6 * health + 0.4 * if bt.design_mwh > 0.0 { cap } else { 60.0 }
    });

    let refresh = inv.max_refresh.max(core.gpus.first().map_or(0.0, |g| g.refresh));
    let display_score = if refresh > 0.0 {
        Some(interp(refresh, &[(50.0, 30.0), (60.0, 55.0), (90.0, 75.0), (120.0, 88.0), (165.0, 100.0)]))
    } else {
        None
    };
    let thermal_factor = match &b.stress {
        Some(s) if s.throttled => 0.92,
        _ => 1.0,
    };

    // ---------------- use cases
    let mut use_cases = vec![];
    let gaming_est = if gpu.is_none() {
        core.gpus.iter().find(|g| !g.is_virtual()).map(|g| if g.is_discrete() { 52.0 } else { 24.0 })
    } else {
        gpu
    };
    let gaming = weighted(&[
        (gaming_est, 0.50),
        (cpu_single, 0.20),
        (cpu_multi, 0.12),
        (ram, 0.08),
        (disk, 0.04),
        (display_score, 0.06),
    ])
    .map(|s| s * thermal_factor);
    use_cases.push(UseCase {
        name: "Gaming",
        icon: Icon::Gaming,
        score: gaming,
        label: gaming
            .map(|g| {
                if g >= 76.0 {
                    "High-end: 1440p / high refresh, ultra settings"
                } else if g >= 60.0 {
                    "Great: 1080p high settings, modern AAA games"
                } else if g >= 46.0 {
                    "Decent: 1080p medium settings"
                } else if g >= 32.0 {
                    "Light gaming: esports titles at low settings"
                } else {
                    "Not suited to gaming"
                }
            })
            .unwrap_or("Run the benchmarks")
            .to_string(),
        blurb: if gpu.is_none() && gaming.is_some() { "Estimated from GPU model — run the GPU benchmark for exact numbers".into() } else { String::new() },
    });

    let study = weighted(&[(cpu_single, 0.30), (cpu_multi, 0.10), (ram, 0.25), (disk, 0.20), (batt_score.filter(|_| laptop), 0.15)]);
    use_cases.push(UseCase {
        name: "Study, office & browsing",
        icon: Icon::Study,
        score: study,
        label: study
            .map(|s| match label_for(s, [62.0, 47.0, 34.0]) {
                "Excellent" => "Excellent: instant, smooth, lots of tabs & apps",
                "Good" => "Good: handles everything office / school asks",
                "Fair" => "Fair: fine for basics, may feel slow with many tabs",
                _ => "Weak: will feel sluggish even for office work",
            })
            .unwrap_or("Run the benchmarks")
            .to_string(),
        blurb: String::new(),
    });

    let creative = weighted(&[(cpu_multi, 0.30), (cpu_single, 0.12), (ram, 0.20), (disk, 0.10), (gpu.or(gaming_est.map(|g| g * 0.8)), 0.23), (display_score, 0.05)]).map(|s| s * thermal_factor);
    use_cases.push(UseCase {
        name: "Programming, video & 3D",
        icon: Icon::Creative,
        score: creative,
        label: creative
            .map(|s| match label_for(s, [68.0, 52.0, 38.0]) {
                "Excellent" => "Excellent: 4K editing, compiling, rendering",
                "Good" => "Good: 1080p editing, coding, Photoshop-class work",
                "Fair" => "Fair: light editing & development only",
                _ => "Weak: avoid heavy creative or dev workloads",
            })
            .unwrap_or("Run the benchmarks")
            .to_string(),
        blurb: String::new(),
    });

    if laptop {
        let hours = batt.filter(|b| b.full_mwh > 0.0).map(|b| b.full_mwh / 1000.0 / 9.0);
        use_cases.push(UseCase {
            name: "Portability & battery",
            icon: Icon::Battery,
            score: batt_score,
            label: batt_score
                .map(|s| match label_for(s, [72.0, 55.0, 38.0]) {
                    "Excellent" => "Excellent: all-day mobility",
                    "Good" => "Good: a solid half-to-full day",
                    "Fair" => "Fair: bring the charger",
                    _ => "Weak: practically a desktop replacement",
                })
                .unwrap_or("No battery data")
                .to_string(),
            blurb: hours.map(|h| format!("≈ {:.1} h of light use (estimate from current capacity)", h)).unwrap_or_default(),
        });
    }

    // ---------------- flags
    if let Some(bt) = batt {
        if let Some(h) = batt_health {
            let wh = bt.full_mwh / 1000.0;
            let dwh = bt.design_mwh / 1000.0;
            if h >= 90.0 {
                flags.push(flag(Level::Good, "Battery", format!("Battery health excellent: {:.0}%", h.min(100.0)), format!("{:.1} Wh of {:.1} Wh design capacity", wh, dwh), 0.0));
            } else if h >= 80.0 {
                flags.push(flag(Level::Info, "Battery", format!("Battery health good: {:.0}%", h), format!("{:.1} Wh of {:.1} Wh — normal light ageing", wh, dwh), 2.0));
            } else if h >= 60.0 {
                flags.push(flag(Level::Warn, "Battery", format!("Battery is worn: {:.0}% of original capacity", h), format!("Only {:.1} Wh left of {:.1} Wh. Expect noticeably shorter runtime; negotiate the price or budget a replacement.", wh, dwh), 12.0));
            } else {
                flags.push(flag(Level::Bad, "Battery", format!("Battery is badly degraded: {:.0}%", h), format!("{:.1} Wh left of {:.1} Wh. Needs replacing soon.", wh, dwh), 25.0));
            }
        } else {
            flags.push(flag(Level::Info, "Battery", "Battery capacity not reported by firmware", "Could not read design vs. full capacity. Run a battery report manually.", 1.0));
        }
        if bt.cycles > 0.0 {
            if bt.cycles > 800.0 {
                flags.push(flag(Level::Bad, "Battery", format!("{:.0} charge cycles — heavily used", bt.cycles), "A new laptop should show < 10 cycles. This unit is well past typical battery life.", 15.0));
            } else if bt.cycles > 500.0 {
                flags.push(flag(Level::Warn, "Battery", format!("{:.0} charge cycles — well used", bt.cycles), "Typical batteries are rated for 500–1000 cycles.", 8.0));
            } else if bt.cycles > 50.0 {
                flags.push(flag(Level::Info, "Battery", format!("{:.0} charge cycles — used", bt.cycles), "Not a new unit. Compare with what the seller claims.", 2.0));
            } else {
                flags.push(flag(Level::Good, "Battery", format!("Only {:.0} charge cycles — practically new", bt.cycles), "", 0.0));
            }
        }
    } else if laptop {
        flags.push(flag(Level::Bad, "Battery", "No battery detected on a laptop", "Missing, dead or disconnected battery.", 25.0));
    }

    if let Some(st) = &inv.storage {
        for d in st.disks.iter().filter(|d| !d.bus.eq_ignore_ascii_case("usb")) {
            let tag = format!("{} ({})", d.name, d.kind());
            if !d.health.is_empty() && !d.health.eq_ignore_ascii_case("healthy") {
                flags.push(flag(Level::Bad, "Storage", format!("{tag}: Windows reports health = {}", d.health), "The drive is failing or degraded. Do not buy without replacing it.", 40.0));
            }
            if let Some(s) = &d.smart {
                if s.passed == Some(false) {
                    flags.push(flag(Level::Bad, "Storage", format!("{tag}: SMART self-assessment FAILED"), "The drive predicts its own failure.", 40.0));
                }
                if s.pending.unwrap_or(0.0) > 0.0 || s.uncorrectable.unwrap_or(0.0) > 0.0 {
                    flags.push(flag(Level::Bad, "Storage", format!("{tag}: pending/uncorrectable sectors"), "Bad sectors detected — data-loss risk.", 30.0));
                }
                if s.reallocated.unwrap_or(0.0) > 0.0 {
                    flags.push(flag(Level::Warn, "Storage", format!("{tag}: {:.0} reallocated sectors", s.reallocated.unwrap()), "The drive is already remapping bad blocks.", 10.0));
                }
                if s.media_errors.unwrap_or(0.0) > 0.0 {
                    flags.push(flag(Level::Warn, "Storage", format!("{tag}: {:.0} media errors", s.media_errors.unwrap()), "NVMe controller logged media/data-integrity errors.", 12.0));
                }
            }
            if d.read_errors_unc.unwrap_or(0.0) > 0.0 || d.write_errors_unc.unwrap_or(0.0) > 0.0 {
                flags.push(flag(
                    Level::Bad,
                    "Storage",
                    format!("{tag}: uncorrectable read/write errors"),
                    format!("uncorrected read {:.0}, write {:.0} — data-loss risk", d.read_errors_unc.unwrap_or(0.0), d.write_errors_unc.unwrap_or(0.0)),
                    30.0,
                ));
            } else if d.read_errors.unwrap_or(0.0) > 0.0 || d.write_errors.unwrap_or(0.0) > 0.0 {
                flags.push(flag(Level::Warn, "Storage", format!("{tag}: read/write errors logged"), format!("read {:.0}, write {:.0}", d.read_errors.unwrap_or(0.0), d.write_errors.unwrap_or(0.0)), 10.0));
            }
            if let Some(w) = d.wear_used() {
                if w >= 90.0 {
                    flags.push(flag(Level::Bad, "Storage", format!("{tag}: {w:.0}% of SSD life used"), "At end of rated endurance.", 35.0));
                } else if w >= 60.0 {
                    flags.push(flag(Level::Warn, "Storage", format!("{tag}: {w:.0}% of SSD life used"), "Heavily written. Not a new drive.", 12.0));
                } else if w >= 10.0 {
                    flags.push(flag(Level::Info, "Storage", format!("{tag}: {w:.0}% SSD wear"), "Some use, plenty of life left.", 2.0));
                } else {
                    flags.push(flag(Level::Good, "Storage", format!("{tag}: SSD wear {w:.0}% — like new"), "", 0.0));
                }
            }
            if let Some(h) = d.hours() {
                if h > 20_000.0 {
                    flags.push(flag(Level::Warn, "Storage", format!("{tag}: {:.0} power-on hours ({:.1} years)", h, h / 8760.0), "Long service life — the machine has been used a lot.", 10.0));
                } else if h > 1500.0 {
                    flags.push(flag(Level::Info, "Storage", format!("{tag}: {:.0} power-on hours (~{:.0} days)", h, h / 24.0), "Used machine, check it matches the seller's story.", 2.0));
                } else {
                    flags.push(flag(Level::Good, "Storage", format!("{tag}: only {:.0} power-on hours", h), "", 0.0));
                }
            }
            if let Some(t) = d.temperature() {
                if t >= 70.0 {
                    flags.push(flag(Level::Warn, "Storage", format!("{tag}: running hot ({t:.0}°C)"), "", 5.0));
                }
            }
            if d.is_hdd() && st.disks.iter().filter(|x| !x.bus.eq_ignore_ascii_case("usb")).all(|x| x.is_hdd()) {
                flags.push(flag(Level::Warn, "Storage", "Only a mechanical hard drive — slow and fragile", "Windows will feel sluggish. Budget an SSD upgrade.", 12.0));
            }
        }
        if st.predict_failure == Some(true) {
            flags.push(flag(Level::Bad, "Storage", "Windows SMART: drive failure predicted", "", 40.0));
        }
        if st.disks.iter().all(|d| d.smart.is_none() && d.wear.is_none() && d.power_on_hours.is_none()) && !st.disks.is_empty() {
            flags.push(flag(Level::Info, "Storage", "Detailed SSD wear/hours unavailable", "Restart as Administrator (and install smartmontools from the Software tab) for deep SMART data.", 0.0));
        }
    }

    if ram_total > 0.0 {
        let g = ram_total / 1_073_741_824.0;
        if g < 7.5 {
            flags.push(flag(Level::Bad, "Memory", format!("Only {:.0} GB RAM — too little for modern Windows", g), "", 15.0));
        } else if g < 15.0 {
            flags.push(flag(Level::Warn, "Memory", format!("{:.0} GB RAM — OK today, tight for the future", g), "16 GB is the comfortable minimum for multitasking.", 5.0));
        } else {
            flags.push(flag(Level::Good, "Memory", format!("{:.0} GB RAM", g), "", 0.0));
        }
        let m = &core.ram.modules;
        if m.len() == 1 && core.ram.slots >= 2.0 && m[0].form_name() == "SODIMM" {
            flags.push(flag(Level::Warn, "Memory", "Single-channel RAM (one stick in a two-slot laptop)", "Adding a second identical stick would noticeably speed up integrated graphics and general performance.", 4.0));
        }
    }

    match &b.stress {
        Some(s) if s.samples.len() >= 8 => {
            if let (Some(maxt), true) = (s.max_temp, s.max_temp.is_some()) {
                if maxt >= 95.0 {
                    flags.push(flag(Level::Bad, "Thermals", format!("Overheating: peaked at {maxt:.0}°C under load"), "Poor cooling or dried thermal paste. Expect throttling and noise.", 15.0));
                } else if maxt >= 88.0 {
                    flags.push(flag(Level::Warn, "Thermals", format!("Runs hot under load: {maxt:.0}°C"), "Acceptable for a thin laptop, borderline for a long gaming session.", 4.0));
                }
            }
            if let Some(r) = s.retention {
                if r < 70.0 {
                    flags.push(flag(Level::Bad, "Thermals", format!("Severe throttling: clocks fell to {r:.0}% of initial"), "Cooling system cannot sustain performance.", 15.0));
                } else if r < 85.0 {
                    flags.push(flag(Level::Warn, "Thermals", format!("Throttles under sustained load ({r:.0}% of initial clock)"), "Normal for thin & light models, but it limits long renders/games.", 6.0));
                } else {
                    flags.push(flag(Level::Good, "Thermals", format!("Sustained performance stable ({r:.0}% of initial clock)"), "Cooling copes with a full load.", 0.0));
                }
            }
            if let Some(gt) = s.max_gpu_temp {
                if gt >= 92.0 {
                    flags.push(flag(Level::Bad, "Thermals", format!("GPU overheating: peaked at {gt:.0}°C under load"), "GPU is hitting thermal limits. Needs dust cleaning / repasting.", 14.0));
                } else if gt >= 85.0 {
                    flags.push(flag(Level::Warn, "Thermals", format!("GPU runs warm under load: {gt:.0}°C"), "Normal for compact gaming laptops, worth monitoring.", 3.0));
                } else {
                    flags.push(flag(Level::Good, "Thermals", format!("GPU temperature healthy: peak {gt:.0}°C"), "", 0.0));
                }
            }
            if s.max_temp.is_none() && s.max_gpu_temp.is_none() {
                flags.push(flag(Level::Info, "Thermals", "No temperature sensor exposed to Windows", "Use HWiNFO or LibreHardwareMonitor (Software tab) for exact CPU/GPU temperatures. Clock-speed behaviour above is still valid.", 0.0));
            }
        }
        _ => flags.push(flag(Level::Info, "Thermals", "Thermal stress test not run yet", "Run it to check cooling, fan behaviour and throttling.", 0.0)),
    }

    if let Some(sec) = &inv.security {
        if !sec.autopilot_tenant.is_empty() || sec.autopilot_forced {
            flags.push(flag(
                Level::Bad,
                "Ownership",
                "Windows Autopilot corporate lock detected",
                format!("Tenant: {} — even after wiping Windows, Setup may force a company login when online. Ask the seller to release the device from Intune.", if sec.autopilot_tenant.is_empty() { "enrolled (forced)" } else { &sec.autopilot_tenant }),
                35.0,
            ));
        } else if sec.azure_ad_joined || sec.domain_joined {
            flags.push(flag(Level::Bad, "Ownership", "Laptop is joined to a company / school domain", format!("Domain: {} — may be remotely locked or managed (Intune/Azure AD). Ask the seller to remove it from the organisation.", if sec.domain.is_empty() { "Azure AD" } else { &sec.domain }), 30.0));
        } else if !sec.mdm_providers.is_empty() {
            flags.push(flag(Level::Warn, "Ownership", "Device-management (MDM) enrolment found", format!("Provider(s): {}", sec.mdm_providers.join(", ")), 12.0));
        } else {
            flags.push(flag(Level::Good, "Ownership", "Not enrolled in a company / school", "No domain, Azure AD, Autopilot or MDM management detected.", 0.0));
        }
        if let Some(bl) = sec.bitlocker_code {
            let bl = bl as i32;
            if bl == 1 || bl == 3 || bl == 6 {
                flags.push(flag(Level::Warn, "Security", "BitLocker drive encryption is ON", "Make sure the seller hands over or disables BitLocker (recovery key!) before you pay.", 4.0));
            } else if bl == 5 {
                flags.push(flag(Level::Info, "Security", "BitLocker is suspended", "Check encryption settings if you plan to reinstall or upgrade Windows.", 0.0));
            }
        }
        if sec.activation == 1.0 {
            flags.push(flag(Level::Good, "Windows", "Windows is activated", sec.activation_name.clone(), 0.0));
        } else {
            flags.push(flag(Level::Warn, "Windows", "Windows is NOT activated", "A genuine licence will be needed (approx. 100–200 € / $).", 6.0));
        }
        if sec.tpm_enabled == Some(true) && sec.secure_boot == Some(true) && core.system.boot_mode.eq_ignore_ascii_case("UEFI") {
            flags.push(flag(Level::Good, "Windows 11", "UEFI + Secure Boot + TPM ready", format!("TPM {} active", sec.tpm_version), 0.0));
        } else if sec.tpm_enabled == Some(false) || sec.secure_boot == Some(false) {
            flags.push(flag(Level::Info, "Windows 11", "TPM or Secure Boot currently disabled", "May need enabling in BIOS for Windows 11 or games with anti-cheat.", 0.0));
        }
        if sec.user_profiles > 1.0 || sec.installed_apps > 70.0 {
            flags.push(flag(Level::Info, "Usage", format!("Previous-owner traces: {:.0} user profile(s), {:.0} installed apps", sec.user_profiles, sec.installed_apps), "If sold as brand new, ask why — otherwise wipe & reinstall Windows.", 2.0));
        } else {
            flags.push(flag(Level::Good, "Usage", "Clean system — no previous-owner traces", "", 0.0));
        }
    }
    if let Some(dev) = &inv.devices {
        if !dev.problems.is_empty() {
            let names: Vec<&str> = dev.problems.iter().take(4).map(|p| p.name.as_str()).collect();
            flags.push(flag(Level::Warn, "Drivers", format!("{} device(s) with missing or faulty drivers", dev.problems.len()), names.join(" · "), (dev.problems.len() as f64 * 3.0).min(12.0)));
        } else {
            flags.push(flag(Level::Good, "Drivers", "All devices have working drivers", "", 0.0));
        }
        if laptop {
            if dev.wifi().is_none() {
                flags.push(flag(Level::Bad, "Connectivity", "No Wi-Fi adapter detected", "", 15.0));
            }
            if dev.cameras.is_empty() {
                flags.push(flag(Level::Warn, "Connectivity", "No webcam detected", "Missing driver, disabled in BIOS or disconnected.", 5.0));
            }
            if !dev.bt_present && dev.bluetooth.is_empty() {
                flags.push(flag(Level::Warn, "Connectivity", "No Bluetooth radio detected", "", 3.0));
            }
        }
    }
    if let Some(g) = &b.gpu {
        for r in g.iter().filter(|r| r.error.is_some()) {
            flags.push(flag(Level::Warn, "Graphics", format!("GPU test failed on {}", r.name), r.error.clone().unwrap_or_default(), 6.0));
        }
        if g.is_empty() {
            flags.push(flag(Level::Warn, "Graphics", "No DirectX 12 GPU could be benchmarked", "Graphics driver missing or very old.", 6.0));
        }
    }
    if let Some(d) = &b.disk {
        if let Some((fast, slow)) = d.cache_drop {
            flags.push(flag(Level::Info, "Storage", format!("SSD write speed collapses from {fast:.0} to {slow:.0} MB/s on long writes"), "Cache exhausted — typical for budget QLC/DRAM-less drives. Fine for daily use, poor for big video files.", 3.0));
        }
    }
    // manual checks
    let mut fails = vec![];
    let mut passes = 0;
    for (i, m) in MANUAL.iter().enumerate() {
        match manual.get(i).copied().unwrap_or_default() {
            Check::Fail => fails.push(m.label),
            Check::Pass => passes += 1,
            Check::Untested => {}
        }
    }
    for f in &fails {
        flags.push(flag(Level::Bad, "Manual check", format!("FAILED: {f}"), "Reported by the inspector during hands-on testing.", 15.0));
    }
    if passes > 0 && fails.is_empty() {
        flags.push(flag(Level::Good, "Manual check", format!("{passes} hands-on checks passed"), "", 0.0));
    }

    flags.sort_by(|a, b| b.level.cmp(&a.level).then(b.penalty.partial_cmp(&a.penalty).unwrap()));
    let penalty: f64 = flags.iter().map(|f| f.penalty).sum();
    let health = (100.0 - penalty).clamp(0.0, 100.0);

    let perf = weighted(&[(study, 0.35), (creative, 0.30), (gaming, 0.35)]);
    let critical = flags.iter().any(|f| f.level == Level::Bad && f.penalty >= 30.0);
    let any_bad = flags.iter().any(|f| f.level == Level::Bad);
    let have_data = inv.complete();
    let buy = if !have_data {
        Buy::Unknown
    } else if critical || health < 50.0 {
        Buy::Avoid
    } else if any_bad || health < 75.0 {
        Buy::Caution
    } else if health < 90.0 {
        Buy::Good
    } else {
        Buy::Great
    };
    let headline = match buy {
        Buy::Great => "Healthy machine — safe to buy",
        Buy::Good => "Good condition — minor points to note",
        Buy::Caution => "Buy with caution — negotiate the price or fix issues first",
        Buy::Avoid => "Do not buy as-is — serious problem detected",
        Buy::Unknown => "Scanning hardware…",
    }
    .to_string();

    Verdict {
        buy,
        headline,
        health,
        performance: perf,
        cpu_single,
        cpu_multi,
        ram,
        disk,
        gpu: gpu.or(gaming_est.filter(|_| gpu.is_none())),
        use_cases,
        flags,
        is_laptop: laptop,
    }
}
