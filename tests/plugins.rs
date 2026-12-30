use std::{fs, process::Command};

struct Fixture(std::path::PathBuf);
impl Fixture {
    fn new() -> Self {
        static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let path = std::env::temp_dir().join(format!(
            "bosh-plugins-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        ));
        fs::create_dir(&path).unwrap();
        Self(path)
    }
    fn plugin(&self, name: &str, code: &str) {
        fs::write(self.0.join(name), format!("# bosh-plugin v1\n{code}\n")).unwrap();
    }
    fn run(&self, code: &str) -> std::process::Output {
        Command::new(env!("CARGO_BIN_EXE_bosh"))
            .current_dir(&self.0)
            .env_clear()
            .env("PATH", "/usr/bin:/bin")
            .args(["-c", code])
            .output()
            .unwrap()
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn load_defines_functions_records_source_and_is_idempotent() {
    let f = Fixture::new();
    f.plugin(
        "hello.bosh",
        "COUNT=${COUNT}x; greet() { printf '%s' hello; }; export PLUGIN_VALUE=secret",
    );
    std::os::unix::fs::symlink("hello.bosh", f.0.join("alias.bosh")).unwrap();
    let out = f.run("bosh-plugin load hello.bosh; bosh-plugin load alias.bosh; greet; printf ':%s\\n' \"$COUNT\"; bosh-env explain PLUGIN_VALUE; bosh-plugin list");
    assert!(out.status.success());
    let text = String::from_utf8(out.stdout).unwrap();
    assert!(text.starts_with("hello:x\n"), "{text}");
    assert!(text.contains("hello.bosh"));
    assert!(!text.contains("secret"));
    assert!(!text.contains("alias.bosh"));
}

#[test]
fn return_restores_arguments_and_failed_load_can_be_retried() {
    let f = Fixture::new();
    f.plugin("return.bosh", "set -- changed; return 0; echo unreachable");
    f.plugin("failure.bosh", "ATTEMPTS=${ATTEMPTS}x; return 7");
    let out = f.run("set -- original; bosh-plugin load return.bosh; printf '%s\\n' \"$1\"; bosh-plugin load failure.bosh || printf '%s\\n' \"$?\"; bosh-plugin load failure.bosh || :; printf '%s\\n' \"$ATTEMPTS\"");
    assert!(out.status.success());
    assert_eq!(out.stdout, b"original\n7\nxx\n");
}

#[test]
fn recursive_load_fails_without_recursing_forever() {
    let f = Fixture::new();
    f.plugin("cycle.bosh", "bosh-plugin load cycle.bosh");
    let out = f.run("bosh-plugin load cycle.bosh || echo rejected; bosh-plugin list");
    assert!(out.status.success());
    assert_eq!(out.stdout, b"rejected\n");
}

#[test]
fn invalid_plugins_do_not_execute_and_errors_are_recoverable() {
    let f = Fixture::new();
    fs::write(f.0.join("header.bosh"), "echo unintended\n").unwrap();
    f.plugin("syntax.bosh", "echo unintended; if");
    fs::write(f.0.join("large.bosh"), vec![b'x'; 1024 * 1024 + 1]).unwrap();
    fs::write(f.0.join("bytes.bosh"), [255]).unwrap();
    for name in [
        "missing",
        "header.bosh",
        "syntax.bosh",
        "large.bosh",
        "bytes.bosh",
        ".",
    ] {
        let out = f.run(&format!(
            "bosh-plugin load {name} || echo rejected; bosh-plugin list"
        ));
        assert!(out.status.success());
        assert_eq!(out.stdout, b"rejected\n", "{name}");
    }
}

#[test]
fn hooks_are_managed_but_not_dispatched_noninteractively() {
    let f = Fixture::new();
    f.plugin("hooks.bosh", "callback() { echo unexpected; }; bosh-hook add precmd callback; bosh-hook add precmd callback; bosh-hook add preexec callback");
    let out = f.run("bosh-plugin load hooks.bosh; bosh-hook list; bosh-hook remove precmd callback; bosh-hook remove precmd callback; bosh-hook list");
    assert!(out.status.success());
    assert_eq!(
        out.stdout,
        b"precmd callback\npreexec callback\npreexec callback\n"
    );
}

#[test]
fn invalid_hook_registration_is_recoverable() {
    let f = Fixture::new();
    let out = f.run("bosh-hook add precmd missing || echo missing; callback() { :; }; bosh-hook add unknown callback || echo event; bosh-hook add precmd 'callback; false' || echo name; bosh-hook list");
    assert!(out.status.success());
    assert_eq!(out.stdout, b"missing\nevent\nname\n");
}

#[test]
fn initialization_failure_keeps_side_effects_but_restores_callers_source() {
    let f = Fixture::new();
    f.plugin("failure.bosh", "PARTIAL=yes; set -- changed; return 8");
    let out = f.run("set -- original; bosh-plugin load failure.bosh || :; AFTER=yes; printf '%s:%s\\n' \"$PARTIAL\" \"$1\"; bosh-env explain AFTER; bosh-plugin list");
    assert!(out.status.success());
    let text = String::from_utf8(out.stdout).unwrap();
    assert!(text.starts_with("yes:original\n"));
    assert!(text.contains("command"));
    assert!(!text.contains("failure.bosh"));
}

#[test]
fn fifo_plugin_is_rejected_without_waiting_for_a_writer() {
    let f = Fixture::new();
    let path = std::ffi::CString::new(f.0.join("pipe").to_str().unwrap()).unwrap();
    assert_eq!(unsafe { libc::mkfifo(path.as_ptr(), 0o600) }, 0);
    let mut child = Command::new(env!("CARGO_BIN_EXE_bosh"))
        .current_dir(&f.0)
        .env_clear()
        .args(["-c", "bosh-plugin load pipe"])
        .stderr(std::process::Stdio::null())
        .spawn()
        .unwrap();
    let deadline = std::time::Instant::now() + std::time::Duration::from_secs(3);
    loop {
        if let Some(status) = child.try_wait().unwrap() {
            assert_eq!(status.code(), Some(1));
            break;
        }
        if std::time::Instant::now() >= deadline {
            child.kill().unwrap();
            child.wait().unwrap();
            panic!("plugin loader blocked on a FIFO");
        }
        std::thread::sleep(std::time::Duration::from_millis(10));
    }
}
