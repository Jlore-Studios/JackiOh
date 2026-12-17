//! Shared plumbing for the integration tests that drive the built `jackioh`
//! binary: the binary path, a scratch-dir helper, the one-shot runner and its
//! output readers. Each binary-driving test file includes this with
//! `#[path = "support.rs"] mod support;` instead of carrying its own copies,
//! so the next change to that plumbing lands in one place. Files whose driver
//! genuinely differs (a piped-stdin child, a `TempRepo`) keep their own and
//! take only `BIN` from here.

use std::path::PathBuf;
use std::process::{Command, Output};

pub const BIN: &str = env!("CARGO_BIN_EXE_jackioh");

pub fn scratch(prefix: &str, test: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("jackioh-{prefix}-{test}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).expect("a scratch dir");
    dir
}

pub fn jackioh(args: &[&str]) -> Output {
    Command::new(BIN).args(args).output().expect("jackioh runs")
}

pub fn stdout(output: &Output) -> String {
    String::from_utf8_lossy(&output.stdout).into_owned()
}

pub fn stderr(output: &Output) -> String {
    String::from_utf8_lossy(&output.stderr).into_owned()
}
