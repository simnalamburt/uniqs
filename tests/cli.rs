//! End-to-end tests for the uniqs command.

use std::fs::{self, File};
use std::process::Command;

#[test]
fn preserve_input_when_output_is_the_same_file() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("input");
    let alias = dir.path().join("alias");
    fs::write(&input, "a\nb\na\n").unwrap();
    fs::hard_link(&input, &alias).unwrap();
    for output in [&input, &alias] {
        let result = Command::new(env!("CARGO_BIN_EXE_uniqs"))
            .args([&input, output])
            .output()
            .unwrap();
        assert!(!result.status.success());
        assert_eq!(fs::read(&input).unwrap(), b"a\nb\na\n");
    }
    let result = Command::new(env!("CARGO_BIN_EXE_uniqs"))
        .stdin(File::open(&input).unwrap())
        .arg("-")
        .arg(&alias)
        .output()
        .unwrap();
    assert!(!result.status.success());
    assert_eq!(fs::read(&input).unwrap(), b"a\nb\na\n");
}

#[test]
fn truncate_distinct_output() {
    let dir = tempfile::tempdir().unwrap();
    let input = dir.path().join("input");
    let output = dir.path().join("output");
    fs::write(&input, "a\nb\na\n").unwrap();
    fs::write(&output, "old contents").unwrap();
    assert!(
        Command::new(env!("CARGO_BIN_EXE_uniqs"))
            .args([&input, &output])
            .status()
            .unwrap()
            .success()
    );
    assert_eq!(fs::read(output).unwrap(), b"a\nb\n");
}

#[test]
fn exit_quietly_when_the_reader_closes_the_pipe() {
    use std::io::Write;
    use std::process::Stdio;

    for args in [vec![], vec!["-c"]] {
        let mut child = Command::new(env!("CARGO_BIN_EXE_uniqs"))
            .args(args)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        drop(child.stdout.take());
        child.stdin.take().unwrap().write_all(b"a\n").unwrap();
        let result = child.wait_with_output().unwrap();
        assert!(result.status.success());
        assert!(result.stderr.is_empty());
    }
}
