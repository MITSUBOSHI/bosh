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
    assert!(
        out.stderr.is_empty(),
        "unexpected stderr: {}",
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

#[test]
fn here_document_and_quoted_delimiter() {
    stdout(
        "name=world\ncat <<END\nhello $name\nEND\ncat <<'END'\n$name\nEND\n",
        "hello world\n$name\n",
    );
}
#[test]
fn case_patterns_and_arithmetic() {
    stdout(
        "x=notes.txt; case $x in *.rs) echo rust;; *.txt|*.md) echo text;; *) echo other;; esac; echo $((2+3*4))",
        "text\n14\n",
    );
}
#[test]
fn errexit_and_pipefail_are_explicit() {
    let out = run("set -e; false; echo should-not-run");
    assert_eq!(out.status.code(), Some(1));
    assert!(out.stdout.is_empty());
    stdout(
        "set -e; false || echo recovered; if false; then echo no; fi; echo done",
        "recovered\ndone\n",
    );
    assert_eq!(run("set -o pipefail; false | true").status.code(), Some(1));
}
#[test]
fn glob_escaping_keeps_literal_metacharacters() {
    stdout("printf '%s\\n' '*literal*'", "*literal*\n");
}
#[test]
fn zsh_arrays_and_conditions_differential() {
    let cases = [
        "a=(one '' 'three four'); printf '<%s>\\n' \"${a[@]}\"",
        "a=(one two three); a[2]=changed; printf '%s\\n' \"${a[-1]}\" \"${a[2]}\" \"${a[0]}\"",
        "a=(one two three); printf '%s\\n' \"${a[1,2]}\"",
        "typeset -A colors; colors=(sky blue grass green); printf '%s\\n' \"${colors[sky]}\"",
        "[[ 'abc def' == a* && ! -z 'x y' ]] && echo yes",
        "[[ 'ab12' =~ '([a-z]+)([0-9]+)' ]] && printf '%s\\n' \"$MATCH\" \"${match[1]}\"",
    ];
    for code in cases {
        let reference = Command::new("zsh")
            .args(["-f", "-c", code])
            .env_clear()
            .env("PATH", "/usr/bin:/bin")
            .output()
            .expect("zsh is required for compatibility tests");
        let actual = run(code);
        assert_eq!(
            actual.status.code(),
            reference.status.code(),
            "{code}\n{}",
            String::from_utf8_lossy(&actual.stderr)
        );
        assert_eq!(actual.stdout, reference.stdout, "{code}");
        assert_eq!(actual.stderr, reference.stderr, "{code}");
    }
}
#[test]
fn bracket_array_index_cannot_run_inherited_code() {
    let out = run("a=(one two); index='$(echo injected >&2)'; printf '%s' \"${a[index]}\"");
    assert!(!String::from_utf8_lossy(&out.stderr).contains("injected"));
}
#[test]
fn zero_index_assignment_is_rejected() {
    assert!(!run("a=(one); a[0]=two").status.success());
}
#[test]
fn positional_arguments_and_empty_at() {
    stdout(
        "set -- 'a b' c; printf '<%s>\\n' \"$@\"; shift; echo \"$#:$1\"",
        "<a b>\n<c>\n1:c\n",
    );
    stdout(
        "set --; printf '%s\\n' before \"$@\" after",
        "before\nafter\n",
    );
}

#[test]
fn condition_rhs_substitution_runs_once() {
    let out = run("[[ x == $(echo evaluated >&2; echo x) ]]");
    assert!(out.status.success());
    assert_eq!(String::from_utf8_lossy(&out.stderr), "evaluated\n");
}
#[test]
fn descriptor_redirection_survives_file_drop() {
    stdout("3</dev/null sh -c 'test -e /dev/fd/3'; echo $?", "0\n");
    stdout(
        "3</dev/null 10</dev/null sh -c 'test -e /dev/fd/3 && test -e /dev/fd/10'; echo $?",
        "0\n",
    );
}
#[test]
fn read_does_not_consume_the_following_program_input() {
    stdout(
        "printf 'first\\nsecond\\n' | { read x; cat; echo \"$x\"; }",
        "second\nfirst\n",
    );
}
#[test]
fn exec_replaces_shell() {
    stdout("exec true; echo should-not-run", "");
}
#[test]
fn non_utf8_values_are_not_logged() {
    use std::os::unix::ffi::OsStringExt;
    let out = Command::new(env!("CARGO_BIN_EXE_bosh"))
        .env(
            "TOKEN",
            std::ffi::OsString::from_vec(b"secret-\xff".to_vec()),
        )
        .args(["-c", ":"])
        .output()
        .unwrap();
    assert_eq!(out.status.code(), Some(2));
    assert!(!String::from_utf8_lossy(&out.stderr).contains("secret"));
}

#[test]
fn bare_exec_does_not_retain_a_later_redirection() {
    stdout("exec; : >/dev/null; echo visible", "visible\n");
}
#[test]
fn builtin_write_failure_is_not_a_panic_or_a_leak() {
    let out = run("pwd >&-; printf 'status=%s\\n' \"$?\"; echo reached");
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(String::from_utf8_lossy(&out.stdout), "status=1\nreached\n");
    assert!(out.stderr.is_empty());
}

#[cfg(target_os = "linux")]
#[test]
fn builtin_disk_full_failure_restores_stdout() {
    let out = run("pwd >/dev/full; printf 'status=%s\\n' \"$?\"; echo reached");
    assert_eq!(out.status.code(), Some(0));
    assert_eq!(String::from_utf8_lossy(&out.stdout), "status=1\nreached\n");
    assert!(out.stderr.is_empty());
}

#[test]
fn syntax_nesting_limits_fail_without_abort() {
    let code = format!("{}true{}", "f() ".repeat(500), "");
    assert_eq!(run(&code).status.code(), Some(2));
    let code = std::iter::repeat_n("true", 2000)
        .collect::<Vec<_>>()
        .join(" && ");
    assert_eq!(run(&code).status.code(), Some(2));
}
#[test]
fn zsh_unbraced_index_and_regex_capture() {
    stdout(
        "a=(one two); printf '%s\\n' $a[2]; [[ ab12 =~ ([a-z]+)([0-9]+) ]] && printf '%s\\n' $match[1]",
        "two\nab\n",
    );
}

#[test]
fn attributes_preserve_unset_distinct_from_empty() {
    stdout(
        "export X; readonly Y; printf '%s:%s:%s:%s\\n' \"${X-missing}\" \"${Y-missing}\" \"${X+set}\" \"${Y+set}\"; X=; printf '%s:%s\\n' \"${X-missing}\" \"${X:-empty}\"; sh -c 'printf \"%s:%s\\n\" \"${X+set}\" \"${Y+set}\"'",
        "missing:missing::\n:empty\nset:\n",
    );
}

#[test]
fn unset_attributes_print_without_assignment() {
    stdout(
        "export BOSH_UNSET; readonly BOSH_RO; readonly BOSH_RO; export -p | grep BOSH_UNSET; readonly -p | grep BOSH_RO; set | grep BOSH_UNSET || :",
        "export BOSH_UNSET\nreadonly BOSH_RO\n",
    );
}

#[test]
fn exported_unset_is_absent_from_child_environment() {
    stdout(
        "export X; sh -c 'printf \"%s\\n\" \"${X-missing}\"'",
        "missing\n",
    );
    let out = run("readonly X; X=value; echo unreachable");
    assert!(!out.status.success());
    assert!(out.stdout.is_empty());
    let out = run("export X; set -u; printf '%s' \"$X\"");
    assert!(!out.status.success());
}

#[test]
fn prefix_assignments_are_sequential_but_arguments_use_original_environment() {
    stdout(
        "A=old; A=one B=$A; printf '%s:%s\\n' \"$A\" \"$B\"; A=new B=$A sh -c 'printf \"%s:%s:%s\\n\" \"$A\" \"$B\" \"$1\"' sh \"$A\"; printf '%s:%s\\n' \"$A\" \"$B\"",
        "one:one\nnew:new:one\none:one\n",
    );
}

#[test]
fn temporary_append_and_indexed_assignments_restore_original_variables() {
    stdout(
        "X=old; X+=new sh -c 'printf \"%s\\n\" \"$X\"'; printf '%s\\n' \"$X\"; a=(one two); a[1]=changed true; printf '%s:%s\\n' \"${a[1]}\" \"${a[2]}\"",
        "oldnew\nold\none:two\n",
    );
}

#[test]
fn temporary_assignments_restore_unset_attributes_and_duplicate_names() {
    stdout(
        "export X; X=one X=two true; printf '%s\\n' \"${X-missing}\"; X=after; sh -c 'printf \"%s\\n\" \"$X\"'",
        "missing\nafter\n",
    );
}
