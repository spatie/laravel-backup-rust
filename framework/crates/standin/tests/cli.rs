use std::process::Command;

#[test]
fn command_line_lists_and_executes_provider_commands() {
    let binary = env!("CARGO_BIN_EXE_standin-artisan");
    let list = Command::new(binary).arg("list").output().unwrap();
    assert!(list.status.success());
    assert_eq!(String::from_utf8(list.stdout).unwrap(), "health:check\n");
    let health = Command::new(binary).arg("health:check").output().unwrap();
    assert!(health.status.success());
    assert_eq!(
        String::from_utf8(health.stdout).unwrap(),
        "Stand-in runtime ready.\n"
    );
}

#[test]
fn command_line_reports_unknown_commands_and_rejected_arguments() {
    let binary = env!("CARGO_BIN_EXE_standin-artisan");
    let missing = Command::new(binary).arg("absent").output().unwrap();
    assert!(!missing.status.success());
    assert!(
        String::from_utf8(missing.stderr)
            .unwrap()
            .contains("not found: absent")
    );
    let invalid = Command::new(binary)
        .args(["health:check", "--unexpected"])
        .output()
        .unwrap();
    assert!(!invalid.status.success());
    assert!(
        String::from_utf8(invalid.stderr)
            .unwrap()
            .contains("health:check accepts no arguments")
    );
}
