use ruffle_core::StaticCallstack;
use std::cell::RefCell;
use std::fs::{File, OpenOptions};
use std::io::Write;
use std::panic::PanicHookInfo;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};
use tracing_subscriber::EnvFilter;
use tracing_subscriber::fmt::MakeWriter;
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;

thread_local! {
    static AVM2_CALLSTACK: RefCell<Option<StaticCallstack>> = const { RefCell::new(None) };
}

static RENDER_INFO: OnceLock<Mutex<String>> = OnceLock::new();

pub fn log_dir() -> PathBuf {
    dirs::data_local_dir()
        .unwrap_or_else(|| PathBuf::from("."))
        .join("ddtank-launcher")
        .join("logs")
}

pub fn log_file_path() -> PathBuf {
    log_dir().join("launcher.log")
}

pub fn crash_file_path() -> PathBuf {
    log_dir().join("crash.log")
}

pub fn set_avm2_callstack(callstack: Option<StaticCallstack>) {
    AVM2_CALLSTACK.with(|cell| {
        *cell.borrow_mut() = callstack;
    });
}

pub fn set_render_info(info: String) {
    let lock = RENDER_INFO.get_or_init(|| Mutex::new(String::new()));
    if let Ok(mut guard) = lock.lock() {
        *guard = info;
    }
}

struct SharedFileWriter {
    file: std::sync::Arc<Mutex<File>>,
}

struct LockedFileWriter<'a> {
    guard: std::sync::MutexGuard<'a, File>,
}

impl Write for LockedFileWriter<'_> {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        let n = self.guard.write(buf)?;
        let _ = self.guard.flush();
        Ok(n)
    }

    fn flush(&mut self) -> std::io::Result<()> {
        self.guard.flush()
    }
}

impl<'a> MakeWriter<'a> for SharedFileWriter {
    type Writer = LockedFileWriter<'a>;

    fn make_writer(&'a self) -> Self::Writer {
        let guard = self
            .file
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner());
        LockedFileWriter { guard }
    }
}

/// Initializes tracing to stderr AND a flushed file at `%LOCALAPPDATA%/ddtank-launcher/logs/launcher.log`.
pub fn init_logging() {
    let dir = log_dir();
    let _ = std::fs::create_dir_all(&dir);
    let path = log_file_path();

    // Rotate previous log to launcher.prev.log so disk usage stays bounded.
    if path.exists() {
        let prev = dir.join("launcher.prev.log");
        let _ = std::fs::rename(&path, prev);
    }

    let filter = EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| EnvFilter::new("info,wgpu=warn,naga=warn"));

    let stderr_layer = tracing_subscriber::fmt::layer()
        .with_writer(std::io::stderr)
        .with_ansi(true);

    match File::create(&path) {
        Ok(file) => {
            let file_writer = SharedFileWriter {
                file: std::sync::Arc::new(Mutex::new(file)),
            };
            let file_layer = tracing_subscriber::fmt::layer()
                .with_writer(file_writer)
                .with_ansi(false);
            tracing_subscriber::registry()
                .with(filter)
                .with(stderr_layer)
                .with(file_layer)
                .init();
            tracing::info!("Logging to {}", path.display());
        }
        Err(err) => {
            tracing_subscriber::registry()
                .with(filter)
                .with(stderr_layer)
                .init();
            tracing::warn!("Could not open log file {}: {err}", path.display());
        }
    }
}

/// Installs a panic hook that writes the panic, AVM2 callstack, GPU info, and Rust backtrace
/// to `crash.log` (and displays an error dialog on Windows).
pub fn install_panic_hook() {
    let prev = std::panic::take_hook();
    std::panic::set_hook(Box::new(move |info: &PanicHookInfo| {
        let timestamp = chrono::Local::now().format("%Y-%m-%d %H:%M:%S");
        let payload = info
            .payload()
            .downcast_ref::<&str>()
            .copied()
            .or_else(|| info.payload().downcast_ref::<String>().map(String::as_str))
            .unwrap_or("unknown panic payload");
        let location = info
            .location()
            .map(|l| format!("{}:{}:{}", l.file(), l.line(), l.column()))
            .unwrap_or_else(|| "<unknown location>".to_string());

        let mut avm2_trace = String::new();
        AVM2_CALLSTACK.with(|cell| {
            if let Some(cs) = &*cell.borrow() {
                cs.avm2(|trace| {
                    avm2_trace = trace.to_string();
                });
            }
        });

        let render_info = RENDER_INFO
            .get()
            .and_then(|m| m.lock().ok().map(|g| g.clone()))
            .unwrap_or_default();

        let backtrace = std::backtrace::Backtrace::force_capture();

        let report = format!(
            "=== DDTank Launcher Crash Report ({timestamp}) ===\n\
             Message:  {payload}\n\
             Location: {location}\n\
             GPU:      {render_info}\n\
             AVM2 Callstack:\n{avm2_trace}\n\
             Rust Backtrace:\n{backtrace}\n\n"
        );

        let crash_path = crash_file_path();
        if let Some(parent) = crash_path.parent() {
            let _ = std::fs::create_dir_all(parent);
        }
        if let Ok(mut f) = OpenOptions::new().create(true).append(true).open(&crash_path) {
            let _ = f.write_all(report.as_bytes());
            let _ = f.flush();
        }
        eprintln!("{report}");

        show_crash_dialog(payload, &location, &crash_path);
        prev(info);
    }));
}

#[cfg(windows)]
fn show_crash_dialog(payload: &str, location: &str, crash_path: &std::path::Path) {
    use std::ffi::OsStr;
    use std::os::windows::ffi::OsStrExt;
    use windows_sys::Win32::UI::WindowsAndMessaging::{MB_ICONERROR, MB_OK, MessageBoxW};

    let title: Vec<u16> = OsStr::new("DDTank Launcher - Crash Report")
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    let body_text = format!(
        "DDTank Launcher gặp lỗi nghiêm trọng:\n\n{payload}\n({location})\n\nChi tiết đã lưu tại:\n{}",
        crash_path.display()
    );
    let body: Vec<u16> = OsStr::new(&body_text)
        .encode_wide()
        .chain(std::iter::once(0))
        .collect();
    unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            body.as_ptr(),
            title.as_ptr(),
            MB_OK | MB_ICONERROR,
        );
    }
}

#[cfg(not(windows))]
fn show_crash_dialog(_payload: &str, _location: &str, _crash_path: &std::path::Path) {}
