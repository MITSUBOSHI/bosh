use std::{fs, path::PathBuf, process::Command};
struct Fixture(PathBuf);
impl Fixture {
    fn new() -> Self {
        let p = std::env::temp_dir().join(format!(
            "bosh-direnv-{}-{}",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        fs::create_dir(&p).unwrap();
        Self(p)
    }
    fn command(&self, program: &str) -> Command {
        let mut c = Command::new(program);
        c.current_dir(&self.0)
            .env_clear()
            .env(
                "PATH",
                std::env::var("BOSH_TEST_PATH").unwrap_or_else(|_| "/usr/bin:/bin".into()),
            )
            .env("HOME", &self.0)
            .env("XDG_CONFIG_HOME", self.0.join("config"))
            .env("XDG_DATA_HOME", self.0.join("data"));
        c
    }
}
impl Drop for Fixture {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
#[test]
fn direnv_requires_explicit_sync_and_preserves_allow_boundary() {
    let f = Fixture::new();
    fs::write(f.0.join(".envrc"), "export BOSH_TEST_VALUE=loaded\n").unwrap();
    let bin = env!("CARGO_BIN_EXE_bosh");
    let denied = f
        .command(bin)
        .args(["-c", "bosh-env sync-direnv; echo ${BOSH_TEST_VALUE-unset}"])
        .output()
        .unwrap();
    assert!(!String::from_utf8_lossy(&denied.stdout).contains("loaded"));
    assert!(
        f.command("direnv")
            .args(["allow", "."])
            .output()
            .unwrap()
            .status
            .success()
    );
    let out=f.command(bin).args(["-c","echo ${BOSH_TEST_VALUE-unset}; bosh-env sync-direnv && echo $BOSH_TEST_VALUE; cd /; bosh-env sync-direnv && echo ${BOSH_TEST_VALUE-unset}"]).output().unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(
        String::from_utf8_lossy(&out.stdout),
        "unset\nloaded\nunset\n"
    );
}
#[test]
fn traced_dotenv_can_be_located_and_read_without_reexecution() {
    let f = Fixture::new();
    let helper = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("integration/direnv.bash");
    fs::write(
        f.0.join(".envrc"),
        format!(
            "source '{}'\nbosh_dotenv .env\nprintf x >> evaluations\n",
            helper.display()
        ),
    )
    .unwrap();
    fs::write(f.0.join(".env"), "BOSH_TEST_SECRET=private-test-value\n").unwrap();
    assert!(
        f.command("direnv")
            .args(["allow", "."])
            .output()
            .unwrap()
            .status
            .success()
    );
    let out = f
        .command(env!("CARGO_BIN_EXE_bosh"))
        .args([
            "-c",
            "bosh-env sync-direnv && bosh-env files && bosh-env explain BOSH_TEST_SECRET",
        ])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains(".env"));
    assert!(text.contains("redacted"));
    assert!(!text.contains("private-test-value"));
    assert_eq!(fs::read_to_string(f.0.join("evaluations")).unwrap(), "x");
}

#[test]
fn file_view_and_editor_do_not_reload_configuration() {
    let f = Fixture::new();
    let helper = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("integration/direnv.bash");
    fs::write(
        f.0.join(".envrc"),
        format!(
            "source '{}'\nbosh_dotenv .env\nprintf x >> evaluations\n",
            helper.display()
        ),
    )
    .unwrap();
    fs::write(f.0.join(".env"), "BOSH_VISIBLE_TEST=example\n").unwrap();
    assert!(
        f.command("direnv")
            .args(["allow", "."])
            .output()
            .unwrap()
            .status
            .success()
    );
    let out = f
        .command(env!("CARGO_BIN_EXE_bosh"))
        .env("EDITOR", "/usr/bin/true")
        .args([
            "-c",
            "bosh-env sync-direnv && bosh-env show-file 2 && bosh-env edit-file 2",
        ])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert!(String::from_utf8_lossy(&out.stdout).contains("BOSH_VISIBLE_TEST=example"));
    assert_eq!(fs::read_to_string(f.0.join("evaluations")).unwrap(), "x");
}

#[test]
fn invalid_diff_does_not_partially_change_environment() {
    use std::os::unix::fs::PermissionsExt;
    let f = Fixture::new();
    let fake = f.0.join("direnv");
    fs::write(
        &fake,
        "#!/bin/sh\nprintf '%s' '{\"A\":\"changed\",\"Z\":42}'\n",
    )
    .unwrap();
    fs::set_permissions(&fake, fs::Permissions::from_mode(0o700)).unwrap();
    let out = f
        .command(env!("CARGO_BIN_EXE_bosh"))
        .env("PATH", format!("{}:/usr/bin:/bin", f.0.display()))
        .args([
            "-c",
            "A=original; bosh-env sync-direnv || printf '%s\\n' \"$A\"",
        ])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(String::from_utf8_lossy(&out.stdout), "original\n");
    assert!(!String::from_utf8_lossy(&out.stderr).contains("changed"));
}
