use std::{ffi::CString, io, os::fd::RawFd, os::unix::process::CommandExt, process::Command};

pub fn fork() -> io::Result<i32> {
    // The interpreter is single-threaded; no worker threads exist at fork points.
    let pid = unsafe { libc::fork() };
    if pid < 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(pid)
    }
}
pub fn exit(code: i32) -> ! {
    unsafe { libc::_exit(code & 255) }
}
pub fn pipe() -> io::Result<(RawFd, RawFd)> {
    let mut fds = [0; 2];
    if unsafe { libc::pipe(fds.as_mut_ptr()) } < 0 {
        return Err(io::Error::last_os_error());
    }
    for fd in fds {
        if unsafe { libc::fcntl(fd, libc::F_SETFD, libc::FD_CLOEXEC) } < 0 {
            let error = io::Error::last_os_error();
            close(fds[0]);
            close(fds[1]);
            return Err(error);
        }
    }
    Ok((fds[0], fds[1]))
}

pub fn close(fd: RawFd) {
    unsafe {
        libc::close(fd);
    }
}
pub fn dup2(from: RawFd, to: RawFd) -> io::Result<()> {
    if unsafe { libc::dup2(from, to) } < 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(())
    }
}
pub fn duplicate(fd: RawFd, minimum: RawFd) -> io::Result<RawFd> {
    let n = unsafe { libc::fcntl(fd, libc::F_DUPFD_CLOEXEC, minimum) };
    if n < 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(n)
    }
}
pub fn wait(pid: i32) -> i32 {
    let mut status = 0;
    loop {
        let result = unsafe { libc::waitpid(pid, &mut status, 0) };
        if result >= 0 {
            break;
        }
        if io::Error::last_os_error().kind() != io::ErrorKind::Interrupted {
            return 1;
        }
    }
    if libc::WIFEXITED(status) {
        libc::WEXITSTATUS(status)
    } else if libc::WIFSIGNALED(status) {
        128 + libc::WTERMSIG(status)
    } else {
        1
    }
}
pub fn child_signals() {
    for sig in [
        libc::SIGINT,
        libc::SIGQUIT,
        libc::SIGTSTP,
        libc::SIGTTIN,
        libc::SIGTTOU,
        libc::SIGPIPE,
    ] {
        unsafe {
            libc::signal(sig, libc::SIG_DFL);
        }
    }
}
pub fn interactive_signals() {
    for sig in [
        libc::SIGINT,
        libc::SIGQUIT,
        libc::SIGTSTP,
        libc::SIGTTIN,
        libc::SIGTTOU,
    ] {
        unsafe {
            libc::signal(sig, libc::SIG_IGN);
        }
    }
}
pub fn prepare_command(cmd: &mut Command) {
    unsafe {
        cmd.pre_exec(|| {
            child_signals();
            Ok(())
        });
    }
}
pub fn privilege_mismatch() -> bool {
    unsafe { libc::getuid() != libc::geteuid() || libc::getgid() != libc::getegid() }
}
pub fn pattern(pattern: &str, value: &str) -> bool {
    let (Ok(p), Ok(v)) = (CString::new(pattern), CString::new(value)) else {
        return false;
    };
    unsafe { libc::fnmatch(p.as_ptr(), v.as_ptr(), 0) == 0 }
}
pub type RegexMatches = Vec<Option<(usize, usize)>>;
pub fn regex(pattern: &str, value: &str) -> Result<Option<RegexMatches>, String> {
    let p = CString::new(pattern).map_err(|_| "NUL in regex")?;
    let v = CString::new(value).map_err(|_| "NUL in regex input")?;
    let mut compiled = std::mem::MaybeUninit::<libc::regex_t>::uninit();
    if unsafe { libc::regcomp(compiled.as_mut_ptr(), p.as_ptr(), libc::REG_EXTENDED) } != 0 {
        return Err("invalid regular expression".into());
    }
    let mut compiled = unsafe { compiled.assume_init() };
    let mut matches = vec![
        libc::regmatch_t {
            rm_so: -1,
            rm_eo: -1
        };
        32
    ];
    let status = unsafe {
        libc::regexec(
            &compiled,
            v.as_ptr(),
            matches.len(),
            matches.as_mut_ptr(),
            0,
        )
    };
    unsafe {
        libc::regfree(&mut compiled);
    }
    if status == libc::REG_NOMATCH {
        return Ok(None);
    }
    if status != 0 {
        return Err("regular expression evaluation failed".into());
    }
    while matches.last().is_some_and(|m| m.rm_so < 0) {
        matches.pop();
    }
    Ok(Some(
        matches
            .into_iter()
            .map(|m| {
                if m.rm_so < 0 {
                    None
                } else {
                    Some((m.rm_so as usize, m.rm_eo as usize))
                }
            })
            .collect(),
    ))
}
pub fn glob(pattern: &str) -> Vec<String> {
    let Ok(p) = CString::new(pattern) else {
        return vec![pattern.into()];
    };
    let mut result = std::mem::MaybeUninit::<libc::glob_t>::zeroed();
    let status = unsafe { libc::glob(p.as_ptr(), 0, None, result.as_mut_ptr()) };
    let mut result = unsafe { result.assume_init() };
    let mut paths = Vec::new();
    if status == 0 {
        for i in 0..result.gl_pathc {
            let path = unsafe { std::ffi::CStr::from_ptr(*result.gl_pathv.add(i)) };
            paths.push(path.to_string_lossy().into_owned());
        }
    }
    unsafe {
        libc::globfree(&mut result);
    }
    if paths.is_empty() {
        vec![pattern.into()]
    } else {
        paths
    }
}
pub fn readable(path: &str, mode: i32) -> bool {
    CString::new(path).is_ok_and(|p| unsafe { libc::access(p.as_ptr(), mode) == 0 })
}

#[cfg(target_os = "linux")]
pub fn anonymous_file() -> io::Result<std::fs::File> {
    use std::os::fd::FromRawFd;
    let fd = unsafe { libc::memfd_create(c"bosh-heredoc".as_ptr(), libc::MFD_CLOEXEC) };
    if fd < 0 {
        Err(io::Error::last_os_error())
    } else {
        Ok(unsafe { std::fs::File::from_raw_fd(fd) })
    }
}

#[cfg(not(target_os = "linux"))]
pub fn anonymous_file() -> io::Result<std::fs::File> {
    unlinked_file()
}

#[cfg(any(not(target_os = "linux"), test))]
fn unlinked_file() -> io::Result<std::fs::File> {
    use std::os::{fd::FromRawFd, unix::ffi::OsStrExt};
    let path = std::env::temp_dir().join("bosh-heredoc-XXXXXX");
    let mut template = CString::new(path.as_os_str().as_bytes())?.into_bytes_with_nul();
    let fd = unsafe { libc::mkstemp(template.as_mut_ptr().cast()) };
    if fd < 0 {
        return Err(io::Error::last_os_error());
    }
    let file = unsafe { std::fs::File::from_raw_fd(fd) };
    if unsafe { libc::unlink(template.as_ptr().cast()) } < 0
        || unsafe { libc::fcntl(fd, libc::F_SETFD, libc::FD_CLOEXEC) } < 0
    {
        return Err(io::Error::last_os_error());
    }
    Ok(file)
}

pub fn terminate_group(pid: i32) {
    if pid > 0 {
        unsafe {
            libc::kill(-pid, libc::SIGKILL);
        }
    }
}

pub fn process_group(pid: i32, group: i32) {
    unsafe {
        libc::setpgid(pid, group);
    }
}
pub fn foreground(group: i32) {
    use std::os::fd::AsRawFd;
    if let Ok(tty) = std::fs::OpenOptions::new()
        .read(true)
        .write(true)
        .open("/dev/tty")
    {
        unsafe {
            libc::tcsetpgrp(tty.as_raw_fd(), group);
        }
    }
}
pub fn current_group() -> i32 {
    unsafe { libc::getpgrp() }
}
pub fn resume_group(group: i32) {
    if group > 0 {
        unsafe {
            libc::kill(-group, libc::SIGCONT);
        }
    }
}
pub fn wait_state(pid: i32, nonblocking: bool) -> Option<(i32, bool)> {
    let mut status = 0;
    loop {
        let result = unsafe {
            libc::waitpid(
                pid,
                &mut status,
                libc::WUNTRACED | if nonblocking { libc::WNOHANG } else { 0 },
            )
        };
        if result == 0 {
            return None;
        }
        if result < 0 {
            if io::Error::last_os_error().kind() == io::ErrorKind::Interrupted {
                continue;
            }
            return Some((127, false));
        }
        break;
    }
    Some(if libc::WIFSTOPPED(status) {
        (128 + libc::WSTOPSIG(status), true)
    } else if libc::WIFEXITED(status) {
        (libc::WEXITSTATUS(status), false)
    } else {
        (128 + libc::WTERMSIG(status), false)
    })
}

pub fn install_file(file: std::fs::File, target: i32) -> io::Result<()> {
    use std::os::fd::{AsRawFd, IntoRawFd};
    if file.as_raw_fd() == target {
        if unsafe { libc::fcntl(target, libc::F_SETFD, 0) } < 0 {
            return Err(io::Error::last_os_error());
        }
        let _ = file.into_raw_fd();
        Ok(())
    } else {
        dup2(file.as_raw_fd(), target)
    }
}
pub fn read_byte(fd: i32) -> io::Result<Option<u8>> {
    let mut byte = 0u8;
    loop {
        let n = unsafe { libc::read(fd, (&mut byte as *mut u8).cast(), 1) };
        if n == 0 {
            return Ok(None);
        }
        if n == 1 {
            return Ok(Some(byte));
        }
        let e = io::Error::last_os_error();
        if e.kind() != io::ErrorKind::Interrupted {
            return Err(e);
        }
    }
}

static OUTPUT_ERROR: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);
pub fn print(fd: i32, args: std::fmt::Arguments<'_>, newline: bool) {
    let mut text = std::fmt::format(args);
    if newline {
        text.push('\n');
    }
    let mut bytes = text.as_bytes();
    while !bytes.is_empty() {
        let n = unsafe { libc::write(fd, bytes.as_ptr().cast(), bytes.len()) };
        if n > 0 {
            bytes = &bytes[n as usize..];
            continue;
        }
        if n < 0 && io::Error::last_os_error().kind() == io::ErrorKind::Interrupted {
            continue;
        }
        if fd == 1 {
            OUTPUT_ERROR.store(true, std::sync::atomic::Ordering::Relaxed);
        }
        break;
    }
}
pub fn take_output_error() -> bool {
    OUTPUT_ERROR.swap(false, std::sync::atomic::Ordering::Relaxed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::{
        io::{Read, Seek, Write},
        os::fd::AsRawFd,
    };

    #[test]
    fn pipe_descriptors_close_on_exec() {
        let (read, write) = pipe().unwrap();
        for fd in [read, write] {
            assert_ne!(
                unsafe { libc::fcntl(fd, libc::F_GETFD) } & libc::FD_CLOEXEC,
                0
            );
            close(fd);
        }
    }

    #[test]
    fn anonymous_file_is_private_unlinked_and_seekable() {
        use std::os::unix::fs::{MetadataExt, PermissionsExt};
        let mut file = unlinked_file().unwrap();
        assert_eq!(file.metadata().unwrap().nlink(), 0);
        assert_eq!(file.metadata().unwrap().permissions().mode() & 0o077, 0);
        assert_ne!(
            unsafe { libc::fcntl(file.as_raw_fd(), libc::F_GETFD) } & libc::FD_CLOEXEC,
            0
        );
        file.write_all(b"heredoc").unwrap();
        file.rewind().unwrap();
        let mut content = String::new();
        file.read_to_string(&mut content).unwrap();
        assert_eq!(content, "heredoc");
    }
}
