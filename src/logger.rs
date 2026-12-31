use std::collections::VecDeque;
use std::fs::OpenOptions;
use std::io::Write;
use std::mem::zeroed;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use windows_sys::Win32::Foundation::SYSTEMTIME;
use windows_sys::Win32::System::SystemInformation::GetLocalTime;

const MAX_LOG_ENTRIES: usize = 120;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum LogLevel {
    Info,
    Warn,
    Error,
}

#[derive(Debug, Clone)]
pub struct LogEntry {
    pub time: String,
    pub level: LogLevel,
    pub message: String,
}

#[derive(Clone)]
pub struct AppLogger {
    entries: Arc<Mutex<VecDeque<LogEntry>>>,
    log_dir: PathBuf,
}

impl AppLogger {
    pub fn new() -> Self {
        let log_dir = default_log_dir();
        Self {
            entries: Arc::new(Mutex::new(VecDeque::with_capacity(MAX_LOG_ENTRIES))),
            log_dir,
        }
    }

    pub fn log_dir(&self) -> &PathBuf {
        &self.log_dir
    }

    pub fn info(&self, msg: impl Into<String>) {
        self.push(LogLevel::Info, msg.into(), false);
    }

    pub fn warn(&self, msg: impl Into<String>) {
        self.push(LogLevel::Warn, msg.into(), true);
    }

    pub fn error(&self, msg: impl Into<String>) {
        self.push(LogLevel::Error, msg.into(), true);
    }

    fn push(&self, level: LogLevel, message: String, persist: bool) {
        let st = local_system_time();
        let time = format!("{:02}:{:02}:{:02}", st.wHour, st.wMinute, st.wSecond);

        if let Ok(mut guard) = self.entries.lock() {
            if guard.len() >= MAX_LOG_ENTRIES {
                guard.pop_front();
            }
            guard.push_back(LogEntry {
                time,
                level,
                message: message.clone(),
            });
        }

        if persist {
            let _ = std::fs::create_dir_all(&self.log_dir);
            let log_path = self.log_dir.join("solodpi.log");
            if let Ok(mut file) = OpenOptions::new().create(true).append(true).open(log_path) {
                let tag = match level {
                    LogLevel::Info => "INFO",
                    LogLevel::Warn => "WARN",
                    LogLevel::Error => "ERROR",
                };
                let _ = writeln!(
                    file,
                    "[{:04}-{:02}-{:02} {:02}:{:02}:{:02}] [{tag}] {message}",
                    st.wYear, st.wMonth, st.wDay, st.wHour, st.wMinute, st.wSecond
                );
            }
        }
    }

    pub fn snapshot(&self) -> Vec<LogEntry> {
        self.entries
            .lock()
            .map(|g| g.iter().cloned().collect())
            .unwrap_or_default()
    }
}

fn local_system_time() -> SYSTEMTIME {
    unsafe {
        let mut st: SYSTEMTIME = zeroed();
        GetLocalTime(&mut st);
        st
    }
}

pub fn default_log_dir() -> PathBuf {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.parent().map(|d| d.join("logs")))
        .unwrap_or_else(|| PathBuf::from("logs"))
}
