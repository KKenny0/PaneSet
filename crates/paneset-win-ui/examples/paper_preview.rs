#![cfg_attr(windows, windows_subsystem = "windows")]

#[cfg(not(windows))]
fn main() {}

#[cfg(windows)]
fn main() -> Result<(), Box<dyn std::error::Error>> {
    use windows::Win32::System::Com::*;
    paneset_platform::init_process_environment();
    unsafe {
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
    }
    let result = preview::run();
    unsafe {
        CoUninitialize();
    }
    result
}

#[cfg(windows)]
mod preview {
    use paneset_protocol::{DisplayArea, Rect, WindowId, WindowIdentity, WindowInfo};
    use paneset_win_ui::{
        d2d::{GraphicsContext, query_system_theme},
        hud_overview::{HudAction, OverviewHud},
        settings::{AppSettings, ThemePreference},
        settings_window::{SettingsWindow, WM_APP_SETTINGS_CHANGED},
        state::{HudNotice, NoticeSeverity, SettingsTab, Surface1State},
    };
    use std::{cell::RefCell, collections::VecDeque, rc::Rc, time::Instant};
    use windows::{
        Win32::{
            Foundation::{HWND, LPARAM, WPARAM},
            Graphics::{Gdi::*, Imaging::*},
            System::{Com::*, Threading::GetCurrentThreadId},
            UI::WindowsAndMessaging::*,
        },
        core::{HSTRING, Result as WinResult, w},
    };

    const SAMPLES: [(&str, &str); 6] = [
        ("The Alpine Journal", "Google Chrome"),
        ("季度财务分析.xlsx", "Microsoft Excel"),
        ("posts.ts — alpine", "Visual Studio Code"),
        ("Forma · 海报设计", "Figma"),
        ("The Alpine Report.docx", "Microsoft Word"),
        ("风景摄影", "文件资源管理器"),
    ];

    struct Sample {
        hwnd: HWND,
        bitmap: HBITMAP,
    }
    impl Drop for Sample {
        fn drop(&mut self) {
            unsafe {
                if !self.hwnd.is_invalid() {
                    let image =
                        SendMessageW(self.hwnd, STM_SETIMAGE, Some(WPARAM(0)), Some(LPARAM(0)));
                    let _ = DestroyWindow(self.hwnd);
                    if image.0 != 0 && image.0 != self.bitmap.0 as isize {
                        let _ = DeleteObject(HBITMAP(image.0 as _).into());
                    }
                }
                let _ = DeleteObject(self.bitmap.into());
            }
        }
    }
    fn samples() -> WinResult<Vec<Sample>> {
        let bytes =
            include_bytes!("../../../designs/paneset-system/project/assets/Samples/windows.png");
        unsafe {
            let factory: IWICImagingFactory =
                CoCreateInstance(&CLSID_WICImagingFactory, None, CLSCTX_INPROC_SERVER)?;
            let stream = factory.CreateStream()?;
            stream.InitializeFromMemory(bytes)?;
            let decoder = factory.CreateDecoderFromStream(
                &stream,
                std::ptr::null(),
                WICDecodeMetadataCacheOnLoad,
            )?;
            let frame = decoder.GetFrame(0)?;
            let cells = WICConvertBitmapSource(&GUID_WICPixelFormat32bppBGR, &frame)?;
            let mut samples = Vec::with_capacity(SAMPLES.len());
            for (i, (title, _)) in SAMPLES.iter().enumerate() {
                let (y, h) = [(0, 355), (356, 307), (664, 359)][i / 2];
                let w = 768;
                let src = WICRect {
                    X: (i as i32 % 2) * w,
                    Y: y,
                    Width: w,
                    Height: h,
                };
                let info = BITMAPINFO {
                    bmiHeader: BITMAPINFOHEADER {
                        biSize: size_of::<BITMAPINFOHEADER>() as u32,
                        biWidth: w,
                        biHeight: -h,
                        biPlanes: 1,
                        biBitCount: 32,
                        ..Default::default()
                    },
                    ..Default::default()
                };
                let mut bits = std::ptr::null_mut();
                let bitmap = CreateDIBSection(None, &info, DIB_RGB_COLORS, &mut bits, None, 0)?;
                let mut sample = Sample {
                    hwnd: HWND::default(),
                    bitmap,
                };
                cells.CopyPixels(
                    &src,
                    w as u32 * 4,
                    std::slice::from_raw_parts_mut(bits.cast::<u8>(), (w * h * 4) as usize),
                )?;
                sample.hwnd = CreateWindowExW(
                    WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW,
                    w!("STATIC"),
                    &HSTRING::from(*title),
                    WS_POPUP | WINDOW_STYLE(0x0e),
                    -32000,
                    -32000,
                    w,
                    h,
                    None,
                    None,
                    None,
                    None,
                )?;
                SendMessageW(
                    sample.hwnd,
                    STM_SETIMAGE,
                    Some(WPARAM(0)),
                    Some(LPARAM(bitmap.0 as isize)),
                );
                let _ = ShowWindow(sample.hwnd, SW_SHOWNOACTIVATE);
                let _ = UpdateWindow(sample.hwnd);
                samples.push(sample);
            }
            Ok(samples)
        }
    }

    fn overview(
        displays: &[DisplayArea],
        sources: &[Sample],
        prefs: &AppSettings,
        chosen: &[usize],
    ) -> Surface1State {
        let windows = sources
            .iter()
            .enumerate()
            .map(|(i, s)| {
                let (title, app) = SAMPLES[i];
                let screen = if matches!(i, 2 | 3 | 5) && displays.len() > 1 {
                    1
                } else {
                    0
                };
                WindowInfo {
                    identity: WindowIdentity {
                        id: WindowId(s.hwnd.0 as u64),
                        pid: std::process::id(),
                        thread_id: unsafe { GetCurrentThreadId() },
                        started_ticks: 0,
                        class_name: "Static".into(),
                        generation: 1,
                    },
                    title: title.into(),
                    app_name: app.into(),
                    bounds: Rect::new(0, 0, 768, [355, 307, 359][i / 2]),
                    normal_bounds: None,
                    display_id: displays[screen].id,
                    maximized: false,
                    minimized: false,
                    elevated: false,
                    hidden_by_paneset: false,
                }
            })
            .collect();
        let mut state = Surface1State::new(
            displays.to_vec(),
            windows,
            (chosen.first() == Some(&0)).then(|| WindowId(sources[0].hwnd.0 as u64)),
            None,
            vec![],
            prefs.default_layout,
        );
        state.create_live_group = prefs.default_live_group;
        state.gap_px = prefs.gap_px;
        for &i in chosen {
            if state.order_of(i).is_none() {
                state.toggle_candidate(i);
            }
        }
        state
    }
    pub fn run() -> Result<(), Box<dyn std::error::Error>> {
        let mut prefs = AppSettings {
            theme: if std::env::args().any(|s| s == "--dark") {
                ThemePreference::Dark
            } else {
                ThemePreference::Light
            },
            ..Default::default()
        };
        let mut screens = paneset_platform::default_driver().list_displays()?;
        if screens.is_empty() {
            return Err("未检测到显示器".into());
        }
        screens.sort_by_key(|s| !s.is_primary);
        let sources = samples()?;
        let theme = prefs.theme.resolve(query_system_theme());
        let graphics = Rc::new(GraphicsContext::new()?);
        let actions = Rc::new(RefCell::new(VecDeque::new()));
        let host = HWND::default();
        let hud = OverviewHud::create(host, graphics.clone(), actions.clone(), theme)?;
        let settings = SettingsWindow::create(host, graphics.clone(), theme, prefs.clone())?;
        settings.select_tab(SettingsTab::Appearance);
        unsafe {
            SetWindowTextW(hud.hwnd(), w!("PaneSet · 示例窗口"))?;
            SetWindowTextW(settings.hwnd(), w!("PaneSet · 外观预览"))?;
        }
        let mut selected = vec![0];
        if std::env::args().any(|s| s == "--settings") {
            settings.show(prefs.clone(), vec![], None);
        } else {
            hud.show(
                overview(&screens, &sources, &prefs, &selected),
                Instant::now(),
            );
        }
        let mut msg = MSG::default();
        while hud.is_visible() || settings.is_visible() {
            let editing = settings.is_visible();
            let status = unsafe { GetMessageW(&mut msg, None, 0, 0) };
            if status.0 < 0 {
                return Err(windows::core::Error::from_thread().into());
            }
            if status.0 == 0 {
                break;
            }
            unsafe {
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
            if msg.message == WM_APP_SETTINGS_CHANGED || (editing && !settings.is_visible()) {
                prefs = settings.current_settings();
                graphics.set_transparency(prefs.transparency);
                let mode = prefs.theme.resolve(query_system_theme());
                settings.set_theme(mode);
                hud.set_theme(mode);
                if !settings.is_visible() {
                    hud.show(
                        overview(&screens, &sources, &prefs, &selected),
                        Instant::now(),
                    );
                }
            }
            for action in actions.take() {
                match action {
                    HudAction::OpenSettings => settings.show(prefs.clone(), vec![], None),
                    HudAction::SetDefaultLiveGroup(on) => prefs.default_live_group = on,
                    HudAction::QuickMru { count, .. } => {
                        selected = (0..count.min(sources.len())).collect();
                        hud.show(
                            overview(&screens, &sources, &prefs, &selected),
                            Instant::now(),
                        );
                    }
                    HudAction::CommitArrange {
                        window_ids,
                        kind,
                        display_id,
                        ..
                    } => {
                        selected = window_ids
                            .iter()
                            .filter_map(|id| sources.iter().position(|s| s.hwnd.0 as u64 == id.0))
                            .collect();
                        let mut state = overview(&screens, &sources, &prefs, &selected);
                        state.set_layout_kind(kind);
                        state.set_target_display(display_id);
                        state.notice = Some(HudNotice {
                            severity: NoticeSeverity::Info,
                            text: "外观预览只展示示例布局，桌面窗口保持原位。".into(),
                        });
                        hud.show(state, Instant::now());
                    }
                    #[cfg(feature = "panels-preview")]
                    HudAction::ToggleOutputPause | HudAction::Replace { .. } => {}
                    HudAction::Stage(_) | HudAction::ToggleOutput | HudAction::UndoLatest => {}
                }
            }
        }
        Ok(())
    }
}
