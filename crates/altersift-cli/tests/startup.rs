#![cfg(unix)]

// A private Docker socket exercises failures before the sandbox is ready.
// No Docker daemon, real container or database is involved.
mod support;

use std::io::{BufRead, BufReader, Read, Write};
use std::os::unix::net::{UnixListener, UnixStream};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

use serde_json::{Value, json};
use support::Repo;

const ID: &str = "aaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaaa";

fn request(socket: &UnixStream) -> (String, Vec<u8>) {
    socket.set_nonblocking(false).unwrap();
    socket
        .set_read_timeout(Some(Duration::from_secs(5)))
        .unwrap();
    let mut input = BufReader::new(socket);
    let mut line = String::new();
    input.read_line(&mut line).unwrap();
    let mut size = 0;
    for header in input.by_ref().lines() {
        let header = header.unwrap();
        if header.is_empty() {
            break;
        }
        if let Some(value) = header.to_ascii_lowercase().strip_prefix("content-length: ") {
            size = value.parse().unwrap();
        }
    }
    let mut body = vec![0; size];
    input.read_exact(&mut body).unwrap();
    (line, body)
}

#[derive(Clone, Copy, PartialEq, Debug)]
enum Fault {
    Start,
    Foreign,
    Absent,
    Upload,
    Interrupt,
    Cleanup,
}

fn exercise(fault: Fault) {
    let repo = Repo::billing();
    repo.commit("deployed");
    let path = repo.0.join("docker.sock");
    let listener = UnixListener::bind(&path).unwrap();
    listener.set_nonblocking(true).unwrap();
    let mut child = Command::new(env!("CARGO_BIN_EXE_altersift"))
        .current_dir(&repo.0)
        .env_clear()
        .env("PATH", std::env::var_os("PATH").unwrap())
        .env("HOME", &repo.0)
        .env("DOCKER_HOST", format!("unix://{}", path.display()))
        .args(["check", "--base", "HEAD", "--head", "HEAD"])
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let start = Instant::now();
    let mut labels = Value::Null;
    let mut uploads = 0;
    let mut deleted = false;
    let mut started = false;
    while child.try_wait().unwrap().is_none() {
        assert!(start.elapsed() < Duration::from_secs(20));
        let (mut socket, _) = match listener.accept() {
            Ok(connection) => connection,
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(5));
                continue;
            }
            Err(e) => panic!("{e}"),
        };
        let (line, body) = request(&socket);
        let error = (500, br#"{"message":"private_value"}"#.to_vec());
        let (status, data) = if line.contains("/containers/create") {
            labels = serde_json::from_slice::<Value>(&body).unwrap()["Labels"].take();
            (201, json!({"Id":ID,"Warnings":[]}).to_string().into_bytes())
        } else if line.contains("/start") {
            started = true;
            if matches!(
                fault,
                Fault::Start | Fault::Foreign | Fault::Absent | Fault::Cleanup
            ) {
                error
            } else {
                (204, vec![])
            }
        } else if line.contains("/logs") {
            let ready = b"database system is ready to accept connections\n";
            let mut data = Vec::new();
            for stream in [1, 2] {
                data.extend([stream, 0, 0, 0, 0, 0, 0, ready.len() as u8]);
                data.extend(ready);
            }
            (200, data)
        } else if line.contains("/json") && fault == Fault::Absent {
            (404, br#"{"message":"no such container"}"#.to_vec())
        } else if line.contains("/json") {
            if fault == Fault::Foreign {
                labels = json!({"org.altersift.sandbox":"postgres"});
            }
            (
                200,
                json!({"Id":ID,"Config":{"Labels":labels}})
                    .to_string()
                    .into_bytes(),
            )
        } else if line.starts_with("PUT ") && line.contains("/archive") {
            uploads += 1;
            if fault == Fault::Interrupt && uploads == 1 {
                assert!(
                    Command::new("kill")
                        .args(["-INT", &child.id().to_string()])
                        .status()
                        .unwrap()
                        .success()
                );
            }
            if fault == Fault::Upload {
                error
            } else {
                (200, vec![])
            }
        } else if line.starts_with("DELETE ") {
            assert!(line.contains(&format!("/containers/{ID}?")));
            assert!(line.contains("force=true") && line.contains("v=true"));
            deleted = true;
            if fault == Fault::Cleanup {
                error
            } else {
                (204, vec![])
            }
        } else {
            error
        };
        write!(
            socket,
            "HTTP/1.1 {status} Mock\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
            data.len()
        )
        .unwrap();
        socket.write_all(&data).unwrap();
    }
    let output = child.wait_with_output().unwrap();
    let log = String::from_utf8(output.stderr).unwrap();
    assert_eq!(output.status.code(), Some(2), "{log}");
    assert!(!log.contains("private_value"));
    assert!(started, "{log}");
    assert_eq!(
        deleted,
        !matches!(fault, Fault::Absent | Fault::Foreign),
        "{fault:?}"
    );
    assert_eq!(
        uploads,
        usize::from(matches!(fault, Fault::Upload | Fault::Interrupt))
    );
    let reason = match fault {
        Fault::Interrupt => "check interrupted",
        Fault::Cleanup => "cannot remove",
        Fault::Upload => "cannot stage",
        _ => "cannot start",
    };
    assert!(log.contains(reason), "{log}");
}

#[test]
fn failed_start_removes_only_our_own_container() {
    exercise(Fault::Start);
    exercise(Fault::Foreign);
    exercise(Fault::Absent);
    exercise(Fault::Cleanup);
}

#[test]
fn failed_or_interrupted_copy_does_not_send_the_next_file() {
    exercise(Fault::Upload);
    exercise(Fault::Interrupt);
}
