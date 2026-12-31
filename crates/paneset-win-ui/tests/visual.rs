#[cfg(all(windows, feature = "panels-preview"))]
#[path = "visual/panel_pixels.rs"]
mod panel_pixels;
#[cfg(feature = "panels-preview")]
#[path = "visual/panels.rs"]
mod panels;

#[cfg(windows)]
#[path = "visual/keyboard.rs"]
mod keyboard;
#[cfg(windows)]
use paneset_protocol::*;
#[cfg(windows)]
use paneset_win_ui::{
    d2d::GraphicsContext,
    hud_overview::{HudAction, OverviewHud},
    live_group_chrome::LiveGroupChrome,
    settings::AppSettings,
    settings_window::SettingsWindow,
    state::{Surface1State, TrayPopoverState},
    theme::ThemeMode,
    tray_popover::TrayPopover,
    undo_toast::UndoToast,
};
#[cfg(windows)]
use std::{
    cell::RefCell,
    collections::VecDeque,
    mem::size_of,
    rc::Rc,
    time::{Duration, Instant},
};
#[cfg(windows)]
use windows::Win32::UI::Input::KeyboardAndMouse::{VK_ESCAPE, VK_RETURN};
#[cfg(windows)]
use windows::{
    Win32::{Foundation::*, Graphics::Gdi::*, UI::WindowsAndMessaging::*},
    core::w,
};

#[cfg(windows)]
#[link(name = "user32")]
unsafe extern "system" {
    fn PrintWindow(hwnd: HWND, dc: HDC, flags: u32) -> i32;
}
#[cfg(windows)]
fn dispatch_pending() -> Vec<f64> {
    let mut callbacks = vec![];
    unsafe {
        let mut msg = MSG::default();
        while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
            let start = Instant::now();
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
            if msg.message == paneset_win_ui::thumbnails::WM_SCROLL_READY {
                callbacks.push(start.elapsed().as_secs_f64() * 1000.);
            }
        }
    }
    callbacks
}
#[cfg(windows)]
fn pump(ms: u64) {
    let end = Instant::now() + Duration::from_millis(ms);
    while Instant::now() < end {
        dispatch_pending();
        std::thread::sleep(Duration::from_millis(2));
    }
}
#[cfg(windows)]
#[track_caller]
fn finish_scroll(hud: &OverviewHud) {
    let start = Instant::now();
    while hud.scrolling() {
        assert!(
            start.elapsed() < Duration::from_secs(2),
            "pending thumbnail batch at {:?}",
            hud.scroll_position()
        );
        dispatch_pending();
        if hud.scrolling() {
            unsafe {
                MsgWaitForMultipleObjectsEx(None, 10, QS_ALLINPUT, MWMO_INPUTAVAILABLE);
            }
        }
    }
}
#[cfg(all(windows, feature = "paper-ui", not(feature = "panels-preview")))]
fn check_selection_pixels(name: &str, pixels: &[u8], width: i32, height: i32) {
    use paneset_win_ui::paper::tokens;
    let Some((surface, theme)) = name.rsplit_once('_') else {
        return;
    };
    let points: &[(usize, usize)] = match (surface, width, height) {
        ("hud", 1240, 800) => &[(707, 96), (916, 136), (934, 245)],
        ("settings2", 880, 660) => &[(155, 191), (610, 171), (731, 242), (742, 367)],
        ("settings4", 880, 660) => &[(237, 168), (420, 239)],
        _ => return,
    };
    let [r, g, b, _] = tokens::SELECTION_FILL[usize::from(theme == "dark")].to_be_bytes();
    for &(x, y) in points {
        let i = (y * width as usize + x) * 4;
        assert!(
            pixels[i..i + 3]
                .iter()
                .zip([b, g, r])
                .all(|(&v, w)| v.abs_diff(w) < 9),
            "{name} inconsistent selection fill at ({x},{y})"
        );
    }
}

#[cfg(all(windows, feature = "paper-ui", not(feature = "panels-preview")))]
fn check_settings_pixels(name: &str, pixels: &[u8], width: i32, height: i32) {
    use paneset_win_ui::paper::tokens;
    let Some(tab) = name
        .strip_prefix("settings")
        .and_then(|s| s.split_once('_'))
        .and_then(|(s, _)| s.parse::<usize>().ok())
    else {
        return;
    };
    assert_eq!((width, height), (880, 660));
    let pixel = |x: usize, y: usize| {
        let pos = (y * width as usize + x) * 4;
        [pixels[pos + 2], pixels[pos + 1], pixels[pos]]
    };
    let difference = |a: [u8; 3], b: [u8; 3]| {
        a.iter()
            .zip(b)
            .map(|(&v, w)| v.abs_diff(w) as usize)
            .sum::<usize>()
    };
    let y = [99, 145, 191, 237, 283, 618][tab];
    let fill = pixel(155, y);
    let letters = (y - 10..y + 10)
        .map(|row| {
            (48..138)
                .filter(|&x| difference(pixel(x, row), fill) > 360)
                .count()
        })
        .sum::<usize>();
    assert!(
        letters > 50,
        "{name} unreadable navigation label, {letters} contrasting pixels"
    );
    if tab == 1 {
        assert!(
            difference(pixel(836, 202), pixel(818, 202)) > 360,
            "{name} switch not legible"
        );
    }
    if tab == 4 {
        for (x, index) in [(260, 0), (380, 1), (485, 0), (708, 1)] {
            let [r, g, b, _] = tokens::CANVAS[index].to_be_bytes();
            assert!(
                difference(pixel(x, 168), [r, g, b]) < 30,
                "{name} theme sample at {x}"
            );
        }
        assert!(
            difference(pixel(485, 168), pixel(708, 168)) > 540,
            "{name} insufficient theme separation"
        );
    }
}
#[cfg(windows)]
fn capture(hwnd: HWND, name: &str) {
    pump(275);
    let mut r = RECT::default();
    unsafe {
        GetWindowRect(hwnd, &mut r).unwrap();
        let (width, height) = (r.right - r.left, r.bottom - r.top);
        assert!(width > 0 && height > 0 && IsWindowVisible(hwnd).as_bool());
        #[cfg(feature = "panels-preview")]
        if name.starts_with("hud_")
            && let Some(dir) = std::env::var_os("PANESET_HUD_FRAMES")
        {
            let path = std::path::PathBuf::from(dir).join(format!("{name}_{width}x{height}.bgra"));
            let frame = std::fs::read(&path).unwrap_or_else(|e| panic!("{} {e}", path.display()));
            assert_eq!(frame.len(), (width * height * 4) as usize);
            panel_pixels::record(name, &frame, width, height);
        }
        let folder = std::env::var_os("PANESET_CAPTURE_DIR");
        #[cfg(feature = "panels-preview")]
        let folder = folder.or_else(|| {
            if name.starts_with("hud_") || name.starts_with("group_") {
                None
            } else {
                std::env::var_os("PANESET_PRINT_DIR")
            }
        });
        let Some(folder) = folder else {
            return;
        };
        let info = BITMAPINFO {
            bmiHeader: BITMAPINFOHEADER {
                biSize: size_of::<BITMAPINFOHEADER>() as u32,
                biWidth: width,
                biHeight: -height,
                biPlanes: 1,
                biBitCount: 32,
                biCompression: BI_RGB.0,
                ..Default::default()
            },
            ..Default::default()
        };
        let dc = CreateCompatibleDC(None);
        let mut ptr = std::ptr::null_mut();
        let bitmap = CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut ptr, None, 0).unwrap();
        let old = SelectObject(dc, bitmap.into());
        let group = cfg!(feature = "panels-preview") && name.starts_with("group_");
        let ok = if name.starts_with("hud_") || group {
            let probes = if group {
                [width / 4, width * 161 / 252, width * 208 / 252].map(|x| (x, height / 2))
            } else {
                [(30, 30), (width - 30, height - 30), (260, 161)]
            };
            for (x, y) in probes {
                let hit = WindowFromPoint(POINT {
                    x: r.left + x,
                    y: r.top + y,
                });
                assert!(
                    hit == hwnd || GetWindow(hit, GW_OWNER).ok() == Some(hwnd),
                    "{name} occluded at {x},{y}"
                );
            }
            let screen = GetDC(None);
            let copy = BitBlt(
                dc,
                0,
                0,
                width,
                height,
                Some(screen),
                r.left,
                r.top,
                SRCCOPY | CAPTUREBLT,
            );
            ReleaseDC(None, screen);
            copy.unwrap();
            1
        } else {
            PrintWindow(hwnd, dc, 2)
        };
        let _ = GdiFlush();
        let pixels =
            std::slice::from_raw_parts(ptr.cast::<u8>(), (width * height * 4) as usize).to_owned();
        SelectObject(dc, old);
        let _ = DeleteObject(bitmap.into());
        let _ = DeleteDC(dc);
        assert_ne!(ok, 0);
        #[cfg(all(feature = "paper-ui", not(feature = "panels-preview")))]
        {
            check_settings_pixels(name, &pixels, width, height);
            check_selection_pixels(name, &pixels, width, height);
        }
        #[cfg(not(feature = "panels-preview"))]
        if name.starts_with("hud_") {
            for x in [268, 550] {
                #[cfg(feature = "paper-ui")]
                let swatch = {
                    use paneset_win_ui::paper::tokens::{BADGE_A, BADGE_B};
                    let reversed = ["hud_reordered_", "hud_scroll_", "hud_ten_"]
                        .iter()
                        .any(|prefix| name.starts_with(prefix));
                    let index = usize::from(name.ends_with("_dark"));
                    let color = if (x == 268) != reversed {
                        BADGE_A[index]
                    } else {
                        BADGE_B[index]
                    };
                    let [red, green, blue, _] = color.to_be_bytes();
                    [blue, green, red]
                };
                let badge = |center: i32| {
                    (center - 10..center + 10)
                        .flat_map(|y| (x - 10..x + 10).map(move |u| ((y * width + u) * 4) as usize))
                        .filter(|&i| {
                            #[cfg(feature = "paper-ui")]
                            {
                                pixels[i..i + 3]
                                    .iter()
                                    .zip(swatch)
                                    .all(|(&actual, expected)| actual.abs_diff(expected) < 12)
                            }
                            #[cfg(not(feature = "paper-ui"))]
                            {
                                pixels[i] > 210 && pixels[i + 1] < 135 && pixels[i + 2] < 135
                            }
                        })
                        .count()
                };
                let scrolled = name.starts_with("hud_scroll_");
                let count = badge(if scrolled { 284 } else { 162 });
                assert!(count > 200, "missing selection badge at {x}: {count}");
                if scrolled {
                    assert!(badge(162) < 10, "stale badge at {x}");
                }
            }
        }
        assert!(pixels.iter().any(|v| *v > 0));
        std::fs::write(
            std::path::PathBuf::from(folder).join(format!("{name}_{width}x{height}.bgra")),
            &pixels,
        )
        .unwrap();
        #[cfg(feature = "panels-preview")]
        panel_pixels::record(name, &pixels, width, height);
    }
}

#[cfg(windows)]
struct SampleTimer(std::os::windows::io::OwnedHandle);

#[cfg(windows)]
impl SampleTimer {
    fn new() -> Self {
        use std::os::windows::io::FromRawHandle;
        use windows::Win32::System::Threading::*;
        unsafe {
            let timer = CreateWaitableTimerExW(
                None,
                None,
                CREATE_WAITABLE_TIMER_HIGH_RESOLUTION,
                TIMER_ALL_ACCESS.0,
            )
            .unwrap();
            Self(std::os::windows::io::OwnedHandle::from_raw_handle(timer.0))
        }
    }

    fn wait(&self, delay: Duration) {
        use std::os::windows::io::AsRawHandle;
        use windows::Win32::System::Threading::SetWaitableTimer;
        if delay.is_zero() {
            return;
        }
        let timer = HANDLE(self.0.as_raw_handle());
        let due = -(delay.min(Duration::from_millis(3)).as_nanos().div_ceil(100) as i64);
        unsafe {
            SetWaitableTimer(timer, &due, 0, None, None, false).unwrap();
            assert_ne!(
                MsgWaitForMultipleObjectsEx(Some(&[timer]), 100, QS_ALLINPUT, MWMO_INPUTAVAILABLE),
                WAIT_FAILED
            );
        }
    }
}

#[cfg(windows)]
type PresentSample = (usize, u128, Option<u32>, Option<(u32, u32)>);

#[cfg(windows)]
struct PresentTrace {
    start: Instant,
    samples: Vec<PresentSample>,
}

#[cfg(all(windows, feature = "dwm-profile"))]
fn check_thumbnail_transitions(destination: HWND, source: WindowId) {
    use paneset_win_ui::{
        layout_box::PxRect,
        thumbnails::{ThumbnailRenderer, ThumbnailSlot},
    };
    let mut renderer = ThumbnailRenderer::new(destination).unwrap();
    let rect = PxRect {
        left: 0,
        top: 0,
        right: 200,
        bottom: 200,
    };
    let mut check = |top, updates, hides| {
        let slot = ThumbnailSlot {
            window_id: source,
            slot_px: rect,
            viewport_px: PxRect {
                top,
                bottom: top + 200,
                ..rect
            },
        };
        assert!(renderer.scroll(vec![slot], top as f32));
        let start = Instant::now();
        while renderer.ready().is_none() {
            assert!(start.elapsed() < Duration::from_secs(2));
            dispatch_pending();
            std::thread::sleep(Duration::from_millis(1));
        }
        let timing = renderer.last_timing;
        assert_eq!(
            (timing.update.count, timing.hide.count),
            (updates, hides),
            "viewport top {top}"
        );
        assert_eq!(renderer.active_count(), 1);
    };
    check(0, 1, 0);
    check(0, 0, 0);
    check(185, 0, 1);
    check(190, 0, 0);
    check(220, 0, 0);
    check(185, 0, 0);
    check(0, 1, 0);
    renderer.clear();
    renderer.shutdown();
}

#[cfg(windows)]
fn timing_dir() -> Option<std::ffi::OsString> {
    std::env::var_os("PANESET_TIMING_DIR").or_else(|| std::env::var_os("PANESET_CAPTURE_DIR"))
}

#[cfg(all(windows, feature = "dwm-profile"))]
fn save_timings(theme: &str, timings: &[paneset_win_ui::thumbnails::ThumbnailTiming]) {
    use std::fmt::Write;
    let mut csv = String::from("i,queue_us,delivery_us,end_draw_us,present_us,deferred");
    for name in [
        "register",
        "query",
        "update",
        "hide",
        "unregister",
        "previous_cleanup",
    ] {
        write!(
            csv,
            ",{name}_count,{name}_us,{name}_max_us,{name}_slowest_cycles"
        )
        .unwrap();
    }
    for (i, t) in timings.iter().enumerate() {
        assert!(t.update.count > 0);
        assert!(
            !t.previous_cleanup_failed,
            "DWM cleanup failed before frame {i}"
        );
        if i > 0 {
            assert_eq!(t.previous_cleanup.count as usize, timings[i - 1].deferred);
        }
        write!(
            csv,
            "\n{i},{:.2},{:.2},{},{},{}",
            t.queue_us, t.delivery_us, t.end_draw_us, t.present_us, t.deferred
        )
        .unwrap();
        for metric in [
            t.register,
            t.query,
            t.update,
            t.hide,
            t.unregister,
            t.previous_cleanup,
        ] {
            write!(
                csv,
                ",{},{:.2},{:.2},{}",
                metric.count,
                metric.total_us,
                metric.max_us,
                metric
                    .slowest_cycles
                    .map(|n| n.to_string())
                    .unwrap_or_default()
            )
            .unwrap();
        }
    }
    assert!(timings.iter().any(|t| t.previous_cleanup.count > 0));
    if let Some(dir) = timing_dir() {
        std::fs::write(
            std::path::PathBuf::from(dir).join(format!("{theme}-worker.csv")),
            csv,
        )
        .unwrap();
    }
}

#[cfg(windows)]
impl PresentTrace {
    fn new() -> Self {
        Self {
            start: Instant::now(),
            samples: Vec::with_capacity(2400),
        }
    }

    fn sample(&mut self, hud: &OverviewHud, input: usize) {
        let displayed = hud.display_counters();
        self.samples.push((
            input,
            self.start.elapsed().as_micros(),
            hud.last_present_count(),
            displayed,
        ));
    }

    fn save(&self, theme: &str, phase: &str, baseline: Option<u32>) {
        use std::fmt::Write;
        use windows::Win32::Graphics::Dwm::{DWM_TIMING_INFO, DwmGetCompositionTimingInfo};
        let counters: Vec<_> = self.samples.iter().map(|s| s.3).collect();
        report_presents(phase, baseline, &counters);
        let Some(dir) = timing_dir() else {
            return;
        };
        let mut timing = DWM_TIMING_INFO {
            cbSize: size_of::<DWM_TIMING_INFO>() as u32,
            ..Default::default()
        };
        if unsafe { DwmGetCompositionTimingInfo(HWND::default(), &mut timing) }.is_ok() {
            let rate = timing.rateRefresh;
            let (num, den) = (rate.uiNumerator, rate.uiDenominator);
            println!("{theme} {phase} DWM refresh {num}/{den} Hz");
        }
        let mut csv = String::from("input,elapsed_us,submitted,presented,refresh,baseline\n");
        for &(input, us, submitted, displayed) in &self.samples {
            let field = |v: Option<u32>| v.map(|n| n.to_string()).unwrap_or_default();
            writeln!(
                csv,
                "{input},{us},{},{},{},{}",
                field(submitted),
                field(displayed.map(|v| v.0)),
                field(displayed.map(|v| v.1)),
                field(baseline)
            )
            .unwrap();
        }
        std::fs::write(
            std::path::PathBuf::from(dir).join(format!("{theme}-{phase}.csv")),
            csv,
        )
        .unwrap();
    }
}

#[cfg(windows)]
fn report_presents(label: &str, baseline: Option<u32>, samples: &[Option<(u32, u32)>]) {
    let mut previous: Option<(u32, u32)> = None;
    let mut stale = 0;
    let mut missing = 0;
    let mut skipped = 0;
    let mut repeated = 0;
    let mut gaps = Vec::new();
    for &sample in samples {
        let Some((id, refresh)) = sample else {
            missing += 1;
            previous = None;
            continue;
        };
        if baseline.is_none_or(|start| id.wrapping_sub(start) as i32 <= 0) {
            stale += 1;
            previous = None;
            continue;
        }
        if let Some((last, tick)) = previous {
            if id == last {
                repeated += 1;
                continue;
            }
            if id == last.wrapping_add(1) {
                gaps.push(refresh.wrapping_sub(tick));
            } else {
                skipped += 1;
            }
        }
        previous = sample;
    }
    println!(
        "{label} DXGI baseline {baseline:?} stale {stale} missing {missing} repeated {repeated} discontinuities {skipped} consecutive {} max refresh gap {:?}",
        gaps.len(),
        gaps.iter().max()
    );
}

#[cfg(windows)]
fn click(hwnd: HWND, x: isize, y: isize) {
    unsafe {
        SendMessageW(
            hwnd,
            WM_LBUTTONUP,
            Some(WPARAM(0)),
            Some(LPARAM(x | (y << 16))),
        );
    }
}

#[cfg(windows)]
#[test]
#[ignore = "需要独立 Windows 桌面"]
fn windows_review() {
    let _ = tracing_subscriber::fmt()
        .with_max_level(tracing::Level::DEBUG)
        .with_ansi(false)
        .try_init();
    let graphics = Rc::new(
        match std::env::var("PANESET_TEST_DRIVER").as_deref() {
            Ok("warp") => GraphicsContext::warp(),
            Ok("hardware") => GraphicsContext::hardware(),
            Err(std::env::VarError::NotPresent) => GraphicsContext::new(),
            other => panic!("unexpected PANESET_TEST_DRIVER {other:?}"),
        }
        .unwrap(),
    );
    let host = HWND::default();
    let bounds = Rect::new(0, 40, 1920, 1040);
    let mut bitmaps = Vec::new();
    let windows: Vec<_> = ["浏览器", "工作簿", "编辑器", "设计稿", "报告", "文件夹"]
        .iter()
        .cycle()
        .take(30)
        .enumerate()
        .map(|(idx, name)| {
            let path = std::env::var_os("PANESET_CAPTURE_DIR")
                .map(|f| std::path::PathBuf::from(f).join(format!("sample{idx}.bmp")))
                .filter(|path| path.exists());
            let style = if path.is_some() {
                WINDOW_STYLE(14)
            } else {
                WINDOW_STYLE(0)
            };
            let hwnd = unsafe {
                CreateWindowExW(
                    WS_EX_NOACTIVATE,
                    w!("STATIC"),
                    w!("PaneSet"),
                    WS_POPUP | WS_VISIBLE | style,
                    0,
                    0,
                    600,
                    340,
                    None,
                    None,
                    None,
                    None,
                )
            }
            .unwrap();
            if let Some(file) = path {
                let file = windows::core::HSTRING::from(file.as_os_str());
                unsafe {
                    let bmp =
                        LoadImageW(None, &file, IMAGE_BITMAP, 600, 340, LR_LOADFROMFILE).unwrap();
                    SendMessageW(hwnd, 0x0172, Some(WPARAM(0)), Some(LPARAM(bmp.0 as isize)));
                    bitmaps.push(HBITMAP(bmp.0));
                }
            }
            WindowInfo {
                identity: WindowIdentity {
                    id: WindowId(hwnd.0 as u64),
                    pid: std::process::id(),
                    thread_id: 1,
                    started_ticks: 1,
                    class_name: "Static".into(),
                    generation: 1,
                },
                title: format!("{}  ·  项目资料 {}", name, idx + 1),
                app_name: name.to_string(),
                bounds: Rect::new(0, 0, 600, 340),
                normal_bounds: None,
                display_id: DisplayId(1),
                maximized: false,
                minimized: false,
                elevated: false,
                hidden_by_paneset: false,
            }
        })
        .collect();
    let display = DisplayArea {
        id: DisplayId(1),
        name: "主屏".into(),
        work_area: bounds,
        bounds,
        scale_factor: 1.,
        is_primary: true,
    };
    #[cfg(feature = "panels-preview")]
    let (short_hud, tall_hud, badge) = (
        Rect::new(483, 217, 953, 686),
        Rect::new(313, 160, 1294, 800),
        (302, 103),
    );
    #[cfg(not(feature = "panels-preview"))]
    let (short_hud, tall_hud, badge) = (
        Rect::new(340, 160, 1240, 800),
        Rect::new(340, 160, 1240, 800),
        (268, 162),
    );
    for (theme, suffix) in [(ThemeMode::Dark, "dark"), (ThemeMode::Light, "light")] {
        let actions = Rc::new(RefCell::new(VecDeque::new()));
        let hud = OverviewHud::create(host, graphics.clone(), actions.clone(), theme).unwrap();
        let mut state = Surface1State::new(
            vec![
                display.clone(),
                DisplayArea {
                    id: DisplayId(2),
                    is_primary: false,
                    ..display.clone()
                },
            ],
            windows[..6].to_vec(),
            Some(windows[0].identity.id),
            None,
            vec![],
            ArrangementKind::Automatic,
        );
        state.toggle_candidate(1);
        let backing = unsafe {
            CreateWindowExW(
                WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW,
                w!("STATIC"),
                None,
                WS_POPUP | WS_VISIBLE,
                short_hud.x,
                short_hud.y,
                short_hud.width,
                short_hud.height,
                None,
                None,
                None,
                None,
            )
        }
        .unwrap();
        #[cfg(feature = "dwm-profile")]
        check_thumbnail_transitions(backing, windows[0].identity.id);
        hud.show(state, Instant::now());
        finish_scroll(&hud);
        capture(hud.hwnd(), &format!("hud_{suffix}"));
        println!(
            "{} {} ms {} DWM",
            suffix,
            hud.last_summon_ms(),
            hud.active_thumbnail_count()
        );
        assert_eq!(hud.active_thumbnail_count(), 6);
        unsafe {
            let mut pt = POINT {
                x: badge.0,
                y: badge.1,
            };
            assert!(ClientToScreen(hud.hwnd(), &mut pt).as_bool());
            assert_eq!(WindowFromPoint(pt), hud.hwnd());
            SetWindowPos(
                hud.hwnd(),
                None,
                364,
                174,
                0,
                0,
                SWP_NOZORDER | SWP_NOSIZE | SWP_NOACTIVATE,
            )
            .unwrap();
            SetWindowPos(
                backing,
                Some(hud.hwnd()),
                364,
                174,
                0,
                0,
                SWP_NOSIZE | SWP_NOACTIVATE,
            )
            .unwrap();
        }
        capture(hud.hwnd(), &format!("hud_moved_{suffix}"));
        unsafe {
            use windows::Win32::UI::Input::Ime::{
                CANDIDATEFORM, CFS_CANDIDATEPOS, ImmGetCandidateWindow, ImmGetContext,
                ImmReleaseContext,
            };
            let hwnd = hud.hwnd();
            SendMessageW(hwnd, WM_IME_STARTCOMPOSITION, None, None);
            let context = ImmGetContext(hwnd);
            assert!(!context.0.is_null());
            let mut candidate = CANDIDATEFORM::default();
            let read = ImmGetCandidateWindow(context, 0, &mut candidate);
            let _ = ImmReleaseContext(hwnd, context);
            assert!(read.as_bool());
            assert_eq!(candidate.dwStyle, CFS_CANDIDATEPOS);
            let pt = candidate.ptCurrentPos;
            let field = if cfg!(feature = "panels-preview") {
                671..915
            } else {
                100..600
            };
            assert!(field.contains(&pt.x) && (40..90).contains(&pt.y), "{pt:?}");
            for vk in [VK_RETURN, VK_ESCAPE] {
                keyboard::press(hwnd, 0, vk);
                assert!(hud.is_visible() && actions.borrow().is_empty());
            }
            SendMessageW(hwnd, WM_IME_ENDCOMPOSITION, None, None);
        }
        click(hud.hwnd(), badge.0 as isize, badge.1 as isize);
        pump(165);
        click(hud.hwnd(), badge.0 as isize, badge.1 as isize);
        capture(hud.hwnd(), &format!("hud_reordered_{suffix}"));
        #[cfg(feature = "panels-preview")]
        {
            click(hud.hwnd(), 207, 578);
            capture(hud.hwnd(), &format!("hud_sidebar_{suffix}"));
            click(hud.hwnd(), 861, 303);
            click(hud.hwnd(), 739, 238);
            click(hud.hwnd(), 277, 578);
            click(hud.hwnd(), 502, 578);
            click(hud.hwnd(), 738, 578);
            capture(hud.hwnd(), &format!("hud_linked_{suffix}"));
            assert!(matches!(
                actions.borrow_mut().pop_front(),
                Some(HudAction::SetDefaultLiveGroup(true))
            ));
            keyboard::press(
                hud.hwnd(),
                paneset_win_ui::settings::MOD_ALT_BIT,
                windows::Win32::UI::Input::KeyboardAndMouse::VK_O,
            );
            capture(hud.hwnd(), &format!("hud_sidebar_linked_{suffix}"));
            click(hud.hwnd(), 739, 238);
        }
        unsafe { DestroyWindow(backing).unwrap() };
        keyboard::press(hud.hwnd(), 0, VK_RETURN);
        assert!(
            matches!(actions.borrow().back(),Some(HudAction::CommitArrange{window_ids,..}) if window_ids==&[windows[1].identity.id,windows[0].identity.id]),
            "重新选择首窗后确认排布，实际操作为 {:?}",
            actions.borrow().back()
        );
        #[cfg(feature = "panels-preview")]
        assert!(matches!(
            actions.borrow().back(),
            Some(HudAction::CommitArrange {
                kind: ArrangementKind::MainAndOthers,
                create_live_group: true,
                gap: Some(12),
                ..
            })
        ));
        assert!(!hud.is_visible());
        let mut state = Surface1State::new(
            vec![display.clone()],
            windows.clone(),
            Some(windows[0].identity.id),
            None,
            vec![],
            ArrangementKind::Grid,
        );
        for i in 1..6 {
            state.toggle_candidate(i);
        }
        hud.show(state, Instant::now());
        finish_scroll(&hud);
        pump(250);
        assert!(hud.is_visible() && hud.active_thumbnail_count() > 0);
        let mut idle = Vec::with_capacity(300);
        for _ in 0..300 {
            let start = Instant::now();
            unsafe {
                windows::Win32::Graphics::Dwm::DwmFlush().unwrap();
            }
            idle.push(start.elapsed().as_secs_f64() * 1000.);
            dispatch_pending();
        }
        idle.sort_by(f64::total_cmp);
        println!(
            "{suffix} idle DwmFlush p50 {:.2} p95 {:.2} p99 {:.2} max {:.2}",
            idle[149], idle[284], idle[296], idle[299]
        );
        let mut samples = Vec::with_capacity(300);
        let mut inputs = Vec::new();
        let mut frames = Vec::new();
        let mut pt = POINT { x: 100, y: 200 };
        unsafe { assert!(ClientToScreen(hud.hwnd(), &mut pt).as_bool()) }
        let mut peak_thumbnails = 0;
        let baseline = hud.last_present_count();
        let mut trace = PresentTrace::new();

        #[cfg(feature = "dwm-profile")]
        let mut timings = Vec::with_capacity(300);
        let dynamic = std::env::var_os("PANESET_DYNAMIC_SOURCES").is_some();
        let mut last = Instant::now();
        #[cfg(feature = "panels-preview")]
        let mut expected_scroll = 0_f32;
        for i in 0..300 {
            if dynamic {
                let text = windows::core::HSTRING::from(format!("PaneSet {i}"));
                for window in windows.iter().skip(i % 3).step_by(3) {
                    let source = HWND(window.identity.id.0 as *mut _);
                    unsafe {
                        SetWindowTextW(source, &text).unwrap();
                        assert!(UpdateWindow(source).as_bool());
                    }
                }
            }
            let sign = if i % 60 < 30 { -120i16 } else { 120 };
            let t = Instant::now();
            unsafe {
                SendMessageW(
                    hud.hwnd(),
                    WM_MOUSEWHEEL,
                    Some(WPARAM((sign as u16 as usize) << 16)),
                    Some(LPARAM(((pt.y as isize) << 16) | (pt.x as u16 as isize))),
                );
            }
            assert!(unsafe { UpdateWindow(hud.hwnd()) }.as_bool());
            finish_scroll(&hud);
            assert!(hud.is_visible() && hud.active_thumbnail_count() > 0);
            #[cfg(feature = "panels-preview")]
            {
                expected_scroll =
                    (expected_scroll + if sign < 0 { 56. } else { -56. }).clamp(0., 920.);
                assert_eq!(hud.scroll_position(), Some(expected_scroll), "frame {i}");
            }
            #[cfg(not(feature = "panels-preview"))]
            assert_eq!(
                hud.scroll_position(),
                Some((30 - ((i as i32 % 60 + 1) - 30).abs()) as f32 * 56.)
            );
            inputs.push(t.elapsed().as_secs_f64() * 1000.);
            let flush = Instant::now();
            unsafe {
                windows::Win32::Graphics::Dwm::DwmFlush().unwrap();
            }
            let now = Instant::now();
            frames.push(now.duration_since(last).as_secs_f64() * 1000.);
            let (sync, paint) = hud.last_scroll_ms();
            #[cfg(feature = "dwm-profile")]
            timings.push(hud.thumbnail_timing());
            samples.push((
                i,
                sync,
                paint,
                inputs[i],
                now.duration_since(flush).as_secs_f64() * 1000.,
                frames[i],
                hud.active_thumbnail_count(),
            ));
            peak_thumbnails = peak_thumbnails.max(hud.active_thumbnail_count());
            trace.sample(&hud, i);
            last = now;
        }
        println!(
            "{suffix} peak registered thumbnails {peak_thumbnails}/{}",
            windows.len()
        );
        assert!(peak_thumbnails < windows.len());
        trace.save(suffix, "continuous", baseline);
        #[cfg(feature = "dwm-profile")]
        save_timings(suffix, &timings);

        let p95 = |mut values: Vec<f64>| {
            values.sort_by(f64::total_cmp);
            values[284]
        };
        println!(
            "{suffix} P95 ms DWM worker {:.2} paint {:.2} DwmFlush wait {:.2}",
            p95(samples.iter().map(|s| s.1).collect()),
            p95(samples.iter().map(|s| s.2).collect()),
            p95(samples.iter().map(|s| s.4).collect())
        );
        let mut over = [0; 4];
        for &(_, worker, paint, request, wait, total, _) in &samples {
            if total <= 1000. / 60. {
                continue;
            }
            let stages = [worker, paint, wait, total - wait - worker - paint];
            let largest = stages
                .iter()
                .enumerate()
                .max_by(|a, b| a.1.total_cmp(b.1))
                .unwrap()
                .0;
            over[largest] += 1;
            if total > 1000. / 30. {
                println!(
                    "{suffix} long interval {total:.2} worker {worker:.2} paint {paint:.2} wait {wait:.2} request {request:.2}"
                );
            }
        }
        println!(
            "{suffix} intervals over 16.67ms by largest stage [worker, paint, flush, other] {over:?}"
        );
        if let Some(dir) = timing_dir() {
            let csv = samples
                .iter()
                .map(|(i, s, p, t, w, f, n)| format!("{i},{s},{p},{t},{w},{f},{n}"))
                .collect::<Vec<_>>()
                .join("\n");
            std::fs::write(
                std::path::PathBuf::from(dir).join(format!("{suffix}.csv")),
                format!("i,sync,paint,input,wait,total,count\n{csv}"),
            )
            .unwrap();
        }
        inputs.sort_by(f64::total_cmp);
        frames.sort_by(f64::total_cmp);
        println!(
            "{suffix} 30 windows request-to-paint p95 {:.2} ms, DwmFlush interval median {:.2} p95 {:.2} max {:.2} ms",
            inputs[284], frames[149], frames[284], frames[299]
        );
        let mut continuous = Vec::new();
        let mut callbacks = Vec::new();
        let baseline = hud.last_present_count();
        let timer = SampleTimer::new();
        let mut starts = Vec::with_capacity(180);
        let mut trace = PresentTrace::new();
        let mut tick = Instant::now();
        for i in 0..180 {
            let delta = if i % 60 < 30 { -120i16 } else { 120 };
            trace.sample(&hud, i);
            let start = Instant::now();
            unsafe {
                SendMessageW(
                    hud.hwnd(),
                    WM_MOUSEWHEEL,
                    Some(WPARAM((delta as u16 as usize) << 16)),
                    Some(LPARAM(((pt.y as isize) << 16) | (pt.x as u16 as isize))),
                );
                assert!(UpdateWindow(hud.hwnd()).as_bool());
            }
            assert!(hud.is_visible());
            continuous.push(start.elapsed().as_secs_f64() * 1000.);
            starts.push(start);
            trace.sample(&hud, i);
            tick += Duration::from_secs_f64(1. / 60.);
            while Instant::now() < tick {
                callbacks.extend(dispatch_pending());
                trace.sample(&hud, i);
                let delay = tick.saturating_duration_since(Instant::now());
                timer.wait(delay);
            }
        }
        finish_scroll(&hud);
        for _ in 0..12 {
            dispatch_pending();
            trace.sample(&hud, 180);
            std::thread::sleep(Duration::from_millis(3));
        }
        trace.save(suffix, "paced", baseline);
        continuous.sort_by(f64::total_cmp);
        callbacks.sort_by(f64::total_cmp);
        assert!(!callbacks.is_empty());
        println!(
            "{suffix} completion count {} p95 {:.2} max {:.2} over-budget {}",
            callbacks.len(),
            callbacks[(callbacks.len() - 1) * 95 / 100],
            callbacks.last().unwrap(),
            callbacks.iter().filter(|v| **v > 1000. / 60.).count()
        );
        let mut intervals: Vec<_> = starts
            .windows(2)
            .map(|p| (p[1] - p[0]).as_secs_f64() * 1000.)
            .collect();
        intervals.sort_by(f64::total_cmp);
        println!(
            "{suffix} input intervals ms p50 {:.2} p95 {:.2} max {:.2} over 20ms {}",
            intervals[89],
            intervals[169],
            intervals[178],
            intervals.iter().filter(|v| **v > 20.).count()
        );
        println!(
            "{suffix} paced 60Hz 180 input dispatches p95 {:.2} p99 {:.2} max {:.2} over-budget {}",
            continuous[170],
            continuous[178],
            continuous[179],
            continuous.iter().filter(|t| **t > 1000. / 60.).count(),
        );
        for _ in 0..12 {
            unsafe {
                SendMessageW(
                    hud.hwnd(),
                    WM_MOUSEWHEEL,
                    Some(WPARAM((-30i16 as u16 as usize) << 16)),
                    Some(LPARAM(((pt.y as isize) << 16) | (pt.x as u16 as isize))),
                );
            }
        }
        assert_eq!(hud.scroll_position(), Some(0.));
        unsafe {
            assert!(UpdateWindow(hud.hwnd()).as_bool());
        }
        finish_scroll(&hud);
        assert_eq!(hud.scroll_position(), Some(168.));
        let wheel = |delta: i16| unsafe {
            SendMessageW(
                hud.hwnd(),
                WM_MOUSEWHEEL,
                Some(WPARAM((delta as u16 as usize) << 16)),
                Some(LPARAM(((pt.y as isize) << 16) | (pt.x as u16 as isize))),
            );
            assert!(UpdateWindow(hud.hwnd()).as_bool());
        };
        wheel(-120);
        wheel(120);
        wheel(120);
        finish_scroll(&hud);
        assert_eq!(hud.scroll_position(), Some(112.));
        #[cfg(feature = "panels-preview")]
        {
            use windows::Win32::UI::Input::KeyboardAndMouse::{VK_Q, VK_Z};
            keyboard::press(hud.hwnd(), 0, VK_Q);
            keyboard::press(hud.hwnd(), paneset_win_ui::settings::MOD_CTRL_BIT, VK_Z);
            assert_eq!(hud.scroll_position(), Some(112.));
        }
        capture(hud.hwnd(), &format!("hud_scroll_{suffix}"));
        #[cfg(feature = "panels-preview")]
        {
            click(hud.hwnd(), 207, 692);
            capture(hud.hwnd(), &format!("hud_sidebar_scroll_{suffix}"));
            click(hud.hwnd(), 1020, 286);
            assert_eq!(hud.scroll_position(), Some(112.));
        }
        wheel(-120);
        hud.hide();
        assert_eq!(hud.scroll_position(), None);
        assert!(!hud.scrolling());
        assert_eq!(hud.active_thumbnail_count(), 0);
        let mut many = Surface1State::new(
            vec![display.clone()],
            windows.clone(),
            None,
            None,
            vec![],
            ArrangementKind::Grid,
        );
        for i in (0..10).rev() {
            many.toggle_candidate(i);
        }
        assert_eq!(many.order_of(0), Some(10));
        let backing = unsafe {
            CreateWindowExW(
                WS_EX_TOPMOST | WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW,
                w!("STATIC"),
                None,
                WS_POPUP | WS_VISIBLE,
                tall_hud.x,
                tall_hud.y,
                tall_hud.width,
                tall_hud.height,
                None,
                None,
                None,
                None,
            )
        }
        .unwrap();
        hud.show(many, Instant::now());
        wheel(-120);
        finish_scroll(&hud);
        assert_eq!(hud.scroll_position(), Some(56.));
        wheel(120);
        finish_scroll(&hud);
        assert_eq!(hud.scroll_position(), Some(0.));
        #[cfg(feature = "panels-preview")]
        keyboard::press(
            hud.hwnd(),
            0,
            windows::Win32::UI::Input::KeyboardAndMouse::VK_UP,
        );
        capture(hud.hwnd(), &format!("hud_ten_{suffix}"));
        #[cfg(feature = "panels-preview")]
        {
            click(hud.hwnd(), 207, 692);
            capture(hud.hwnd(), &format!("hud_sidebar_ten_{suffix}"));
        }
        hud.hide();
        unsafe {
            DestroyWindow(backing).unwrap();
        }
        #[cfg(feature = "paper-ui")]
        for situation in ["empty", "search", "target"] {
            let mut empty = Surface1State::new(
                vec![
                    display.clone(),
                    DisplayArea {
                        id: DisplayId(2),
                        is_primary: false,
                        ..display.clone()
                    },
                ],
                if situation == "empty" {
                    vec![]
                } else {
                    windows[..2].to_vec()
                },
                None,
                None,
                vec![],
                ArrangementKind::Automatic,
            );
            if situation == "search" {
                assert!(empty.search.on_char('空'));
            }
            if situation == "target" {
                empty.target_display = DisplayId(2);
                empty.scope = paneset_win_ui::state::WindowScope::TargetScreen;
            }
            hud.show(empty, Instant::now());
            finish_scroll(&hud);
            capture(hud.hwnd(), &format!("{situation}_{suffix}"));
            assert_eq!(hud.active_thumbnail_count(), 0, "{situation}");
            if situation != "empty" {
                #[cfg(feature = "panels-preview")]
                click(hud.hwnd(), 476, 359);
                #[cfg(not(feature = "panels-preview"))]
                click(hud.hwnd(), 440, 499);
                pump(240);
                finish_scroll(&hud);
                capture(hud.hwnd(), &format!("{situation}_cleared_{suffix}"));
                assert_eq!(hud.active_thumbnail_count(), 2, "{situation} did not clear");
            }
            hud.hide();
        }
        actions.borrow_mut().clear();
        keyboard::check(&hud, &windows, &display, &actions);
        #[cfg(feature = "panels-preview")]
        {
            keyboard::compact(&hud, &windows, &display, &actions, suffix);
            let mut stage = Surface1State::new(
                vec![display.clone()],
                windows[..6].to_vec(),
                Some(windows[0].identity.id),
                None,
                vec![],
                ArrangementKind::Automatic,
            );
            stage.toggle_candidate(1);
            stage.stage = Some(StageStatus {
                phase: StagePhase::Idle,
                sources: vec![],
                allowed: vec![],
                hidden: vec![],
                blocked: vec![],
            });
            hud.show(stage, Instant::now());
            finish_scroll(&hud);
            capture(hud.hwnd(), &format!("hud_stage_{suffix}"));
            click(hud.hwnd(), 871, 706);
            assert!(
                matches!(actions.borrow_mut().pop_front(), Some(HudAction::Stage(Command::StageEnter{allow}))
                if allow==[windows[0].identity.id,windows[1].identity.id])
            );
            assert!(actions.borrow().is_empty());
            hud.hide();
        }
        let settings =
            SettingsWindow::create(host, graphics.clone(), theme, AppSettings::default()).unwrap();
        settings.show(AppSettings::default(), vec![], None);
        for (i, y) in [95, 143, 189, 235, 281, 601].into_iter().enumerate() {
            click(settings.hwnd(), 90, y);
            capture(settings.hwnd(), &format!("settings{i}_{suffix}"));
        }
        click(settings.hwnd(), 90, 189);
        #[cfg(feature = "panels-preview")]
        {
            assert_eq!(settings.current_settings().drag_modifier.label(), "Alt");
            for x in [630, 690, 750] {
                click(settings.hwnd(), x, 378);
            }
            assert_eq!(
                settings.current_settings().drag_modifier.label(),
                "Ctrl+Shift"
            );
        }
        #[cfg(not(feature = "panels-preview"))]
        click(settings.hwnd(), 630, 378);
        click(settings.hwnd(), 690, 378);
        click(settings.hwnd(), 750, 378);
        assert_eq!(
            settings.current_settings().drag_modifier.label(),
            "Ctrl+Alt"
        );
        capture(settings.hwnd(), &format!("modifier_{suffix}"));
        #[cfg(feature = "panels-preview")]
        {
            click(settings.hwnd(), 90, 143);
            capture(settings.hwnd(), &format!("key_modifier_{suffix}"));
            click(settings.hwnd(), 704, 140);
            capture(settings.hwnd(), &format!("key_record_{suffix}"));
            keyboard::press(settings.hwnd(), 0, VK_ESCAPE);
            assert!(settings.is_visible());
            assert_eq!(
                settings.current_settings().hotkeys,
                AppSettings::default().hotkeys
            );
        }
        click(settings.hwnd(), 90, 281);
        if paneset_win_ui::d2d::resolve_backdrop()
            != paneset_win_ui::theme::BackdropKind::SolidFallback
        {
            let y = 307;
            let slider = |msg, x: isize| unsafe {
                SendMessageW(settings.hwnd(), msg, None, Some(LPARAM(x | (y << 16))))
            };
            slider(WM_LBUTTONDOWN, 540);
            slider(WM_MOUSEMOVE, 754);
            assert_eq!(settings.current_settings().transparency, None);
            keyboard::press(settings.hwnd(), 0, VK_ESCAPE);
            assert!(settings.is_visible());
            assert_eq!(settings.current_settings().transparency, None);
            slider(WM_LBUTTONDOWN, 540);
            slider(WM_MOUSEMOVE, 635);
            slider(WM_LBUTTONUP, 635);
            assert_eq!(settings.current_settings().transparency, Some(20));
            click(settings.hwnd(), 779, y);
            assert_eq!(settings.current_settings().transparency, Some(21));
            capture(settings.hwnd(), &format!("transparency_{suffix}"));
            let path = std::env::temp_dir().join(format!(
                "paneset-custom-{}-{suffix}.json",
                std::process::id()
            ));
            settings.current_settings().save_atomic(&path).unwrap();
            let (loaded, warn) = AppSettings::load_or_default(&path);
            assert!(warn.is_none());
            assert_eq!(loaded, settings.current_settings());
            std::fs::remove_file(path).unwrap();
            settings.hide();
            settings.show(loaded, vec![], None);
            click(settings.hwnd(), 90, 281);
            assert_eq!(settings.current_settings().transparency, Some(21));
            click(settings.hwnd(), 750, 620);
            assert_eq!(settings.current_settings().transparency, None);
            assert_eq!(
                settings.current_settings().drag_modifier.label(),
                "Ctrl+Alt"
            );
        }
        click(settings.hwnd(), 90, 189);
        click(settings.hwnd(), 750, 620);
        #[cfg(feature = "panels-preview")]
        assert_eq!(settings.current_settings().drag_modifier.label(), "Alt");
        #[cfg(not(feature = "panels-preview"))]
        assert_eq!(settings.current_settings().drag_modifier.label(), "Shift");
        for y in [95, 143, 281, 189, 235] {
            click(settings.hwnd(), 90, y);
        }
        for enabled in [true, false, true] {
            click(settings.hwnd(), 820, 174);
            assert_eq!(settings.current_settings().default_live_group, enabled);
        }
        click(settings.hwnd(), 750, 620);
        assert!(!settings.current_settings().default_live_group);
        settings.hide();
        let tray = TrayPopover::create(host, graphics.clone(), theme).unwrap();
        tray.show(TrayPopoverState::default(), Some(POINT { x: 1000, y: 100 }));
        capture(tray.hwnd(), &format!("tray_{suffix}"));
        #[cfg(feature = "paper-ui")]
        {
            let mut normal = RECT::default();
            unsafe {
                GetClientRect(tray.hwnd(), &mut normal).unwrap();
            }
            tray.hide();
            let long = paneset_win_ui::settings::HotkeyCombo::new(15, 0x08);
            let mut prefs = AppSettings::default();
            prefs.hotkeys.undo.combo = long;
            settings.select_tab(paneset_win_ui::state::SettingsTab::Shortcuts);
            settings.show(prefs.clone(), vec![], None);
            capture(settings.hwnd(), &format!("key_long_{suffix}"));
            settings.hide();
            let state = TrayPopoverState {
                hotkeys: prefs.hotkeys,
                ..Default::default()
            };
            tray.show(state, Some(POINT { x: 1000, y: 100 }));
            capture(tray.hwnd(), &format!("tray_long_{suffix}"));
            let mut large = RECT::default();
            unsafe {
                GetClientRect(tray.hwnd(), &mut large).unwrap();
            }
            assert!(large.bottom >= normal.bottom && large.right == normal.right);
        }
        tray.hide();
        #[cfg(feature = "panels-preview")]
        panel_pixels::manual_selection(&tray, suffix);
        let snapshots = (1..=4)
            .map(|id| SnapshotSummary {
                id,
                created_unix_ms: 1,
                label: format!("排布 {id}"),
                kind: SnapshotKind::Arrange,
                window_count: 2,
            })
            .collect();
        tray.show(
            TrayPopoverState {
                snapshots,
                ..Default::default()
            },
            Some(POINT { x: 1000, y: 100 }),
        );
        capture(tray.hwnd(), &format!("history_{suffix}"));
        #[cfg(feature = "panels-preview")]
        panel_pixels::restore_last(&tray, 4);
        tray.hide();
        let toast = UndoToast::create(host, graphics.clone(), theme).unwrap();
        toast.show(bounds, 96, "已排布 2 个窗口".into(), "Ctrl+Alt+Z".into());
        capture(toast.hwnd(), &format!("toast_{suffix}"));
        #[cfg(feature = "panels-preview")]
        panel_pixels::check_toast(&toast, true);
        toast.hide();
        #[cfg(feature = "paper-ui")]
        {
            let label = paneset_win_ui::settings::HotkeyCombo::new(15, 0x08).format_label();
            toast.show(bounds, 96, "已排布 2 个窗口".into(), label);
            capture(toast.hwnd(), &format!("toast_long_{suffix}"));
            toast.hide();
        }
        #[cfg(feature = "panels-preview")]
        {
            toast.show(bounds, 96, "已恢复上次排布".into(), String::new());
            capture(toast.hwnd(), &format!("restored_{suffix}"));
            panel_pixels::check_toast(&toast, false);
            toast.hide();
        }
        let group_actions = Rc::new(RefCell::new(VecDeque::new()));
        let chrome =
            LiveGroupChrome::create(host, graphics.clone(), group_actions.clone(), theme).unwrap();
        chrome.sync(Some(LiveGroupInfo {
            id: 1,
            display_id: DisplayId(1),
            work_area: bounds,
            kind: ArrangementKind::Columns,
            gap: 12,
            member_ids: windows.iter().take(2).map(|w| w.identity.id).collect(),
            member_bounds: vec![Rect::new(0, 40, 954, 1040), Rect::new(966, 40, 954, 1040)],
            bounding_box: bounds,
            seams: vec![],
            sync_scroll: false,
            sync_scroll_eligible: false,
            sync_scroll_reason: None,
            origin_snapshot_id: None,
        }));
        capture(chrome.owned_hwnds()[4], &format!("group_{suffix}"));
        let bar = chrome.owned_hwnds()[4];
        unsafe {
            use windows::Win32::UI::Input::KeyboardAndMouse::GetCapture;
            #[cfg(feature = "panels-preview")]
            let grip = panel_pixels::check_group_hits(bar, &group_actions);
            #[cfg(not(feature = "panels-preview"))]
            let grip = LPARAM(10 | (10 << 16));
            SendMessageW(bar, WM_LBUTTONDOWN, None, Some(grip));
            assert_eq!(GetCapture(), bar);
            SendMessageW(bar, WM_MOUSEMOVE, None, Some(LPARAM(20 | (20 << 16))));
            click(bar, 20, 20);
            assert_ne!(GetCapture(), bar);
        }
        chrome.sync(None);
        use paneset_core::{
            drag::DragZoneView,
            layout::{DEFAULT_GAP, zones},
        };
        use paneset_win_ui::{
            drag_overlay::{DragOverlay, DragOverlayFrame},
            layout_box::{DpiScale, compute_drag_toolbar},
        };
        let overlay = DragOverlay::create(host, graphics.clone(), theme).unwrap();
        let active_template = ZoneTemplate::MainAndSide;
        let work_area = Rect::new(0, 40, 1280, 720);
        overlay.show_or_update(DragOverlayFrame {
            work_area,
            dpi: 96,
            active_template,
            hit_zone: Some(0),
            source_title: "项目资料".into(),
            #[cfg(feature = "panels-preview")]
            modifier_label: settings.current_settings().drag_modifier.label().into(),
            #[cfg(not(feature = "panels-preview"))]
            modifier_label: "Shift".into(),
            view: DragZoneView {
                work_area,
                zones: zones(work_area, active_template, DEFAULT_GAP).unwrap(),
                toolbar: compute_drag_toolbar(work_area, DpiScale::from_dpi(96)),
            },
        });
        capture(overlay.hwnd(), &format!("drop_{suffix}"));
        overlay.hide();

        let mut closed = windows[0].clone();
        closed.identity.id = WindowId(backing.0 as usize as u64);
        let state = Surface1State::new(
            vec![display.clone()],
            vec![closed, windows[1].clone()],
            None,
            None,
            vec![],
            ArrangementKind::Grid,
        );
        hud.show(
            Surface1State::new(
                vec![display.clone()],
                windows.clone(),
                None,
                None,
                vec![],
                ArrangementKind::Grid,
            ),
            Instant::now(),
        );
        hud.hide();
        hud.show(state, Instant::now());
        finish_scroll(&hud);
        assert!(hud.is_visible());
        assert_eq!(hud.active_thumbnail_count(), 1);
        hud.hide();
    }
    for info in windows {
        unsafe { DestroyWindow(HWND(info.identity.id.0 as *mut _)).unwrap() }
    }
    for bmp in bitmaps {
        unsafe {
            let _ = DeleteObject(bmp.into());
        }
    }
    #[cfg(feature = "panels-preview")]
    panel_pixels::finish();
}
