//! Stage 2c empirical unfocused mouse-wheel probe harness.
//!
//! Usage (Windows):
//!   cargo run -p paneset-platform --example sync_scroll_probe -- --list
//!   cargo run -p paneset-platform --example sync_scroll_probe -- \
//!       --hwnd <decimal_hwnd> --strategy <child-center|top-level> --delta -120 --steps 5

#[cfg(not(windows))]
fn main() {
    eprintln!("sync_scroll_probe is a Windows-only empirical probe harness.");
}

#[cfg(windows)]
fn main() {
    win_probe::run();
}

#[cfg(windows)]
mod win_probe {
    use std::thread;
    use std::time::Duration;

    use paneset_core::SyncScrollStrategy;
    use paneset_platform::{PlatformDriver, windows::WindowsDriver};
    use paneset_protocol::WindowId;
    use windows_sys::Win32::Foundation::{HWND, POINT, RECT};
    use windows_sys::Win32::Graphics::Gdi::ClientToScreen;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        CWP_SKIPDISABLED, CWP_SKIPINVISIBLE, CWP_SKIPTRANSPARENT, ChildWindowFromPointEx,
        GetClassNameW, GetClientRect, GetCursorPos, GetForegroundWindow,
    };

    fn class_name_of(hwnd: HWND) -> String {
        let mut buf = [0u16; 256];
        let len = unsafe { GetClassNameW(hwnd, buf.as_mut_ptr(), buf.len() as i32) };
        if len <= 0 {
            String::new()
        } else {
            String::from_utf16_lossy(&buf[..len as usize])
        }
    }

    fn deepest_child_class(hwnd: HWND) -> (usize, String) {
        let mut client: RECT = unsafe { std::mem::zeroed() };
        if unsafe { GetClientRect(hwnd, &mut client) } == 0 {
            return (hwnd as usize, class_name_of(hwnd));
        }
        let mut pt = POINT {
            x: (client.left + client.right) / 2,
            y: (client.top + client.bottom) / 2,
        };
        if unsafe { ClientToScreen(hwnd, &mut pt) } == 0 {
            return (hwnd as usize, class_name_of(hwnd));
        }
        let mut cur = hwnd;
        let flags = CWP_SKIPINVISIBLE | CWP_SKIPDISABLED | CWP_SKIPTRANSPARENT;
        for _ in 0..8 {
            let mut local = pt;
            if unsafe { windows_sys::Win32::Graphics::Gdi::ScreenToClient(cur, &mut local) } == 0 {
                break;
            }
            let child = unsafe { ChildWindowFromPointEx(cur, local, flags) };
            if child.is_null() || child == cur {
                break;
            }
            cur = child;
        }
        (cur as usize, class_name_of(cur))
    }

    pub fn run() {
        let args: Vec<String> = std::env::args().skip(1).collect();
        let driver = WindowsDriver::new();

        if args.iter().any(|a| a == "--list") || args.is_empty() {
            let wins = driver.list_windows().expect("list windows");
            for w in wins {
                if w.minimized {
                    continue;
                }
                let hwnd = w.identity.id.0 as usize as HWND;
                let (child_hwnd, child_class) = deepest_child_class(hwnd);
                println!(
                    "hwnd={} | pid={} | app={} | class={} | child_hwnd={} | child_class={} | bounds={}x{}@{},{} | title={}",
                    w.identity.id.0,
                    w.identity.pid,
                    w.app_name,
                    w.identity.class_name,
                    child_hwnd,
                    child_class,
                    w.bounds.width,
                    w.bounds.height,
                    w.bounds.x,
                    w.bounds.y,
                    w.title
                );
            }
            return;
        }

        let mut hwnd_val: Option<u64> = None;
        let mut strategy = SyncScrollStrategy::ChildAtCenter;
        let mut delta: i16 = -120;
        let mut steps: usize = 5;
        let mut interval_ms: u64 = 40;

        let mut i = 0;
        while i < args.len() {
            match args[i].as_str() {
                "--hwnd" => {
                    hwnd_val = args.get(i + 1).and_then(|s| s.parse().ok());
                    i += 2;
                }
                "--strategy" => {
                    if let Some(s) = args.get(i + 1) {
                        strategy = match s.as_str() {
                            "top-level" => SyncScrollStrategy::TopLevel,
                            _ => SyncScrollStrategy::ChildAtCenter,
                        };
                    }
                    i += 2;
                }
                "--delta" => {
                    if let Some(s) = args.get(i + 1) {
                        delta = s.parse().unwrap_or(-120);
                    }
                    i += 2;
                }
                "--steps" => {
                    if let Some(s) = args.get(i + 1) {
                        steps = s.parse().unwrap_or(5);
                    }
                    i += 2;
                }
                "--interval-ms" => {
                    if let Some(s) = args.get(i + 1) {
                        interval_ms = s.parse().unwrap_or(40);
                    }
                    i += 2;
                }
                _ => i += 1,
            }
        }

        let target_id = WindowId(hwnd_val.expect("missing --hwnd <dec>"));
        let target_hwnd = target_id.0 as usize as HWND;
        let top_class = class_name_of(target_hwnd);
        let (child_hwnd, child_class) = deepest_child_class(target_hwnd);

        let fg_before = unsafe { GetForegroundWindow() } as usize;
        let mut cur_before = POINT { x: 0, y: 0 };
        unsafe {
            GetCursorPos(&mut cur_before);
        }

        for step in 0..steps {
            if let Err(err) = driver.send_unfocused_wheel(target_id, delta, false, strategy) {
                eprintln!("step {step} failed: {err}");
                std::process::exit(1);
            }
            thread::sleep(Duration::from_millis(interval_ms));
        }

        thread::sleep(Duration::from_millis(120));
        let fg_after = unsafe { GetForegroundWindow() } as usize;
        let mut cur_after = POINT { x: 0, y: 0 };
        unsafe {
            GetCursorPos(&mut cur_after);
        }

        println!(
            "target_hwnd={} top_class={} child_hwnd={} child_class={} strategy={:?} steps={} delta={} fg_unchanged={} cursor_unchanged={}",
            target_id.0,
            top_class,
            child_hwnd,
            child_class,
            strategy,
            steps,
            delta,
            fg_before == fg_after,
            cur_before.x == cur_after.x && cur_before.y == cur_after.y
        );
    }
}
