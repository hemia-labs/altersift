use std::env;
use std::process::ExitCode;

use altersift_core::RunStatus;

fn main() -> ExitCode {
    if env::args_os().skip(1).eq(["--version"]) {
        println!("{} {}", env!("CARGO_BIN_NAME"), env!("CARGO_PKG_VERSION"));
        exit_code(RunStatus::Pass)
    } else {
        eprintln!("Only 'altersift --version' is available in this build.");
        exit_code(RunStatus::Incomplete)
    }
}

fn exit_code(status: RunStatus) -> ExitCode {
    match status {
        RunStatus::Pass => ExitCode::SUCCESS,
        RunStatus::Fail => ExitCode::from(1),
        RunStatus::Incomplete => ExitCode::from(2),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn maps_run_status_to_process_exit_code() {
        assert_eq!(exit_code(RunStatus::Pass), ExitCode::from(0));
        assert_eq!(exit_code(RunStatus::Fail), ExitCode::from(1));
        assert_eq!(exit_code(RunStatus::Incomplete), ExitCode::from(2));
    }
}
