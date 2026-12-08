//! 结构化日志初始化与单文件轻量轮转 (Tee stdout + gameshot.log)

use std::fs::{create_dir_all, metadata, rename, File, OpenOptions};
use std::io;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};
use tracing_subscriber::EnvFilter;

const MAX_LOG_BYTES: u64 = 5 * 1024 * 1024;

/// 双写日志目标 (同时输出到终端控制台与本地持久化日志文件)
struct TeeWriter {
    file: Option<Arc<Mutex<File>>>,
}

impl io::Write for TeeWriter {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let _ = io::stdout().write_all(buf);
        if let Some(ref file_arc) = self.file {
            if let Ok(mut f) = file_arc.lock() {
                let _ = f.write_all(buf);
            }
        }
        Ok(buf.len())
    }

    fn flush(&mut self) -> io::Result<()> {
        let _ = io::stdout().flush();
        if let Some(ref file_arc) = self.file {
            if let Ok(mut f) = file_arc.lock() {
                let _ = f.flush();
            }
        }
        Ok(())
    }
}

#[derive(Clone)]
struct MakeTeeWriter {
    file: Option<Arc<Mutex<File>>>,
}

impl<'a> tracing_subscriber::fmt::MakeWriter<'a> for MakeTeeWriter {
    type Writer = TeeWriter;

    fn make_writer(&'a self) -> Self::Writer {
        TeeWriter {
            file: self.file.clone(),
        }
    }
}

/// 初始化全局结构化日志门面，并在日志超过 5 MiB 时自动轮转为 `gameshot.log.old`
pub fn init_logging() -> PathBuf {
    let log_dir = dirs::data_local_dir()
        .map(|d| d.join("GameShot").join("logs"))
        .unwrap_or_else(|| PathBuf::from("logs"));
    let _ = create_dir_all(&log_dir);
    let log_file_path = log_dir.join("gameshot.log");

    if let Ok(meta) = metadata(&log_file_path) {
        if meta.len() >= MAX_LOG_BYTES {
            let backup_path = log_dir.join("gameshot.log.old");
            let _ = rename(&log_file_path, backup_path);
        }
    }

    let file_arc = match OpenOptions::new()
        .create(true)
        .append(true)
        .open(&log_file_path)
    {
        Ok(f) => Some(Arc::new(Mutex::new(f))),
        Err(_) => None,
    };

    let make_writer = MakeTeeWriter { file: file_arc };
    let _ = tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env().unwrap_or_else(|_| {
                EnvFilter::new("info,gameshot=debug,gameshot_capture=debug,gameshot_input=debug")
            }),
        )
        .with_writer(make_writer)
        .with_ansi(false)
        .try_init();

    log_file_path
}
