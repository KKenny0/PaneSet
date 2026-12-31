use super::*;

#[test]
fn undo_and_dismiss_remain_distinct_at_high_dpi_with_long_and_unavailable_shortcuts() {
    let ctx = GraphicsContext::warp().unwrap();
    let message = "已将选中的窗口排布到当前显示器，原有位置已保存。";
    for (w, dpi, mode) in [
        (1920, 96, ThemeMode::Light),
        (720, 192, ThemeMode::Dark),
        (640, 192, ThemeMode::Light),
    ] {
        let area = Rect::new(-1280, 40, w, 800);
        let scale = DpiScale::from_dpi(dpi);
        for undo_label in ["Ctrl+Alt+Shift+Win+Backspace", "已禁用", "注册失败", ""] {
            let (width, height) = panels::size(&ctx, area, scale, message, undo_label);
            assert!(width <= area.width && height <= area.height);
            let mut surface =
                DCompSurface::detached(&ctx, HWND::default(), width as u32, height as u32, dpi)
                    .unwrap();
            let view = ToastView {
                message,
                severity: if undo_label.is_empty() {
                    crate::state::NoticeSeverity::Warning
                } else {
                    crate::state::NoticeSeverity::Info
                },
                undo_label,
                remaining_frac: 0.5,
                hovered: Some(HitTarget::ToastUndo),
            };
            let mut hits = HitMap::default();
            surface
                .render(&ctx, |p| {
                    paint_toast(
                        p,
                        &Palette::for_mode(mode),
                        BackdropKind::SolidFallback,
                        &view,
                        &mut hits,
                    )
                })
                .unwrap();
            if undo_label.is_empty() {
                assert!(hits.bounds_for(HitTarget::ToastDismiss).is_some());
                assert!(hits.bounds_for(HitTarget::ToastUndo).is_none());
                continue;
            }
            let undo = hits.bounds_for(HitTarget::ToastUndo).unwrap();
            if undo_label.contains('+') {
                assert!(undo.w > 200.);
            } else {
                assert!(undo.w < 100.);
            }
            let dismiss = hits.bounds_for(HitTarget::ToastDismiss).unwrap();
            assert!(undo.intersect(dismiss).is_none());
            for (r, t) in [
                (undo, HitTarget::ToastUndo),
                (dismiss, HitTarget::ToastDismiss),
            ] {
                assert!(
                    r.x >= 0.
                        && r.y >= 0.
                        && r.right() <= scale.to_dip(width as f32)
                        && r.bottom() <= scale.to_dip(height as f32)
                );
                assert_eq!(hits.hit_test(r.x + r.w / 2., r.y + r.h / 2.), Some(t));
            }
        }
    }
}
