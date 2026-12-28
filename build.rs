use std::{env, fs, path::PathBuf, process::Command};

fn main() {
    println!("cargo:rerun-if-changed=macos");
    if env::var("CARGO_CFG_TARGET_OS").unwrap() != "macos"
        || env::var_os("CARGO_FEATURE_PORTABLE").is_some()
    {
        return;
    }
    let out = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    let sdk = Command::new("xcrun")
        .arg("--show-sdk-path")
        .output()
        .expect("Xcode required");
    let sdk = String::from_utf8(sdk.stdout).unwrap();
    let arch = match env::var("CARGO_CFG_TARGET_ARCH").unwrap().as_str() {
        "aarch64" => "arm64",
        "x86_64" => "x86_64",
        _ => panic!("Unknown Mac architecture"),
    };
    let mut cmd = Command::new("xcrun");
    cmd.args([
        "swiftc",
        "-parse-as-library",
        "-emit-library",
        "-static",
        "-whole-module-optimization",
        "-module-name",
        "Phaseglass",
        "-target",
        &format!("{arch}-apple-macosx26.0"),
        "-import-objc-header",
        "macos/Bridge.h",
        "-o",
    ])
    .arg(out.join("libPhaseglass.a"));
    if env::var("PROFILE").unwrap() == "release" {
        cmd.arg("-O");
    } else {
        cmd.arg("-DDEBUG");
    }
    for f in fs::read_dir("macos").unwrap() {
        let path = f.unwrap().path();
        if path.extension().is_some_and(|s| s == "swift") {
            cmd.arg(path);
        }
    }
    assert!(
        cmd.status().expect("swiftc is required").success(),
        "SwiftUI compilation failed"
    );
    println!("cargo:rustc-link-search=native={}", out.display());
    println!(
        "cargo:rustc-link-search=native={}/usr/lib/swift",
        sdk.trim()
    );
    println!("cargo:rustc-link-lib=static=Phaseglass");
    println!("cargo:rustc-link-arg=-Wl,-rpath,/usr/lib/swift");
}
