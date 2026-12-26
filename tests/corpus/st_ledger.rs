use std::collections::BTreeMap;
use std::fmt;

type AccountId = u32;
type Cents = i64;

#[derive(Debug, Clone, PartialEq)]
enum Event {
    Opened { id: AccountId, owner: String },
    Deposited { id: AccountId, amount: Cents },
    Withdrawn { id: AccountId, amount: Cents },
    Transferred { from: AccountId, to: AccountId, amount: Cents },
    Closed(AccountId),
}

#[derive(Debug, Clone, PartialEq, Eq)]
enum LedgerError {
    UnknownAccount(AccountId),
    AlreadyOpen(AccountId),
    Insufficient { id: AccountId, needed: Cents, available: Cents },
    NotEmpty(AccountId),
}

impl fmt::Display for LedgerError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        use LedgerError::*;
        match self {
            UnknownAccount(id) => write!(f, "account {id} does not exist"),
            AlreadyOpen(id) => write!(f, "account {id} is already open"),
            Insufficient { id, needed, available } => {
                write!(f, "account {id} has {} but needs {}", money(*available), money(*needed))
            }
            NotEmpty(id) => write!(f, "account {id} still has money"),
        }
    }
}

fn money(c: Cents) -> String {
    format!("{}{}.{:02}", if c < 0 { "-" } else { "" }, c.abs() / 100, c.abs() % 100)
}

#[derive(Debug, Clone, Default)]
struct Account {
    owner: String,
    balance: Cents,
    history: Vec<Cents>,
}

#[derive(Default)]
struct Ledger {
    accounts: BTreeMap<AccountId, Account>,
    log: Vec<Event>,
    snapshots: Vec<(usize, BTreeMap<AccountId, Account>)>,
}

impl Ledger {
    fn account_mut(&mut self, id: AccountId) -> Result<&mut Account, LedgerError> {
        self.accounts.get_mut(&id).ok_or(LedgerError::UnknownAccount(id))
    }

    fn withdraw(&mut self, id: AccountId, amount: Cents) -> Result<(), LedgerError> {
        let acc = self.account_mut(id)?;
        if acc.balance < amount {
            return Err(LedgerError::Insufficient { id, needed: amount, available: acc.balance });
        }
        acc.balance -= amount;
        acc.history.push(-amount);
        Ok(())
    }

    fn deposit(&mut self, id: AccountId, amount: Cents) -> Result<(), LedgerError> {
        let acc = self.account_mut(id)?;
        acc.balance += amount;
        acc.history.push(amount);
        Ok(())
    }

    fn apply(&mut self, event: &Event) -> Result<(), LedgerError> {
        match event {
            Event::Opened { id, owner } => {
                if self.accounts.contains_key(id) {
                    return Err(LedgerError::AlreadyOpen(*id));
                }
                self.accounts.insert(*id, Account { owner: owner.clone(), ..Account::default() });
            }
            &Event::Deposited { id, amount } => self.deposit(id, amount)?,
            &Event::Withdrawn { id, amount } => self.withdraw(id, amount)?,
            Event::Transferred { from, to, amount } => {
                if !self.accounts.contains_key(to) {
                    return Err(LedgerError::UnknownAccount(*to));
                }
                self.withdraw(*from, *amount)?;
                self.deposit(*to, *amount)?;
            }
            Event::Closed(id) => match self.accounts.get(id) {
                None => return Err(LedgerError::UnknownAccount(*id)),
                Some(a) if a.balance != 0 => return Err(LedgerError::NotEmpty(*id)),
                Some(_) => {
                    self.accounts.remove(id);
                }
            },
        }
        Ok(())
    }

    fn submit(&mut self, event: Event) -> Result<usize, LedgerError> {
        self.apply(&event)?;
        self.log.push(event);
        if self.log.len() % 4 == 0 {
            self.snapshots.push((self.log.len(), self.accounts.clone()));
        }
        Ok(self.log.len())
    }

    fn state_at(&self, version: usize) -> Ledger {
        let mut past = Ledger::default();
        let start = match self.snapshots.iter().rev().find(|(v, _)| *v <= version) {
            Some((v, accounts)) => {
                past.accounts = accounts.clone();
                *v
            }
            None => 0,
        };
        for e in &self.log[start..version] {
            past.apply(e).expect("logged events are valid");
        }
        past
    }

    fn total(&self) -> Cents {
        self.accounts.values().map(|a| a.balance).sum()
    }
}

fn main() {
    let mut ledger = Ledger::default();
    let events = vec![
        Event::Opened { id: 1, owner: "Ann".into() },
        Event::Opened { id: 2, owner: "Bob".into() },
        Event::Deposited { id: 1, amount: 100_50 },
        Event::Transferred { from: 1, to: 2, amount: 30_25 },
        Event::Withdrawn { id: 2, amount: 50_00 },
        Event::Opened { id: 1, owner: "Eve".into() },
        Event::Withdrawn { id: 2, amount: 30_25 },
        Event::Transferred { from: 1, to: 9, amount: 1 },
        Event::Closed(1),
        Event::Closed(2),
        Event::Deposited { id: 2, amount: 5 },
        Event::Deposited { id: 1, amount: 7 },
    ];
    for e in events {
        let text = format!("{e:?}");
        match ledger.submit(e) {
            Ok(v) => println!("v{v} {text}"),
            Err(err) => println!("rejected {text}: {err}"),
        }
    }
    for v in 0..=ledger.log.len() {
        let past = ledger.state_at(v);
        let names: Vec<_> = past.accounts.values().map(|a| format!("{}={}", a.owner, money(a.balance))).collect();
        println!("{v}: total {:>7} [{}]", money(past.total()), names.join(", "));
    }
    println!("{:?}", ledger.accounts[&1].history);
    println!("{}", money(-1234));
}
