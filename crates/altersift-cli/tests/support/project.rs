use std::fs;
use std::path::PathBuf;
use std::process::{self, Command, Output};
use std::sync::atomic::{AtomicUsize, Ordering};

/// A temporary working directory for CLI tests that need no external tools.
pub struct Project(pub PathBuf);

impl Project {
    pub fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!("altersift-cli-{}-{id}", process::id()));
        fs::create_dir(&root).unwrap();
        Self(root)
    }

    pub fn run(&self, command: &str, args: &[&str], code: i32) -> Output {
        let output = Command::new(env!("CARGO_BIN_EXE_altersift"))
            .current_dir(&self.0)
            .env_clear()
            .env("PATH", "")
            .arg(command)
            .args(args)
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(code), "{output:?}");
        output
    }
}

impl Drop for Project {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}
