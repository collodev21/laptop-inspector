//! Bulk software installer built on Microsoft's winget (github.com/microsoft/winget-cli),
//! with role presets, exact installed-app detection via `winget export`, and one-click access
//! to the top open-source GitHub bulk installers & sensor tools (UniGetUI, WinUtil,
//! LibreHardwareMonitor, FanControl, Snappy Driver Installer Origin).
use crate::util::hidden_cmd;
use crate::Msg;
use serde_json::Value;
use std::collections::HashSet;
use std::io::Read;
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::{Arc, Mutex};

pub struct AppDef {
    pub id: &'static str,
    pub name: &'static str,
    pub cat: &'static str,
    pub desc: &'static str,
    pub rec: bool,
    pub source: &'static str,
}

pub struct Preset {
    pub label: &'static str,
    pub ids: &'static [&'static str],
}

macro_rules! app {
    ($id:expr, $name:expr, $cat:expr, $desc:expr, $rec:expr) => {
        AppDef { id: $id, name: $name, cat: $cat, desc: $desc, rec: $rec, source: "winget" }
    };
}

pub const CATS: &[&str] = &[
    "Essentials",
    "Office & Study",
    "Media & Social",
    "Gaming",
    "Developer",
    "Creative",
    "Diagnostics & Benchmarks",
    "Drivers & Bulk installers",
    "Security & Remote",
];

pub const PRESETS: &[Preset] = &[
    Preset {
        label: "Essential",
        ids: &[
            "Google.Chrome",
            "7zip.7zip",
            "VideoLAN.VLC",
            "Notepad++.Notepad++",
            "SumatraPDF.SumatraPDF",
            "voidtools.Everything",
            "Microsoft.VCRedist.2015+.x64",
            "Microsoft.DotNet.DesktopRuntime.8",
            "Microsoft.DirectX",
            "Devolutions.UniGetUI",
        ],
    },
    Preset {
        label: "Student / Office",
        ids: &[
            "Google.Chrome",
            "7zip.7zip",
            "VideoLAN.VLC",
            "SumatraPDF.SumatraPDF",
            "TheDocumentFoundation.LibreOffice",
            "Zoom.Zoom",
            "Obsidian.Obsidian",
            "Anki.Anki",
            "DigitalScholar.Zotero",
            "Microsoft.VCRedist.2015+.x64",
        ],
    },
    Preset {
        label: "Gamer",
        ids: &[
            "Google.Chrome",
            "7zip.7zip",
            "Discord.Discord",
            "Valve.Steam",
            "EpicGames.EpicGamesLauncher",
            "Guru3D.Afterburner",
            "Microsoft.VCRedist.2015+.x64",
            "Microsoft.DotNet.DesktopRuntime.8",
            "Microsoft.DirectX",
            "REALiX.HWiNFO",
        ],
    },
    Preset {
        label: "Developer",
        ids: &[
            "Microsoft.WindowsTerminal",
            "Microsoft.PowerShell",
            "Git.Git",
            "Microsoft.VisualStudioCode",
            "Python.Python.3.12",
            "OpenJS.NodeJS.LTS",
            "Docker.DockerDesktop",
            "Postman.Postman",
            "7zip.7zip",
            "voidtools.Everything",
        ],
    },
    Preset {
        label: "Creator",
        ids: &[
            "7zip.7zip",
            "VideoLAN.VLC",
            "GIMP.GIMP",
            "Inkscape.Inkscape",
            "BlenderFoundation.Blender",
            "Audacity.Audacity",
            "HandBrake.HandBrake",
            "KDE.Kdenlive",
            "OBSProject.OBSStudio",
            "Microsoft.VCRedist.2015+.x64",
        ],
    },
    Preset {
        label: "Tech Bench",
        ids: &[
            "smartmontools.smartmontools",
            "REALiX.HWiNFO",
            "LibreHardwareMonitor.LibreHardwareMonitor",
            "Rem0o.FanControl",
            "CPUID.CPU-Z",
            "TechPowerUp.GPU-Z",
            "CrystalDewWorld.CrystalDiskInfo",
            "CrystalDewWorld.CrystalDiskMark",
            "OCBase.OCCT.Personal",
            "Geeks3D.FurMark.2",
            "Maxon.CinebenchR23",
            "NirSoft.BatteryInfoView",
            "Devolutions.UniGetUI",
            "GlennDelahoy.SnappyDriverInstallerOrigin",
        ],
    },
];

pub const CATALOG: &[AppDef] = &[
    // Essentials
    app!("Google.Chrome", "Google Chrome", "Essentials", "Fast mainstream browser", true),
    app!("Mozilla.Firefox", "Mozilla Firefox", "Essentials", "Privacy-friendly browser", false),
    app!("Brave.Brave", "Brave", "Essentials", "Browser with built-in ad blocking", false),
    app!("7zip.7zip", "7-Zip", "Essentials", "Archive manager (zip, rar, 7z...)", true),
    app!("VideoLAN.VLC", "VLC media player", "Essentials", "Plays every video/audio format", true),
    app!("Notepad++.Notepad++", "Notepad++", "Essentials", "Powerful text editor", true),
    app!("Adobe.Acrobat.Reader.64-bit", "Adobe Acrobat Reader", "Essentials", "PDF reader", false),
    app!("SumatraPDF.SumatraPDF", "SumatraPDF", "Essentials", "Light & fast PDF/ebook reader", true),
    app!("Microsoft.PowerToys", "PowerToys", "Essentials", "Microsoft productivity utilities", false),
    app!("voidtools.Everything", "Everything", "Essentials", "Instant file search", true),
    app!("Microsoft.VCRedist.2015+.x64", "Visual C++ Runtime 2015-2022", "Essentials", "Required by many apps and games", true),
    app!("Microsoft.DotNet.DesktopRuntime.8", ".NET Desktop Runtime 8", "Essentials", "Required by many apps", true),
    app!("Microsoft.DirectX", "DirectX runtime", "Essentials", "Legacy DirectX files for older games", true),
    app!("Oracle.JavaRuntimeEnvironment", "Java Runtime", "Essentials", "Needed by some apps / Minecraft", false),
    app!("ShareX.ShareX", "ShareX", "Essentials", "Screenshots & screen recording", false),
    app!("Bitwarden.Bitwarden", "Bitwarden", "Essentials", "Open-source password manager", false),
    // Office & Study
    app!("TheDocumentFoundation.LibreOffice", "LibreOffice", "Office & Study", "Free Word/Excel/PowerPoint alternative", true),
    app!("Zoom.Zoom", "Zoom", "Office & Study", "Video meetings / online classes", false),
    app!("Microsoft.Teams", "Microsoft Teams", "Office & Study", "Meetings & classes", false),
    app!("Google.GoogleDrive", "Google Drive", "Office & Study", "Cloud storage sync", false),
    app!("Obsidian.Obsidian", "Obsidian", "Office & Study", "Markdown notes", false),
    app!("Notion.Notion", "Notion", "Office & Study", "Notes & project workspace", false),
    app!("Anki.Anki", "Anki", "Office & Study", "Flashcards for studying", false),
    app!("DigitalScholar.Zotero", "Zotero", "Office & Study", "Reference & citation manager", false),
    // Media
    app!("Spotify.Spotify", "Spotify", "Media & Social", "Music streaming", false),
    app!("Discord.Discord", "Discord", "Media & Social", "Chat & voice", false),
    app!("Telegram.TelegramDesktop", "Telegram", "Media & Social", "Messenger", false),
    app!("OBSProject.OBSStudio", "OBS Studio", "Media & Social", "Streaming & recording", false),
    // Gaming
    app!("Valve.Steam", "Steam", "Gaming", "Game store & launcher", false),
    app!("EpicGames.EpicGamesLauncher", "Epic Games Launcher", "Gaming", "Game store (free weekly games)", false),
    app!("GOG.Galaxy", "GOG Galaxy", "Gaming", "DRM-free game library", false),
    app!("Ubisoft.Connect", "Ubisoft Connect", "Gaming", "Ubisoft launcher", false),
    app!("ElectronicArts.EADesktop", "EA app", "Gaming", "EA launcher", false),
    app!("Guru3D.Afterburner", "MSI Afterburner", "Gaming", "GPU monitoring & overclocking", false),
    // Developer
    app!("Git.Git", "Git", "Developer", "Version control", false),
    app!("Microsoft.VisualStudioCode", "Visual Studio Code", "Developer", "Code editor", false),
    app!("Python.Python.3.12", "Python 3.12", "Developer", "Python runtime", false),
    app!("OpenJS.NodeJS.LTS", "Node.js LTS", "Developer", "JavaScript runtime", false),
    app!("Microsoft.WindowsTerminal", "Windows Terminal", "Developer", "Modern terminal", false),
    app!("Microsoft.PowerShell", "PowerShell 7", "Developer", "Modern cross-platform PowerShell", false),
    app!("Rustlang.Rustup", "Rust (rustup)", "Developer", "Rust toolchain installer", false),
    app!("JetBrains.Toolbox", "JetBrains Toolbox", "Developer", "IntelliJ / PyCharm / etc.", false),
    app!("Docker.DockerDesktop", "Docker Desktop", "Developer", "Containers", false),
    app!("Postman.Postman", "Postman", "Developer", "API testing", false),
    // Creative
    app!("GIMP.GIMP", "GIMP", "Creative", "Photo editing", false),
    app!("Inkscape.Inkscape", "Inkscape", "Creative", "Vector graphics", false),
    app!("BlenderFoundation.Blender", "Blender", "Creative", "3D modelling & rendering", false),
    app!("Audacity.Audacity", "Audacity", "Creative", "Audio editor", false),
    app!("HandBrake.HandBrake", "HandBrake", "Creative", "Video converter", false),
    app!("KDE.Krita", "Krita", "Creative", "Digital painting", false),
    app!("KDE.Kdenlive", "Kdenlive", "Creative", "Video editor", false),
    app!("Figma.Figma", "Figma", "Creative", "UI design", false),
    // Diagnostics
    app!("smartmontools.smartmontools", "smartmontools (smartctl)", "Diagnostics & Benchmarks", "Deep SSD/HDD SMART data — unlocks extra details in this app", true),
    app!("REALiX.HWiNFO", "HWiNFO", "Diagnostics & Benchmarks", "Deepest sensor viewer (fans, voltages, temps, throttling flags)", true),
    app!("LibreHardwareMonitor.LibreHardwareMonitor", "LibreHardwareMonitor (GitHub)", "Diagnostics & Benchmarks", "Open-source fan RPM, temps, power & clock monitor", false),
    app!("Rem0o.FanControl", "FanControl (GitHub)", "Diagnostics & Benchmarks", "Open-source custom fan curve & RPM tool", false),
    app!("CPUID.CPU-Z", "CPU-Z", "Diagnostics & Benchmarks", "CPU / RAM / mainboard details", true),
    app!("TechPowerUp.GPU-Z", "GPU-Z", "Diagnostics & Benchmarks", "GPU details & sensors", true),
    app!("CrystalDewWorld.CrystalDiskInfo", "CrystalDiskInfo", "Diagnostics & Benchmarks", "Drive health (S.M.A.R.T.)", true),
    app!("CrystalDewWorld.CrystalDiskMark", "CrystalDiskMark", "Diagnostics & Benchmarks", "Drive speed benchmark", false),
    app!("CPUID.HWMonitor", "HWMonitor", "Diagnostics & Benchmarks", "Temperature & voltage monitor", false),
    app!("OCBase.OCCT.Personal", "OCCT", "Diagnostics & Benchmarks", "Stability / stress testing", false),
    app!("Geeks3D.FurMark.2", "FurMark 2", "Diagnostics & Benchmarks", "GPU stress test", false),
    app!("Maxon.CinebenchR23", "Cinebench R23", "Diagnostics & Benchmarks", "CPU rendering benchmark", false),
    app!("NirSoft.BatteryInfoView", "BatteryInfoView", "Diagnostics & Benchmarks", "Battery wear & capacity details", false),
    app!("Ookla.Speedtest.Desktop", "Speedtest", "Diagnostics & Benchmarks", "Internet speed", false),
    app!("Microsoft.Sysinternals.Suite", "Sysinternals Suite", "Diagnostics & Benchmarks", "Microsoft power-user tools", false),
    app!("WinDirStat.WinDirStat", "WinDirStat", "Diagnostics & Benchmarks", "Disk usage visualiser", false),
    // Drivers & bulk installers
    app!("Devolutions.UniGetUI", "UniGetUI (GitHub)", "Drivers & Bulk installers", "Top open-source GUI for bulk install/update (winget, Scoop, Chocolatey)", true),
    app!("GlennDelahoy.SnappyDriverInstallerOrigin", "Snappy Driver Installer Origin", "Drivers & Bulk installers", "Open-source bulk offline/online driver installer", false),
    app!("Intel.IntelDriverAndSupportAssistant", "Intel Driver & Support Assistant", "Drivers & Bulk installers", "Finds Intel drivers", false),
    app!("Chocolatey.Chocolatey", "Chocolatey (GitHub)", "Drivers & Bulk installers", "CLI package manager & bulk automation", false),
    app!("Rufus.Rufus", "Rufus (GitHub)", "Drivers & Bulk installers", "Create bootable USB drives", false),
    app!("Ventoy.Ventoy", "Ventoy (GitHub)", "Drivers & Bulk installers", "Multi-ISO bootable USB", false),
    // Security
    app!("Malwarebytes.Malwarebytes", "Malwarebytes", "Security & Remote", "Malware scanner", false),
    app!("TeamViewer.TeamViewer", "TeamViewer", "Security & Remote", "Remote support", false),
    app!("AnyDesk.AnyDesk", "AnyDesk", "Security & Remote", "Remote desktop", false),
];

#[derive(Clone, Debug, PartialEq)]
pub enum InstStatus {
    Queued,
    Running,
    Done,
    Already,
    Failed(i32),
}

pub fn winget_available() -> bool {
    hidden_cmd("winget").arg("--version").stdout(Stdio::null()).stderr(Stdio::null()).status().map(|s| s.success()).unwrap_or(false)
}

/// Uses `winget export` first for exact, untruncated package IDs; falls back to `winget list`.
pub fn detect_installed(tx: Sender<Msg>, ctx: eframe::egui::Context) {
    std::thread::spawn(move || {
        let ok = winget_available();
        let mut set = HashSet::new();
        if ok {
            let tmp = std::env::temp_dir().join(format!("li_wg_export_{}.json", std::process::id()));
            let exported = hidden_cmd("winget")
                .args(["export", "-o"])
                .arg(&tmp)
                .args(["--accept-source-agreements", "--disable-interactivity"])
                .stdout(Stdio::null())
                .stderr(Stdio::null())
                .status()
                .map(|s| s.success())
                .unwrap_or(false);
            let mut got_json = false;
            if exported {
                if let Ok(bytes) = std::fs::read(&tmp) {
                    if let Ok(v) = serde_json::from_slice::<Value>(&bytes) {
                        got_json = true;
                        let mut found = HashSet::new();
                        if let Some(sources) = v["Sources"].as_array() {
                            for src in sources {
                                if let Some(pkgs) = src["Packages"].as_array() {
                                    for p in pkgs {
                                        if let Some(id) = p["PackageIdentifier"].as_str() {
                                            found.insert(id.to_lowercase());
                                        }
                                    }
                                }
                            }
                        }
                        for a in CATALOG {
                            if found.contains(&a.id.to_lowercase()) {
                                set.insert(a.id.to_string());
                            }
                        }
                    }
                }
            }
            let _ = std::fs::remove_file(&tmp);
            if !got_json {
                if let Ok(o) = hidden_cmd("winget").args(["list", "--accept-source-agreements", "--disable-interactivity"]).output() {
                    let text = String::from_utf8_lossy(&o.stdout).to_lowercase();
                    for a in CATALOG {
                        if text.contains(&a.id.to_lowercase()) {
                            set.insert(a.id.to_string());
                        }
                    }
                }
            }
        }
        let _ = tx.send(Msg::Installed { winget: ok, set });
        ctx.request_repaint();
    });
}

fn stream(
    mut cmd: std::process::Command,
    tx: &Sender<Msg>,
    ctx: &eframe::egui::Context,
    cancel: &AtomicBool,
    active_pid: &Arc<Mutex<Option<u32>>>,
) -> i32 {
    let child = cmd.stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped()).spawn();
    let Ok(mut child) = child else {
        let _ = tx.send(Msg::InstallLog("Could not start winget (is it installed?)".into()));
        return -1;
    };
    if let Ok(mut g) = active_pid.lock() {
        *g = Some(child.id());
    }
    if let Some(mut err) = child.stderr.take() {
        let tx2 = tx.clone();
        std::thread::spawn(move || {
            let mut s = String::new();
            let _ = err.read_to_string(&mut s);
            for l in s.lines().filter(|l| !l.trim().is_empty()) {
                let _ = tx2.send(Msg::InstallLog(l.trim().to_string()));
            }
        });
    }
    if let Some(mut out) = child.stdout.take() {
        let mut buf = [0u8; 4096];
        let mut line = Vec::<u8>::new();
        loop {
            if cancel.load(Ordering::Relaxed) {
                let _ = child.kill();
                break;
            }
            match out.read(&mut buf) {
                Ok(0) | Err(_) => break,
                Ok(n) => {
                    for &b in &buf[..n] {
                        if b == b'\n' || b == b'\r' {
                            if !line.is_empty() {
                                let l = String::from_utf8_lossy(&line).trim().to_string();
                                line.clear();
                                let noise = l.len() < 3 || l.chars().all(|c| "-\\|/ ".contains(c)) || l.contains('█') || l.contains('▒');
                                if !noise {
                                    let _ = tx.send(Msg::InstallLog(l));
                                    ctx.request_repaint();
                                }
                            }
                        } else {
                            line.push(b);
                        }
                    }
                }
            }
        }
    }
    let code = child.wait().map(|s| s.code().unwrap_or(-1)).unwrap_or(-1);
    if let Ok(mut g) = active_pid.lock() {
        *g = None;
    }
    code
}

pub fn kill_active(active_pid: &Arc<Mutex<Option<u32>>>) {
    if let Ok(g) = active_pid.lock() {
        if let Some(pid) = *g {
            let _ = hidden_cmd("taskkill").args(["/PID", &pid.to_string(), "/F", "/T"]).spawn();
        }
    }
}

pub fn install_many(
    ids: Vec<&'static AppDef>,
    tx: Sender<Msg>,
    ctx: eframe::egui::Context,
    cancel: Arc<AtomicBool>,
    active_pid: Arc<Mutex<Option<u32>>>,
) {
    std::thread::spawn(move || {
        for a in &ids {
            let _ = tx.send(Msg::InstallStatus(a.id.to_string(), InstStatus::Queued));
        }
        for (i, a) in ids.iter().enumerate() {
            if cancel.load(Ordering::Relaxed) {
                break;
            }
            let _ = tx.send(Msg::InstallStatus(a.id.to_string(), InstStatus::Running));
            let _ = tx.send(Msg::InstallLog(format!("-- [{}/{}] Installing {} ({})", i + 1, ids.len(), a.name, a.id)));
            ctx.request_repaint();
            let mut cmd = hidden_cmd("winget");
            cmd.args([
                "install",
                "--id",
                a.id,
                "-e",
                "--silent",
                "--accept-package-agreements",
                "--accept-source-agreements",
                "--disable-interactivity",
                "--source",
                a.source,
            ]);
            let code = stream(cmd, &tx, &ctx, &cancel, &active_pid);
            let st = match code {
                0 => InstStatus::Done,
                -1978335189 | -1978335135 => InstStatus::Already,
                c => InstStatus::Failed(c),
            };
            let _ = tx.send(Msg::InstallStatus(a.id.to_string(), st));
        }
        let _ = tx.send(Msg::InstallDone);
        ctx.request_repaint();
    });
}

pub fn upgrade_all(
    tx: Sender<Msg>,
    ctx: eframe::egui::Context,
    cancel: Arc<AtomicBool>,
    active_pid: Arc<Mutex<Option<u32>>>,
) {
    std::thread::spawn(move || {
        let _ = tx.send(Msg::InstallLog("-- Updating every installed program (winget upgrade --all)".into()));
        let mut cmd = hidden_cmd("winget");
        cmd.args([
            "upgrade",
            "--all",
            "--silent",
            "--include-unknown",
            "--accept-package-agreements",
            "--accept-source-agreements",
            "--disable-interactivity",
        ]);
        let code = stream(cmd, &tx, &ctx, &cancel, &active_pid);
        let _ = tx.send(Msg::InstallLog(format!("Upgrade finished (exit code {code})")));
        let _ = tx.send(Msg::InstallDone);
        ctx.request_repaint();
    });
}

/// Launches Chris Titus Tech's WinUtil in a visible PowerShell window (official GitHub project).
pub fn launch_winutil() {
    let _ = std::process::Command::new("powershell.exe")
        .args(["-NoExit", "-ExecutionPolicy", "Bypass", "-Command", "irm https://christitus.com/win | iex"])
        .spawn();
}

/// Launches Scoop's official installer in a visible PowerShell window.
pub fn launch_scoop() {
    let _ = std::process::Command::new("powershell.exe")
        .args([
            "-NoExit",
            "-ExecutionPolicy",
            "Bypass",
            "-Command",
            "Set-ExecutionPolicy -ExecutionPolicy RemoteSigned -Scope CurrentUser; Invoke-RestMethod -Uri https://get.scoop.sh | Invoke-Expression",
        ])
        .spawn();
}

/// Official smartmontools 7.5 Windows installer (1.44 MB) packed right inside the `.exe`
/// so deep NVMe/SATA SSD health, wear, TB written and bad sectors work OFFLINE on first try!
const SMARTMONTOOLS_SETUP: &[u8] = include_bytes!("../assets/smartmontools-setup.exe");

pub fn install_bundled_smartmontools(tx: Sender<Msg>, ctx: eframe::egui::Context) {
    std::thread::spawn(move || {
        let out_path = std::env::temp_dir().join("smartmontools-7.5-setup.exe");
        if let Err(e) = std::fs::write(&out_path, SMARTMONTOOLS_SETUP) {
            let _ = tx.send(Msg::SmartInstalled(Err(format!("Could not extract installer: {e}"))));
            ctx.request_repaint();
            return;
        }
        let esc = out_path.display().to_string().replace('\'', "''");
        let ps = if crate::util::is_admin() {
            format!("$p=Start-Process -FilePath '{esc}' -ArgumentList '/S' -Wait -PassThru; exit $p.ExitCode")
        } else {
            format!("try{{ $p=Start-Process -FilePath '{esc}' -ArgumentList '/S' -Verb RunAs -Wait -PassThru; exit $p.ExitCode }}catch{{ exit 1 }}")
        };
        let status = hidden_cmd(crate::util::ps_exe())
            .args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-Command", &ps])
            .status();
        let _ = std::fs::remove_file(&out_path);
        match status {
            Ok(s) if s.success() => {
                let _ = tx.send(Msg::SmartInstalled(Ok(())));
            }
            Ok(s) => {
                let _ = tx.send(Msg::SmartInstalled(Err(format!("Installer exited with code {:?} (UAC cancelled?)", s.code()))));
            }
            Err(e) => {
                let _ = tx.send(Msg::SmartInstalled(Err(e.to_string())));
            }
        }
        ctx.request_repaint();
    });
}

pub fn export_json(path: &std::path::Path, ids: &[&str]) -> std::io::Result<()> {
    let pk: Vec<String> = ids.iter().map(|i| format!("{{\"PackageIdentifier\":\"{i}\"}}")).collect();
    let json = format!(
        "{{\"$schema\":\"https://aka.ms/winget-packages.schema.2.0.json\",\"Sources\":[{{\"Packages\":[{}],\"SourceDetails\":{{\"Argument\":\"https://cdn.winget.microsoft.com/cache\",\"Identifier\":\"Microsoft.Winget.Source_8wekyb3d8bbwe\",\"Name\":\"winget\",\"Type\":\"Microsoft.PreIndexed.Package\"}}}}]}}",
        pk.join(",")
    );
    std::fs::write(path, json)
}
