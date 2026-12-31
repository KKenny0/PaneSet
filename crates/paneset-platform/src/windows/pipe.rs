use std::fs::{File, OpenOptions};
use std::io;
use std::os::windows::ffi::OsStrExt;
use std::path::Path;
use std::time::{Duration, Instant};

use windows_sys::Win32::Foundation::ERROR_PIPE_BUSY;
use windows_sys::Win32::System::Pipes::WaitNamedPipeW;

pub fn connect_pipe(path: &Path, timeout: Duration) -> io::Result<File> {
    let start = Instant::now();
    let wide: Vec<_> = path.as_os_str().encode_wide().chain([0]).collect();
    loop {
        match OpenOptions::new().read(true).write(true).open(path) {
            Ok(stream) => return Ok(stream),
            Err(e) if e.raw_os_error() == Some(ERROR_PIPE_BUSY as i32) => {}
            Err(e) => return Err(e),
        }

        // WaitNamedPipe 唤醒多个等候者，但不会为调用方预留管道。
        let remaining = timeout.saturating_sub(start.elapsed());
        if remaining.is_zero() {
            return Err(io::ErrorKind::TimedOut.into());
        }
        let ms = remaining.as_millis().clamp(1, u128::from(u32::MAX - 1)) as u32;
        if unsafe { WaitNamedPipeW(wide.as_ptr(), ms) } == 0 {
            return Err(io::Error::last_os_error());
        }
    }
}
