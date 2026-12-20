//! The scratch folder and the scratch git repository the tools' unit tests build.
//!
//! One copy for every in-source test module, so the folder naming lives in one place: each folder is
//! `<prefix>-<pid>-<n>` under the system temp dir, so two test processes on one machine (two worktrees
//! testing side by side) never pick the same name and wipe each other's folder. Each is removed on drop.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicU32, Ordering};

/// A fresh, empty folder under the temp dir, removed when it drops.
pub(crate) struct ScratchDir(PathBuf);

impl ScratchDir {
    /// `<prefix>-<pid>-<n>`; a trailing `-` on `prefix` is not doubled.
    pub(crate) fn new(prefix: &str) -> ScratchDir {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let n = NEXT.fetch_add(1, Ordering::Relaxed);
        let prefix = prefix.trim_end_matches('-');
        let path = std::env::temp_dir().join(format!("{prefix}-{}-{n}", std::process::id()));
        let _ = fs::remove_dir_all(&path);
        fs::create_dir_all(&path).expect("a temp dir");
        ScratchDir(path)
    }

    pub(crate) fn path(&self) -> &Path {
        &self.0
    }

    /// Writes `text` at `rel` under the folder, making the folders on the way.
    pub(crate) fn write(&self, rel: &str, text: &str) {
        let path = self.0.join(rel);
        fs::create_dir_all(path.parent().expect("a parent")).expect("a folder");
        fs::write(path, text).expect("a fixture file");
    }
}

impl Drop for ScratchDir {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// A scratch folder holding a git repository, run with a fixed identity and no signing.
pub(crate) struct ScratchRepo(ScratchDir);

impl ScratchRepo {
    /// A repository on `main`.
    pub(crate) fn new(prefix: &str) -> ScratchRepo {
        ScratchRepo::on_branch(prefix, "main")
    }

    /// A repository whose first branch is `branch`.
    pub(crate) fn on_branch(prefix: &str, branch: &str) -> ScratchRepo {
        let repo = ScratchRepo(ScratchDir::new(prefix));
        repo.git(&["init", "-q", "-b", branch]);
        repo
    }

    pub(crate) fn path(&self) -> &Path {
        self.0.path()
    }

    /// Runs git in the repository and returns its stdout, untrimmed; a failure panics with its stderr.
    pub(crate) fn git(&self, args: &[&str]) -> String {
        let output = Command::new("git")
            .args([
                "-c",
                "user.name=t",
                "-c",
                "user.email=t@t",
                "-c",
                "commit.gpgsign=false",
            ])
            .args(args)
            .current_dir(self.path())
            .output()
            .expect("git runs");
        assert!(
            output.status.success(),
            "git {args:?} failed: {}",
            String::from_utf8_lossy(&output.stderr)
        );
        String::from_utf8(output.stdout).expect("git prints text")
    }

    pub(crate) fn write(&self, rel: &str, text: &str) {
        self.0.write(rel, text);
    }

    /// Stages everything, commits it and returns the new commit's sha.
    pub(crate) fn commit(&self, message: &str) -> String {
        self.git(&["add", "-A"]);
        self.git(&["commit", "-q", "-m", message]);
        self.git(&["rev-parse", "HEAD"]).trim().to_string()
    }
}
