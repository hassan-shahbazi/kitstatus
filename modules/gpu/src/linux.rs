//! nvidia-smi: gpu <nvidia index> <label>.

use module::{level, Block};

use crate::GPU;

pub struct Source {
    index: String,
    label: String,
}

impl Source {
    pub fn new() -> Self {
        Source { index: module::arg(1, "nvidia index"), label: module::arg(2, "label") }
    }

    pub fn block(&self) -> Option<Block> {
        let query = "--query-gpu=utilization.gpu,memory.used,memory.reserved,memory.total";
        let out = module::output("nvidia-smi", &["-i", &self.index, query, "--format=csv,noheader,nounits"]).ok()?;
        let (util, mem) = parse(&out)?;
        Some(Block::new(level(util.max(mem) as f64, 80.0, 95.0), format!("{GPU} {util}%/{mem}% ({})", self.label)))
    }
}

/// (utilization %, memory %) of a "util, used, reserved, total" line, memory in MiB.
fn parse(line: &str) -> Option<(u64, u64)> {
    let f: Vec<u64> = line.trim().split(',').map(|x| x.trim().parse().ok()).collect::<Option<_>>()?;
    let [util, used, reserved, total] = f[..] else { return None };
    Some((util, ((used + reserved) * 100).checked_div(total)?))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn memory_counts_reserved() {
        assert_eq!(parse("37, 20480, 512, 24576\n"), Some((37, 85)));
        assert_eq!(parse("0, 1, [N/A], 24576\n"), None);
    }
}
