use paneset_protocol::{Command, ResponsePayload, StagePhase, StageStatus, WindowId};
use windows::Win32::Foundation::HWND;
use windows::Win32::UI::WindowsAndMessaging::GetWindowTextW;

use crate::d2d::{FramePainter, TextAlign, TextStyle};
use crate::ipc_client::{IpcClient, IpcError};
use crate::layout_box::DipRect;
use crate::state::{HitMap, HitTarget, Surface1State};
use crate::theme::Palette;

pub(crate) fn request(client: &IpcClient, command: Command) -> Result<StageStatus, IpcError> {
    match client.send(command)? {
        ResponsePayload::Stage(status) => Ok(status),
        _ => Err(IpcError::Protocol("演示状态响应无效".into())),
    }
}

#[cfg(feature = "panels-preview")]
mod panels;
#[cfg(feature = "panels-preview")]
pub(crate) use panels::{controls, entry};

#[cfg(not(feature = "panels-preview"))]
fn button(
    p: &mut FramePainter<'_>,
    pal: &Palette,
    hits: &mut HitMap,
    hovered: Option<HitTarget>,
    rect: DipRect,
    label: &str,
    target: Option<HitTarget>,
) {
    #[cfg(feature = "paper-ui")]
    let primary = matches!(
        target,
        Some(HitTarget::ToggleOutput | HitTarget::EnterStage)
    );
    #[cfg(not(feature = "paper-ui"))]
    let primary = matches!(
        target,
        Some(HitTarget::ExitStage | HitTarget::ReleaseStage(_))
    );
    let (bg, ink) = match (target, primary) {
        (None, _) => (pal.inset, pal.ink_tertiary),
        (_, true) => (pal.primary, pal.ink_inverse),
        _ => (pal.accent_softer, pal.accent),
    };
    p.fill_rounded_rect(rect, 8., bg);
    if target.is_some() && target == hovered {
        p.stroke_rounded_rect(rect, 8., 1.5, ink);
    }
    p.draw_text(
        label,
        rect,
        TextStyle::SmallMedium,
        ink,
        TextAlign::Center,
        true,
    );
    if let Some(target) = target {
        hits.push(rect, target);
    }
}

#[cfg(not(feature = "panels-preview"))]
pub(crate) fn entry(
    p: &mut FramePainter<'_>,
    pal: &Palette,
    row: DipRect,
    state: &Surface1State,
    hits: &mut HitMap,
) {
    let selected = state.selected();
    let ready = !selected.is_empty() && selected.iter().all(|item| item.valid);
    let (hint, start) = row.split_right(148., 12.);
    let label = if ready {
        format!("演示所选 {} 个窗口", selected.len())
    } else {
        "选窗后开始演示".into()
    };
    p.draw_text(
        "隐藏其他窗口 · 请仅共享单窗",
        hint,
        TextStyle::Small,
        pal.ink_secondary,
        TextAlign::Right,
        true,
    );
    button(
        p,
        pal,
        hits,
        state.hovered,
        start,
        &label,
        ready.then_some(HitTarget::EnterStage),
    );
}

fn window_label(id: WindowId, show_title: bool) -> String {
    let mut text = [0u16; 256];
    let len = if show_title {
        unsafe { GetWindowTextW(HWND(id.0 as *mut _), &mut text) }
    } else {
        0
    };
    if len > 0 {
        String::from_utf16_lossy(&text[..len as usize])
    } else {
        format!("窗口 #{}", id.0)
    }
}

#[cfg(not(feature = "panels-preview"))]
pub(crate) fn controls(
    p: &mut FramePainter<'_>,
    pal: &Palette,
    state: &Surface1State,
    status: &StageStatus,
    hits: &mut HitMap,
) {
    let root = p.bounds_dip.inset(18., 14.);
    let (header, rest) = root.split_top(32., 10.);
    let (summary, close) = header.split_right(48., 8.);
    let (summary, exit) = summary.split_right(88., 10.);
    let pending = status.phase == StagePhase::RecoveryPending;
    let (summary, output) = summary.split_right(98., 6.);
    button(
        p,
        pal,
        hits,
        state.hovered,
        output,
        if state.stage_output_active {
            "关闭输出"
        } else {
            "打开输出"
        },
        (!pending && !status.allowed.is_empty()).then_some(HitTarget::ToggleOutput),
    );
    let count = status.hidden.len();
    let title = if pending {
        format!("待恢复 · {count} 个窗口")
    } else {
        format!("演示中 · 放行 {} · 隐藏 {count}", status.allowed.len())
    };
    p.draw_text(
        &title,
        summary,
        TextStyle::BodySemiBold,
        pal.ink_primary,
        TextAlign::Left,
        true,
    );
    button(
        p,
        pal,
        hits,
        state.hovered,
        exit,
        if pending {
            "重试恢复"
        } else {
            "退出演示"
        },
        Some(HitTarget::ExitStage),
    );
    button(
        p,
        pal,
        hits,
        state.hovered,
        close,
        "收起",
        Some(HitTarget::CloseHud),
    );

    let (row, footer) = rest.split_top(34., 8.);
    if pending || count == 0 {
        let message = if pending {
            "请重试恢复其余窗口，再开始新的演示。"
        } else {
            "当前没有隐藏窗口"
        };
        p.draw_text(
            message,
            row,
            TextStyle::Body,
            pal.ink_secondary,
            TextAlign::Left,
            true,
        );
    } else {
        let index = state
            .stage_selection
            .and_then(|id| status.hidden.iter().position(|&w| w == id));
        let (prev, body) = row.split_left(34., 8.);
        let (body, release) = body.split_right(76., 8.);
        let (name, next) = body.split_right(34., 8.);
        let back = index.map_or(count - 1, |i| (i + count - 1) % count);
        let forward = index.map_or(0, |i| (i + 1) % count);
        button(
            p,
            pal,
            hits,
            state.hovered,
            prev,
            "‹",
            Some(HitTarget::StageSelect(status.hidden[back])),
        );
        button(
            p,
            pal,
            hits,
            state.hovered,
            next,
            "›",
            Some(HitTarget::StageSelect(status.hidden[forward])),
        );
        let label = match index {
            Some(i) => format!(
                "{} / {count}   {}",
                i + 1,
                window_label(status.hidden[i], state.stage_capture_excluded)
            ),
            None => "用左右按钮选择要放行的窗口".into(),
        };
        p.draw_text(
            &label,
            name,
            TextStyle::Body,
            pal.ink_primary,
            TextAlign::Left,
            true,
        );
        button(
            p,
            pal,
            hits,
            state.hovered,
            release,
            "放行",
            index.map(|i| HitTarget::ReleaseStage(status.hidden[i])),
        );
    }
    #[cfg(feature = "paper-ui")]
    crate::paper::stage_message(p, pal, state, status, footer);
    #[cfg(not(feature = "paper-ui"))]
    {
        let (warning, detail) = footer.split_left(142., 8.);
        let (label, color) = if !status.blocked.is_empty() {
            (
                format!("{} 个窗口未能保护", status.blocked.len()),
                pal.crimson,
            )
        } else if pending {
            ("等待恢复".into(), pal.amber)
        } else {
            ("演示模式 · 实验功能".into(), pal.ink_secondary)
        };
        p.draw_text(
            &label,
            warning,
            TextStyle::SmallMedium,
            color,
            TextAlign::Left,
            true,
        );
        let (message, color) = if let Some(notice) = &state.notice {
            (notice.text.as_str(), pal.crimson)
        } else if !state.stage_capture_excluded {
            ("控制栏可能被录制，已隐藏窗口标题", pal.amber)
        } else if !status.blocked.is_empty() {
            ("请暂停共享并检查桌面", pal.crimson)
        } else if state.stage_output_active {
            ("请共享「PaneSet 演示输出」窗口", pal.ink_secondary)
        } else {
            ("请先打开输出，勿共享原桌面", pal.ink_secondary)
        };
        p.draw_text(
            message,
            detail,
            TextStyle::Small,
            color,
            TextAlign::Right,
            true,
        );
    }
}
