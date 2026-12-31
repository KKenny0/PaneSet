use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};

use clap::{Parser, Subcommand, ValueEnum};
use paneset_protocol::{
    ArrangementKind, Command, DisplayId, Request, Response, ResponsePayload, StagePhase, WindowId,
    ZoneTemplate,
};

const STAGE_SCOPE: &str = "演示模式在窗口显示后隐藏未放行的普通窗口和带标题栏的弹窗，可能短暂可见。工具窗、提权窗口和系统通知可能仍会显示。请只共享选定窗口。";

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
    /// 只读检查演示候选窗口、权限和看门狗状态。
    StageCheck {
        #[arg(long, value_delimiter = ',', required = true)]
        allow: Vec<u64>,
    },
    #[command(
        about = STAGE_SCOPE,
        after_help = "Windows 守护进程须以 --enable-stage 启动。"
    )]
    StageEnter {
        #[arg(
            long,
            value_delimiter = ',',
            required = true,
            help = "放行的窗口 ID，例如 1,2"
        )]
        allow: Vec<u64>,
    },
    #[command(about = "查看演示状态及放行和隐藏的窗口。")]
    StageStatus,
    #[command(about = "放行指定的隐藏窗口。")]
    StageRelease {
        #[arg(long)]
        window: u64,
    },
    #[command(about = "退出演示模式并恢复隐藏的窗口。")]
    StageExit,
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
        #[arg(long)]
        gap: Option<i32>,
    },
    Screen {
        #[arg(long)]
        display: Option<u64>,
        #[arg(long, value_enum, default_value_t = LayoutArg::Auto)]
        layout: LayoutArg,
        #[arg(long)]
        gap: Option<i32>,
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
        #[arg(long)]
        gap: Option<i32>,
    },
    Undo {
        #[arg(long, default_value_t = 1)]
        steps: usize,
    },
    Snapshots,
    #[command(about = "保存指定窗口的审阅布局，不包含窗口标题或内容")]
    ReviewSave {
        path: PathBuf,
        #[arg(long, value_delimiter = ',', required = true)]
        windows: Vec<u64>,
        #[arg(long,value_enum,default_value_t=LayoutArg::Auto)]
        layout: LayoutArg,
        #[arg(long)]
        display: Option<u64>,
        #[arg(long,value_parser=clap::value_parser!(i32).range(0..=256))]
        gap: Option<i32>,
    },
    #[command(about = "按当前屏幕工作区重新排布原窗口，可用 undo 撤销")]
    ReviewRestore {
        path: PathBuf,
    },
    LiveGroup {
        #[command(subcommand)]
        action: LiveGroupSub,
    },
    #[command(about = "将新窗口换入活组的指定位置")]
    LiveGroupReplace(ReplaceArgs),
    Shutdown,
}

#[derive(Debug, clap::Args)]
struct ReplaceArgs {
    #[arg(long, alias = "group")]
    group_id: u64,
    #[arg(long, alias = "target")]
    target_id: u64,
    #[arg(long, alias = "window")]
    window_id: u64,
    #[arg(long, value_parser = |s: &str| serde_json::from_str::<paneset_protocol::PreDragSnapshot>(s))]
    pre_drag: Option<paneset_protocol::PreDragSnapshot>,
}

impl From<ReplaceArgs> for Command {
    fn from(args: ReplaceArgs) -> Self {
        Self::LiveGroupReplace {
            guard: None,
            group_id: args.group_id,
            target_id: WindowId(args.target_id),
            window_id: WindowId(args.window_id),
            pre_drag: args.pre_drag,
        }
    }
}

#[derive(Debug, Subcommand)]
enum LiveGroupSub {
    Create {
        #[arg(long, value_delimiter = ',')]
        windows: Vec<u64>,
        #[arg(long)]
        display: Option<u64>,
        #[arg(long, value_enum, default_value_t = LayoutArg::Auto)]
        layout: LayoutArg,
        #[arg(long)]
        gap: Option<i32>,
    },
    Status,
    Resize {
        #[arg(long, default_value_t = 0)]
        seam: usize,
        /// Split ratio in basis points (0..=10000, e.g. 5000 = 50%).
        #[arg(long)]
        ratio_bps: u16,
        #[arg(long, default_value_t = true, action = clap::ArgAction::Set)]
        commit: bool,
    },
    Swap,
    Replace(ReplaceArgs),
    Dissolve {
        #[arg(long)]
        no_restore: bool,
    },
    SyncScroll {
        #[arg(long, action = clap::ArgAction::Set)]
        enabled: bool,
    },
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

fn send_request(socket: &Path, req: &Request) -> std::io::Result<Response> {
    #[cfg(unix)]
    let mut stream = std::os::unix::net::UnixStream::connect(socket)?;
    #[cfg(windows)]
    let mut stream =
        paneset_platform::windows::connect_pipe(socket, std::time::Duration::from_secs(2))?;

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

fn save_review(
    socket: &Path,
    path: &Path,
    ids: Vec<u64>,
    layout: LayoutArg,
    display: Option<u64>,
    gap: Option<i32>,
) -> Result<(), Box<dyn std::error::Error>> {
    let reply = send_request(
        socket,
        &Request {
            id: 1,
            command: Command::PrepareReview {
                window_ids: ids.into_iter().map(WindowId).collect(),
                display_id: display.map(DisplayId),
                layout: layout.into(),
                gap,
            },
        },
    )?;
    let bundle = match reply.payload {
        Ok(ResponsePayload::Review(bundle)) => bundle,
        Err(error) => return Err(error.message.into()),
        _ => return Err("守护进程未返回审阅布局".into()),
    };
    let bytes = serde_json::to_vec_pretty(&bundle)?;
    let mut file = std::fs::File::create_new(path)?;
    file.write_all(&bytes)?;
    file.sync_all()?;
    Ok(())
}

fn main() {
    let cli = Cli::parse();
    let socket = cli.socket.unwrap_or_else(default_socket_path);
    let command = match cli.command {
        Sub::ReviewSave {
            path,
            windows,
            layout,
            display,
            gap,
        } => {
            if let Err(e) = save_review(&socket, &path, windows, layout, display, gap) {
                eprintln!("保存审阅布局失败 {e}");
                std::process::exit(1)
            }
            if cli.json {
                println!(
                    "{}",
                    serde_json::to_string(&Response {
                        id: 1,
                        payload: Ok(ResponsePayload::Ack)
                    })
                    .unwrap()
                )
            } else {
                println!("ok")
            }
            return;
        }
        Sub::ReviewRestore { path } => {
            use std::io::Read;
            let load = || -> std::io::Result<paneset_protocol::ReviewBundle> {
                let mut bytes = Vec::new();
                std::fs::File::open(path)?
                    .take(1048577)
                    .read_to_end(&mut bytes)?;
                if bytes.len() > 1048576 {
                    return Err(std::io::Error::other("审阅布局过大"));
                }
                Ok(serde_json::from_slice(&bytes)?)
            };
            Command::RestoreReview {
                bundle: load().unwrap_or_else(|e| {
                    eprintln!("读取审阅布局失败 {e}");
                    std::process::exit(1)
                }),
            }
        }
        Sub::Ping => Command::Ping,
        Sub::Status => Command::Status,
        Sub::StageCheck { allow } => Command::StageCheck {
            allow: allow.into_iter().map(WindowId).collect(),
        },
        Sub::StageEnter { allow } => {
            if cli.json {
                eprintln!("{STAGE_SCOPE}");
            } else {
                println!("{STAGE_SCOPE}");
            }
            Command::StageEnter {
                allow: allow.into_iter().map(WindowId).collect(),
            }
        }
        Sub::StageStatus => Command::StageStatus,
        Sub::StageRelease { window } => Command::StageRelease {
            window_id: WindowId(window),
        },
        Sub::StageExit => Command::StageExit,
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
            gap,
        } => Command::ArrangeMru {
            count,
            display_id: display.map(DisplayId),
            kind: layout.into(),
            gap,
        },
        Sub::Screen {
            display,
            layout,
            gap,
        } => Command::ArrangeScreen {
            display_id: display.map(DisplayId),
            kind: layout.into(),
            gap,
            fallback_display: None,
        },
        Sub::Place {
            window,
            display,
            template,
            zone,
            gap,
        } => Command::PlaceWindow {
            window_id: WindowId(window),
            display_id: DisplayId(display),
            template: template.into(),
            zone_index: zone,
            gap,
            pre_drag: None,
        },
        Sub::Undo { steps } => Command::Undo { steps },
        Sub::Snapshots => Command::ListSnapshots,
        Sub::LiveGroupReplace(args) => args.into(),
        Sub::LiveGroup { action } => match action {
            LiveGroupSub::Create {
                windows,
                display,
                layout,
                gap,
            } => Command::LiveGroupCreate {
                window_ids: windows.into_iter().map(WindowId).collect(),
                display_id: display.map(DisplayId),
                kind: layout.into(),
                gap,
            },
            LiveGroupSub::Status => Command::LiveGroupGet,
            LiveGroupSub::Resize {
                seam,
                ratio_bps,
                commit,
            } => Command::LiveGroupResize {
                seam_index: seam,
                ratio_bps,
                commit,
            },
            LiveGroupSub::Swap => Command::LiveGroupSwap,
            LiveGroupSub::Replace(args) => args.into(),
            LiveGroupSub::Dissolve { no_restore } => Command::LiveGroupDissolve {
                restore: !no_restore,
            },
            LiveGroupSub::SyncScroll { enabled } => Command::LiveGroupSyncScroll { enabled },
        },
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
        ) || matches!(
            &resp.payload,
            Ok(ResponsePayload::LiveGroupOperation { report, .. })
                if !report.outcomes.is_empty() && !report.outcomes.iter().any(|o| o.success)
        );
        if resp.payload.is_err() || total_op_failure {
            std::process::exit(1);
        }
        return;
    }

    match resp.payload {
        Ok(ResponsePayload::Pong) => println!("pong"),
        Ok(ResponsePayload::Ack) => println!("ok"),
        Ok(ResponsePayload::StageCheck(check)) => {
            println!(
                "仅预检，窗口状态未改变。看门狗就绪 {}",
                check.watchdog_ready
            );
            for (label, ids) in [
                ("放行候选", check.allowed),
                ("隐藏候选", check.hide_candidates),
                ("提权窗口", check.elevated),
                ("不可用窗口", check.unavailable),
            ] {
                let ids: Vec<_> = ids.iter().map(|id| id.0.to_string()).collect();
                println!("{label} {}  {}", ids.len(), ids.join(", "));
            }
        }
        Ok(ResponsePayload::Stage(status)) => {
            let phase = match status.phase {
                StagePhase::Idle => "空闲",
                StagePhase::Active => "演示中",
                StagePhase::RecoveryPending => "等待恢复",
            };
            println!("演示状态 {phase}");
            for (label, ids) in [
                ("放行", status.allowed),
                ("隐藏", status.hidden),
                ("未能保护", status.blocked),
            ] {
                let ids: Vec<_> = ids.iter().map(|id| id.0.to_string()).collect();
                println!("{label} {}  {}", ids.len(), ids.join(", "));
            }
        }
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
        Ok(ResponsePayload::Review(bundle)) => {
            println!("审阅布局包含 {} 扇窗口", bundle.windows.len());
        }
        Ok(ResponsePayload::Overview(view)) => {
            println!(
                "显示器 {}，窗口 {}，快照 {}",
                view.displays.len(),
                view.windows.len(),
                view.snapshots.len()
            );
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
        Ok(ResponsePayload::LiveGroup(group)) => match group {
            Some(g) => {
                println!(
                    "活组 #{} | {} 扇成员 | 布局={:?} | 同步滚动={} (可用={})",
                    g.id,
                    g.member_ids.len(),
                    g.kind,
                    g.sync_scroll,
                    g.sync_scroll_eligible
                );
                for (id, rect) in g.member_ids.iter().zip(g.member_bounds.iter()) {
                    println!(
                        "  成员 [{}] {}x{} @ ({},{})",
                        id.0, rect.width, rect.height, rect.x, rect.y
                    );
                }
                for seam in g.seams {
                    println!(
                        "  中缝 #{} x={} ratio={:.1}% ({} | {} px)",
                        seam.index,
                        seam.x,
                        seam.ratio_bps as f64 / 100.0,
                        seam.left_width,
                        seam.right_width
                    );
                }
            }
            None => println!("当前没有活跃的活组。"),
        },
        Ok(ResponsePayload::LiveGroupOperation { report, group }) => {
            println!("{}", report.notice);
            let any_success = report.outcomes.iter().any(|o| o.success);
            let has_outcomes = !report.outcomes.is_empty();
            for item in report.outcomes {
                let mark = if item.success { "✓" } else { "✗" };
                println!(
                    "  {mark} [{}] {} — {}",
                    item.window_id.0, item.title, item.message
                );
            }
            if let Some(g) = group {
                println!(
                    "  活组 #{} 已激活（{} 扇成员，{} 条中缝）",
                    g.id,
                    g.member_ids.len(),
                    g.seams.len()
                );
            }
            if has_outcomes && !any_success {
                std::process::exit(1);
            }
        }
        Err(err) => {
            eprintln!("错误 [{}]: {}", err.code, err.message);
            std::process::exit(1);
        }
    }
}
