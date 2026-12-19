//! Domain types shared by the AlterSift adapters.

/// Outcome of a run, independent of how the caller reports it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RunStatus {
    Pass,
    Fail,
    Incomplete,
}
