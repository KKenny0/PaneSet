use std::{collections::HashMap, ffi::c_void, ptr};
use windows::Win32::{
    Foundation::HWND,
    Graphics::{
        Direct2D::{
            Common::{D2D_SIZE_U, D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_PIXEL_FORMAT},
            D2D1_BITMAP_PROPERTIES1, ID2D1Bitmap1, ID2D1DeviceContext,
        },
        Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM,
    },
    UI::WindowsAndMessaging::*,
};
use windows::{Win32::Graphics::Gdi::*, core::BOOL};
const SIZE: i32 = 64;
pub type Cache = HashMap<u64, Option<ID2D1Bitmap1>>;
#[cfg(precompiled_logo)]
fn logo_pixels(size: i32) -> &'static [u8] {
    let data = include_bytes!(concat!(env!("OUT_DIR"), "/logo.bgra"));
    let offset = (16..size).map(|n| 4 * n * n).sum::<i32>() as usize;
    &data[offset..offset + (4 * size * size) as usize]
}

pub fn logo(size: i32) -> Option<HICON> {
    #[cfg(precompiled_logo)]
    {
        let mut straight = logo_pixels(size).to_vec();
        for pixel in straight.as_chunks_mut::<4>().0 {
            let alpha = u16::from(pixel[3]);
            if (1..255).contains(&alpha) {
                for c in &mut pixel[..3] {
                    *c = (u16::from(*c) * 255).div_ceil(alpha).min(255) as u8;
                }
            }
        }
        icon_from_pixels(size, &straight)
    }
    #[cfg(not(precompiled_logo))]
    crate::icon_pixels::logo(size)
}

pub fn bitmap(dc: &ID2D1DeviceContext, id: u64) -> Option<ID2D1Bitmap1> {
    #[cfg(precompiled_logo)]
    if id == 0 {
        return upload(dc, logo_pixels(SIZE));
    }
    let icon = if id == 0 {
        logo(SIZE)?
    } else {
        let hwnd = HWND(id as *mut c_void);
        let raw = unsafe { GetClassLongPtrW(hwnd, GCLP_HICON) };
        let small = if raw == 0 {
            unsafe { GetClassLongPtrW(hwnd, GCLP_HICONSM) }
        } else {
            raw
        };
        if small == 0 {
            return None;
        }
        HICON(small as *mut c_void)
    };
    let bitmap = crate::icon_pixels::with_pixels(icon, SIZE, |pixels| upload(dc, pixels));
    if id == 0 {
        unsafe {
            let _ = DestroyIcon(icon);
        }
    }
    bitmap.flatten()
}

fn upload(dc: &ID2D1DeviceContext, pixels: &[u8]) -> Option<ID2D1Bitmap1> {
    let props = D2D1_BITMAP_PROPERTIES1 {
        pixelFormat: D2D1_PIXEL_FORMAT {
            format: DXGI_FORMAT_B8G8R8A8_UNORM,
            alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
        },
        dpiX: 96.,
        dpiY: 96.,
        ..Default::default()
    };
    let size = D2D_SIZE_U {
        width: SIZE as u32,
        height: SIZE as u32,
    };
    unsafe {
        dc.CreateBitmap(size, Some(pixels.as_ptr().cast()), SIZE as u32 * 4, &props)
            .ok()
    }
}

pub(crate) fn icon_from_pixels(size: i32, pixels: &[u8]) -> Option<HICON> {
    if pixels.len() != (size * size * 4) as usize {
        return None;
    }
    let bmi = BITMAPINFO {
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

    unsafe {
        let mut bits: *mut c_void = ptr::null_mut();
        let color_bmp = CreateDIBSection(None, &bmi, DIB_RGB_COLORS, &mut bits, None, 0).ok()?;
        if bits.is_null() {
            let _ = DeleteObject(color_bmp.into());
            return None;
        }
        ptr::copy_nonoverlapping(pixels.as_ptr(), bits.cast::<u8>(), pixels.len());

        let mask_bmp = CreateBitmap(size, size, 1, 1, None);
        let icon_info = ICONINFO {
            fIcon: BOOL(1),
            xHotspot: 0,
            yHotspot: 0,
            hbmMask: mask_bmp,
            hbmColor: color_bmp,
        };
        let icon = CreateIconIndirect(&icon_info).ok();
        let _ = DeleteObject(color_bmp.into());
        let _ = DeleteObject(mask_bmp.into());
        icon
    }
}

#[cfg(all(test, precompiled_logo))]
#[test]
fn compiled_logo_preserves_native_pixels() {
    for size in 16..=64 {
        let original = crate::icon_pixels::logo(size).unwrap();
        let expected = crate::icon_pixels::with_pixels(original, size, <[u8]>::to_vec).unwrap();
        let actual = logo(size).unwrap();
        let rendered = crate::icon_pixels::with_pixels(actual, size, <[u8]>::to_vec).unwrap();
        unsafe {
            DestroyIcon(original).unwrap();
            DestroyIcon(actual).unwrap();
        }
        assert!(logo_pixels(size) == expected, "compiled logo at {size}px");
        assert!(rendered == expected, "tray icon at {size}px");
    }
}
