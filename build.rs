// SPDX-License-Identifier: MIT

use std::{fs, path::Path, process::Command};

fn watch_tree(dir: &Path) {
    println!("cargo:rerun-if-changed={}", dir.display());
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };
    for entry in entries.flatten() {
        let path = entry.path();
        if path.is_dir() {
            watch_tree(&path);
        } else {
            println!("cargo:rerun-if-changed={}", path.display());
        }
    }
}

fn watch_git_refs() {
    let git_dir = Path::new(".git");
    if !git_dir.is_dir() {
        return;
    }
    for rel in ["HEAD", "index", "packed-refs", "refs/tags"] {
        let path = git_dir.join(rel);
        if path.exists() {
            println!("cargo:rerun-if-changed={}", path.display());
        }
    }
    if let Ok(head) = fs::read_to_string(git_dir.join("HEAD"))
        && let Some(ref_rel) = head.trim().strip_prefix("ref: ")
    {
        let ref_path = git_dir.join(ref_rel);
        if ref_path.exists() {
            println!("cargo:rerun-if-changed={}", ref_path.display());
        }
    }
}

fn resolve_version() -> String {
    if let Ok(ver) = std::env::var("APP_VERSION") {
        let trimmed = ver.trim().trim_start_matches('v');
        if !trimmed.is_empty() {
            return trimmed.to_owned();
        }
    }
    let git = Command::new("git")
        .args(["describe", "--tags", "--always", "--dirty"])
        .output();
    if let Ok(out) = git
        && out.status.success()
        && let Ok(text) = String::from_utf8(out.stdout)
    {
        let trimmed = text.trim().trim_start_matches('v');
        if !trimmed.is_empty() {
            return trimmed.to_owned();
        }
    }
    "0.0.0-dev".to_owned()
}

fn pack_version(ver: &str) -> u64 {
    let core = ver.split('-').next().unwrap_or("");
    let mut parts = core.split('.').map(|s| s.parse::<u16>().unwrap_or(0));
    let major = u64::from(parts.next().unwrap_or(0));
    let minor = u64::from(parts.next().unwrap_or(0));
    let patch = u64::from(parts.next().unwrap_or(0));
    let build = u64::from(parts.next().unwrap_or(0));
    (major << 48) | (minor << 32) | (patch << 16) | build
}

fn main() {
    println!("cargo:rerun-if-changed=assets/app.ico");
    println!("cargo:rerun-if-changed=Cargo.toml");
    println!("cargo:rerun-if-changed=Cargo.lock");
    println!("cargo:rerun-if-env-changed=APP_VERSION");
    watch_tree(Path::new("src"));
    watch_tree(Path::new("locales"));
    watch_git_refs();

    let version = resolve_version();
    println!("cargo:rustc-env=APP_VERSION={version}");

    if std::env::var_os("CARGO_CFG_WINDOWS").is_some() {
        let packed = pack_version(&version);
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/app.ico");
        res.set_version_info(winresource::VersionInfo::FILEVERSION, packed);
        res.set_version_info(winresource::VersionInfo::PRODUCTVERSION, packed);
        res.set("FileVersion", &version);
        res.set("ProductVersion", &version);
        res.set("ProductName", "BT GAIA Control");
        res.set(
            "FileDescription",
            "Windows BLE GAIA v2 controller for Bluetooth headphones",
        );
        res.set("LegalCopyright", "Copyright (c) 2026 Als (MIT License)");
        res.set("OriginalFilename", "bt-gaia-control.exe");
        res.set("InternalName", "bt-gaia-control");
        if let Err(err) = res.compile() {
            panic!("failed to compile Windows resource: {err}");
        }
    }
}
