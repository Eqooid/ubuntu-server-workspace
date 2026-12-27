pub struct Stats {
    pub count: usize,
    pub values: [f64; 5],
}

pub fn summarize(data: impl Iterator<Item = Option<f64>>) -> Option<Stats> {
    let mut v: Vec<_> = data.flatten().filter(|x| x.is_finite()).collect();
    let n = v.len();
    if n == 0 {
        return None;
    }
    v.sort_unstable_by(f64::total_cmp);
    let mid = n / 2;
    let median = if n.is_multiple_of(2) {
        v[mid - 1].midpoint(v[mid])
    } else {
        v[mid]
    };
    let sum = v.iter().sum::<f64>();
    let mean = if sum.is_finite() {
        sum / n as f64
    } else {
        // Scale before summation only when the sum itself would overflow.
        let scale = v[0].abs().max(v[n - 1].abs());
        (v.iter().map(|x| x / scale).sum::<f64>() / n as f64) * scale
    };
    mean.is_finite().then(|| Stats {
        count: n,
        values: [v[0], v[n - 1], mean, median, v[(95 * n).div_ceil(100) - 1]],
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn ranks_and_missing_values() {
        assert!(summarize([None, Some(f64::NAN), Some(f64::INFINITY)].into_iter()).is_none());
        let s = summarize((1..=20).rev().map(|i| Some(i as f64))).unwrap();
        assert_eq!(s.values, [1., 20., 10.5, 10.5, 19.]);
        let s = summarize([None, Some(5.), Some(1.), Some(5.)].into_iter()).unwrap();
        assert_eq!((s.count, s.values[3]), (3, 5.));
        assert_eq!(
            summarize([Some(f64::MAX); 2].into_iter()).unwrap().values[3],
            f64::MAX
        );
    }
}
