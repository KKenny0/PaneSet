use super::{DipRect, FramePainter, Rgba, Vector2};
use crate::panels::corner;
use crate::panels::joint::{Axis, Command, Point, Relation, joint};
use crate::panels::paneset_tokens::radius::RADIUS_PANEL;
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_BEZIER_SEGMENT, D2D1_FIGURE_BEGIN_FILLED, D2D1_FIGURE_END_CLOSED,
};

impl FramePainter<'_> {
    pub(crate) fn panel_layer(&self, fill: Rgba, paint: impl FnOnce()) {
        if fill.a >= 1. {
            paint();
            return;
        }
        // 相邻面板和连接处共用一次透明度，避免窗口底色在重叠处加深。
        use windows::Win32::Graphics::Direct2D::D2D1_PRIMITIVE_BLEND_COPY;
        let blend = unsafe { self.dc.GetPrimitiveBlend() };
        unsafe { self.dc.SetPrimitiveBlend(D2D1_PRIMITIVE_BLEND_COPY) };
        paint();
        unsafe { self.dc.SetPrimitiveBlend(blend) };
    }

    pub fn panel_joint(&self, first: DipRect, second: DipRect, relation: Relation, color: Rgba) {
        self.panel_joint_at(first, second, relation, color, 0.);
    }

    pub fn panel_joint_at(
        &self,
        first: DipRect,
        second: DipRect,
        relation: Relation,
        color: Rgba,
        progress: f32,
    ) {
        let x = first.x.max(second.x);
        let y = first.y.max(second.y);
        let width = first.right().min(second.right()) - x;
        let height = first.bottom().min(second.bottom()) - y;
        let (axis, span, gap, left, top) = if width > 0. && second.y >= first.bottom() {
            (
                Axis::Vertical,
                width,
                second.y - first.bottom(),
                x,
                first.bottom(),
            )
        } else if height > 0. && second.x >= first.right() {
            (
                Axis::Horizontal,
                height,
                second.x - first.right(),
                first.right(),
                y,
            )
        } else {
            return;
        };
        let Some(shape) = joint(axis, relation, span.into(), RADIUS_PANEL, progress.into()) else {
            return;
        };
        if shape.path.is_empty() || gap < self.one_px() * 0.5 {
            return;
        }
        let stretch = gap / shape.gap as f32;
        let point = |[u, v]: Point| {
            let (sx, sy) = if axis == Axis::Horizontal {
                (stretch, 1.)
            } else {
                (1., stretch)
            };
            Vector2 {
                x: left + u as f32 * sx,
                y: top + v as f32 * sy,
            }
        };
        unsafe {
            let Ok(path) = self.ctx._d2d_factory.CreatePathGeometry() else {
                return;
            };
            let Ok(sink) = path.Open() else {
                return;
            };
            for cmd in shape.path {
                match cmd {
                    Command::Move(p) => sink.BeginFigure(point(p), D2D1_FIGURE_BEGIN_FILLED),
                    Command::Line(p) => sink.AddLine(point(p)),
                    Command::Cubic(a, b, c) => sink.AddBezier(&D2D1_BEZIER_SEGMENT {
                        point1: point(a),
                        point2: point(b),
                        point3: point(c),
                    }),
                    Command::Close => sink.EndFigure(D2D1_FIGURE_END_CLOSED),
                }
            }
            if sink.Close().is_ok() {
                self.set_color(color);
                self.dc.FillGeometry(&path, self.brush, None);
            }
        }
    }
}

impl FramePainter<'_> {
    pub fn draw_paneset_mark(&mut self, x: f32, y: f32, size: f32, color: Rgba) {
        use windows::Win32::Graphics::Direct2D::D2D1_QUADRATIC_BEZIER_SEGMENT;
        let pt = |u: f32, v: f32| Vector2 {
            x: x + u * size / 24.,
            y: y + v * size / 24.,
        };
        unsafe {
            let Ok(path) = self.ctx._d2d_factory.CreatePathGeometry() else {
                return;
            };
            let Ok(sink) = path.Open() else {
                return;
            };
            let q = |x, y, a, b| {
                sink.AddQuadraticBezier(&D2D1_QUADRATIC_BEZIER_SEGMENT {
                    point1: pt(x, y),
                    point2: pt(a, b),
                })
            };
            sink.BeginFigure(pt(1., 11.), D2D1_FIGURE_BEGIN_FILLED);
            q(1., 8., 4., 8.);
            sink.AddLine(pt(8., 8.));
            sink.AddBezier(&D2D1_BEZIER_SEGMENT {
                point1: pt(10., 8.),
                point2: pt(10., 10.5),
                point3: pt(12., 10.5),
            });
            q(14., 10.5, 14., 8.);
            sink.AddLine(pt(14., 4.));
            q(14., 1., 17., 1.);
            sink.AddLine(pt(20., 1.));
            q(23., 1., 23., 4.);
            sink.AddLine(pt(23., 13.));
            q(23., 16., 20., 16.);
            sink.AddLine(pt(16., 16.));
            sink.AddBezier(&D2D1_BEZIER_SEGMENT {
                point1: pt(14., 16.),
                point2: pt(14., 13.5),
                point3: pt(12., 13.5),
            });
            q(10., 13.5, 10., 16.);
            sink.AddLine(pt(10., 20.));
            q(10., 23., 7., 23.);
            sink.AddLine(pt(4., 23.));
            q(1., 23., 1., 20.);
            sink.EndFigure(D2D1_FIGURE_END_CLOSED);
            if sink.Close().is_ok() {
                self.set_color(color);
                self.dc.FillGeometry(&path, self.brush, None);
            }
        }
    }
}

pub(super) fn tray_icon(light: bool, size: i32) -> Option<super::HICON> {
    use windows::Win32::UI::WindowsAndMessaging::{CreateIconFromResourceEx, LR_DEFAULTCOLOR};
    let data: &[u8] = if light {
        include_bytes!("../../../../designs/paneset-panels/Logo/Tray-Light.ico")
    } else {
        include_bytes!("../../../../designs/paneset-panels/Logo/Tray-Dark.ico")
    };
    let count = u16::from_le_bytes([data[4], data[5]]) as usize;
    let entry = data[6..]
        .as_chunks::<16>()
        .0
        .iter()
        .take(count)
        .find(|p| i32::from(p[0]) >= size)?;
    let offset = u32::from_le_bytes(entry[12..16].try_into().ok()?) as usize;
    let len = u32::from_le_bytes(entry[8..12].try_into().ok()?) as usize;
    unsafe {
        CreateIconFromResourceEx(
            data.get(offset..offset + len)?,
            true,
            0x30000,
            size,
            size,
            LR_DEFAULTCOLOR,
        )
        .ok()
    }
}

#[cfg(precompiled_logo)]
pub(super) type Scene =
    std::cell::OnceCell<Option<windows::Win32::Graphics::Direct2D::ID2D1BitmapBrush1>>;

impl FramePainter<'_> {
    pub(crate) fn fill_capsule(&self, rect: DipRect, color: Rgba) {
        let radius = rect.w.min(rect.h) * 0.5;
        self.fill_rounded_rect(rect, radius, color);
    }

    pub fn panel_scene(&self, rect: DipRect, mode: crate::theme::ThemeMode) {
        use crate::panels::{
            color,
            paneset_tokens::{dark, light, paper},
        };
        if rect.is_empty() {
            return;
        }
        #[cfg(precompiled_logo)]
        if self.paint_fog(rect) {
            return;
        }
        self.fill_rounded_rect(
            rect,
            corner::CONTROL,
            color(
                mode,
                light::PREVIEW_CLOUD,
                dark::PREVIEW_CLOUD,
                paper::PREVIEW_CLOUD,
            ),
        );
    }

    #[cfg(precompiled_logo)]
    fn paint_fog(&self, rect: DipRect) -> bool {
        use windows::Win32::Graphics::{
            Direct2D::{
                Common::{D2D_SIZE_U, D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_PIXEL_FORMAT},
                D2D1_BITMAP_PROPERTIES1, D2D1_ROUNDED_RECT,
            },
            Dxgi::Common::DXGI_FORMAT_B8G8R8A8_UNORM,
        };
        let data = include_bytes!(concat!(env!("OUT_DIR"), "/scene.bgra"));
        let width = u32::from_le_bytes(data[..4].try_into().unwrap());
        let height = u32::from_le_bytes(data[4..8].try_into().unwrap());
        let Some(brush) = self.fog.get_or_init(|| unsafe {
            let props = D2D1_BITMAP_PROPERTIES1 {
                pixelFormat: D2D1_PIXEL_FORMAT {
                    format: DXGI_FORMAT_B8G8R8A8_UNORM,
                    alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
                },
                dpiX: 96.,
                dpiY: 96.,
                ..Default::default()
            };
            let bmp = self
                .dc
                .CreateBitmap(
                    D2D_SIZE_U { width, height },
                    Some(data[8..].as_ptr().cast()),
                    width * 4,
                    &props,
                )
                .ok()?;
            self.dc.CreateBitmapBrush(&bmp, None, None).ok()
        }) else {
            return false;
        };
        let w = width as f32;
        let h = height as f32;
        let zoom = (rect.w / w).max(rect.h / h);
        let transform = windows_numerics::Matrix3x2 {
            m11: zoom,
            m12: 0.,
            m21: 0.,
            m22: zoom,
            m31: rect.x + (rect.w - w * zoom) * 0.5,
            m32: rect.y + (rect.h - h * zoom) * 0.5,
        };
        unsafe {
            brush.SetOpacity(self.opacity);
            brush.SetTransform(&transform);
            self.dc.FillRoundedRectangle(
                &D2D1_ROUNDED_RECT {
                    rect: super::to_d2d_rect(rect),
                    radiusX: corner::CONTROL,
                    radiusY: corner::CONTROL,
                },
                brush,
            );
        }
        true
    }
}

impl FramePainter<'_> {
    pub fn draw_layout_glyph(&self, rect: DipRect, kind: super::ArrangementKind, color: Rgba) {
        use super::ArrangementKind;
        let unit = rect.w.min(rect.h) / 24.;
        let x = rect.x + (rect.w - 24. * unit) * 0.5;
        let y = rect.y + (rect.h - 24. * unit) * 0.5;
        let sw = (1.7 * unit).max(self.one_px());
        let line = |x1: f32, y1: f32, x2: f32, y2: f32| {
            self.draw_line_round(
                x + x1 * unit,
                y + y1 * unit,
                x + x2 * unit,
                y + y2 * unit,
                sw,
                color,
            )
        };
        let frame = |left: f32, top: f32, w: f32, h: f32, r: f32| {
            self.stroke_rounded_rect(
                DipRect::new(x + left * unit, y + top * unit, w * unit, h * unit),
                r * unit,
                sw,
                color,
            )
        };
        if kind == ArrangementKind::Automatic {
            frame(3., 4., 7., 7., 0.5);
            frame(3., 15., 7., 5., 0.5);
            frame(14., 13., 7., 7., 0.5);
            line(17., 3., 17., 9.);
            line(14., 6., 20., 6.);
            return;
        }
        frame(3., 4., 18., 16., 2.);
        let split = if kind == ArrangementKind::MainAndOthers {
            14.5
        } else {
            12.
        };
        line(split, 4., split, 20.);
        if kind != ArrangementKind::Columns {
            line(
                if kind == ArrangementKind::Grid {
                    3.
                } else {
                    split
                },
                12.,
                21.,
                12.,
            );
        }
    }
}

#[cfg(test)]
impl FramePainter<'_> {
    pub(crate) fn frame_bgra(&self) -> windows::core::Result<Vec<u8>> {
        use windows::Win32::Graphics::Direct2D::{
            D2D1_BITMAP_OPTIONS_CANNOT_DRAW, D2D1_BITMAP_OPTIONS_CPU_READ, D2D1_BITMAP_PROPERTIES1,
            D2D1_MAP_OPTIONS_READ, ID2D1Bitmap1,
        };
        use windows::core::Interface;
        unsafe {
            self.dc.Flush(None, None)?;
            let source = self.dc.GetTarget()?.cast::<ID2D1Bitmap1>()?;
            let size = source.GetPixelSize();
            let staging = self.dc.CreateBitmap(
                size,
                None,
                0,
                &D2D1_BITMAP_PROPERTIES1 {
                    pixelFormat: source.GetPixelFormat(),
                    bitmapOptions: D2D1_BITMAP_OPTIONS_CPU_READ | D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
                    ..Default::default()
                },
            )?;
            staging.CopyFromBitmap(None, &source, None)?;
            let width = size.width as usize * 4;
            let mut pixels = Vec::with_capacity(width * size.height as usize);
            let map = staging.Map(D2D1_MAP_OPTIONS_READ)?;
            for i in 0..size.height as usize {
                let row = map.bits.add(i * map.pitch as usize);
                pixels.extend_from_slice(std::slice::from_raw_parts(row, width));
            }
            staging.Unmap()?;
            Ok(pixels)
        }
    }
}
