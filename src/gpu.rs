//! GPU compute benchmark (wgpu / DirectX 12). Measures FP32 throughput and memory bandwidth of
//! every real adapter (iGPU + dGPU), and offers a looping load for the thermal stress test.
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Instant;

#[derive(Clone, Default, Debug)]
pub struct GpuResult {
    pub name: String,
    pub kind: String,
    pub backend: String,
    pub tflops: f64,
    pub bw_gbs: f64,
    pub error: Option<String>,
}

const GROUPS: u32 = 4096;
const WG: u32 = 256;

fn shader_src(iters: u32) -> String {
    format!(
        r#"
@group(0) @binding(0) var<storage, read_write> out: array<vec4<f32>>;
@compute @workgroup_size({WG})
fn main(@builtin(global_invocation_id) gid: vec3<u32>) {{
    let s = f32(gid.x) * 1e-6;
    var a = vec4<f32>(s + 1.0, s + 2.0, s + 3.0, s + 4.0);
    var b = a * 0.5;
    var c = a * 0.25;
    var d = a * 0.125;
    let m = vec4<f32>(0.99999, 1.00001, 0.99998, 1.00002);
    let k = vec4<f32>(1e-5, -1e-5, 2e-5, -2e-5);
    for (var i = 0u; i < {iters}u; i = i + 1u) {{
        a = fma(a, m, k); b = fma(b, m, k); c = fma(c, m, k); d = fma(d, m, k);
        a = fma(a, k, b); b = fma(b, k, c); c = fma(c, k, d); d = fma(d, k, a);
    }}
    out[gid.x] = a + b + c + d;
}}
"#
    )
}

pub fn adapters() -> Vec<wgpu::Adapter> {
    let instance = wgpu::Instance::new(wgpu::InstanceDescriptor { backends: wgpu::Backends::DX12, ..Default::default() });
    instance
        .enumerate_adapters(wgpu::Backends::DX12)
        .into_iter()
        .filter(|a| {
            let t = a.get_info().device_type;
            t == wgpu::DeviceType::DiscreteGpu || t == wgpu::DeviceType::IntegratedGpu || t == wgpu::DeviceType::VirtualGpu
        })
        .collect()
}

struct Rig {
    device: wgpu::Device,
    queue: wgpu::Queue,
    pipeline: wgpu::ComputePipeline,
    bind: wgpu::BindGroup,
}

fn make_rig(adapter: &wgpu::Adapter) -> Result<Rig, String> {
    let (device, queue) = pollster::block_on(adapter.request_device(
        &wgpu::DeviceDescriptor {
            label: None,
            required_features: wgpu::Features::empty(),
            required_limits: wgpu::Limits::default(),
            memory_hints: wgpu::MemoryHints::Performance,
        },
        None,
    ))
    .map_err(|e| e.to_string())?;
    device.on_uncaptured_error(Box::new(|e| eprintln!("wgpu error: {e}")));
    let module = device.create_shader_module(wgpu::ShaderModuleDescriptor {
        label: None,
        source: wgpu::ShaderSource::Wgsl(shader_src(160).into()),
    });
    let pipeline = device.create_compute_pipeline(&wgpu::ComputePipelineDescriptor {
        label: None,
        layout: None,
        module: &module,
        entry_point: "main",
        compilation_options: Default::default(),
        cache: None,
    });
    let buf = device.create_buffer(&wgpu::BufferDescriptor {
        label: None,
        size: (GROUPS as u64) * (WG as u64) * 16,
        usage: wgpu::BufferUsages::STORAGE | wgpu::BufferUsages::COPY_SRC,
        mapped_at_creation: false,
    });
    let bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
        label: None,
        layout: &pipeline.get_bind_group_layout(0),
        entries: &[wgpu::BindGroupEntry { binding: 0, resource: buf.as_entire_binding() }],
    });
    Ok(Rig { device, queue, pipeline, bind })
}

fn run_batch(rig: &Rig, reps: u32) -> f64 {
    let mut enc = rig.device.create_command_encoder(&Default::default());
    {
        let mut pass = enc.begin_compute_pass(&wgpu::ComputePassDescriptor { label: None, timestamp_writes: None });
        pass.set_pipeline(&rig.pipeline);
        pass.set_bind_group(0, &rig.bind, &[]);
        for _ in 0..reps {
            pass.dispatch_workgroups(GROUPS, 1, 1);
        }
    }
    let t = Instant::now();
    rig.queue.submit(Some(enc.finish()));
    rig.device.poll(wgpu::Maintain::Wait);
    t.elapsed().as_secs_f64()
}

// flops per dispatch: threads * iters * 8 fma * 4 lanes * 2 flop
fn flops_per_dispatch() -> f64 {
    (GROUPS as f64) * (WG as f64) * 160.0 * 8.0 * 4.0 * 2.0
}

fn bench_adapter(adapter: &wgpu::Adapter, cancel: &AtomicBool) -> Result<(f64, f64), String> {
    let rig = make_rig(adapter)?;
    // warm-up and calibrate
    let _ = run_batch(&rig, 1);
    let t1 = run_batch(&rig, 1).max(1e-5);
    let reps = ((0.12 / t1) as u32).clamp(1, 400);
    let mut total_t = 0.0;
    let mut total_r = 0u64;
    let start = Instant::now();
    while start.elapsed().as_secs_f64() < 2.5 && !cancel.load(Ordering::Relaxed) {
        total_t += run_batch(&rig, reps);
        total_r += reps as u64;
    }
    let tflops = if total_t > 0.0 { flops_per_dispatch() * total_r as f64 / total_t / 1e12 } else { 0.0 };

    // memory bandwidth (buffer copy)
    let size: u64 = 128 << 20;
    let mk = |usage| {
        rig.device.create_buffer(&wgpu::BufferDescriptor { label: None, size, usage, mapped_at_creation: false })
    };
    let a = mk(wgpu::BufferUsages::COPY_SRC | wgpu::BufferUsages::COPY_DST);
    let b = mk(wgpu::BufferUsages::COPY_SRC | wgpu::BufferUsages::COPY_DST);
    let copy = |n: u32| -> f64 {
        let mut enc = rig.device.create_command_encoder(&Default::default());
        for _ in 0..n {
            enc.copy_buffer_to_buffer(&a, 0, &b, 0, size);
        }
        let t = Instant::now();
        rig.queue.submit(Some(enc.finish()));
        rig.device.poll(wgpu::Maintain::Wait);
        t.elapsed().as_secs_f64()
    };
    let _ = copy(2);
    let mut best = 0.0f64;
    for _ in 0..4 {
        if cancel.load(Ordering::Relaxed) {
            break;
        }
        let n = 8;
        let t = copy(n);
        best = best.max(2.0 * size as f64 * n as f64 / t / 1e9);
    }
    Ok((tflops, best))
}

pub fn bench_all(cancel: &AtomicBool, progress: &dyn Fn(f32, &str)) -> Vec<GpuResult> {
    let list = adapters();
    let mut out = vec![];
    let n = list.len().max(1) as f32;
    for (i, a) in list.iter().enumerate() {
        let info = a.get_info();
        progress(i as f32 / n, &format!("GPU compute · {}", info.name));
        let mut r = GpuResult {
            name: info.name.clone(),
            kind: match info.device_type {
                wgpu::DeviceType::DiscreteGpu => "Discrete".into(),
                wgpu::DeviceType::IntegratedGpu => "Integrated".into(),
                _ => "Virtual".into(),
            },
            backend: format!("{:?}", info.backend),
            ..Default::default()
        };
        match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| bench_adapter(a, cancel))) {
            Ok(Ok((t, bw))) => {
                r.tflops = t;
                r.bw_gbs = bw;
            }
            Ok(Err(e)) => r.error = Some(e),
            Err(_) => r.error = Some("GPU driver error during test".into()),
        }
        out.push(r);
    }
    progress(1.0, "GPU done");
    out
}

/// Keeps the best GPU busy until `stop` is set (thermal stress test).
pub fn stress(stop: &AtomicBool) {
    let list = adapters();
    let pick = list
        .iter()
        .find(|a| a.get_info().device_type == wgpu::DeviceType::DiscreteGpu)
        .or_else(|| list.iter().find(|a| a.get_info().device_type == wgpu::DeviceType::IntegratedGpu));
    let Some(adapter) = pick else { return };
    let _ = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
        if let Ok(rig) = make_rig(adapter) {
            let _ = run_batch(&rig, 1);
            let t1 = run_batch(&rig, 1).max(1e-5);
            let reps = ((0.08 / t1) as u32).clamp(1, 300);
            while !stop.load(Ordering::Relaxed) {
                run_batch(&rig, reps);
            }
        }
    }));
}
