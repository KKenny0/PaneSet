use super::*;
use crate::{
    d2d::{DCompSurface, GraphicsContext},
    layout_box::DpiScale,
    stage::controls,
    state::{HitMap, HitTarget, HudNotice, NoticeSeverity, Surface1State},
    theme::{Palette, ThemeMode},
};
use paneset_protocol::{ArrangementKind, WindowId};

fn white_frame() -> Rendered {
    let bitmap = unsafe { CreateBitmap(WIDTH, HEIGHT, 1, 32, None) };
    assert!(!bitmap.is_invalid());
    let frame = Rendered {
        bitmap: bitmap.0 as usize,
        size: (WIDTH, HEIGHT),
        requested: Instant::now(),
    };
    let dc = MemoryDc::select(HDC::default(), frame.bitmap).unwrap();
    unsafe {
        PatBlt(dc.0, 0, 0, WIDTH, HEIGHT, WHITENESS).ok().unwrap();
        assert_eq!(GetPixel(dc.0, 0, 0).0, 0xffffff);
    }
    frame
}

#[test]
fn stage_pause_clears_front_and_back() {
    let first = white_frame();
    let second = white_frame();
    let front = MemoryDc::select(HDC::default(), first.bitmap).unwrap();
    let back = MemoryDc::select(HDC::default(), second.bitmap).unwrap();
    for _ in 0..2 {
        Output::blackout(front.0, back.0).unwrap();
        for dc in [front.0, back.0] {
            for (x, y) in [
                (0, 0),
                (WIDTH - 1, 0),
                (WIDTH / 2, HEIGHT / 2),
                (0, HEIGHT - 1),
                (WIDTH - 1, HEIGHT - 1),
            ] {
                assert_eq!(unsafe { GetPixel(dc, x, y) }.0, 0);
            }
        }
    }
}

#[test]
fn stage_pause_rejects_cached_queued_and_late_frames() {
    let (request, _requests) = sync_channel(0);
    let (tx, response) = sync_channel(1);
    let mut capture = Capture {
        request,
        destination: Arc::new(tx),
        response,
        last: Some(white_frame()),
    };
    let old = Arc::clone(&capture.destination);
    old.try_send(Some(white_frame())).unwrap();
    capture.discard();
    assert!(old.try_send(Some(white_frame())).is_err());
    let dc = HDC::default();
    assert!(capture.frame(dc, (WIDTH, HEIGHT)).is_none());
    capture.destination.try_send(Some(white_frame())).unwrap();
    let frame = capture.frame(dc, (WIDTH, HEIGHT)).unwrap();
    assert_eq!(unsafe { GetPixel(frame.0, 0, 0) }.0, 0xffffff);
}

#[test]
fn stage_panels_output_release_and_recovery() {
    let graphics = GraphicsContext::warp().unwrap();
    let mut state =
        Surface1State::new(vec![], vec![], None, None, vec![], ArrangementKind::Columns);
    assert!(!state.stage_output_paused);
    let first = WindowId(22);
    let second = WindowId(33);
    let mut status = StageStatus {
        phase: StagePhase::Active,
        allowed: vec![WindowId(11)],
        hidden: vec![first, second],
        sources: vec![],
        blocked: vec![],
    };
    for (width, dpi, mode) in [
        (548., 96, ThemeMode::Light),
        (548., 144, ThemeMode::Dark),
        (320., 120, ThemeMode::Dark),
        (288., 192, ThemeMode::Light),
    ] {
        let scale = DpiScale::from_dpi(dpi);
        let mut surface = DCompSurface::detached(
            &graphics,
            HWND::default(),
            scale.to_px_i32(width) as u32,
            scale.to_px_i32(130.) as u32,
            dpi,
        )
        .unwrap();
        let pal = Palette::for_mode(mode);
        let mut render = |state: &Surface1State, status: &StageStatus| {
            let mut hits = HitMap::default();
            surface
                .render(&graphics, |p| controls(p, &pal, state, status, &mut hits))
                .unwrap();
            hits
        };
        state.stage_selection = None;
        state.stage_output_active = false;
        state.stage_output_paused = false;
        state.stage_capture_excluded = false;
        state.notice = None;
        status.phase = StagePhase::Active;
        status.allowed = vec![WindowId(11)];
        let hits = render(&state, &status);
        assert!(hits.bounds_for(HitTarget::ToggleOutputPause).is_none());
        if width == 548. {
            for (x, y, target) in [
                (350., 32., HitTarget::ToggleOutput),
                (444., 32., HitTarget::ExitStage),
                (513., 32., HitTarget::CloseHud),
                (28., 80., HitTarget::StageSelect(second)),
                (434., 80., HitTarget::StageSelect(first)),
            ] {
                assert_eq!(hits.hit_test(x, y), Some(target));
            }
            assert_eq!(hits.hit_test(496., 80.), None);
        }
        state.stage_selection = Some(first);
        let hits = render(&state, &status);
        if width == 548. {
            assert_eq!(
                hits.hit_test(496., 80.),
                Some(HitTarget::ReleaseStage(first))
            );
        }
        for target in [
            HitTarget::ToggleOutput,
            HitTarget::ExitStage,
            HitTarget::CloseHud,
            HitTarget::ReleaseStage(first),
            HitTarget::StageSelect(second),
        ] {
            let r = hits.bounds_for(target).unwrap();
            assert!(
                r.w >= 28. && r.h >= 27.5 && r.x >= 0. && r.right() <= width && r.bottom() <= 130.
            );
            assert_eq!(
                hits.hit_test(r.x + r.w * 0.5, r.y + r.h * 0.5),
                Some(target)
            );
        }
        state.stage_output_active = true;
        for paused in [false, true, false] {
            state.stage_output_paused = paused;
            let hits = render(&state, &status);
            let centers = match width as i32 {
                548 => [256., 350., 444., 513.],
                320 => [150., 198., 245., 289.],
                288 => [132., 174., 216., 257.],
                _ => unreachable!(),
            };
            let mut right = 0.;
            for (x, target) in centers.into_iter().zip([
                HitTarget::ToggleOutputPause,
                HitTarget::ToggleOutput,
                HitTarget::ExitStage,
                HitTarget::CloseHud,
            ]) {
                let rect = hits.bounds_for(target).unwrap();
                assert!(rect.x > right && rect.w >= 32. && rect.right() <= width);
                assert_eq!(hits.hit_test(x, 32.), Some(target));
                assert_eq!(hits.hit_test(rect.x - 2., 32.), None);
                right = rect.right();
            }
            if width == 548. {
                assert_eq!(
                    hits.hit_test(496., 80.),
                    Some(HitTarget::ReleaseStage(first))
                );
            }
        }
        state.stage_output_active = false;
        state.stage_selection = Some(WindowId(44));
        state.notice = Some(HudNotice {
            severity: NoticeSeverity::Error,
            text: "无法确认放行列表".into(),
        });
        status.allowed.clear();
        let hits = render(&state, &status);
        assert!(
            hits.bounds_for(HitTarget::ReleaseStage(WindowId(44)))
                .is_none()
        );
        assert!(hits.bounds_for(HitTarget::ToggleOutput).is_none());
        state.stage_output_active = true;
        state.stage_output_paused = true;
        let hits = render(&state, &status);
        assert!(hits.bounds_for(HitTarget::ToggleOutputPause).is_none());
        assert!(hits.bounds_for(HitTarget::ToggleOutput).is_some());
        state.stage_output_active = false;
        state.stage_selection = Some(first);
        status.phase = StagePhase::RecoveryPending;
        let hits = render(&state, &status);
        assert!(hits.bounds_for(HitTarget::ReleaseStage(first)).is_none());
        assert!(hits.bounds_for(HitTarget::StageSelect(second)).is_none());
        assert!(hits.bounds_for(HitTarget::ToggleOutput).is_none());
        assert!(hits.bounds_for(HitTarget::ToggleOutputPause).is_none());
        assert!(hits.bounds_for(HitTarget::ExitStage).is_some());
        assert!(hits.bounds_for(HitTarget::CloseHud).is_some());
    }
}
