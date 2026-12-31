use super::*;
use crate::settings::HotkeyCombo;
use crate::state::{HotkeyConflict, HudNotice};
use paneset_protocol::{SnapshotKind, SnapshotSummary};

#[test]
fn manual_selection_and_all_history_steps_remain_accessible_with_conflicts() {
    use HitTarget::*;
    let ctx = GraphicsContext::warp().unwrap();
    let mut state = TrayPopoverState::default();
    state.hotkeys.screen_select.combo = HotkeyCombo::new(15, 8);
    state.hotkeys.screen_select.enabled = true;
    state.hotkey_conflicts.push(HotkeyConflict {
        action_label: HotkeySlot::SelectScreen.label().into(),
        shortcut: state.hotkeys.screen_select.display_label(),
        reason: "注册失败".into(),
    });
    state.snapshots = (1..=8)
        .rev()
        .map(|id| SnapshotSummary {
            id,
            created_unix_ms: id,
            label: format!("排布 {id}"),
            kind: SnapshotKind::Arrange,
            window_count: 3,
        })
        .collect();
    state.last_notice = Some(HudNotice {
        severity: NoticeSeverity::Warning,
        text: "有一扇窗口已关闭，其余窗口已恢复。".into(),
    });
    for (w, h, dpi, mode) in [
        (368, 500, 96, ThemeMode::Light),
        (290, 348, 192, ThemeMode::Dark),
    ] {
        let mut surface =
            DCompSurface::detached(&ctx, HWND::default(), w * dpi / 96, h * dpi / 96, dpi).unwrap();
        let quick = QuickRows::measure(&state, &ctx, w as f32);
        let mut remaining = vec![
            TraySelectScreen,
            TraySummonHud,
            TrayArrangeScreen,
            TrayMru2,
            TrayUndoLatest,
        ];
        remaining.extend((0..8).map(TrayRestoreSnapshot));
        let limit = compute_popover_height(&state, quick) - h as f32;
        let mut scroll: f32 = 0.;
        loop {
            let mut hits = HitMap::default();
            surface
                .render(&ctx, |p| {
                    paint_popover(
                        p,
                        &Palette::for_mode(mode),
                        BackdropKind::SolidFallback,
                        &state,
                        &mut hits,
                        scroll,
                        quick,
                    )
                })
                .unwrap();
            for t in [TrayOpenSettings, TrayRefresh, TrayQuit] {
                let r = hits.bounds_for(t).unwrap();
                assert_eq!(hits.hit_test(r.x + r.w / 2., r.y + r.h / 2.), Some(t));
            }
            if scroll == 0. {
                assert!(hits.bounds_for(TraySelectScreen).is_some());
            }
            remaining.retain(|&target| {
                let Some(r) = hits.bounds_for(target) else {
                    return true;
                };
                assert_eq!(hits.hit_test(r.x + r.w / 2., r.y + r.h / 2.), Some(target));
                r.h < 32.
            });
            if scroll >= limit {
                break;
            }
            scroll = (scroll + 126.).min(limit);
        }
        assert!(remaining.is_empty(), "{remaining:?}");
    }
}
