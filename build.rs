fn main() -> Result<(), Box<dyn std::error::Error>> {
    let config = slint_build::CompilerConfiguration::new().with_style("fluent-dark".into());
    slint_build::compile_with_config("ui/main.slint", config)?;

    #[cfg(windows)]
    {
        println!("cargo:rerun-if-changed=assets/app.ico");
        let mut res = winresource::WindowsResource::new();
        res.set_icon("assets/app.ico")
            .set("ProductName", "File Converter")
            .set("FileDescription", "File Converter - images, video and audio")
            .set("CompanyName", "mauselol")
            .set("LegalCopyright", "MIT License")
            .set("OriginalFilename", "fileconverterrust.exe");
        res.compile()?;
    }

    Ok(())
}
