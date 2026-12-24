//! Live sensors: CPU load, memory, power state (native Win32) + a background PowerShell
//! monitor for temperature / clock / battery discharge (via WMI performance classes).
use crate::util::hidden_cmd;
use crate::Msg;
use serde::Deserialize;
use std::io::{BufRead, BufReader};
use std::process::Stdio;
use std::sync::mpsc::Sender;
use std::sync::{Mutex, OnceLock};

#[derive(Deserialize, Default, Clone, Debug)]
#[serde(default)]
pub struct Sensor {
    pub temp: Option<f64>,
    pub mhz: Option<f64>,
    pub perf: Option<f64>,
    pub rem: Option<f64>,
    pub dis: Option<f64>,
    pub chg: Option<f64>,
    pub volt: Option<f64>,
    pub ac: bool,
    pub charging: bool,
    pub discharging: bool,
    pub fan: Option<f64>,
    // Optional discrete GPU telemetry via nvidia-smi
    pub gpu_name: Option<String>,
    pub gpu_temp: Option<f64>,
    pub gpu_load: Option<f64>,
    pub gpu_vram_used: Option<f64>,
    pub gpu_vram_total: Option<f64>,
    pub gpu_power_w: Option<f64>,
    pub gpu_fan_pct: Option<f64>,
    pub gpu_mhz: Option<f64>,
}

static LATEST: OnceLock<Mutex<Sensor>> = OnceLock::new();
static MONITOR_PID: OnceLock<Mutex<Option<u32>>> = OnceLock::new();

pub fn latest() -> Sensor {
    LATEST.get_or_init(|| Mutex::new(Sensor::default())).lock().map(|s| s.clone()).unwrap_or_default()
}

fn set_latest(s: Sensor) {
    if let Ok(mut g) = LATEST.get_or_init(|| Mutex::new(Sensor::default())).lock() {
        *g = s;
    }
}

pub fn spawn_monitor(tx: Sender<Msg>, ctx: eframe::egui::Context) {
    std::thread::spawn(move || {
        let path = std::env::temp_dir().join(format!("li_monitor_{}.ps1", std::process::id()));
        let mut data = vec![0xEF, 0xBB, 0xBF];
        data.extend_from_slice(crate::inv::SCRIPT_MONITOR.as_bytes());
        if std::fs::write(&path, data).is_err() {
            return;
        }
        let child = hidden_cmd(crate::util::ps_exe())
            .args(["-NoProfile", "-NonInteractive", "-ExecutionPolicy", "Bypass", "-File"])
            .arg(&path)
            .env("LI_PARENT", std::process::id().to_string())
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::null())
            .spawn();
        let Ok(mut child) = child else { return };
        *MONITOR_PID.get_or_init(|| Mutex::new(None)).lock().unwrap() = Some(child.id());
        if let Some(out) = child.stdout.take() {
            for line in BufReader::new(out).lines().map_while(Result::ok) {
                let line = crate::util::clean(&line);
                if let Ok(s) = serde_json::from_str::<Sensor>(&line) {
                    set_latest(s.clone());
                    if tx.send(Msg::Sensor(s)).is_err() {
                        break;
                    }
                    ctx.request_repaint();
                }
            }
        }
        let _ = child.kill();
        let _ = std::fs::remove_file(&path);
    });
}

pub fn kill_monitor() {
    if let Some(m) = MONITOR_PID.get() {
        if let Ok(g) = m.lock() {
            if let Some(pid) = *g {
                let _ = hidden_cmd("taskkill").args(["/PID", &pid.to_string(), "/F", "/T"]).output();
            }
        }
    }
}

// ------------------------------------------------------------------ CPU load / RAM / power
#[derive(Default)]
pub struct CpuMeter {
    last: Option<(u64, u64, u64)>,
}

fn ft(f: windows_sys::Win32::Foundation::FILETIME) -> u64 {
    ((f.dwHighDateTime as u64) << 32) | f.dwLowDateTime as u64
}

impl CpuMeter {
    /// Returns CPU utilisation 0..100 since the previous call.
    pub fn sample(&mut self) -> f64 {
        use windows_sys::Win32::Foundation::FILETIME;
        use windows_sys::Win32::System::Threading::GetSystemTimes;
        let mut i: FILETIME = unsafe { std::mem::zeroed() };
        let mut k: FILETIME = unsafe { std::mem::zeroed() };
        let mut u: FILETIME = unsafe { std::mem::zeroed() };
        unsafe { GetSystemTimes(&mut i, &mut k, &mut u) };
        let cur = (ft(i), ft(k), ft(u));
        let out = if let Some(prev) = self.last {
            let di = cur.0.saturating_sub(prev.0) as f64;
            let dt = (cur.1.saturating_sub(prev.1) + cur.2.saturating_sub(prev.2)) as f64;
            if dt > 0.0 {
                ((dt - di) / dt * 100.0).clamp(0.0, 100.0)
            } else {
                0.0
            }
        } else {
            0.0
        };
        self.last = Some(cur);
        out
    }
}

/// (total, available) physical memory in bytes.
pub fn mem_status() -> (f64, f64) {
    use windows_sys::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};
    unsafe {
        let mut m: MEMORYSTATUSEX = std::mem::zeroed();
        m.dwLength = std::mem::size_of::<MEMORYSTATUSEX>() as u32;
        GlobalMemoryStatusEx(&mut m);
        (m.ullTotalPhys as f64, m.ullAvailPhys as f64)
    }
}

#[derive(Clone, Copy, Default, Debug)]
#[allow(dead_code)]
pub struct PowerState {
    pub on_ac: Option<bool>,
    pub battery_present: bool,
    pub percent: Option<u8>,
    pub secs_left: Option<u32>,
}

pub fn power_state() -> PowerState {
    use windows_sys::Win32::System::Power::{GetSystemPowerStatus, SYSTEM_POWER_STATUS};
    unsafe {
        let mut s: SYSTEM_POWER_STATUS = std::mem::zeroed();
        if GetSystemPowerStatus(&mut s) == 0 {
            return PowerState::default();
        }
        PowerState {
            on_ac: match s.ACLineStatus {
                0 => Some(false),
                1 => Some(true),
                _ => None,
            },
            battery_present: s.BatteryFlag != 128 && s.BatteryFlag != 255,
            percent: if s.BatteryLifePercent <= 100 { Some(s.BatteryLifePercent) } else { None },
            secs_left: if s.BatteryLifeTime != u32::MAX { Some(s.BatteryLifeTime) } else { None },
        }
    }
}

/// Fallback CPU clock (average MHz over logical cores) through CallNtPowerInformation.
pub fn cpu_mhz_nt() -> Option<f64> {
    use windows_sys::Win32::System::Power::{CallNtPowerInformation, ProcessorInformation};
    #[repr(C)]
    #[derive(Clone, Copy, Default)]
    struct Ppi {
        number: u32,
        max_mhz: u32,
        cur_mhz: u32,
        mhz_limit: u32,
        max_idle: u32,
        cur_idle: u32,
    }
    let n = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1);
    let mut v = vec![Ppi::default(); n];
    let st = unsafe {
        CallNtPowerInformation(
            ProcessorInformation,
            std::ptr::null(),
            0,
            v.as_mut_ptr() as *mut _,
            (std::mem::size_of::<Ppi>() * n) as u32,
        )
    };
    if st != 0 {
        return None;
    }
    let sum: f64 = v.iter().map(|p| p.cur_mhz as f64).sum();
    if sum > 0.0 {
        Some(sum / n as f64)
    } else {
        None
    }
}
