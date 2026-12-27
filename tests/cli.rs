#![cfg(feature = "cli")]

use std::fs;
use std::path::PathBuf;
use std::process::{Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};

static NEXT_DIR: AtomicUsize = AtomicUsize::new(0);

struct TempDir(PathBuf);

impl TempDir {
    fn new() -> Self {
        let path = std::env::temp_dir().join(format!(
            "codeowner-test-{}-{}",
            std::process::id(),
            NEXT_DIR.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&path).unwrap();
        Self(path)
    }

    fn write(&self, path: &str, text: impl AsRef<[u8]>) {
        let path = self.0.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    }

    fn run(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_codeowner"))
            .current_dir(&self.0)
            .args(args)
            .output()
            .unwrap()
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

#[test]
fn checks_shadowed_rules_and_strict_exit_code() {
    let dir = TempDir::new();
    dir.write("CODEOWNERS", "/src/ @dev\n* @all\n");
    let result = dir.run(&["check"]);
    assert!(result.status.success());
    let stderr = String::from_utf8(result.stderr).unwrap();
    assert!(stderr.contains("line 1: shadowed"));
    assert!(stderr.contains("covered by line 2"));
    let result = dir.run(&["check", "--deny-shadowed"]);
    assert_eq!(result.status.code(), Some(1));
}

#[test]
fn distinguishes_all_three_ownership_states() {
    let dir = TempDir::new();
    dir.write("rules.txt", "/src/ @org/dev\n/vendor/\n");
    let args = [
        "owners",
        "--file",
        "rules.txt",
        "src/main.rs",
        "vendor/lib.c",
        "README.md",
    ];
    let result = dir.run(&args);
    assert!(result.status.success());
    let stdout = String::from_utf8(result.stdout).unwrap();
    assert!(stdout.contains("src/main.rs\towned\t@org/dev\tline 1"));
    assert!(stdout.contains("vendor/lib.c\tunowned\tline 2"));
    assert!(stdout.contains("README.md\tunmatched"));

    let result = dir.run(&[
        "owners",
        "--require-owned",
        "--file",
        "rules.txt",
        "README.md",
    ]);
    assert_eq!(result.status.code(), Some(1));
}

#[test]
fn discovers_github_priority_and_rejects_invalid_rules() {
    let dir = TempDir::new();
    dir.write("docs/CODEOWNERS", "* @docs");
    dir.write("CODEOWNERS", "* @root");
    dir.write(".github/CODEOWNERS", "* @github");
    let result = dir.run(&["owners", "README.md"]);
    assert!(result.status.success());
    assert!(String::from_utf8(result.stdout)
        .unwrap()
        .contains("@github"));

    dir.write(".github/CODEOWNERS", "* @github\n!bad @owner\n");
    let result = dir.run(&["check"]);
    assert_eq!(result.status.code(), Some(1));
    assert!(String::from_utf8(result.stderr).unwrap().contains("line 2"));
}

#[test]
fn handles_missing_oversized_and_invalid_utf8_files() {
    let dir = TempDir::new();
    assert_eq!(dir.run(&["check"]).status.code(), Some(2));
    dir.write("CODEOWNERS", vec![b'#'; codeowner::MAX_FILE_SIZE + 1]);
    assert_eq!(dir.run(&["check"]).status.code(), Some(2));
    dir.write("CODEOWNERS", [0xff]);
    assert_eq!(dir.run(&["check"]).status.code(), Some(2));
    assert_eq!(dir.run(&["owners"]).status.code(), Some(2));
}

#[test]
fn accepts_dash_prefixed_paths_with_separator() {
    let dir = TempDir::new();
    dir.write("CODEOWNERS", "* @owner");
    let result = dir.run(&["owners", "--", "-file"]);
    assert!(result.status.success());
    assert!(String::from_utf8(result.stdout)
        .unwrap()
        .contains("-file\towned"));
}
