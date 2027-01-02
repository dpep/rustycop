//! How many processes RuboCop may inspect files in. Each holds the project's RuboCop, so in a
//! container with many cores and little memory, one for each core would get the run killed.

use crate::config::Env;
use std::fmt;

/// The user's own say. The `parallel` gem reads it too, for RuboCop alone.
const VARIABLE: &str = "PARALLEL_PROCESSOR_COUNT";

/// For us, and for the process that the others are forked from.
const BASE: u64 = 500_000_000;
const EACH: u64 = 150_000_000;
/// With one, cops that remember files would see them all, which they don't where RuboCop
/// has more. It saves little too, as that one grows larger.
const FEWEST: usize = 2;

#[derive(Clone, Debug, PartialEq)]
pub(crate) struct Workers {
    pub(super) count: usize,
    /// How many there would be with more memory than these bytes.
    lowered: Option<(usize, u64)>,
}

impl Workers {
    /// `None` leaves it to the `parallel` gem, which has an error for a bad number.
    pub(super) fn now(env: &Env) -> Option<Self> {
        let Some(count) = env.var(VARIABLE) else {
            let cores = std::thread::available_parallelism().map_or(1, usize::from);
            let available = available_memory(|file| std::fs::read_to_string(file).ok());
            return Some(Self::of(cores, available));
        };
        let count = count.trim().parse().ok()?;
        Some(Self {
            count,
            lowered: None,
        })
    }

    fn of(cores: usize, available: Option<u64>) -> Self {
        let lower = |available: u64| {
            let fitting = available.saturating_sub(BASE) / EACH;
            let count = usize::try_from(fitting).map_or(cores, |fitting| fitting.max(FEWEST));
            (count < cores).then_some((count, available))
        };
        match available.and_then(lower) {
            Some((count, available)) => Self {
                count,
                lowered: Some((cores, available)),
            },
            None => Self {
                count: cores,
                lowered: None,
            },
        }
    }

    /// For a round with so many files.
    pub(super) fn for_files(&self, files: usize) -> Self {
        let cores = self.lowered.filter(|_| files > self.count);
        Self {
            count: self.count.min(files),
            lowered: cores.map(|(cores, available)| (cores.min(files), available)),
        }
    }
}

impl fmt::Display for Workers {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self.count {
            0 | 1 => f.write_str("in one process")?,
            count => write!(f, "in {count} processes")?,
        }
        match self.lowered {
            Some((cores, available)) => write!(
                f,
                ", not {cores}, as {:.1} GB of memory is available",
                available as f64 / 1e9
            ),
            None => Ok(()),
        }
    }
}

/// What the system has left, or our container or any group around it if that is less. Only
/// Linux says so in files. What a file holds without a limit, such as `max`, counts for nothing.
fn available_memory(read: impl Fn(&str) -> Option<String>) -> Option<u64> {
    let number = |text: String| text.trim().parse::<u64>().ok();
    let system = read("/proc/meminfo").and_then(|text| field(&text, "MemAvailable:"));
    let system = system.map(|kilobytes| kilobytes * 1024);

    let in_group = |dir: &str, [limit, used, cache]: [&str; 3]| {
        let limit = number(read(&format!("{dir}/{limit}"))?)?;
        let used = number(read(&format!("{dir}/{used}"))?)?;
        // Counts as used, but makes way for anything else.
        let cached = read(&format!("{dir}/memory.stat")).and_then(|text| field(&text, cache));
        Some(limit.saturating_sub(used.saturating_sub(cached.unwrap_or(0))))
    };
    let groups = read("/proc/self/cgroup").unwrap_or_default();
    let in_groups = groups.lines().filter_map(|line| {
        let (_, line) = line.split_once(':')?;
        let (controllers, path) = line.split_once(':')?;
        let (root, files) = if controllers.is_empty() {
            let files = ["memory.max", "memory.current", "inactive_file"];
            ("/sys/fs/cgroup", files)
        } else if controllers.split(',').any(|it| it == "memory") {
            let files = ["memory.limit_in_bytes", "memory.usage_in_bytes"];
            let files = [files[0], files[1], "total_inactive_file"];
            ("/sys/fs/cgroup/memory", files)
        } else {
            return None;
        };
        // In a container the path can be the host's. Then only the last of these is there.
        let around = path.match_indices('/').map(|(at, _)| &path[..at]);
        let dirs = around.chain([path.trim_end_matches('/')]);
        dirs.filter_map(|dir| in_group(&format!("{root}{dir}"), files))
            .min()
    });
    in_groups.chain(system).min()
}

fn field(text: &str, name: &str) -> Option<u64> {
    let mut lines = text.lines().map(str::split_whitespace);
    let mut words = lines.find_map(|mut words| (words.next() == Some(name)).then_some(words))?;
    words.next()?.parse().ok()
}

#[cfg(test)]
mod tests {
    use super::{Workers, available_memory};
    use crate::config::Env;

    const MEMINFO: (&str, &str) = (
        "/proc/meminfo",
        "MemTotal:       65536000 kB\nMemFree:         1000000 kB\nMemAvailable:   50000000 kB\n",
    );

    fn available(files: &[(&str, &str)]) -> Option<u64> {
        available_memory(|path| {
            let file = files.iter().find(|(name, _)| *name == path);
            file.map(|(_, text)| text.to_string())
        })
    }

    #[test]
    fn a_container_has_its_limit_less_what_it_cannot_give_back() {
        let v2 = [
            MEMINFO,
            ("/proc/self/cgroup", "0::/\n"),
            ("/sys/fs/cgroup/memory.max", "2147483648\n"),
            ("/sys/fs/cgroup/memory.current", "1900000000\n"),
            (
                "/sys/fs/cgroup/memory.stat",
                "anon 100000000\nfile 1800000000\nactive_file 50000000\ninactive_file 1700000000\n",
            ),
        ];
        assert_eq!(available(&v2), Some(1_947_483_648));
        // The path is the host's, and the files are at the top.
        let v1 = [
            MEMINFO,
            (
                "/proc/self/cgroup",
                "12:cpu,cpuacct:/docker/ab\n11:memory:/docker/ab\n0::/docker/ab\n",
            ),
            (
                "/sys/fs/cgroup/memory/memory.limit_in_bytes",
                "2147483648\n",
            ),
            (
                "/sys/fs/cgroup/memory/memory.usage_in_bytes",
                "1900000000\n",
            ),
            (
                "/sys/fs/cgroup/memory/memory.stat",
                "inactive_file 1\ntotal_inactive_file 1700000000\n",
            ),
        ];
        assert_eq!(available(&v1), Some(1_947_483_648));
    }

    #[test]
    fn the_tightest_limit_around_us_counts() {
        let pod = [
            MEMINFO,
            ("/proc/self/cgroup", "0::/kube/pod/ab\n"),
            ("/sys/fs/cgroup/kube/memory.max", "9000000000\n"),
            ("/sys/fs/cgroup/kube/memory.current", "1000000000\n"),
            ("/sys/fs/cgroup/kube/pod/memory.max", "2000000000\n"),
            ("/sys/fs/cgroup/kube/pod/memory.current", "500000000\n"),
            ("/sys/fs/cgroup/kube/pod/ab/memory.max", "max\n"),
            ("/sys/fs/cgroup/kube/pod/ab/memory.current", "400000000\n"),
        ];
        assert_eq!(available(&pod), Some(1_500_000_000));
    }

    #[test]
    fn without_a_limit_it_is_what_the_system_has() {
        let v2 = [
            MEMINFO,
            ("/proc/self/cgroup", "0::/user.slice\n"),
            ("/sys/fs/cgroup/user.slice/memory.max", "max\n"),
            ("/sys/fs/cgroup/user.slice/memory.current", "400000000\n"),
        ];
        let v1 = [
            MEMINFO,
            ("/proc/self/cgroup", "4:memory:/\n"),
            (
                "/sys/fs/cgroup/memory/memory.limit_in_bytes",
                "9223372036854771712\n",
            ),
            ("/sys/fs/cgroup/memory/memory.usage_in_bytes", "400000000\n"),
        ];
        assert_eq!(available(&v2), Some(51_200_000_000));
        assert_eq!(available(&v1), Some(51_200_000_000));
        assert_eq!(available(&[]), None);
    }

    #[test]
    fn there_are_as_many_as_fit() {
        let count = |cores, available| Workers::of(cores, available).count;
        assert_eq!(count(64, Some(2_000_000_000)), 10);
        assert_eq!(count(64, Some(0)), 2);
        assert_eq!(count(8, Some(2_000_000_000)), 8);
        assert_eq!(count(1, Some(0)), 1);
        assert_eq!(count(8, None), 8);
    }

    #[test]
    fn the_variable_wins() {
        let of = |count: &str| {
            let vars = [("PARALLEL_PROCESSOR_COUNT".to_owned(), count.to_owned())].into();
            let cwd = "/".to_owned();
            Workers::now(&Env { cwd, vars }).map(|workers| workers.count)
        };
        assert_eq!(of("1"), Some(1));
        assert_eq!(of("500"), Some(500));
        assert_eq!(of("many"), None);
    }

    #[test]
    fn they_say_why_there_are_fewer() {
        let workers = Workers::of(64, Some(2_000_000_000));
        let said = |files| workers.for_files(files).to_string();
        assert_eq!(
            said(30),
            "in 10 processes, not 30, as 2.0 GB of memory is available"
        );
        assert_eq!(said(7), "in 7 processes");
        assert_eq!(said(1), "in one process");
    }
}
