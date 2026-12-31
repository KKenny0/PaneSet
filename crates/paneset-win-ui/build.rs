#[cfg(windows)]
#[path = "src/icon_pixels.rs"]
mod icon_pixels;

fn main() {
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
