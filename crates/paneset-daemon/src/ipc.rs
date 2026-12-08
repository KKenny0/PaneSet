use std::io::{BufRead, BufReader};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::thread;

use paneset_protocol::{Request, Response};

pub fn default_socket_path() -> PathBuf {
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

pub fn wake_shutdown(socket_path: &Path) {
    #[cfg(unix)]
    {
        let path = socket_path.to_path_buf();
        thread::spawn(move || {
            let _ = std::os::unix::net::UnixStream::connect(path);
        });
    }
    #[cfg(windows)]
    {
        let path = socket_path.to_path_buf();
        thread::spawn(move || {
            let _ = open_windows_pipe_with_retry(&path);
        });
    }
}

pub struct IpcServer {
    socket_path: PathBuf,
    #[cfg(unix)]
    listener: std::os::unix::net::UnixListener,
    #[cfg(windows)]
    first_handle: usize,
}

impl IpcServer {
    /// Acquires exclusive single-instance IPC ownership BEFORE the daemon touches `watchdog.json`
    /// or spawns `paneset-watchdog`.
    pub fn bind(socket_path: &Path) -> std::io::Result<Self> {
        #[cfg(unix)]
        {
            use std::os::unix::fs::FileTypeExt;
            use std::os::unix::net::{UnixListener, UnixStream};

            if let Ok(meta) = std::fs::symlink_metadata(socket_path) {
                if !meta.file_type().is_socket() {
                    return Err(std::io::Error::new(
                        std::io::ErrorKind::AlreadyExists,
                        format!(
                            "目标路径已存在且不是 Unix socket，拒绝覆盖：{}",
                            socket_path.display()
                        ),
                    ));
                }
                if UnixStream::connect(socket_path).is_ok() {
                    return Err(std::io::Error::new(
                        std::io::ErrorKind::AddrInUse,
                        format!("panesetd 已在运行（{}）", socket_path.display()),
                    ));
                }
                std::fs::remove_file(socket_path)?;
            }
            if let Some(parent) = socket_path.parent() {
                std::fs::create_dir_all(parent)?;
            }
            let listener = UnixListener::bind(socket_path)?;
            Ok(Self {
                socket_path: socket_path.to_path_buf(),
                listener,
            })
        }
        #[cfg(windows)]
        {
            let handle = create_windows_pipe(socket_path, true)?;
            Ok(Self {
                socket_path: socket_path.to_path_buf(),
                first_handle: handle as usize,
            })
        }
    }

    pub fn serve<F>(self, running: Arc<AtomicBool>, handler: Arc<F>) -> std::io::Result<()>
    where
        F: Fn(Request) -> Response + Send + Sync + 'static,
    {
        #[cfg(unix)]
        {
            serve_unix(self.listener, &self.socket_path, running, handler)
        }
        #[cfg(windows)]
        {
            serve_windows(
                self.first_handle as windows_sys::Win32::Foundation::HANDLE,
                &self.socket_path,
                running,
                handler,
            )
        }
    }
}

#[cfg(unix)]
fn serve_unix<F>(
    listener: std::os::unix::net::UnixListener,
    socket_path: &Path,
    running: Arc<AtomicBool>,
    handler: Arc<F>,
) -> std::io::Result<()>
where
    F: Fn(Request) -> Response + Send + Sync + 'static,
{
    while running.load(Ordering::Relaxed) {
        match listener.accept() {
            Ok((stream, _)) => {
                if !running.load(Ordering::Relaxed) {
                    break;
                }
                let handler = Arc::clone(&handler);
                thread::spawn(move || {
                    handle_stream(stream, handler.as_ref());
                });
            }
            Err(err) if err.kind() == std::io::ErrorKind::Interrupted => continue,
            Err(err) => {
                if !running.load(Ordering::Relaxed) {
                    break;
                }
                tracing::warn!("IPC accept error: {err}");
            }
        }
    }

    let _ = std::fs::remove_file(socket_path);
    Ok(())
}

#[cfg(windows)]
fn create_windows_pipe(
    socket_path: &Path,
    first_instance: bool,
) -> std::io::Result<windows_sys::Win32::Foundation::HANDLE> {
    use std::os::windows::ffi::OsStrExt;
    use std::ptr;

    use windows_sys::Win32::Foundation::INVALID_HANDLE_VALUE;
    use windows_sys::Win32::Storage::FileSystem::{
        FILE_FLAG_FIRST_PIPE_INSTANCE, PIPE_ACCESS_DUPLEX,
    };
    use windows_sys::Win32::System::Pipes::{
        CreateNamedPipeW, PIPE_READMODE_BYTE, PIPE_TYPE_BYTE, PIPE_UNLIMITED_INSTANCES, PIPE_WAIT,
    };

    let wide: Vec<u16> = socket_path
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();

    let open_mode = if first_instance {
        PIPE_ACCESS_DUPLEX | FILE_FLAG_FIRST_PIPE_INSTANCE
    } else {
        PIPE_ACCESS_DUPLEX
    };

    let handle = unsafe {
        CreateNamedPipeW(
            wide.as_ptr(),
            open_mode,
            PIPE_TYPE_BYTE | PIPE_READMODE_BYTE | PIPE_WAIT,
            PIPE_UNLIMITED_INSTANCES,
            65_536,
            65_536,
            0,
            ptr::null(),
        )
    };
    if handle == INVALID_HANDLE_VALUE {
        return Err(std::io::Error::last_os_error());
    }
    Ok(handle)
}

#[cfg(windows)]
fn open_windows_pipe_with_retry(socket_path: &Path) -> std::io::Result<std::fs::File> {
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::Foundation::ERROR_PIPE_BUSY;
    use windows_sys::Win32::System::Pipes::WaitNamedPipeW;

    let wide: Vec<u16> = socket_path
        .as_os_str()
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();

    for attempt in 0..5 {
        match std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(socket_path)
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

#[cfg(windows)]
fn serve_windows<F>(
    first_handle: windows_sys::Win32::Foundation::HANDLE,
    socket_path: &Path,
    running: Arc<AtomicBool>,
    handler: Arc<F>,
) -> std::io::Result<()>
where
    F: Fn(Request) -> Response + Send + Sync + 'static,
{
    use std::os::windows::io::{AsRawHandle, FromRawHandle};
    use std::ptr;

    use windows_sys::Win32::Foundation::{CloseHandle, ERROR_PIPE_CONNECTED, GetLastError};
    use windows_sys::Win32::Storage::FileSystem::FlushFileBuffers;
    use windows_sys::Win32::System::Pipes::{ConnectNamedPipe, DisconnectNamedPipe};

    let mut next_handle = Some(first_handle);

    while running.load(Ordering::Relaxed) {
        let handle = match next_handle.take() {
            Some(h) => h,
            None => create_windows_pipe(socket_path, false)?,
        };

        let connected = unsafe { ConnectNamedPipe(handle, ptr::null_mut()) };
        if connected == 0 && unsafe { GetLastError() } != ERROR_PIPE_CONNECTED {
            unsafe { CloseHandle(handle) };
            continue;
        }
        if !running.load(Ordering::Relaxed) {
            unsafe { CloseHandle(handle) };
            break;
        }

        let file = unsafe { std::fs::File::from_raw_handle(handle) };
        let handler = Arc::clone(&handler);
        thread::spawn(move || {
            let raw = file.as_raw_handle();
            handle_stream(file, handler.as_ref());
            // Rust std::fs::File::flush() is a no-op on Windows; explicitly flush and disconnect
            // so the client never loses buffered response bytes on handle close.
            unsafe {
                FlushFileBuffers(raw);
                DisconnectNamedPipe(raw);
            }
        });
    }
    if let Some(h) = next_handle {
        unsafe { CloseHandle(h) };
    }
    Ok(())
}

fn handle_stream<S, F>(mut stream: S, handler: &F)
where
    S: std::io::Read + std::io::Write,
    F: Fn(Request) -> Response,
{
    let mut line = String::new();
    let mut reader = BufReader::new(&mut stream);
    if reader.read_line(&mut line).is_err() || line.trim().is_empty() {
        return;
    }
    let response = match serde_json::from_str::<Request>(&line) {
        Ok(req) => handler(req),
        Err(err) => Response {
            id: 0,
            payload: Err(paneset_protocol::ErrorPayload {
                code: "invalid-request".into(),
                message: format!("无法解析 IPC 请求: {err}"),
            }),
        },
    };
    match serde_json::to_string(&response) {
        Ok(mut encoded) => {
            encoded.push('\n');
            let _ = stream.write_all(encoded.as_bytes());
            let _ = stream.flush();
        }
        Err(err) => {
            tracing::error!("无法序列化 IPC 响应: {err}");
        }
    }
}
