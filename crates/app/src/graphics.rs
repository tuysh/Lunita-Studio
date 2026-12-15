//! Linux graphics compatibility before opening any manuscript.
use gpui_kit::{GpuSpecs, Window};
use std::{env, os::unix::process::CommandExt, path::Path, process::Command};

fn needs_opengl(gpu: &GpuSpecs) -> bool {
    // Mesa 23.2.1 lavapipe accepts the Vulkan surface but presents black
    // frames on X11. Leave physical GPUs and newer Mesa versions alone.
    gpu.is_software_emulated
        && gpu.driver_name == "llvmpipe"
        && gpu
            .driver_info
            .split([' ', '-'])
            .take(2)
            .eq(["Mesa", "23.2.1"])
}

pub(super) fn check_adapter(window: &Window, path: Option<&Path>) {
    let Some(gpu) = window.gpu_specs() else {
        return;
    };
    if env::var_os("LUNITA_GRAPHICS_LOG").is_some() {
        eprintln!("Adaptador gráfico de Lunita: {gpu:?}");
    }
    if needs_opengl(&gpu) && env::var_os("WAYLAND_DISPLAY").is_none() {
        eprintln!("Lunita usará OpenGL por compatibilidad con Mesa 23.2.1.");
        use_opengl(path);
    }
}

pub(super) fn use_opengl(path: Option<&Path>) {
    // GPUI chooses Vulkan first. Restart the same executable once, with only
    // its own environment changed. Keep the exact path, including non-UTF8.
    // Both names are required for old and current Vulkan loaders.
    if env::var_os("VK_DRIVER_FILES").as_deref() == Some("/dev/null".as_ref())
        && env::var_os("VK_ICD_FILENAMES").as_deref() == Some("/dev/null".as_ref())
    {
        return;
    }
    let error = Command::new("/proc/self/exe")
        .arg0("lunita-studio")
        .args(path)
        .env("VK_DRIVER_FILES", "/dev/null")
        .env("VK_ICD_FILENAMES", "/dev/null")
        .exec();
    eprintln!("Lunita no pudo iniciar OpenGL. {error}");
    std::process::exit(1);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_affected_software_driver_switches_to_gl() {
        let mut gpu = GpuSpecs {
            is_software_emulated: true,
            driver_name: "llvmpipe".into(),
            driver_info: "Mesa 23.2.1-1ubuntu3.1~22.04.4 (LLVM 15.0.7)".into(),
            ..Default::default()
        };
        assert!(needs_opengl(&gpu));
        gpu.is_software_emulated = false;
        assert!(!needs_opengl(&gpu));
        gpu.is_software_emulated = true;
        for info in [
            "Mesa 23.2.10",
            "Mesa 24.1.0",
            "4.5 (Core Profile) Mesa 23.2.1",
        ] {
            gpu.driver_info = info.into();
            assert!(!needs_opengl(&gpu));
        }
        gpu.driver_info = "Mesa 23.2.1".into();
        gpu.driver_name = "other".into();
        assert!(!needs_opengl(&gpu));
    }
}
