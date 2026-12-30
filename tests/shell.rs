use std::process::{Command, Output};
fn run(code: &str) -> Output {
    Command::new(env!("CARGO_BIN_EXE_bosh"))
        .env_clear()
        .env("PATH", "/usr/bin:/bin")
        .env("HOME", "/tmp")
        .args(["-c", code])
        .output()
        .unwrap()
}
fn stdout(code: &str, expected: &str) {
    let out = run(code);
    assert_eq!(
        out.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&out.stderr)
    );
    assert_eq!(String::from_utf8_lossy(&out.stdout), expected);
}
#[test]
fn quoting_and_literal_metacharacters() {
    stdout(
        "printf '%s\\n' 'a b' \"\" '$(not-executed)'",
        "a b\n\n$(not-executed)\n",
    );
}
#[test]
fn variables_split_only_unquoted_expansions() {
    stdout("x='a b'; printf '<%s>\\n' $x \"$x\"", "<a>\n<b>\n<a b>\n");
}
#[test]
fn status_and_conditional_execution() {
    stdout(
        "false && echo no; true || echo no; false || printf '%s\\n' yes",
        "yes\n",
    );
}
#[test]
fn external_environment_is_scoped() {
    stdout(
        "export X=old; X=new sh -c 'printf %s \"$X\"'; printf ':%s\\n' \"$X\"",
        "new:old\n",
    );
}
#[test]
fn arrays_are_one_based_with_negative_indices() {
    stdout(
        "a=('one two' three); printf '%s\\n' \"${a[1]}\" \"${a[-1]}\" \"${a[0]}\"",
        "one two\nthree\n\n",
    );
}
#[test]
fn array_all_preserves_element_boundaries() {
    stdout(
        "a=('one two' '' three); printf '<%s>\\n' \"${a[@]}\"",
        "<one two>\n<>\n<three>\n",
    );
}
#[test]
fn conditional_patterns_respect_quoting() {
    stdout(
        "file='hello world.txt'; [[ $file == *.txt ]] && echo yes; [[ $file == '*.txt' ]] || echo literal",
        "yes\nliteral\n",
    );
}
#[test]
fn conditional_short_circuit() {
    stdout(
        "[[ yes == yes || $(echo wrong >&2) == no ]] && echo yes",
        "yes\n",
    );
    assert!(
        run("[[ yes == yes || $(echo wrong >&2) == no ]]")
            .stderr
            .is_empty()
    );
}
#[test]
fn substitution_and_pipeline() {
    stdout(
        "x=$(printf 'hello\\n\\n'); printf '%s\\n' \"$x\" | tr a-z A-Z",
        "HELLO\n",
    );
}
#[test]
fn control_flow_and_functions() {
    stdout(
        "say() { printf '<%s>\\n' \"$1\"; }; for x in a 'b c'; do if [ -n \"$x\" ]; then say \"$x\"; fi; done",
        "<a>\n<b c>\n",
    );
}
#[test]
fn syntax_error_does_not_execute_prefix() {
    let out = run("echo should-not-run; echo 'unterminated");
    assert!(!out.status.success());
    assert!(out.stdout.is_empty());
}
#[test]
fn no_implicit_environment_code_execution() {
    stdout(
        "x='$(echo injected)'; printf '%s\\n' \"$x\"",
        "$(echo injected)\n",
    );
}
#[test]
fn explanation_redacts_secrets() {
    let out = run("export TOKEN=top-secret-value; bosh-env explain TOKEN");
    assert!(out.status.success());
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("redacted"));
    assert!(!text.contains("top-secret-value"));
}
#[test]
fn readonly_cannot_be_overwritten() {
    let out = run("readonly X=original; X=changed; printf %s \"$X\"");
    assert!(!out.status.success());
}
#[test]
fn unknown_command_returns_127() {
    assert_eq!(
        run("bosh-command-that-does-not-exist").status.code(),
        Some(127)
    );
}
