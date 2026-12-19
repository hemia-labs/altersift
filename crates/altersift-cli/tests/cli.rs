use std::process::Command;

#[test]
fn reports_the_workspace_version() {
    let output = Command::new(env!("CARGO_BIN_EXE_altersift"))
        .arg("--version")
        .output()
        .unwrap();

    assert_eq!(output.status.code(), Some(0));
    assert_eq!(
        output.stdout,
        format!("altersift {}\n", env!("CARGO_PKG_VERSION")).as_bytes()
    );
    assert!(output.stderr.is_empty());
}

#[test]
fn missing_or_unsupported_commands_never_pass() {
    for args in [&[][..], &["check"], &["--version", "check"]] {
        let output = Command::new(env!("CARGO_BIN_EXE_altersift"))
            .args(args)
            .output()
            .unwrap();

        assert_eq!(output.status.code(), Some(2), "{args:?}");
        assert!(output.stdout.is_empty());
        assert!(!output.stderr.is_empty());
    }
}
