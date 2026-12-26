// Compile the app icon with the Windows SDK and embed it alongside the manifest.
// No Rust dependencies or runtime resource files.
use std::{
    env, fs,
    path::{Path, PathBuf},
    process::Command,
};

fn resource_compiler() -> PathBuf {
    // Native Tools prompts put the SDK compiler directly on PATH.
    if let Some(path) = env::var_os("PATH") {
        for dir in env::split_paths(&path) {
            let candidate = dir.join("rc.exe");
            if candidate.is_file() {
                return candidate;
            }
        }
    }
    let root = env::var_os("WindowsSdkDir")
        .map(PathBuf::from)
        .or_else(|| {
            env::var_os("ProgramFiles(x86)")
                .map(|p| PathBuf::from(p).join("Windows Kits").join("10"))
        })
        .expect("Windows SDK not found; install the Desktop development with C++ workload");
    let bin = root.join("bin");
    let mut candidates: Vec<_> = fs::read_dir(&bin)
        .expect("Windows SDK bin directory unavailable")
        .filter_map(Result::ok)
        .map(|e| e.path().join("x64").join("rc.exe"))
        .filter(|p| p.is_file())
        .collect();
    candidates.sort_by_key(|p| {
        p.parent()
            .and_then(Path::parent)
            .and_then(Path::file_name)
            .and_then(|v| v.to_str())
            .map(|v| {
                v.split('.')
                    .filter_map(|s| s.parse::<u32>().ok())
                    .collect::<Vec<_>>()
            })
            .unwrap_or_default()
    });
    candidates
        .pop()
        .or_else(|| {
            let p = bin.join("x64").join("rc.exe");
            p.is_file().then_some(p)
        })
        .expect("rc.exe not found; install a Windows SDK")
}

fn main() {
    println!("cargo:rerun-if-changed=app.manifest");
    println!("cargo:rerun-if-changed=assets/MacroTask.rc");
    println!("cargo:rerun-if-changed=assets/MacroTask.ico");
    let root = PathBuf::from(env::var_os("CARGO_MANIFEST_DIR").unwrap());
    let manifest = root.join("app.manifest");
    let resource = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("MacroTask.res");
    let status = Command::new(resource_compiler())
        .current_dir(root.join("assets"))
        .arg("/nologo")
        .arg("/fo")
        .arg(&resource)
        .arg("MacroTask.rc")
        .status()
        .expect("failed to launch Windows resource compiler");
    assert!(status.success(), "Windows icon resource compilation failed");
    println!("cargo:rustc-link-arg-bin=MacroTask={}", resource.display());
    println!("cargo:rustc-link-arg-bin=MacroTask=/MANIFEST:EMBED");
    println!(
        "cargo:rustc-link-arg-bin=MacroTask=/MANIFESTINPUT:{}",
        manifest.display()
    );
}
