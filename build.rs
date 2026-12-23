use std::{env, path::PathBuf, process::Command};

fn main() {
    println!("cargo:rerun-if-changed=assets/wavedesk.rc");
    println!("cargo:rerun-if-changed=assets/wavedesk.ico");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    if env::var("CARGO_CFG_TARGET_ENV").as_deref() != Ok("msvc") {
        panic!("WaveDesk Recorder release builds require the Windows MSVC toolchain.");
    }
    let out = PathBuf::from(env::var_os("OUT_DIR").expect("Cargo OUT_DIR")).join("wavedesk.res");
    let rc = env::var_os("RC").unwrap_or_else(|| "rc.exe".into());
    let status = Command::new(rc)
        .args(["/nologo", "/fo"])
        .arg(&out)
        .current_dir("assets")
        .arg("wavedesk.rc")
        .status()
        .expect("Windows SDK rc.exe is required; use a Visual Studio Developer shell.");
    assert!(status.success(), "Windows resource compilation failed");
    println!("cargo:rustc-link-arg={}", out.display());
}

