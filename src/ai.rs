//! Deep AI Diagnostic Inspector:
//! 1) Built-in 100% OFFLINE forensic analyzer (age/use mismatch, bottlenecks, upgrade path,
//!    negotiation checklist, game/workload estimates, instant Q&A grounded in measured specs).
//! 2) Optional live LLM analyst (Google Gemini, OpenAI-compatible APIs / Groq / OpenRouter /
//!    DeepSeek, or local Ollama) using Windows native Schannel HTTPS via PowerShell —
//!    zero extra Rust TLS/HTTP crate bloat!
use crate::inv::*;
use crate::report::{self, buy_label};
use crate::score::{self, Bench, Check, Level, Verdict, MANUAL};
use crate::util::{gb, run_ps};
use crate::Msg;
use serde_json::{json, Value};
use std::fmt::Write;
use std::sync::mpsc::Sender;

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum AiProvider {
    #[default]
    Offline,
    Gemini,
    OpenAiCompat,
    Ollama,
}

impl AiProvider {
    pub fn name(self) -> &'static str {
        match self {
            AiProvider::Offline => "Built-in Offline AI",
            AiProvider::Gemini => "Google Gemini API",
            AiProvider::OpenAiCompat => "OpenAI / Groq / Compatible",
            AiProvider::Ollama => "Ollama (Local LLM)",
        }
    }
    pub fn default_model(self) -> &'static str {
        match self {
            AiProvider::Offline => "local-rules",
            AiProvider::Gemini => "gemini-2.5-flash",
            AiProvider::OpenAiCompat => "gpt-4o-mini",
            AiProvider::Ollama => "llama3.2",
        }
    }
    pub fn default_endpoint(self) -> &'static str {
        match self {
            AiProvider::Offline => "",
            AiProvider::Gemini => "https://generativelanguage.googleapis.com/v1beta/models",
            AiProvider::OpenAiCompat => "https://api.openai.com/v1/chat/completions",
            AiProvider::Ollama => "http://localhost:11434/api/chat",
        }
    }
}

#[derive(Clone, Debug)]
pub struct AiMessage {
    pub role: &'static str, // "user" | "assistant" | "system"
    pub text: String,
    pub source: &'static str,
}

#[derive(Clone, Debug)]
pub struct AiState {
    pub provider: AiProvider,
    pub api_key: String,
    pub endpoint: String,
    pub model: String,
    pub prompt: String,
    pub messages: Vec<AiMessage>,
    pub busy: bool,
    pub show_settings: bool,
}

impl Default for AiState {
    fn default() -> Self {
        Self {
            provider: AiProvider::Offline,
            api_key: String::new(),
            endpoint: String::new(),
            model: AiProvider::Gemini.default_model().to_string(),
            prompt: String::new(),
            messages: vec![],
            busy: false,
            show_settings: false,
        }
    }
}

#[derive(Clone, Debug)]
pub struct ForensicReport {
    pub trust_grade: &'static str,
    pub age_summary: String,
    pub authenticity_notes: Vec<String>,
    pub bottlenecks: Vec<String>,
    pub upgrades: Vec<String>,
    pub negotiation: Vec<String>,
    pub workloads: Vec<(&'static str, &'static str, String)>,
}

fn parse_year(date: &str) -> Option<i32> {
    date.get(0..4)?.parse::<i32>().ok().filter(|y| (2005..=2035).contains(y))
}

fn gpu_class(inv: &Inventory, bench: &Bench) -> (f64, String) {
    let c = inv.core();
    let best_tflops = bench
        .gpu
        .as_ref()
        .and_then(|gs| gs.iter().filter(|r| r.error.is_none()).map(|r| r.tflops).fold(None, |m: Option<f64>, x| Some(m.map_or(x, |y| y.max(x)))));
    if let Some(tf) = best_tflops {
        return (score::gpu_score(tf), format!("{tf:.2} TFLOPS measured"));
    }
    let g = c.gpus.iter().find(|g| g.is_discrete()).or_else(|| c.gpus.iter().find(|g| !g.is_virtual()));
    match g {
        Some(g) => {
            let n = g.name.to_lowercase();
            let est = if n.contains("4090") || n.contains("4080") || n.contains("5080") || n.contains("5090") {
                92.0
            } else if n.contains("4070") || n.contains("3080") || n.contains("4060") || n.contains("5070") || n.contains("5060") {
                76.0
            } else if n.contains("3070") || n.contains("3060") || n.contains("2080") || n.contains("2070") || n.contains("6700") || n.contains("6800") || n.contains("7600") {
                66.0
            } else if n.contains("4050") || n.contains("3050") || n.contains("2060") || n.contains("1660") || n.contains("1650") || n.contains("rx 6600") || n.contains("rx 6500") {
                53.0
            } else if n.contains("iris") || n.contains("radeon 780m") || n.contains("radeon 680m") || n.contains("arc") {
                38.0
            } else if g.is_discrete() {
                45.0
            } else {
                22.0
            };
            (est, format!("estimated from {}", g.name))
        }
        None => (15.0, "no GPU detected".into()),
    }
}

/// Instant 100% offline deep forensic analysis of the entire laptop.
pub fn analyze_offline(inv: &Inventory, bench: &Bench, verdict: &Verdict, manual: &[Check]) -> ForensicReport {
    let c = inv.core();
    let mut auth = vec![];
    let mut bottlenecks = vec![];
    let mut upgrades = vec![];
    let mut negotiation = vec![];

    // ---- 1. Authenticity & age cross-check
    let mut max_hours = 0.0_f64;
    let mut max_tbw = 0.0_f64;
    let mut has_ssd_hours = false;
    if let Some(st) = &inv.storage {
        for d in st.disks.iter().filter(|d| !d.bus.eq_ignore_ascii_case("usb")) {
            if let Some(h) = d.hours() {
                has_ssd_hours = true;
                max_hours = max_hours.max(h);
            }
            if let Some(s) = &d.smart {
                if let Some(tb) = s.tb_written {
                    max_tbw = max_tbw.max(tb);
                }
                if let Some(u) = s.unsafe_shutdowns {
                    if u > 40.0 {
                        auth.push(format!("{} logged {:.0} unsafe shutdowns — abrupt power cuts or forced resets occurred.", d.name, u));
                    }
                }
            }
        }
    }
    let batt = inv.battery.as_ref().filter(|b| b.present);
    let cycles = batt.map_or(0.0, |b| b.cycles);
    let batt_health = batt.and_then(|b| b.health_pct());
    let bios_yr = parse_year(&c.system.bios_date);
    let panel_yr = c.displays.iter().map(|d| d.year as i32).find(|y| (2005..=2035).contains(y));

    if let (Some(by), Some(py)) = (bios_yr, panel_yr) {
        if (by - py).abs() >= 3 {
            auth.push(format!("Age gap between BIOS date ({}) and display panel manufacture year ({}) — could indicate a replaced screen or BIOS update on older hardware.", c.system.bios_date, py));
        } else {
            auth.push(format!("BIOS date ({}) and display panel ({}) align within {} year(s).", c.system.bios_date, py, (by - py).abs()));
        }
    }
    if c.system.serial.to_lowercase().contains("to be filled") || c.system.serial.eq_ignore_ascii_case("default string") || c.system.serial.trim().is_empty() {
        auth.push("Serial number is blank or OEM placeholder — normal on custom desktops, suspicious on a branded laptop (may indicate a replaced motherboard).".into());
    }
    if has_ssd_hours && cycles > 0.0 {
        if max_hours > 1000.0 && cycles < 10.0 {
            auth.push(format!("Mismatch: drive has {:.0} power-on hours (~{:.0} days) but battery shows only {:.0} cycles — either mostly plugged-in desk use or a recently replaced battery.", max_hours, max_hours / 24.0, cycles));
        } else if max_hours < 80.0 && cycles > 100.0 {
            auth.push(format!("Mismatch: drive has only {:.0} hours while battery has {:.0} cycles — strong sign the SSD was swapped or wiped before sale.", max_hours, cycles));
        }
    }
    if let Some(sec) = &inv.security {
        if sec.user_profiles > 1.0 || sec.installed_apps > 70.0 {
            auth.push(format!("Software footprint shows {:.0} user profiles and {:.0} installed apps — not a fresh factory setup.", sec.user_profiles, sec.installed_apps));
        }
        if !sec.autopilot_tenant.is_empty() || sec.autopilot_forced {
            auth.push(format!("CRITICAL: Windows Autopilot tenant '{}' is still registered in firmware — factory reset will lock back to that company once online.", sec.autopilot_tenant));
            negotiation.push("Do NOT buy until the seller removes this serial number from Microsoft Intune / Autopilot and proves it passes Windows Setup offline/online.".into());
        } else if sec.azure_ad_joined || sec.domain_joined {
            negotiation.push("Machine is still domain/Azure AD joined — insist the seller unjoins it before payment.".into());
        }
        if sec.activation != 1.0 {
            negotiation.push("Windows is not activated — subtract the cost of a genuine licence (unless it includes an OEM BIOS key).".into());
        }
        if matches!(sec.bitlocker_code.map(|x| x as i32), Some(1 | 3 | 6)) {
            negotiation.push("BitLocker encryption is active — require the seller to disable it or give you the 48-digit recovery key before leaving.".into());
        }
    }

    let age_summary = if max_hours >= 10_000.0 || cycles >= 600.0 {
        format!("Heavily used ({:.0} h / ~{:.1} yr drive, {:.0} battery cycles)", max_hours, max_hours / 8760.0, cycles)
    } else if max_hours >= 1500.0 || cycles >= 100.0 || max_tbw >= 15.0 {
        format!("Used unit ({:.0} h drive, {:.1} TB written, {:.0} battery cycles)", max_hours, max_tbw, cycles)
    } else if max_hours > 0.0 && max_hours < 50.0 && cycles < 15.0 {
        format!("Looks nearly brand new ({:.0} h drive, {:.0} battery cycles)", max_hours, cycles)
    } else if has_ssd_hours || cycles > 0.0 {
        format!("Light usage detected ({:.0} h drive, {:.0} cycles)", max_hours, cycles)
    } else {
        "Exact runtime hours/cycles not exposed yet — run as Admin + install bundled smartmontools for forensic drive hours.".into()
    };

    // ---- 2. Bottlenecks & upgrades
    let ram_gb = c.ram.total_bytes() / 1_073_741_824.0;
    let free_slots = (c.ram.slots as i32 - c.ram.modules.len() as i32).max(0);
    if ram_gb > 0.0 && ram_gb < 15.0 {
        bottlenecks.push(format!("{:.0} GB RAM limits modern multitasking, Chrome tabs, coding, and gaming 1% lows.", ram_gb));
        if free_slots > 0 {
            upgrades.push(format!("Install a second RAM stick ({free_slots} empty slot(s) reported) to reach 16 GB+ in dual-channel mode (~$20–$40)."));
        } else if c.ram.modules.iter().any(|m| m.form_name() == "SODIMM") {
            upgrades.push("Replace the existing SODIMM kit with 2×8 GB or 2×16 GB (all slots occupied).".into());
        } else {
            upgrades.push("RAM appears soldered/non-upgradeable — verify capacity is enough for the next 3–5 years.".into());
        }
    }
    if c.ram.modules.len() == 1 && free_slots >= 1 {
        bottlenecks.push("Single-channel RAM cuts integrated GPU performance by 15–35% and hurts CPU frame-time consistency.".into());
        upgrades.push("Adding a matching RAM module enables dual-channel bandwidth immediately.".into());
    }
    let ram_speeds: Vec<f64> = c.ram.modules.iter().map(|m| if m.configured > 0.0 { m.configured } else { m.speed }).collect();
    if ram_speeds.len() >= 2 && (ram_speeds[0] - ram_speeds[1]).abs() > 10.0 {
        bottlenecks.push("Mismatched RAM speeds detected — all sticks downclock to the slowest module.".into());
    }

    if let Some(st) = &inv.storage {
        let internal: Vec<&PDisk> = st.disks.iter().filter(|d| !d.bus.eq_ignore_ascii_case("usb")).collect();
        if !internal.is_empty() && internal.iter().all(|d| d.is_hdd()) {
            bottlenecks.push("HDD-only storage is the #1 cause of slow boot and sluggish Windows responsiveness.".into());
            upgrades.push("Swap or add an NVMe/SATA SSD ($25–$60) — biggest night-and-day speed upgrade possible.".into());
            negotiation.push("No SSD installed — factor in the cost of an SSD + Windows migration.".into());
        }
        if internal.iter().any(|d| d.wear_used().unwrap_or(0.0) >= 60.0) {
            negotiation.push("SSD endurance is heavily depleted (>=60% used) — negotiate a replacement SSD discount.".into());
        }
        for d in &internal {
            if !d.health.eq_ignore_ascii_case("healthy") || d.smart.as_ref().map_or(false, |s| s.passed == Some(false) || s.pending.unwrap_or(0.0) > 0.0 || s.uncorrectable.unwrap_or(0.0) > 0.0) {
                negotiation.push(format!("Drive '{}' shows failing health/bad sectors — demand drive replacement or steep price cut.", d.name));
            }
        }
    }
    if let Some(d) = &bench.disk {
        if let Some((fast, slow)) = d.cache_drop {
            bottlenecks.push(format!("SSD write speed drops from {fast:.0} to {slow:.0} MB/s after SLC cache fills (typical QLC / DRAM-less drive)."));
            upgrades.push("If editing large 4K videos, consider a TLC NVMe SSD with DRAM cache.".into());
        }
    }
    if let Some(bh) = batt_health {
        if bh < 80.0 {
            negotiation.push(format!("Battery is at {bh:.0}% health — budget $30–$90 for a replacement cell and negotiate accordingly."));
        }
    }
    let (gpu_s, gpu_note) = gpu_class(inv, bench);
    let max_hz = inv.max_refresh.max(c.gpus.first().map_or(0.0, |g| g.refresh));
    if gpu_s >= 60.0 && max_hz > 0.0 && max_hz <= 65.0 {
        bottlenecks.push(format!("Strong GPU ({gpu_note}) paired with a {max_hz:.0} Hz display — fine for external monitors, but limits smoothness on the built-in screen."));
    }
    if let Some(st) = &bench.stress {
        if st.throttled {
            bottlenecks.push("Cooling system throttles or runs too hot under sustained load — FPS and render times will drop after a few minutes.".into());
            upgrades.push("Dust cleaning + fresh thermal paste / PTM7950 pad usually drops laptop load temps by 8–15 °C.".into());
            negotiation.push("Thermal throttling detected under stress — request servicing/repaste or a $25–$60 discount.".into());
        }
    }
    if let Some(g) = c.gpus.iter().find(|g| !g.is_virtual()) {
        if let Some(dy) = parse_year(&g.driver_date) {
            if dy <= 2024 {
                upgrades.push(format!("GPU driver is from {} — update to the latest NVIDIA/AMD/Intel driver for better FPS & stability.", g.driver_date));
            }
        }
    }
    if !c.cpu.virtualization {
        upgrades.push("Virtualisation (VT-x / AMD-V) is disabled in BIOS — enable it if using WSL2, Docker, or Android emulators.".into());
    }
    if let Some(dev) = &inv.devices {
        if !dev.problems.is_empty() {
            negotiation.push(format!("{} device(s) have missing/erroring drivers — confirm hardware actually works after driver install.", dev.problems.len()));
        }
    }
    for (i, m) in MANUAL.iter().enumerate() {
        if manual.get(i).copied() == Some(Check::Fail) {
            negotiation.push(format!("Hands-on check failed: {}", m.label));
        }
    }
    if bottlenecks.is_empty() {
        bottlenecks.push("No major hardware bottlenecks detected from the current scan (run Benchmarks + Stress for full accuracy).".into());
    }
    if upgrades.is_empty() {
        upgrades.push("Well-balanced configuration — keep BIOS, chipset, and GPU drivers up to date via the Software tab.".into());
    }
    if negotiation.is_empty() {
        negotiation.push("No major discount levers found in automated checks — verify screen, ports, charger, and hinges physically before paying.".into());
    }

    // ---- 3. Real-world workload estimates
    let cpu_s = bench.cpu.as_ref().map(score::cpu_single_score).unwrap_or(55.0);
    let cpu_m = bench.cpu.as_ref().map(score::cpu_multi_score).unwrap_or(50.0);
    let fast_ssd = inv.storage.as_ref().map_or(false, |s| s.disks.iter().any(|d| !d.is_hdd() && !d.bus.eq_ignore_ascii_case("usb")));
    let workloads = vec![
        (
            "Valorant / CS2 / League",
            if gpu_s >= 50.0 && cpu_s >= 45.0 { "Great" } else if gpu_s >= 32.0 { "Playable" } else { "Low FPS" },
            if gpu_s >= 50.0 { format!("Smooth 1080p high FPS ({gpu_note})") } else if gpu_s >= 32.0 { "1080p low/medium settings (~60+ FPS)".into() } else { "720p low settings only".into() },
        ),
        (
            "Fortnite / GTA V / Minecraft",
            if gpu_s >= 52.0 && ram_gb >= 15.0 { "Great" } else if gpu_s >= 35.0 { "Playable" } else { "Struggles" },
            if gpu_s >= 52.0 { "1080p medium–high comfortably".into() } else { "Performance mode / lower resolution recommended".into() },
        ),
        (
            "Modern AAA (Cyberpunk, Starfield)",
            if gpu_s >= 72.0 && ram_gb >= 15.0 { "Great" } else if gpu_s >= 52.0 { "Medium" } else { "Not ideal" },
            if gpu_s >= 72.0 { "1080p–1440p high settings".into() } else if gpu_s >= 52.0 { "1080p low–medium with DLSS/FSR".into() } else { "Dedicated RTX/RX GPU recommended for modern AAA".into() },
        ),
        (
            "Study / Office / Chrome / Zoom",
            if fast_ssd && ram_gb >= 15.0 { "Excellent" } else if fast_ssd && ram_gb >= 7.5 { "Good" } else { "Sluggish" },
            if fast_ssd && ram_gb >= 15.0 { "Instant response even with 20+ browser tabs".into() } else if !fast_ssd { "Upgrade to SSD for snappy startup".into() } else { "Fine for schoolwork; watch open tab count".into() },
        ),
        (
            "Coding / Docker / Compiling",
            if cpu_m >= 55.0 && ram_gb >= 15.0 && fast_ssd { "Excellent" } else if ram_gb >= 15.0 { "Good" } else { "Tight" },
            if ram_gb >= 15.0 { "Comfortable for VS Code, builds, and light VMs".into() } else { "16 GB+ strongly recommended for Docker/Android Studio".into() },
        ),
        (
            "Video Editing / 3D / Blender",
            if gpu_s >= 60.0 && cpu_m >= 55.0 && ram_gb >= 15.0 { "Excellent" } else if gpu_s >= 42.0 { "1080p OK" } else { "Light only" },
            if gpu_s >= 60.0 { "Handles 4K timelines & GPU-accelerated renders".into() } else { "Good for CapCut/1080p edits; slow for heavy 3D".into() },
        ),
    ];

    let trust_grade = match verdict.buy {
        score::Buy::Great => "A · Safe",
        score::Buy::Good => "B · Solid",
        score::Buy::Caution => "C · Caution",
        score::Buy::Avoid => "D · Avoid",
        score::Buy::Unknown => "… Scanning",
    };

    ForensicReport { trust_grade, age_summary, authenticity_notes: auth, bottlenecks, upgrades, negotiation, workloads }
}

/// Fast grounded offline Q&A answering natural client/technician questions.
pub fn answer_offline(question: &str, inv: &Inventory, bench: &Bench, verdict: &Verdict, manual: &[Check]) -> String {
    let q = question.to_lowercase();
    let f = analyze_offline(inv, bench, verdict, manual);
    let c = inv.core();
    let mut out = String::new();

    if q.contains("new") || q.contains("used") || q.contains("fake") || q.contains("swap") || q.contains("age") || q.contains("hour") || q.contains("real") {
        let _ = writeln!(out, "Usage & Authenticity Assessment: {}", f.age_summary);
        for n in &f.authenticity_notes {
            let _ = writeln!(out, "• {n}");
        }
        if f.authenticity_notes.is_empty() {
            let _ = writeln!(out, "• No obvious age or swap mismatches detected in available firmware fields.");
        }
    } else if q.contains("game") || q.contains("gaming") || q.contains("fps") || q.contains("valorant") || q.contains("fortnite") || q.contains("gta") || q.contains("cyberpunk") || q.contains("minecraft") {
        let (gs, gnote) = gpu_class(inv, bench);
        let _ = writeln!(out, "Gaming Outlook (GPU score {gs:.0}/100, {gnote}):");
        for (name, rating, desc) in f.workloads.iter().take(3) {
            let _ = writeln!(out, "• {name}: [{rating}] — {desc}");
        }
    } else if q.contains("upgrade") || q.contains("slow") || q.contains("bottleneck") || q.contains("faster") || q.contains("ram") || q.contains("ssd") {
        let _ = writeln!(out, "Bottlenecks Found:");
        for b in &f.bottlenecks {
            let _ = writeln!(out, "• {b}");
        }
        let _ = writeln!(out, "\nBest Upgrades:");
        for u in &f.upgrades {
            let _ = writeln!(out, "• {u}");
        }
    } else if q.contains("seller") || q.contains("price") || q.contains("negotiat") || q.contains("discount") || q.contains("ask") {
        let _ = writeln!(out, "What to ask / negotiate with the seller:");
        for n in &f.negotiation {
            let _ = writeln!(out, "• {n}");
        }
    } else if q.contains("battery") || q.contains("charge") || q.contains("unplug") {
        if let Some(b) = inv.battery.as_ref().filter(|b| b.present) {
            let h = b.health_pct().map(|x| format!("{x:.0}%")).unwrap_or("unknown".into());
            let _ = writeln!(out, "Battery: {h} health ({:.1} Wh / {:.1} Wh design), {:.0} cycles.", b.full_mwh / 1000.0, b.design_mwh / 1000.0, b.cycles);
            let _ = writeln!(out, "Estimated light-use runtime: ~{:.1} h.", b.full_mwh / 1000.0 / 9.0);
        } else {
            let _ = writeln!(out, "No battery detected ({}).", if verdict.is_laptop { "RED FLAG on a laptop!" } else { "normal for a desktop PC" });
        }
    } else {
        // Complete client verdict summary
        let _ = writeln!(out, "Verdict: {} — {} (Health {:.0}/100, Grade {})", buy_label(verdict.buy), verdict.headline, verdict.health, f.trust_grade);
        let _ = writeln!(out, "Machine: {} | {} | {}", report::model_name(inv), c.cpu.name.trim(), gb(c.ram.total_bytes()));
        let _ = writeln!(out, "Usage: {}", f.age_summary);
        let _ = writeln!(out, "\nKey Findings:");
        for fl in verdict.flags.iter().filter(|x| x.level >= Level::Warn).take(5) {
            let _ = writeln!(out, "• {} — {}", fl.title, fl.detail);
        }
        if verdict.flags.iter().all(|x| x.level < Level::Warn) {
            let _ = writeln!(out, "• No warnings flagged by automated checks.");
        }
        let _ = writeln!(out, "\nTop Upgrade / Note:\n• {}", f.upgrades.first().map(|s| s.as_str()).unwrap_or("—"));
    }
    out.trim().to_string()
}

/// Compact structured dossier JSON sent to live LLMs (Gemini / OpenAI / Ollama).
pub fn build_dossier(inv: &Inventory, bench: &Bench, verdict: &Verdict, manual: &[Check]) -> String {
    let c = inv.core();
    let disks: Vec<Value> = inv
        .storage
        .as_ref()
        .map(|s| {
            s.disks
                .iter()
                .map(|d| {
                    json!({
                        "name": d.name,
                        "kind": d.kind(),
                        "size_gb": (d.size / 1e9).round(),
                        "health": d.health,
                        "wear_pct": d.wear_used(),
                        "hours": d.hours(),
                        "temp_c": d.temperature(),
                        "tb_written": d.smart.as_ref().and_then(|x| x.tb_written),
                        "unsafe_shutdowns": d.smart.as_ref().and_then(|x| x.unsafe_shutdowns),
                        "media_errors": d.smart.as_ref().and_then(|x| x.media_errors),
                        "reallocated": d.smart.as_ref().and_then(|x| x.reallocated),
                        "pending": d.smart.as_ref().and_then(|x| x.pending),
                    })
                })
                .collect()
        })
        .unwrap_or_default();

    let flags: Vec<String> = verdict.flags.iter().filter(|f| f.level >= Level::Info).take(20).map(|f| format!("[{:?}] {}: {}", f.level, f.title, f.detail)).collect();
    let checks: Vec<String> = MANUAL
        .iter()
        .enumerate()
        .filter_map(|(i, m)| match manual.get(i).copied().unwrap_or_default() {
            Check::Pass => Some(format!("PASS: {}", m.label)),
            Check::Fail => Some(format!("FAIL: {}", m.label)),
            Check::Untested => None,
        })
        .collect();

    let doc = json!({
        "machine": { "manufacturer": c.system.manufacturer, "model": c.system.model, "serial": c.system.serial, "bios_date": c.system.bios_date, "bios_version": c.system.bios_version, "boot": c.system.boot_mode, "is_laptop": verdict.is_laptop },
        "os": { "name": c.os.name, "display_version": c.os.display_version, "build": c.os.build, "installed": c.os.installed },
        "cpu": { "name": c.cpu.name.trim(), "cores": c.cpu.cores, "threads": c.cpu.threads, "base_mhz": c.cpu.max_mhz, "virt": c.cpu.virtualization },
        "ram": { "total_gb": (c.ram.total_bytes() / 1_073_741_824.0).round(), "slots_total": c.ram.slots, "sticks": c.ram.modules.iter().map(|m| json!({"gb": (m.capacity/1_073_741_824.0).round(), "type": m.kind(), "form": m.form_name(), "mhz": m.configured.max(m.speed)})).collect::<Vec<_>>() },
        "gpus": c.gpus.iter().map(|g| json!({"name": g.name, "vram_gb": (g.vram / 1_073_741_824.0).round(), "discrete": g.is_discrete(), "driver_date": g.driver_date})).collect::<Vec<_>>(),
        "display": { "res": format!("{}x{}", inv.native_w, inv.native_h), "max_hz": inv.max_refresh, "panels": c.displays.iter().map(|d| json!({"name": d.name, "diag_in": d.diag_in, "year": d.year})).collect::<Vec<_>>() },
        "disks": disks,
        "battery": inv.battery.as_ref().map(|b| json!({"present": b.present, "health_pct": b.health_pct(), "design_wh": b.design_mwh/1000.0, "full_wh": b.full_mwh/1000.0, "cycles": b.cycles, "history_points": b.history.len()})),
        "security": inv.security.as_ref().map(|s| json!({"activated": s.activation==1.0, "oem_bios_key": s.oem_key_in_bios, "autopilot": s.autopilot_tenant, "autopilot_forced": s.autopilot_forced, "domain_joined": s.domain_joined, "aad_joined": s.azure_ad_joined, "mdm": s.mdm_providers, "bitlocker_code": s.bitlocker_code, "tpm": s.tpm_enabled, "secure_boot": s.secure_boot, "profiles": s.user_profiles, "apps": s.installed_apps})),
        "drivers_with_errors": inv.devices.as_ref().map(|d| d.problems.iter().map(|p| format!("{} ({})", p.name, p.code)).collect::<Vec<_>>()),
        "benchmarks": {
            "cpu": bench.cpu.as_ref().map(|x| json!({"single_pts": x.single_pts.round(), "multi_pts": x.multi_pts.round()})),
            "mem": bench.mem.as_ref().map(|x| json!({"read_gbs": x.read_gbs.round(), "latency_ns": x.latency_ns.round()})),
            "disk": bench.disk.as_ref().map(|x| json!({"drive": x.drive, "seq_read_mbs": x.seq_read.round(), "seq_write_mbs": x.seq_write.round(), "rnd_read_iops": x.rnd_read_iops.round(), "slc_cache_drop": x.cache_drop})),
            "gpu": bench.gpu.as_ref().map(|g| g.iter().map(|x| json!({"name": x.name, "tflops": x.tflops, "bw_gbs": x.bw_gbs})).collect::<Vec<_>>()),
            "stress": bench.stress.as_ref().map(|s| json!({"secs": s.secs.round(), "gpu_load": s.gpu_load, "cpu_max_c": s.max_temp, "gpu_max_c": s.max_gpu_temp, "gpu_max_fan_pct": s.max_gpu_fan, "clock_retention_pct": s.retention, "throttled": s.throttled})),
        },
        "verdict": { "buy": buy_label(verdict.buy), "health": verdict.health.round(), "performance": verdict.performance },
        "flags": flags,
        "manual_checks": checks,
    });
    serde_json::to_string_pretty(&doc).unwrap_or_else(|_| "{}".into())
}

const SYSTEM_PROMPT: &str = "You are a senior, brutally honest laptop inspection technician advising a trusted friend/client BEFORE they pay for a laptop. Analyze the attached diagnostic JSON carefully. Flag any hidden red flags (prior use, swapped SSD/battery, Autopilot/MDM corporate lock, BitLocker, cooling throttling, single-channel RAM, slow/dying SSD, worn battery). Give clear gaming/study/editing expectations, concrete upgrade advice, and price negotiation points. Be concise, well-structured, and plain-spoken. Reply in the same language as the user's question.";

/// Sends a question + structured laptop dossier to a live LLM endpoint via Windows Schannel HTTPS.
pub fn ask_live_async(
    provider: AiProvider,
    api_key: String,
    endpoint: String,
    model: String,
    question: String,
    dossier: String,
    tx: Sender<Msg>,
    ctx: eframe::egui::Context,
) {
    std::thread::spawn(move || {
        let res = call_provider(provider, &api_key, &endpoint, &model, &question, &dossier);
        let msg = match res {
            Ok(reply) => AiMessage { role: "assistant", text: reply, source: provider.name() },
            Err(e) => AiMessage { role: "system", text: format!("AI request failed: {e}"), source: provider.name() },
        };
        let _ = tx.send(Msg::AiReply(msg));
        ctx.request_repaint();
    });
}

fn call_provider(provider: AiProvider, api_key: &str, endpoint: &str, model: &str, question: &str, dossier: &str) -> Result<String, String> {
    let model = if model.trim().is_empty() { provider.default_model() } else { model.trim() };
    let user_msg = format!("User question: {question}\n\nLaptop Diagnostic JSON:\n{dossier}");
    let (url, body, auth_header, mode) = match provider {
        AiProvider::Gemini => {
            if api_key.trim().is_empty() {
                return Err("Enter your Google Gemini API key first (free key at aistudio.google.com).".into());
            }
            let base = if endpoint.trim().is_empty() { provider.default_endpoint() } else { endpoint.trim().trim_end_matches('/') };
            let url = format!("{base}/{model}:generateContent?key={}", api_key.trim());
            let body = json!({
                "system_instruction": { "parts": [{ "text": SYSTEM_PROMPT }] },
                "contents": [{ "role": "user", "parts": [{ "text": user_msg }] }],
                "generationConfig": { "temperature": 0.3, "maxOutputTokens": 900 }
            });
            (url, body, None, "gemini")
        }
        AiProvider::OpenAiCompat => {
            let url = if endpoint.trim().is_empty() { provider.default_endpoint().to_string() } else { endpoint.trim().to_string() };
            let body = json!({
                "model": model,
                "messages": [
                    { "role": "system", "content": SYSTEM_PROMPT },
                    { "role": "user", "content": user_msg }
                ],
                "temperature": 0.3,
                "max_tokens": 900
            });
            let auth = if api_key.trim().is_empty() { None } else { Some(format!("Bearer {}", api_key.trim())) };
            (url, body, auth, "openai")
        }
        AiProvider::Ollama => {
            let url = if endpoint.trim().is_empty() { provider.default_endpoint().to_string() } else { endpoint.trim().to_string() };
            let body = json!({
                "model": model,
                "stream": false,
                "messages": [
                    { "role": "system", "content": SYSTEM_PROMPT },
                    { "role": "user", "content": user_msg }
                ]
            });
            (url, body, None, "ollama")
        }
        AiProvider::Offline => return Err("Offline mode does not call a remote API.".into()),
    };

    let tmp_body = std::env::temp_dir().join(format!("li_ai_body_{}.json", std::process::id()));
    let body_bytes = serde_json::to_vec(&body).map_err(|e| e.to_string())?;
    std::fs::write(&tmp_body, body_bytes).map_err(|e| e.to_string())?;

    let esc_url = url.replace('\'', "''");
    let esc_file = tmp_body.display().to_string().replace('\'', "''");
    let auth_line = match auth_header {
        Some(a) => format!("$hdr['Authorization']='{}';", a.replace('\'', "''")),
        None => String::new(),
    };
    let ps = format!(
        r#"$ErrorActionPreference='Stop'
[Console]::OutputEncoding=[System.Text.Encoding]::UTF8
[Net.ServicePointManager]::SecurityProtocol=[Net.SecurityProtocolType]::Tls12
$hdr=@{{}}
{auth_line}
try {{
  $body=[System.IO.File]::ReadAllText('{esc_file}', [System.Text.Encoding]::UTF8)
  $res=Invoke-RestMethod -Method Post -Uri '{esc_url}' -Headers $hdr -ContentType 'application/json; charset=utf-8' -Body ([System.Text.Encoding]::UTF8.GetBytes($body)) -TimeoutSec 60
  $res | ConvertTo-Json -Depth 12 -Compress
}} catch {{
  $msg=$_.Exception.Message
  if($_.ErrorDetails -and $_.ErrorDetails.Message){{ $msg=$_.ErrorDetails.Message }}
  Write-Output (@{{ __err=$msg }} | ConvertTo-Json -Compress)
}}"#
    );
    let out = run_ps(&ps, "ai");
    let _ = std::fs::remove_file(&tmp_body);
    let raw = out?;
    let json_line = raw.lines().rev().find(|l| l.trim_start().starts_with('{')).unwrap_or(&raw);
    let v: Value = serde_json::from_str(json_line).map_err(|_| format!("Unexpected response: {}", raw.chars().take(240).collect::<String>()))?;
    if let Some(err) = v["__err"].as_str() {
        return Err(err.chars().take(320).collect());
    }
    let text = match mode {
        "gemini" => v["candidates"][0]["content"]["parts"][0]["text"].as_str(),
        "openai" => v["choices"][0]["message"]["content"].as_str(),
        "ollama" => v["message"]["content"].as_str(),
        _ => None,
    };
    text.map(|s| s.trim().to_string()).ok_or_else(|| "Model returned an empty response.".into())
}
