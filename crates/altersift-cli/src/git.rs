//! Read committed objects without consulting the index or checking out a revision.

use std::collections::BTreeMap;
use std::io;
use std::path::Path;
use std::process::{Command, Stdio};

use altersift_core::Revision;

pub struct Snapshot<'a> {
    root: &'a Path,
    pub commit: String,
    files: BTreeMap<Vec<u8>, Entry>,
}

enum Entry {
    File(String),
    Symlink,
    Submodule,
}

impl<'a> Snapshot<'a> {
    pub fn load(root: &'a Path, side: Revision, revision: &str) -> io::Result<Self> {
        let flag = match side {
            Revision::Base => "--base",
            Revision::Head => "--head",
        };
        let failure = format!(
            "cannot resolve {flag} to a commit. Check the repository and revision. \
             If the clone is shallow, fetch the required history."
        );
        // A leading colon can address an entry in the uncommitted index.
        if revision.starts_with(':') && !revision.starts_with(":/") {
            return Err(io::Error::other(failure));
        }
        let rev = format!("{revision}^{{commit}}");
        let commit = git(
            root,
            &["rev-parse", "--verify", "--end-of-options", &rev],
            &failure,
        )?;
        let commit = object_id(commit.strip_suffix(b"\n").unwrap_or(&commit))?;
        // In a revision:path expression Git can treat ^{commit} as literal path bytes.
        if git(root, &["cat-file", "-t", &commit], &failure)? != b"commit\n" {
            return Err(io::Error::other(failure));
        }
        // From here on, even if a branch moves we only use the pinned object IDs.
        let tree = git(
            root,
            &["ls-tree", "-rz", &commit, "--"],
            &format!("cannot read the {flag} Git tree"),
        )?;
        Ok(Self {
            root,
            commit,
            files: parse_tree(&tree)?,
        })
    }

    /// Recursive ls-tree lists leaves only. A leaf in a directory position
    /// would make the configured path cross a file, symlink or submodule.
    pub fn check_directory(&self, directory: &Path) -> io::Result<()> {
        for path in directory.ancestors() {
            if self.files.contains_key(path.as_os_str().as_encoded_bytes()) {
                return Err(io::Error::other("expected a directory in the Git tree"));
            }
        }
        Ok(())
    }

    fn entries_under(&self, directory: &Path) -> impl Iterator<Item = (&[u8], &Entry)> {
        let mut prefix = directory.as_os_str().as_encoded_bytes().to_vec();
        prefix.push(b'/');
        let len = prefix.len();
        self.files
            .range(prefix.clone()..)
            .take_while(move |(path, _)| path.starts_with(&prefix))
            .map(move |(path, entry)| (&path[len..], entry))
    }

    /// Only direct, regular files count towards a service's contracts.
    pub fn file_names(&self, directory: &Path) -> impl Iterator<Item = &[u8]> {
        self.entries_under(directory).filter_map(|(name, entry)| {
            (matches!(entry, Entry::File(_)) && !name.contains(&b'/')).then_some(name)
        })
    }

    /// A history must not silently omit a linked file or a whole linked subtree.
    pub fn files_under(&self, directory: &Path) -> impl Iterator<Item = io::Result<&[u8]>> {
        self.entries_under(directory)
            .map(|(path, entry)| match entry {
                Entry::File(_) => Ok(path),
                Entry::Symlink => Err(io::Error::other("symbolic links are not allowed")),
                Entry::Submodule => Err(io::Error::other("submodules are not allowed")),
            })
    }

    /// A missing entry is different from an object the clone cannot supply.
    pub fn read(&self, path: &[u8], limit: usize) -> io::Result<Option<Vec<u8>>> {
        let id = match self.files.get(path) {
            None => return Ok(None),
            Some(Entry::File(id)) => id,
            Some(Entry::Symlink | Entry::Submodule) => {
                return Err(io::Error::other("expected a regular file in the Git tree"));
            }
        };
        let size = git(
            self.root,
            &["cat-file", "-s", id],
            "cannot read Git blob size",
        )?;
        let size = std::str::from_utf8(&size)
            .ok()
            .and_then(|s| s.trim_end().parse::<usize>().ok())
            .ok_or_else(invalid_output)?;
        if size > limit {
            return Err(io::Error::other(format!(
                "Git blob exceeds the file size limit of {limit} bytes"
            )));
        }
        let bytes = git(self.root, &["cat-file", "blob", id], "cannot read Git blob")?;
        if bytes.len() != size {
            return Err(invalid_output());
        }
        Ok(Some(bytes))
    }
}

fn git(root: &Path, args: &[&str], failure: &str) -> io::Result<Vec<u8>> {
    let output = Command::new("git")
        .current_dir(root)
        .env("GIT_NO_REPLACE_OBJECTS", "1")
        .env("GIT_NO_LAZY_FETCH", "1")
        .env("GIT_ALLOW_PROTOCOL", "")
        .args(args)
        // Git diagnostics can echo untrusted arguments or file contents.
        .stderr(Stdio::null())
        .output()
        .map_err(|e| io::Error::new(e.kind(), format!("cannot run Git: {e}")))?;
    // A failed spawn can surface as a child exit status under emulation.
    if output.status.code() == Some(127) {
        return Err(io::Error::new(
            io::ErrorKind::NotFound,
            "cannot run Git. Check that Git is installed and on PATH.",
        ));
    }
    if !output.status.success() {
        return Err(io::Error::other(failure.to_owned()));
    }
    Ok(output.stdout)
}

fn object_id(bytes: &[u8]) -> io::Result<String> {
    if !matches!(bytes.len(), 40 | 64) || !bytes.iter().all(u8::is_ascii_hexdigit) {
        return Err(invalid_output());
    }
    String::from_utf8(bytes.to_vec()).map_err(|_| invalid_output())
}

fn invalid_output() -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, "invalid Git object metadata")
}

fn parse_tree(tree: &[u8]) -> io::Result<BTreeMap<Vec<u8>, Entry>> {
    let mut files = BTreeMap::new();
    if tree.is_empty() {
        return Ok(files);
    }
    let tree = tree.strip_suffix(b"\0").ok_or_else(invalid_output)?;
    for record in tree.split(|&byte| byte == 0) {
        // Only the first tab separates metadata. Paths need not be UTF-8.
        let mut parts = record.splitn(2, |&byte| byte == b'\t');
        let header = parts.next().ok_or_else(invalid_output)?;
        let path = parts
            .next()
            .filter(|p| !p.is_empty())
            .ok_or_else(invalid_output)?;
        let mut fields = header.split(|&byte| byte == b' ');
        let mode = fields.next().ok_or_else(invalid_output)?;
        let kind = fields.next().ok_or_else(invalid_output)?;
        let id = object_id(fields.next().ok_or_else(invalid_output)?)?;
        let entry = match (mode, kind) {
            (b"100644" | b"100755", b"blob") => Entry::File(id),
            (b"120000", b"blob") => Entry::Symlink,
            (b"160000", b"commit") => Entry::Submodule,
            _ => return Err(invalid_output()),
        };
        if fields.next().is_some() || files.insert(path.to_vec(), entry).is_some() {
            return Err(invalid_output());
        }
    }
    Ok(files)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::support::Repo;
    use std::fs;

    #[test]
    fn reads_original_blob_bytes_even_after_the_branch_moves() {
        let repo = Repo::new();
        let path = "db/a b\tc\nd.sql";
        let original = b"\0\xff\r\n";
        fs::create_dir(repo.0.join("db")).unwrap();
        fs::write(repo.0.join(path), original).unwrap();
        repo.git(&["add", "db"]);
        repo.git(&["commit", "-qm", "base"]);
        let base = Snapshot::load(&repo.0, Revision::Base, "main").unwrap();

        fs::write(repo.0.join(path), b"new").unwrap();
        repo.git(&["commit", "-qam", "head"]);
        let head = Snapshot::load(&repo.0, Revision::Head, "main").unwrap();
        fs::remove_file(repo.0.join(path)).unwrap();

        assert_ne!(base.commit, head.commit);
        assert_eq!(base.read(path.as_bytes(), 4).unwrap().unwrap(), original);
        assert_eq!(head.read(path.as_bytes(), 3).unwrap().unwrap(), b"new");
        assert!(base.read(path.as_bytes(), 3).is_err());
        assert_eq!(base.read(b"missing", 4).unwrap(), None);
    }

    #[test]
    fn keeps_raw_paths_and_never_reads_links_as_files() {
        let id = "a".repeat(64);
        let mut tree =
            format!("120000 blob {id}\tlink\x00160000 commit {id}\tmodule\0").into_bytes();
        tree.extend(format!("100755 blob {id}\t").bytes());
        tree.extend(b"\xff\0");
        let snapshot = Snapshot {
            root: Path::new("."),
            commit: id.clone(),
            files: parse_tree(&tree).unwrap(),
        };
        assert!(matches!(&snapshot.files[b"\xff".as_slice()], Entry::File(oid) if *oid == id));
        for path in [b"link".as_slice(), b"module"] {
            let error = snapshot.read(path, 100).unwrap_err();
            assert!(error.to_string().contains("regular file"));
        }
    }

    #[test]
    fn rejects_truncated_or_ambiguous_tree_records() {
        let id = "b".repeat(40);
        let record = format!("100644 blob {id}\tfile");
        assert!(parse_tree(record.as_bytes()).is_err());
        assert!(parse_tree(format!("{record}\0{record}\0").as_bytes()).is_err());
        assert!(parse_tree(b"100644 blob --help\tfile\0").is_err());
    }
}
