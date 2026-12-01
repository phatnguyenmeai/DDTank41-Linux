//! Lightweight process RAM & wgpu GPU allocator telemetry.

#[derive(Debug, Clone, Copy, Default)]
pub struct MemorySnapshot {
    /// Resident process memory (Windows Working Set / Linux RSS) in bytes.
    pub process_rss_bytes: u64,
    /// Private committed bytes (Windows PagefileUsage/PrivateUsage), 0 if unavailable.
    pub process_private_bytes: u64,
    /// Bytes actively allocated inside `wgpu`'s GPU sub-allocator (`gpu-allocator`).
    pub gpu_allocated_bytes: u64,
    /// Total bytes reserved by `wgpu`'s GPU sub-allocator heaps (VRAM + shared RAM).
    pub gpu_reserved_bytes: u64,
}

impl MemorySnapshot {
    /// Primary RAM figure displayed in the toolbar (prefers RSS/Working Set, falls back to GPU reserved).
    pub fn display_ram_bytes(&self) -> u64 {
        if self.process_rss_bytes > 0 {
            self.process_rss_bytes
        } else {
            self.gpu_reserved_bytes
        }
    }

    pub fn display_ram_mb(&self) -> f64 {
        self.display_ram_bytes() as f64 / (1024.0 * 1024.0)
    }

    pub fn gpu_allocated_mb(&self) -> f64 {
        self.gpu_allocated_bytes as f64 / (1024.0 * 1024.0)
    }

    pub fn gpu_reserved_mb(&self) -> f64 {
        self.gpu_reserved_bytes as f64 / (1024.0 * 1024.0)
    }

    pub fn format_short(&self) -> String {
        let bytes = self.display_ram_bytes();
        if bytes == 0 {
            return "RAM: --".to_string();
        }
        let mb = bytes as f64 / (1024.0 * 1024.0);
        if mb >= 1024.0 {
            format!("RAM: {:.2} GB", mb / 1024.0)
        } else {
            format!("RAM: {:.0} MB", mb)
        }
    }

    pub fn format_tooltip(&self) -> String {
        let mut lines = Vec::new();
        if self.process_rss_bytes > 0 {
            lines.push(format!(
                "RAM tiến trình (Working Set / RSS): {}",
                format_bytes(self.process_rss_bytes)
            ));
        }
        if self.process_private_bytes > 0 {
            lines.push(format!(
                "RAM riêng (Private Commit): {}",
                format_bytes(self.process_private_bytes)
            ));
        }
        if self.gpu_reserved_bytes > 0 || self.gpu_allocated_bytes > 0 {
            lines.push(format!(
                "GPU đang dùng / giữ chỗ: {} / {}",
                format_bytes(self.gpu_allocated_bytes),
                format_bytes(self.gpu_reserved_bytes)
            ));
        }
        lines.push(
            "Launcher tự dọn GC + GPU TexturePool định kỳ mỗi 45 giây.\n\
             Nhấn nút này để dọn ngay. Nếu chơi nhiều giờ và RAM vẫn cao\n\
             do Ruffle giữ lại SWF map/item đã nạp, nhấn 'Tải lại' để giải phóng hoàn toàn."
                .to_string(),
        );
        lines.join("\n")
    }
}

pub fn format_bytes(bytes: u64) -> String {
    const MIB: f64 = 1024.0 * 1024.0;
    const GIB: f64 = 1024.0 * 1024.0 * 1024.0;
    let b = bytes as f64;
    if b >= GIB {
        format!("{:.2} GB", b / GIB)
    } else {
        format!("{:.0} MB", b / MIB)
    }
}

pub fn sample_memory(device: &wgpu::Device) -> MemorySnapshot {
    let (process_rss_bytes, process_private_bytes) = sample_process_memory();
    let (gpu_allocated_bytes, gpu_reserved_bytes) = match device.generate_allocator_report() {
        Some(report) => (report.total_allocated_bytes, report.total_reserved_bytes),
        None => (0, 0),
    };
    MemorySnapshot {
        process_rss_bytes,
        process_private_bytes,
        gpu_allocated_bytes,
        gpu_reserved_bytes,
    }
}

#[cfg(windows)]
fn sample_process_memory() -> (u64, u64) {
    use std::mem::{size_of, zeroed};
    use windows_sys::Win32::System::ProcessStatus::{
        K32GetProcessMemoryInfo, PROCESS_MEMORY_COUNTERS, PROCESS_MEMORY_COUNTERS_EX,
    };
    use windows_sys::Win32::System::Threading::GetCurrentProcess;

    unsafe {
        let mut counters: PROCESS_MEMORY_COUNTERS_EX = zeroed();
        counters.cb = size_of::<PROCESS_MEMORY_COUNTERS_EX>() as u32;
        let ok = K32GetProcessMemoryInfo(
            GetCurrentProcess(),
            (&mut counters as *mut PROCESS_MEMORY_COUNTERS_EX).cast::<PROCESS_MEMORY_COUNTERS>(),
            counters.cb,
        );
        if ok != 0 {
            (counters.WorkingSetSize as u64, counters.PrivateUsage as u64)
        } else {
            (0, 0)
        }
    }
}

#[cfg(target_os = "linux")]
fn sample_process_memory() -> (u64, u64) {
    // `/proc/self/statm` fields: size resident shared text lib data dt (in pages)
    let page_size = 4096u64;
    let Ok(raw) = std::fs::read_to_string("/proc/self/statm") else {
        return (0, 0);
    };
    let mut parts = raw.split_whitespace();
    let _total_pages = parts.next();
    let rss_pages: u64 = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    let shared_pages: u64 = parts.next().and_then(|s| s.parse().ok()).unwrap_or(0);
    let rss = rss_pages.saturating_mul(page_size);
    let private = rss_pages.saturating_sub(shared_pages).saturating_mul(page_size);
    (rss, private)
}

#[cfg(not(any(windows, target_os = "linux")))]
fn sample_process_memory() -> (u64, u64) {
    (0, 0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn format_short_switches_to_gb_at_1024_mb() {
        let snap_mb = MemorySnapshot {
            process_rss_bytes: 512 * 1024 * 1024,
            ..Default::default()
        };
        assert_eq!(snap_mb.format_short(), "RAM: 512 MB");

        let snap_gb = MemorySnapshot {
            process_rss_bytes: 1536 * 1024 * 1024,
            ..Default::default()
        };
        assert_eq!(snap_gb.format_short(), "RAM: 1.50 GB");
    }

    #[test]
    fn process_memory_sampler_returns_non_zero_on_supported_os() {
        let (rss, _priv) = sample_process_memory();
        #[cfg(any(windows, target_os = "linux"))]
        assert!(rss > 0, "expected positive process RSS");
        #[cfg(not(any(windows, target_os = "linux")))]
        let _ = rss;
    }
}
