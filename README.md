# Laptop Inspector v2.0

A fast, portable, zero-dependency Rust Windows diagnostic tool built for technicians and buyers to **fully inspect a laptop before purchasing** — works on brand-new clean Windows 10/11 PCs (**64-bit & 32-bit**), even offline or without GPU drivers installed.

![Laptop Inspector Overview (Dark Mode)](docs/overview-dark.png)

## Downloads (Releases)

| Asset | When to use |
| --- | --- |
| **`LaptopInspector-x64.exe`** | Best for 64-bit Windows 10/11 (native speed, direct 64-bit System32 & Registry access) |
| **`LaptopInspector-x86.exe`** | Universal 32-bit build for 32-bit Windows (also runs on 64-bit Windows via WoW64 & `Sysnative`) |
| **`LaptopInspector-USB.zip`** | Complete portable USB kit: both `x64` + `x86` executables, auto-detect `START-LaptopInspector.bat` launcher (also clears USB SmartScreen block flags), plus offline `VC_redist` (x86/x64) & `smartmontools 7.5` prerequisite installer |

> **Why zero-install works on clean laptops:** Both `.exe` files link exclusively against standard Windows system DLLs (no VC++ runtime or .NET required to launch), embed a proper DPI-aware Windows 7–11 manifest + multi-resolution icon, pack the official **smartmontools 7.5** installer inside the binary for offline SMART reading, and automatically fall back from **OpenGL (`glow`) → DirectX 12 / WARP (`wgpu`)** when a brand-new laptop has only `Microsoft Basic Display Adapter`.
>
> *Note for budget laptops:* Windows 11 **S Mode** blocks all non-Microsoft-Store `.exe` files. Switch out of S Mode in *Settings → System → Activation* first.

## Features

- **Overview & Buy Verdict** — 0–100 Health gauge, `RECOMMENDED / GOOD / CAUTION / AVOID` badge, suitability scores for **Gaming**, **Study / Office**, **Programming / Video / 3D**, and **Portability & Battery**, live test-completion checklist, findings list, and real-time CPU/RAM/Temp/GPU sparklines.
- **Deep AI Inspector (`AI Inspector` tab)** —
  - **Built-in 100% Offline Forensic Engine** — Cross-checks BIOS date vs. display manufacture year vs. SSD power-on hours vs. battery cycles vs. installed apps to catch *"sold as new, actually used"* or swapped parts; identifies single-channel RAM, HDD-only boot, SLC-cache collapse, thermal throttling, old drivers, and disabled virtualization; generates upgrade advice, seller negotiation talking points, realistic game/workload estimates, and instant offline Q&A.
  - **Optional Live LLM Analyst** — Connect **Google Gemini API** (free key at [aistudio.google.com](https://aistudio.google.com)), any **OpenAI-compatible endpoint** (OpenAI, Groq, OpenRouter, DeepSeek, LM Studio), or local **Ollama** (`http://localhost:11434/api/chat`). Uses Windows native Schannel HTTPS (zero extra TLS bloat). API keys stay **in memory only** — never written to the client's laptop.
- **System & Security Forensics** — Model, serial number, motherboard, BIOS date/version, UEFI/Legacy, CPU cores/threads/cache/virtualisation, per-stick RAM modules & slots, real GPU VRAM (registry read, not capped at 4 GB), display panel size/date/resolution/max Hz, Windows edition & `DisplayVersion`, activation & OEM BIOS key, **Windows Autopilot corporate lock detection**, domain/Azure AD/MDM enrolment, **BitLocker encryption status**, TPM & Secure Boot, previous-owner traces (user profiles & installed apps), Wi-Fi/Ethernet/Bluetooth/webcam/audio/biometric/USB4, and driver error codes.
- **Storage & Embedded Offline SMART** — NVMe/SATA SSD/HDD classification, health, wear %, power-on hours, temperature, read/write/uncorrected errors, volume space, and **bundled offline `smartmontools 7.5`** (`TB written`, `spare blocks`, `unsafe shutdowns`, `reallocated/pending sectors`, `media errors`).
- **Battery Lifecycle** — Design vs. full charge capacity (Wh), health %, charge cycles, chemistry, manufacture date, **capacity history degradation chart** (from `powercfg /batteryreport /xml`), live AC/discharge watts, voltage, and runtime estimates.
- **Benchmarks (Calibrated)** — Built-in CPU single/multi-core (integer, AVX2/FMA float, sorting; calibrated so **1000 pts ≈ AMD Ryzen 5 3600**), RAM read/write/copy bandwidth & random latency, unbuffered sequential + 4K random disk IOPS + **SLC-cache collapse write curve**, and DirectX 12 (`wgpu`) GPU compute TFLOPS + memory bandwidth.
- **Stress & Cooling** — Sustained all-core CPU (+ optional GPU) load plotting CPU clock, CPU temp, GPU temp, GPU fan %, GPU power, and CPU load. Automatically reads live NVIDIA telemetry via `nvidia-smi` when available, detects throttling/overheating, and links directly to **HWiNFO**, **LibreHardwareMonitor**, and **FanControl**.
- **Hands-on Tests** — 14-item checklist feeding into the verdict, **QWERTY / AZERTY** keyboard tester, touchpad gesture/click tester, 11-step full-screen dead-pixel & backlight bleed test, real **stereo Left / Right / Sweep** speaker WAV test, and Windows tool shortcuts.
- **Bulk Software Installer (`Software` tab)** — Powered by `winget` with exact installed-app detection (`winget export`), 6 client presets (*Essential*, *Student / Office*, *Gamer*, *Developer*, *Creator*, *Tech Bench*), one-click update-all, exportable `winget-selection.json`, and spotlight access to the top open-source GitHub bulk tools:
  - **[UniGetUI](https://github.com/Devolutions/UniGetUI)** (formerly WingetUI)
  - **[Chris Titus Tech WinUtil](https://github.com/ChrisTitusTech/winutil)** (confirmation dialog before opening a visible terminal)
  - **[Scoop](https://github.com/ScoopInstaller/Scoop)**, **[Chocolatey](https://github.com/chocolatey/choco)**, **Snappy Driver Installer Origin**, **[LibreHardwareMonitor](https://github.com/LibreHardwareMonitor/LibreHardwareMonitor)**, and **[FanControl](https://github.com/Rem0o/FanControl.Releases)**
- **Dark / Light Mode** — Instant theme switch in the sidebar footer, also carried over to the saved **HTML client report** (with a built-in Dark/Light toggle and print-to-PDF layout) plus one-click plain-text summary for WhatsApp / email.

![Laptop Inspector Light Mode](docs/ai-light.png)

## Building from Source

Requires Rust (`x86_64-pc-windows-gnu` and/or `i686-pc-windows-gnu`) and MinGW-w64 `binutils` (`as.exe`, `dlltool.exe`, `windres.exe`) on `PATH`:

```powershell
# 64-bit native executable
cargo build --release --target x86_64-pc-windows-gnu

# 32-bit universal executable
cargo build --release --target i686-pc-windows-gnu
```

`build.rs` automatically compiles and embeds `assets/app.ico`, `assets/app.manifest`, and version info using `windres.exe`.

## Third-Party Assets

- `assets/smartmontools-setup.exe` is the official signed [smartmontools 7.5](https://github.com/smartmontools/smartmontools/releases/tag/RELEASE_7_5) Windows installer (GPLv2), bundled unmodified so deep SMART checks work offline.

## License

MIT — see [LICENSE](LICENSE).
