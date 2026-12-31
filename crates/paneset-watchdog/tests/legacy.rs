#![cfg(windows)]

use paneset_platform::watchdog::RecoveryJournal;
use paneset_protocol::{HiddenWindowRecord, HideMethod, WatchdogState, WindowId};
use std::{fs, process::Command, ptr::null_mut};
use windows_sys::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DestroyWindow, IsWindowVisible, SW_SHOWNOACTIVATE, ShowWindow,
    WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_POPUP,
};

#[test]
fn archives_only_resolved_legacy_records_after_the_owner_exits() {
    let mut owner = Command::new("cmd.exe")
        .args(["/d", "/c", "exit 0"])
        .spawn()
        .unwrap();
    assert!(owner.wait().unwrap().success());
    let root = std::env::temp_dir().join(format!(
        "paneset-archive-{}-{}",
        std::process::id(),
        owner.id()
    ));
    fs::create_dir(&root).unwrap();
    let path = root.join("watchdog.json");
    let archive = path.with_extension(format!("legacy-{}.bak", owner.id()));
    let hwnd = unsafe {
        CreateWindowExW(
            WS_EX_NOACTIVATE | WS_EX_TOOLWINDOW,
            windows_sys::core::w!("STATIC"),
            std::ptr::null(),
            WS_POPUP,
            -32000,
            -32000,
            16,
            16,
            null_mut(),
            null_mut(),
            null_mut(),
            null_mut(),
        )
    };
    assert!(!hwnd.is_null());
    let mut state = WatchdogState {
        daemon_pid: owner.id(),
        clean_shutdown: false,
        hidden_windows: vec![HiddenWindowRecord {
            window_id: WindowId(hwnd as u64),
            pid: std::process::id(),
            restore_bounds: None,
            method: HideMethod::WinShowHide,
        }],
    };
    let run = |pid: u32| {
        Command::new(env!("CARGO_BIN_EXE_paneset-watchdog"))
            .arg("--state")
            .arg(&path)
            .arg("--pid")
            .arg(pid.to_string())
            .arg("--archive-resolved")
            .output()
            .unwrap()
            .status
            .success()
    };
    let raw = serde_json::to_vec_pretty(&state).unwrap();
    fs::write(&path, &raw).unwrap();
    assert!(!run(owner.id()));
    assert_eq!(unsafe { IsWindowVisible(hwnd) }, 0);
    assert_eq!(fs::read(&path).unwrap(), raw);
    assert!(!archive.exists());

    unsafe {
        ShowWindow(hwnd, SW_SHOWNOACTIVATE);
    }
    assert_ne!(unsafe { IsWindowVisible(hwnd) }, 0);
    assert!(!run(std::process::id()));
    let held = RecoveryJournal::lock(&path).unwrap();
    assert!(!run(owner.id()));
    drop(held);
    fs::write(&archive, b"existing").unwrap();
    assert!(!run(owner.id()));
    assert_eq!(fs::read(&archive).unwrap(), b"existing");
    fs::remove_file(&archive).unwrap();
    assert!(run(owner.id()));
    assert_eq!(fs::read(&archive).unwrap(), raw);
    assert!(!path.exists());
    fs::remove_file(&archive).unwrap();

    state.hidden_windows[0].pid = owner.id();
    state.hidden_windows[0].method = HideMethod::MacCornerPark;
    fs::write(&path, serde_json::to_vec(&state).unwrap()).unwrap();
    assert!(!run(owner.id()));
    state.hidden_windows[0].method = HideMethod::WinCloak;
    fs::write(&path, serde_json::to_vec(&state).unwrap()).unwrap();
    assert!(run(owner.id()));
    assert_ne!(unsafe { IsWindowVisible(hwnd) }, 0);
    unsafe {
        DestroyWindow(hwnd);
    }
    fs::remove_file(&archive).unwrap();
    fs::remove_file(path.with_extension("lock")).unwrap();
    fs::remove_dir(root).unwrap();
}
