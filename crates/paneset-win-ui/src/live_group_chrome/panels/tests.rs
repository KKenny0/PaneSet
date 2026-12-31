use super::*;
use paneset_core::live_group::LiveGroup;
use paneset_protocol::{ArrangementKind, DisplayId, WindowId, WindowIdentity};

fn columns(count: u64) -> LiveGroup {
    LiveGroup::new(
        1,
        DisplayId(1),
        Rect::new(-1600, -80, 1600, 960),
        ArrangementKind::Columns,
        13,
        (1..=count)
            .map(|id| WindowIdentity {
                id: WindowId(id),
                pid: id as u32,
                thread_id: 1,
                started_ticks: 1,
                class_name: String::new(),
                generation: 1,
            })
            .collect(),
        None,
        0,
    )
    .unwrap()
}

#[test]
fn live_panels_preview_agrees_with_committed_columns() {
    for count in [2, 3] {
        let group = columns(count);
        let info = group.to_info(&[]);
        for (index, original) in info.seams.iter().enumerate() {
            for x in [-2000, -1265, -940, -800, -604, -452, -292, 20] {
                let preview = preview_seam(&info, index, x).unwrap();
                let mut resized = columns(count);
                resized.resize_seam(index, preview.ratio_bps, 1).unwrap();
                let actual = resized.to_info(&[]);
                assert_eq!(preview, actual.seams[index]);
                assert!(
                    preview.left_width >= MIN_PANE_WIDTH && preview.right_width >= MIN_PANE_WIDTH
                );
                if x == -940 && index == 0 {
                    assert_eq!(preview.x, x);
                }
                if count == 3 {
                    assert_eq!(actual.seams[1 - index].x, info.seams[1 - index].x);
                }
            }
            assert_eq!(
                preview_seam(&info, index, original.x).unwrap().x,
                original.x
            );
        }
    }
}

#[test]
fn live_panels_drag_and_cancel_do_not_trigger_actions() {
    let mut group = columns(2).to_info(&[]);
    let sync = Some(Gesture::Press(HitTarget::LiveGroupSyncScroll));
    let swap = Some(Gesture::Press(HitTarget::LiveGroupSwap));
    let restore = Some(Gesture::Press(HitTarget::LiveGroupDissolve));
    assert!(action(&group, Some(Gesture::Move(12, 24)), restore).is_none());
    assert!(action(&group, swap, restore).is_none());
    assert!(action(&group, None, restore).is_none());
    assert!(action(&group, restore, None).is_none());
    assert!(action(&group, sync, sync).is_none());
    group.sync_scroll_eligible = true;
    assert!(matches!(
        action(&group, sync, sync),
        Some(LiveGroupAction::ToggleSyncScroll)
    ));
    assert!(matches!(
        action(&group, swap, swap),
        Some(LiveGroupAction::Swap)
    ));
    assert!(matches!(
        action(&group, restore, restore),
        Some(LiveGroupAction::Dissolve { restore: true })
    ));
}

#[test]
fn live_panels_toolbar_hits_and_position() {
    let graphics = GraphicsContext::warp().unwrap();
    let mut info = columns(2).to_info(&[]);
    assert_eq!(ratio(&info, None), "50 : 50");
    info.sync_scroll_eligible = true;
    for (width, dpi, mode) in [
        (252., 96, ThemeMode::Light),
        (252., 120, ThemeMode::Dark),
        (252., 144, ThemeMode::Light),
        (192., 192, ThemeMode::Dark),
        (160., 288, ThemeMode::Light),
    ] {
        let scale = DpiScale::from_dpi(dpi);
        let w = scale.to_px_i32(width);
        let h = scale.to_px_i32(CAPSULE_H_DIP);
        let x = compute_capsule_x(&info, w);
        let y = compute_capsule_y(&info, h);
        assert_eq!(x + w / 2, -800);
        assert_eq!(y + h, 880 - scale.to_px_i32(56.));
        assert_eq!(
            clamp_position(info.work_area, 100, 1200, w, h),
            (-w, 880 - h)
        );
        let mut surface =
            DCompSurface::detached(&graphics, HWND::default(), w as u32, h as u32, dpi).unwrap();
        let mut hits = HitMap::default();
        surface
            .render(&graphics, |p| {
                paint_toolbar(
                    p,
                    &Palette::for_mode(mode),
                    &info,
                    Some(HitTarget::LiveGroupDissolve),
                    &mut hits,
                )
            })
            .unwrap();
        let toolbar = Toolbar::new(surface.bounds_dip());
        assert!(!toolbar.contains(1., 1.));
        assert!(toolbar.contains(8., 24.));
        assert_eq!(hits.hit_test(8., 24.), None);
        if width == 252. {
            assert!(!toolbar.contains(161., 3.));
            assert!(toolbar.contains(161., 24.));
            assert_eq!(
                hits.hit_test(42., 24.),
                Some(HitTarget::LiveGroupSyncScroll)
            );
            assert_eq!(hits.hit_test(188., 24.), Some(HitTarget::LiveGroupSwap));
            assert_eq!(hits.hit_test(228., 24.), Some(HitTarget::LiveGroupDissolve));
        }
        for target in [
            HitTarget::LiveGroupSyncScroll,
            HitTarget::LiveGroupSwap,
            HitTarget::LiveGroupDissolve,
        ] {
            let r = hits.bounds_for(target).unwrap();
            assert!(r.w >= 28. && r.h >= 28. && r.right() <= width);
            assert_eq!(
                hits.hit_test(r.x + r.w * 0.5, r.y + r.h * 0.5),
                Some(target)
            );
        }
    }
}

#[test]
fn live_panels_native_drag_keeps_actions_separate_and_seam_accessible() {
    use windows::Win32::UI::WindowsAndMessaging::{GetWindowRect, SendMessageW, WM_CANCELMODE};
    let queue = Rc::new(RefCell::new(VecDeque::new()));
    let chrome = LiveGroupChrome::create(
        HWND::default(),
        Rc::new(GraphicsContext::warp().unwrap()),
        queue.clone(),
        ThemeMode::Light,
    )
    .unwrap();
    let mut group = columns(2).to_info(&[]);
    let bar = chrome.owned_hwnds()[4];
    let rect = || {
        let mut r = windows::Win32::Foundation::RECT::default();
        unsafe { GetWindowRect(bar, &mut r).unwrap() };
        r
    };
    let send = |msg, x: i32, y: i32| unsafe {
        let point = LPARAM(x as u16 as isize | ((y as u16 as isize) << 16));
        SendMessageW(
            bar,
            msg,
            Some(WPARAM(usize::from(msg == WM_MOUSEMOVE))),
            Some(point),
        )
    };
    {
        let mut inner = chrome.inner.borrow_mut();
        inner.dpi = 96;
        inner.group = Some(group.clone());
        layout_and_show(&mut inner);
    }
    let start = rect();
    send(WM_LBUTTONDOWN, 12, 24);
    send(WM_MOUSEMOVE, -88, -36);
    send(WM_LBUTTONUP, 228, 24);
    let moved = rect();
    assert_eq!((moved.left, moved.top), (start.left - 100, start.top - 60));
    send(WM_LBUTTONDOWN, 188, 24);
    send(WM_CANCELMODE, 0, 0);
    send(WM_LBUTTONUP, 188, 24);
    assert!(queue.borrow().is_empty());
    send(WM_LBUTTONDOWN, 12, 24);
    send(
        WM_MOUSEMOVE,
        112,
        group.seams[0].y + group.seams[0].height / 2 - moved.top,
    );
    send(WM_LBUTTONUP, 12, 24);
    let r = rect();
    assert!(r.bottom <= 380 || r.top >= 420);
    send(WM_LBUTTONDOWN, 12, 24);
    send(WM_MOUSEMOVE, -288, 400 - r.top);
    send(WM_LBUTTONUP, 12, 24);
    assert_eq!(rect().top, 376);
    let mut resized = columns(2);
    resized.resize_seam(0, 3100, 1).unwrap();
    chrome.sync_fast_resize(resized.to_info(&[]));
    let adjusted = rect();
    assert_eq!(adjusted.left, r.left - 300);
    assert!(adjusted.bottom <= 380 || adjusted.top >= 420);
    group.work_area = Rect::new(-480, 0, 480, 360);
    group.bounding_box = group.work_area;
    group.seams.clear();
    {
        let mut inner = chrome.inner.borrow_mut();
        inner.dpi = 96;
        inner.capsule_moved = false;
        inner.group = Some(group);
        layout_and_show(&mut inner);
    }
    let narrow = rect();
    assert_eq!(narrow.right - narrow.left, 192);
    assert!(narrow.left >= -480 && narrow.right <= 0 && narrow.bottom <= 304);
    send(WM_LBUTTONDOWN, 170, 24);
    send(WM_LBUTTONUP, 170, 24);
    assert!(matches!(
        queue.borrow_mut().pop_front(),
        Some(LiveGroupAction::Dissolve { restore: true })
    ));
}
