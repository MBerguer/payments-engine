use rust_decimal::Decimal;
use std::collections::HashMap;

// The integration test shells out to the built binary, since `run` lives in
// the crate's binary target.

fn run_fixture(name: &str) -> String {
    let fixture = format!("tests/fixtures/{name}");
    let child = std::process::Command::new("cargo")
        .args(["run", "--quiet", "--"])
        .arg(&fixture)
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::null())
        .spawn()
        .expect("failed to spawn cargo run");
    let output = child.wait_with_output().expect("failed to wait");
    assert!(output.status.success(), "engine exited with failure");
    String::from_utf8(output.stdout).unwrap()
}

fn accounts(csv: &str) -> HashMap<String, HashMap<String, String>> {
    let mut lines = csv.lines();
    let _header = lines.next().unwrap();
    let mut result = HashMap::new();
    for line in lines {
        let fields: Vec<&str> = line.split(',').collect();
        result.insert(
            fields[0].to_string(),
            HashMap::from([
                ("available".to_string(), fields[1].to_string()),
                ("held".to_string(), fields[2].to_string()),
                ("total".to_string(), fields[3].to_string()),
                ("locked".to_string(), fields[4].to_string()),
            ]),
        );
    }
    result
}

fn amount(s: &str) -> Decimal {
    s.parse().unwrap()
}

#[test]
fn dispute_then_resolve_releases_funds() {
    let accounts = accounts(&run_fixture("dispute_resolve.csv"));
    let client1 = accounts.get("1").unwrap();
    assert_eq!(amount(client1["available"].as_str()), Decimal::new(11, 0));
    assert_eq!(amount(client1["held"].as_str()), Decimal::ZERO);
    assert_eq!(amount(client1["total"].as_str()), Decimal::new(11, 0));
    assert_eq!(client1["locked"], "false");

    let client2 = accounts.get("2").unwrap();
    assert_eq!(amount(client2["available"].as_str()), Decimal::new(5, 0));
}

#[test]
fn chargeback_locks_account_and_ignores_subsequent_activity() {
    let accounts = accounts(&run_fixture("dispute_chargeback_lock.csv"));
    let client1 = accounts.get("1").unwrap();
    assert_eq!(amount(client1["available"].as_str()), Decimal::new(5, 0));
    assert_eq!(amount(client1["held"].as_str()), Decimal::ZERO);
    assert_eq!(amount(client1["total"].as_str()), Decimal::new(5, 0));
    assert_eq!(client1["locked"], "true");
}

#[test]
fn edge_cases_are_ignored_safely() {
    let accounts = accounts(&run_fixture("edge_cases.csv"));
    let client1 = accounts.get("1").unwrap();
    assert_eq!(amount(client1["available"].as_str()), Decimal::ZERO);
    assert_eq!(amount(client1["held"].as_str()), Decimal::ZERO);
    assert_eq!(amount(client1["total"].as_str()), Decimal::ZERO);
    assert_eq!(client1["locked"], "true");

    // A withdrawal for a client with no account still creates the record.
    let client2 = accounts.get("2").unwrap();
    assert_eq!(amount(client2["available"].as_str()), Decimal::ZERO);
    assert_eq!(amount(client2["held"].as_str()), Decimal::ZERO);
    assert_eq!(amount(client2["total"].as_str()), Decimal::ZERO);
    assert_eq!(client2["locked"], "false");
}
