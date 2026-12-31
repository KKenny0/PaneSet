use super::*;
use crate::panels::corner;
use crate::panels::{
    Relation, color,
    paneset_tokens::{dark, light, paper},
};
use crate::state::NoticeSeverity;

fn button(
    p: &FramePainter<'_>,
    pal: &Palette,
    hits: &mut HitMap,
    state: &Surface1State,
    rect: DipRect,
    label: &str,
    target: Option<HitTarget>,
) {
    let (bg, ink) = match target {
        None => (pal.inset, pal.ink_tertiary),
        Some(HitTarget::ToggleOutput) if state.stage_output_active => (pal.inset, pal.ink_primary),
        Some(
            HitTarget::ToggleOutput | HitTarget::ToggleOutputPause | HitTarget::ReleaseStage(_),
        ) => (pal.primary, pal.ink_inverse),
        Some(HitTarget::ExitStage) => (pal.crimson_soft, pal.crimson),
        Some(HitTarget::EnterStage) => (pal.accent_soft, pal.accent),
        _ => (pal.inset, pal.ink_primary),
    };
    p.fill_rounded_rect(rect, corner::CONTROL, bg);
    if let Some(target) = target {
        hits.push(rect, target);
        if state.hovered == Some(target) {
            p.stroke_rounded_rect(rect.inset_all(1.), corner::CONTROL, 1.5, ink);
        }
    }
    if matches!(target, Some(HitTarget::StageSelect(_))) {
        let cx = rect.x + rect.w * 0.5;
        let cy = rect.y + rect.h * 0.5;
        let dx = if label == "‹" { -2. } else { 2. };
        for dy in [-4., 4.] {
            p.draw_line_round(cx - dx, cy + dy, cx + dx, cy, 1.5, ink);
        }
        return;
    }
    p.draw_text(
        label,
        rect,
        TextStyle::SmallMedium,
        ink,
        TextAlign::Center,
        true,
    );
}

pub(crate) fn entry(
    p: &mut FramePainter<'_>,
    pal: &Palette,
    row: DipRect,
    state: &Surface1State,
    hits: &mut HitMap,
) {
    let selected = state.selected();
    let ready = !selected.is_empty() && selected.iter().all(|item| item.valid);
    let (hint, start) = row.split_right(140., 12.);
    if hint.w >= 106. {
        p.draw_text(
            if hint.w >= 276. {
                "将隐藏其他窗口，仅共享「PaneSet 演示输出」"
            } else if hint.w >= 168. {
                "隐藏其他窗口，仅共享输出"
            } else {
                "将隐藏其他窗口"
            },
            hint,
            TextStyle::Small,
            pal.ink_secondary,
            TextAlign::Right,
            true,
        );
    }
    let label = if ready {
        format!("演示所选 {} 个窗口", selected.len())
    } else {
        "选窗后开始演示".into()
    };
    button(
        p,
        pal,
        hits,
        state,
        start,
        &label,
        ready.then_some(HitTarget::EnterStage),
    );
}

pub(crate) fn controls(
    p: &mut FramePainter<'_>,
    pal: &Palette,
    state: &Surface1State,
    status: &StageStatus,
    hits: &mut HitMap,
) {
    let bounds = p.bounds_dip;
    p.fill_rounded_rect(
        bounds.inset_all(p.one_px()),
        corner::WIDE,
        pal.rail_bg.with_alpha(1.),
    );
    let root = bounds.inset_all(8.);
    let (body, footer) = root.split_bottom(22., 2.);
    let (head, picker) = body.split_top(48., 6.);
    let output = state.stage_output_active && status.phase == StagePhase::Active;
    let compact = head.w < if output { 520. } else { 456. };
    let action_width = match (output, compact) {
        (true, true) => (head.w * 0.62).clamp(172., 212.),
        (true, false) => 332.,
        (false, true) => (head.w * 0.55).min(184.),
        (false, false) => 242.,
    };
    let (summary, actions) = head.split_right(action_width, 6.);
    p.fill_rounded_rect(summary, corner::TRAY, pal.hud_bg_solid);
    p.fill_rounded_rect(actions, corner::TRAY, pal.hud_bg_solid);
    p.panel_joint(summary, actions, Relation::Tight, pal.hud_bg_solid);
    p.fill_rounded_rect(picker, corner::TILE, pal.hud_bg_solid);

    paint_summary(p, pal, summary, compact, state, status);
    paint_actions(p, pal, actions, compact, state, status, hits);
    paint_picker(p, pal, picker, compact, state, status, hits);
    paint_notice(p, pal, footer, compact, state, status);
}

fn paint_summary(
    p: &FramePainter<'_>,
    pal: &Palette,
    summary: DipRect,
    compact: bool,
    state: &Surface1State,
    status: &StageStatus,
) {
    let pending = status.phase == StagePhase::RecoveryPending;
    let active = state.stage_output_active;
    let (phase, color) = if pending {
        ("待恢复", pal.crimson)
    } else if active && state.stage_output_paused {
        ("已暂停", pal.amber)
    } else if active {
        (
            "正在输出",
            color(
                pal.mode,
                light::STAGE_LIVE,
                dark::STAGE_LIVE,
                paper::STAGE_LIVE,
            ),
        )
    } else {
        ("未输出", pal.ink_secondary)
    };
    let (line, detail) = summary
        .inset(if compact { 6. } else { 10. }, 4.)
        .split_top(20., 0.);
    let (dot, text) = line.split_left(6., 6.);
    p.fill_capsule(DipRect::new(dot.x, dot.y + 7., 6., 6.), color);
    let count = if pending {
        format!("剩余 {} 窗", status.hidden.len())
    } else if !status.blocked.is_empty() {
        format!("未保护 {} 窗", status.blocked.len())
    } else {
        format!("已放行 {} 窗", status.allowed.len())
    };
    let count_ink = if status.blocked.is_empty() {
        pal.ink_secondary
    } else {
        pal.crimson
    };
    let (phase_rect, count_rect) = text.split_left(58., 6.);
    p.draw_text(
        phase,
        phase_rect,
        TextStyle::SmallMedium,
        color,
        TextAlign::Left,
        true,
    );
    if !compact {
        p.draw_text(
            &count,
            count_rect,
            TextStyle::Small,
            count_ink,
            TextAlign::Left,
            true,
        );
    }
    let detail_text = if compact {
        count.as_str()
    } else if pending {
        "停止共享后重试恢复"
    } else if !status.blocked.is_empty() {
        "请暂停共享并检查桌面"
    } else {
        SHARE_TARGET
    };
    p.draw_text(
        detail_text,
        detail,
        TextStyle::Caption,
        if compact || pending || !status.blocked.is_empty() {
            count_ink
        } else {
            pal.accent_strong
        },
        TextAlign::Left,
        true,
    );
}

fn paint_actions(
    p: &FramePainter<'_>,
    pal: &Palette,
    actions: DipRect,
    compact: bool,
    state: &Surface1State,
    status: &StageStatus,
    hits: &mut HitMap,
) {
    let pending = status.phase == StagePhase::RecoveryPending;
    let active = state.stage_output_active;
    let bar = actions.inset_all(6.);
    let (bar, close) = bar.split_right(if compact { 34. } else { 42. }, 6.);
    let bar = if active && status.phase == StagePhase::Active {
        let (pause, rest) = bar.split_left(if compact { (bar.w - 12.) / 3. } else { 84. }, 6.);
        let label = match (state.stage_output_paused, compact) {
            (true, true) => "继续",
            (true, false) => "继续输出",
            (false, true) => "暂停",
            (false, false) => "暂停输出",
        };
        let enabled = !state.stage_output_paused || !status.allowed.is_empty();
        button(
            p,
            pal,
            hits,
            state,
            pause,
            label,
            enabled.then_some(HitTarget::ToggleOutputPause),
        );
        rest
    } else {
        bar
    };
    let (output, exit) = bar.split_right(
        if compact {
            (bar.w * 0.5 - 3.).max(0.)
        } else {
            84.
        },
        6.,
    );
    let output_label = match (active, output.w >= 58.) {
        (true, true) => "关闭输出",
        (true, false) => "关闭",
        (false, true) => "打开输出",
        (false, false) => "打开",
    };
    let exit_label = match (pending, compact) {
        (true, true) => "重试",
        (true, false) => "重试恢复",
        (false, true) => "退出",
        (false, false) => "退出演示",
    };
    let can_toggle = active || (!pending && !status.allowed.is_empty());
    button(
        p,
        pal,
        hits,
        state,
        output,
        output_label,
        can_toggle.then_some(HitTarget::ToggleOutput),
    );
    button(
        p,
        pal,
        hits,
        state,
        exit,
        exit_label,
        Some(HitTarget::ExitStage),
    );
    button(
        p,
        pal,
        hits,
        state,
        close,
        "收起",
        Some(HitTarget::CloseHud),
    );
}

fn paint_picker(
    p: &FramePainter<'_>,
    pal: &Palette,
    picker: DipRect,
    compact: bool,
    state: &Surface1State,
    status: &StageStatus,
    hits: &mut HitMap,
) {
    let pending = status.phase == StagePhase::RecoveryPending;
    let count = status.hidden.len();
    if pending || count == 0 {
        let message = if pending {
            if compact {
                "请先停止共享，再重试恢复窗口"
            } else {
                "部分窗口尚未恢复，请重试恢复"
            }
        } else {
            "当前没有隐藏窗口"
        };
        p.draw_text(
            message,
            picker.inset(12., 0.),
            TextStyle::Small,
            pal.ink_secondary,
            TextAlign::Left,
            true,
        );
    } else {
        let index = state
            .stage_selection
            .and_then(|id| status.hidden.iter().position(|&w| w == id));
        let row = picker.inset_all(4.);
        let (prev, rest) = row.split_left(32., 8.);
        let (rest, release) = rest.split_right(if compact { 48. } else { 80. }, 6.);
        let (name, next) = rest.split_right(32., 8.);
        let back = index.map_or(count - 1, |i| (i + count - 1) % count);
        let forward = index.map_or(0, |i| (i + 1) % count);
        for (rect, label, i) in [(prev, "‹", back), (next, "›", forward)] {
            button(
                p,
                pal,
                hits,
                state,
                rect,
                label,
                Some(HitTarget::StageSelect(status.hidden[i])),
            );
        }
        let label = match index {
            Some(i) => format!(
                "{} / {count}   {}",
                i + 1,
                window_label(status.hidden[i], state.stage_capture_excluded)
            ),
            None if compact => format!("隐藏 {count} 窗 · 请选择"),
            None => format!("已隐藏 {count} 个窗口，选择要放行的窗口"),
        };
        p.draw_text(
            &label,
            name,
            TextStyle::Small,
            pal.ink_primary,
            TextAlign::Left,
            true,
        );
        button(
            p,
            pal,
            hits,
            state,
            release,
            if compact { "放行" } else { "放行窗口" },
            index.map(|i| HitTarget::ReleaseStage(status.hidden[i])),
        );
    }
}

const SHARE_TARGET: &str = "仅共享「PaneSet 演示输出」";

fn guidance(
    state: &Surface1State,
    status: &StageStatus,
    compact: bool,
) -> (String, NoticeSeverity) {
    use NoticeSeverity::*;
    if !status.blocked.is_empty() {
        return (
            format!("{} 个窗口未能保护，请暂停共享", status.blocked.len()),
            Error,
        );
    }
    if let Some(notice) = &state.notice
        && notice.severity != Info
    {
        return (notice.text.clone(), Error);
    }
    if status.phase == StagePhase::RecoveryPending {
        return ("请先停止共享，再恢复窗口".into(), Warning);
    }
    let paused = state.stage_output_active && state.stage_output_paused;
    if !state.stage_capture_excluded {
        let message = if compact {
            format!("控制栏可能被录制  {SHARE_TARGET}")
        } else if paused {
            "输出已暂停，画面全黑。控制栏可能被录制，已隐藏窗口标题".into()
        } else {
            "控制栏可能被录制，已隐藏窗口标题。请勿共享桌面".into()
        };
        return (message, Warning);
    }
    if status.allowed.is_empty() {
        return ("暂无可输出的窗口，请先放行窗口".into(), Warning);
    }
    if paused {
        return (
            if compact {
                format!("暂停时黑屏，{SHARE_TARGET}")
            } else {
                "输出已暂停，画面全黑。继续前将重新核验放行窗口".into()
            },
            Warning,
        );
    }
    if compact {
        return (format!("{SHARE_TARGET}，勿共享桌面"), Info);
    }
    if state.stage_output_active {
        ("请勿共享整个桌面，以免显示其他窗口和通知".into(), Warning)
    } else {
        (
            "先打开输出，再在会议软件中选择该窗口。请勿共享桌面".into(),
            Warning,
        )
    }
}

fn paint_notice(
    p: &FramePainter<'_>,
    pal: &Palette,
    footer: DipRect,
    compact: bool,
    state: &Surface1State,
    status: &StageStatus,
) {
    let (message, severity) = guidance(state, status, compact);
    let (ink, bg) = match severity {
        NoticeSeverity::Error => (pal.crimson, pal.crimson_soft),
        NoticeSeverity::Warning => (pal.amber, pal.amber_soft),
        NoticeSeverity::Info => (pal.accent_strong, pal.accent_soft),
    };
    p.fill_rounded_rect(footer, corner::CONTROL, bg);
    let row = footer.inset(if compact { 6. } else { 10. }, 0.);
    if severity == NoticeSeverity::Info
        || p.measure_text_width(&message, TextStyle::Caption, 1024.) > row.w - 20.
    {
        p.draw_text(
            &message,
            row,
            TextStyle::Caption,
            ink,
            TextAlign::Center,
            true,
        );
        return;
    }
    let (warning, text) = row.split_left(14., 6.);
    let x = warning.x + 7.;
    let y = warning.y + warning.h * 0.5;
    p.draw_line_round(x - 6.5, y + 5., x, y - 6., 1., ink);
    p.draw_line_round(x, y - 6., x + 6.5, y + 5., 1., ink);
    p.draw_line_round(x + 6.5, y + 5., x - 6.5, y + 5., 1., ink);
    p.draw_line_round(x, y - 2., x, y + 0.5, 1.2, ink);
    p.fill_capsule(DipRect::new(x - 0.7, y + 2., 1.4, 1.4), ink);
    p.draw_text(
        &message,
        text,
        TextStyle::Caption,
        ink,
        TextAlign::Left,
        true,
    );
}

#[cfg(test)]
#[test]
fn stage_guidance_fits_the_narrow_control_bar_and_prioritizes_risks() {
    use paneset_protocol::ArrangementKind;
    let ctx = crate::d2d::GraphicsContext::warp().unwrap();
    let mut state =
        Surface1State::new(vec![], vec![], None, None, vec![], ArrangementKind::Columns);
    let mut status = StageStatus {
        phase: StagePhase::Active,
        allowed: vec![WindowId(11)],
        hidden: vec![],
        sources: vec![],
        blocked: vec![],
    };
    for active in [false, true] {
        for excluded in [false, true] {
            for paused in [false, true] {
                if paused && !active {
                    continue;
                }
                state.stage_output_active = active;
                state.stage_capture_excluded = excluded;
                state.stage_output_paused = paused;
                let (message, _) = guidance(&state, &status, true);
                assert!(message.contains("仅共享「PaneSet 演示输出」"));
                assert!(
                    ctx.measure_text_width(&message, TextStyle::Caption, 1024.) <= 260.,
                    "{message}"
                );
                if !excluded {
                    assert!(message.contains("可能被录制"));
                }
            }
        }
    }
    status.blocked.push(WindowId(22));
    let (risk, severity) = guidance(&state, &status, true);
    assert_eq!(severity, NoticeSeverity::Error);
    assert!(risk.contains("暂停共享"));
    status.blocked.clear();
    status.phase = StagePhase::RecoveryPending;
    assert!(guidance(&state, &status, false).0.contains("停止共享"));
}
