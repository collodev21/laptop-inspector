//! CPU / memory / disk benchmarks. All of them are time-boxed, cancellable and report progress.
use std::alloc::{alloc, dealloc, Layout};
use std::fs::OpenOptions;
use std::hint::black_box;
use std::os::windows::fs::{FileExt, OpenOptionsExt};
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

pub type Progress<'a> = &'a dyn Fn(f32, &str);

// ============================================================ result types
#[derive(Clone, Default, Debug)]
pub struct CpuResult {
    pub threads: usize,
    pub single_int: f64,   // M rounds / s
    pub single_float: f64, // GFLOPS
    pub single_sort: f64,  // M keys / s
    pub multi_int: f64,
    pub multi_float: f64,
    pub multi_sort: f64,
    pub single_pts: f64,
    pub multi_pts: f64,
}

#[derive(Clone, Default, Debug)]
pub struct MemResult {
    pub read_gbs: f64,
    pub write_gbs: f64,
    pub copy_gbs: f64,
    pub latency_ns: f64,
    pub tested_mb: f64,
}

#[derive(Clone, Default, Debug)]
pub struct DiskResult {
    pub drive: String,
    pub size_mb: f64,
    pub seq_write: f64,
    pub seq_read: f64,
    pub rnd_read_iops: f64,
    pub rnd_read_lat_us: f64,
    pub rnd_write_iops: f64,
    pub write_curve: Vec<f64>,
    /// (fast MB/s, sustained MB/s) when the write speed collapsed after the cache filled
    pub cache_drop: Option<(f64, f64)>,
}

// ============================================================ reference calibration
// 1000 points == AMD Ryzen 5 3600 (6C/12T, ≈ Core i5-10400) measured on this benchmark.
pub const REF_INT: f64 = 1810.0;
pub const REF_FLOAT: f64 = 52.55;
pub const REF_SORT: f64 = 56.98;
pub const REF_INT_MT: f64 = 14049.5;
pub const REF_FLOAT_MT: f64 = 371.20;
pub const REF_SORT_MT: f64 = 471.88;

fn rng_next(s: &mut u64) -> u64 {
    let mut x = *s;
    x ^= x << 13;
    x ^= x >> 7;
    x ^= x << 17;
    *s = x;
    x
}

// ============================================================ CPU kernels
#[inline(always)]
fn int_kernel(iters: u64, seed: u64) -> u64 {
    let (mut a, mut b, mut c, mut d) = (seed | 1, seed.wrapping_mul(0x9E37_79B9_7F4A_7C15) | 1, seed ^ 0xDEAD_BEEF, !seed);
    for _ in 0..iters {
        a = (a ^ (a >> 29)).wrapping_mul(0xBF58_476D_1CE4_E5B9).rotate_left(23) ^ d;
        b = (b ^ (b >> 31)).wrapping_mul(0x94D0_49BB_1331_11EB).rotate_left(11) ^ a;
        c = (c ^ (c >> 27)).wrapping_mul(0xD6E8_FEB8_6659_FD93).rotate_left(41) ^ b;
        d = (d ^ (d >> 33)).wrapping_mul(0xFF51_AFD7_ED55_8CCD).rotate_left(5) ^ c;
    }
    a ^ b ^ c ^ d
}

#[cfg(target_arch = "x86_64")]
#[inline(always)]
fn float_body_fma(iters: u64, x: &mut [f64; 32]) {
    for _ in 0..iters {
        for v in x.iter_mut() {
            *v = v.mul_add(0.999_999_9, 1.0e-7);
        }
    }
}

#[inline(always)]
fn float_body_plain(iters: u64, x: &mut [f64; 32]) {
    for _ in 0..iters {
        for v in x.iter_mut() {
            *v = *v * 0.999_999_9 + 1.0e-7;
        }
    }
}

#[cfg(target_arch = "x86_64")]
#[target_feature(enable = "avx2,fma")]
unsafe fn float_avx2(iters: u64, x: &mut [f64; 32]) {
    float_body_fma(iters, x)
}

pub fn has_avx2() -> bool {
    #[cfg(target_arch = "x86_64")]
    {
        is_x86_feature_detected!("avx2") && is_x86_feature_detected!("fma")
    }
    #[cfg(not(target_arch = "x86_64"))]
    {
        false
    }
}

/// Runs the float kernel. Returns a checksum.
pub fn float_kernel(iters: u64, x: &mut [f64; 32]) {
    #[cfg(target_arch = "x86_64")]
    {
        if has_avx2() {
            unsafe { float_avx2(iters, x) };
            return;
        }
    }
    float_body_plain(iters, x)
}

fn sort_kernel(data: &[u32], scratch: &mut Vec<u32>) -> u32 {
    scratch.clear();
    scratch.extend_from_slice(data);
    scratch.sort_unstable();
    scratch[scratch.len() / 2]
}

#[derive(Clone, Copy)]
enum Kern {
    Int,
    Float,
    Sort,
}

/// Runs one kernel on the current thread for `dur`; returns work units done and elapsed seconds.
/// Units: Int -> millions of rounds, Float -> GFLOP, Sort -> millions of keys.
fn run_kernel(k: Kern, dur: Duration, seed: u64, cancel: &AtomicBool) -> (f64, f64) {
    let start = Instant::now();
    let mut work = 0.0;
    match k {
        Kern::Int => {
            let chunk = 2_000_000u64;
            let mut acc = 0u64;
            while start.elapsed() < dur && !cancel.load(Ordering::Relaxed) {
                acc ^= int_kernel(chunk, seed ^ acc);
                work += chunk as f64 * 4.0 / 1e6;
            }
            black_box(acc);
        }
        Kern::Float => {
            let mut x = [0.0f64; 32];
            for (i, v) in x.iter_mut().enumerate() {
                *v = 1.0 + i as f64 * 0.01;
            }
            let chunk = 400_000u64;
            while start.elapsed() < dur && !cancel.load(Ordering::Relaxed) {
                float_kernel(chunk, &mut x);
                work += chunk as f64 * 32.0 * 2.0 / 1e9;
            }
            black_box(x);
        }
        Kern::Sort => {
            let n = 1 << 20;
            let mut s = seed | 1;
            let data: Vec<u32> = (0..n).map(|_| rng_next(&mut s) as u32).collect();
            let mut scratch = Vec::with_capacity(n);
            let mut acc = 0u32;
            while start.elapsed() < dur && !cancel.load(Ordering::Relaxed) {
                acc ^= sort_kernel(&data, &mut scratch);
                work += n as f64 / 1e6;
            }
            black_box(acc);
        }
    }
    (work, start.elapsed().as_secs_f64())
}

fn single(k: Kern, secs: f64, cancel: &AtomicBool) -> f64 {
    let (w, t) = run_kernel(k, Duration::from_secs_f64(secs), 0x1234_5678_9ABC_DEF1, cancel);
    if t > 0.0 {
        w / t
    } else {
        0.0
    }
}

fn multi(k: Kern, secs: f64, threads: usize, cancel: &AtomicBool) -> f64 {
    let barrier = std::sync::Barrier::new(threads);
    let total: f64 = std::thread::scope(|s| {
        let hs: Vec<_> = (0..threads)
            .map(|i| {
                let barrier = &barrier;
                s.spawn(move || {
                    barrier.wait();
                    run_kernel(k, Duration::from_secs_f64(secs), 0x9E37_79B9 + i as u64 * 7919, cancel)
                })
            })
            .collect();
        hs.into_iter().map(|h| h.join().map(|(w, t)| if t > 0.0 { w / t } else { 0.0 }).unwrap_or(0.0)).sum()
    });
    total
}

pub fn bench_cpu(cancel: &AtomicBool, progress: Progress) -> CpuResult {
    let threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4);
    let mut r = CpuResult { threads, ..Default::default() };
    let t1 = 1.5;
    let tn = 2.0;
    progress(0.02, "Single-core · integer");
    r.single_int = single(Kern::Int, t1, cancel);
    progress(0.14, "Single-core · floating point");
    r.single_float = single(Kern::Float, t1, cancel);
    progress(0.26, "Single-core · sorting");
    r.single_sort = single(Kern::Sort, t1, cancel);
    progress(0.40, "Multi-core · integer");
    r.multi_int = multi(Kern::Int, tn, threads, cancel);
    progress(0.58, "Multi-core · floating point");
    r.multi_float = multi(Kern::Float, tn, threads, cancel);
    progress(0.78, "Multi-core · sorting");
    r.multi_sort = multi(Kern::Sort, tn, threads, cancel);
    let gm = |a: f64, b: f64, c: f64| (a.max(1e-9) * b.max(1e-9) * c.max(1e-9)).cbrt();
    r.single_pts = gm(r.single_int / REF_INT, r.single_float / REF_FLOAT, r.single_sort / REF_SORT) * 1000.0;
    r.multi_pts = gm(r.multi_int / REF_INT_MT, r.multi_float / REF_FLOAT_MT, r.multi_sort / REF_SORT_MT) * 1000.0;
    progress(1.0, "CPU done");
    r
}

/// Heavy all-core load used by the thermal stress test.
pub fn stress_worker(stop: &AtomicBool) {
    let mut x = [0.0f64; 32];
    for (i, v) in x.iter_mut().enumerate() {
        *v = 1.0 + i as f64 * 0.01;
    }
    let mut acc = 0u64;
    while !stop.load(Ordering::Relaxed) {
        float_kernel(200_000, &mut x);
        acc ^= int_kernel(300_000, acc | 1);
    }
    black_box((x, acc));
}

// ============================================================ memory
pub fn bench_mem(cancel: &AtomicBool, progress: Progress) -> MemResult {
    let threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).min(8);
    let avail = crate::sensors::mem_status().1;
    let total_bytes: usize = ((avail * 0.25) as usize).clamp(128 << 20, 768 << 20) & !0x3F_FFFF;
    let n = total_bytes / 8;
    let per = n / threads;
    progress(0.05, "Allocating test buffers");
    let mut a: Vec<u64> = vec![0x0123_4567_89AB_CDEF; per * threads];
    let mut b: Vec<u64> = vec![1; per * threads];
    let mut r = MemResult { tested_mb: (total_bytes as f64) / 1048576.0, ..Default::default() };
    let passes = 4;
    let mut best_read: f64 = 0.0;
    let mut best_write: f64 = 0.0;
    let mut best_copy: f64 = 0.0;
    for p in 0..passes {
        if cancel.load(Ordering::Relaxed) {
            break;
        }
        progress(0.1 + 0.6 * p as f32 / passes as f32, "Bandwidth: read / write / copy");
        // read
        let t = Instant::now();
        let sum: u64 = std::thread::scope(|s| {
            a.chunks(per)
                .map(|c| s.spawn(move || c.iter().fold(0u64, |acc, &v| acc.wrapping_add(v))))
                .collect::<Vec<_>>()
                .into_iter()
                .map(|h| h.join().unwrap_or(0))
                .fold(0u64, |x, y| x.wrapping_add(y))
        });
        black_box(sum);
        best_read = best_read.max(total_bytes as f64 / t.elapsed().as_secs_f64() / 1e9);
        // write
        let t = Instant::now();
        std::thread::scope(|s| {
            for (i, c) in a.chunks_mut(per).enumerate() {
                s.spawn(move || c.fill(i as u64 + 3));
            }
        });
        best_write = best_write.max(total_bytes as f64 / t.elapsed().as_secs_f64() / 1e9);
        // copy
        let t = Instant::now();
        std::thread::scope(|s| {
            for (src, dst) in a.chunks(per).zip(b.chunks_mut(per)) {
                s.spawn(move || dst.copy_from_slice(src));
            }
        });
        best_copy = best_copy.max(2.0 * total_bytes as f64 / t.elapsed().as_secs_f64() / 1e9);
        black_box(&b);
    }
    r.read_gbs = best_read;
    r.write_gbs = best_write;
    r.copy_gbs = best_copy;
    drop(a);
    drop(b);

    // latency: random pointer chase over 64 MiB
    progress(0.75, "Random access latency");
    let len = (64usize << 20) / 4;
    let mut next: Vec<u32> = (0..len as u32).collect();
    let mut s = 0xC0FFEE_u64;
    for i in (1..len).rev() {
        let j = (rng_next(&mut s) % i as u64) as usize; // Sattolo: single cycle
        next.swap(i, j);
    }
    let hops = 6_000_000u64;
    let t = Instant::now();
    let mut p = 0u32;
    for _ in 0..hops {
        p = next[p as usize];
    }
    black_box(p);
    r.latency_ns = t.elapsed().as_secs_f64() * 1e9 / hops as f64;
    progress(1.0, "Memory done");
    r
}

// ============================================================ disk
const FILE_FLAG_NO_BUFFERING: u32 = 0x2000_0000;
const FILE_FLAG_WRITE_THROUGH: u32 = 0x8000_0000;

struct Aligned {
    ptr: *mut u8,
    len: usize,
    layout: Layout,
}
unsafe impl Send for Aligned {}
impl Aligned {
    fn new(len: usize) -> Self {
        let layout = Layout::from_size_align(len, 4096).unwrap();
        let ptr = unsafe { alloc(layout) };
        assert!(!ptr.is_null());
        let mut s = 0xABCD_1234_5678u64;
        let sl = unsafe { std::slice::from_raw_parts_mut(ptr, len) };
        for ch in sl.chunks_mut(8) {
            let v = rng_next(&mut s).to_le_bytes();
            ch.copy_from_slice(&v[..ch.len()]);
        }
        Aligned { ptr, len, layout }
    }
    fn slice(&self) -> &[u8] {
        unsafe { std::slice::from_raw_parts(self.ptr, self.len) }
    }
    fn slice_mut(&mut self) -> &mut [u8] {
        unsafe { std::slice::from_raw_parts_mut(self.ptr, self.len) }
    }
}
impl Drop for Aligned {
    fn drop(&mut self) {
        unsafe { dealloc(self.ptr, self.layout) }
    }
}

pub fn bench_disk(letter: &str, size_mb: u64, system_drive: &str, free_bytes: f64, cancel: &AtomicBool, progress: Progress) -> Result<DiskResult, String> {
    let need = (size_mb as f64 * 1048576.0) + 1.5e9;
    if free_bytes < need {
        return Err(format!("Not enough free space on {letter}: (need {:.1} GB)", need / 1e9));
    }
    let letter_up = letter.trim_end_matches(':').to_uppercase();
    let dir = if system_drive.to_uppercase().starts_with(&letter_up) {
        std::env::temp_dir()
    } else {
        std::path::PathBuf::from(format!("{letter_up}:\\LaptopInspector_tmp"))
    };
    std::fs::create_dir_all(&dir).map_err(|e| format!("Cannot create temp folder: {e}"))?;
    let path = dir.join(format!("li_disk_{}.bin", std::process::id()));
    let res = disk_inner(&path, size_mb, cancel, progress);
    let _ = std::fs::remove_file(&path);
    if !system_drive.to_uppercase().starts_with(&letter_up) {
        let _ = std::fs::remove_dir(&dir);
    }
    res.map(|mut r| {
        r.drive = format!("{letter_up}:");
        r
    })
}

fn disk_inner(path: &std::path::Path, size_mb: u64, cancel: &AtomicBool, progress: Progress) -> Result<DiskResult, String> {
    const BLOCK: usize = 1 << 20;
    let blocks = size_mb as usize;
    let mut buf = Aligned::new(BLOCK);
    let mut res = DiskResult { size_mb: size_mb as f64, ..Default::default() };

    // ---- sequential write (write-through, unbuffered) ----
    let mut f = OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .custom_flags(FILE_FLAG_NO_BUFFERING | FILE_FLAG_WRITE_THROUGH)
        .open(path)
        .map_err(|e| format!("Cannot open test file: {e}"))?;
    let chunk_blocks = (blocks / 40).clamp(64, 512);
    let t_all = Instant::now();
    let mut t_chunk = Instant::now();
    use std::io::Write;
    for i in 0..blocks {
        if cancel.load(Ordering::Relaxed) {
            return Err("Cancelled".into());
        }
        buf.slice_mut()[..8].copy_from_slice(&(i as u64).to_le_bytes());
        f.write_all(buf.slice()).map_err(|e| format!("Write error: {e}"))?;
        if (i + 1) % chunk_blocks == 0 {
            let mbs = chunk_blocks as f64 / t_chunk.elapsed().as_secs_f64();
            res.write_curve.push(mbs);
            t_chunk = Instant::now();
            progress(0.45 * (i as f32 / blocks as f32), &format!("Sequential write · {:.0} MB/s", mbs));
        }
    }
    let _ = f.sync_all();
    res.seq_write = blocks as f64 / t_all.elapsed().as_secs_f64();
    drop(f);

    // SLC-cache collapse detection
    if res.write_curve.len() >= 10 {
        let n = res.write_curve.len();
        let head: f64 = res.write_curve[..n / 6 + 1].iter().sum::<f64>() / (n / 6 + 1) as f64;
        let tail_n = n * 2 / 5;
        let tail: f64 = res.write_curve[n - tail_n..].iter().sum::<f64>() / tail_n as f64;
        if tail < head * 0.6 && head > 200.0 {
            res.cache_drop = Some((head, tail));
        }
    }

    // ---- sequential read (unbuffered) ----
    let f = OpenOptions::new()
        .read(true)
        .custom_flags(FILE_FLAG_NO_BUFFERING)
        .open(path)
        .map_err(|e| format!("Cannot reopen test file: {e}"))?;
    let t = Instant::now();
    let mut off = 0u64;
    let mut last = Instant::now();
    for i in 0..blocks {
        if cancel.load(Ordering::Relaxed) {
            return Err("Cancelled".into());
        }
        let n = f.seek_read(buf.slice_mut(), off).map_err(|e| format!("Read error: {e}"))?;
        if n == 0 {
            break;
        }
        off += n as u64;
        if last.elapsed() > Duration::from_millis(300) {
            last = Instant::now();
            progress(0.45 + 0.25 * (i as f32 / blocks as f32), "Sequential read");
        }
    }
    res.seq_read = (off as f64 / 1048576.0) / t.elapsed().as_secs_f64();

    // ---- random 4K read, queue depth 1 ----
    let region = (blocks as u64 * BLOCK as u64 / 4096).max(1024);
    let mut small = Aligned::new(4096);
    let mut s = 0x5151_7777_u64;
    let t = Instant::now();
    let mut ops = 0u64;
    let mut lat = Duration::ZERO;
    while t.elapsed() < Duration::from_secs(3) {
        if cancel.load(Ordering::Relaxed) {
            return Err("Cancelled".into());
        }
        let o = (rng_next(&mut s) % region) * 4096;
        let t0 = Instant::now();
        f.seek_read(small.slice_mut(), o).map_err(|e| format!("Random read error: {e}"))?;
        lat += t0.elapsed();
        ops += 1;
        if ops % 256 == 0 {
            progress(0.70 + 0.12 * (t.elapsed().as_secs_f32() / 3.0), "Random 4K read");
        }
    }
    res.rnd_read_iops = ops as f64 / t.elapsed().as_secs_f64();
    res.rnd_read_lat_us = lat.as_secs_f64() * 1e6 / ops.max(1) as f64;
    drop(f);

    // ---- random 4K write, queue depth 1 (write-through) ----
    let f = OpenOptions::new()
        .write(true)
        .custom_flags(FILE_FLAG_NO_BUFFERING | FILE_FLAG_WRITE_THROUGH)
        .open(path)
        .map_err(|e| format!("Cannot reopen for random write: {e}"))?;
    let t = Instant::now();
    let mut ops = 0u64;
    while t.elapsed() < Duration::from_secs(3) {
        if cancel.load(Ordering::Relaxed) {
            return Err("Cancelled".into());
        }
        let o = (rng_next(&mut s) % region) * 4096;
        f.seek_write(small.slice(), o).map_err(|e| format!("Random write error: {e}"))?;
        ops += 1;
        if ops % 256 == 0 {
            progress(0.82 + 0.16 * (t.elapsed().as_secs_f32() / 3.0), "Random 4K write");
        }
    }
    res.rnd_write_iops = ops as f64 / t.elapsed().as_secs_f64();
    progress(1.0, "Disk done");
    Ok(res)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore]
    fn calibrate_cpu() {
        let cancel = AtomicBool::new(false);
        let r = bench_cpu(&cancel, &|_, _| {});
        println!(
            "CALIB: single_int={:.4} single_float={:.4} single_sort={:.4} multi_int={:.4} multi_float={:.4} multi_sort={:.4} threads={}",
            r.single_int, r.single_float, r.single_sort, r.multi_int, r.multi_float, r.multi_sort, r.threads
        );
    }
}
