use std::process::Command;

#[test]
fn interactive_configuration_commands_validate_their_arguments() {
    let output = Command::new(env!("CARGO_BIN_EXE_bosh"))
        .env_clear().env("PATH", "/usr/bin:/bin")
        .args(["-c", "edit() { true; }; bosh-widget edit edit && bosh-bind '^]' widget:edit && bosh-bind '^P' history-search-backward && bosh-prompt theme git && bosh-prompt color never && bosh-history off"])
        .output().unwrap();
    assert!(
        output.status.success(),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
    for code in [
        "bosh-widget edit missing",
        "bosh-bind bad accept-line",
        "bosh-bind '^P' missing",
        "bosh-prompt theme missing",
        "bosh-prompt format '{unknown}'",
        "bosh-history enable relative",
        "bosh-history enable /tmp/example 10001",
    ] {
        let output = Command::new(env!("CARGO_BIN_EXE_bosh"))
            .args(["-c", code])
            .output()
            .unwrap();
        assert!(!output.status.success(), "{code}");
    }
}
