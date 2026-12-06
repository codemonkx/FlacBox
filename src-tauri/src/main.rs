#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(target_os = "linux")]
fn configure_linux_gpu_env() {
    if std::env::var_os("WAYLAND_DISPLAY").is_some() {
        if std::env::var_os("WEBKIT_DISABLE_DMABUF_RENDERER").is_none() {
            std::env::set_var("WEBKIT_DISABLE_DMABUF_RENDERER", "1");
        }
        if std::env::var_os("__NV_DISABLE_EXPLICIT_SYNC").is_none() {
            let has_nvidia = std::fs::read_dir("/sys/class/drm")
                .ok()
                .into_iter()
                .flatten()
                .flatten()
                .any(|entry| {
                    let name = entry.file_name();
                    let name = name.to_string_lossy();
                    if !name.starts_with("card") || name.contains('-') {
                        return false;
                    }
                    let vendor_path = entry.path().join("device/vendor");
                    std::fs::read_to_string(vendor_path)
                        .map(|v| v.trim().eq_ignore_ascii_case("0x10de"))
                        .unwrap_or(false)
                });

            if has_nvidia {
                std::env::set_var("__NV_DISABLE_EXPLICIT_SYNC", "1");
            }
        }
        return;
    }

    if std::env::var("FLACBOX_SAFE_RENDER").as_deref() == Ok("1")
        && std::env::var_os("WEBKIT_DISABLE_DMABUF_RENDERER").is_none()
    {
        std::env::set_var("WEBKIT_DISABLE_DMABUF_RENDERER", "1");
    }
}

fn main() {
    #[cfg(target_os = "linux")]
    configure_linux_gpu_env();
    flacbox_lib::run()
}
