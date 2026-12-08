#[cfg(target_os = "macos")]
mod macos_tests {
    use std::process::Command;
    use std::sync::mpsc;
    use std::time::{Duration, Instant};

    use paneset_platform::PlatformDriver;
    use paneset_platform::macos::MacOsDriver;
    use paneset_protocol::Rect;

    #[test]
    fn finding_25_event_stream_guard_drops_immediately() {
        let driver = MacOsDriver::new();
        let (tx, _rx) = mpsc::channel();
        let guard = driver.start_event_stream(tx).expect("start_event_stream");
        let t0 = Instant::now();
        drop(guard);
        let elapsed = t0.elapsed();
        assert!(
            elapsed < Duration::from_millis(100),
            "EventStreamGuard::drop() took {elapsed:?}, expected < 100ms"
        );
    }

    #[test]
    fn finding_27_list_displays_matches_nsscreen_visible_frame() {
        let driver = MacOsDriver::new();
        let displays = driver.list_displays().expect("list_displays");
        let primary = displays
            .iter()
            .find(|d| d.is_primary)
            .expect("primary display");

        let output = Command::new("swift")
            .args([
                "-e",
                r#"
import AppKit
let s = NSScreen.screens[0]
let v = s.visibleFrame
let h = s.frame.height
let cgY = Int((h - (v.origin.y + v.size.height)).rounded())
print("\(Int(v.origin.x.rounded())),\(cgY),\(Int(v.size.width.rounded())),\(Int(v.size.height.rounded()))")
"#,
            ])
            .output()
            .expect("swift NSScreen query");
        assert!(output.status.success(), "swift failed");
        let parts: Vec<i32> = String::from_utf8_lossy(&output.stdout)
            .trim()
            .split(',')
            .map(|s| s.parse().unwrap())
            .collect();
        assert_eq!(parts.len(), 4);
        let expected = Rect::new(parts[0], parts[1], parts[2], parts[3]);
        assert_eq!(primary.work_area, expected);
    }
}
