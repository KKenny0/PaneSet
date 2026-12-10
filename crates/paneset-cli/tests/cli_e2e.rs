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

        server.join().unwrap();
        let _ = std::fs::remove_file(&sock);
    }
}
