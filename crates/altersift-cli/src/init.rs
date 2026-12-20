use std::fs::{self, File};
use std::io::{self, ErrorKind, Write};
use std::path::Path;

use crate::config::{self, invalid};
use crate::local;

const CONFIG: &str = "altersift.yml";
const EXAMPLE: &str = include_str!("altersift.example.yml");

pub fn run() -> io::Result<&'static str> {
    match local::read_utf8(Path::new(CONFIG)) {
        Ok(text) => {
            validate(&text)?;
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
