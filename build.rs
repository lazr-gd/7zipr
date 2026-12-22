//! Pone el icono y el nombre dentro del ejecutable de Windows.

fn main() {
    println!("cargo:rerun-if-changed=assets/7zipr.ico");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        winresource::WindowsResource::new()
            .set_icon_with_id("assets/7zipr.ico", "1")
            .set("ProductName", "7zipr")
            .set("FileDescription", "7zipr")
            .set("OriginalFilename", "7zipr.exe")
            .set_language(0x0c0a)
            .compile()
            .expect("no se pudo añadir el icono al ejecutable");
    }
}
