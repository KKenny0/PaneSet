#[cfg(windows)]
#[path = "src/icon_pixels.rs"]
mod icon_pixels;

#[cfg(all(windows, feature = "panels-preview"))]
#[path = "build/preview_scene.rs"]
mod preview_scene;

#[path = "build/preview_icon.rs"]
mod preview_icon;

fn main() {
    if std::env::var_os("CARGO_FEATURE_PANELS_PREVIEW").is_some()
        && std::env::var_os("CARGO_CFG_WINDOWS").is_some()
    {
        #[cfg(all(windows, feature = "panels-preview"))]
        {
            let scene = "../../designs/paneset-panels/System/project/assets/Scenes/Fog.png";
            println!("cargo:rerun-if-changed={scene}");
            println!("cargo:rerun-if-changed=build/preview_scene.rs");
            let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
            preview_scene::compile(&std::path::Path::new(scene).canonicalize().unwrap(), &out);
        }
        let source = "../../designs/paneset-panels/Logo/PaneSet.ico";
        println!("cargo:rerun-if-changed={source}");
        println!("cargo:rerun-if-changed=build/preview_icon.rs");
        println!("cargo:rerun-if-changed=../../designs/paneset-panels/Logo/Mark/blue-64.png");
        let path = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap()).join("app.res");
        std::fs::write(
            &path,
            preview_icon::resource(&std::fs::read(source).unwrap()),
        )
        .unwrap();
        println!("cargo:rustc-link-arg-bin=paneset-app={}", path.display());
    }
    println!("cargo:rerun-if-changed=../../designs/windows-c5/logo.png");
    println!("cargo:rerun-if-changed=src/icon_pixels.rs");
    #[cfg(windows)]
    if std::env::var_os("CARGO_CFG_WINDOWS").is_some() {
        let mut data = Vec::new();
        for size in 16..=64 {
            let icon = icon_pixels::logo(size).expect("load PaneSet logo");
            let pixels =
                icon_pixels::with_pixels(icon, size, |bytes| data.extend_from_slice(bytes));
            unsafe { windows::Win32::UI::WindowsAndMessaging::DestroyIcon(icon).unwrap() };
            pixels.expect("render PaneSet logo");
        }
        let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap());
        std::fs::write(out.join("logo.bgra"), data).unwrap();
        println!("cargo:rustc-cfg=precompiled_logo");
    }
}
