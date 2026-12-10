use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};

use clap::{Parser, Subcommand, ValueEnum};
use paneset_protocol::{
    ArrangementKind, Command, DisplayId, Request, Response, ResponsePayload, WindowId, ZoneTemplate,
};

#[derive(Debug, Parser)]
#[command(name = "paneset", version, about = "PaneSet cross-platform CLI")]
struct Cli {
    /// Override daemon IPC socket path.
    #[arg(long, global = true)]
    socket: Option<PathBuf>,
    /// Output raw JSON response.
    #[arg(long, global = true)]
    json: bool,
    #[command(subcommand)]
    command: Sub,
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum LayoutArg {
    Auto,
    Columns,
    MainSide,
    Grid,
}

impl From<LayoutArg> for ArrangementKind {
    fn from(value: LayoutArg) -> Self {
        match value {
            LayoutArg::Auto => ArrangementKind::Automatic,
            LayoutArg::Columns => ArrangementKind::Columns,
            LayoutArg::MainSide => ArrangementKind::MainAndOthers,
            LayoutArg::Grid => ArrangementKind::Grid,
        }
    }
}

#[derive(Debug, Clone, Copy, ValueEnum)]
enum TemplateArg {
    TwoColumns,
    ThreeColumns,
    MainSide,
    SideMain,
    TwoRows,
    Grid,
}

impl From<TemplateArg> for ZoneTemplate {
    fn from(value: TemplateArg) -> Self {
        match value {
            TemplateArg::TwoColumns => ZoneTemplate::TwoColumns,
            TemplateArg::ThreeColumns => ZoneTemplate::ThreeColumns,
            TemplateArg::MainSide => ZoneTemplate::MainAndSide,
            TemplateArg::SideMain => ZoneTemplate::SideAndMain,
            TemplateArg::TwoRows => ZoneTemplate::TwoRows,
            TemplateArg::Grid => ZoneTemplate::Grid,
        }
    }
}

#[derive(Debug, Subcommand)]
enum Sub {
    Ping,
    Status,
    Displays,
    Windows {
        #[arg(long)]
        display: Option<u64>,
        #[arg(long)]
        include_minimized: bool,
    },
    Arrange {
        #[arg(long, value_delimiter = ',')]
        windows: Vec<u64>,
        #[arg(long)]
        display: Option<u64>,
        #[arg(long, value_enum, default_value_t = LayoutArg::Auto)]
        layout: LayoutArg,
        #[arg(long)]
        gap: Option<i32>,
    },
    Mru {
        #[arg(long, default_value_t = 2, value_parser = parse_mru_count)]
        count: usize,
        #[arg(long)]
        display: Option<u64>,
        #[arg(long, value_enum, default_value_t = LayoutArg::Auto)]
        layout: LayoutArg,
    },
    Screen {
        #[arg(long)]
        display: Option<u64>,
        #[arg(long, value_enum, default_value_t = LayoutArg::Auto)]
        layout: LayoutArg,
    },
    Place {
        #[arg(long)]
        window: u64,
        #[arg(long)]
        display: u64,
        #[arg(long, value_enum)]
        template: TemplateArg,
        #[arg(long)]
        zone: usize,
    },
    Undo {
        #[arg(long, default_value_t = 1)]
        steps: usize,
    },
    Snapshots,
    Shutdown,
}

fn parse_mru_count(s: &str) -> Result<usize, String> {
    let value: usize = s
        .parse()
        .map_err(|_| format!("无效的窗口数量：{s}（请输入 >= 2 的整数）"))?;
    if value < 2 {
        return Err("MRU 对照至少需要 2 扇窗口".into());
    }
    Ok(value)
}

fn default_socket_path() -> PathBuf {
    #[cfg(unix)]
    {
        let uid = unsafe { libc::getuid() };
        PathBuf::from(format!("/tmp/paneset-{uid}.sock"))
    }
    #[cfg(windows)]
    {
        PathBuf::from(r"\\.\pipe\paneset-v1")
    }
    #[cfg(not(any(unix, windows)))]
    {
        PathBuf::from("/tmp/paneset.sock")
    }
}

#[cfg(windows)]
fn open_windows_pipe_with_retry(socket: &Path) -> std::io::Result<std::fs::File> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Foundation::ERROR_PIPE_BUSY;
    use windows_sys::Win32::System::Pipes::WaitNamedPipeW;

    let wide: Vec<u16> = socket
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();

    for attempt in 0..5 {
        match std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(socket)
        {
            Ok(file) => return Ok(file),
            Err(err) if err.raw_os_error() == Some(ERROR_PIPE_BUSY as i32) && attempt < 4 => unsafe {
                WaitNamedPipeW(wide.as_ptr(), 2_000);
            },
            Err(err) => return Err(err),
        }
    }
    Err(std::io::Error::new(
        std::io::ErrorKind::TimedOut,
        "Named Pipe busy timeout",
    ))
}

fn send_request(socket: &Path, req: &Request) -> std::io::Result<Response> {
    #[cfg(unix)]
    let mut stream = std::os::unix::net::UnixStream::connect(socket)?;
    #[cfg(windows)]
    let mut stream = open_windows_pipe_with_retry(socket)?;

    let mut line = serde_json::to_string(req)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidInput, e))?;
    line.push('\n');
    stream.write_all(line.as_bytes())?;
    stream.flush()?;

    let mut resp_line = String::new();
    let mut reader = BufReader::new(stream);
    reader.read_line(&mut resp_line)?;
    serde_json::from_str::<Response>(&resp_line)
        .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))
}

fn main() {
    let cli = Cli::parse();
    let socket = cli.socket.unwrap_or_else(default_socket_path);
    let command = match cli.command {
        Sub::Ping => Command::Ping,
        Sub::Status => Command::Status,
        Sub::Displays => Command::ListDisplays,
        Sub::Windows {
            display,
            include_minimized,
        } => Command::ListWindows {
            display_id: display.map(DisplayId),
            include_minimized,
        },
        Sub::Arrange {
            windows,
            display,
            layout,
            gap,
        } => Command::Arrange {
            window_ids: windows.into_iter().map(WindowId).collect(),
            display_id: display.map(DisplayId),
            kind: layout.into(),
            gap,
        },
        Sub::Mru {
            count,
            display,
            layout,
        } => Command::ArrangeMru {
            count,
            display_id: display.map(DisplayId),
            kind: layout.into(),
        },
        Sub::Screen { display, layout } => Command::ArrangeScreen {
            display_id: display.map(DisplayId),
            kind: layout.into(),
        },
        Sub::Place {
            window,
            display,
            template,
            zone,
        } => Command::PlaceWindow {
            window_id: WindowId(window),
            display_id: DisplayId(display),
            template: template.into(),
            zone_index: zone,
            gap: None,
            pre_drag: None,
        },
        Sub::Undo { steps } => Command::Undo { steps },
        Sub::Snapshots => Command::ListSnapshots,
        Sub::Shutdown => Command::Shutdown,
    };

    let req = Request { id: 1, command };
    let resp = match send_request(&socket, &req) {
        Ok(resp) => resp,
        Err(err) => {
            eprintln!("无法连接 panesetd ({}): {err}", socket.display());
            std::process::exit(1);
        }
    };

    if cli.json {
        println!("{}", serde_json::to_string_pretty(&resp).unwrap());
        let total_op_failure = matches!(
            &resp.payload,
            Ok(ResponsePayload::Operation(op))
                if !op.outcomes.is_empty() && !op.outcomes.iter().any(|o| o.success)
        );
        if resp.payload.is_err() || total_op_failure {
            std::process::exit(1);
        }
        return;
    }

    match resp.payload {
        Ok(ResponsePayload::Pong) => println!("pong"),
        Ok(ResponsePayload::Ack) => println!("ok"),
        Ok(ResponsePayload::Status(s)) => {
            println!(
                "panesetd {} (pid {}, uptime {}ms) | 屏幕 {} · 窗口 {} · 快照 {} · 隐藏 {}",
                s.version,
                s.pid,
                s.uptime_ms,
                s.display_count,
                s.window_count,
                s.snapshot_count,
                s.hidden_count
            );
            println!(
                "平台: {} | 辅助功能权限: {} | Cloak: {}",
                s.capabilities.os,
                s.capabilities.accessibility_trusted,
                s.capabilities.cloak_supported
            );
            for note in s.capabilities.notes {
                println!("  - {note}");
            }
        }
        Ok(ResponsePayload::Displays(displays)) => {
            for d in displays {
                println!(
                    "[{}] {} | work={}x{} @ ({},{}) | scale={:.2}",
                    d.id.0,
                    d.name,
                    d.work_area.width,
                    d.work_area.height,
                    d.work_area.x,
                    d.work_area.y,
                    d.scale_factor
                );
            }
        }
        Ok(ResponsePayload::Windows(windows)) => {
            for w in windows {
                println!(
                    "[{}] {} — {} | display={} | {}x{} @ ({},{})",
                    w.identity.id.0,
                    w.app_name,
                    w.title,
                    w.display_id.0,
                    w.bounds.width,
                    w.bounds.height,
                    w.bounds.x,
                    w.bounds.y
                );
            }
        }
        Ok(ResponsePayload::Operation(op)) => {
            println!("{}", op.notice);
            let any_success = op.outcomes.iter().any(|o| o.success);
            let has_outcomes = !op.outcomes.is_empty();
            for item in op.outcomes {
                let mark = if item.success { "✓" } else { "✗" };
                println!(
                    "  {mark} [{}] {} — {}",
                    item.window_id.0, item.title, item.message
                );
            }
            if has_outcomes && !any_success {
                std::process::exit(1);
            }
        }
        Ok(ResponsePayload::Snapshots(snaps)) => {
            if snaps.is_empty() {
                println!("当前没有恢复快照。");
            } else {
                for s in snaps {
                    println!(
                        "#{} [{:?}] {}（{} 扇）",
                        s.id, s.kind, s.label, s.window_count
                    );
                }
            }
        }
        Err(err) => {
            eprintln!("错误 [{}]: {}", err.code, err.message);
            std::process::exit(1);
        }
    }
}
