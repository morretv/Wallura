//! CPU- und RAM-Auslastung für die kleinen Anzeigen unten auf dem Handy.
//!
//! Unter Windows über `GetSystemTimes` und `GlobalMemoryStatusEx`, auf allen
//! anderen Systemen über `/proc` – damit die Tests hier laufen können.

/// Ein Messpunkt in Prozent (0–100).
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Usage {
    pub cpu: f32,
    pub ram: f32,
}

/// Merkt sich den letzten CPU-Stand, weil Windows nur Zähler liefert.
#[derive(Debug, Default)]
pub struct Sampler {
    last: Option<(u64, u64, u64)>, // idle, kernel, user
    pub usage: Usage,
}

impl Sampler {
    pub fn new() -> Self {
        let mut sampler = Self::default();
        sampler.sample();
        sampler
    }

    /// Neuen Messpunkt holen und den geglätteten Wert zurückgeben.
    pub fn sample(&mut self) -> Usage {
        let counters = read_cpu();
        if let (Some(previous), Some(current)) = (self.last, counters) {
            let idle = current.0.saturating_sub(previous.0) as f64;
            let kernel = current.1.saturating_sub(previous.1) as f64;
            let user = current.2.saturating_sub(previous.2) as f64;
            let total = kernel + user; // kernel enthält die Leerlaufzeit
            if total > 0.0 {
                let busy = (total - idle).max(0.0);
                self.usage.cpu = ((busy / total) * 100.0).clamp(0.0, 100.0) as f32;
            }
        }
        self.last = counters;
        self.usage.ram = read_ram().unwrap_or(self.usage.ram);
        self.usage
    }
}

#[cfg(windows)]
fn read_cpu() -> Option<(u64, u64, u64)> {
    use windows::Win32::Foundation::FILETIME;
    use windows::Win32::System::Threading::GetSystemTimes;

    let mut idle = FILETIME::default();
    let mut kernel = FILETIME::default();
    let mut user = FILETIME::default();
    // Sicher: die drei Zeiger zeigen auf gültige, beschreibbare Strukturen.
    if unsafe { GetSystemTimes(Some(&mut idle), Some(&mut kernel), Some(&mut user)) }.is_err() {
        return None;
    }
    let to_u64 = |time: FILETIME| ((time.dwHighDateTime as u64) << 32) | time.dwLowDateTime as u64;
    Some((to_u64(idle), to_u64(kernel), to_u64(user)))
}

#[cfg(windows)]
fn read_ram() -> Option<f32> {
    use windows::Win32::System::SystemInformation::{GlobalMemoryStatusEx, MEMORYSTATUSEX};

    let mut status = MEMORYSTATUSEX {
        dwLength: std::mem::size_of::<MEMORYSTATUSEX>() as u32,
        ..Default::default()
    };
    // Sicher: die Struktur ist vollständig initialisiert.
    if unsafe { GlobalMemoryStatusEx(&mut status) }.is_err() {
        return None;
    }
    Some(status.dwMemoryLoad as f32)
}

#[cfg(not(windows))]
fn read_cpu() -> Option<(u64, u64, u64)> {
    let text = std::fs::read_to_string("/proc/stat").ok()?;
    let line = text.lines().next()?;
    let mut parts = line.split_whitespace();
    if parts.next()? != "cpu" {
        return None;
    }
    let numbers: Vec<u64> = parts.filter_map(|part| part.parse().ok()).collect();
    if numbers.len() < 5 {
        return None;
    }
    let idle = numbers[3] + numbers[4];
    let total: u64 = numbers.iter().sum();
    Some((idle, total, 0))
}

#[cfg(not(windows))]
fn read_ram() -> Option<f32> {
    let text = std::fs::read_to_string("/proc/meminfo").ok()?;
    let mut total = 0f64;
    let mut available = 0f64;
    for line in text.lines() {
        if let Some(value) = line.strip_prefix("MemTotal:") {
            total = value.trim().trim_end_matches(" kB").trim().parse().ok()?;
        } else if let Some(value) = line.strip_prefix("MemAvailable:") {
            available = value.trim().trim_end_matches(" kB").trim().parse().ok()?;
        }
    }
    if total <= 0.0 {
        return None;
    }
    Some((((total - available) / total) * 100.0).clamp(0.0, 100.0) as f32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sampler_reports_plausible_values() {
        let mut sampler = Sampler::new();
        std::thread::sleep(std::time::Duration::from_millis(60));
        let usage = sampler.sample();
        assert!((0.0..=100.0).contains(&usage.cpu), "{usage:?}");
        assert!((0.0..=100.0).contains(&usage.ram), "{usage:?}");
        assert!(usage.ram > 0.0, "RAM-Auslastung fehlt: {usage:?}");
    }
}
