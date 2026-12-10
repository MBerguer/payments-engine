use std::collections::HashMap;

use rust_decimal::Decimal;

use crate::models::{Account, CsvRow, TxRecord, TxType};

#[derive(Default)]
pub struct Engine {
    accounts: HashMap<u16, Account>,
    transactions: HashMap<u32, TxRecord>,
}

impl Engine {
    pub fn process(&mut self, row: &CsvRow) {
        match row.tx_type {
            TxType::Deposit => self.deposit(row),
            TxType::Withdrawal => self.withdrawal(row),
            TxType::Dispute => self.dispute(row),
            TxType::Resolve => self.resolve(row),
            TxType::Chargeback => self.chargeback(row),
        }
    }

    fn deposit(&mut self, row: &CsvRow) {
        let Some(amount) = row.amount else { return };
        if amount <= Decimal::ZERO || self.transactions.contains_key(&row.tx) {
            return;
        }
        let account = self.accounts.entry(row.client).or_default();
        if account.locked {
            return;
        }
        let Some(available) = account.available.checked_add(amount) else {
            return;
        };
        if available.checked_add(account.held).is_none() {
            return;
        }
        account.available = available;
        self.transactions.insert(
            row.tx,
            TxRecord {
                client: row.client,
                amount,
                disputed: false,
            },
        );
    }

    fn withdrawal(&mut self, row: &CsvRow) {
        let Some(amount) = row.amount else { return };
        if amount <= Decimal::ZERO {
            return;
        }
        let account = self.accounts.entry(row.client).or_default();
        if account.locked || account.available < amount {
            return;
        }
        account.available -= amount;
    }

    fn dispute(&mut self, row: &CsvRow) {
        let Some(tx) = self.transactions.get_mut(&row.tx) else {
            return;
        };
        if tx.client != row.client || tx.disputed {
            return;
        }
        let Some(account) = self.accounts.get_mut(&row.client) else {
            return;
        };
        if account.locked {
            return;
        }
        let Some(available) = account.available.checked_sub(tx.amount) else {
            return;
        };
        let Some(held) = account.held.checked_add(tx.amount) else {
            return;
        };
        tx.disputed = true;
        account.available = available;
        account.held = held;
    }

    fn resolve(&mut self, row: &CsvRow) {
        let Some(tx) = self.transactions.get_mut(&row.tx) else {
            return;
        };
        if tx.client != row.client || !tx.disputed {
            return;
        }
        let Some(account) = self.accounts.get_mut(&row.client) else {
            return;
        };
        if account.locked {
            return;
        }
        let Some(available) = account.available.checked_add(tx.amount) else {
            return;
        };
        let Some(held) = account.held.checked_sub(tx.amount) else {
            return;
        };
        tx.disputed = false;
        account.held = held;
        account.available = available;
    }

    fn chargeback(&mut self, row: &CsvRow) {
        let Some(tx) = self.transactions.get_mut(&row.tx) else {
            return;
        };
        if tx.client != row.client || !tx.disputed {
            return;
        }
        let Some(account) = self.accounts.get_mut(&row.client) else {
            return;
        };
        if account.locked {
            return;
        }
        let Some(held) = account.held.checked_sub(tx.amount) else {
            return;
        };
        tx.disputed = false;
        account.held = held;
        account.locked = true;
    }

    pub fn output_rows(&self) -> Vec<(u16, &Account)> {
        self.accounts
            .iter()
            .map(|(client, account)| (*client, account))
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::models::Account;
    use rust_decimal::Decimal;
    use rust_decimal_macros::dec;

    fn row(tx_type: TxType, client: u16, tx: u32, amount: Option<Decimal>) -> CsvRow {
        CsvRow {
            tx_type,
            client,
            tx,
            amount,
        }
    }

    fn account_of(engine: &Engine, client: u16) -> &Account {
        engine.accounts.get(&client).unwrap()
    }

    #[test]
    fn deposit_creates_account_and_credits() {
        let mut engine = Engine::default();
        engine.process(&row(TxType::Deposit, 1, 1, Some(dec!(1.0))));
        let account = account_of(&engine, 1);
        assert_eq!(account.available, dec!(1.0));
        assert_eq!(account.held, dec!(0));
        assert_eq!(account.total(), dec!(1.0));
    }

    #[test]
    fn withdrawal_debits_when_funds_available() {
        let mut engine = Engine::default();
        engine.process(&row(TxType::Deposit, 1, 1, Some(dec!(2.0))));
        engine.process(&row(TxType::Withdrawal, 1, 2, Some(dec!(1.5))));
        assert_eq!(account_of(&engine, 1).available, dec!(0.5));
    }

    #[test]
    fn withdrawal_fails_on_insufficient_funds() {
        let mut engine = Engine::default();
        engine.process(&row(TxType::Deposit, 1, 1, Some(dec!(1.0))));
        engine.process(&row(TxType::Withdrawal, 1, 2, Some(dec!(1.5))));
        assert_eq!(account_of(&engine, 1).available, dec!(1.0));
    }

    #[test]
    fn withdrawal_for_unknown_client_creates_empty_account() {
        let mut engine = Engine::default();
        engine.process(&row(TxType::Withdrawal, 1, 1, Some(dec!(1.0))));
        let account = account_of(&engine, 1);
        assert_eq!(account.available, dec!(0));
        assert_eq!(account.held, dec!(0));
    }

    #[test]
    fn duplicate_tx_is_ignored() {
        let mut engine = Engine::default();
        engine.process(&row(TxType::Deposit, 1, 1, Some(dec!(2.0))));
        engine.process(&row(TxType::Deposit, 1, 1, Some(dec!(5.0))));
        let account = account_of(&engine, 1);
        assert_eq!(account.available, dec!(2.0));
    }

    #[test]
    fn non_positive_amount_is_ignored() {
        let mut engine = Engine::default();
        engine.process(&row(TxType::Deposit, 1, 1, Some(dec!(-5.0))));
        engine.process(&row(TxType::Deposit, 1, 2, Some(dec!(0))));
        engine.process(&row(TxType::Deposit, 1, 3, Some(dec!(2.0))));
        engine.process(&row(TxType::Withdrawal, 1, 4, Some(dec!(-1.0))));
        assert_eq!(account_of(&engine, 1).available, dec!(2.0));
        assert!(!engine.transactions.contains_key(&1));
    }

    #[test]
    fn overflowing_deposit_is_ignored() {
        let mut engine = Engine::default();
        let huge: Decimal = "70000000000000000000000000000".parse().unwrap();
        engine.process(&row(TxType::Deposit, 1, 1, Some(huge)));
        engine.process(&row(TxType::Deposit, 1, 2, Some(huge)));
        let account = account_of(&engine, 1);
        assert_eq!(account.available, huge);
        assert!(!engine.transactions.contains_key(&2));
    }

    #[test]
    fn deposit_that_overflows_total_is_ignored() {
        let mut engine = Engine::default();
        let huge: Decimal = "70000000000000000000000000000".parse().unwrap();
        engine.process(&row(TxType::Deposit, 1, 1, Some(huge)));
        engine.process(&row(TxType::Dispute, 1, 1, None));
        engine.process(&row(TxType::Deposit, 1, 2, Some(huge)));

        let account = account_of(&engine, 1);
        assert_eq!(account.available, dec!(0));
        assert_eq!(account.held, huge);
        assert_eq!(account.total(), huge);
        assert!(!engine.transactions.contains_key(&2));
    }

    #[test]
    fn dispute_moves_funds_to_held() {
        let mut engine = Engine::default();
        engine.process(&row(TxType::Deposit, 1, 1, Some(dec!(2.0))));
        engine.process(&row(TxType::Dispute, 1, 1, None));
        let account = account_of(&engine, 1);
        assert_eq!(account.available, dec!(0));
        assert_eq!(account.held, dec!(2.0));
        assert_eq!(account.total(), dec!(2.0));
    }

    #[test]
    fn dispute_for_missing_tx_is_ignored() {
        let mut engine = Engine::default();
        engine.process(&row(TxType::Deposit, 1, 1, Some(dec!(2.0))));
        engine.process(&row(TxType::Dispute, 1, 42, None));
        assert_eq!(account_of(&engine, 1).available, dec!(2.0));
    }

    #[test]
    fn dispute_by_wrong_client_is_ignored() {
        let mut engine = Engine::default();
        engine.process(&row(TxType::Deposit, 1, 1, Some(dec!(2.0))));
        engine.process(&row(TxType::Dispute, 2, 1, None));
        assert_eq!(account_of(&engine, 1).available, dec!(2.0));
    }

    #[test]
    fn double_dispute_is_ignored() {
        let mut engine = Engine::default();
        engine.process(&row(TxType::Deposit, 1, 1, Some(dec!(2.0))));
        engine.process(&row(TxType::Dispute, 1, 1, None));
        engine.process(&row(TxType::Dispute, 1, 1, None));
        let account = account_of(&engine, 1);
        assert_eq!(account.held, dec!(2.0));
        assert_eq!(account.available, dec!(0));
    }

    #[test]
    fn resolve_releases_held_funds() {
        let mut engine = Engine::default();
        engine.process(&row(TxType::Deposit, 1, 1, Some(dec!(2.0))));
        engine.process(&row(TxType::Dispute, 1, 1, None));
        engine.process(&row(TxType::Resolve, 1, 1, None));
        let account = account_of(&engine, 1);
        assert_eq!(account.available, dec!(2.0));
        assert_eq!(account.held, dec!(0));
        assert!(!account.locked);
    }

    #[test]
    fn resolve_without_dispute_is_ignored() {
        let mut engine = Engine::default();
        engine.process(&row(TxType::Deposit, 1, 1, Some(dec!(2.0))));
        engine.process(&row(TxType::Resolve, 1, 1, None));
        assert_eq!(account_of(&engine, 1).available, dec!(2.0));
    }

    #[test]
    fn chargeback_reverses_and_locks() {
        let mut engine = Engine::default();
        engine.process(&row(TxType::Deposit, 1, 1, Some(dec!(2.0))));
        engine.process(&row(TxType::Dispute, 1, 1, None));
        engine.process(&row(TxType::Chargeback, 1, 1, None));
        let account = account_of(&engine, 1);
        assert_eq!(account.available, dec!(0));
        assert_eq!(account.held, dec!(0));
        assert_eq!(account.total(), dec!(0));
        assert!(account.locked);
    }

    #[test]
    fn locked_account_ignores_subsequent_activity() {
        let mut engine = Engine::default();
        engine.process(&row(TxType::Deposit, 1, 1, Some(dec!(2.0))));
        engine.process(&row(TxType::Dispute, 1, 1, None));
        engine.process(&row(TxType::Chargeback, 1, 1, None));
        engine.process(&row(TxType::Deposit, 1, 2, Some(dec!(5.0))));
        let account = account_of(&engine, 1);
        assert_eq!(account.total(), dec!(0));
        assert!(account.locked);
        assert!(!engine.transactions.contains_key(&2));
    }

    #[test]
    fn locked_account_ignores_another_pending_chargeback() {
        let mut engine = Engine::default();
        engine.process(&row(TxType::Deposit, 1, 1, Some(dec!(5.0))));
        engine.process(&row(TxType::Deposit, 1, 2, Some(dec!(7.0))));
        engine.process(&row(TxType::Dispute, 1, 1, None));
        engine.process(&row(TxType::Dispute, 1, 2, None));
        engine.process(&row(TxType::Chargeback, 1, 1, None));
        engine.process(&row(TxType::Chargeback, 1, 2, None));

        let account = account_of(&engine, 1);
        assert_eq!(account.held, dec!(7.0));
        assert_eq!(account.total(), dec!(7.0));
        assert!(account.locked);
        assert!(engine.transactions.get(&2).unwrap().disputed);
    }

    #[test]
    fn chargeback_without_dispute_is_ignored() {
        let mut engine = Engine::default();
        engine.process(&row(TxType::Deposit, 1, 1, Some(dec!(2.0))));
        engine.process(&row(TxType::Chargeback, 1, 1, None));
        let account = account_of(&engine, 1);
        assert_eq!(account.total(), dec!(2.0));
        assert!(!account.locked);
    }
}
