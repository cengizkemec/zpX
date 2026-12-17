//! Build script: embeds the application icon and version metadata into the Windows executable.
#![cfg_attr(not(windows), allow(unused))]

fn main() {
    println!("cargo:rerun-if-changed=assets/app.ico");

    #[cfg(windows)]
    {
        let mut res = winres::WindowsResource::new();
        res.set_icon("assets/app.ico")
            .set("ProductName", "zpX")
            .set("FileDescription", "zpX Archive Manager")
            .set("ProductVersion", env!("CARGO_PKG_VERSION"))
            .set("FileVersion", env!("CARGO_PKG_VERSION"))
            .set("CompanyName", "Cengiz Kemeç")
            .set("LegalCopyright", "MIT License")
            .set("OriginalFilename", "zpX.exe");
        if let Err(err) = res.compile() {
            // A missing resource compiler must not break cross builds.
            println!("cargo:warning=failed to embed Windows resources: {err}");
        }
    }
}
