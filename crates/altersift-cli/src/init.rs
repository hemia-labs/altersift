use std::fs::{self, File, OpenOptions};
use std::io::{self, ErrorKind, Read, Write};
use std::path::Path;

use crate::config::{self, invalid};

const CONFIG: &str = "altersift.yml";
const EXAMPLE: &str = include_str!("altersift.example.yml");

pub fn run() -> io::Result<&'static str> {
    match fs::symlink_metadata(CONFIG) {
        Ok(metadata) if metadata.is_symlink() => Err(invalid("refusing to follow a symlink")),
        Ok(metadata) if !metadata.is_file() => Err(invalid("expected a regular file")),
        Ok(_) => {
            validate(&read_config()?)?;
            Ok("Validated altersift.yml. The existing file is unchanged.")
        }
        Err(error) if error.kind() == ErrorKind::NotFound => {
            validate(EXAMPLE)?;
            // Never truncate a file or follow a link created after the initial check.
            File::create_new(CONFIG)?.write_all(EXAMPLE.as_bytes())?;
            Ok("Created altersift.yml. Review the example paths and checks before use.")
        }
        Err(error) => Err(error),
    }
}

fn read_config() -> io::Result<String> {
    let mut options = OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        options.custom_flags(libc::O_NOFOLLOW | libc::O_NONBLOCK);
    }
    let file = options.open(CONFIG)?;
    if !file.metadata()?.is_file() {
        return Err(invalid("expected a regular file"));
    }
    let mut text = String::new();
    file.take(config::MAX_BYTES as u64 + 1)
        .read_to_string(&mut text)?;
    Ok(text)
}

fn validate(text: &str) -> io::Result<()> {
    let config = config::parse(text)?;
    // A new project need not have its SQL files yet. Check every existing
    // component before descending, including the service directories.
    for (field, path) in config.paths() {
        let mut current = Path::new(".").to_path_buf();
        for part in path.components() {
            current.push(part);
            match fs::symlink_metadata(&current) {
                Ok(metadata) if metadata.is_symlink() => {
                    return Err(invalid(format!("{field} must not traverse a symlink")));
                }
                Ok(_) => {}
                Err(error) if error.kind() == ErrorKind::NotFound => break,
                Err(error) => return Err(error),
            }
        }
    }
    Ok(())
}
