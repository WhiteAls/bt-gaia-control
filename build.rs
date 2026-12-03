// SPDX-License-Identifier: MIT

fn main() {
    println!("cargo:rerun-if-changed=assets/app.ico");
    println!("cargo:rerun-if-changed=locales");
    if std::env::var_os("CARGO_CFG_WINDOWS").is_some() {
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/app.ico");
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
