use std::path::Path;
use windows::Win32::{
    Foundation::GENERIC_READ,
    Graphics::Imaging::*,
    System::Com::{
        CLSCTX_INPROC_SERVER, COINIT_MULTITHREADED, CoCreateInstance, CoInitializeEx,
        CoUninitialize,
    },
};

pub fn compile(source: &Path, out: &Path) {
    let file = windows::core::HSTRING::from(source.as_os_str());
    let width: u32 = 560;
    let height: u32 = 300;
    let stride = width * 4;
    let mut bytes = Vec::with_capacity((stride * height + 8) as usize);
    bytes.extend_from_slice(&width.to_le_bytes());
    bytes.extend_from_slice(&height.to_le_bytes());
    bytes.resize((stride * height + 8) as usize, 0);
    unsafe {
        CoInitializeEx(None, COINIT_MULTITHREADED).ok().unwrap();
        {
            let wic: IWICImagingFactory =
                CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER).unwrap();
            let decoder = wic
                .CreateDecoderFromFilename(&file, None, GENERIC_READ, WICDecodeMetadataCacheOnLoad)
                .unwrap();
            let frame = decoder.GetFrame(0).unwrap();
            let (mut x, mut y) = (0, 0);
            frame.GetSize(&mut x, &mut y).unwrap();
            let scaled = y * width / x;
            let scaler = wic.CreateBitmapScaler().unwrap();
            scaler
                .Initialize(&frame, width, scaled, WICBitmapInterpolationModeFant)
                .unwrap();
            let img = WICConvertBitmapSource(&GUID_WICPixelFormat32bppPBGRA, &scaler).unwrap();
            let crop = WICRect {
                X: 0,
                Y: ((scaled - height) / 2) as i32,
                Width: width as i32,
                Height: height as i32,
            };
            img.CopyPixels(&crop, stride, &mut bytes[8..]).unwrap();
        }
        CoUninitialize();
    }
    std::fs::write(out.join("scene.bgra"), bytes).unwrap();
}
