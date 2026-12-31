use crate::{
    d2d::{GraphicsContext, TextStyle},
    paper::tokens,
};
use windows::{
    Win32::Graphics::DirectWrite::{
        DWRITE_PARAGRAPH_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING, DWRITE_TEXT_METRICS,
        DWRITE_TEXT_RANGE, DWRITE_WORD_WRAPPING_NO_WRAP, IDWriteTextLayout,
    },
    core::Result,
};

pub struct Line {
    pub(crate) layout: IDWriteTextLayout,
    pub width: f32,
}

impl Line {
    pub fn new(
        context: &GraphicsContext,
        text: &str,
        style: TextStyle,
        height: f32,
    ) -> Result<Self> {
        let wide: Vec<u16> = text.encode_utf16().collect();
        let fmt = context.text_format(style);
        let mut metrics = DWRITE_TEXT_METRICS::default();
        unsafe {
            let bounds = fmt.GetFontSize() * 4.0 * wide.len().max(1) as f32;
            let layout = context
                .dwrite_factory
                .CreateTextLayout(&wide, fmt, bounds, height)?;
            layout.SetWordWrapping(DWRITE_WORD_WRAPPING_NO_WRAP)?;
            layout.SetTextAlignment(DWRITE_TEXT_ALIGNMENT_LEADING)?;
            layout.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
            if matches!(style, TextStyle::Mono | TextStyle::MonoSmall) && !wide.is_empty() {
                layout.SetTypography(
                    &context.tabular_typography,
                    DWRITE_TEXT_RANGE {
                        startPosition: 0,
                        length: wide.len() as u32,
                    },
                )?;
            }
            layout.GetMetrics(&mut metrics)?;
            Ok(Self {
                layout,
                width: metrics.widthIncludingTrailingWhitespace,
            })
        }
    }
}

pub fn width(ctx: &GraphicsContext, label: &str, style: TextStyle) -> f32 {
    Line::new(ctx, label, style, tokens::SIZE_40)
        .map_or_else(
            |_| ctx.measure_text_width(label, style, tokens::SIZE_548),
            |line| line.width,
        )
        .ceil()
}

pub fn settings_width(ctx: &GraphicsContext, label: &str) -> f32 {
    (width(ctx, label, TextStyle::Mono) + 2. * tokens::HOTKEY_PADDING_X)
        .max(tokens::HOTKEY_MIN_WIDTH)
}

pub fn key_width(ctx: &GraphicsContext, key: &str) -> f32 {
    width(ctx, key, TextStyle::shortcut(key)) + tokens::SPACE_16
}

pub fn toast_width(ctx: &GraphicsContext, action: &str) -> f32 {
    (width(ctx, action, TextStyle::Mono) + tokens::SPACE_20).max(tokens::SIZE_80)
}

pub fn short_action(
    ctx: &GraphicsContext,
    available: f32,
    action: &'static str,
    style: TextStyle,
) -> &'static str {
    if width(ctx, action, style) <= available {
        action
    } else {
        "撤销"
    }
}

pub fn utf16_to_chars(text: &str, offset: usize) -> usize {
    let mut remaining = offset;
    text.chars()
        .take_while(|ch| {
            if let Some(rest) = remaining.checked_sub(ch.len_utf16()) {
                remaining = rest;
                true
            } else {
                false
            }
        })
        .count()
}

impl Line {
    pub fn fits(self, width: f32) -> Result<bool> {
        let mut lines = [windows::Win32::Graphics::DirectWrite::DWRITE_LINE_METRICS::default()];
        let mut count = 0;
        unsafe {
            self.layout.SetMaxWidth(width)?;
            self.layout.GetLineMetrics(Some(&mut lines), &mut count)?;
        }
        Ok(count == 1 && !lines[0].isTrimmed.as_bool() && self.width <= width)
    }
    pub fn caret(&self, offset: u32, viewport: f32) -> Result<(f32, f32)> {
        let mut at = 0.;
        let mut y = 0.;
        let mut hit = Default::default();
        unsafe {
            self.layout
                .HitTestTextPosition(offset, false, &mut at, &mut y, &mut hit)?
        };
        let limit = (viewport - tokens::SPACE_4).max(0.);
        let shift = (at - limit).max(0.).min((self.width - limit).max(0.));
        Ok((shift, (at - shift).clamp(0., limit)))
    }
    pub fn search(
        ctx: &GraphicsContext,
        input: &crate::ime_input::SearchInputState,
        height: f32,
    ) -> Result<(Self, u32)> {
        let line = Self::new(ctx, &input.display_text(), TextStyle::Search, height)?;
        let mut offset = input.committed().encode_utf16().count() as u32;
        if let Some(comp) = input.composition() {
            unsafe {
                line.layout.SetUnderline(
                    true,
                    DWRITE_TEXT_RANGE {
                        startPosition: offset,
                        length: comp.text.encode_utf16().count() as u32,
                    },
                )?;
            }
            offset += comp
                .text
                .chars()
                .take(comp.cursor_chars)
                .map(char::len_utf16)
                .sum::<usize>() as u32;
        }
        Ok((line, offset))
    }
}

impl super::FramePainter<'_> {
    pub(crate) fn search_text(
        &self,
        rect: crate::layout_box::DipRect,
        input: &crate::ime_input::SearchInputState,
        ink: crate::theme::Rgba,
    ) -> f32 {
        let Ok((line, position)) = Line::search(self.ctx, input, rect.h) else {
            self.draw_text(
                &input.display_text(),
                rect,
                TextStyle::Search,
                ink,
                super::TextAlign::Left,
                true,
            );
            return rect.x;
        };
        let (shift, caret) = line.caret(position, rect.w).unwrap_or_default();
        self.push_clip(rect);
        self.set_color(ink);
        unsafe {
            self.dc.DrawTextLayout(
                super::Vector2 {
                    x: rect.x - shift,
                    y: rect.y,
                },
                &line.layout,
                self.brush,
                super::D2D1_DRAW_TEXT_OPTIONS_CLIP
                    | super::D2D1_DRAW_TEXT_OPTIONS_ENABLE_COLOR_FONT,
            );
        }
        self.pop_clip();
        rect.x + caret
    }
}
