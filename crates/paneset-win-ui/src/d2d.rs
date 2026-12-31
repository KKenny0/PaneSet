#[cfg(feature = "panels-preview")]
mod panels;
#[cfg(feature = "paper-ui")]
pub mod titles;
#[cfg(feature = "paper-ui")]
pub mod typography;

use std::ffi::c_void;
use std::mem::size_of;

use paneset_protocol::{ArrangementKind, ZoneTemplate};
use windows::Win32::Foundation::{HMODULE, HWND, RECT};
use windows::Win32::Graphics::Direct2D::Common::{
    D2D_RECT_F, D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_COLOR_F, D2D1_PIXEL_FORMAT,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1_BITMAP_OPTIONS_CANNOT_DRAW, D2D1_BITMAP_OPTIONS_TARGET, D2D1_BITMAP_PROPERTIES1,
    D2D1_CAP_STYLE_ROUND, D2D1_DASH_STYLE_DASH, D2D1_DEVICE_CONTEXT_OPTIONS_NONE,
    D2D1_DRAW_TEXT_OPTIONS_CLIP, D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT, D2D1_ELLIPSE,
    D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_LINE_JOIN_ROUND, D2D1_ROUNDED_RECT,
    D2D1_STROKE_STYLE_PROPERTIES1, D2D1CreateFactory, ID2D1Device, ID2D1DeviceContext,
    ID2D1Factory1, ID2D1SolidColorBrush, ID2D1StrokeStyle,
};
use windows::Win32::Graphics::Direct3D::{
    D3D_DRIVER_TYPE, D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP, D3D_FEATURE_LEVEL_10_0,
    D3D_FEATURE_LEVEL_10_1, D3D_FEATURE_LEVEL_11_0, D3D_FEATURE_LEVEL_11_1,
};
use windows::Win32::Graphics::Direct3D11::{
    D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_SDK_VERSION, D3D11CreateDevice, ID3D11Device,
};
use windows::Win32::Graphics::DirectComposition::{
    DCompositionCreateDevice, IDCompositionDevice, IDCompositionTarget, IDCompositionVisual,
};
use windows::Win32::Graphics::DirectWrite::{
    DWRITE_FACTORY_TYPE_SHARED, DWRITE_FONT_FEATURE, DWRITE_FONT_FEATURE_TAG_TABULAR_FIGURES,
    DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
    DWRITE_PARAGRAPH_ALIGNMENT_NEAR, DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING,
    DWRITE_TEXT_ALIGNMENT_TRAILING, DWRITE_TEXT_RANGE, DWRITE_TRIMMING,
    DWRITE_TRIMMING_GRANULARITY_CHARACTER, DWRITE_WORD_WRAPPING_NO_WRAP, DWriteCreateFactory,
    IDWriteFactory, IDWriteTextFormat, IDWriteTypography,
};
use windows::Win32::Graphics::Dwm::{
    DWM_SYSTEMBACKDROP_TYPE, DWMSBT_TABBEDWINDOW, DWMSBT_TRANSIENTWINDOW,
    DWMWA_SYSTEMBACKDROP_TYPE, DWMWA_USE_IMMERSIVE_DARK_MODE, DWMWA_WINDOW_CORNER_PREFERENCE,
    DWMWCP_ROUND, DwmExtendFrameIntoClientArea, DwmSetWindowAttribute,
};
use windows::Win32::Graphics::Dxgi::Common::{
    DXGI_ALPHA_MODE_PREMULTIPLIED, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_SAMPLE_DESC,
};
use windows::Win32::Graphics::Dxgi::{
    CreateDXGIFactory2, DXGI_CREATE_FACTORY_FLAGS, DXGI_SCALING_STRETCH, DXGI_SWAP_CHAIN_DESC1,
    DXGI_SWAP_CHAIN_FLAG, DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL, DXGI_USAGE_RENDER_TARGET_OUTPUT,
    IDXGIDevice, IDXGIDevice3, IDXGIFactory2, IDXGISurface, IDXGISwapChain1,
};
use windows::Win32::System::LibraryLoader::{GetModuleHandleW, GetProcAddress};
use windows::Win32::System::Registry::{HKEY_CURRENT_USER, RRF_RT_REG_DWORD, RegGetValueW};
use windows::Win32::UI::Accessibility::HIGHCONTRASTW;
use windows::Win32::UI::Controls::MARGINS;
use windows::Win32::UI::WindowsAndMessaging::{HICON, SPI_GETHIGHCONTRAST, SystemParametersInfoW};
use windows::core::{BOOL, Interface, PCSTR, PCWSTR, Result as WinResult, w};
use windows_numerics::Vector2;

use crate::layout_box::{DipRect, DpiScale};
use crate::theme::{BackdropKind, Palette, Rgba, ThemeMode, backdrop_for_os_build};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TextStyle {
    Heading,
    Brand,
    Search,
    Body,
    BodyMedium,
    BodySemiBold,
    Small,
    SmallMedium,
    Caption,
    Mono,
    MonoSmall,
    Badge,
}

impl TextStyle {
    pub fn shortcut(label: &str) -> Self {
        if cfg!(feature = "paper-ui") && !label.is_ascii() {
            Self::Caption
        } else {
            Self::MonoSmall
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum TextAlign {
    Left,
    Center,
    Right,
}

pub struct GraphicsContext {
    pub(crate) transparency: std::cell::Cell<Option<u8>>,
    _d3d_device: ID3D11Device,
    dxgi_device: IDXGIDevice,
    dxgi_factory: IDXGIFactory2,
    _d2d_factory: ID2D1Factory1,
    d2d_device: ID2D1Device,
    dashed_stroke: ID2D1StrokeStyle,
    round_stroke: ID2D1StrokeStyle,
    dcomp_device: IDCompositionDevice,
    dwrite_factory: IDWriteFactory,
    tabular_typography: IDWriteTypography,
    fmt_heading: IDWriteTextFormat,
    fmt_brand: IDWriteTextFormat,
    fmt_search: IDWriteTextFormat,
    fmt_body: IDWriteTextFormat,
    fmt_body_medium: IDWriteTextFormat,
    fmt_body_semibold: IDWriteTextFormat,
    fmt_small: IDWriteTextFormat,
    fmt_small_medium: IDWriteTextFormat,
    fmt_caption: IDWriteTextFormat,
    fmt_mono: IDWriteTextFormat,
    fmt_mono_small: IDWriteTextFormat,
    fmt_badge: IDWriteTextFormat,
}

impl GraphicsContext {
    pub fn new() -> WinResult<Self> {
        Self::with_drivers(&[D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_WARP])
    }

    pub fn hardware() -> WinResult<Self> {
        Self::with_drivers(&[D3D_DRIVER_TYPE_HARDWARE])
    }

    pub fn warp() -> WinResult<Self> {
        Self::with_drivers(&[D3D_DRIVER_TYPE_WARP])
    }

    fn with_drivers(drivers: &[D3D_DRIVER_TYPE]) -> WinResult<Self> {
        let d3d_device = create_d3d11_device(drivers)?;
        let dxgi_device: IDXGIDevice = d3d_device.cast()?;
        let dxgi_factory: IDXGIFactory2 =
            unsafe { CreateDXGIFactory2(DXGI_CREATE_FACTORY_FLAGS(0)) }?;
        let d2d_factory: ID2D1Factory1 =
            unsafe { D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None) }?;
        let d2d_device = unsafe { d2d_factory.CreateDevice(&dxgi_device) }?;
        let dash_props = D2D1_STROKE_STYLE_PROPERTIES1 {
            dashStyle: D2D1_DASH_STYLE_DASH,
            ..Default::default()
        };
        let dashed_stroke: ID2D1StrokeStyle =
            unsafe { d2d_factory.CreateStrokeStyle(&dash_props, None) }?.into();
        let round_props = D2D1_STROKE_STYLE_PROPERTIES1 {
            startCap: D2D1_CAP_STYLE_ROUND,
            endCap: D2D1_CAP_STYLE_ROUND,
            lineJoin: D2D1_LINE_JOIN_ROUND,
            ..Default::default()
        };
        let round_stroke: ID2D1StrokeStyle =
            unsafe { d2d_factory.CreateStrokeStyle(&round_props, None) }?.into();
        let dcomp_device: IDCompositionDevice = unsafe { DCompositionCreateDevice(&dxgi_device) }?;
        let dwrite_factory: IDWriteFactory =
            unsafe { DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED) }?;

        let tabular_typography = unsafe { dwrite_factory.CreateTypography() }?;
        unsafe {
            tabular_typography.AddFontFeature(DWRITE_FONT_FEATURE {
                nameTag: DWRITE_FONT_FEATURE_TAG_TABULAR_FIGURES,
                parameter: 1,
            })?;
        }

        #[cfg(not(feature = "paper-ui"))]
        let ui_font = w!("Segoe UI");
        #[cfg(not(feature = "paper-ui"))]
        let mono_font = w!("Cascadia Mono");
        #[cfg(not(feature = "paper-ui"))]
        let format = {
            use windows::Win32::Graphics::DirectWrite::{
                DWRITE_FONT_WEIGHT_BOLD, DWRITE_FONT_WEIGHT_MEDIUM, DWRITE_FONT_WEIGHT_NORMAL,
                DWRITE_FONT_WEIGHT_SEMI_BOLD,
            };

            |style| match style {
                TextStyle::Heading => create_text_format(
                    &dwrite_factory,
                    ui_font,
                    DWRITE_FONT_WEIGHT_BOLD,
                    18.0,
                    true,
                ),
                TextStyle::Brand => create_text_format(
                    &dwrite_factory,
                    ui_font,
                    DWRITE_FONT_WEIGHT_BOLD,
                    18.0,
                    true,
                ),
                TextStyle::Search => create_text_format(
                    &dwrite_factory,
                    ui_font,
                    DWRITE_FONT_WEIGHT_NORMAL,
                    14.0,
                    true,
                ),
                TextStyle::Body => create_text_format(
                    &dwrite_factory,
                    ui_font,
                    DWRITE_FONT_WEIGHT_NORMAL,
                    14.0,
                    true,
                ),
                TextStyle::BodyMedium => create_text_format(
                    &dwrite_factory,
                    ui_font,
                    DWRITE_FONT_WEIGHT_SEMI_BOLD,
                    14.0,
                    true,
                ),
                TextStyle::BodySemiBold => create_text_format(
                    &dwrite_factory,
                    ui_font,
                    DWRITE_FONT_WEIGHT_BOLD,
                    14.0,
                    true,
                ),
                TextStyle::Small => create_text_format(
                    &dwrite_factory,
                    ui_font,
                    DWRITE_FONT_WEIGHT_NORMAL,
                    13.0,
                    true,
                ),
                TextStyle::SmallMedium => create_text_format(
                    &dwrite_factory,
                    ui_font,
                    DWRITE_FONT_WEIGHT_SEMI_BOLD,
                    13.0,
                    true,
                ),
                TextStyle::Caption => create_text_format(
                    &dwrite_factory,
                    ui_font,
                    DWRITE_FONT_WEIGHT_NORMAL,
                    12.0,
                    true,
                ),
                TextStyle::Mono => create_text_format(
                    &dwrite_factory,
                    mono_font,
                    DWRITE_FONT_WEIGHT_NORMAL,
                    12.0,
                    true,
                ),
                TextStyle::MonoSmall => create_text_format(
                    &dwrite_factory,
                    mono_font,
                    DWRITE_FONT_WEIGHT_MEDIUM,
                    12.0,
                    true,
                ),
                TextStyle::Badge => create_text_format(
                    &dwrite_factory,
                    ui_font,
                    DWRITE_FONT_WEIGHT_BOLD,
                    11.0,
                    true,
                ),
            }
        };
        #[cfg(feature = "panels-preview")]
        let format = |style| {
            use crate::panels::paneset_tokens::typography as text;
            use windows::Win32::Graphics::DirectWrite::DWRITE_FONT_WEIGHT;
            let [size, _, weight, _] = match style {
                TextStyle::Heading => text::HEADING,
                TextStyle::Brand => text::SUBHEAD,
                TextStyle::Search | TextStyle::Body => text::BODY,
                TextStyle::BodyMedium | TextStyle::BodySemiBold => text::BODY_MEDIUM,
                TextStyle::Small => text::DETAIL,
                TextStyle::SmallMedium | TextStyle::Mono => text::LABEL,
                TextStyle::Caption => text::CAPTION,
                TextStyle::Badge | TextStyle::MonoSmall => text::HINT,
            };
            create_text_format(
                &dwrite_factory,
                w!("Segoe UI"),
                DWRITE_FONT_WEIGHT(weight as i32),
                size as f32,
                true,
            )
        };
        #[cfg(all(feature = "paper-ui", not(feature = "panels-preview")))]
        let format = {
            use crate::paper::{tokens, windows::typography};
            use windows::Win32::Graphics::DirectWrite::DWRITE_FONT_WEIGHT;
            |style: TextStyle| -> WinResult<IDWriteTextFormat> {
                let (family, size, _, weight) = typography(style);
                let name = match family {
                    "serif" => tokens::FONT_SERIF[0],
                    "mono" => tokens::FONT_MONO[0],
                    _ => tokens::FONT_SANS[1],
                };
                let family_name = windows::core::HSTRING::from(name);
                create_text_format(
                    &dwrite_factory,
                    PCWSTR(family_name.as_ptr()),
                    DWRITE_FONT_WEIGHT(i32::from(weight)),
                    size,
                    true,
                )
            }
        };

        Ok(Self {
            transparency: Default::default(),
            _d3d_device: d3d_device,
            dxgi_device,
            dxgi_factory,
            _d2d_factory: d2d_factory,
            d2d_device,
            dashed_stroke,
            round_stroke,
            dcomp_device,
            fmt_heading: format(TextStyle::Heading)?,
            fmt_brand: format(TextStyle::Brand)?,
            fmt_search: format(TextStyle::Search)?,
            fmt_body: format(TextStyle::Body)?,
            fmt_body_medium: format(TextStyle::BodyMedium)?,
            fmt_body_semibold: format(TextStyle::BodySemiBold)?,
            fmt_small: format(TextStyle::Small)?,
            fmt_small_medium: format(TextStyle::SmallMedium)?,
            fmt_caption: format(TextStyle::Caption)?,
            fmt_mono: format(TextStyle::Mono)?,
            fmt_mono_small: format(TextStyle::MonoSmall)?,
            fmt_badge: format(TextStyle::Badge)?,
            dwrite_factory,
            tabular_typography,
        })
    }

    pub fn set_transparency(&self, percent: Option<u8>) {
        self.transparency.set(percent);
    }

    pub fn trim(&self) {
        if let Ok(dxgi3) = self.dxgi_device.cast::<IDXGIDevice3>() {
            unsafe {
                dxgi3.Trim();
            }
        }
    }

    pub fn text_format(&self, style: TextStyle) -> &IDWriteTextFormat {
        match style {
            TextStyle::Heading => &self.fmt_heading,
            TextStyle::Brand => &self.fmt_brand,
            TextStyle::Search => &self.fmt_search,
            TextStyle::Body => &self.fmt_body,
            TextStyle::BodyMedium => &self.fmt_body_medium,
            TextStyle::BodySemiBold => &self.fmt_body_semibold,
            TextStyle::Small => &self.fmt_small,
            TextStyle::SmallMedium => &self.fmt_small_medium,
            TextStyle::Caption => &self.fmt_caption,
            TextStyle::Mono => &self.fmt_mono,
            TextStyle::MonoSmall => &self.fmt_mono_small,
            TextStyle::Badge => &self.fmt_badge,
        }
    }

    pub fn measure_text_width(&self, text: &str, style: TextStyle, max_width: f32) -> f32 {
        if text.is_empty() {
            return 0.0;
        }
        let wide: Vec<u16> = text.encode_utf16().collect();
        let Ok(layout) = (unsafe {
            self.dwrite_factory.CreateTextLayout(
                &wide,
                self.text_format(style),
                max_width.max(1.0),
                40.0,
            )
        }) else {
            return 0.0;
        };
        let mut metrics = Default::default();
        if unsafe { layout.GetMetrics(&mut metrics) }.is_ok() {
            metrics.widthIncludingTrailingWhitespace
        } else {
            0.0
        }
    }
}

#[derive(PartialEq, Eq, Hash)]
struct LayoutKey {
    label: String,
    width: u32,
    height: u32,
    style: TextStyle,
    align: TextAlign,
    center: bool,
    tabular: bool,
}
type Layouts = std::cell::RefCell<
    std::collections::HashMap<LayoutKey, windows::Win32::Graphics::DirectWrite::IDWriteTextLayout>,
>;
pub struct DCompSurface {
    layouts: Layouts,
    motion: crate::motion::Motion,
    icons: crate::icons::Cache,
    #[cfg(all(feature = "panels-preview", precompiled_logo))]
    fog: panels::Scene,
    dc: ID2D1DeviceContext,
    brush: ID2D1SolidColorBrush,
    swap_chain: IDXGISwapChain1,
    composition: Option<(IDCompositionTarget, IDCompositionVisual)>,
    #[cfg(feature = "dwm-profile")]
    pub(crate) submission_us: (u128, u128),
    first_frame: bool,
    width_px: u32,
    height_px: u32,
    dpi: u32,
}

impl DCompSurface {
    pub fn new(
        ctx: &GraphicsContext,
        hwnd: HWND,
        width_px: u32,
        height_px: u32,
        dpi: u32,
    ) -> WinResult<Self> {
        let mut surface = Self::detached(ctx, hwnd, width_px, height_px, dpi)?;
        let target = unsafe { ctx.dcomp_device.CreateTargetForHwnd(hwnd, true) }?;
        let visual = unsafe { ctx.dcomp_device.CreateVisual() }?;
        unsafe {
            visual.SetContent(&surface.swap_chain)?;
            target.SetRoot(&visual)?;
        }
        surface.composition = Some((target, visual));
        surface.first_frame = true;
        Ok(surface)
    }

    pub(crate) fn detached(
        ctx: &GraphicsContext,
        hwnd: HWND,
        width_px: u32,
        height_px: u32,
        dpi: u32,
    ) -> WinResult<Self> {
        let w = width_px.max(1);
        let h = height_px.max(1);
        let desc = DXGI_SWAP_CHAIN_DESC1 {
            Width: w,
            Height: h,
            Format: DXGI_FORMAT_B8G8R8A8_UNORM,
            Stereo: BOOL(0),
            SampleDesc: DXGI_SAMPLE_DESC {
                Count: 1,
                Quality: 0,
            },
            BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
            BufferCount: 2,
            Scaling: DXGI_SCALING_STRETCH,
            SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL,
            AlphaMode: DXGI_ALPHA_MODE_PREMULTIPLIED,
            Flags: 0,
        };
        let swap_chain = unsafe {
            ctx.dxgi_factory
                .CreateSwapChainForComposition(&ctx.dxgi_device, &desc, None)
        }?;

        let dc = unsafe {
            ctx.d2d_device
                .CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE)
        }?;
        let brush = unsafe {
            dc.CreateSolidColorBrush(
                &D2D1_COLOR_F {
                    r: 1.0,
                    g: 1.0,
                    b: 1.0,
                    a: 1.0,
                },
                None,
            )
        }?;

        let mut surface = Self {
            layouts: Default::default(),
            motion: crate::motion::Motion::new(hwnd),
            icons: Default::default(),
            #[cfg(all(feature = "panels-preview", precompiled_logo))]
            fog: Default::default(),
            dc,
            brush,
            swap_chain,
            composition: None,
            #[cfg(feature = "dwm-profile")]
            submission_us: (0, 0),
            first_frame: false,
            width_px: w,
            height_px: h,
            dpi: dpi.max(48),
        };
        surface.bind_backbuffer()?;
        Ok(surface)
    }

    pub fn resize(&mut self, width_px: u32, height_px: u32, dpi: u32) -> WinResult<()> {
        let w = width_px.max(1);
        let h = height_px.max(1);
        let d = dpi.max(48);
        if w == self.width_px && h == self.height_px && d == self.dpi {
            return Ok(());
        }
        if w == self.width_px && h == self.height_px {
            unsafe { self.dc.SetDpi(d as f32, d as f32) };
            self.dpi = d;
            return Ok(());
        }
        self.width_px = w;
        self.height_px = h;
        self.dpi = d;
        unsafe {
            self.dc.SetTarget(None);
            self.swap_chain.ResizeBuffers(
                0,
                w,
                h,
                DXGI_FORMAT_B8G8R8A8_UNORM,
                DXGI_SWAP_CHAIN_FLAG(0),
            )?;
        }
        self.bind_backbuffer()
    }

    fn bind_backbuffer(&mut self) -> WinResult<()> {
        let surface: IDXGISurface = unsafe { self.swap_chain.GetBuffer(0) }?;
        let props = D2D1_BITMAP_PROPERTIES1 {
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
            },
            dpiX: self.dpi as f32,
            dpiY: self.dpi as f32,
            bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
            colorContext: Default::default(),
        };
        let bitmap = unsafe { self.dc.CreateBitmapFromDxgiSurface(&surface, Some(&props)) }?;
        unsafe {
            self.dc.SetTarget(&bitmap);
            self.dc.SetDpi(self.dpi as f32, self.dpi as f32);
        }
        Ok(())
    }

    pub fn last_present_count(&self) -> Option<u32> {
        unsafe { self.swap_chain.GetLastPresentCount() }.ok()
    }

    pub fn display_counters(&self) -> Option<(u32, u32)> {
        let mut stats = windows::Win32::Graphics::Dxgi::DXGI_FRAME_STATISTICS::default();
        unsafe { self.swap_chain.GetFrameStatistics(&mut stats) }.ok()?;
        Some((stats.PresentCount, stats.PresentRefreshCount))
    }
    pub fn bounds_dip(&self) -> DipRect {
        let scale = DpiScale::from_dpi(self.dpi);
        DipRect::new(
            0.0,
            0.0,
            scale.to_dip(self.width_px as f32),
            scale.to_dip(self.height_px as f32),
        )
    }

    fn reveal(&self, ctx: &GraphicsContext) -> WinResult<()> {
        unsafe {
            let animation = ctx.dcomp_device.CreateAnimation()?;
            let effect = ctx.dcomp_device.CreateEffectGroup()?;
            let duration = 0.11_f32;
            animation.AddCubic(
                0.,
                0.65,
                1.05 / duration,
                -1.05 / duration.powi(2),
                0.35 / duration.powi(3),
            )?;
            animation.End(duration as f64, 1.)?;
            effect.SetOpacity(&animation)?;
            if let Some((_, visual)) = &self.composition {
                visual.SetEffect(&effect)?;
            }
            Ok(())
        }
    }
    pub fn render_panel<F: FnOnce(&mut FramePainter<'_>)>(
        &mut self,
        ctx: &GraphicsContext,
        draw: F,
    ) -> WinResult<()> {
        if self.first_frame {
            self.motion.begin();
            if self.motion.enabled() {
                let _ = self.reveal(ctx);
            }
        }
        self.render(ctx, draw)
    }
    pub fn render<F>(&mut self, ctx: &GraphicsContext, draw_fn: F) -> WinResult<()>
    where
        F: FnOnce(&mut FramePainter<'_>),
    {
        let scale = DpiScale::from_dpi(self.dpi);
        let size_dip = DipRect::new(
            0.0,
            0.0,
            scale.to_dip(self.width_px as f32),
            scale.to_dip(self.height_px as f32),
        );

        unsafe {
            self.dc.BeginDraw();
            self.dc.Clear(Some(&D2D1_COLOR_F {
                r: 0.0,
                g: 0.0,
                b: 0.0,
                a: 0.0,
            }));
        }

        if self.composition.is_some() {
            self.motion.begin();
        }
        let profile = (self.first_frame && tracing::enabled!(tracing::Level::DEBUG))
            .then(std::time::Instant::now);
        let first_frame = self.first_frame;
        let mut painter = FramePainter {
            profile,
            layout_time: Default::default(),
            icon_time: Default::default(),
            layouts: &self.layouts,
            opacity: 1.,
            motion: &mut self.motion,
            icons: &mut self.icons,
            #[cfg(all(feature = "panels-preview", precompiled_logo))]
            fog: &self.fog,
            dc: &self.dc,
            brush: &self.brush,
            ctx,
            scale,
            bounds_dip: size_dip,
        };
        draw_fn(&mut painter);
        let layout_time = painter.layout_time.get();
        let icon_time = painter.icon_time;
        if self.composition.is_some() {
            self.motion.end();
        }

        let submission_start =
            profile.or_else(|| cfg!(feature = "dwm-profile").then(std::time::Instant::now));
        let elapsed = || {
            submission_start
                .map(|t| t.elapsed().as_micros())
                .unwrap_or_default()
        };
        let draw = elapsed();
        unsafe { self.dc.EndDraw(None, None)? };
        let end = elapsed();
        unsafe { self.swap_chain.Present(0, Default::default()).ok()? };
        let present = elapsed();
        #[cfg(feature = "dwm-profile")]
        {
            self.submission_us = (end - draw, present - end);
        }
        if first_frame {
            unsafe { ctx.dcomp_device.Commit()? };
            self.first_frame = false;
        }
        if profile.is_some() {
            tracing::debug!(
                draw_us = draw,
                layout_us = layout_time.as_micros(),
                icon_us = icon_time.as_micros(),
                end_draw_us = end - draw,
                present_us = present - end,
                commit_us = elapsed() - present,
                "panel first frame"
            );
        }
        Ok(())
    }
}

pub struct FramePainter<'a> {
    profile: Option<std::time::Instant>,
    layout_time: std::cell::Cell<std::time::Duration>,
    icon_time: std::time::Duration,
    layouts: &'a Layouts,
    pub opacity: f32,
    pub motion: &'a mut crate::motion::Motion,
    icons: &'a mut crate::icons::Cache,
    #[cfg(all(feature = "panels-preview", precompiled_logo))]
    fog: &'a panels::Scene,
    dc: &'a ID2D1DeviceContext,
    brush: &'a ID2D1SolidColorBrush,
    pub(crate) ctx: &'a GraphicsContext,
    pub scale: DpiScale,
    pub bounds_dip: DipRect,
}

impl<'a> FramePainter<'a> {
    fn set_color(&self, color: Rgba) {
        unsafe {
            self.brush.SetColor(&D2D1_COLOR_F {
                r: color.r,
                g: color.g,
                b: color.b,
                a: color.a * self.opacity,
            });
        }
    }

    pub fn one_px(&self) -> f32 {
        self.scale.one_px_dip()
    }

    pub fn push_clip(&self, rect: DipRect) {
        let r = to_d2d_rect(rect);
        unsafe {
            self.dc.PushAxisAlignedClip(
                &r,
                windows::Win32::Graphics::Direct2D::D2D1_ANTIALIAS_MODE_PER_PRIMITIVE,
            );
        }
    }

    pub fn pop_clip(&self) {
        unsafe {
            self.dc.PopAxisAlignedClip();
        }
    }

    pub fn fill_rect(&self, rect: DipRect, color: Rgba) {
        if rect.is_empty() || color.a <= 0.0 {
            return;
        }
        self.set_color(color);
        let r = to_d2d_rect(rect);
        unsafe {
            self.dc.FillRectangle(&r, self.brush);
        }
    }

    pub fn fill_rounded_rect(&self, rect: DipRect, radius: f32, color: Rgba) {
        if rect.is_empty() || color.a <= 0.0 {
            return;
        }
        self.set_color(color);
        let rr = D2D1_ROUNDED_RECT {
            rect: to_d2d_rect(rect),
            radiusX: radius,
            radiusY: radius,
        };
        unsafe {
            self.dc.FillRoundedRectangle(&rr, self.brush);
        }
    }

    pub fn stroke_rounded_rect(&self, rect: DipRect, radius: f32, stroke_width: f32, color: Rgba) {
        if rect.is_empty() || color.a <= 0.0 || stroke_width <= 0.0 {
            return;
        }
        let half = stroke_width * 0.5;
        let inset = rect.inset(half, half);
        if inset.is_empty() {
            return;
        }
        self.set_color(color);
        let rr = D2D1_ROUNDED_RECT {
            rect: to_d2d_rect(inset),
            radiusX: (radius - half).max(0.0),
            radiusY: (radius - half).max(0.0),
        };
        unsafe {
            self.dc
                .DrawRoundedRectangle(&rr, self.brush, stroke_width, None);
        }
    }

    pub fn stroke_rounded_rect_dashed(
        &self,
        rect: DipRect,
        radius: f32,
        stroke_width: f32,
        color: Rgba,
    ) {
        if rect.is_empty() || color.a <= 0.0 || stroke_width <= 0.0 {
            return;
        }
        let half = stroke_width * 0.5;
        let inset = rect.inset(half, half);
        if inset.is_empty() {
            return;
        }
        self.set_color(color);
        let rr = D2D1_ROUNDED_RECT {
            rect: to_d2d_rect(inset),
            radiusX: (radius - half).max(0.0),
            radiusY: (radius - half).max(0.0),
        };
        unsafe {
            self.dc
                .DrawRoundedRectangle(&rr, self.brush, stroke_width, &self.ctx.dashed_stroke);
        }
    }

    pub fn draw_line(&self, x1: f32, y1: f32, x2: f32, y2: f32, stroke_width: f32, color: Rgba) {
        if color.a <= 0.0 {
            return;
        }
        self.set_color(color);
        unsafe {
            self.dc.DrawLine(
                Vector2 { x: x1, y: y1 },
                Vector2 { x: x2, y: y2 },
                self.brush,
                stroke_width,
                None,
            );
        }
    }

    pub fn draw_text(
        &self,
        text: &str,
        rect: DipRect,
        style: TextStyle,
        color: Rgba,
        align: TextAlign,
        v_center: bool,
    ) {
        self.draw_text_spec(
            text,
            rect,
            TextDrawSpec {
                style,
                color,
                align,
                v_center,
                tabular: false,
            },
        );
    }

    pub fn draw_text_tabular(
        &self,
        text: &str,
        rect: DipRect,
        style: TextStyle,
        color: Rgba,
        align: TextAlign,
        v_center: bool,
    ) {
        self.draw_text_spec(
            text,
            rect,
            TextDrawSpec {
                style,
                color,
                align,
                v_center,
                tabular: true,
            },
        );
    }

    fn draw_text_spec(&self, text: &str, rect: DipRect, spec: TextDrawSpec) {
        if text.is_empty() || rect.is_empty() || spec.color.a <= 0.0 {
            return;
        }
        let key = LayoutKey {
            label: text.to_owned(),
            width: rect.w.to_bits(),
            height: rect.h.to_bits(),
            style: spec.style,
            align: spec.align,
            center: spec.v_center,
            tabular: spec.tabular,
        };
        let mut cache = self.layouts.borrow_mut();
        let layout = if let Some(layout) = cache.get(&key) {
            layout
        } else {
            let started = self.profile.map(|_| std::time::Instant::now());
            let wide: Vec<u16> = text.encode_utf16().collect();
            let format = self.ctx.text_format(spec.style);
            let Ok(layout) = (unsafe {
                self.ctx.dwrite_factory.CreateTextLayout(
                    &wide,
                    format,
                    rect.w.max(1.0),
                    rect.h.max(1.0),
                )
            }) else {
                return;
            };
            unsafe {
                let _ = layout.SetTextAlignment(match spec.align {
                    TextAlign::Left => DWRITE_TEXT_ALIGNMENT_LEADING,
                    TextAlign::Center => DWRITE_TEXT_ALIGNMENT_CENTER,
                    TextAlign::Right => DWRITE_TEXT_ALIGNMENT_TRAILING,
                });
                let _ = layout.SetParagraphAlignment(if spec.v_center {
                    DWRITE_PARAGRAPH_ALIGNMENT_CENTER
                } else {
                    DWRITE_PARAGRAPH_ALIGNMENT_NEAR
                });
                let _ = layout.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP);
                if spec.tabular {
                    let _ = layout.SetTypography(
                        &self.ctx.tabular_typography,
                        DWRITE_TEXT_RANGE {
                            startPosition: 0,
                            length: wide.len() as u32,
                        },
                    );
                }
            }
            if let Some(t) = started {
                self.layout_time.set(self.layout_time.get() + t.elapsed());
            }
            if cache.len() >= 512 {
                cache.clear();
            }
            cache.entry(key).or_insert(layout)
        };
        unsafe {
            self.set_color(spec.color);
            self.dc.DrawTextLayout(
                Vector2 {
                    x: rect.x,
                    y: rect.y,
                },
                layout,
                self.brush,
                D2D1_DRAW_TEXT_OPTIONS_CLIP | D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT,
            );
        }
    }

    pub fn measure_text_width(&self, text: &str, style: TextStyle, max_width: f32) -> f32 {
        self.ctx.measure_text_width(text, style, max_width)
    }

    pub fn switch(&mut self, pal: &Palette, r: DipRect, on: bool, key: usize) {
        use crate::layout_box::controls::SWITCH_INSET;
        let diameter = r.h - 2. * SWITCH_INSET;
        let knob = self.motion.rect(
            crate::motion::Track::Toggle(key),
            DipRect::new(
                if on {
                    r.right() - diameter - SWITCH_INSET
                } else {
                    r.x + SWITCH_INSET
                },
                r.y + SWITCH_INSET,
                diameter,
                diameter,
            ),
        );
        let t = ((knob.x - r.x - SWITCH_INSET) / (r.w - r.h).max(1.)).clamp(0., 1.);
        #[cfg(not(feature = "paper-ui"))]
        let (track, thumb) = (
            pal.ink_secondary.with_alpha(0.58).mix(pal.accent, t),
            Rgba::from_hex(0xffffff, 1.),
        );
        #[cfg(feature = "panels-preview")]
        let (track, thumb) = (pal.border_strong.mix(pal.accent, t), pal.hud_bg_solid);
        #[cfg(all(feature = "paper-ui", not(feature = "panels-preview")))]
        let (track, thumb) = {
            use crate::paper::{tokens, windows::rgba};
            let color = |pair| rgba(pair, pal.mode);
            (
                color(tokens::BORDER).mix(color(tokens::SWITCH_TRACK), t),
                color(tokens::SURFACE).mix(color(tokens::SWITCH_KNOB), t),
            )
        };
        self.fill_rounded_rect(r, r.h / 2., track);
        self.fill_rounded_rect(knob, diameter / 2., thumb);
    }
    fn bitmap_icon(&mut self, id: u64, rect: DipRect) -> bool {
        let Some(bitmap) = self.icons.entry(id).or_insert_with(|| {
            let started = self.profile.map(|_| std::time::Instant::now());
            let bitmap = crate::icons::bitmap(self.dc, id);
            if let Some(t) = started {
                self.icon_time += t.elapsed();
            }
            bitmap
        }) else {
            return false;
        };
        unsafe {
            self.dc.DrawBitmap(
                &*bitmap,
                Some(&to_d2d_rect(rect)),
                self.opacity,
                windows::Win32::Graphics::Direct2D::D2D1_INTERPOLATION_MODE_LINEAR,
                None,
                None,
            );
        }
        true
    }
    pub fn app_icon(&mut self, id: u64, name: &str, r: DipRect, pal: &Palette) {
        if self.bitmap_icon(id, r) {
            return;
        }
        self.fill_rounded_rect(r, r.w * 0.28, pal.accent_soft);
        self.draw_text(
            &name
                .chars()
                .next()
                .unwrap_or('?')
                .to_uppercase()
                .to_string(),
            r,
            TextStyle::SmallMedium,
            pal.accent,
            TextAlign::Center,
            true,
        );
    }
    #[cfg(not(feature = "panels-preview"))]
    pub fn draw_paneset_mark(&mut self, origin_x: f32, origin_y: f32, size: f32, color: Rgba) {
        if self.bitmap_icon(0, DipRect::new(origin_x, origin_y, size, size)) {
            return;
        }
        let s = size / 24.0;
        let left = DipRect::new(
            origin_x + 2.25 * s,
            origin_y + 3.25 * s,
            10.25 * s,
            17.5 * s,
        );
        let top_r = DipRect::new(origin_x + 14.75 * s, origin_y + 3.25 * s, 7.0 * s, 7.75 * s);
        let bot_r = DipRect::new(origin_x + 14.75 * s, origin_y + 13.0 * s, 7.0 * s, 7.75 * s);

        self.fill_rounded_rect(left, 2.2 * s, color.with_alpha(0.95));
        self.fill_rounded_rect(top_r, 1.8 * s, color.with_alpha(0.18));
        self.stroke_rounded_rect(top_r, 1.8 * s, (1.6 * s).max(self.one_px()), color);
        self.stroke_rounded_rect(bot_r, 1.8 * s, (1.6 * s).max(self.one_px()), color);
    }

    #[cfg(not(feature = "panels-preview"))]
    pub fn draw_layout_glyph(&self, rect: DipRect, kind: ArrangementKind, color: Rgba) {
        let sw = self.one_px().max(1.2);
        let gap = 2.0;
        match kind {
            ArrangementKind::Automatic => {
                let w = (rect.w - gap) * 0.5;
                let a = DipRect::new(rect.x, rect.y, w, rect.h);
                let b = DipRect::new(rect.x + w + gap, rect.y, w, rect.h);
                self.fill_rounded_rect(a, 1.8, color.with_alpha(0.28));
                self.stroke_rounded_rect(a, 1.8, sw, color);
                self.stroke_rounded_rect(b, 1.8, sw, color);
            }
            ArrangementKind::Columns => {
                let w = (rect.w - gap * 2.0) / 3.0;
                for i in 0..3 {
                    let r = DipRect::new(rect.x + i as f32 * (w + gap), rect.y, w, rect.h);
                    self.stroke_rounded_rect(r, 1.5, sw, color);
                }
            }
            ArrangementKind::MainAndOthers => {
                let w1 = (rect.w - gap) * 0.60;
                let w2 = rect.w - gap - w1;
                let h2 = (rect.h - gap) * 0.5;
                let main = DipRect::new(rect.x, rect.y, w1, rect.h);
                let s1 = DipRect::new(rect.x + w1 + gap, rect.y, w2, h2);
                let s2 = DipRect::new(rect.x + w1 + gap, rect.y + h2 + gap, w2, h2);
                self.fill_rounded_rect(main, 1.6, color.with_alpha(0.25));
                self.stroke_rounded_rect(main, 1.6, sw, color);
                self.stroke_rounded_rect(s1, 1.4, sw, color);
                self.stroke_rounded_rect(s2, 1.4, sw, color);
            }
            ArrangementKind::Grid => {
                let w = (rect.w - gap) * 0.5;
                let h = (rect.h - gap) * 0.5;
                for r in 0..2 {
                    for c in 0..2 {
                        let cell = DipRect::new(
                            rect.x + c as f32 * (w + gap),
                            rect.y + r as f32 * (h + gap),
                            w,
                            h,
                        );
                        self.stroke_rounded_rect(cell, 1.4, sw, color);
                    }
                }
            }
        }
    }

    pub fn draw_drag_template_glyph(&self, rect: DipRect, template: ZoneTemplate, color: Rgba) {
        let sw = self.one_px().max(1.1);
        let gap = 2.0;
        let fill = color.with_alpha(0.18);
        match template {
            ZoneTemplate::TwoColumns => {
                let w = (rect.w - gap) * 0.5;
                for i in 0..2 {
                    let r = DipRect::new(rect.x + i as f32 * (w + gap), rect.y, w, rect.h);
                    self.fill_rounded_rect(r, 1.8, fill);
                    self.stroke_rounded_rect(r, 1.8, sw, color);
                }
            }
            ZoneTemplate::ThreeColumns => {
                let w = (rect.w - gap * 2.0) / 3.0;
                for i in 0..3 {
                    let r = DipRect::new(rect.x + i as f32 * (w + gap), rect.y, w, rect.h);
                    self.fill_rounded_rect(r, 1.5, fill);
                    self.stroke_rounded_rect(r, 1.5, sw, color);
                }
            }
            ZoneTemplate::MainAndSide => {
                let w1 = (rect.w - gap) * 0.66;
                let w2 = rect.w - gap - w1;
                let a = DipRect::new(rect.x, rect.y, w1, rect.h);
                let b = DipRect::new(rect.x + w1 + gap, rect.y, w2, rect.h);
                self.fill_rounded_rect(a, 1.8, color.with_alpha(0.30));
                self.stroke_rounded_rect(a, 1.8, sw, color);
                self.fill_rounded_rect(b, 1.8, fill);
                self.stroke_rounded_rect(b, 1.8, sw, color);
            }
            ZoneTemplate::SideAndMain => {
                let w1 = (rect.w - gap) * 0.34;
                let w2 = rect.w - gap - w1;
                let a = DipRect::new(rect.x, rect.y, w1, rect.h);
                let b = DipRect::new(rect.x + w1 + gap, rect.y, w2, rect.h);
                self.fill_rounded_rect(a, 1.8, fill);
                self.stroke_rounded_rect(a, 1.8, sw, color);
                self.fill_rounded_rect(b, 1.8, color.with_alpha(0.30));
                self.stroke_rounded_rect(b, 1.8, sw, color);
            }
            ZoneTemplate::TwoRows => {
                let h = (rect.h - gap) * 0.5;
                for i in 0..2 {
                    let r = DipRect::new(rect.x, rect.y + i as f32 * (h + gap), rect.w, h);
                    self.fill_rounded_rect(r, 1.8, fill);
                    self.stroke_rounded_rect(r, 1.8, sw, color);
                }
            }
            ZoneTemplate::Grid => {
                let w = (rect.w - gap) * 0.5;
                let h = (rect.h - gap) * 0.5;
                for r in 0..2 {
                    for c in 0..2 {
                        let cell = DipRect::new(
                            rect.x + c as f32 * (w + gap),
                            rect.y + r as f32 * (h + gap),
                            w,
                            h,
                        );
                        self.fill_rounded_rect(cell, 1.4, fill);
                        self.stroke_rounded_rect(cell, 1.4, sw, color);
                    }
                }
            }
        }
    }

    pub fn draw_line_round(
        &self,
        x1: f32,
        y1: f32,
        x2: f32,
        y2: f32,
        stroke_width: f32,
        color: Rgba,
    ) {
        if color.a <= 0.0 {
            return;
        }
        self.set_color(color);
        unsafe {
            self.dc.DrawLine(
                Vector2 { x: x1, y: y1 },
                Vector2 { x: x2, y: y2 },
                self.brush,
                stroke_width,
                &self.ctx.round_stroke,
            );
        }
    }

    pub fn stroke_circle(&self, cx: f32, cy: f32, radius: f32, stroke_width: f32, color: Rgba) {
        if color.a <= 0.0 || radius <= 0.0 {
            return;
        }
        self.set_color(color);
        let ellipse = D2D1_ELLIPSE {
            point: Vector2 { x: cx, y: cy },
            radiusX: radius,
            radiusY: radius,
        };
        unsafe {
            self.dc
                .DrawEllipse(&ellipse, self.brush, stroke_width, None);
        }
    }

    pub fn fill_top_rounded_rect(&self, rect: DipRect, radius: f32, color: Rgba) {
        if rect.is_empty() || color.a <= 0.0 {
            return;
        }
        self.push_clip(rect);
        let extended = DipRect::new(rect.x, rect.y, rect.w, rect.h + radius + 2.0);
        self.fill_rounded_rect(extended, radius, color);
        self.pop_clip();
    }

    pub fn panel_background(&self, rect: DipRect, radius: f32, color: Rgba) {
        use windows::Win32::Graphics::Direct2D::D2D1_PRIMITIVE_BLEND_COPY;
        let mode = unsafe { self.dc.GetPrimitiveBlend() };
        if color.a < 1. {
            unsafe {
                self.dc.SetPrimitiveBlend(D2D1_PRIMITIVE_BLEND_COPY);
            }
        }
        if radius > 0. {
            self.fill_bottom_rounded_rect(rect, radius, color);
        } else {
            self.fill_rect(rect, color);
        }
        if color.a < 1. {
            unsafe {
                self.dc.SetPrimitiveBlend(mode);
            }
        }
    }
    pub fn fill_bottom_rounded_rect(&self, rect: DipRect, radius: f32, color: Rgba) {
        if rect.is_empty() || color.a <= 0.0 {
            return;
        }
        self.push_clip(rect);
        let extended = DipRect::new(rect.x, rect.y - radius - 2.0, rect.w, rect.h + radius + 2.0);
        self.fill_rounded_rect(extended, radius, color);
        self.pop_clip();
    }

    pub fn draw_icon_search(&self, rect: DipRect, color: Rgba) {
        let s = rect.w.min(rect.h);
        let cx = rect.x + rect.w * 0.44;
        let cy = rect.y + rect.h * 0.44;
        let r = (s * 0.27).max(2.5);
        let sw = (s * 0.11).max(self.one_px() * 1.4);
        self.stroke_circle(cx, cy, r, sw, color);
        let d = r * 0.72;
        self.draw_line_round(
            cx + d,
            cy + d,
            cx + r + s * 0.18,
            cy + r + s * 0.18,
            sw,
            color,
        );
    }

    pub fn draw_icon_settings(&self, rect: DipRect, color: Rgba) {
        let s = rect.w.min(rect.h);
        let cx = rect.x + rect.w * 0.5;
        let cy = rect.y + rect.h * 0.5;
        let sw = (s * 0.095).max(self.one_px() * 1.3);
        let r_inner = s * 0.16;
        let r_outer = s * 0.34;
        let r_tip = s * 0.43;
        self.stroke_circle(cx, cy, r_inner, sw, color);
        self.stroke_circle(cx, cy, r_outer, sw, color);
        for i in 0..6 {
            let ang = (i as f32) * (std::f32::consts::PI / 3.0);
            let (sin_a, cos_a) = ang.sin_cos();
            self.draw_line_round(
                cx + cos_a * r_outer,
                cy + sin_a * r_outer,
                cx + cos_a * r_tip,
                cy + sin_a * r_tip,
                sw * 1.15,
                color,
            );
        }
    }

    pub fn draw_icon_close(&self, rect: DipRect, color: Rgba) {
        let s = rect.w.min(rect.h);
        let cx = rect.x + rect.w * 0.5;
        let cy = rect.y + rect.h * 0.5;
        let r = s * 0.28;
        let sw = (s * 0.11).max(self.one_px() * 1.35);
        self.draw_line_round(cx - r, cy - r, cx + r, cy + r, sw, color);
        self.draw_line_round(cx + r, cy - r, cx - r, cy + r, sw, color);
    }

    pub fn draw_icon_chevron(&self, rect: DipRect, up: bool, color: Rgba) {
        let s = rect.w.min(rect.h);
        let cx = rect.x + rect.w * 0.5;
        let cy = rect.y + rect.h * 0.5;
        let dx = s * 0.26;
        let dy = s * 0.15;
        let sw = (s * 0.11).max(self.one_px() * 1.3);
        let (y_mid, y_edge) = if up {
            (cy - dy, cy + dy)
        } else {
            (cy + dy, cy - dy)
        };
        self.draw_line_round(cx - dx, y_edge, cx, y_mid, sw, color);
        self.draw_line_round(cx, y_mid, cx + dx, y_edge, sw, color);
    }

    pub fn draw_icon_swap(&self, rect: DipRect, color: Rgba) {
        let s = rect.w.min(rect.h);
        let cx = rect.x + rect.w * 0.5;
        let cy = rect.y + rect.h * 0.5;
        let hx = s * 0.34;
        let y_top = cy - s * 0.18;
        let y_bot = cy + s * 0.18;
        let ah = s * 0.16;
        let sw = (s * 0.10).max(self.one_px() * 1.25);
        self.draw_line_round(cx - hx, y_top, cx + hx, y_top, sw, color);
        self.draw_line_round(cx + hx - ah, y_top - ah, cx + hx, y_top, sw, color);
        self.draw_line_round(cx + hx - ah, y_top + ah, cx + hx, y_top, sw, color);
        self.draw_line_round(cx + hx, y_bot, cx - hx, y_bot, sw, color);
        self.draw_line_round(cx - hx + ah, y_bot - ah, cx - hx, y_bot, sw, color);
        self.draw_line_round(cx - hx + ah, y_bot + ah, cx - hx, y_bot, sw, color);
    }

    pub fn draw_icon_undo(&self, rect: DipRect, color: Rgba) {
        let s = rect.w.min(rect.h);
        let cx = rect.x + rect.w * 0.5;
        let cy = rect.y + rect.h * 0.5;
        let sw = (s * 0.105).max(self.one_px() * 1.3);
        let x_l = cx - s * 0.30;
        let x_r = cx + s * 0.28;
        let y_top = cy - s * 0.16;
        let y_bot = cy + s * 0.22;
        let ah = s * 0.17;
        self.draw_line_round(x_l, y_top, x_r, y_top, sw, color);
        self.draw_line_round(x_r, y_top, x_r, y_bot, sw, color);
        self.draw_line_round(x_r, y_bot, cx - s * 0.08, y_bot, sw, color);
        self.draw_line_round(x_l + ah, y_top - ah, x_l, y_top, sw, color);
        self.draw_line_round(x_l + ah, y_top + ah, x_l, y_top, sw, color);
    }

    pub fn draw_icon_link(&self, rect: DipRect, color: Rgba) {
        let s = rect.w.min(rect.h);
        let cy = rect.y + rect.h * 0.5;
        let sw = (s * 0.10).max(self.one_px() * 1.2);
        let box_w = s * 0.42;
        let box_h = s * 0.30;
        let r1 = DipRect::new(rect.x + s * 0.10, cy - box_h * 0.5, box_w, box_h);
        let r2 = DipRect::new(
            rect.right() - s * 0.10 - box_w,
            cy - box_h * 0.5,
            box_w,
            box_h,
        );
        self.stroke_rounded_rect(r1, box_h * 0.5, sw, color);
        self.stroke_rounded_rect(r2, box_h * 0.5, sw, color);
        self.draw_line_round(
            rect.x + rect.w * 0.38,
            cy,
            rect.x + rect.w * 0.62,
            cy,
            sw,
            color,
        );
    }

    pub fn draw_window_shell(&self, palette: &Palette, backdrop: BackdropKind, radius: f32) {
        let fill = palette.hud_fill(backdrop);
        self.stroke_rounded_rect(self.bounds_dip, radius, self.one_px(), palette.shell_shadow);
        let shell = self
            .bounds_dip
            .inset(self.one_px() * 0.5, self.one_px() * 0.5);
        self.fill_rounded_rect(shell, radius, fill);
        self.stroke_rounded_rect(shell, radius, self.one_px(), palette.border_strong);
        let inner_rim = shell.inset(self.one_px(), self.one_px());
        self.draw_line(
            inner_rim.x + radius,
            inner_rim.y + self.one_px() * 0.5,
            inner_rim.right() - radius,
            inner_rim.y + self.one_px() * 0.5,
            self.one_px(),
            palette.rim,
        );
    }
}

struct TextDrawSpec {
    style: TextStyle,
    color: Rgba,
    align: TextAlign,
    v_center: bool,
    tabular: bool,
}

fn to_d2d_rect(r: DipRect) -> D2D_RECT_F {
    D2D_RECT_F {
        left: r.x,
        top: r.y,
        right: r.right(),
        bottom: r.bottom(),
    }
}

fn create_d3d11_device(drivers: &[D3D_DRIVER_TYPE]) -> WinResult<ID3D11Device> {
    let levels = [
        D3D_FEATURE_LEVEL_11_1,
        D3D_FEATURE_LEVEL_11_0,
        D3D_FEATURE_LEVEL_10_1,
        D3D_FEATURE_LEVEL_10_0,
    ];
    for &driver in drivers {
        let mut device: Option<ID3D11Device> = None;
        let res = unsafe {
            D3D11CreateDevice(
                None,
                driver,
                HMODULE::default(),
                D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                Some(&levels),
                D3D11_SDK_VERSION,
                Some(&mut device),
                None,
                None,
            )
        };
        if res.is_ok()
            && let Some(dev) = device
        {
            tracing::info!(?driver, "D3D11 device");
            return Ok(dev);
        }
    }
    Err(windows::core::Error::from_hresult(windows::core::HRESULT(
        0x80004005u32 as i32,
    )))
}

fn create_text_format(
    factory: &IDWriteFactory,
    family: PCWSTR,
    weight: windows::Win32::Graphics::DirectWrite::DWRITE_FONT_WEIGHT,
    size: f32,
    ellipsis: bool,
) -> WinResult<IDWriteTextFormat> {
    let fmt = unsafe {
        factory.CreateTextFormat(
            family,
            None,
            weight,
            DWRITE_FONT_STYLE_NORMAL,
            DWRITE_FONT_STRETCH_NORMAL,
            size,
            w!("zh-CN"),
        )
    }?;
    if ellipsis {
        let sign = unsafe { factory.CreateEllipsisTrimmingSign(&fmt) }?;
        let trimming = DWRITE_TRIMMING {
            granularity: DWRITE_TRIMMING_GRANULARITY_CHARACTER,
            delimiter: 0,
            delimiterCount: 0,
        };
        unsafe {
            fmt.SetTrimming(&trimming, &sign)?;
        }
    }
    Ok(fmt)
}

#[repr(C)]
struct RtlOsVersionInfoW {
    dw_os_version_info_size: u32,
    dw_major_version: u32,
    dw_minor_version: u32,
    dw_build_number: u32,
    dw_platform_id: u32,
    sz_csd_version: [u16; 128],
}

type RtlGetVersionFn = unsafe extern "system" fn(*mut RtlOsVersionInfoW) -> i32;

pub fn query_os_build() -> u32 {
    let Ok(module) = (unsafe { GetModuleHandleW(w!("ntdll.dll")) }) else {
        return 19045;
    };
    let Some(proc) = (unsafe { GetProcAddress(module, PCSTR(c"RtlGetVersion".as_ptr().cast())) })
    else {
        return 19045;
    };
    let func: RtlGetVersionFn = unsafe { std::mem::transmute(proc) };
    let mut info = RtlOsVersionInfoW {
        dw_os_version_info_size: size_of::<RtlOsVersionInfoW>() as u32,
        dw_major_version: 0,
        dw_minor_version: 0,
        dw_build_number: 0,
        dw_platform_id: 0,
        sz_csd_version: [0u16; 128],
    };
    if unsafe { func(&mut info) } == 0 && info.dw_build_number > 0 {
        info.dw_build_number
    } else {
        19045
    }
}

fn read_personalize_dword(value_name: PCWSTR) -> Option<u32> {
    let mut data: u32 = 0;
    let mut size: u32 = size_of::<u32>() as u32;
    let status = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"),
            value_name,
            RRF_RT_REG_DWORD,
            None,
            Some((&mut data as *mut u32).cast::<c_void>()),
            Some(&mut size),
        )
    };
    if status.is_ok() { Some(data) } else { None }
}

pub fn query_system_theme() -> ThemeMode {
    match read_personalize_dword(w!("AppsUseLightTheme")) {
        Some(1) => ThemeMode::Light,
        _ => ThemeMode::Dark,
    }
}

pub fn query_taskbar_light_theme() -> bool {
    matches!(read_personalize_dword(w!("SystemUsesLightTheme")), Some(1))
}

pub fn query_reduced_transparency() -> bool {
    if matches!(read_personalize_dword(w!("EnableTransparency")), Some(0)) {
        return true;
    }
    let mut hc = HIGHCONTRASTW {
        cbSize: size_of::<HIGHCONTRASTW>() as u32,
        dwFlags: Default::default(),
        lpszDefaultScheme: windows::core::PWSTR::null(),
    };
    let ok = unsafe {
        SystemParametersInfoW(
            SPI_GETHIGHCONTRAST,
            hc.cbSize,
            Some((&mut hc as *mut HIGHCONTRASTW).cast::<c_void>()),
            Default::default(),
        )
    };
    ok.is_ok() && (hc.dwFlags.0 & 1) != 0
}

pub fn resolve_backdrop() -> BackdropKind {
    backdrop_for_os_build(query_os_build(), query_reduced_transparency())
}

#[repr(C)]
struct AccentPolicy {
    accent_state: u32,
    accent_flags: u32,
    gradient_color: u32,
    animation_id: u32,
}

#[repr(C)]
struct WindowCompositionAttribData {
    attrib: u32,
    pv_data: *mut c_void,
    cb_data: usize,
}

type SetWindowCompositionAttributeFn =
    unsafe extern "system" fn(HWND, *mut WindowCompositionAttribData) -> BOOL;

const WCA_ACCENT_POLICY: u32 = 19;
const ACCENT_DISABLED: u32 = 0;

fn set_win10_accent(hwnd: HWND, state: u32, abgr_tint: u32) -> bool {
    let Ok(module) = (unsafe { GetModuleHandleW(w!("user32.dll")) }) else {
        return false;
    };
    let Some(proc) = (unsafe {
        GetProcAddress(
            module,
            PCSTR(c"SetWindowCompositionAttribute".as_ptr().cast()),
        )
    }) else {
        return false;
    };
    let func: SetWindowCompositionAttributeFn = unsafe { std::mem::transmute(proc) };
    let mut policy = AccentPolicy {
        accent_state: state,
        accent_flags: 0,
        gradient_color: abgr_tint,
        animation_id: 0,
    };
    let mut data = WindowCompositionAttribData {
        attrib: WCA_ACCENT_POLICY,
        pv_data: (&mut policy as *mut AccentPolicy).cast::<c_void>(),
        cb_data: size_of::<AccentPolicy>(),
    };
    unsafe { func(hwnd, &mut data).as_bool() }
}

/// Applies OS-build-aware backdrop styling to a HUD or popover HWND and returns the
/// effective backdrop kind (falling back cleanly to `SolidFallback` if the OS declines).
pub fn apply_window_backdrop(hwnd: HWND, mode: ThemeMode, requested: BackdropKind) -> BackdropKind {
    let dark: i32 = i32::from(mode == ThemeMode::Dark);
    unsafe {
        let _ = DwmSetWindowAttribute(
            hwnd,
            DWMWA_USE_IMMERSIVE_DARK_MODE,
            (&dark as *const i32).cast::<c_void>(),
            size_of::<i32>() as u32,
        );
    }

    let margins = MARGINS {
        cxLeftWidth: -1,
        cxRightWidth: -1,
        cyTopHeight: -1,
        cyBottomHeight: -1,
    };
    unsafe {
        let _ = DwmExtendFrameIntoClientArea(hwnd, &margins);
    }

    match requested {
        BackdropKind::Win11MicaAlt | BackdropKind::Win11Acrylic => {
            let corner = DWMWCP_ROUND;
            unsafe {
                let _ = DwmSetWindowAttribute(
                    hwnd,
                    DWMWA_WINDOW_CORNER_PREFERENCE,
                    &corner as *const _ as *const c_void,
                    size_of::<windows::Win32::Graphics::Dwm::DWM_WINDOW_CORNER_PREFERENCE>() as u32,
                );
            }
            let primary_kind: DWM_SYSTEMBACKDROP_TYPE = if requested == BackdropKind::Win11MicaAlt {
                DWMSBT_TABBEDWINDOW
            } else {
                DWMSBT_TRANSIENTWINDOW
            };
            let ok = unsafe {
                DwmSetWindowAttribute(
                    hwnd,
                    DWMWA_SYSTEMBACKDROP_TYPE,
                    (&primary_kind as *const DWM_SYSTEMBACKDROP_TYPE).cast::<c_void>(),
                    size_of::<DWM_SYSTEMBACKDROP_TYPE>() as u32,
                )
            };
            if ok.is_ok() {
                requested
            } else {
                BackdropKind::SolidFallback
            }
        }
        BackdropKind::Win10DComp => {
            // Keep Win10 Accent disabled so DirectComposition renders anti-aliased rounded
            // corners directly without DWM synchronous Acrylic drag lag.
            let _ = set_win10_accent(hwnd, ACCENT_DISABLED, 0);
            BackdropKind::Win10DComp
        }
        BackdropKind::SolidFallback => {
            let _ = set_win10_accent(hwnd, ACCENT_DISABLED, 0);
            BackdropKind::SolidFallback
        }
    }
}

/// Renders the 1+2 optical geometric PaneSet mark into a 32-bit ARGB Win32 `HICON`
/// sized for the notification area so no external `.ico` asset is needed.
pub fn create_tray_icon(light_taskbar: bool, size_px: i32) -> Option<HICON> {
    #[cfg(feature = "panels-preview")]
    if let Some(icon) = panels::tray_icon(light_taskbar, size_px.clamp(16, 64)) {
        return Some(icon);
    }
    if let Some(icon) = crate::icons::logo(size_px.clamp(16, 64)) {
        return Some(icon);
    }
    let size = size_px.clamp(16, 64);
    let mut pixels = vec![0u32; (size * size) as usize];

    let (r, g, b): (u8, u8, u8) = if light_taskbar {
        (0x0D, 0x7A, 0x67)
    } else {
        (0x38, 0xD3, 0x9F)
    };

    let premul = |alpha: f32| -> u32 {
        let a = (alpha.clamp(0.0, 1.0) * 255.0).round() as u32;
        let pr = ((r as u32) * a / 255) & 0xFF;
        let pg = ((g as u32) * a / 255) & 0xFF;
        let pb = ((b as u32) * a / 255) & 0xFF;
        (a << 24) | (pr << 16) | (pg << 8) | pb
    };

    let s = size as f32 / 24.0;
    let fill_box = |buf: &mut [u32], x0: f32, y0: f32, w: f32, h: f32, color: u32| {
        let ix0 = (x0 * s).floor().max(0.0) as i32;
        let iy0 = (y0 * s).floor().max(0.0) as i32;
        let ix1 = ((x0 + w) * s).ceil().min(size as f32) as i32;
        let iy1 = ((y0 + h) * s).ceil().min(size as f32) as i32;
        for y in iy0..iy1 {
            for x in ix0..ix1 {
                buf[(y * size + x) as usize] = color;
            }
        }
    };
    let stroke_box =
        |buf: &mut [u32], x0: f32, y0: f32, w: f32, h: f32, stroke: i32, color: u32| {
            let ix0 = (x0 * s).floor().max(0.0) as i32;
            let iy0 = (y0 * s).floor().max(0.0) as i32;
            let ix1 = ((x0 + w) * s).ceil().min(size as f32) as i32;
            let iy1 = ((y0 + h) * s).ceil().min(size as f32) as i32;
            for y in iy0..iy1 {
                for x in ix0..ix1 {
                    let on_edge = x - ix0 < stroke
                        || ix1 - 1 - x < stroke
                        || y - iy0 < stroke
                        || iy1 - 1 - y < stroke;
                    if on_edge {
                        buf[(y * size + x) as usize] = color;
                    }
                }
            }
        };

    let stroke = (1.6 * s).round().max(1.0) as i32;
    fill_box(&mut pixels, 2.25, 3.25, 10.25, 17.5, premul(0.96));
    fill_box(&mut pixels, 14.75, 3.25, 7.0, 7.75, premul(0.24));
    stroke_box(&mut pixels, 14.75, 3.25, 7.0, 7.75, stroke, premul(0.96));
    stroke_box(&mut pixels, 14.75, 13.0, 7.0, 7.75, stroke, premul(0.96));

    crate::icons::icon_from_pixels(
        size,
        &pixels
            .into_iter()
            .flat_map(u32::to_le_bytes)
            .collect::<Vec<_>>(),
    )
}

pub fn rect_to_protocol(r: RECT) -> paneset_protocol::Rect {
    paneset_protocol::Rect::new(r.left, r.top, r.right - r.left, r.bottom - r.top)
}

pub fn is_valid_hwnd(hwnd: HWND) -> bool {
    !hwnd.0.is_null()
}

#[cfg(test)]
mod tests {
    use super::*;
    use windows::Win32::UI::WindowsAndMessaging::DestroyIcon;

    #[test]
    fn graphics_context_os_build_and_tray_icon_initialize() {
        assert!(query_os_build() >= 10240);
        let ctx = GraphicsContext::warp().expect("Direct2D/DirectComposition WARP init");
        assert!(ctx.measure_text_width("PaneSet", TextStyle::Brand, 200.0) > 10.0);
        ctx.trim();

        let icon = create_tray_icon(false, 16).expect("tray icon");
        assert!(!icon.0.is_null());
        unsafe {
            let _ = DestroyIcon(icon);
        }
    }
}
