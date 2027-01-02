#[cfg(target_os = "macos")]
mod macos_tests {
    use std::io::{BufRead, BufReader, Write};
    use std::process::{Child, Command, Stdio};
    use std::sync::mpsc;
    use std::thread;
    use std::time::{Duration, Instant};

    use paneset_core::{SyncScrollStrategy, WindowOp};
    use paneset_platform::macos::MacOsDriver;
    use paneset_platform::macos::instances::{bind_review, review_matches};
    use paneset_platform::{PlatformDriver, PlatformError};
    use paneset_protocol::{DisplayId, Rect, WindowId};

    struct ChildGuard(Child);

    impl Drop for ChildGuard {
        fn drop(&mut self) {
            let _ = self.0.kill();
            let _ = self.0.wait();
        }
    }

    const SWIFT_WINDOW_HOST: &str = r#"
import AppKit
import Foundation

class HostDelegate: NSObject, NSApplicationDelegate {
    var winA: NSWindow!
    var winB: NSWindow!
    var winPanel: NSPanel!
    var winMin: NSWindow!

    func makeStandardWindow(title: String, frame: NSRect, minSize: NSSize) -> NSWindow {
        let w = NSWindow(
            contentRect: frame,
            styleMask: [.titled, .closable, .miniaturizable, .resizable],
            backing: .buffered,
            defer: false
        )
        w.title = title
        w.minSize = minSize
        w.isReleasedWhenClosed = false
        w.orderBack(nil)
        return w
    }

    func applicationDidFinishLaunching(_ notification: Notification) {
        winA = makeStandardWindow(
            title: "PaneSetTest-A",
            frame: NSRect(x: 120, y: 220, width: 420, height: 320),
            minSize: NSSize(width: 360, height: 260)
        )
        winB = makeStandardWindow(
            title: "PaneSetTest-B",
            frame: NSRect(x: 580, y: 220, width: 420, height: 320),
            minSize: NSSize(width: 240, height: 200)
        )
        winPanel = NSPanel(
            contentRect: NSRect(x: 200, y: 560, width: 260, height: 180),
            styleMask: [.titled, .utilityWindow],
            backing: .buffered,
            defer: false
        )
        winPanel.level = .floating
        winPanel.title = "PaneSetTest-Panel"
        winPanel.isReleasedWhenClosed = false
        winPanel.orderBack(nil)

        winMin = makeStandardWindow(
            title: "PaneSetTest-Min",
            frame: NSRect(x: 160, y: 140, width: 380, height: 280),
            minSize: NSSize(width: 240, height: 200)
        )
        winMin.miniaturize(nil)

        let pid = ProcessInfo.processInfo.processIdentifier
        print("READY \(pid) \(winA.windowNumber) \(winB.windowNumber) \(winPanel.windowNumber) \(winMin.windowNumber)")
        fflush(stdout)

        DispatchQueue.global(qos: .userInitiated).async {
            while let line = readLine() {
                let cmd = line.trimmingCharacters(in: .whitespacesAndNewlines)
                if cmd == "recreate_a" {
                    DispatchQueue.main.sync {
                        self.winA.close()
                        self.winA = self.makeStandardWindow(
                            title: "PaneSetTest-A",
                            frame: NSRect(x: 120, y: 220, width: 420, height: 320),
                            minSize: NSSize(width: 360, height: 260)
                        )
                        print("RECREATED \(self.winA.windowNumber)")
                        fflush(stdout)
                    }
                } else if cmd == "quit" {
                    DispatchQueue.main.async { NSApp.terminate(nil) }
                    return
                }
            }
            DispatchQueue.main.async { NSApp.terminate(nil) }
        }
    }
}

let app = NSApplication.shared
app.setActivationPolicy(.accessory)
let delegate = HostDelegate()
app.delegate = delegate
app.run()
"#;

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
    fn dual_event_stream_instances_are_isolated_and_drop_cleanly() {
        let driver = MacOsDriver::new();
        let (tx1, _rx1) = mpsc::channel();
        let (tx2, _rx2) = mpsc::channel();
        let guard1 = driver.start_event_stream(tx1).expect("stream 1");
        let guard2 = driver.start_event_stream(tx2).expect("stream 2");

        let t0 = Instant::now();
        drop(guard1);
        drop(guard2);
        assert!(
            t0.elapsed() < Duration::from_millis(250),
            "dropping two concurrent EventStreamGuards took {:?}",
            t0.elapsed()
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

    #[test]
    fn self_hosted_appkit_windows_enumeration_instance_binding_and_apply_batch() {
        let mut child = ChildGuard(
            Command::new("swift")
                .args(["-e", SWIFT_WINDOW_HOST])
                .stdin(Stdio::piped())
                .stdout(Stdio::piped())
                .stderr(Stdio::null())
                .spawn()
                .expect("spawn swift AppKit window host"),
        );

        let mut stdin = child.0.stdin.take().expect("child stdin");
        let stdout = child.0.stdout.take().expect("child stdout");
        let mut reader = BufReader::new(stdout);

        let mut ready_line = String::new();
        reader
            .read_line(&mut ready_line)
            .expect("read READY line from swift host");
        let tokens: Vec<&str> = ready_line.split_whitespace().collect();
        assert_eq!(
            tokens.first().copied(),
            Some("READY"),
            "unexpected host output: {ready_line:?}"
        );
        let pid: u32 = tokens[1].parse().expect("pid");
        let win_a = WindowId(tokens[2].parse().expect("winA"));
        let win_b = WindowId(tokens[3].parse().expect("winB"));
        let win_panel = WindowId(tokens[4].parse().expect("winPanel"));
        let _win_min = WindowId(tokens[5].parse().expect("winMin"));

        let driver = MacOsDriver::new();
        let caps = driver.capabilities();

        let deadline = Instant::now() + Duration::from_secs(3);
        let mut listed = Vec::new();
        while Instant::now() < deadline {
            listed = driver.list_windows().expect("list_windows");
            let has_a = listed.iter().any(|w| w.identity.id == win_a);
            let has_b = listed.iter().any(|w| w.identity.id == win_b);
            if has_a && has_b {
                break;
            }
            thread::sleep(Duration::from_millis(50));
        }

        let info_a = listed
            .iter()
            .find(|w| w.identity.id == win_a)
            .expect("self-hosted window A must be enumerated")
            .clone();
        let info_b = listed
            .iter()
            .find(|w| w.identity.id == win_b)
            .expect("self-hosted window B must be enumerated")
            .clone();
        assert_eq!(info_a.identity.pid, pid);
        assert!(info_a.identity.started_ticks > 0);
        assert!(!info_a.minimized);
        assert!(
            !listed.iter().any(|w| w.identity.id == win_panel),
            "floating panel must not be enumerated as standard window"
        );

        let mut id_a = info_a.identity.clone();
        id_a.generation = 1;
        let token_a = bind_review(&id_a).expect("bind_review for live window A");
        assert_ne!(token_a, 0);
        assert_eq!(bind_review(&id_a).expect("idempotent bind_review"), token_a);
        assert!(review_matches(&id_a, token_a));
        assert!(!review_matches(&id_a, token_a.wrapping_add(1)));

        writeln!(stdin, "recreate_a").expect("send recreate_a");
        stdin.flush().expect("flush recreate_a");
        let mut recreated_line = String::new();
        reader
            .read_line(&mut recreated_line)
            .expect("read RECREATED line");
        let rec_tokens: Vec<&str> = recreated_line.split_whitespace().collect();
        assert_eq!(
            rec_tokens.first().copied(),
            Some("RECREATED"),
            "unexpected recreate output: {recreated_line:?}"
        );
        let win_a2 = WindowId(rec_tokens[1].parse().expect("winA2"));
        assert_ne!(win_a2, win_a, "recreated window must get a new CGWindowID");

        let stale_deadline = Instant::now() + Duration::from_secs(2);
        while Instant::now() < stale_deadline && review_matches(&id_a, token_a) {
            thread::sleep(Duration::from_millis(40));
        }
        assert!(
            !review_matches(&id_a, token_a),
            "closed window A must no longer match its old token"
        );

        let mut id_a2 = id_a.clone();
        id_a2.id = win_a2;
        id_a2.generation = 2;
        assert!(
            !review_matches(&id_a2, token_a),
            "recreated same-title window A2 must not match old token"
        );
        let token_a2 = bind_review(&id_a2).expect("bind_review for recreated window A2");
        assert_ne!(token_a2, 0);
        assert!(review_matches(&id_a2, token_a2));

        if !caps.accessibility_trusted {
            let op = WindowOp {
                window_id: win_b,
                pid,
                target_bounds: Rect::new(200, 200, 480, 360),
                current_bounds: info_b.bounds,
                normal_bounds: None,
                source_display: info_b.display_id,
                target_display: info_b.display_id,
                unmaximize: false,
                restore_maximized: false,
                raise: false,
            };
            let res = driver.apply_batch(&[op]);
            assert_eq!(res.len(), 1);
            assert!(!res[0].success);
            assert!(
                res[0].message.contains("辅助功能"),
                "expected Accessibility guidance, got: {}",
                res[0].message
            );
        } else {
            let shrink_op = WindowOp {
                window_id: win_a2,
                pid,
                target_bounds: Rect::new(150, 150, 200, 150),
                current_bounds: info_a.bounds,
                normal_bounds: None,
                source_display: info_a.display_id,
                target_display: info_a.display_id,
                unmaximize: false,
                restore_maximized: false,
                raise: false,
            };
            let shrink_res = driver.apply_batch(&[shrink_op]);
            assert_eq!(shrink_res.len(), 1);
            assert!(
                !shrink_res[0].success,
                "single-window shrink below minSize must report readback mismatch"
            );
            assert!(
                shrink_res[0].message.contains("最小尺寸"),
                "unexpected minSize message: {}",
                shrink_res[0].message
            );

            let display_id: DisplayId = info_a.display_id;
            let arrange_ops = vec![
                WindowOp {
                    window_id: win_a2,
                    pid,
                    target_bounds: Rect::new(100, 120, 460, 340),
                    current_bounds: info_a.bounds,
                    normal_bounds: None,
                    source_display: display_id,
                    target_display: display_id,
                    unmaximize: false,
                    restore_maximized: false,
                    raise: false,
                },
                WindowOp {
                    window_id: win_b,
                    pid,
                    target_bounds: Rect::new(580, 120, 460, 340),
                    current_bounds: info_b.bounds,
                    normal_bounds: None,
                    source_display: display_id,
                    target_display: display_id,
                    unmaximize: false,
                    restore_maximized: false,
                    raise: false,
                },
            ];
            let arrange_res = driver.apply_batch(&arrange_ops);
            assert!(
                arrange_res.iter().all(|r| r.success),
                "arrange failed: {arrange_res:?}"
            );
        }

        let _ = writeln!(stdin, "quit");
        let _ = stdin.flush();
        drop(stdin);
        let status = child.0.wait().expect("wait swift host exit");
        assert!(status.success(), "swift host exited with {status}");
    }

    #[test]
    fn unfocused_wheel_enforces_accessibility_and_target_guards() {
        let driver = MacOsDriver::new();
        let caps = driver.capabilities();
        let result = driver.send_unfocused_wheel(
            WindowId(u32::MAX as u64),
            -120,
            false,
            SyncScrollStrategy::ChildAtCenter,
        );
        match result {
            Err(PlatformError::PermissionDenied(_)) => assert!(!caps.accessibility_trusted),
            Err(PlatformError::OsError(_)) => assert!(caps.accessibility_trusted),
            other => panic!("unexpected unfocused wheel result: {other:?}"),
        }
    }
}
