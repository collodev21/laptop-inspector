//! Hardware / OS inventory: collected through small PowerShell (CIM) scripts that
//! run in parallel and return JSON. Everything is deserialised leniently.
use crate::util::{hidden_cmd, run_ps};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer};
use serde_json::Value;

pub fn vec_lenient<'de, D, T>(d: D) -> Result<Vec<T>, D::Error>
where
    D: Deserializer<'de>,
    T: DeserializeOwned,
{
    let v = Value::deserialize(d)?;
    match v {
        Value::Null => Ok(vec![]),
        Value::Array(a) => Ok(a.into_iter().filter_map(|x| serde_json::from_value(x).ok()).collect()),
        other => Ok(serde_json::from_value(other).map(|x| vec![x]).unwrap_or_default()),
    }
}

fn f64_lenient<'de, D: Deserializer<'de>>(d: D) -> Result<f64, D::Error> {
    let v = Value::deserialize(d)?;
    Ok(v.as_f64().or_else(|| v.as_str().and_then(|s| s.parse().ok())).unwrap_or(0.0))
}

#[derive(Deserialize, Default, Clone, Debug)]
#[serde(default)]
pub struct SystemInfo {
    pub manufacturer: String,
    pub model: String,
    pub family: String,
    pub sku: String,
    pub serial: String,
    pub uuid: String,
    pub bios_vendor: String,
    pub bios_version: String,
    pub bios_date: String,
    pub board: String,
    pub chassis: String,
    pub pc_type: f64,
    pub boot_mode: String,
}

#[derive(Deserialize, Default, Clone, Debug)]
#[serde(default)]
pub struct OsInfo {
    pub name: String,
    pub version: String,
    pub display_version: String,
    pub build: String,
    pub arch: String,
    pub installed: String,
    pub last_boot: String,
    pub locale: String,
    pub user: String,
}

#[derive(Deserialize, Default, Clone, Debug)]
#[serde(default)]
pub struct CpuInfo {
    pub name: String,
    pub manufacturer: String,
    pub cores: f64,
    pub threads: f64,
    pub max_mhz: f64,
    pub l2_kb: f64,
    pub l3_kb: f64,
    pub socket: String,
    pub virtualization: bool,
    pub family: String,
}

#[derive(Deserialize, Default, Clone, Debug)]
#[serde(default)]
pub struct RamModule {
    pub capacity: f64,
    pub speed: f64,
    pub configured: f64,
    pub manufacturer: String,
    pub part: String,
    pub smbios_type: f64,
    pub form: f64,
    pub locator: String,
    pub voltage: f64,
}

impl RamModule {
    pub fn kind(&self) -> &'static str {
        match self.smbios_type as u32 {
            20 => "DDR",
            21 => "DDR2",
            24 => "DDR3",
            26 => "DDR4",
            29 => "LPDDR3",
            30 => "LPDDR4",
            34 => "DDR5",
            35 => "LPDDR5",
            0 => "RAM",
            _ => "RAM",
        }
    }
    pub fn form_name(&self) -> &'static str {
        match self.form as u32 {
            8 => "DIMM",
            12 => "SODIMM",
            13 => "SRIMM",
            _ => "Soldered/Other",
        }
    }
}

#[derive(Deserialize, Default, Clone, Debug)]
#[serde(default)]
pub struct RamInfo {
    pub slots: f64,
    pub max_kb: f64,
    #[serde(deserialize_with = "vec_lenient")]
    pub modules: Vec<RamModule>,
}

impl RamInfo {
    pub fn total_bytes(&self) -> f64 {
        self.modules.iter().map(|m| m.capacity).sum()
    }
}

#[derive(Deserialize, Default, Clone, Debug)]
#[serde(default)]
pub struct GpuInfo {
    pub name: String,
    pub vram: f64,
    pub driver: String,
    pub driver_date: String,
    pub pnp: String,
    pub width: f64,
    pub height: f64,
    pub refresh: f64,
    pub status: String,
}

impl GpuInfo {
    pub fn is_discrete(&self) -> bool {
        let n = self.name.to_lowercase();
        (n.contains("nvidia") || n.contains("geforce") || n.contains("rtx") || n.contains("gtx") || n.contains("quadro"))
            || (n.contains("radeon")
                && (n.contains(" rx ") || n.contains("rx ") || n.contains("pro w") || n.contains("radeon 6") || n.contains("radeon 7") && !n.contains("graphics")))
            || n.contains("arc a") || n.contains("arc(tm) a") || n.contains("arc b")
    }
    pub fn is_virtual(&self) -> bool {
        let n = self.name.to_lowercase();
        n.contains("basic display") || n.contains("virtual") || n.contains("parsec") || n.contains("remote") || n.contains("indirect")
    }
}

#[derive(Deserialize, Default, Clone, Debug)]
#[serde(default)]
pub struct DisplayInfo {
    pub name: String,
    pub manufacturer: String,
    pub serial: String,
    pub year: f64,
    pub week: f64,
    pub diag_in: f64,
}

#[derive(Deserialize, Default, Clone, Debug)]
#[serde(default)]
pub struct Core {
    pub system: SystemInfo,
    pub os: OsInfo,
    pub cpu: CpuInfo,
    pub ram: RamInfo,
    #[serde(deserialize_with = "vec_lenient")]
    pub gpus: Vec<GpuInfo>,
    #[serde(deserialize_with = "vec_lenient")]
    pub displays: Vec<DisplayInfo>,
}

// ---------------------------------------------------------------- storage
#[derive(Deserialize, Default, Clone, Debug)]
#[serde(default)]
pub struct PDisk {
    pub id: String,
    pub name: String,
    pub media: String,
    pub bus: String,
    pub size: f64,
    pub health: String,
    pub status: String,
    pub serial: String,
    pub firmware: String,
    #[serde(deserialize_with = "f64_lenient")]
    pub spindle: f64,
    pub temp: Option<f64>,
    pub temp_max: Option<f64>,
    pub wear: Option<f64>,
    pub power_on_hours: Option<f64>,
    pub read_errors: Option<f64>,
    pub write_errors: Option<f64>,
    pub read_errors_unc: Option<f64>,
    pub write_errors_unc: Option<f64>,
    pub start_stop: Option<f64>,
    pub load_unload: Option<f64>,
    #[serde(skip)]
    pub smart: Option<Smart>,
}

impl PDisk {
    pub fn is_nvme(&self) -> bool {
        self.bus.eq_ignore_ascii_case("nvme")
    }
    pub fn kind(&self) -> String {
        let m = self.media.to_lowercase();
        if self.is_nvme() {
            "NVMe SSD".into()
        } else if m == "ssd" {
            format!("{} SSD", self.bus)
        } else if m == "hdd" || self.spindle > 0.0 {
            format!("{} HDD", self.bus)
        } else if self.bus.eq_ignore_ascii_case("usb") {
            "USB drive".into()
        } else if self.bus.eq_ignore_ascii_case("sata") {
            "SATA (HDD/SSD)".into()
        } else {
            format!("{} disk", self.bus)
        }
    }
    pub fn is_hdd(&self) -> bool {
        self.media.eq_ignore_ascii_case("hdd") || self.spindle > 0.0
    }
    /// Best known wear percentage used (0-100).
    pub fn wear_used(&self) -> Option<f64> {
        self.smart.as_ref().and_then(|s| s.percent_used).or(self.wear)
    }
    pub fn hours(&self) -> Option<f64> {
        self.smart.as_ref().and_then(|s| s.power_on_hours).or(self.power_on_hours)
    }
    pub fn temperature(&self) -> Option<f64> {
        self.smart.as_ref().and_then(|s| s.temp).or(self.temp)
    }
}

#[derive(Deserialize, Default, Clone, Debug)]
#[serde(default)]
pub struct Volume {
    pub letter: String,
    pub label: String,
    pub fs: String,
    pub size: f64,
    pub free: f64,
    #[serde(rename = "type")]
    pub kind: String,
}

#[derive(Deserialize, Default, Clone, Debug)]
#[serde(default)]
pub struct Storage {
    #[serde(deserialize_with = "vec_lenient")]
    pub disks: Vec<PDisk>,
    #[serde(deserialize_with = "vec_lenient")]
    pub volumes: Vec<Volume>,
    pub predict_failure: Option<bool>,
    pub smartctl: String,
    pub system_drive: String,
}

/// Deep SMART data parsed from smartctl (smartmontools) when available.
#[derive(Clone, Default, Debug)]
pub struct Smart {
    pub passed: Option<bool>,
    pub percent_used: Option<f64>,
    pub power_on_hours: Option<f64>,
    pub power_cycles: Option<f64>,
    pub tb_written: Option<f64>,
    pub tb_read: Option<f64>,
    pub unsafe_shutdowns: Option<f64>,
    pub media_errors: Option<f64>,
    pub spare_pct: Option<f64>,
    pub temp: Option<f64>,
    pub reallocated: Option<f64>,
    pub pending: Option<f64>,
    pub uncorrectable: Option<f64>,
    pub model: String,
}

fn num(v: &Value) -> Option<f64> {
    v.as_f64()
}

pub fn parse_smartctl(v: &Value) -> Smart {
    let mut s = Smart::default();
    s.model = v["model_name"].as_str().unwrap_or("").to_string();
    s.passed = v["smart_status"]["passed"].as_bool();
    s.temp = num(&v["temperature"]["current"]);
    s.power_on_hours = num(&v["power_on_time"]["hours"]);
    s.power_cycles = num(&v["power_cycle_count"]);
    let nv = &v["nvme_smart_health_information_log"];
    if nv.is_object() {
        s.percent_used = num(&nv["percentage_used"]);
        s.tb_written = num(&nv["data_units_written"]).map(|u| u * 512_000.0 / 1e12);
        s.tb_read = num(&nv["data_units_read"]).map(|u| u * 512_000.0 / 1e12);
        s.unsafe_shutdowns = num(&nv["unsafe_shutdowns"]);
        s.media_errors = num(&nv["media_errors"]);
        s.spare_pct = num(&nv["available_spare"]);
        if s.power_on_hours.is_none() {
            s.power_on_hours = num(&nv["power_on_hours"]);
        }
        if s.power_cycles.is_none() {
            s.power_cycles = num(&nv["power_cycles"]);
        }
        if s.temp.is_none() {
            s.temp = num(&nv["temperature"]);
        }
    }
    if let Some(table) = v["ata_smart_attributes"]["table"].as_array() {
        for a in table {
            let id = a["id"].as_u64().unwrap_or(0);
            let raw = a["raw"]["value"].as_f64();
            let val = a["value"].as_f64();
            match id {
                5 => s.reallocated = raw,
                197 => s.pending = raw,
                198 => s.uncorrectable = raw,
                177 | 231 | 233 => {
                    if s.percent_used.is_none() {
                        s.percent_used = val.map(|x| (100.0 - x).clamp(0.0, 100.0));
                    }
                }
                241 => {
                    // Total LBAs written (512-byte sectors in most drives)
                    s.tb_written = raw.map(|l| l * 512.0 / 1e12);
                }
                242 => s.tb_read = raw.map(|l| l * 512.0 / 1e12),
                _ => {}
            }
        }
    }
    s
}

/// Runs smartctl for each physical disk (admin rights required). Returns (disk id, data).
pub fn collect_smart(smartctl: &str) -> Vec<(String, Smart)> {
    let mut out = vec![];
    let scan = hidden_cmd(smartctl).args(["--scan", "-j"]).output();
    let Ok(scan) = scan else { return out };
    let Ok(v) = serde_json::from_slice::<Value>(&scan.stdout) else { return out };
    let Some(devs) = v["devices"].as_array() else { return out };
    for d in devs {
        let name = d["name"].as_str().unwrap_or("");
        let typ = d["type"].as_str().unwrap_or("");
        // /dev/sda -> PhysicalDrive0, /dev/sdb -> 1 ...
        let idx = name
            .strip_prefix("/dev/sd")
            .and_then(|l| l.chars().next())
            .map(|c| (c as u8).saturating_sub(b'a') as usize);
        let Some(idx) = idx else { continue };
        let mut cmd = hidden_cmd(smartctl);
        cmd.args(["-a", "-j", name]);
        if !typ.is_empty() {
            cmd.args(["-d", typ]);
        }
        if let Ok(o) = cmd.output() {
            if let Ok(v) = serde_json::from_slice::<Value>(&o.stdout) {
                if v["smart_status"].is_object() || v["nvme_smart_health_information_log"].is_object() || v["ata_smart_attributes"].is_object() {
                    out.push((idx.to_string(), parse_smartctl(&v)));
                }
            }
        }
    }
    out
}

// ---------------------------------------------------------------- battery
#[derive(Deserialize, Default, Clone, Debug)]
#[serde(default)]
pub struct BatteryHistoryEntry {
    pub date: String,
    pub full_mwh: f64,
    pub design_mwh: f64,
}

#[derive(Deserialize, Default, Clone, Debug)]
#[serde(default)]
pub struct Battery {
    pub present: bool,
    pub design_mwh: f64,
    pub full_mwh: f64,
    pub cycles: f64,
    pub manufacturer: String,
    pub serial: String,
    pub chemistry: String,
    pub manufacture_date: String,
    pub win32_status: f64,
    pub percent: f64,
    pub name: String,
    #[serde(deserialize_with = "vec_lenient")]
    pub history: Vec<BatteryHistoryEntry>,
}

impl Battery {
    pub fn health_pct(&self) -> Option<f64> {
        if self.design_mwh > 0.0 && self.full_mwh > 0.0 {
            Some((self.full_mwh / self.design_mwh * 100.0).min(120.0))
        } else {
            None
        }
    }
}

// ---------------------------------------------------------------- devices
#[derive(Deserialize, Default, Clone, Debug)]
#[serde(default)]
pub struct Problem {
    pub name: String,
    pub code: f64,
    pub class: String,
}

#[derive(Deserialize, Default, Clone, Debug)]
#[serde(default)]
pub struct NetAdapter {
    pub name: String,
    pub mac: String,
    pub enabled: bool,
    pub speed: f64,
}

#[derive(Deserialize, Default, Clone, Debug)]
#[serde(default)]
pub struct Devices {
    #[serde(deserialize_with = "vec_lenient")]
    pub problems: Vec<Problem>,
    #[serde(deserialize_with = "vec_lenient")]
    pub cameras: Vec<String>,
    #[serde(deserialize_with = "vec_lenient")]
    pub biometric: Vec<String>,
    #[serde(deserialize_with = "vec_lenient")]
    pub bluetooth: Vec<String>,
    pub bt_present: bool,
    pub bt_devices: f64,
    #[serde(deserialize_with = "vec_lenient")]
    pub touchscreen: Vec<String>,
    #[serde(deserialize_with = "vec_lenient")]
    pub sensors: Vec<String>,
    #[serde(deserialize_with = "vec_lenient")]
    pub audio: Vec<String>,
    #[serde(deserialize_with = "vec_lenient")]
    pub network: Vec<NetAdapter>,
    #[serde(deserialize_with = "vec_lenient")]
    pub pointing: Vec<String>,
    #[serde(deserialize_with = "vec_lenient")]
    pub keyboards: Vec<String>,
    #[serde(deserialize_with = "vec_lenient")]
    pub usb_controllers: Vec<String>,
    #[serde(deserialize_with = "vec_lenient")]
    pub thunderbolt: Vec<String>,
}

impl Devices {
    pub fn wifi(&self) -> Option<&NetAdapter> {
        self.network.iter().find(|n| {
            let l = n.name.to_lowercase();
            l.contains("wi-fi") || l.contains("wifi") || l.contains("wireless") || l.contains("802.11") || l.contains("wlan")
        })
    }
    pub fn ethernet(&self) -> Option<&NetAdapter> {
        self.network.iter().find(|n| {
            let l = n.name.to_lowercase();
            l.contains("ethernet") || l.contains("gbe") || l.contains("lan controller") || l.contains("rtl8")
        })
    }
}

// ---------------------------------------------------------------- security / history
#[derive(Deserialize, Default, Clone, Debug)]
#[serde(default)]
pub struct Security {
    pub activation: f64,
    pub activation_name: String,
    pub oem_key_in_bios: bool,
    pub domain_joined: bool,
    pub domain: String,
    pub azure_ad_joined: bool,
    #[serde(deserialize_with = "vec_lenient")]
    pub mdm_providers: Vec<String>,
    pub autopilot_tenant: String,
    pub autopilot_forced: bool,
    pub bitlocker_code: Option<f64>,
    pub tpm_enabled: Option<bool>,
    pub tpm_version: String,
    pub secure_boot: Option<bool>,
    pub user_profiles: f64,
    pub installed_apps: f64,
    pub defender_enabled: Option<bool>,
}

// ---------------------------------------------------------------- aggregate
#[derive(Default, Clone, Debug)]
pub struct Inventory {
    pub core: Option<Core>,
    pub storage: Option<Storage>,
    pub battery: Option<Battery>,
    pub devices: Option<Devices>,
    pub security: Option<Security>,
    pub max_refresh: f64,
    pub native_w: f64,
    pub native_h: f64,
    pub errors: Vec<String>,
}

impl Inventory {
    pub fn complete(&self) -> bool {
        self.core.is_some() && self.storage.is_some() && self.battery.is_some() && self.devices.is_some() && self.security.is_some()
    }
    pub fn core(&self) -> Core {
        self.core.clone().unwrap_or_default()
    }
}

pub const SCRIPT_CORE: &str = include_str!("scripts/core.ps1");
pub const SCRIPT_STORAGE: &str = include_str!("scripts/storage.ps1");
pub const SCRIPT_BATTERY: &str = include_str!("scripts/battery.ps1");
pub const SCRIPT_DEVICES: &str = include_str!("scripts/devices.ps1");
pub const SCRIPT_SECURITY: &str = include_str!("scripts/security.ps1");
pub const SCRIPT_MONITOR: &str = include_str!("scripts/monitor.ps1");

pub fn run_json<T: DeserializeOwned>(script: &str, tag: &str) -> Result<T, String> {
    let out = run_ps(script, tag)?;
    // take the last JSON object line (ignore stray output)
    let json = out
        .lines()
        .rev()
        .find(|l| l.trim_start().starts_with('{'))
        .unwrap_or(&out);
    serde_json::from_str::<T>(json).map_err(|e| format!("{tag}: {e}"))
}

/// Largest refresh rate offered by the primary display at its current resolution.
pub fn display_modes() -> (f64, f64, f64) {
    use windows_sys::Win32::Graphics::Gdi::*;
    unsafe {
        let mut dm: DEVMODEW = std::mem::zeroed();
        dm.dmSize = std::mem::size_of::<DEVMODEW>() as u16;
        if EnumDisplaySettingsW(std::ptr::null(), ENUM_CURRENT_SETTINGS, &mut dm) == 0 {
            return (0.0, 0.0, 0.0);
        }
        let (w, h) = (dm.dmPelsWidth, dm.dmPelsHeight);
        let mut best = dm.dmDisplayFrequency;
        let mut i = 0;
        loop {
            let mut m: DEVMODEW = std::mem::zeroed();
            m.dmSize = std::mem::size_of::<DEVMODEW>() as u16;
            if EnumDisplaySettingsW(std::ptr::null(), i, &mut m) == 0 {
                break;
            }
            if m.dmPelsWidth == w && m.dmPelsHeight == h && m.dmDisplayFrequency > best {
                best = m.dmDisplayFrequency;
            }
            i += 1;
            if i > 4000 {
                break;
            }
        }
        (best as f64, w as f64, h as f64)
    }
}
