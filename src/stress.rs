//! Thermal / sustained-performance stress test: loads every core (and optionally the GPU) while
//! sampling clock speed, CPU temp, GPU temp/fan/power and CPU load once per second.
use crate::sensors::{self, CpuMeter};
use crate::Msg;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::Sender;
use std::sync::Arc;
use std::time::{Duration, Instant};

#[derive(Clone, Debug, Default)]
pub struct StressSample {
    pub t: f64,
    pub cpu: f64,
    pub mhz: Option<f64>,
    pub temp: Option<f64>,
    pub gpu_temp: Option<f64>,
    pub gpu_fan: Option<f64>,
    pub gpu_power: Option<f64>,
    pub gpu_load: Option<f64>,
}

#[derive(Clone, Debug, Default)]
pub struct StressResult {
    pub secs: f64,
    pub gpu_load: bool,
    pub samples: Vec<StressSample>,
    pub max_temp: Option<f64>,
    pub max_gpu_temp: Option<f64>,
    pub max_gpu_fan: Option<f64>,
    pub max_gpu_power: Option<f64>,
    pub start_temp: Option<f64>,
    pub end_temp: Option<f64>,
    pub start_mhz: Option<f64>,
    pub end_mhz: Option<f64>,
    pub min_mhz: Option<f64>,
    pub retention: Option<f64>,
    pub throttled: bool,
    pub cancelled: bool,
}

fn avg(v: impl Iterator<Item = f64>) -> Option<f64> {
    let (s, n) = v.fold((0.0, 0), |(s, n), x| (s + x, n + 1));
    if n > 0 {
        Some(s / n as f64)
    } else {
        None
    }
}

fn max_opt(v: impl Iterator<Item = f64>) -> Option<f64> {
    v.fold(None, |m: Option<f64>, x| Some(m.map_or(x, |y| y.max(x))))
}

pub fn run(secs: u64, with_gpu: bool, cancel: Arc<AtomicBool>, tx: Sender<Msg>, ctx: eframe::egui::Context) {
    let stop = Arc::new(AtomicBool::new(false));
    let threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4);
    let mut handles = vec![];
    for _ in 0..threads {
        let s = stop.clone();
        handles.push(std::thread::spawn(move || crate::bench::stress_worker(&s)));
    }
    if with_gpu {
        let s = stop.clone();
        handles.push(std::thread::spawn(move || crate::gpu::stress(&s)));
    }
    let mut meter = CpuMeter::default();
    meter.sample();
    let start = Instant::now();
    let mut samples: Vec<StressSample> = vec![];
    let mut cancelled = false;
    while start.elapsed() < Duration::from_secs(secs) {
        std::thread::sleep(Duration::from_millis(1000));
        if cancel.load(Ordering::Relaxed) {
            cancelled = true;
            break;
        }
        let s = sensors::latest();
        let sample = StressSample {
            t: start.elapsed().as_secs_f64(),
            cpu: meter.sample(),
            mhz: s.mhz.filter(|m| *m > 0.0).or_else(sensors::cpu_mhz_nt),
            temp: s.temp,
            gpu_temp: s.gpu_temp,
            gpu_fan: s.gpu_fan_pct,
            gpu_power: s.gpu_power_w,
            gpu_load: s.gpu_load,
        };
        samples.push(sample.clone());
        let _ = tx.send(Msg::StressTick(sample));
        ctx.request_repaint();
    }
    stop.store(true, Ordering::Relaxed);
    for h in handles {
        let _ = h.join();
    }

    let n = samples.len();
    let mut r = StressResult { secs: start.elapsed().as_secs_f64(), gpu_load: with_gpu, cancelled, ..Default::default() };
    if n >= 8 {
        let head = samples.iter().filter(|s| s.t >= 3.0 && s.t <= 13.0);
        r.start_mhz = avg(head.filter_map(|s| s.mhz));
        let tail_from = (n as f64 * 0.8) as usize;
        r.end_mhz = avg(samples[tail_from..].iter().filter_map(|s| s.mhz));
        r.min_mhz = samples.iter().filter(|s| s.t > 3.0).filter_map(|s| s.mhz).fold(None, |m: Option<f64>, x| Some(m.map_or(x, |y| y.min(x))));
        r.start_temp = avg(samples.iter().take(3).filter_map(|s| s.temp));
        r.end_temp = avg(samples[tail_from..].iter().filter_map(|s| s.temp));
        r.max_temp = max_opt(samples.iter().filter_map(|s| s.temp));
        r.max_gpu_temp = max_opt(samples.iter().filter_map(|s| s.gpu_temp));
        r.max_gpu_fan = max_opt(samples.iter().filter_map(|s| s.gpu_fan));
        r.max_gpu_power = max_opt(samples.iter().filter_map(|s| s.gpu_power));
        if let (Some(a), Some(b)) = (r.start_mhz, r.end_mhz) {
            if a > 0.0 {
                r.retention = Some(b / a * 100.0);
            }
        }
        r.throttled = r.retention.map_or(false, |x| x < 80.0)
            || r.max_temp.map_or(false, |t| t >= 97.0)
            || r.max_gpu_temp.map_or(false, |t| t >= 90.0);
    }
    r.samples = samples;
    let _ = tx.send(Msg::StressDone(r));
    ctx.request_repaint();
}
