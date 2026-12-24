//! Self-contained HTML report (print-to-PDF friendly) + plain-text summary for chat apps.
use crate::inv::*;
use crate::score::*;
use crate::util::{gb, html_escape as h, now_stamp};
use std::fmt::Write;

pub struct ReportCtx<'a> {
    pub inv: &'a Inventory,
    pub bench: &'a Bench,
    pub manual: &'a [Check],
    pub verdict: &'a Verdict,
    pub client: &'a str,
    pub notes: &'a str,
}

fn buy_color(b: Buy) -> &'static str {
    match b {
        Buy::Great => "#10b981",
        Buy::Good => "#34d399",
        Buy::Caution => "#f59e0b",
        Buy::Avoid => "#ef4444",
        Buy::Unknown => "#64748b",
    }
}

pub fn buy_label(b: Buy) -> &'static str {
    match b {
        Buy::Great => "RECOMMENDED",
        Buy::Good => "GOOD",
        Buy::Caution => "CAUTION",
        Buy::Avoid => "AVOID",
        Buy::Unknown => "PENDING",
    }
}

fn level_color(l: Level) -> &'static str {
    match l {
        Level::Good => "#10b981",
        Level::Info => "#38bdf8",
        Level::Warn => "#f59e0b",
        Level::Bad => "#ef4444",
    }
}
fn level_name(l: Level) -> &'static str {
    match l {
        Level::Good => "OK",
        Level::Info => "INFO",
        Level::Warn => "WARNING",
        Level::Bad => "PROBLEM",
    }
}

pub fn model_name(inv: &Inventory) -> String {
    let c = inv.core();
    format!("{} {}", c.system.manufacturer, c.system.model).trim().to_string()
}

pub fn summary_text(r: &ReportCtx) -> String {
    let v = r.verdict;
    let c = r.inv.core();
    let mut s = String::new();
    let _ = writeln!(s, "LAPTOP INSPECTION — {}", now_stamp());
    if !r.client.is_empty() {
        let _ = writeln!(s, "Client: {}", r.client);
    }
    let _ = writeln!(s, "Machine: {} (S/N {})", model_name(r.inv), c.system.serial);
    let _ = writeln!(s, "VERDICT: {} — {}", buy_label(v.buy), v.headline);
    let _ = writeln!(s, "Health {:.0}/100{}", v.health, v.performance.map(|p| format!(" · Performance {:.0}/100", p)).unwrap_or_default());
    let _ = writeln!(s, "CPU: {} | RAM: {} | GPU: {}", c.cpu.name, gb(c.ram.total_bytes()), c.gpus.iter().filter(|g| !g.is_virtual()).map(|g| g.name.as_str()).collect::<Vec<_>>().join(" + "));
    for u in &v.use_cases {
        let _ = writeln!(s, "• {}: {}{}", u.name, u.score.map(|x| format!("{x:.0}/100 — ")).unwrap_or_default(), u.label);
    }
    let _ = writeln!(s, "\nFindings:");
    for f in v.flags.iter().filter(|f| f.level >= Level::Warn) {
        let _ = writeln!(s, " [{}] {} — {}", level_name(f.level), f.title, f.detail);
    }
    if v.flags.iter().all(|f| f.level < Level::Warn) {
        let _ = writeln!(s, " No warnings.");
    }
    s
}

fn row(out: &mut String, k: &str, v: &str) {
    let _ = writeln!(out, "<tr><th>{}</th><td>{}</td></tr>", h(k), h(v));
}

pub fn html(r: &ReportCtx) -> String {
    let v = r.verdict;
    let c = r.inv.core();
    let mut o = String::new();
    let col = buy_color(v.buy);
    let light_cls = if crate::widgets::is_dark() { "" } else { " class=\"light\"" };
    let _ = write!(
        o,
        r#"<!doctype html><html{light_cls}><head><meta charset="utf-8"><title>Laptop inspection report</title><style>
*{{box-sizing:border-box}}body{{font-family:Segoe UI,Arial,sans-serif;background:#0b1020;color:#e2e8f0;margin:0;padding:32px}}
.wrap{{max-width:980px;margin:auto}}h1{{margin:0 0 4px;font-size:28px}}h2{{margin:28px 0 10px;font-size:18px;color:#7dd3fc;border-bottom:1px solid #223;padding-bottom:6px}}
.muted{{color:#94a3b8}}.hero{{display:flex;gap:24px;align-items:center;background:#131a2e;border:1px solid #243;border-radius:16px;padding:24px;margin-top:16px}}
.hero h2{{border:0;margin:10px 0 4px;color:#fff}}
.badge{{background:{col};color:#06121f;font-weight:800;padding:8px 18px;border-radius:999px;letter-spacing:1px}}
.score{{text-align:center;min-width:110px}}.score b{{font-size:38px;display:block}}
table{{width:100%;border-collapse:collapse;background:#111830;border-radius:10px;overflow:hidden}}th,td{{padding:7px 12px;text-align:left;border-bottom:1px solid #1d2742;font-size:14px}}th{{width:220px;color:#94a3b8;font-weight:600}}
.grid{{display:grid;grid-template-columns:repeat(auto-fit,minmax(220px,1fr));gap:12px}}.card{{background:#111830;border:1px solid #1d2742;border-radius:12px;padding:14px}}
.card b{{font-size:26px}}.pill{{display:inline-block;padding:2px 9px;border-radius:999px;font-size:11px;font-weight:700;color:#06121f}}
.bar{{height:8px;background:#1d2742;border-radius:6px;overflow:hidden;margin-top:6px}}.bar i{{display:block;height:100%;background:#38bdf8}}
.theme-btn{{float:right;background:#1e293b;color:#e2e8f0;border:1px solid #334155;border-radius:8px;padding:6px 12px;cursor:pointer;font-size:13px}}
html.light body{{background:#f1f5f9;color:#0f172a}}html.light .hero,html.light .card,html.light table{{background:#fff;border-color:#cbd5e1}}html.light th,html.light td{{border-color:#e2e8f0}}html.light th,html.light .muted{{color:#475569}}html.light h2{{color:#0284c7;border-color:#cbd5e1}}html.light .hero h2{{color:#0f172a}}html.light .bar{{background:#e2e8f0}}html.light .theme-btn{{background:#fff;color:#0f172a;border-color:#cbd5e1}}
@media print{{.theme-btn{{display:none}}body{{background:#fff;color:#111}}.hero,.card,table{{background:#fff;border-color:#ccc}}th,td{{border-color:#ddd}}h2,.hero h2{{color:#0369a1}}}}
</style></head><body><div class="wrap">
<button class="theme-btn" onclick="document.documentElement.classList.toggle('light')">Dark / Light</button>
<h1>Laptop Inspection Report</h1><div class="muted">{} · {}{}</div>
<div class="hero"><div class="score"><b style="color:{col}">{:.0}</b><span class="muted">Health /100</span></div>
<div><span class="badge">{}</span><h2>{}</h2><div class="muted">{} · S/N {}</div></div></div>
"#,
        h(&now_stamp()),
        h(&model_name(r.inv)),
        if r.client.is_empty() { String::new() } else { format!(" · Prepared for {}", h(r.client)) },
        v.health,
        buy_label(v.buy),
        h(&v.headline),
        h(&model_name(r.inv)),
        h(&c.system.serial),
    );

    // use cases
    o.push_str("<h2>What this laptop is good for</h2><div class=\"grid\">");
    for u in &v.use_cases {
        let _ = write!(
            o,
            "<div class=\"card\"><div class=\"muted\">{}</div><b>{}</b><div class=\"bar\"><i style=\"width:{:.0}%\"></i></div><div style=\"margin-top:8px;font-size:13px\">{}</div><div class=\"muted\" style=\"font-size:12px\">{}</div></div>",
            h(u.name),
            u.score.map(|s| format!("{s:.0}")).unwrap_or("—".into()),
            u.score.unwrap_or(0.0),
            h(&u.label),
            h(&u.blurb)
        );
    }
    o.push_str("</div>");

    // findings
    o.push_str("<h2>Findings</h2><table>");
    for f in &v.flags {
        let _ = writeln!(
            o,
            "<tr><td style=\"width:90px\"><span class=\"pill\" style=\"background:{}\">{}</span></td><td><b>{}</b> <span class=\"muted\">· {}</span><div class=\"muted\" style=\"font-size:13px\">{}</div></td></tr>",
            level_color(f.level),
            level_name(f.level),
            h(&f.title),
            h(f.area),
            h(&f.detail)
        );
    }
    o.push_str("</table>");

    // hardware
    o.push_str("<h2>Machine</h2><table>");
    row(&mut o, "Manufacturer / model", &model_name(r.inv));
    row(&mut o, "Serial number", &c.system.serial);
    row(&mut o, "BIOS", &format!("{} {} ({})", c.system.bios_vendor, c.system.bios_version, c.system.bios_date));
    row(&mut o, "Operating system", &format!("{} {} build {} ({})", c.os.name, c.os.display_version, c.os.build, c.os.arch));
    row(&mut o, "Windows installed", &c.os.installed);
    row(&mut o, "Boot mode", &c.system.boot_mode);
    if let Some(sec) = &r.inv.security {
        row(&mut o, "Autopilot / MDM", &if !sec.autopilot_tenant.is_empty() || sec.autopilot_forced { format!("LOCKED ({})", sec.autopilot_tenant) } else if sec.azure_ad_joined || sec.domain_joined { format!("JOINED ({})", sec.domain) } else if !sec.mdm_providers.is_empty() { sec.mdm_providers.join(", ") } else { "Clean (not managed)".into() });
        row(&mut o, "BitLocker", match sec.bitlocker_code.map(|x| x as i32) { Some(1) => "ON (encrypted)", Some(2) => "Off", Some(3) => "Encrypting", Some(4) => "Decrypting", Some(5) => "Suspended", Some(6) => "Locked", _ => "Unknown" });
    }
    o.push_str("</table><h2>Processor & memory</h2><table>");
    row(&mut o, "CPU", &c.cpu.name);
    row(&mut o, "Cores / threads", &format!("{:.0} / {:.0}  ·  base {:.0} MHz  ·  L3 {:.0} MB", c.cpu.cores, c.cpu.threads, c.cpu.max_mhz, c.cpu.l3_kb / 1024.0));
    for m in &c.ram.modules {
        row(&mut o, &format!("RAM {}", m.locator), &format!("{} {} {} @ {:.0} MT/s — {} {}", gb(m.capacity), m.kind(), m.form_name(), if m.configured > 0.0 { m.configured } else { m.speed }, m.manufacturer, m.part));
    }
    for g in &c.gpus {
        row(&mut o, "Graphics", &format!("{} · {} · driver {}", g.name, if g.vram > 0.0 { gb(g.vram) } else { "shared".into() }, g.driver));
    }
    for d in &c.displays {
        row(&mut o, "Display", &format!("{} {} · {:.1}\" · made {:.0}/{:.0}", d.manufacturer, d.name, d.diag_in, d.week, d.year));
    }
    if r.inv.native_w > 0.0 {
        row(&mut o, "Resolution / refresh", &format!("{:.0}×{:.0} @ up to {:.0} Hz", r.inv.native_w, r.inv.native_h, r.inv.max_refresh));
    }
    o.push_str("</table>");

    if let Some(st) = &r.inv.storage {
        o.push_str("<h2>Storage</h2><table>");
        for d in &st.disks {
            let mut det = format!("{} · {} · {} · health {}", d.kind(), gb(d.size), d.firmware, d.health);
            if let Some(w) = d.wear_used() {
                let _ = write!(det, " · wear {w:.0}%");
            }
            if let Some(hh) = d.hours() {
                let _ = write!(det, " · {hh:.0} h powered");
            }
            if let Some(s) = &d.smart {
                if let Some(t) = s.tb_written {
                    let _ = write!(det, " · {t:.1} TB written");
                }
            }
            row(&mut o, &d.name, &det);
        }
        o.push_str("</table>");
    }
    if let Some(b) = r.inv.battery.as_ref().filter(|b| b.present) {
        o.push_str("<h2>Battery</h2><table>");
        row(&mut o, "Health", &b.health_pct().map(|x| format!("{x:.0}%")).unwrap_or("unknown".into()));
        row(&mut o, "Capacity", &format!("{:.1} Wh now / {:.1} Wh design", b.full_mwh / 1000.0, b.design_mwh / 1000.0));
        row(&mut o, "Charge cycles", &if b.cycles > 0.0 { format!("{:.0}", b.cycles) } else { "not reported".into() });
        row(&mut o, "Chemistry / maker", &format!("{} {}", b.chemistry, b.manufacturer));
        o.push_str("</table>");
    }

    // benchmarks
    o.push_str("<h2>Benchmarks</h2><table>");
    if let Some(c) = &r.bench.cpu {
        row(&mut o, "CPU single-core", &format!("{:.0} pts   (int {:.0} M/s · float {:.1} GFLOPS · sort {:.0} Mkeys/s)", c.single_pts, c.single_int, c.single_float, c.single_sort));
        row(&mut o, &format!("CPU multi-core ({} threads)", c.threads), &format!("{:.0} pts   (int {:.0} M/s · float {:.0} GFLOPS · sort {:.0} Mkeys/s)", c.multi_pts, c.multi_int, c.multi_float, c.multi_sort));
    }
    if let Some(m) = &r.bench.mem {
        row(&mut o, "Memory", &format!("read {:.1} GB/s · write {:.1} GB/s · copy {:.1} GB/s · latency {:.0} ns", m.read_gbs, m.write_gbs, m.copy_gbs, m.latency_ns));
    }
    if let Some(d) = &r.bench.disk {
        row(&mut o, &format!("Disk {}", d.drive), &format!("seq read {:.0} MB/s · seq write {:.0} MB/s · 4K read {:.0} IOPS · 4K write {:.0} IOPS", d.seq_read, d.seq_write, d.rnd_read_iops, d.rnd_write_iops));
    }
    if let Some(g) = &r.bench.gpu {
        for x in g {
            row(&mut o, &format!("GPU · {}", x.name), &match &x.error {
                Some(e) => format!("failed: {e}"),
                None => format!("{:.2} TFLOPS FP32 · {:.0} GB/s memory ({})", x.tflops, x.bw_gbs, x.kind),
            });
        }
    }
    if let Some(s) = &r.bench.stress {
        row(&mut o, "Stress test", &format!(
            "{:.0}s{} · CPU max {} · GPU max {} · GPU fan {} · clock {} → {} MHz ({})",
            s.secs,
            if s.gpu_load { " CPU+GPU" } else { " CPU" },
            s.max_temp.map(|t| format!("{t:.0}°C")).unwrap_or("n/a".into()),
            s.max_gpu_temp.map(|t| format!("{t:.0}°C")).unwrap_or("n/a".into()),
            s.max_gpu_fan.map(|f| format!("{f:.0}%")).unwrap_or("n/a".into()),
            s.start_mhz.map(|x| format!("{x:.0}")).unwrap_or("?".into()),
            s.end_mhz.map(|x| format!("{x:.0}")).unwrap_or("?".into()),
            s.retention.map(|x| format!("{x:.0}% retained")).unwrap_or("n/a".into())
        ));
    }
    o.push_str("</table>");

    o.push_str("<h2>Hands-on checks</h2><table>");
    for (i, m) in MANUAL.iter().enumerate() {
        let st = r.manual.get(i).copied().unwrap_or_default();
        let (t, col) = match st {
            Check::Pass => ("PASS", "#10b981"),
            Check::Fail => ("FAIL", "#ef4444"),
            Check::Untested => ("not tested", "#64748b"),
        };
        let _ = writeln!(o, "<tr><td style=\"width:90px\"><span class=\"pill\" style=\"background:{col}\">{t}</span></td><td>{}</td></tr>", h(m.label));
    }
    o.push_str("</table>");
    if !r.notes.trim().is_empty() {
        let _ = write!(o, "<h2>Technician notes</h2><div class=\"card\">{}</div>", h(r.notes).replace('\n', "<br>"));
    }
    o.push_str("<p class=\"muted\" style=\"margin-top:30px;font-size:12px\">Generated by Laptop Inspector. Benchmark points are relative: 1000 ≈ AMD Ryzen 5 3600. Temperature/battery data depend on what the laptop firmware exposes to Windows.</p></div></body></html>");
    o
}

pub fn save(r: &ReportCtx) -> Result<std::path::PathBuf, String> {
    let desktop = std::env::var("USERPROFILE").map(|p| std::path::PathBuf::from(p).join("Desktop")).ok().filter(|p| p.exists()).unwrap_or_else(std::env::temp_dir);
    let safe: String = model_name(r.inv).chars().map(|c| if c.is_alphanumeric() { c } else { '_' }).collect();
    let stamp = now_stamp().replace([':', ' '], "-");
    let path = desktop.join(format!("Laptop-Report_{safe}_{stamp}.html"));
    std::fs::write(&path, html(r)).map_err(|e| e.to_string())?;
    Ok(path)
}
