fn main() {
    println!("cargo:rerun-if-changed=assets/icon.png");

    #[cfg(target_os = "windows")]
    {
        if std::env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
            embed_windows_resources();
        }
    }
}

#[cfg(target_os = "windows")]
fn embed_windows_resources() {
    let out_dir = std::path::PathBuf::from(std::env::var("OUT_DIR").expect("OUT_DIR not set"));
    let ico_path = out_dir.join("flacbox.ico");

    if let Ok(img) = image::open("assets/icon.png") {
        let resized = img.resize_exact(256, 256, image::imageops::FilterType::Lanczos3);
        let _ = resized.save_with_format(&ico_path, image::ImageFormat::Ico);
    }

    let mut res = winres::WindowsResource::new();
    if ico_path.exists() {
        res.set_icon(&ico_path.to_string_lossy());
    }
    res.set_manifest(
        r#"<assembly xmlns="urn:schemas-microsoft-com:asm.v1" manifestVersion="1.0" xmlns:asmv3="urn:schemas-microsoft-com:asm.v3">
  <asmv3:application>
    <asmv3:windowsSettings>
      <dpiAwareness xmlns="http://schemas.microsoft.com/SMI/2016/WindowsSettings">PerMonitorV2</dpiAwareness>
      <dpiAware xmlns="http://schemas.microsoft.com/SMI/2005/WindowsSettings">true/pm</dpiAware>
    </asmv3:windowsSettings>
  </asmv3:application>
</assembly>"#,
    );
    if let Err(err) = res.compile() {
        println!("cargo:warning=winres compile skipped: {err}");
    }
}

