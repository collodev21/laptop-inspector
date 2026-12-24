use std::path::PathBuf;
use std::process::Command;

fn find_windres() -> Option<PathBuf> {
    if let Ok(out) = Command::new("where.exe").arg("windres.exe").output() {
        if out.status.success() {
            if let Some(line) = String::from_utf8_lossy(&out.stdout).lines().next() {
                let p = PathBuf::from(line.trim());
                if p.exists() {
                    return Some(p);
                }
            }
        }
    }
    let candidates = [
        r"..\winlibs\mingw64\bin\windres.exe",
        r"..\winlibs-i686\mingw32\bin\windres.exe",
    ];
    for c in candidates {
        let p = PathBuf::from(c);
        if p.exists() {
            return Some(p);
        }
    }
    None
}

fn main() {
    println!("cargo:rerun-if-changed=assets/app.ico");
    println!("cargo:rerun-if-changed=assets/app.rc");
    println!("cargo:rerun-if-changed=assets/app.manifest");
    println!("cargo:rerun-if-changed=assets/smartmontools-setup.exe");

    let target_os = std::env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    if target_os != "windows" {
        return;
    }

    let arch = std::env::var("CARGO_CFG_TARGET_ARCH").unwrap_or_default();
    let target_flag = match arch.as_str() {
        "x86" => "pe-i386",
        _ => "pe-x86-64",
    };

    let Some(windres) = find_windres() else {
        println!("cargo:warning=windres.exe not found; skipping Windows icon/manifest embedding");
        return;
    };

    let out_dir = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    let obj = out_dir.join("app_res.o");
    let status = Command::new(&windres)
        .args(["-F", target_flag, "-i", "assets/app.rc", "-o"])
        .arg(&obj)
        .status();

    match status {
        Ok(s) if s.success() => {
            println!("cargo:rustc-link-arg-bins={}", obj.display());
        }
        Ok(s) => panic!("windres failed with status {s}"),
        Err(e) => panic!("failed to run windres ({}): {e}", windres.display()),
    }
}
