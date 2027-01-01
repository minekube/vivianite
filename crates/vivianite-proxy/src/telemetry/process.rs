//! What Linux knows about the memory and the time of this process. Other systems don't have these files, so there it stays unknown.
// The part about containers is taken from Geyserite, see NOTICE

use std::fs::read_to_string;
use std::path::{Path, PathBuf};
use std::time::Duration;

#[derive(Debug, Default, PartialEq)]
pub struct Process {
    pub memory: Option<u64>,
    /// The most it ever had
    pub peak: Option<u64>,
    pub limit: Option<Limit>,
    /// Of the processor
    pub time: Option<Duration>,
}

/// The limit of a group of processes, such as a container
#[derive(Debug, PartialEq, Eq)]
pub struct Limit {
    pub bytes: u64,
    /// What counts for it, also of others in the group. Without files that the system could read again.
    pub used: Option<u64>,
}

impl Process {
    pub fn read(root: &Path) -> Self {
        let status = read_to_string(root.join("proc/self/status")).unwrap_or_default();
        let size = |name: &str| {
            let line = status.lines().find_map(|it| it.strip_prefix(name))?;
            line.trim().strip_suffix(" kB")?.trim().parse::<u64>().ok()?.checked_mul(1024)
        };
        let time = read_to_string(root.join("proc/self/stat")).ok().and_then(|it| processor_time(&it));
        Self { memory: size("VmRSS:"), peak: size("VmHWM:"), limit: Limit::find(root), time }
    }
}

/// The time in the program and in the system. Linux counts it in hundredths of a second for programs, whatever it does itself.
fn processor_time(stat: &str) -> Option<Duration> {
    // The name of the program can have spaces and brackets
    let mut numbers = stat.rsplit_once(')')?.1.split_ascii_whitespace().skip(11).map(str::parse::<u64>);
    let hundredths = numbers.next()?.ok()?.checked_add(numbers.next()?.ok()?)?;
    Some(Duration::from_millis(hundredths.checked_mul(10)?))
}

impl Limit {
    /// The smallest limit of the groups that this process is in, which can be in each other
    fn find(root: &Path) -> Option<Self> {
        let own = read_to_string(root.join("proc/self/cgroup")).ok()?;
        let mounted = root.join("sys/fs/cgroup");
        let groups = own.lines().filter_map(|line| {
            let (controllers, path) = line.split_once(':')?.1.split_once(':')?;
            if controllers.is_empty() {
                Some((mounted.clone(), path, ["memory.max", "memory.current", "inactive_file", "active_file"]))
            } else if controllers.split(',').any(|it| it == "memory") {
                let files = ["memory.limit_in_bytes", "memory.usage_in_bytes", "total_inactive_file", "total_active_file"];
                Some((mounted.join("memory"), path, files))
            } else {
                None
            }
        });
        let limits = groups.flat_map(|(mounted, path, files)| {
            // In a container its own group is at the top, even if the path is the one outside of it
            let path = Path::new(path.trim_start_matches('/'));
            path.ancestors().map(|group| (mounted.join(group), files)).collect::<Vec<_>>()
        });
        let limits = limits.filter_map(|(group, files)| {
            // Without a limit it is "max", or a number that no machine has
            let limit: u64 = read_to_string(group.join(files[0])).ok()?.trim().parse().ok()?;
            (limit > 0 && limit < 1 << 50).then_some((limit, group, files))
        });
        let (bytes, group, files) = limits.min_by_key(|(limit, ..)| *limit)?;
        Some(Self { bytes, used: used(group, files) })
    }
}

fn used(group: PathBuf, [_, usage, inactive, active]: [&str; 4]) -> Option<u64> {
    let usage: u64 = read_to_string(group.join(usage)).ok()?.trim().parse().ok()?;
    let statistics = read_to_string(group.join("memory.stat")).ok()?;
    let files = statistics.lines().filter_map(|it| it.split_once(' ')).filter(|(name, _)| [inactive, active].contains(name));
    Some(usage.saturating_sub(files.filter_map(|(_, it)| it.parse::<u64>().ok()).sum()))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A folder that is gone with the test
    struct Root(PathBuf);

    impl Root {
        fn new(name: &str, files: &[(&str, &str)]) -> Self {
            let root = std::env::temp_dir().join(format!("vivianite-{name}-{}", std::process::id()));
            for (path, content) in files {
                let path = root.join(path);
                std::fs::create_dir_all(path.parent().unwrap()).unwrap();
                std::fs::write(path, content).unwrap();
            }
            Self(root)
        }
    }

    impl Drop for Root {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn what_linux_says() {
        let root = Root::new(
            "process-2",
            &[
                ("proc/self/status", "Name:\tvivianite\nVmPeak:\t    9999 kB\nVmHWM:\t    2048 kB\nVmRSS:\t    1024 kB\n"),
                ("proc/self/stat", "7 (a) b) S 1 7 7 0 -1 4194560 100 0 0 0 150 50 0 0 20 0 5 0 100 1000 300"),
                ("proc/self/cgroup", "0::/pod/container\n"),
                ("sys/fs/cgroup/pod/container/memory.max", "max\n"),
                ("sys/fs/cgroup/pod/memory.max", "67108864\n"),
                ("sys/fs/cgroup/pod/memory.current", "50000000\n"),
                ("sys/fs/cgroup/pod/memory.stat", "anon 1\nfile 9000000\ninactive_file 8000000\nactive_file 1000000\n"),
            ],
        );
        let limit = Some(Limit { bytes: 64 << 20, used: Some(41_000_000) });
        let time = Some(Duration::from_secs(2));
        assert_eq!(Process::read(&root.0), Process { memory: Some(1 << 20), peak: Some(2 << 20), limit, time });
    }

    #[test]
    fn the_first_version_of_groups() {
        let root = Root::new(
            "process-1",
            &[
                ("proc/self/cgroup", "5:cpu:/a\n4:memory:/docker/abc\n"),
                // In a container only its own group is there
                ("sys/fs/cgroup/memory/memory.limit_in_bytes", "1000000\n"),
                ("sys/fs/cgroup/memory/memory.usage_in_bytes", "5000\n"),
                ("sys/fs/cgroup/memory/memory.stat", "inactive_file 1\ntotal_inactive_file 1000\ntotal_active_file 500\n"),
            ],
        );
        assert_eq!(Limit::find(&root.0), Some(Limit { bytes: 1_000_000, used: Some(3500) }));
    }

    #[test]
    fn nothing_is_made_up() {
        assert_eq!(Process::read(Path::new("/nowhere")), Process::default());
        let own = Process::read(Path::new("/"));
        assert_eq!(own.memory.is_some() && own.peak.is_some() && own.time.is_some(), cfg!(target_os = "linux"), "{own:?}");
    }
}
