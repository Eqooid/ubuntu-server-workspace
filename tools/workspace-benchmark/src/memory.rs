pub fn kib(text: &str, key: &str) -> Option<u64> {
    let mut fields = text
        .lines()
        .find_map(|s| s.strip_prefix(key))?
        .split_ascii_whitespace();
    let value = fields.next()?.parse().ok()?;
    (fields.next() == Some("kB") && fields.next().is_none()).then_some(value)
}

#[derive(Default)]
pub struct Memory {
    pub total: Option<u64>,
    pub free: Option<u64>,
    pub available: Option<u64>,
    pub buffers: Option<u64>,
    pub cached: Option<u64>,
    pub reclaimable: Option<u64>,
    pub shmem: Option<u64>,
    pub swap: Option<u64>,
    pub swap_free: Option<u64>,
    pub used: Option<u64>,
    pub unavailable: Option<u64>,
}

pub fn parse(text: &str) -> Memory {
    let get = |key| kib(text, key);
    let total = get("MemTotal:").filter(|n| *n > 0);
    let within = |key| get(key).filter(|n| total.is_none_or(|t| *n <= t));
    let available = within("MemAvailable:");
    let swap = get("SwapTotal:");
    let swap_free = get("SwapFree:").filter(|n| swap.is_none_or(|s| *n <= s));
    Memory {
        total,
        available,
        free: within("MemFree:"),
        buffers: within("Buffers:"),
        cached: within("Cached:"),
        reclaimable: within("SReclaimable:"),
        shmem: within("Shmem:"),
        swap,
        swap_free,
        used: swap.zip(swap_free).and_then(|(s, f)| s.checked_sub(f)),
        unavailable: total.zip(available).and_then(|(t, a)| t.checked_sub(a)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn estimates_and_swap() {
        let m = parse(
            "MemTotal: 1024 kB\nMemFree: 10 kB\nMemAvailable: 100 kB\nSwapTotal: 200 kB\nSwapFree: 150 kB",
        );
        assert_eq!(
            (m.unavailable, m.free, m.used),
            (Some(924), Some(10), Some(50))
        );
        assert_eq!(parse("SwapTotal: 0 kB\nSwapFree: 0 kB").used, Some(0));
    }
    #[test]
    fn invalid_or_absent_fields_are_unknown() {
        let m = parse(
            "MemTotal: 1 kB\nMemAvailable: 2 kB\nMemFree: 1 MB\nSwapTotal: 0 kB\nSwapFree: 1 kB",
        );
        assert_eq!(
            (m.available, m.free, m.used, m.cached),
            (None, None, None, None)
        );
        assert_eq!(parse("").swap, None);
    }
}
