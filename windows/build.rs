// Copyright © 2026 9hao.maker. See LICENSE.txt.
fn main() {
    println!("cargo:rerun-if-changed=icon.ico");
    winresource::WindowsResource::new()
        .set_icon("icon.ico")
        .set("LegalCopyright", "© 2026 9hao.maker (@starxxy)")
        .set("CompanyName", "9hao.maker")
        .set("ProductName", "novmic Lite")
        .set("FileDescription", "novmic Lite · 局域网输入助手")
        .compile()
        .unwrap();
}
