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
        let _ = paneset_win_ui::ipc_client::default_socket_path();
    }
}
