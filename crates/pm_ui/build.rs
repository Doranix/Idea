fn main() {
    println!("cargo:rerun-if-changed=assets/icon.ico");
    println!("cargo:rerun-if-changed=assets/icon_64.rgba");

    #[cfg(windows)]
    {
        if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
            let mut res = winresource::WindowsResource::new();
            res.set_icon("assets/icon.ico");
            res.set("ProductName", "Idea");
            res.set("FileDescription", "Idea — Personal Project Architect");
            res.set("OriginalFilename", "idea-space.exe");
            res.set("LegalCopyright", "Copyright (c) Doranix");
            if let Err(err) = res.compile() {
                eprintln!("cargo:warning=failed to embed Windows resource: {err}");
            }
        }
    }
}
