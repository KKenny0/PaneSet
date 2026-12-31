#![cfg_attr(
    all(target_os = "windows", not(debug_assertions)),
    windows_subsystem = "windows"
)]

fn main() {
    #[cfg(not(windows))]
    {
        eprintln!("paneset-app is the Windows native desktop shell.");
        std::process::exit(1);
    }

    #[cfg(windows)]
    {
        tracing_subscriber::fmt()
            .with_env_filter(
                tracing_subscriber::EnvFilter::try_from_default_env()
                    .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
            )
            .init();
        if let Err(err) = paneset_win_ui::tray::run_app(paneset_win_ui::tray::AppOptions::default())
        {
            tracing::error!("paneset-app failed: {err}");
            #[cfg(feature = "panels-preview")]
            {
                use windows::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MB_OK, MessageBoxW};
                let reason = windows::core::HSTRING::from(format!(
                    "预览版启动失败。请确认已完整解压程序。\n{err}"
                ));
                unsafe {
                    MessageBoxW(
                        None,
                        &reason,
                        windows::core::w!("PaneSet · 预览版"),
                        MB_OK | MB_ICONERROR,
                    );
                }
            }
            std::process::exit(1);
        }
    }
}
