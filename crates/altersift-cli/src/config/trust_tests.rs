use std::fs;
use std::time::Duration;

use altersift_core::{Coverage, Finding, Location, Revision, RunResult, RunStatus, Severity};

use super::{Scalar, SessionSettings};
use crate::inputs::{Inputs, Mode};
use crate::support::Repo;

#[test]
fn candidate_cannot_weaken_the_deployed_checks() {
    let repo = Repo::billing();
    let config = repo.0.join("altersift.yml");
    let fixture = repo.0.join("db/fixtures/base.sql");
    let original = fs::read(&fixture).unwrap();
    let strict = fs::read_to_string(&config)
        .unwrap()
        .replace("fail_on: error", "fail_on: warning")
        .replace("db/", "./db//")
        .replace("[public]", "[billing, public]")
        .replace("10s", "450ms")
        .replace("2s", "100ms");
    fs::write(&config, &strict).unwrap();
    repo.commit("require warnings to block deployment");

    // A valid candidate would pass the same warning under its own settings.
    let weaker = strict
        .replace("fail_on: warning", "fail_on: error")
        .replace("Q002: warning", "Q001: warning")
        .replace("[billing, public]", "[other]")
        .replace("450ms", "10s")
        .replace("100ms", "2s")
        .replace("120s", "1h")
        .replace("[billing, reporting]", "[]")
        .replace("./db//", "alternate/")
        .replace("invoice_count", "different_check")
        .replace("count(*)", "max(id)")
        .replace("expect: 0", "expect: 42");
    fs::write(&config, weaker).unwrap();
    fs::create_dir_all(repo.0.join("alternate/fixtures")).unwrap();
    fs::write(repo.0.join("alternate/fixtures/base.sql"), "candidate data").unwrap();
    fs::write(&fixture, "changed at original path").unwrap();
    fs::remove_dir_all(repo.0.join("db/queries")).unwrap();
    repo.commit("change policy, checks, paths and data");
    fs::write(&config, "uncommitted: invalid").unwrap();
    fs::remove_file(&fixture).unwrap();

    let inputs = Inputs::load(&repo.0, "HEAD~1", "HEAD").unwrap();
    let evidence = inputs.evidence(Mode::Check).unwrap();
    assert_eq!(evidence.fixture, original);
    let contracts = evidence.contracts.unwrap();
    assert_eq!(contracts.base.len(), 2);
    assert!(contracts.head.is_empty());
    let config = inputs.config;
    assert_eq!(config.run_timeout, Duration::from_secs(120));
    assert_eq!(
        config.session,
        SessionSettings::new(
            &["billing".into(), "public".into()],
            Duration::from_millis(450),
            Duration::from_millis(100),
        )
        .unwrap()
    );
    assert_eq!(config.policy.overrides["Q002"], "warning");
    assert_eq!(config.contracts.required_services, ["billing", "reporting"]);
    assert_eq!(config.contracts.directory, "./db//queries");
    assert_eq!(config.migrations.directory, "./db//migrations");
    assert_eq!(config.checks.len(), 2);
    assert_eq!(config.checks[0].id, "invoice_count");
    assert_eq!(config.checks[0].sql, "SELECT count(*) FROM public.invoices");
    assert!(config.checks[0].expect == Scalar::Text("unchanged".into()));
    assert!(config.checks[1].expect == Scalar::Integer(0));

    let result = RunResult {
        coverage: Coverage::Complete,
        findings: vec![Finding {
            code: "Q002",
            severity: Severity::Warning,
            stage: "contracts".into(),
            service: Some("reporting".into()),
            query_id: Some("get_total".into()),
            object: None,
            sqlstate: None,
            message: "Changed result type".into(),
            advice: "Check the consumer".into(),
            primary: Location {
                revision: Revision::Head,
                path: "db/migrations/0002_invoice_fields.up.sql".into(),
                line: 1,
            },
            related: vec![],
        }],
    };
    assert_eq!(result.status(config.failure_threshold()), RunStatus::Fail);
    let reversed = Inputs::load(&repo.0, "HEAD", "HEAD~1").unwrap();
    reversed.evidence(Mode::Check).unwrap();
    assert_ne!(config.session, reversed.config.session);
    assert_eq!(reversed.config.run_timeout, Duration::from_secs(3600));
    assert_eq!(
        result.status(reversed.config.failure_threshold()),
        RunStatus::Pass
    );
}
