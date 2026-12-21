use std::collections::{BTreeMap, HashSet};
use std::io;
use std::path::{Component, Path, PathBuf};
use std::time::Duration;

use altersift_core::Severity;
use altersift_sandbox::SessionSettings;
use serde::{Deserialize, Deserializer};
use serde_saphyr::{Error, MergeKeyPolicy};

pub const MAX_BYTES: usize = 1024 * 1024;

pub struct Config {
    pub session: SessionSettings,
    pub run_timeout: Duration,
    migrations: Migrations,
    fixtures: Fixtures,
    contracts: Contracts,
    checks: Vec<Check>,
    policy: Policy,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct RawConfig {
    version: Scalar,
    postgres: Postgres,
    migrations: Migrations,
    fixtures: Fixtures,
    contracts: Contracts,
    #[serde(deserialize_with = "non_null")]
    checks: Vec<Check>,
    policy: Policy,
    limits: Limits,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Postgres {
    major: Scalar,
    search_path: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Migrations {
    directory: String,
    transaction: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Fixtures {
    file: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Contracts {
    directory: String,
    #[serde(deserialize_with = "non_null")]
    required_services: Vec<String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Check {
    id: String,
    sql: String,
    expect: Scalar,
}

// Preserve the YAML type. Deserializing directly as an integer also accepts "17".
#[derive(Deserialize, PartialEq)]
#[serde(untagged)]
enum Scalar {
    Integer(i64),
    Text(String),
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Policy {
    fail_on: String,
    #[serde(default, deserialize_with = "non_null")]
    overrides: BTreeMap<String, String>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Limits {
    run_timeout: String,
    statement_timeout: String,
    lock_timeout: String,
}

// An explicit null must not silently remove checks or required services.
fn non_null<'de, T: Deserialize<'de>, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<T, D::Error> {
    Option::<T>::deserialize(deserializer)?
        .ok_or_else(|| serde::de::Error::custom("expected a collection"))
}

pub fn invalid(message: impl Into<String>) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message.into())
}

// Both init and Git comparisons validate YAML without consulting the working tree.
pub fn parse(text: &str) -> io::Result<Config> {
    if text.len() > MAX_BYTES {
        return Err(invalid("configuration exceeds 1 MiB"));
    }
    let options = serde_saphyr::options! {
        with_snippet: false,
        merge_keys: MergeKeyPolicy::Error,
        no_schema: true,
        strict_booleans: true,
        budget: serde_saphyr::budget! { max_aliases: 0, max_depth: 32 },
    };
    let raw: RawConfig = serde_saphyr::from_str_with_options(text, options).map_err(yaml_error)?;
    if raw.version != Scalar::Integer(1) {
        return Err(invalid("version must be 1"));
    }
    if raw.postgres.major != Scalar::Integer(17) {
        return Err(invalid("postgres.major must be 17"));
    }
    if raw.migrations.transaction != "per_file" {
        return Err(invalid("migrations.transaction must be per_file"));
    }
    let config = Config {
        session: SessionSettings::new(
            &raw.postgres.search_path,
            timeout("statement_timeout", &raw.limits.statement_timeout)?,
            timeout("lock_timeout", &raw.limits.lock_timeout)?,
        )
        .map_err(|error| invalid(error.to_string()))?,
        run_timeout: timeout("run_timeout", &raw.limits.run_timeout)?,
        migrations: raw.migrations,
        fixtures: raw.fixtures,
        contracts: raw.contracts,
        checks: raw.checks,
        policy: raw.policy,
    };
    config.validate_paths()?;
    config.validate_checks()?;
    config.policy.validate()?;
    Ok(config)
}

// Parser messages may contain SQL or other user data. Only show field names
// and coordinates, never source lines or scalar values.
fn yaml_error(error: Error) -> io::Error {
    let position = error.location().map_or_else(String::new, |loc| {
        format!(" at line {}, column {}", loc.line(), loc.column())
    });
    let message = match error {
        Error::SerdeUnknownField { field, .. }
            if field.len() <= 64
                && field
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b"_-.".contains(&b)) =>
        {
            format!("unknown field '{field}'")
        }
        Error::SerdeUnknownField { .. } => "unknown field".into(),
        Error::SerdeMissingField { field, .. } => format!("missing field '{field}'"),
        Error::DuplicateMappingKey { .. } => "duplicate YAML key".into(),
        Error::MultipleDocuments { .. } => "expected one YAML document".into(),
        _ => "invalid YAML or unexpected configuration value".into(),
    };
    invalid(format!("{message}{position}"))
}

impl Config {
    fn validate_paths(&self) -> io::Result<()> {
        let mut services = HashSet::new();
        for service in &self.contracts.required_services {
            if service.contains('/') || service.trim() != service || !relative_path(service) {
                return Err(invalid(
                    "contracts.required_services needs local directory names",
                ));
            }
            if !services.insert(service) {
                return Err(invalid("duplicate service in contracts.required_services"));
            }
        }
        for (field, path) in self
            .directory_settings()
            .into_iter()
            .chain([("fixtures.file", self.fixtures.file.as_str())])
        {
            if !relative_path(path) {
                return Err(invalid(format!(
                    "{field} must be a relative path inside the project"
                )));
            }
        }
        Ok(())
    }

    fn validate_checks(&self) -> io::Result<()> {
        let mut ids = HashSet::new();
        for check in &self.checks {
            if check.id.trim().is_empty() || check.id.trim() != check.id {
                return Err(invalid(
                    "checks.id needs a nonempty identifier without padding",
                ));
            }
            if !ids.insert(&check.id) {
                return Err(invalid("duplicate checks.id"));
            }
            if check.sql.trim().is_empty() {
                return Err(invalid("checks.sql must not be empty"));
            }
            if matches!(&check.expect, Scalar::Text(word) if word != "unchanged") {
                return Err(invalid("checks.expect must be unchanged or an integer"));
            }
        }
        Ok(())
    }

    fn directory_settings(&self) -> [(&'static str, &str); 2] {
        [
            ("migrations.directory", &self.migrations.directory),
            ("contracts.directory", &self.contracts.directory),
        ]
    }

    pub fn paths(&self) -> impl Iterator<Item = (&'static str, PathBuf)> {
        self.directories()
            .chain([("fixtures.file", self.fixture_path())])
    }

    pub fn directories(&self) -> impl Iterator<Item = (&'static str, PathBuf)> {
        self.directory_settings()
            .into_iter()
            .map(|(field, path)| (field, project_path(path)))
            .chain(
                self.service_directories()
                    .map(|path| ("contracts.required_services", path)),
            )
    }

    pub fn contract_directory(&self) -> PathBuf {
        project_path(&self.contracts.directory)
    }

    pub fn service_directories(&self) -> impl Iterator<Item = PathBuf> {
        let root = self.contract_directory();
        self.contracts
            .required_services
            .iter()
            .map(move |service| root.join(service))
    }

    pub fn fixture_path(&self) -> PathBuf {
        project_path(&self.fixtures.file)
    }

    pub fn migration_directory(&self) -> PathBuf {
        project_path(&self.migrations.directory)
    }

    pub fn failure_threshold(&self) -> Severity {
        match self.policy.fail_on.as_str() {
            "warning" => Severity::Warning,
            "error" => Severity::Error,
            _ => unreachable!("validated policy.fail_on"),
        }
    }
}

// Git tree names have no "./" components or repeated separators.
fn project_path(value: &str) -> PathBuf {
    Path::new(value)
        .components()
        .filter(|part| *part != Component::CurDir)
        .collect()
}

const RULES: &[&str] = &[
    "H001", "H002", "S001", "S002", "S003", "S004", "S005", "S006", "S007", "S008", "S009", "S010",
    "S011", "S012", "S013", "S014", "S015", "M001", "Q001", "Q002", "Q003", "Q004", "Q005", "I001",
];

impl Policy {
    fn validate(&self) -> io::Result<()> {
        if !matches!(self.fail_on.as_str(), "warning" | "error") {
            return Err(invalid("policy.fail_on must be warning or error"));
        }
        for (code, level) in &self.overrides {
            if !RULES.contains(&code.as_str()) {
                return Err(invalid("unknown rule in policy.overrides"));
            }
            if !matches!(level.as_str(), "warning" | "error") {
                return Err(invalid("policy.overrides levels must be warning or error"));
            }
        }
        Ok(())
    }
}

fn timeout(field: &str, value: &str) -> io::Result<Duration> {
    parse_timeout(value).ok_or_else(|| {
        invalid(format!(
            "limits.{field} needs a positive integer followed by ms, s, m or h"
        ))
    })
}

fn relative_path(value: &str) -> bool {
    let path = Path::new(value);
    !value.trim().is_empty()
        && !value.contains(['\\', ':', '\0'])
        && path.file_name().is_some()
        && path
            .components()
            .all(|part| matches!(part, Component::Normal(_) | Component::CurDir))
}

fn parse_timeout(value: &str) -> Option<Duration> {
    let (digits, unit) = value.split_at(value.find(|c: char| !c.is_ascii_digit())?);
    let factor = match unit {
        "ms" => 1,
        "s" => 1_000,
        "m" => 60_000,
        "h" => 3_600_000,
        _ => return None,
    };
    let millis = digits.parse::<u64>().ok()?.checked_mul(factor)?;
    (millis > 0).then(|| Duration::from_millis(millis))
}

#[test]
fn billing_example_supplies_the_configured_inputs() {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../examples/billing");
    let yaml = std::fs::read_to_string(root.join("altersift.yml")).unwrap();
    assert_eq!(yaml, include_str!("altersift.example.yml"));
    let config = parse(&yaml).unwrap();

    // Unlike a project just created by init, the example must ship its SQL.
    let read_sql = |path: PathBuf| {
        let sql =
            std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{}: {e}", path.display()));
        assert!(!sql.trim().is_empty(), "empty file: {}", path.display());
        sql
    };
    read_sql(
        root.join(config.migrations.directory)
            .join("0001_invoices.up.sql"),
    );
    read_sql(root.join(config.fixtures.file));
    assert_eq!(config.contracts.required_services, ["billing", "reporting"]);
    let queries = root.join(config.contracts.directory);
    for contract in ["billing/get_customer.sql", "reporting/get_total.sql"] {
        assert!(
            read_sql(queries.join(contract)).contains("$1"),
            "{contract}"
        );
    }

    assert_eq!(config.checks.len(), 2);
    for check in config.checks {
        match check.id.as_str() {
            "invoice_count" => assert!(check.expect == Scalar::Text("unchanged".into())),
            "no_negative_totals" => assert!(check.expect == Scalar::Integer(0)),
            id => panic!("unexpected billing check: {id}"),
        }
    }
}

#[cfg(test)]
mod trust_tests;
