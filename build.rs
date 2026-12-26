fn main() -> std::io::Result<()> {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        println!("cargo:rerun-if-changed=ui/displaylab.ico");
        println!("cargo:rerun-if-changed=Cargo.toml");
        winresource::WindowsResource::new()
            .set_icon("ui/displaylab.ico")
            .set("ProductName", "DisplayLab")
            .set("FileDescription", "DisplayLab for Windows")
            .set("OriginalFilename", "displaylab.exe")
            .compile()?;
    }
    Ok(())
}
