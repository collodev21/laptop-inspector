//! Small shared helpers: hidden process spawning, PowerShell runner, formatting.
use std::os::windows::process::CommandExt;
use std::process::{Command, Stdio};

pub const NO_WINDOW: u32 = 0x0800_0000;

pub fn hidden_cmd(program: &str) -> Command {
    let mut c = Command::new(program);
    c.creation_flags(NO_WINDOW);
    c
}

/// Uses 64-bit PowerShell via `Sysnative` when a 32-bit build runs on 64-bit Windows,
/// so WMI/CIM, Registry, `nvidia-smi` and `Get-PhysicalDisk` see the real OS.
pub fn ps_exe() -> &'static str {
    #[cfg(target_arch = "x86")]
    {
        if std::path::Path::new(r"C:\Windows\Sysnative\WindowsPowerShell\v1.0\powershell.exe").exists() {
            return r"C:\Windows\Sysnative\WindowsPowerShell\v1.0\powershell.exe";
        }
    }
    "powershell.exe"
}

/// Runs a PowerShell script (written to a temp file, UTF-8 BOM) and returns stdout.
pub fn run_ps(script: &str, tag: &str) -> Result<String, String> {
    let path = std::env::temp_dir().join(format!("li_{}_{}.ps1", tag, std::process::id()));
    let mut data = vec![0xEF, 0xBB, 0xBF];
    data.extend_from_slice(script.as_bytes());
    std::fs::write(&path, data).map_err(|e| e.to_string())?;
    let out = hidden_cmd(ps_exe())
        .args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File"])
        .arg(&path)
        .stdin(Stdio::null())
        .output();
    let _ = std::fs::remove_file(&path);
    let out = out.map_err(|e| e.to_string())?;
    Ok(clean(&String::from_utf8_lossy(&out.stdout)))
}

pub fn clean(s: &str) -> String {
    s.trim_start_matches('\u{feff}').trim().to_string()
}

pub fn is_admin() -> bool {
    unsafe { windows_sys::Win32::UI::Shell::IsUserAnAdmin() != 0 }
}

pub fn open_path(p: &str) {
    let _ = hidden_cmd("cmd.exe").args(["/C", "start", "", p]).spawn();
}

pub fn gb(bytes: f64) -> String {
    let g = bytes / 1_073_741_824.0;
    if g >= 1000.0 {
        format!("{:.2} TB", g / 1024.0)
    } else if g >= 10.0 {
        format!("{:.0} GB", g)
    } else {
        format!("{:.1} GB", g)
    }
}

pub fn opt_str(s: &str) -> &str {
    if s.trim().is_empty() {
        "—"
    } else {
        s
    }
}

pub fn html_escape(s: &str) -> String {
    s.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
}

pub fn arch_label() -> &'static str {
    #[cfg(target_arch = "x86")]
    {
        "32-bit (x86)"
    }
    #[cfg(not(target_arch = "x86"))]
    {
        "64-bit (x64)"
    }
}

pub fn now_stamp() -> String {
    // local time via PowerShell-free approach: use SystemTime UTC-based fallback
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0);
    let mut st: windows_sys::Win32::Foundation::SYSTEMTIME = unsafe { std::mem::zeroed() };
    unsafe { windows_sys::Win32::System::SystemInformation::GetLocalTime(&mut st) };
    let _ = secs;
    format!(
        "{:04}-{:02}-{:02} {:02}:{:02}",
        st.wYear, st.wMonth, st.wDay, st.wHour, st.wMinute
    )
}
