use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};

#[derive(Debug, Default)]
pub struct Account {
    pub available: Decimal,
    pub held: Decimal,
    pub locked: bool,
}

impl Account {
    pub fn total(&self) -> Decimal {
        self.available + self.held
    }
}

/// The transaction type, parsed by serde. A row whose `type` is not one of
/// these fails deserialization and is skipped, so unknown types never
/// reach the engine.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum TxType {
    Deposit,
    Withdrawal,
    Dispute,
    Resolve,
    Chargeback,
}

#[derive(Debug)]
pub struct TxRecord {
    pub client: u16,
    pub amount: Decimal,
    pub disputed: bool,
}

#[derive(Debug, Deserialize)]
pub struct CsvRow {
    #[serde(rename = "type")]
    pub tx_type: TxType,
    pub client: u16,
    pub tx: u32,
    pub amount: Option<Decimal>,
}

#[derive(Debug, Serialize)]
pub struct OutputRow {
    pub client: u16,
    pub available: Decimal,
    pub held: Decimal,
    pub total: Decimal,
    pub locked: bool,
}

impl OutputRow {
    pub fn from_account(client: u16, account: &Account) -> Self {
        Self {
            client,
            available: account.available,
            held: account.held,
            total: account.total(),
            locked: account.locked,
        }
    }
}
