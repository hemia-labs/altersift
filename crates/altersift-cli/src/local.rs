//! Bounded reads for local CLI inputs.

use std::fs::{self, OpenOptions};
use std::io::{self, Read};
use std::path::Path;

use crate::config::invalid;

const MAX_BYTES: usize = 1024 * 1024;

pub fn read_utf8(path: &Path) -> io::Result<String> {
    let metadata = fs::symlink_metadata(path)?;
    if metadata.is_symlink() {
        return Err(invalid("refusing to follow a symlink"));
    }
    if !metadata.is_file() {
        return Err(invalid("expected a regular file"));
    }

    // A link or FIFO could replace the file between inspection and open.
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK);
    }
    let file = options.open(path)?;
    if !file.metadata()?.is_file() {
        return Err(invalid("expected a regular file"));
    }
    let mut bytes = Vec::new();
    file.take(MAX_BYTES as u64 + 1).read_to_end(&mut bytes)?;
    if bytes.len() > MAX_BYTES {
        return Err(invalid("file exceeds 1 MiB"));
    }
    String::from_utf8(bytes).map_err(|_| invalid("expected a UTF-8 file"))
}
