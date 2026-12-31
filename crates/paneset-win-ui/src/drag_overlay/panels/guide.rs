use super::*;
use crate::panels::{Relation, corner, paneset_tokens::shape};
use crate::settings_window::controls::Keycaps;

enum Part<'a> {
    Action(&'a str),
    Label(&'a str),
    Keys(&'a str),
    Rule,
}

impl Part<'_> {
    fn width(&self, ctx: &GraphicsContext) -> f32 {
        match self {
            Self::Action(s) | Self::Label(s) => {
                ctx.measure_text_width(s, TextStyle::SmallMedium, 640.)
                    .ceil()
                    + 2.
            }
            Self::Keys(s) => Keycaps::new(ctx, s).width,
            Self::Rule => 12.,
        }
    }
}

pub(in crate::drag_overlay) struct Guide<'a> {
    parts: Vec<(Part<'a>, f32)>,
    pub(in crate::drag_overlay) width: f32,
}

const SPACE: f32 = 6.;

impl<'a> Guide<'a> {
    pub(in crate::drag_overlay) fn fit(
        ctx: &GraphicsContext,
        width: f32,
        modifier: &'a str,
        shortcuts: TemplateShortcuts,
        hit: bool,
        replacing: bool,
    ) -> Self {
        use Part::*;
        let action = if replacing {
            "松开鼠标换入"
        } else if hit {
            "松开鼠标排布"
        } else {
            "移入分区再松手"
        };
        let extra = if replacing {
            "原窗口归位"
        } else {
            match shortcuts {
                TemplateShortcuts::DigitsAndWheel => "1–6 或滚轮切换",
                TemplateShortcuts::Wheel => "滚轮切换",
                TemplateShortcuts::Hover => "划过模板切换",
            }
        };
        for level in 0..5 {
            let mut labels = vec![Action(action)];
            if level == 0 {
                labels.extend([Rule, Label(extra)]);
            }
            if level < 2 {
                labels.extend([Rule, Label("先松"), Keys(modifier), Label("继续移动")]);
            } else if level == 2 {
                labels.extend([Rule, Label("先松修饰键继续移动")]);
            }
            labels.extend([Rule, Keys("Esc"), Label("取消")]);
            if level == 4 {
                labels = vec![Keys("Esc"), Label("取消")];
            }
            let mut required = 0.;
            let parts: Vec<_> = labels
                .into_iter()
                .map(|part| {
                    let w = part.width(ctx);
                    required += w + SPACE;
                    (part, w)
                })
                .collect();
            required -= SPACE;
            if required + 16. <= width {
                return Self {
                    parts,
                    width: required,
                };
            }
        }
        Self {
            parts: vec![],
            width: 0.,
        }
    }

    fn draw(&self, p: &FramePainter<'_>, pal: &Palette, r: DipRect) {
        let mut x = r.x + (r.w - self.width) * 0.5;
        for (part, w) in &self.parts {
            let slot = DipRect::new(x, r.y, *w, r.h);
            match part {
                Part::Action(text) | Part::Label(text) => {
                    let ink = if matches!(part, Part::Action(_)) {
                        pal.ink_primary
                    } else {
                        pal.ink_secondary
                    };
                    p.draw_text(
                        text,
                        slot,
                        TextStyle::SmallMedium,
                        ink,
                        TextAlign::Center,
                        true,
                    );
                }
                Part::Keys(key) => Keycaps::new(p.ctx, key).draw(p, pal, slot, pal.ink_secondary),
                Part::Rule => {
                    let x = slot.x + slot.w * 0.5;
                    let y = slot.y + slot.h * 0.5;
                    p.draw_line_round(x, y - 6., x, y + 6., p.one_px(), pal.border_strong);
                }
            }
            x += *w + SPACE;
        }
    }
}

pub(super) fn toolbar(
    p: &FramePainter<'_>,
    pal: &Palette,
    dock: DipRect,
    frame: &DragOverlayFrame,
    shortcuts: TemplateShortcuts,
    replacing: bool,
) {
    let scale = DpiScale::from_dpi(frame.dpi);
    let hint_height = crate::layout_box::drag_guide_height(frame.work_area, scale);
    let (top, hint) = dock.split_bottom(hint_height, shape::JOINT_TIGHT as f32);
    p.fill_rounded_rect(top, corner::PANEL, pal.hud_bg_solid);
    p.fill_rounded_rect(hint, corner::PANEL, pal.hud_bg_solid);
    p.panel_joint(top, hint, Relation::Tight, pal.hud_bg_solid);
    Guide::fit(
        p.ctx,
        hint.w,
        &frame.modifier_label,
        shortcuts,
        frame.hit_zone.is_some(),
        replacing,
    )
    .draw(p, pal, hint);
}
