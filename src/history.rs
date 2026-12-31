use std::{
    fs::{self, File, OpenOptions},
    io::{Read, Write},
    os::{
        fd::AsRawFd,
        unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt},
    },
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
    time::{Duration, Instant},
};

const MAX_BYTES: usize = 4 * 1024 * 1024;
const MAX_ENTRY: usize = 64 * 1024;
static NEXT_FILE: AtomicU64 = AtomicU64::new(0);
type Result<T> = std::result::Result<T, String>;

#[derive(Clone)]
pub struct SharedHistory {
    pub path: Option<PathBuf>,
    pub limit: usize,
    pub entries: Vec<String>,
}
impl Default for SharedHistory {
    fn default() -> Self {
        Self {
            path: None,
            limit: 1000,
            entries: Vec::new(),
        }
    }
}
impl SharedHistory {
    pub fn enable(&mut self, path: &str, limit: usize) -> Result<()> {
        let path = PathBuf::from(path);
        if !path.is_absolute() || path.file_name().is_none() || !(1..=10000).contains(&limit) {
            return Err("history requires an absolute file path and limit 1..10000".into());
        }
        self.path = Some(path);
        self.limit = limit;
        Ok(())
    }
    pub fn sync(&mut self) -> Result<()> {
        if let Some(path) = &self.path {
            self.entries = transact(path, self.limit, None, false)?;
        }
        Ok(())
    }
    pub fn remember(&mut self, command: &str) -> Result<()> {
        if command.starts_with(' ') || command.trim().is_empty() {
            return Ok(());
        }
        let command = command.trim_end_matches('\n');
        if command.len() > MAX_ENTRY || command.contains('\0') {
            return Err("history entry is too large or contains NUL; not recorded".into());
        }
        append(&mut self.entries, command, self.limit);
        if let Some(path) = &self.path {
            self.entries = transact(path, self.limit, Some(command), false)?;
        }
        Ok(())
    }
    pub fn clear(&mut self) -> Result<()> {
        if let Some(path) = &self.path {
            transact(path, self.limit, None, true)?;
        }
        self.entries.clear();
        Ok(())
    }
}
fn append(entries: &mut Vec<String>, command: &str, limit: usize) {
    if entries.last().is_none_or(|last| last != command) {
        entries.push(command.into());
    }
    if entries.len() > limit {
        entries.drain(..entries.len() - limit);
    }
}
fn checked_file(path: &Path, create: bool) -> Result<File> {
    let file = OpenOptions::new()
        .read(true)
        .write(create)
        .create(create)
        .mode(0o600)
        .custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK | libc::O_CLOEXEC)
        .open(path)
        .map_err(|_| "cannot open history file safely")?;
    let meta = file.metadata().map_err(|_| "cannot inspect history file")?;
    if !meta.is_file()
        || meta.uid() != unsafe { libc::geteuid() }
        || meta.mode() & 0o077 != 0
        || meta.nlink() != 1
    {
        return Err("history file must be private, owned, regular, and singly linked".into());
    }
    Ok(file)
}
fn transact(path: &Path, limit: usize, command: Option<&str>, clear: bool) -> Result<Vec<String>> {
    let parent = path.parent().ok_or("history parent required")?;
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(parent)
        .map_err(|_| "cannot create history directory")?;
    let dir = OpenOptions::new()
        .read(true)
        .custom_flags(libc::O_DIRECTORY | libc::O_NOFOLLOW | libc::O_CLOEXEC)
        .open(parent)
        .map_err(|_| "cannot open history directory safely")?;
    let meta = dir
        .metadata()
        .map_err(|_| "cannot inspect history directory")?;
    if meta.uid() != unsafe { libc::geteuid() } || meta.mode() & 0o077 != 0 {
        return Err("history directory must be private and owned by the user".into());
    }
    let mut lock_name = path.as_os_str().to_os_string();
    lock_name.push(".lock");
    let lock = checked_file(Path::new(&lock_name), true)?;
    let start = Instant::now();
    while unsafe { libc::flock(lock.as_raw_fd(), libc::LOCK_EX | libc::LOCK_NB) } != 0 {
        if std::io::Error::last_os_error().raw_os_error() != Some(libc::EWOULDBLOCK)
            || start.elapsed() > Duration::from_millis(500)
        {
            return Err("cannot acquire history lock".into());
        }
        std::thread::sleep(Duration::from_millis(5));
    }
    let mut entries = Vec::new();
    if fs::symlink_metadata(path).is_ok() {
        let file = checked_file(path, false)?;
        if file.metadata().map_err(|_| "cannot inspect history")?.len() > MAX_BYTES as u64 {
            return Err("history file exceeds size limit".into());
        }
        let mut data = String::new();
        file.take(MAX_BYTES as u64 + 1)
            .read_to_string(&mut data)
            .map_err(|_| "cannot read UTF-8 history")?;
        if data.len() > MAX_BYTES {
            return Err("history file exceeds size limit".into());
        }
        for line in data.lines() {
            let entry: String =
                serde_json::from_str(line).map_err(|_| "invalid history data; file unchanged")?;
            if entry.len() > MAX_ENTRY || entry.contains('\0') {
                return Err("invalid history entry; file unchanged".into());
            }
            append(&mut entries, &entry, limit);
        }
    }
    if clear {
        entries.clear();
    }
    if let Some(command) = command {
        append(&mut entries, command, limit);
    }
    if command.is_some() || clear {
        let mut lines: std::collections::VecDeque<String> = entries
            .iter()
            .map(|s| serde_json::to_string(s).unwrap() + "\n")
            .collect();
        let mut bytes: usize = lines.iter().map(String::len).sum();
        while bytes > MAX_BYTES {
            bytes -= lines.pop_front().unwrap().len();
            entries.remove(0);
        }
        let temporary = parent.join(format!(
            ".bosh-history-{}-{}",
            std::process::id(),
            NEXT_FILE.fetch_add(1, Ordering::Relaxed)
        ));
        let mut file = OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .custom_flags(libc::O_NOFOLLOW | libc::O_CLOEXEC)
            .open(&temporary)
            .map_err(|_| "cannot create history replacement")?;
        let result = (|| {
            for line in lines {
                file.write_all(line.as_bytes())?;
            }
            file.sync_all()?;
            fs::rename(&temporary, path)?;
            dir.sync_all()
        })();
        if result.is_err() {
            let _ = fs::remove_file(&temporary);
            return Err("cannot persist history".into());
        }
    }
    Ok(entries)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::os::unix::fs::{PermissionsExt, symlink};
    fn root() -> PathBuf {
        let path = std::env::temp_dir().join(format!(
            "bosh-history-test-{}-{}",
            std::process::id(),
            NEXT_FILE.fetch_add(1, Ordering::Relaxed)
        ));
        fs::DirBuilder::new().mode(0o700).create(&path).unwrap();
        path
    }
    #[test]
    fn concurrent_writers_merge_and_multiline_entries_round_trip() {
        let root = root();
        let file = root.join("history");
        let threads: Vec<_> = (0..8)
            .map(|n| {
                let file = file.clone();
                std::thread::spawn(move || {
                    let mut history = SharedHistory::default();
                    history.enable(file.to_str().unwrap(), 100).unwrap();
                    for i in 0..5 {
                        history
                            .remember(&format!("echo {n}:{i}\necho second"))
                            .unwrap();
                    }
                })
            })
            .collect();
        for thread in threads {
            thread.join().unwrap();
        }
        let mut history = SharedHistory::default();
        history.enable(file.to_str().unwrap(), 100).unwrap();
        history.sync().unwrap();
        assert_eq!(history.entries.len(), 40);
        assert_eq!(fs::metadata(&file).unwrap().mode() & 0o777, 0o600);
        history.remember(" secret").unwrap();
        history.remember("\n").unwrap();
        history.sync().unwrap();
        assert_eq!(history.entries.len(), 40);
        history.clear().unwrap();
        assert_eq!(fs::read_to_string(&file).unwrap(), "");
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn unsafe_files_and_corruption_are_not_overwritten() {
        let root = root();
        let file = root.join("history");
        let target = root.join("target");
        fs::write(&target, "private").unwrap();
        symlink(&target, &file).unwrap();
        assert!(transact(&file, 10, Some("echo test"), false).is_err());
        assert_eq!(fs::read_to_string(&target).unwrap(), "private");
        fs::remove_file(&file).unwrap();
        fs::write(&file, "secret malformed content").unwrap();
        fs::set_permissions(&file, fs::Permissions::from_mode(0o600)).unwrap();
        let error = transact(&file, 10, Some("echo test"), false).unwrap_err();
        assert!(!error.contains("secret"));
        assert_eq!(
            fs::read_to_string(&file).unwrap(),
            "secret malformed content"
        );
        fs::write(&file, "\"valid\"\n").unwrap();
        fs::set_permissions(&file, fs::Permissions::from_mode(0o644)).unwrap();
        assert!(transact(&file, 10, None, false).is_err());
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn unsafe_lock_and_parent_paths_and_hardlinks_are_rejected() {
        let root = root();
        let file = root.join("history");
        let target = root.join("target");
        fs::write(&target, "\"private\"\n").unwrap();
        fs::set_permissions(&target, fs::Permissions::from_mode(0o600)).unwrap();
        fs::hard_link(&target, &file).unwrap();
        assert!(transact(&file, 10, Some("new"), false).is_err());
        fs::remove_file(&file).unwrap();
        fs::remove_file(root.join("history.lock")).unwrap();
        symlink(&target, root.join("history.lock")).unwrap();
        assert!(transact(&file, 10, Some("new"), false).is_err());
        fs::remove_file(root.join("history.lock")).unwrap();
        fs::set_permissions(&root, fs::Permissions::from_mode(0o755)).unwrap();
        assert!(transact(&file, 10, None, false).is_err());
        fs::set_permissions(&root, fs::Permissions::from_mode(0o700)).unwrap();
        let alias = root.join("alias");
        symlink(&root, &alias).unwrap();
        assert!(transact(&alias.join("history"), 10, None, false).is_err());
        assert_eq!(fs::read_to_string(target).unwrap(), "\"private\"\n");
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn retention_and_duplicate_rules() {
        let root = root();
        let mut history = SharedHistory::default();
        history
            .enable(root.join("history").to_str().unwrap(), 2)
            .unwrap();
        for command in ["one", "one", "two\nlines\n", "three"] {
            history.remember(command).unwrap();
        }
        history.sync().unwrap();
        assert_eq!(history.entries, ["two\nlines", "three"]);
        fs::remove_dir_all(root).unwrap();
    }
}
