//! The first line of /proc/stat.

use std::fs;

pub struct Source;

impl Source {
    pub fn new() -> Self {
        Source
    }

    /// (busy, total) ticks since boot.
    pub fn ticks(&self) -> Option<(i64, i64)> {
        parse(&fs::read_to_string("/proc/stat").ok()?)
    }
}

/// Busy is everything but idle and iowait in the first 8 fields: user nice system idle iowait irq softirq steal.
fn parse(stat: &str) -> Option<(i64, i64)> {
    let f: Vec<i64> = stat.lines().next()?.split_whitespace().skip(1).take(8).map(|x| x.parse().ok()).collect::<Option<_>>()?;
    let total = f.iter().sum::<i64>();
    (f.len() == 8).then(|| (total - f[3] - f[4], total))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn busy_excludes_idle_and_iowait() {
        let stat = "cpu  4705 150 1120 16250 520 30 40 10 0 0\ncpu0 1175 37 280 4062 130 7 10 2 0 0\n";
        assert_eq!(parse(stat), Some((4705 + 150 + 1120 + 30 + 40 + 10, 22825)));
        assert_eq!(parse("cpu  1 2 3"), None);
    }
}
