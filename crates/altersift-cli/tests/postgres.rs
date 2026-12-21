mod support;

use std::fs;
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use altersift_postgres::{LoadError, load_base};
use altersift_sandbox::{Sandbox, SessionSettings};
use support::Repo;

#[test]
#[ignore = "requires Docker and the pinned PostgreSQL image"]
fn comparisons_verify_the_live_server_in_their_own_container() {
    let repo = Repo::billing();
    let yaml = repo.0.join("altersift.yml");
    let base = fs::read_to_string(&yaml)
        .unwrap()
        .replace(
            "[public]",
            r#"['private_value, "quoted"; it''s a name', public]"#,
        )
        .replace("10s", "1250ms")
        .replace("2s", "350ms");
    fs::write(&yaml, &base).unwrap();
    fs::write(
        repo.0.join("db/migrations/2_marker.up.sql"),
        "CREATE TABLE marker (id integer); INSERT INTO marker VALUES (1);",
    )
    .unwrap();
    fs::write(
        repo.0.join("db/migrations/10_check.up.sql"),
        "ALTER TABLE marker ADD PRIMARY KEY (id); ALTER TABLE marker ADD COLUMN amount integer;",
    )
    .unwrap();
    // The fixture requires both migrations, the restricted login and the first row.
    fs::write(
        repo.0.join("db/fixtures/base.sql"),
        r"INSERT INTO marker (id, amount) VALUES (2, 42);
          DO $$ BEGIN
            IF current_user <> 'altersift_migrator' OR (SELECT count(*) FROM marker) <> 2
            THEN RAISE EXCEPTION 'private_value'; END IF;
          END $$;",
    )
    .unwrap();
    repo.commit("deployed");
    fs::write(
        &yaml,
        base.replace("120s", "1ms")
            .replace("1250ms", "1h")
            .replace("350ms", "1m")
            .replace("public", "other"),
    )
    .unwrap();
    // Lexical order would try 100 before 20. The delta needs the base fixture.
    let change = repo.0.join("db/migrations/20_new.up.sql");
    let sql = "ALTER TABLE marker ADD COLUMN extra integer;
        DO $$ BEGIN
          IF current_database() <> 'candidate' OR current_user <> 'altersift_migrator'
             OR (SELECT count(*) FROM marker) <> 2 THEN RAISE EXCEPTION 'private_value'; END IF;
        END $$;";
    fs::write(&change, sql).unwrap();
    fs::write(
        repo.0.join("db/migrations/100_index.up.sql"),
        "-- altersift:transaction=off\nCREATE INDEX CONCURRENTLY marker_extra ON marker (extra);",
    )
    .unwrap();
    fs::write(
        repo.0.join("db/fixtures/base.sql"),
        "SELECT * FROM private_value;",
    )
    .unwrap();
    repo.commit("candidate");
    fs::write(&change, "SELECT * FROM private_value;").unwrap();
    let migration = repo.0.join("db/migrations/0001_invoices.up.sql");
    let deployed = fs::read(&migration).unwrap();
    fs::write(&migration, "SELECT * FROM private_value;").unwrap();

    for mode in ["diff", "check"] {
        let output = Command::new(env!("CARGO_BIN_EXE_altersift"))
            .current_dir(&repo.0)
            .args([mode, "--base", "HEAD~1", "--head", "HEAD"])
            .env("PGHOST", "/missing-altersift-test")
            .env("PGPORT", "invalid")
            .env("DATABASE_URL", "invalid-external-target")
            .output()
            .unwrap();
        let log = String::from_utf8(output.stderr).unwrap();
        assert_eq!(output.status.code(), Some(2), "{log}");
        assert!(output.stdout.is_empty());
        assert!(log.contains("New up migrations: 2"));
        assert!(log.contains("New migration version: 20\nNew migration version: 100"));
        assert!(
            log.contains("New migrations applied to candidate: 2"),
            "{log}"
        );
        assert!(log.contains(concat!(
            "PostgreSQL 17.12 (server_version_num 170012), image: ",
            "postgres:17.12-bookworm@sha256:b05ed042e6779f57c6a9b67eb475035c254a7ac8b6dfb1280491aa5bd83da3b8"
        )), "{log}");
        assert!(
            log.contains("Verified migration and read-only sessions in baseline and candidate.")
        );
        assert!(
            log.contains("Applied --base migrations and fixture to baseline and candidate."),
            "{log}"
        );
        assert!(log.contains("SQL checks are pending"));
        assert!(!log.contains("private_value"));
        assert!(!log.contains("invalid-external-target") && !log.contains("CREATE TABLE"));
    }
    fs::write(migration, deployed).unwrap();
    fs::write(change, sql).unwrap();
    let expired = Command::new(env!("CARGO_BIN_EXE_altersift"))
        .current_dir(&repo.0)
        .args(["diff", "--base", "HEAD", "--head", "HEAD"])
        .env("DOCKER_HOST", "unix:///missing-altersift-test/docker.sock")
        .output()
        .unwrap();
    assert_eq!(expired.status.code(), Some(2));
    assert!(String::from_utf8_lossy(&expired.stderr).contains("run timeout exceeded"));
    assert!(repo.git(&["status", "--porcelain"]).is_empty());
}

const MIGRATOR: &str = "altersift_migrator";
const READER: &str = "altersift_reader";

// Always target the container returned by this test's own CLI sandbox.
fn session(sandbox: &Sandbox, db: &str, role: &str) -> Command {
    psql(sandbox.container_id(), db, role)
}

fn psql(id: &str, db: &str, role: &str) -> Command {
    let mut command = Command::new("docker");
    command.args([
        "exec",
        "-i",
        id,
        "psql",
        "-XqAtw",
        "-v",
        "ON_ERROR_STOP=1",
        "-v",
        "VERBOSITY=verbose",
        "-h",
        "/var/run/postgresql",
        "-U",
        role,
        "-d",
        db,
    ]);
    command
}

fn query(sandbox: &Sandbox, db: &str, role: &str, sql: &str) -> String {
    let result = session(sandbox, db, role)
        .args(["-c", sql])
        .output()
        .unwrap();
    assert!(
        result.status.success(),
        "unexpected failure for {role} in {db}"
    );
    String::from_utf8(result.stdout).unwrap()
}

fn rejected(sandbox: &Sandbox, db: &str, role: &str, sql: &str, state: &str) {
    let result = session(sandbox, db, role)
        .args(["-c", sql])
        .output()
        .unwrap();
    assert!(!result.status.success());
    assert!(
        String::from_utf8_lossy(&result.stderr).contains(&format!("{state}:")),
        "expected SQLSTATE {state} for {role} in {db}"
    );
}

#[test]
#[ignore = "requires the Docker CLI and the pinned PostgreSQL image"]
fn only_the_migrator_can_change_data_and_waits_are_bounded() {
    let settings = SessionSettings::new(
        &["Billing, \"EU\"".into(), "public".into()],
        Duration::from_millis(750),
        Duration::from_millis(100),
    )
    .unwrap();
    let sandbox = Sandbox::start(&settings).unwrap();
    let inspect = Command::new("docker")
        .args([
            "inspect",
            "--format",
            concat!(
                "{{.HostConfig.NetworkMode}} {{.HostConfig.PublishAllPorts}} ",
                "{{.HostConfig.Memory}} {{.HostConfig.NanoCpus}} {{.HostConfig.PidsLimit}} ",
                "{{.HostConfig.Privileged}} {{.HostConfig.CapDrop}} {{.HostConfig.SecurityOpt}} ",
                "{{.Config.User}} {{range .Mounts}}{{.Type}}:{{.Destination}}{{end}}"
            ),
            sandbox.container_id(),
        ])
        .output()
        .unwrap();
    assert!(inspect.status.success());
    assert_eq!(
        inspect.stdout,
        b"none false 536870912 1000000000 128 false [ALL] [no-new-privileges] postgres volume:/var/lib/postgresql/data\n"
    );

    for db in ["baseline", "candidate"] {
        for role in [MIGRATOR, READER] {
            assert_eq!(
                query(
                    &sandbox,
                    db,
                    role,
                    "
                SELECT current_user = session_user, rolsuper, rolcreatedb, rolcreaterole,
                       rolreplication, rolbypassrls, current_setting('TimeZone'),
                       current_setting('statement_timeout'), current_setting('lock_timeout')
                FROM pg_roles WHERE rolname = current_user"
                ),
                "t|f|f|f|f|f|UTC|750ms|100ms\n"
            );
            rejected(&sandbox, db, role, "SET ROLE postgres", "42501");
            assert!(
                !session(&sandbox, "postgres", role)
                    .args(["-c", "SELECT 1"])
                    .output()
                    .unwrap()
                    .status
                    .success()
            );
        }
        query(
            &sandbox,
            db,
            MIGRATOR,
            r#"
            CREATE SCHEMA "Billing, ""EU""";
            CREATE TABLE invoices (id integer);
            INSERT INTO invoices VALUES (1);
            ALTER TABLE invoices ADD COLUMN paid boolean"#,
        );
        assert_eq!(
            query(
                &sandbox,
                db,
                READER,
                "SELECT current_schema, current_setting('transaction_read_only'), count(*) FROM invoices"
            ),
            "Billing, \"EU\"|on|1\n"
        );
        rejected(&sandbox, db, MIGRATOR, "CREATE ROLE extra", "42501");
        rejected(&sandbox, db, READER, "SET ROLE altersift_migrator", "42501");
        rejected(
            &sandbox,
            db,
            READER,
            "INSERT INTO invoices VALUES (2)",
            "25006",
        );
        // The ACL must still prevent changes if the session default is overridden.
        for action in [
            "DELETE FROM invoices",
            "CREATE SCHEMA extra",
            "CREATE TABLE extra(id int)",
            "CREATE TEMP TABLE extra(id int)",
        ] {
            rejected(
                &sandbox,
                db,
                READER,
                &format!("BEGIN READ WRITE; {action}"),
                "42501",
            );
        }
    }
    rejected(&sandbox, "baseline", READER, "SELECT pg_sleep(5)", "57014");
    check_lock_timeout(&sandbox);
    verify_cleanup(sandbox);
}

fn check_lock_timeout(sandbox: &Sandbox) {
    // Keep the transaction open on stdin until the reader has attempted to read.
    let mut holder = session(sandbox, "candidate", MIGRATOR)
        .args([
            "-c",
            "BEGIN; LOCK TABLE invoices IN ACCESS EXCLUSIVE MODE",
            "-f",
            "-",
        ])
        .stdin(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let started = Instant::now();
    while query(
        sandbox,
        "candidate",
        READER,
        "
        SELECT EXISTS (SELECT FROM pg_locks WHERE relation = 'invoices'::regclass
                       AND mode = 'AccessExclusiveLock' AND granted)",
    ) != "t\n"
    {
        assert!(
            started.elapsed() < Duration::from_secs(5),
            "lock not acquired"
        );
        std::thread::sleep(Duration::from_millis(25));
    }
    rejected(
        sandbox,
        "candidate",
        READER,
        "SELECT count(*) FROM invoices",
        "55P03",
    );
    assert!(holder.wait().unwrap().success());
}

fn settings() -> SessionSettings {
    SessionSettings::new(
        &["public".into()],
        Duration::from_secs(10),
        Duration::from_secs(2),
    )
    .unwrap()
}

fn invoice_columns(sandbox: &Sandbox, db: &str) -> String {
    query(
        sandbox,
        db,
        READER,
        "
        SELECT attname, format_type(atttypid, atttypmod), attnotnull
          FROM pg_catalog.pg_attribute
         WHERE attrelid = 'public.invoices'::regclass AND attnum > 0 AND NOT attisdropped
         ORDER BY attnum",
    )
}

#[test]
#[ignore = "requires the Docker CLI and the pinned PostgreSQL image"]
fn billing_starts_identical_and_only_the_candidate_advances() {
    let history =
        [include_bytes!("../../../examples/billing/db/migrations/0001_invoices.up.sql").to_vec()];
    let fixture = include_bytes!("../../../examples/billing/db/fixtures/base.sql");
    let delta = [
        include_bytes!("../../../examples/billing/changes/0002_invoice_fields.up.sql").to_vec(),
        b"-- altersift:transaction=off\r\nCREATE INDEX CONCURRENTLY by_name ON invoices (display_name);".to_vec(),
    ];
    let loaded = load_base(&settings(), &history, fixture, &delta, || Ok(())).unwrap();
    let sandbox = &loaded.sandbox;
    let original = "id|bigint|t\ncustomer_name|text|t\ntotal_cents|integer|t\n";
    for db in ["baseline", "candidate"] {
        assert_eq!(invoice_columns(sandbox, db), original);
        assert_eq!(
            query(sandbox, db, READER, "SELECT count(*) FROM public.invoices"),
            "1\n"
        );
    }

    loaded.apply_delta(|| Ok(())).unwrap();
    assert_eq!(invoice_columns(sandbox, "baseline"), original);
    assert_eq!(
        invoice_columns(sandbox, "candidate"),
        "id|bigint|t\ndisplay_name|text|t\ntotal_cents|bigint|t\n"
    );
    let valid_index = "SELECT count(*) FROM pg_catalog.pg_index
                       WHERE indexrelid = to_regclass('public.by_name') AND indisvalid";
    assert_eq!(query(sandbox, "baseline", READER, valid_index), "0\n");
    assert_eq!(query(sandbox, "candidate", READER, valid_index), "1\n");
    verify_cleanup(loaded.sandbox);
}

#[test]
#[ignore = "requires the Docker CLI and the pinned PostgreSQL image"]
fn only_migration_sessions_can_use_temporary_tables() {
    let file = b"CREATE TEMP TABLE staging (id integer) ON COMMIT DROP;
        INSERT INTO staging VALUES (1);
        INSERT INTO marker SELECT id FROM staging;";
    let history = [b"CREATE TABLE marker (id integer);".to_vec(), file.to_vec()];
    let loaded = load_base(&settings(), &history, b"", &[file.to_vec()], || Ok(())).unwrap();
    loaded.apply_delta(|| Ok(())).unwrap();
    for (db, rows) in [("baseline", "1\n"), ("candidate", "2\n")] {
        assert_eq!(
            query(&loaded.sandbox, db, READER, "SELECT count(*) FROM marker"),
            rows
        );
        rejected(
            &loaded.sandbox,
            db,
            READER,
            "BEGIN READ WRITE; CREATE TEMP TABLE staging (id integer)",
            "42501",
        );
    }
    verify_cleanup(loaded.sandbox);
}

#[test]
#[ignore = "requires the Docker CLI and the pinned PostgreSQL image"]
fn session_changes_apply_equally_in_delta_history_and_fixture() {
    // The next statement must be parsed after SET LOCAL for the escape to
    // produce three characters. A single batch parses the literal too soon.
    let file = br"CREATE TABLE IF NOT EXISTS cells (label text CHECK (length(label) = 3));
        SET LOCAL standard_conforming_strings = off;
        INSERT INTO cells VALUES ('a\nb');";
    let migrations = [file.to_vec()];
    let count = "SELECT count(*) FROM cells";

    let loaded = load_base(&settings(), &[], b"", &migrations, || Ok(())).unwrap();
    loaded.apply_delta(|| Ok(())).unwrap();
    assert_eq!(query(&loaded.sandbox, "candidate", READER, count), "1\n");
    verify_cleanup(loaded.sandbox);

    let replay = load_base(&settings(), &migrations, file, &[], || Ok(())).unwrap();
    for db in ["baseline", "candidate"] {
        assert_eq!(query(&replay.sandbox, db, READER, count), "2\n");
    }
    verify_cleanup(replay.sandbox);
}

#[test]
#[ignore = "requires the Docker CLI and the pinned PostgreSQL image"]
fn a_failed_file_rolls_back_without_undoing_prior_files_or_running_later_ones() {
    let history = [
        b"CREATE TABLE marker (id integer PRIMARY KEY);".to_vec(),
        b"-- altersift:transaction=off\nCREATE INDEX CONCURRENTLY marker_idx ON marker (id);"
            .to_vec(),
    ];
    let delta = [
        b"INSERT INTO marker VALUES (1); INSERT INTO marker VALUES (2);".to_vec(),
        b"INSERT INTO marker VALUES (3); INSERT INTO marker VALUES (1);".to_vec(),
        b"INSERT INTO marker VALUES (4);".to_vec(),
    ];
    let loaded = load_base(&settings(), &history, b"", &delta, || Ok(())).unwrap();
    assert_eq!(
        loaded.apply_delta(|| Ok(())),
        Err(LoadError::Delta {
            file_index: 1,
            statement: Some(2),
            line: 1,
            sqlstate: "23505".into(),
        })
    );
    let count = "SELECT count(*) FROM marker";
    assert_eq!(query(&loaded.sandbox, "baseline", READER, count), "0\n");
    assert_eq!(query(&loaded.sandbox, "candidate", READER, count), "2\n");
    verify_cleanup(loaded.sandbox);
}

#[test]
#[ignore = "requires Docker and the pinned PostgreSQL image"]
fn concurrent_index_without_the_directive_blocks_the_comparison() {
    let repo = Repo::billing();
    repo.commit("deployed");
    fs::write(
        repo.0.join("db/migrations/2_allowed.up.sql"),
        "-- altersift:transaction=off\nCREATE INDEX CONCURRENTLY allowed ON invoices (total_cents);",
    ).unwrap();
    fs::write(
        repo.0.join("db/migrations/3_index.up.sql"),
        "CREATE INDEX CONCURRENTLY private_value ON public.invoices (customer_name);",
    )
    .unwrap();
    repo.commit("candidate");
    let result = Command::new(env!("CARGO_BIN_EXE_altersift"))
        .current_dir(&repo.0)
        .args(["check", "--base", "HEAD~1", "--head", "HEAD"])
        .output()
        .unwrap();
    let log = String::from_utf8(result.stderr).unwrap();
    assert_eq!(result.status.code(), Some(1));
    assert!(result.stdout.is_empty());
    assert!(log.contains("M001 (--head) db/migrations/3_index.up.sql:1 SQLSTATE 25001"));
    assert!(log.contains("statement 1 of migration 3"));
    assert!(!log.contains("private_value") && !log.contains("CREATE INDEX"));
    assert!(!log.contains("New migrations applied") && !log.contains("SQL checks are pending"));
}

#[test]
#[ignore = "requires Docker and the pinned PostgreSQL image"]
fn base_failures_are_incomplete_and_never_echo_sql() {
    let repo = Repo::billing();
    for (path, sql, message) in [
        (
            "db/fixtures/base.sql",
            "DO $$ BEGIN IF current_database() = 'candidate' THEN RAISE EXCEPTION 'private_value'; END IF; END $$;",
            "cannot load the base fixture in candidate",
        ),
        (
            "db/migrations/2_failure.up.sql",
            "SELECT * FROM private_value;",
            "cannot apply a base migration in baseline",
        ),
    ] {
        fs::write(repo.0.join(path), sql).unwrap();
        repo.commit("failure");
        let result = Command::new(env!("CARGO_BIN_EXE_altersift"))
            .current_dir(&repo.0)
            .args(["check", "--base", "HEAD", "--head", "HEAD"])
            .output()
            .unwrap();
        assert_eq!(result.status.code(), Some(2));
        assert!(result.stdout.is_empty());
        let log = String::from_utf8(result.stderr).unwrap();
        assert!(!log.contains("private_value") && !log.contains("Applied --base"));
        assert!(log.contains(message), "{log}");
        assert!(!log.contains("M001") && !log.contains("skipped:"));
    }
}

fn compare_delta(repo: &Repo, mode: &str, expected: i32) -> String {
    let result = Command::new(env!("CARGO_BIN_EXE_altersift"))
        .current_dir(&repo.0)
        .args([mode, "--base", "HEAD~1", "--head", "HEAD"])
        .output()
        .unwrap();
    assert_eq!(result.status.code(), Some(expected));
    assert!(result.stdout.is_empty());
    let log = String::from_utf8(result.stderr).unwrap();
    for secret in [
        "private_value",
        "INSERT INTO",
        "SELECT ",
        "psql:",
        "DETAIL:",
        "CONTEXT:",
    ] {
        assert!(!log.contains(secret));
    }
    assert!(!log.contains("New migrations applied") && !log.contains("SQL checks are pending"));
    log
}

#[test]
#[ignore = "requires Docker and the pinned PostgreSQL image"]
fn only_the_first_failed_statement_is_reported_and_dependents_are_skipped() {
    let repo = Repo::billing();
    repo.commit("deployed");
    let dir = repo.0.join("db/migrations");
    fs::write(
        dir.join("2_marker.up.sql"),
        "CREATE TABLE marker (id integer);",
    )
    .unwrap();
    let failure = dir.join("10_change.up.sql");
    fs::write(
        &failure,
        concat!(
            "-- UTF-8 é;\r\n",
            "DO $$ BEGIN RAISE NOTICE 'private_value;'; PERFORM 1; END $$;\r\n",
            "/* not a statement; */\r\n",
            "INSERT INTO invoices VALUES (1, 'private_value', 0);\r\n",
            "SELECT 1/0;",
        ),
    )
    .unwrap();
    fs::write(dir.join("11_later.up.sql"), "SELECT * FROM private_value;").unwrap();
    repo.commit("candidate");
    fs::write(failure, "SELECT 1;").unwrap();
    for mode in ["diff", "check"] {
        let log = compare_delta(&repo, mode, 1);
        assert_eq!(log.matches("M001").count(), 1);
        assert!(log.contains("M001 (--head) db/migrations/10_change.up.sql:4 SQLSTATE 23505"));
        assert!(log.contains("statement 2 of migration 10"));
        assert!(!log.contains("22012") && !log.contains("42P01") && !log.contains("25P02"));
        assert!(log.contains("skipped: schema comparison"));
        for stage in ["query validation", "invariant checks"] {
            assert_eq!(log.contains(&format!("skipped: {stage}")), mode == "check");
        }
    }
}

#[test]
#[ignore = "requires Docker and the pinned PostgreSQL image"]
fn deferred_constraint_failure_is_attributed_to_commit() {
    let repo = Repo::billing();
    repo.commit("deployed");
    fs::write(
        repo.0.join("db/migrations/2_deferred.up.sql"),
        "CREATE TABLE marker (id integer UNIQUE DEFERRABLE INITIALLY DEFERRED);
         INSERT INTO marker VALUES (1), (1);",
    )
    .unwrap();
    repo.commit("candidate");
    let log = compare_delta(&repo, "check", 1);
    assert!(log.contains("M001") && log.contains("SQLSTATE 23505"));
    assert!(log.contains("COMMIT of migration 2") && !log.contains("rejected statement"));
}

#[test]
#[ignore = "requires Docker and the pinned PostgreSQL image"]
fn a_statement_timeout_is_incomplete_not_a_confirmed_sql_regression() {
    let repo = Repo::billing();
    repo.commit("deployed");
    fs::write(
        repo.0.join("db/migrations/2_slow.up.sql"),
        "SET LOCAL statement_timeout = '100ms'; SELECT pg_sleep(3);",
    )
    .unwrap();
    repo.commit("candidate");
    let log = compare_delta(&repo, "check", 2);
    assert!(log.contains("SQLSTATE 57014"));
    assert!(!log.contains("M001"));
}

fn docker(args: &[&str]) -> String {
    let output = Command::new("docker").args(args).output().unwrap();
    assert!(output.status.success(), "docker {args:?} failed");
    String::from_utf8(output.stdout).unwrap().trim().to_owned()
}

fn volume(id: &str) -> String {
    let name = docker(&[
        "inspect",
        "--format",
        "{{range .Mounts}}{{.Name}}{{end}}",
        id,
    ]);
    assert!(!name.is_empty());
    name
}

fn assert_removed(id: &str, volume: &str) {
    assert!(docker(&["ps", "-aq", "--filter", &format!("id={id}")]).is_empty());
    assert!(docker(&["volume", "ls", "-q", "--filter", &format!("name={volume}")]).is_empty());
}

fn verify_cleanup(sandbox: Sandbox) {
    assert_eq!(
        query(
            &sandbox,
            "baseline",
            READER,
            "SELECT count(*) FROM pg_stat_activity
             WHERE backend_type = 'client backend' AND pid <> pg_backend_pid()"
        ),
        "0\n"
    );
    let id = sandbox.container_id().to_owned();
    let data = volume(&id);
    sandbox.finish().unwrap();
    assert_removed(&id, &data);
}

#[cfg(unix)]
fn wait_for_sleep(child: &mut std::process::Child, db: &str) -> String {
    let started = Instant::now();
    // Identify only our own process's sandbox, even under parallel tests.
    let label = format!("label=org.altersift.pid={}", child.id());
    loop {
        assert!(
            child.try_wait().unwrap().is_none(),
            "comparison exited before the wait"
        );
        assert!(
            started.elapsed() < Duration::from_secs(45),
            "no active wait"
        );
        let id = docker(&[
            "ps",
            "-q",
            "--no-trunc",
            "--filter",
            "label=org.altersift.sandbox=postgres",
            "--filter",
            &label,
        ]);
        if !id.is_empty()
            && psql(&id, db, MIGRATOR)
                .args([
                    "-c",
                    "SELECT count(*) FROM pg_stat_activity WHERE usename = current_user
                          AND datname = current_database() AND wait_event = 'PgSleep'",
                ])
                .output()
                .unwrap()
                .stdout
                == b"1\n"
        {
            break id;
        }
        std::thread::sleep(Duration::from_millis(150));
    }
}

#[cfg(unix)]
#[test]
#[ignore = "requires the Docker CLI and the pinned PostgreSQL image"]
fn signals_and_run_timeout_stop_active_sql_and_remove_its_storage() {
    for signal in [Some("-INT"), Some("-TERM"), None] {
        let repo = Repo::billing();
        let yaml = repo.0.join("altersift.yml");
        let budget = Duration::from_secs(if signal.is_none() { 20 } else { 120 });
        let base = fs::read_to_string(&yaml)
            .unwrap()
            .replace("statement_timeout: 10s", "statement_timeout: 90s")
            .replace(
                "run_timeout: 120s",
                &format!("run_timeout: {}s", budget.as_secs()),
            );
        fs::write(yaml, base).unwrap();
        let slow = "SELECT pg_sleep(60); SELECT 1/0;";
        // Exercise both the replay and the delta error paths.
        let fixture = signal == Some("-TERM");
        if fixture {
            fs::write(repo.0.join("db/fixtures/base.sql"), slow).unwrap();
        }
        repo.commit("deployed");
        if !fixture {
            fs::write(repo.0.join("db/migrations/2_wait.up.sql"), slow).unwrap();
            repo.commit("candidate");
        }

        let start = Instant::now();
        let mut child = Command::new(env!("CARGO_BIN_EXE_altersift"))
            .current_dir(&repo.0)
            .args([
                "check",
                "--base",
                if fixture { "HEAD" } else { "HEAD^" },
                "--head",
                "HEAD",
            ])
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()
            .unwrap();
        let db = if fixture { "baseline" } else { "candidate" };
        let id = wait_for_sleep(&mut child, db);
        let data = volume(&id);
        let (deadline, message) = if let Some(signal) = signal {
            assert!(
                Command::new("kill")
                    .args([signal, &child.id().to_string()])
                    .status()
                    .unwrap()
                    .success()
            );
            (Instant::now(), "PostgreSQL check interrupted")
        } else {
            (start + budget, "run timeout exceeded")
        };
        let output = child.wait_with_output().unwrap();
        let end = Instant::now();
        assert_removed(&id, &data);
        assert!(
            end >= deadline && end.duration_since(deadline) < Duration::from_secs(10),
            "{signal:?}"
        );
        assert_eq!(output.status.code(), Some(2));
        assert!(output.stdout.is_empty());
        let log = String::from_utf8(output.stderr).unwrap();
        assert_eq!(log.matches(message).count(), 1, "{log}");
        assert!(
            !log.contains("M001")
                && !log.contains("pg_sleep")
                && !log.contains("SQL checks are pending")
        );
    }
}
