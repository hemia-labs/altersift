use altersift_core::{Migration, Revision, Severity};
use altersift_rules::history::delta;

fn migration(version: u64) -> Migration {
    Migration {
        version,
        path: format!("db/migrations/{version:04}_table.up.sql").into(),
        sha256: [1; 32],
    }
}

#[test]
fn returns_only_the_suffix_including_empty_and_nonconsecutive_histories() {
    let head = [
        migration(1),
        migration(2),
        migration(10),
        migration(u64::MAX),
    ];
    assert_eq!(delta(&[], &head).unwrap(), &head);
    assert_eq!(delta(&[migration(1)], &head).unwrap(), &head[1..]);
    assert!(delta(&head, &head).unwrap().is_empty());
    assert!(delta(&[], &[]).unwrap().is_empty());
}

#[test]
fn rewrite_points_to_the_candidate_and_the_deployed_source() {
    let base = [migration(1)];
    let mut changed = migration(1);
    changed.sha256[31] = 0;
    let mut renamed = migration(1);
    renamed.path = "db/migrations/1_table.up.sql".into();
    for replacement in [changed, renamed] {
        let head = [replacement, migration(2)];
        let errors = delta(&base, &head).unwrap_err();
        assert_eq!(errors.len(), 1);
        let error = &errors[0];
        assert_eq!(error.code, "H001");
        assert_eq!(error.severity, Severity::Error);
        assert_eq!(error.primary.revision, Revision::Head);
        assert_eq!(error.primary.path, head[0].path.to_str().unwrap());
        assert_eq!(error.related[0].revision, Revision::Base);
        assert_eq!(error.related[0].path, base[0].path.to_str().unwrap());
    }
    let deleted = delta(&base, &[]).unwrap_err();
    assert_eq!(deleted[0].code, "H001");
    assert_eq!(deleted[0].primary.revision, Revision::Base);
    assert!(deleted[0].related.is_empty());
}

#[test]
fn duplicates_on_either_side_do_not_imply_a_rewrite() {
    let mut copy = migration(2);
    copy.path = "db/migrations/0002_copy.up.sql".into();
    let repeated = [migration(1), copy, migration(2)];
    let valid = [migration(1), migration(2)];
    for (errors, side) in [
        (delta(&valid, &repeated).unwrap_err(), Revision::Head),
        (delta(&repeated, &valid).unwrap_err(), Revision::Base),
    ] {
        assert_eq!(errors.len(), 1);
        assert_eq!(errors[0].code, "H002");
        assert_eq!(errors[0].severity, Severity::Error);
        assert_eq!(errors[0].primary.revision, side);
        assert_eq!(errors[0].related[0].revision, side);
        assert_ne!(errors[0].primary.path, errors[0].related[0].path);
    }
    assert!(delta(&[], &repeated).is_err());
    assert_eq!(
        delta(&[], &[migration(2), migration(1)]).unwrap_err()[0].code,
        "H002"
    );
}

#[test]
fn insertions_do_not_shift_matches_or_hide_independent_rewrites() {
    let base = [migration(1), migration(10)];
    let mut head = [migration(0), migration(1), migration(2), migration(10)];
    let errors = delta(&base, &head).unwrap_err();
    assert_eq!(errors.len(), 2);
    assert!(errors.iter().all(|e| e.code == "H002"));
    assert_eq!(errors[1].related[0].revision, Revision::Base);
    head[3].sha256 = [2; 32];
    let errors = delta(&base, &head).unwrap_err();
    assert_eq!(
        errors.iter().map(|e| e.code).collect::<Vec<_>>(),
        ["H002", "H002", "H001"]
    );
}
