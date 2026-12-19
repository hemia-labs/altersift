//! Compare inventories sorted by numeric version, then path.

use std::cmp::Ordering;

use altersift_core::{Finding, Location, Migration, Revision, Severity};

/// Return only the new suffix. An ambiguous or rewritten history has no usable delta.
pub fn delta<'a>(
    base: &[Migration],
    head: &'a [Migration],
) -> Result<&'a [Migration], Vec<Finding>> {
    let mut findings = Vec::new();
    for (side, entries) in [(Revision::Base, base), (Revision::Head, head)] {
        for pair in entries.windows(2) {
            let reason = match pair[0].version.cmp(&pair[1].version) {
                Ordering::Less => continue,
                Ordering::Equal => "is repeated",
                Ordering::Greater => "is out of order",
            };
            findings.push(order_error(
                side,
                &pair[1],
                reason,
                location(side, &pair[0]),
            ));
        }
    }

    if let Some(suffix) = head.strip_prefix(base) {
        return if findings.is_empty() {
            Ok(suffix)
        } else {
            Err(findings)
        };
    }

    // Match by number so an insertion cannot turn all later entries into rewrites.
    let same_version = |a: &Migration, b: &Migration| a.version == b.version;
    let mut candidates = head.chunk_by(same_version).peekable();
    for deployed in base.chunk_by(same_version) {
        let original = &deployed[0];
        while let Some(early) = candidates.next_if(|group| group[0].version < original.version) {
            findings.push(order_error(
                Revision::Head,
                &early[0],
                "was inserted before a deployed migration",
                location(Revision::Base, original),
            ));
        }
        let matches = candidates
            .next_if(|group| group[0].version == original.version)
            .unwrap_or_default();
        // A repeated base version has no unique reference. On the candidate side
        // an extra copy is H002 alone if the deployed entry is still intact.
        if deployed.len() == 1 && !matches.contains(original) {
            let replacement = matches
                .iter()
                .find(|m| m.path == original.path)
                .or(matches.first());
            findings.push(rewrite(original, replacement));
        }
    }

    Err(findings)
}

fn location(revision: Revision, migration: &Migration) -> Location {
    Location {
        revision,
        path: migration.path.to_string_lossy().into_owned(),
        line: 1,
    }
}

fn rewrite(original: &Migration, replacement: Option<&Migration>) -> Finding {
    let base = location(Revision::Base, original);
    let (change, primary, related) = match replacement {
        Some(migration) => {
            let change = if migration.path == original.path {
                "modified"
            } else {
                "renamed"
            };
            (change, location(Revision::Head, migration), vec![base])
        }
        None => ("removed", base, vec![]),
    };
    history_error(
        "H001",
        format!("Deployed migration {} was {change}.", original.version),
        "Restore the original migration and add a new corrective migration.",
        primary,
        related,
    )
}

fn order_error(side: Revision, migration: &Migration, reason: &str, related: Location) -> Finding {
    history_error(
        "H002",
        format!("Migration version {} {reason}.", migration.version),
        "Use unique versions and append new migrations after the deployed history.",
        location(side, migration),
        vec![related],
    )
}

fn history_error(
    code: &'static str,
    message: String,
    advice: &str,
    primary: Location,
    related: Vec<Location>,
) -> Finding {
    Finding {
        code,
        severity: Severity::Error,
        stage: "history".into(),
        service: None,
        query_id: None,
        object: None,
        sqlstate: None,
        message,
        advice: advice.into(),
        primary,
        related,
    }
}
