use std::fs;
use std::process::{self, Command, Output};

fn altersift() -> Command {
    Command::new(env!("CARGO_BIN_EXE_altersift"))
}

fn info(args: &[&str]) -> String {
    let output = altersift().args(args).output().unwrap();
    assert_eq!(output.status.code(), Some(0));
    assert!(output.stderr.is_empty());
    String::from_utf8(output.stdout).unwrap()
}

fn incomplete(output: Output) -> String {
    assert_eq!(output.status.code(), Some(2), "{output:?}");
    assert!(output.stdout.is_empty());
    String::from_utf8(output.stderr).unwrap()
}

#[test]
fn reports_the_workspace_version() {
    let version = format!("altersift {}\n", env!("CARGO_PKG_VERSION"));
    for flag in ["-V", "--version"] {
        assert_eq!(info(&[flag]), version);
    }
}

#[test]
fn help_lists_commands_and_their_arguments() {
    let help = info(&["--help"]);
    assert!(help.contains("Usage: altersift"));
    assert!(help.contains("--version"));
    assert_eq!(info(&["-h"]), help);

    for name in ["init", "lint", "diff", "check"] {
        assert!(
            help.lines()
                .any(|line| line.split_whitespace().next() == Some(name))
        );
        let command = info(&[name, "--help"]);
        assert!(command.contains(&format!("Usage: altersift {name}")));
        assert_eq!(info(&["help", name]), command);
        if name == "lint" {
            assert!(command.contains("<FILE>"));
        }
        for flag in ["--base", "--head", "--out-dir"] {
            assert_eq!(command.contains(flag), matches!(name, "diff" | "check"));
        }
        assert_eq!(command.contains("--app-first"), name == "check");
    }
}

#[test]
fn pending_commands_report_incomplete_without_writing_files() {
    let dir = std::env::temp_dir().join(format!("altersift-cli-{}", process::id()));
    fs::create_dir(&dir).unwrap();
    let cases: &[&[&str]] = &[
        &["init"],
        &["lint", "one.sql"],
        &["lint", "one.sql", "two.sql"],
        &[
            "diff",
            "--base",
            "v1",
            "--head",
            "HEAD",
            "--out-dir",
            "reports",
        ],
        &["check", "--base", "v1", "--head", "HEAD"],
        &[
            "check",
            "--base",
            "v1",
            "--head",
            "HEAD",
            "--app-first",
            "--out-dir",
            "reports",
        ],
    ];
    for args in cases {
        let output = altersift().current_dir(&dir).args(*args).output().unwrap();
        let error = incomplete(output);
        assert!(
            error.contains(&format!("'altersift {}' is not implemented", args[0])),
            "{error}"
        );
    }
    fs::remove_dir(dir).expect("pending commands must leave the directory empty");
}

#[test]
fn invalid_invocations_show_usage_errors_instead_of_running_a_command() {
    let cases: &[(&[&str], &str)] = &[
        (&[], "Usage: altersift"),
        (&["unknown"], "unrecognized subcommand"),
        (&["--version", "check"], "--version"),
        (&["init", "--unknown"], "--unknown"),
        (&["lint"], "<FILE>"),
        (&["diff", "--head", "HEAD"], "--base"),
        (
            &["diff", "--base", "v1", "--head", "HEAD", "--app-first"],
            "--app-first",
        ),
        (&["check"], "--base"),
        (&["check", "--base", "v1"], "--head"),
        (&["check", "--base=", "--head", "HEAD"], "--base"),
    ];
    for &(args, expected) in cases {
        let error = incomplete(altersift().args(args).output().unwrap());
        assert!(error.contains(expected), "{args:?}: {error}");
        assert!(!error.contains("not implemented"));
    }
}
