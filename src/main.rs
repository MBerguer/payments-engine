mod engine;
mod models;

use std::env;
use std::fs::File;
use std::io::{self, BufReader, Write};
use std::process::ExitCode;

use csv::{ReaderBuilder, WriterBuilder};

use engine::Engine;
use models::OutputRow;

fn main() -> ExitCode {
    let Some(path) = env::args().nth(1) else {
        eprintln!("usage: payments-engine <transactions.csv>");
        return ExitCode::FAILURE;
    };

    match run(&path, io::stdout()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(err) => {
            eprintln!("error: {err}");
            ExitCode::FAILURE
        }
    }
}

fn run(path: &str, out: impl Write) -> io::Result<()> {
    let file = File::open(path)?;
    let mut reader = ReaderBuilder::new()
        .trim(csv::Trim::All)
        .flexible(true)
        .from_reader(BufReader::new(file));

    let mut engine = Engine::default();
    for row in reader.deserialize::<models::CsvRow>() {
        match row {
            Ok(row) => engine.process(&row),
            Err(_) => continue,
        }
    }

    let mut rows: Vec<OutputRow> = engine
        .output_rows()
        .into_iter()
        .map(|(client, account)| OutputRow::from_account(client, account))
        .collect();
    rows.sort_by_key(|row| row.client);

    let mut writer = WriterBuilder::new().has_headers(false).from_writer(out);
    writer.write_record(["client", "available", "held", "total", "locked"])?;
    for row in rows {
        writer.serialize(row)?;
    }
    writer.flush()?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use rust_decimal::Decimal;
    use rust_decimal_macros::dec;

    fn run_on(csv: &str) -> String {
        static SEQ: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
        let n = SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let path = std::env::temp_dir().join(format!(
            "payments_engine_test_{}_{n}.csv",
            std::process::id()
        ));
        std::fs::write(&path, csv).unwrap();
        let mut out = Vec::new();
        run(path.to_str().unwrap(), &mut out).unwrap();
        std::fs::remove_file(path).unwrap();
        String::from_utf8(out).unwrap()
    }

    fn amount(s: &str) -> Decimal {
        s.parse().unwrap()
    }

    fn parse_output(csv: &str) -> Vec<Vec<String>> {
        csv.lines()
            .map(|line| line.split(',').map(str::to_string).collect())
            .collect()
    }

    #[test]
    fn spec_example() {
        let output = run_on(
            "type,client,tx,amount\n\
             deposit,1,1,1.0\n\
             deposit,2,2,2.0\n\
             deposit,1,3,2.0\n\
             withdrawal,1,4,1.5\n\
             withdrawal,2,5,3.0\n",
        );
        let rows = parse_output(&output);
        assert_eq!(
            rows[0],
            vec!["client", "available", "held", "total", "locked"]
        );
        let by_client: std::collections::HashMap<_, _> = rows[1..]
            .iter()
            .map(|row| (row[0].clone(), row.clone()))
            .collect();
        let client1 = by_client.get("1").unwrap();
        assert_eq!(amount(&client1[1]), dec!(1.5));
        assert_eq!(amount(&client1[2]), dec!(0));
        assert_eq!(amount(&client1[3]), dec!(1.5));
        assert_eq!(client1[4], "false");
        let client2 = by_client.get("2").unwrap();
        assert_eq!(amount(&client2[1]), dec!(2.0));
        assert_eq!(client2[4], "false");
    }

    #[test]
    fn empty_input_writes_output_headers() {
        assert_eq!(
            run_on("type,client,tx,amount\n"),
            "client,available,held,total,locked\n"
        );
    }

    #[test]
    fn accepts_spaces_and_four_decimal_precision() {
        let output = run_on(
            "type,client,tx,amount\n\
             deposit, 1, 1, 1.0000\n\
             deposit, 1, 2, 0.0005\n",
        );
        let rows = parse_output(&output);
        assert_eq!(rows[1][1], "1.0005");
    }

    #[test]
    fn malformed_rows_are_skipped() {
        let output = run_on(
            "type,client,tx,amount\n\
             deposit,1,1,1.0\n\
             garbage,not_a_client,2,3.0\n\
             deposit,1,3,0.5\n",
        );
        let rows = parse_output(&output);
        assert_eq!(rows[1][1], "1.5");
    }

    #[test]
    fn unknown_transaction_type_is_skipped() {
        let output = run_on(
            "type,client,tx,amount\n\
             deposit,1,1,1.0\n\
             deposito,1,2,5.0\n\
             deposit,1,3,0.5\n",
        );
        let rows = parse_output(&output);
        assert_eq!(rows[1][1], "1.5");
    }
}
