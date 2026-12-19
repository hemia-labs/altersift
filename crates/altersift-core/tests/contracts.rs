use altersift_core::{
    Coverage, Field, Finding, Location, Revision, RunResult, RunStatus, Severity, Signature,
};

#[test]
fn signature_equality_respects_parameter_and_column_order_and_count() {
    let signature = Signature {
        params: vec!["uuid".into(), "integer".into()],
        fields: vec![
            Field {
                name: "invoice_id".into(),
                canonical_type: "uuid".into(),
                type_modifier: -1,
            },
            Field {
                name: "total".into(),
                canonical_type: "integer".into(),
                type_modifier: -1,
            },
        ],
    };
    let mut changed = signature.clone();
    changed.params.swap(0, 1);
    assert_ne!(signature, changed);
    changed.params.swap(0, 1);
    assert_eq!(signature, changed);
    changed.params.pop();
    assert_ne!(signature, changed);

    let mut changed = signature.clone();
    changed.fields.swap(0, 1);
    assert_ne!(signature, changed);
    changed.fields.swap(0, 1);
    changed.fields.pop();
    assert_ne!(signature, changed);
}

#[test]
fn aliases_types_and_modifiers_are_part_of_the_result_contract() {
    let field = Field {
        name: "customer".into(),
        canonical_type: "varchar".into(),
        type_modifier: 68,
    };
    let mut renamed = field.clone();
    renamed.name = "display_name".into();
    assert_ne!(field, renamed);

    let mut retyped = field.clone();
    retyped.canonical_type = "bpchar".into();
    assert_ne!(field, retyped);

    let mut widened = field.clone();
    widened.type_modifier = 132;
    assert_ne!(field, widened);
}

#[test]
fn the_same_line_in_different_revisions_is_a_distinct_location() {
    let base = Location {
        revision: Revision::Base,
        path: "db/queries/billing/get_customer.sql".into(),
        line: 2,
    };
    let head = Location {
        revision: Revision::Head,
        ..base.clone()
    };
    assert_ne!(base, head);
}

fn changed_type() -> Finding {
    Finding {
        code: "Q002",
        severity: Severity::Warning,
        stage: "old_queries_on_candidate".into(),
        service: Some("reporting".into()),
        query_id: Some("reporting/get_total".into()),
        object: Some("public.invoices.total_cents".into()),
        sqlstate: None,
        message: "The result type changed from integer to bigint.".into(),
        advice: "Check the consumer's decoder.".into(),
        primary: Location {
            revision: Revision::Base,
            path: "db/queries/reporting/get_total.sql".into(),
            line: 1,
        },
        related: vec![],
    }
}

fn missing_column() -> Finding {
    Finding {
        code: "Q001",
        severity: Severity::Error,
        stage: "old_queries_on_candidate".into(),
        service: Some("billing".into()),
        query_id: Some("billing/get_customer".into()),
        object: Some("public.invoices.customer_name".into()),
        sqlstate: Some("42703".into()),
        message: "The column customer_name is missing.".into(),
        advice: "Keep the column until existing readers have migrated.".into(),
        primary: Location {
            revision: Revision::Base,
            path: "db/queries/billing/get_customer.sql".into(),
            line: 2,
        },
        related: vec![Location {
            revision: Revision::Head,
            path: "db/migrations/0002_invoice_fields.up.sql".into(),
            line: 2,
        }],
    }
}

#[test]
fn no_findings_only_passes_with_required_evidence() {
    let mut run = RunResult {
        coverage: Coverage::Complete,
        findings: vec![],
    };
    assert_eq!(run.status(Severity::Error), RunStatus::Pass);
    run.coverage = Coverage::Incomplete;
    assert_eq!(run.status(Severity::Error), RunStatus::Incomplete);
}

#[test]
fn a_warning_only_blocks_at_the_warning_threshold() {
    let run = RunResult {
        coverage: Coverage::Complete,
        findings: vec![changed_type()],
    };
    assert_eq!(run.status(Severity::Error), RunStatus::Pass);
    assert_eq!(run.status(Severity::Warning), RunStatus::Fail);
    assert_eq!(run.findings[0].severity, Severity::Warning);
}

#[test]
fn a_confirmed_error_blocks_even_after_a_warning() {
    let run = RunResult {
        coverage: Coverage::Complete,
        findings: vec![changed_type(), missing_column()],
    };
    assert_eq!(run.status(Severity::Error), RunStatus::Fail);
    assert_eq!(run.status(Severity::Warning), RunStatus::Fail);
}

#[test]
fn missing_evidence_takes_priority_and_preserves_all_findings() {
    let findings = vec![missing_column(), changed_type()];
    let run = RunResult {
        coverage: Coverage::Incomplete,
        findings: findings.clone(),
    };
    assert_eq!(run.status(Severity::Error), RunStatus::Incomplete);
    assert_eq!(run.status(Severity::Warning), RunStatus::Incomplete);
    assert_eq!(run.findings, findings);
}
