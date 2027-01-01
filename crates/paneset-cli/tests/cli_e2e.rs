use std::process::Command;

#[test]
fn cli_rejects_mru_count_less_than_two_before_ipc() {
    for bad in ["0", "1"] {
        let out = Command::new(env!("CARGO_BIN_EXE_paneset"))
            .args(["mru", "--count", bad])
            .output()
            .expect("run paneset mru");
        assert!(
            !out.status.success(),
            "paneset mru --count {bad} must fail at CLI validation"
        );
        let stderr = String::from_utf8_lossy(&out.stderr);
        assert!(
            stderr.contains("至少需要 2 扇窗口"),
            "unexpected stderr for --count {bad}: {stderr}"
        );
    }
}

#[cfg(unix)]
mod unix_cli_tests {
    use std::io::{BufRead, BufReader, Write};
    use std::os::unix::net::UnixListener;
    use std::process::Command;
    use std::thread;

    use paneset_protocol::{
        OperationReport, Request, Response, ResponsePayload, WindowId, WindowOutcome,
    };

    #[test]
    fn finding_29_cli_exits_nonzero_when_all_window_ops_fail() {
        let sock =
            std::env::temp_dir().join(format!("paneset-cli-reg29-{}.sock", std::process::id()));
        let _ = std::fs::remove_file(&sock);
        let listener = UnixListener::bind(&sock).expect("bind mock sock");

        let server = thread::spawn(move || {
            for _ in 0..2 {
                let (mut stream, _) = listener.accept().expect("accept");
                let mut line = String::new();
                let mut reader = BufReader::new(&mut stream);
                reader.read_line(&mut line).expect("read req");
                let req: Request = serde_json::from_str(&line).expect("parse req");
                let resp = Response {
                    id: req.id,
                    payload: Ok(ResponsePayload::Operation(OperationReport {
                        outcomes: vec![
                            WindowOutcome {
                                window_id: WindowId(1),
                                title: "Win A".into(),
                                success: false,
                                message: "缺少辅助功能权限".into(),
                            },
                            WindowOutcome {
                                window_id: WindowId(2),
                                title: "Win B".into(),
                                success: false,
                                message: "缺少辅助功能权限".into(),
                            },
                        ],
                        snapshot_id: None,
                        notice: "没有窗口完成排布，原恢复栈保留。".into(),
                    })),
                };
                let mut encoded = serde_json::to_string(&resp).unwrap();
                encoded.push('\n');
                stream.write_all(encoded.as_bytes()).unwrap();
                stream.flush().unwrap();
            }
        });

        let text_out = Command::new(env!("CARGO_BIN_EXE_paneset"))
            .arg("--socket")
            .arg(&sock)
            .args(["mru", "--count", "2"])
            .output()
            .expect("run paneset text");
        assert!(
            !text_out.status.success(),
            "text mode must exit non-zero when 0/N windows succeed"
        );
        assert!(
            String::from_utf8_lossy(&text_out.stdout).contains("没有窗口完成排布"),
            "unexpected text mode output: stdout={} stderr={}",
            String::from_utf8_lossy(&text_out.stdout),
            String::from_utf8_lossy(&text_out.stderr)
        );

        let json_out = Command::new(env!("CARGO_BIN_EXE_paneset"))
            .arg("--socket")
            .arg(&sock)
            .args(["--json", "mru", "--count", "2"])
            .output()
            .expect("run paneset json");
        assert!(
            !json_out.status.success(),
            "json mode must exit non-zero when 0/N windows succeed"
        );
        assert!(
            String::from_utf8_lossy(&json_out.stdout).contains("缺少辅助功能权限"),
            "unexpected json mode output: stdout={} stderr={}",
            String::from_utf8_lossy(&json_out.stdout),
            String::from_utf8_lossy(&json_out.stderr)
        );

        server.join().unwrap();
        let _ = std::fs::remove_file(&sock);
    }
}

#[cfg(windows)]
mod windows_cli_tests {
    use std::io::{BufRead, BufReader, Write};
    use std::os::windows::ffi::OsStrExt;
    use std::os::windows::io::{AsRawHandle, FromRawHandle};
    use std::path::{Path, PathBuf};
    use std::process::Command;
    use std::ptr;
    use std::sync::mpsc;
    use std::thread;

    use paneset_protocol::{
        Command as RpcCommand, DisplayArea, DisplayId, OperationReport, Rect, Request, Response,
        ResponsePayload, WindowId, WindowOutcome, ZoneTemplate,
    };
    use windows_sys::Win32::Foundation::{
        CloseHandle, ERROR_PIPE_CONNECTED, GetLastError, HANDLE, INVALID_HANDLE_VALUE,
    };
    use windows_sys::Win32::Storage::FileSystem::{
        FILE_FLAG_FIRST_PIPE_INSTANCE, FlushFileBuffers, PIPE_ACCESS_DUPLEX,
    };
    use windows_sys::Win32::System::Pipes::{
        ConnectNamedPipe, CreateNamedPipeW, DisconnectNamedPipe, PIPE_READMODE_BYTE,
        PIPE_TYPE_BYTE, PIPE_UNLIMITED_INSTANCES, PIPE_WAIT,
    };

    fn create_pipe(path: &Path, first: bool) -> HANDLE {
        let wide: Vec<u16> = path
            .as_os_str()
            .encode_wide()
            .chain(std::iter::once(0))
            .collect();
        let mode = if first {
            PIPE_ACCESS_DUPLEX | FILE_FLAG_FIRST_PIPE_INSTANCE
        } else {
            PIPE_ACCESS_DUPLEX
        };
        let handle = unsafe {
            CreateNamedPipeW(
                wide.as_ptr(),
                mode,
                PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT,
                PIPE_UNLIMITED_INSTANCES,
                65_536,
                65_536,
                0,
                ptr::null(),
            )
        };
        assert_ne!(
            handle,
            INVALID_HANDLE_VALUE,
            "CreateNamedPipeW failed: {}",
            std::io::Error::last_os_error()
        );
        handle
    }

    fn spawn_mock_pipe_server<F>(
        pipe_path: PathBuf,
        requests: usize,
        responder: F,
    ) -> thread::JoinHandle<Vec<RpcCommand>>
    where
        F: Fn(Request) -> Response + Send + 'static,
    {
        let (ready_tx, ready_rx) = mpsc::channel();
        let join = thread::spawn(move || {
            let mut seen = Vec::with_capacity(requests);
            let mut next_handle = Some(create_pipe(&pipe_path, true));
            let _ = ready_tx.send(());

            for _ in 0..requests {
                let handle = match next_handle.take() {
                    Some(h) => h,
                    None => create_pipe(&pipe_path, false),
                };
                let connected = unsafe { ConnectNamedPipe(handle, ptr::null_mut()) };
                if connected == 0 && unsafe { GetLastError() } != ERROR_PIPE_CONNECTED {
                    unsafe {
                        CloseHandle(handle);
                    }
                    panic!("ConnectNamedPipe failed");
                }

                let mut file = unsafe { std::fs::File::from_raw_handle(handle) };
                let raw = file.as_raw_handle();
                let mut line = String::new();
                {
                    let mut reader = BufReader::new(&mut file);
                    reader.read_line(&mut line).expect("read pipe request");
                }
                let req: Request = serde_json::from_str(&line).expect("parse request");
                seen.push(req.command.clone());

                let resp = responder(req);
                let mut encoded = serde_json::to_string(&resp).unwrap();
                encoded.push('\n');
                file.write_all(encoded.as_bytes()).expect("write response");
                unsafe {
                    FlushFileBuffers(raw);
                    DisconnectNamedPipe(raw);
                }
            }
            seen
        });
        ready_rx.recv().expect("mock pipe server ready");
        join
    }

    #[test]
    fn windows_cli_exits_nonzero_when_all_window_ops_fail() {
        let pipe = PathBuf::from(format!(
            r"\\.\pipe\paneset-cli-e2e-fail-{}",
            std::process::id()
        ));
        let server = spawn_mock_pipe_server(pipe.clone(), 2, |req| Response {
            id: req.id,
            payload: Ok(ResponsePayload::Operation(OperationReport {
                outcomes: vec![
                    WindowOutcome {
                        window_id: WindowId(1),
                        title: "Elevated A".into(),
                        success: false,
                        message: "该窗口以管理员权限运行，PaneSet 无法移动它，已跳过。".into(),
                    },
                    WindowOutcome {
                        window_id: WindowId(2),
                        title: "Elevated B".into(),
                        success: false,
                        message: "该窗口以管理员权限运行，PaneSet 无法移动它，已跳过。".into(),
                    },
                ],
                snapshot_id: None,
                notice: "没有窗口完成排布，原恢复栈保留。".into(),
            })),
        });

        let text_out = Command::new(env!("CARGO_BIN_EXE_paneset"))
            .arg("--socket")
            .arg(&pipe)
            .args(["mru", "--count", "2"])
            .output()
            .expect("run paneset text");
        assert!(
            !text_out.status.success(),
            "text mode must exit non-zero when 0/N windows succeed"
        );

        let json_out = Command::new(env!("CARGO_BIN_EXE_paneset"))
            .arg("--socket")
            .arg(&pipe)
            .args(["--json", "mru", "--count", "2"])
            .output()
            .expect("run paneset json");
        assert!(
            !json_out.status.success(),
            "json mode must exit non-zero when 0/N windows succeed"
        );

        let seen = server.join().unwrap();
        assert_eq!(seen.len(), 2);
    }

    #[test]
    fn windows_cli_named_pipe_roundtrip_ping_displays_place_and_undo() {
        let pipe = PathBuf::from(format!(
            r"\\.\pipe\paneset-cli-e2e-rt-{}",
            std::process::id()
        ));
        let server = spawn_mock_pipe_server(pipe.clone(), 4, |req| {
            let payload = match req.command {
                RpcCommand::Ping => ResponsePayload::Pong,
                RpcCommand::ListDisplays => ResponsePayload::Displays(vec![DisplayArea {
                    id: DisplayId(65697),
                    name: "显示器 1（主屏）".into(),
                    work_area: Rect::new(0, 40, 2560, 1400),
                    bounds: Rect::new(0, 0, 2560, 1440),
                    scale_factor: 1.0,
                    is_primary: true,
                }]),
                RpcCommand::PlaceWindow {
                    window_id,
                    display_id,
                    template,
                    zone_index,
                    ..
                } => {
                    assert_eq!(window_id, WindowId(42));
                    assert_eq!(display_id, DisplayId(65697));
                    assert_eq!(template, ZoneTemplate::MainAndSide);
                    assert_eq!(zone_index, 0);
                    ResponsePayload::Operation(OperationReport {
                        outcomes: vec![WindowOutcome {
                            window_id,
                            title: "Spec.md".into(),
                            success: true,
                            message: "已投放".into(),
                        }],
                        snapshot_id: Some(7),
                        notice: "已投放 1 扇窗口".into(),
                    })
                }
                RpcCommand::Undo { steps } => {
                    assert_eq!(steps, 1);
                    ResponsePayload::Operation(OperationReport {
                        outcomes: vec![WindowOutcome {
                            window_id: WindowId(42),
                            title: "Spec.md".into(),
                            success: true,
                            message: "已恢复".into(),
                        }],
                        snapshot_id: None,
                        notice: "已执行 1 步恢复，共恢复 1 扇窗口至原位。".into(),
                    })
                }
                other => panic!("unexpected command: {other:?}"),
            };
            Response {
                id: req.id,
                payload: Ok(payload),
            }
        });

        let ping = Command::new(env!("CARGO_BIN_EXE_paneset"))
            .arg("--socket")
            .arg(&pipe)
            .arg("ping")
            .output()
            .expect("run paneset ping");
        assert!(ping.status.success());
        assert_eq!(String::from_utf8_lossy(&ping.stdout).trim(), "pong");

        let displays = Command::new(env!("CARGO_BIN_EXE_paneset"))
            .arg("--socket")
            .arg(&pipe)
            .args(["--json", "displays"])
            .output()
            .expect("run paneset displays");
        assert!(displays.status.success());
        let parsed: Response =
            serde_json::from_slice(&displays.stdout).expect("parse displays json");
        assert!(matches!(
            parsed.payload,
            Ok(ResponsePayload::Displays(ref d)) if d.len() == 1 && d[0].id == DisplayId(65697)
        ));

        let place = Command::new(env!("CARGO_BIN_EXE_paneset"))
            .arg("--socket")
            .arg(&pipe)
            .args([
                "place",
                "--window",
                "42",
                "--display",
                "65697",
                "--template",
                "main-side",
                "--zone",
                "0",
            ])
            .output()
            .expect("run paneset place");
        assert!(place.status.success());
        assert!(String::from_utf8_lossy(&place.stdout).contains("已投放 1 扇窗口"));

        let undo = Command::new(env!("CARGO_BIN_EXE_paneset"))
            .arg("--socket")
            .arg(&pipe)
            .args(["undo", "--steps", "1"])
            .output()
            .expect("run paneset undo");
        assert!(undo.status.success());
        assert!(String::from_utf8_lossy(&undo.stdout).contains("共恢复 1 扇窗口"));

        let seen = server.join().unwrap();
        assert_eq!(seen.len(), 4);
    }
}
