use std::fs;
use std::path::PathBuf;
use std::process::{self, Command};
use std::sync::atomic::{AtomicUsize, Ordering};

pub struct Repo(pub PathBuf);

impl Repo {
    pub fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let id = NEXT.fetch_add(1, Ordering::Relaxed);
        let root = std::env::temp_dir().join(format!("altersift-git-{}-{id}", process::id()));
        fs::create_dir(&root).unwrap();
        let repo = Self(root);
        repo.git(&["init", "-q", "--template=", "-b", "main"]);
        repo
    }

    pub fn billing() -> Self {
        let repo = Self::new();
        let example = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/billing");
        for file in [
            "altersift.yml",
            "db/migrations/0001_invoices.up.sql",
            "db/fixtures/base.sql",
            "db/queries/billing/get_customer.sql",
            "db/queries/reporting/get_total.sql",
        ] {
            let dest = repo.0.join(file);
            fs::create_dir_all(dest.parent().unwrap()).unwrap();
            fs::copy(example.join(file), dest).unwrap();
        }
        repo
    }

    pub fn commit(&self, message: &str) {
        self.git(&["add", "-A"]);
        self.git(&["commit", "-qm", message]);
    }

    pub fn git(&self, args: &[&str]) -> String {
        let output = Command::new("git")
            .current_dir(&self.0)
            .env_clear()
            .env("PATH", std::env::var_os("PATH").unwrap())
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .args([
                "-c",
                "user.name=Test",
                "-c",
                "user.email=test@example.invalid",
            ])
            .args(args)
            .output()
            .unwrap();
        assert!(output.status.success(), "{args:?}: {output:?}");
        String::from_utf8(output.stdout)
            .unwrap()
            .trim_end()
            .to_owned()
    }
}

impl Drop for Repo {
    fn drop(&mut self) {
        fs::remove_dir_all(&self.0).unwrap();
    }
}
