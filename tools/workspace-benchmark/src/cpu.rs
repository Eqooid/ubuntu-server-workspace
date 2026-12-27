#[derive(Default)]
pub struct Stat {
    counters: Option<Vec<u64>>,
    pub cpus: Vec<u32>,
    pub switches: Option<u64>,
    pub running: Option<u64>,
    pub blocked: Option<u64>,
}

pub fn parse(text: &str) -> Stat {
    let mut stat = Stat::default();
    for line in text.lines() {
        let mut fields = line.split_ascii_whitespace();
        let Some(key) = fields.next() else { continue };
        match key {
            "cpu" => {
                stat.counters = fields
                    .take(10)
                    .map(str::parse)
                    .collect::<Result<Vec<_>, _>>()
                    .ok()
                    .filter(|v| v.len() >= 4)
            }
            "ctxt" => stat.switches = fields.next().and_then(|v| v.parse().ok()),
            "procs_running" => stat.running = fields.next().and_then(|v| v.parse().ok()),
            "procs_blocked" => stat.blocked = fields.next().and_then(|v| v.parse().ok()),
            _ => {
                if let Some(id) = key.strip_prefix("cpu").and_then(|s| s.parse().ok()) {
                    stat.cpus.push(id)
                }
            }
        }
    }
    stat
}

#[derive(Clone, Copy)]
pub struct Delta {
    pub busy: u64,
    pub total: u64,
    pub percentages: [Option<f64>; 6],
}

pub fn delta(old: &Stat, new: &Stat) -> Option<Delta> {
    let (a, b) = (old.counters.as_ref()?, new.counters.as_ref()?);
    if a.len() != b.len() || old.cpus != new.cpus {
        return None;
    }
    // Guest time is already in user and nice. Absent trailing categories
    // contribute no ticks to the observed denominator.
    let mut d = [0_u64; 8];
    for ((slot, x), y) in d.iter_mut().zip(a).zip(b) {
        *slot = y.checked_sub(*x)?
    }
    let total = d.iter().copied().try_fold(0_u64, u64::checked_add)?;
    if total == 0 {
        return None;
    }
    let user = d[0] + d[1];
    let system = d[2] + d[5] + d[6];
    let busy = user + system;
    let pct = |ticks| Some(100.0 * ticks as f64 / total as f64);
    Some(Delta {
        busy,
        total,
        percentages: [
            pct(busy),
            pct(d[3]),
            pct(user),
            pct(system),
            b.get(4).and_then(|_| pct(d[4])),
            b.get(7).and_then(|_| pct(d[7])),
        ],
    })
}

pub fn rate(old: Option<u64>, new: Option<u64>, seconds: f64) -> Option<f64> {
    let value = new?.checked_sub(old?)? as f64 / seconds;
    (seconds > 0.0 && value.is_finite()).then_some(value)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn categories_exclude_guest_duplicates() {
        let a = parse("cpu 1 2 3 4 5 6 7 8 0 0\ncpu0 1");
        let b = parse("cpu 11 12 13 44 15 11 12 18 6 7\ncpu0 1\nctxt 40");
        assert_eq!(
            delta(&a, &b).unwrap().percentages,
            [40., 40., 20., 20., 10., 10.].map(Some)
        );
        assert_eq!(rate(Some(10), b.switches, 1.5), Some(20.));
        assert!(rate(b.switches, Some(1), 1.).is_none());
    }
    #[test]
    fn topology_reset_overflow_and_truncation() {
        let a = parse("cpu 1 1 1 1 1");
        for b in [
            "cpu 2 2 2",
            "cpu 2 2 x 2 2",
            "cpu 1 1 1 1 1",
            "cpu 2 2 2 2 0",
            "cpu 0 2 2 2 2",
            "cpu 2 2 2 2 2\ncpu1 2",
            "cpu 18446744073709551615 3 3 3 3",
        ] {
            assert!(delta(&a, &parse(b)).is_none());
        }
        let short = delta(&parse("cpu 1 1 1 1"), &parse("cpu 1 1 1 2")).unwrap();
        assert_eq!(short.percentages[4], None);
    }
}
