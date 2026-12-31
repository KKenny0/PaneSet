#![windows_subsystem = "windows"]

use std::ffi::OsStr;
use std::fs;
use std::io::{self, Write};
use std::os::windows::ffi::OsStrExt;
use std::os::windows::fs::OpenOptionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;

const FILES: [(&str, &[u8]); 3] = [
    (
        "paneset-app.exe",
        include_bytes!(concat!(env!("PANESET_BUNDLE_DIR"), "/paneset-app.exe")),
    ),
    (
        "panesetd.exe",
        include_bytes!(concat!(env!("PANESET_BUNDLE_DIR"), "/panesetd.exe")),
    ),
    (
        "paneset-watchdog.exe",
        include_bytes!(concat!(env!("PANESET_BUNDLE_DIR"), "/paneset-watchdog.exe")),
    ),
];

fn publish(dir: &Path) -> io::Result<()> {
    if dir.try_exists()? {
        return Ok(());
    }
    let staging = dir.with_extension(format!("{}.tmp", std::process::id()));
    fs::create_dir(&staging)?;
    let result = (|| {
        for (name, bytes) in FILES {
            let mut file = fs::File::create_new(staging.join(name))?;
            file.write_all(bytes)?;
            file.sync_all()?;
        }
        match fs::rename(&staging, dir) {
            Err(_) if dir.is_dir() => Ok(()),
            result => result,
        }
    })();
    if staging.is_dir() {
        for (name, _) in FILES {
            let _ = fs::remove_file(staging.join(name));
        }
        let _ = fs::remove_dir(&staging);
    }
    result
}

fn launch() -> io::Result<()> {
    let root = std::env::var_os("LOCALAPPDATA")
        .map(PathBuf::from)
        .filter(|p| p.is_absolute())
        .ok_or_else(|| io::Error::other("无法定位当前用户的本地应用数据目录"))?
        .join("PaneSet-Panels-Preview")
        .join("bin");
    fs::create_dir_all(&root)?;
    let dir = root.join(env!("PANESET_BUNDLE_VERSION"));
    publish(&dir)?;
    let mut locks = Vec::new();
    for (name, expected) in FILES {
        let path = dir.join(name);
        let lock = fs::File::options().read(true).share_mode(1).open(&path)?;
        if lock.metadata()?.len() != expected.len() as u64 || fs::read(&path)? != expected {
            return Err(io::Error::other(format!(
                "文件校验失败，请退出预览版后移走以下目录，再重新打开。\n{}",
                dir.display()
            )));
        }
        locks.push(lock);
    }
    let mut app = Command::new(dir.join(FILES[0].0));
    app.current_dir(&dir);
    for arg in std::env::args_os().skip(1) {
        if arg == "--show" || arg == "--background" {
            app.arg(arg);
        }
    }
    app.spawn()?;
    Ok(())
}

#[link(name = "user32")]
unsafe extern "system" {
    fn MessageBoxW(owner: isize, text: *const u16, caption: *const u16, flags: u32) -> i32;
}

fn wide(value: &str) -> Vec<u16> {
    OsStr::new(value).encode_wide().chain([0]).collect()
}

fn main() {
    if let Err(error) = launch() {
        let text = wide(&format!("启动预览版时出错。\n{error}"));
        let title = wide("PaneSet · 预览版");
        unsafe {
            MessageBoxW(0, text.as_ptr(), title.as_ptr(), 0x10);
        }
        std::process::exit(1);
    }
}
