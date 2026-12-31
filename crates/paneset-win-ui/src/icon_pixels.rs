use windows::Win32::{Graphics::Gdi::*, UI::WindowsAndMessaging::*};

#[cfg(any(test, not(precompiled_logo)))]
pub fn logo(size: i32) -> Option<HICON> {
    unsafe {
        CreateIconFromResourceEx(
            if cfg!(feature = "panels-preview") {
                include_bytes!("../../../designs/paneset-panels/Logo/Mark/blue-64.png")
            } else {
                include_bytes!("../../../designs/windows-c5/logo.png")
            },
            true,
            0x30000,
            size,
            size,
            LR_DEFAULTCOLOR,
        )
        .ok()
    }
}

pub fn with_pixels<T>(icon: HICON, size: i32, use_pixels: impl FnOnce(&[u8]) -> T) -> Option<T> {
    let len = (16..=64)
        .contains(&size)
        .then(|| (size * size * 4) as usize)?;
    let info = BITMAPINFO {
        bmiHeader: BITMAPINFOHEADER {
            biSize: size_of::<BITMAPINFOHEADER>() as u32,
            biWidth: size,
            biHeight: -size,
            biPlanes: 1,
            biBitCount: 32,
            biCompression: BI_RGB.0,
            ..Default::default()
        },
        ..Default::default()
    };
    let mut pixels = std::ptr::null_mut();
    unsafe {
        let dib = CreateDIBSection(None, &info, DIB_RGB_COLORS, &mut pixels, None, 0).ok()?;
        let hdc = CreateCompatibleDC(None);
        if hdc.is_invalid() || pixels.is_null() {
            let _ = DeleteDC(hdc);
            let _ = DeleteObject(dib.into());
            return None;
        }
        let prev = SelectObject(hdc, dib.into());
        std::ptr::write_bytes(pixels, 0, len);
        let drawn = DrawIconEx(hdc, 0, 0, icon, size, size, 0, None, DI_NORMAL).is_ok();
        SelectObject(hdc, prev);
        let _ = DeleteDC(hdc);
        let result =
            drawn.then(|| use_pixels(std::slice::from_raw_parts(pixels.cast::<u8>(), len)));
        let _ = DeleteObject(dib.into());
        result
    }
}
