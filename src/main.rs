#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]
//! Laptop Inspector v2.0 — pre-purchase laptop tester (hardware, battery, SSD health,
//! benchmarks, thermal stress, deep AI inspector, Dark/Light mode, hands-on tests,
//! embedded offline smartmontools, report and bulk software installer).

mod ai;
mod app;
mod bench;
mod gpu;
mod icons;
mod installer;
mod inv;
mod manual;
mod pages;
mod report;
mod score;
mod sensors;
mod stress;
mod util;
mod widgets;

use std::collections::HashSet;

/// Messages sent from worker threads to the UI thread.
pub enum Msg {
    Core(Result<inv::Core, String>),
    Storage(Result<inv::Storage, String>),
    Battery(Result<inv::Battery, String>),
    Devices(Result<inv::Devices, String>),
    Security(Result<inv::Security, String>),
    Smart(Vec<(String, inv::Smart)>),
    SmartInstalled(Result<(), String>),
    Sensor(sensors::Sensor),
    Progress(f32, String),
    CpuDone(Option<bench::CpuResult>),
    MemDone(Option<bench::MemResult>),
    DiskDone(Result<bench::DiskResult, String>),
    GpuDone(Vec<gpu::GpuResult>),
    StressTick(stress::StressSample),
    StressDone(stress::StressResult),
    Installed { winget: bool, set: HashSet<String> },
    InstallLog(String),
    InstallStatus(String, installer::InstStatus),
    InstallDone,
    AiReply(ai::AiMessage),
    AdminResult(bool),
}

fn app_icon() -> eframe::egui::IconData {
    let n = 32usize;
    let mut rgba = vec![0u8; n * n * 4];
    for y in 0..n {
        for x in 0..n {
            let fx = x as f32 + 0.5;
            let fy = y as f32 + 0.5;
            let dx = (fx - 16.0).abs() - 9.0;
            let dy = (fy - 16.0).abs() - 9.0;
            let sdf = (dx.max(0.0).powi(2) + dy.max(0.0).powi(2)).sqrt() + dx.max(dy).min(0.0) - 7.0;
            if sdf <= 0.0 {
                let t = fy / n as f32;
                let mut r = (14.0 + t * 8.0) as u8;
                let mut g = (30.0 + t * 14.0) as u8;
                let mut b = (52.0 + t * 20.0) as u8;
                if sdf > -1.6 {
                    r = 56;
                    g = 189;
                    b = 248;
                }
                let d_ring = ((fx - 13.5).powi(2) + (fy - 13.5).powi(2)).sqrt();
                let on_ring = (d_ring - 5.2).abs() <= 1.45;
                let proj = ((fx - 17.5) * 0.707 + (fy - 17.5) * 0.707).clamp(0.0, 6.2);
                let hx = 17.5 + proj * 0.707;
                let hy = 17.5 + proj * 0.707;
                let on_handle = ((fx - hx).powi(2) + (fy - hy).powi(2)).sqrt() <= 1.6;
                if on_ring || on_handle {
                    r = 56;
                    g = 189;
                    b = 248;
                }
                if d_ring <= 1.75 {
                    r = 52;
                    g = 211;
                    b = 153;
                }
                let i = (y * n + x) * 4;
                rgba[i] = r;
                rgba[i + 1] = g;
                rgba[i + 2] = b;
                rgba[i + 3] = 255;
            }
        }
    }
    eframe::egui::IconData { rgba, width: n as u32, height: n as u32 }
}

fn make_options(renderer: eframe::Renderer) -> eframe::NativeOptions {
    eframe::NativeOptions {
        viewport: eframe::egui::ViewportBuilder::default()
            .with_title("Laptop Inspector")
            .with_inner_size([1180.0, 740.0])
            .with_min_inner_size([920.0, 580.0])
            .with_icon(app_icon()),
        centered: true,
        vsync: true,
        renderer,
        ..Default::default()
    }
}

fn main() -> eframe::Result<()> {
    let force_wgpu = std::env::args().any(|a| a.eq_ignore_ascii_case("--wgpu"));
    if force_wgpu {
        return eframe::run_native(
            "Laptop Inspector",
            make_options(eframe::Renderer::Wgpu),
            Box::new(|cc| {
                widgets::setup(&cc.egui_ctx);
                Ok(Box::new(app::App::new(cc.egui_ctx.clone())))
            }),
        );
    }
    // Try OpenGL (glow) first; if a brand-new laptop has no GPU driver (Basic Display Adapter),
    // automatically fall back to DirectX 12 / WARP via wgpu so the GUI still opens cleanly.
    match eframe::run_native(
        "Laptop Inspector",
        make_options(eframe::Renderer::Glow),
        Box::new(|cc| {
            widgets::setup(&cc.egui_ctx);
            Ok(Box::new(app::App::new(cc.egui_ctx.clone())))
        }),
    ) {
        Ok(()) => Ok(()),
        Err(_) => eframe::run_native(
            "Laptop Inspector",
            make_options(eframe::Renderer::Wgpu),
            Box::new(|cc| {
                widgets::setup(&cc.egui_ctx);
                Ok(Box::new(app::App::new(cc.egui_ctx.clone())))
            }),
        ),
    }
}
