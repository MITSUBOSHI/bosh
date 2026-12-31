use std::{
    fs,
    io::Write,
    process::{Command, Stdio},
};

#[test]
fn explicit_startup_initializes_the_interactive_shell() {
    let root = std::env::temp_dir().join(format!("bosh-startup-{}", std::process::id()));
    fs::create_dir_all(&root).unwrap();
    let plugin = root.join("startup plugin.bosh");
    fs::write(&plugin, "# bosh-plugin v1\nexport STARTUP_VALUE=ready\nhello() { printf '%s:%s\\n' \"$STARTUP_VALUE\" \"$1\"; }\n").unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_bosh"))
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .env("HOME", &root)
        .args(["--init-plugin", plugin.to_str().unwrap(), "-i"])
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(b"hello 'two words'\nexit\n")
        .unwrap();
    let out = child.wait_with_output().unwrap();
    fs::remove_dir_all(&root).unwrap();
    assert!(out.status.success(), "{:?}", out);
    assert_eq!(String::from_utf8_lossy(&out.stdout), "ready:two words\n");
}

#[test]
fn invalid_startup_invocations_fail() {
    for args in [
        vec!["--init-plugin"],
        vec!["--init-plugin", "/missing", "-c", "true"],
        vec!["--init-plugin", "/missing", "-i"],
    ] {
        let out = Command::new(env!("CARGO_BIN_EXE_bosh"))
            .args(args)
            .output()
            .unwrap();
        assert!(!out.status.success());
    }
}

#[test]
fn startup_failure_and_exit_do_not_enter_the_prompt() {
    let root = std::env::temp_dir().join(format!("bosh-startup-failure-{}", std::process::id()));
    fs::create_dir_all(&root).unwrap();
    let plugin = root.join("init.bosh");
    for (source, status) in [
        ("# bosh-plugin v1\nreturn 7\n", 7),
        ("# bosh-plugin v1\nexit 9\n", 9),
        ("echo missing-header\n", 2),
    ] {
        fs::write(&plugin, source).unwrap();
        let mut child = Command::new(env!("CARGO_BIN_EXE_bosh"))
            .args(["--init-plugin", plugin.to_str().unwrap(), "-i"])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let _ = child
            .stdin
            .take()
            .unwrap()
            .write_all(b"echo should-not-run\n");
        let out = child.wait_with_output().unwrap();
        assert_eq!(out.status.code(), Some(status));
        assert!(out.stdout.is_empty());
    }
    fs::remove_dir_all(root).unwrap();
}
