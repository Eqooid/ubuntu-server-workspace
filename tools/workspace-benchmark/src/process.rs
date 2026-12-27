use crate::{cpu::rate, memory::kib};
use std::{fs, io, path::Path};

pub fn ticks(text: &str) -> Option<u64> {
    // Field 3 follows the final ')' even when comm contains ')' or spaces.
    let mut fields = text.rsplit_once(')')?.1.split_ascii_whitespace();
    let user: u64 = fields.nth(11)?.parse().ok()?;
    user.checked_add(fields.next()?.parse().ok()?)
}

pub fn utilization(a: Option<u64>, b: Option<u64>, seconds: f64, hz: Option<u64>) -> Option<f64> {
    if !seconds.is_finite() || seconds <= 0.0 {
        return None;
    }
    let percent = 100.0 * rate(a, b, seconds)? / hz.filter(|h| *h > 0)? as f64;
    percent.is_finite().then_some(percent)
}

#[derive(Default)]
pub struct Observer {
    pub rss: Option<u64>,
    pub peak: Option<u64>,
    pub pss: Option<u64>,
}

pub fn observer() -> Observer {
    let status = fs::read_to_string("/proc/self/status").unwrap_or_default();
    Observer {
        rss: kib(&status, "VmRSS:"),
        peak: kib(&status, "VmHWM:"),
        pss: fs::read_to_string("/proc/self/smaps_rollup")
            .ok()
            .and_then(|s| kib(&s, "Pss:")),
    }
}

#[derive(Default)]
pub struct Inventory {
    pub candidates: u64,
    pub threads: Option<u64>,
    pub inspected: u64,
    pub denied: u64,
    pub gone: u64,
    pub unavailable: u64,
    pub rss_count: u64,
    pub pss_count: u64,
    pub rss: Option<u64>,
    pub pss: Option<u64>,
}

fn accumulate(sum: &mut Option<u64>, count: &mut u64, value: Option<u64>) {
    if let Some(n) = value {
        *sum = if *count == 0 {
            Some(n)
        } else {
            sum.and_then(|s| s.checked_add(n))
        };
        *count += 1;
    }
}

impl Inventory {
    fn inspect(&mut self, path: &Path, broad: bool) {
        self.candidates += 1;
        let status = fs::read_to_string(path.join("status"));
        let text = status.as_deref().unwrap_or("");
        let threads = text
            .lines()
            .find_map(|l| l.strip_prefix("Threads:"))
            .and_then(|s| s.trim().parse().ok());
        self.threads = self
            .threads
            .zip(threads)
            .and_then(|(s, n)| s.checked_add(n));
        let mut complete = threads.is_some();
        let mut error = status.as_ref().err().map(io::Error::kind);
        if broad {
            let rss = kib(text, "VmRSS:");
            let maps = fs::read_to_string(path.join("smaps_rollup"));
            let pss = maps.as_deref().ok().and_then(|s| kib(s, "Pss:"));
            accumulate(&mut self.rss, &mut self.rss_count, rss);
            accumulate(&mut self.pss, &mut self.pss_count, pss);
            complete &= rss.is_some() && pss.is_some();
            error = error.or_else(|| maps.err().map(|e| e.kind()));
        }
        self.record(complete, error, path);
    }

    fn record(&mut self, complete: bool, error: Option<io::ErrorKind>, path: &Path) {
        if complete {
            self.inspected += 1
        } else if error == Some(io::ErrorKind::PermissionDenied) {
            self.denied += 1
        } else if matches!(path.try_exists(), Ok(false)) {
            self.gone += 1
        } else {
            self.unavailable += 1
        }
    }
}

pub fn inventory(broad: bool) -> Option<Inventory> {
    let mut counts = Inventory {
        threads: Some(0),
        ..Inventory::default()
    };
    for entry in fs::read_dir("/proc").ok()? {
        let entry = entry.ok()?;
        if entry
            .file_name()
            .as_encoded_bytes()
            .iter()
            .all(u8::is_ascii_digit)
        {
            counts.inspect(&entry.path(), broad);
        }
    }
    Some(counts)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn self_accounting() {
        let t = ticks("123 (a ) b (x)) S 1 2 3 4 5 6 7 8 9 10 20 30 90");
        assert_eq!(t, Some(50));
        assert_eq!(utilization(Some(10), t, 2., Some(100)), Some(20.));
        assert_eq!(utilization(Some(10), t, 2., None), None);
        assert_eq!(kib("VmRSS: 30 kB", "VmRSS:"), Some(30));
        assert_eq!(kib("Pss: 8 kB\nPss_Dirty: 2 kB", "Pss:"), Some(8));
    }
    #[test]
    fn missing_status_is_not_zero() {
        let mut i = Inventory::default();
        let path = Path::new("/proc/-1");
        i.inspect(path, true);
        i.record(false, Some(io::ErrorKind::PermissionDenied), path);
        assert_eq!((i.gone, i.denied, i.pss, i.threads), (1, 1, None, None));
    }
}
