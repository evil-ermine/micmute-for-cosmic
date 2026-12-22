// SPDX-License-Identifier: GPL-3.0-or-later
fn main() {
    println!("cargo:rerun-if-changed=assets");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let mut resource = winresource::WindowsResource::new();
    resource
        .set("ProductName", "MicMute for Windows")
        .set("FileDescription", "MicMute for Windows")
        .set("LegalCopyright", "© 2026 evil-ermine. GPL-3.0-or-later.")
        .set_icon_with_id("assets/app.ico", "1")
        .set_icon_with_id("assets/muted.ico", "2")
        .set_icon_with_id("assets/open.ico", "3")
        .set_icon_with_id("assets/stopped.ico", "4")
        .set_icon_with_id("assets/warning.ico", "5")
        .set_manifest_file("assets/app.manifest");
    resource.compile().expect("Windows resources");
}
