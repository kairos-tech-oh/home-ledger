//! Commands that change the ledger. Each builds the same edit the app makes
//! and hands it to [`Session::edit`], so it is checked by the same rules and
//! recorded in the same history.

use crate::out::{Failure, Outcome};
use crate::read::statement;
use crate::session::{Session, find};
use serde_json::{Map, Value, json};

/// An amount as typed: `1234.56`, `$1,234.56`, `-12`. Only plain decimals:
/// `1e3` or `NaN` would be read by the ledger as nothing at all.
fn amount(text: &str) -> Result<String, Failure> {
    let clean: String = text
        .chars()
        .filter(|c| !matches!(c, '$' | ',' | ' '))
        .collect();
    let digits = clean.strip_prefix('-').unwrap_or(&clean);
    let mut parts = digits.splitn(2, '.');
    let whole = parts.next().unwrap_or("");
    let fraction = parts.next();
    let ok = !whole.is_empty()
        && whole.chars().all(|c| c.is_ascii_digit())
        && fraction.is_none_or(|f| !f.is_empty() && f.chars().all(|c| c.is_ascii_digit()));
    if ok {
        Ok(clean)
    } else {
        Err(Failure::Usage(format!("\"{text}\" is not an amount")))
    }
}

pub async fn account_balance(s: &Session, account: &str, value: &str) -> Outcome {
    let v = s.view().await?;
    let a = find(&v.accounts, account, "account", |a| &a.id, |a| &a.name)?;
    s.edit(json!({ "op": "set", "kind": "account", "id": a.id, "record": { "total": amount(value)? } }))
        .await
}

pub enum BucketAction<'a> {
    Add(&'a str),
    Spend {
        amount: &'a str,
        cover: Option<&'a str>,
        short: Option<&'a str>,
    },
    Set(&'a str),
    Move {
        amount: &'a str,
        to: &'a str,
    },
    Delete,
}

/// Keeps one bucket, or every bucket with no account yet, in an account.
pub async fn bucket_link(s: &Session, bucket: Option<&str>, account: &str) -> Outcome {
    let v = s.view().await?;
    let a = find(&v.accounts, account, "account", |a| &a.id, |a| &a.name)?;
    let ids: Vec<String> = match bucket {
        Some(b) => vec![
            find(&v.buckets, b, "bucket", |b| &b.id, |b| &b.name)?
                .id
                .clone(),
        ],
        None => v
            .buckets
            .iter()
            .filter(|b| b.account_id.is_empty())
            .map(|b| b.id.clone())
            .collect(),
    };
    if ids.is_empty() {
        println!("every bucket already says which account it is kept in");
        return Ok(());
    }
    s.edit(json!({ "op": "buckets-link", "ids": ids, "accountId": a.id }))
        .await
}

pub async fn bucket(s: &Session, bucket: &str, action: BucketAction<'_>, note: &str) -> Outcome {
    let v = s.view().await?;
    let b = find(&v.buckets, bucket, "bucket", |b| &b.id, |b| &b.name)?;
    if matches!(action, BucketAction::Spend { .. }) && b.account_id.is_empty() {
        eprintln!(
            "hl: {} doesn't say which account it is kept in, so no account changes; \
             `hl bucket link \"{}\" --to <account>` sets one",
            b.name, b.name
        );
    }
    let op = match action {
        BucketAction::Add(n) => json!({ "op": "bucket-adjust",
            "adjustments": [{ "id": b.id, "delta": amount(n)? }],
            "label": if note.is_empty() { "Added" } else { note } }),
        BucketAction::Spend {
            amount: n,
            cover,
            short,
        } => {
            let mut op = json!({ "op": "bucket-spend", "id": b.id,
                "amount": amount(n)?.trim_start_matches('-'), "label": note });
            if let Some(c) = cover {
                let from = find(&v.buckets, c, "bucket", |b| &b.id, |b| &b.name)?;
                op["cover"] = json!({ "how": "bucket", "fromBucketId": from.id });
            } else if let Some(how) = short {
                op["cover"] = json!({ "how": how });
            }
            op
        }
        BucketAction::Set(n) => json!({ "op": "bucket-total", "id": b.id, "amount": amount(n)? }),
        BucketAction::Move { amount: n, to } => {
            let target = find(&v.buckets, to, "bucket", |b| &b.id, |b| &b.name)?;
            json!({ "op": "bucket-move", "fromId": b.id, "toId": target.id, "amount": amount(n)? })
        }
        BucketAction::Delete => json!({ "op": "delete", "kind": "bucket", "id": b.id }),
    };
    s.edit(op).await
}

pub async fn payday(s: &Session, earner: &str, undo: bool) -> Outcome {
    let v = s.view().await?;
    let day = find(
        &v.paydays,
        earner,
        "earner with a payday",
        |d| &d.owner,
        |d| &d.owner,
    )?;
    let adjustments: Vec<Value> = day
        .adjustments
        .iter()
        .map(|a| json!({ "id": a.id, "delta": if undo { format!("-{}", a.delta) } else { a.delta.clone() } }))
        .collect();
    s.edit(json!({ "op": "bucket-deposit", "adjustments": adjustments,
        "label": format!("{}{}'s payday", if undo { "Undo " } else { "" }, day.owner) }))
        .await
}

pub struct NewStatement<'a> {
    pub card: &'a str,
    pub balance: &'a str,
    pub date: &'a str,
    pub spend_source: Option<&'a str>,
    pub account_moves: bool,
}

pub async fn statement_new(s: &Session, n: NewStatement<'_>) -> Outcome {
    let (card, balance, date) = (n.card, n.balance, n.date);
    let v = s.view().await?;
    // Named for a card account when there is one, and starting from the
    // sources the last statement for that card used, as the app does.
    let account = v
        .accounts
        .iter()
        .find(|a| (a.kind == "credit" || a.kind == "heloc") && a.name.eq_ignore_ascii_case(card));
    let last = v.reconciliations.iter().find(|r| {
        account.is_some_and(|a| r.card_account_id == a.id) || r.card.eq_ignore_ascii_case(card)
    });
    let mut record = json!({
        "card": account.map(|a| a.name.as_str()).unwrap_or(card),
        "balance": amount(balance)?,
        "statementDate": date,
        "lines": [],
    });
    if let Some(a) = account {
        record["cardAccountId"] = json!(a.id);
    }
    if let Some(last) = last {
        record["spendSourceId"] = json!(last.spend_source_id);
        record["adjustAccounts"] = json!(last.adjust_accounts);
    }
    if let Some(name) = n.spend_source {
        record["spendSourceId"] =
            json!(find(&v.accounts, name, "account", |a| &a.id, |a| &a.name)?.id);
    }
    if !n.account_moves {
        record["adjustAccounts"] = json!(false);
    }
    s.edit(json!({ "op": "reconcile-set", "id": "", "record": record }))
        .await
}

pub async fn statement_import(
    s: &Session,
    which: &str,
    file: Option<&str>,
    member: &str,
    bucket: Option<&str>,
) -> Outcome {
    let v = s.view().await?;
    let r = statement(&v, which)?;
    let Some(file) = file else {
        return crate::bank::statement_import(s, &r.id, member, bucket).await;
    };
    let text = std::fs::read_to_string(file)
        .map_err(|e| Failure::Usage(format!("cannot read {file}: {e}")))?;
    let bucket_id = match bucket {
        Some(b) => find(&v.buckets, b, "bucket", |b| &b.id, |b| &b.name)?
            .id
            .clone(),
        None => String::new(),
    };
    let preview =
        ledger_app::transactions::transactions_preview(&s.state, r.id.clone(), text, None)
            .await
            .map_err(Failure::from_app)?;
    for note in &preview.notes {
        eprintln!("hl: {note}");
    }
    let lines: Vec<Value> = preview
        .rows
        .iter()
        .filter(|row| row.suggested)
        .map(|row| {
            json!({
                "label": row.transaction.description,
                "amount": row.value,
                "spentOn": row.transaction.date,
                "member": member,
                "bucketId": bucket_id,
                "notes": row.transaction.category,
            })
        })
        .collect();
    if !s.json {
        println!(
            "{} rows: {} to add, {} already on the statement, {} payments or unreadable rows left out",
            preview.rows.len(),
            preview.charges,
            preview.duplicates,
            preview.set_aside
        );
    }
    if lines.is_empty() {
        println!("nothing to add");
        return Ok(());
    }
    s.edit(json!({ "op": "reconcile-import", "id": r.id, "lines": lines }))
        .await
}

/// `--cover everyday`, `--cover negative`, `--cover Overflow` for every short
/// bucket, or `--cover Groceries=Overflow` for one.
pub async fn statement_settle(s: &Session, which: &str, covers: &[String]) -> Outcome {
    let v = s.view().await?;
    let r = statement(&v, which)?;
    let mut cover = Vec::new();
    for short in &r.shortfalls {
        let asked = covers
            .iter()
            .find_map(|c| {
                let (bucket, how) = c.split_once('=')?;
                (bucket.eq_ignore_ascii_case(&short.bucket_name) || bucket == short.bucket_id)
                    .then_some(how)
            })
            .or_else(|| covers.iter().find(|c| !c.contains('=')).map(String::as_str));
        let Some(how) = asked else {
            if short.when_short.is_empty() {
                return Err(Failure::Refused(format!(
                    "{} holds {} of the {} this needs; say where the rest comes from with \
                     --cover <bucket>, --cover everyday or --cover negative",
                    short.bucket_name, short.holds, short.needs
                )));
            }
            continue;
        };
        let (kind, from) = match how.to_ascii_lowercase().as_str() {
            "everyday" => ("everyday", String::new()),
            "negative" => ("negative", String::new()),
            _ => (
                "bucket",
                find(&v.buckets, how, "bucket", |b| &b.id, |b| &b.name)?
                    .id
                    .clone(),
            ),
        };
        cover.push(json!({ "bucketId": short.bucket_id, "how": kind, "fromBucketId": from }));
    }
    s.edit(json!({ "op": "reconcile-settle", "id": r.id, "cover": cover }))
        .await
}

pub async fn statement_undo(s: &Session, which: &str) -> Outcome {
    let v = s.view().await?;
    let r = v
        .reconciliations
        .iter()
        .find(|r| r.id == which)
        .or_else(|| {
            // By card, the most recent settled one.
            v.reconciliations
                .iter()
                .find(|r| r.status == "settled" && r.card.eq_ignore_ascii_case(which))
        })
        .ok_or_else(|| Failure::Usage(format!("no settled statement \"{which}\"")))?;
    s.edit(json!({ "op": "reconcile-undo", "id": r.id })).await
}

pub async fn trade(
    s: &Session,
    side: &str,
    holding: &str,
    quantity: &str,
    price: &str,
    note: &str,
) -> Outcome {
    let v = s.view().await?;
    let h = find(&v.holdings, holding, "holding", |h| &h.id, |h| &h.name)
        .or_else(|_| find(&v.holdings, holding, "holding", |h| &h.id, |h| &h.ticker))?;
    s.edit(
        json!({ "op": "trade", "id": h.id, "side": side, "quantity": amount(quantity)?,
        "price": amount(price)?, "notes": note }),
    )
    .await
}

pub async fn price_set(s: &Session, ticker: &str, price: &str) -> Outcome {
    let v = s.view().await?;
    let priced: Vec<Value> = v
        .holdings
        .iter()
        .filter(|h| h.ticker.eq_ignore_ascii_case(ticker))
        .map(|h| Ok(json!({ "id": h.id, "price": amount(price)? })))
        .collect::<Result<_, Failure>>()?;
    if priced.is_empty() {
        return Err(Failure::Usage(format!(
            "no holding has the ticker \"{ticker}\""
        )));
    }
    s.edit(json!({ "op": "price-holdings", "priced": priced, "stale": [] }))
        .await
}

/// Any edit the app knows, in its own JSON form; a list applies each in turn.
pub async fn apply(s: &Session, source: &str) -> Outcome {
    let text = if source == "-" {
        std::io::read_to_string(std::io::stdin()).map_err(|e| Failure::Usage(e.to_string()))?
    } else {
        std::fs::read_to_string(source)
            .map_err(|e| Failure::Usage(format!("cannot read {source}: {e}")))?
    };
    let value: Value =
        serde_json::from_str(&text).map_err(|e| Failure::Usage(format!("not JSON: {e}")))?;
    match value {
        Value::Array(ops) => {
            for op in ops {
                s.edit(op).await?;
            }
            Ok(())
        }
        op => s.edit(op).await,
    }
}

pub struct DrawFields<'a> {
    pub name: Option<&'a str>,
    pub amount: Option<&'a str>,
    pub due: Option<&'a str>,
    pub every: Option<&'a str>,
    pub once: bool,
    pub until: Option<&'a str>,
    pub from: Option<&'a str>,
    pub note: Option<&'a str>,
}

fn day(text: &str) -> Result<String, Failure> {
    chrono::NaiveDate::parse_from_str(text, "%Y-%m-%d")
        .map(|d| d.format("%Y-%m-%d").to_string())
        .map_err(|_| Failure::Usage(format!("\"{text}\" is not a date like 2027-01-15")))
}

fn draw_record(
    v: &ledger_app::views::LedgerView,
    f: &DrawFields<'_>,
) -> Result<Map<String, Value>, Failure> {
    let mut r = Map::new();
    if let Some(name) = f.name {
        r.insert("name".into(), json!(name));
    }
    if let Some(value) = f.amount {
        r.insert("amount".into(), json!(amount(value)?));
    }
    if let Some(due) = f.due {
        r.insert("drawDate".into(), json!(day(due)?));
    }
    if f.once {
        r.insert("recurring".into(), json!(false));
    } else if let Some(every) = f.every {
        r.insert("recurring".into(), json!(true));
        r.insert("interval".into(), json!(every));
    }
    if let Some(until) = f.until {
        let end = if until.eq_ignore_ascii_case("none") {
            String::new()
        } else {
            day(until)?
        };
        r.insert("endDate".into(), json!(end));
    }
    if let Some(from) = f.from {
        let id = if from.eq_ignore_ascii_case("none") {
            String::new()
        } else {
            find(&v.accounts, from, "account", |a| &a.id, |a| &a.name)?
                .id
                .clone()
        };
        r.insert("accountId".into(), json!(id));
    }
    if let Some(note) = f.note {
        r.insert("notes".into(), json!(note));
    }
    Ok(r)
}

pub async fn draw_add(s: &Session, line: &str, f: DrawFields<'_>) -> Outcome {
    let v = s.view().await?;
    let l = find(&v.budget, line, "budget line", |b| &b.id, |b| &b.name)?;
    let mut record = draw_record(&v, &f)?;
    if !f.once && f.every.is_none() {
        record.insert("recurring".into(), json!(true));
        record.insert("interval".into(), json!("monthly"));
    }
    if f.from.is_none() {
        record.insert("accountId".into(), json!(l.account_id));
    }
    s.edit(json!({ "op": "draw-set", "budgetId": l.id, "id": "", "record": record }))
        .await
}

pub async fn draw_set(s: &Session, line: &str, draw: &str, f: DrawFields<'_>) -> Outcome {
    let v = s.view().await?;
    let l = find(&v.budget, line, "budget line", |b| &b.id, |b| &b.name)?;
    let d = find(&l.planned, draw, "planned draw", |d| &d.id, |d| &d.name)?;
    let record = draw_record(&v, &f)?;
    if record.is_empty() {
        return Err(Failure::Usage("nothing to change".into()));
    }
    s.edit(json!({ "op": "draw-set", "budgetId": l.id, "id": d.id, "record": record }))
        .await
}

pub async fn draw_delete(s: &Session, line: &str, draw: &str) -> Outcome {
    let v = s.view().await?;
    let l = find(&v.budget, line, "budget line", |b| &b.id, |b| &b.name)?;
    let d = find(&l.planned, draw, "planned draw", |d| &d.id, |d| &d.name)?;
    s.edit(json!({ "op": "draw-delete", "budgetId": l.id, "id": d.id }))
        .await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn amounts_are_taken_as_typed_or_refused() {
        assert_eq!(amount("$1,234.56").unwrap(), "1234.56");
        assert_eq!(amount("-12").unwrap(), "-12");
        assert!(amount("twelve").is_err());
        assert!(amount("NaN").is_err());
        assert!(amount("1e3").is_err());
        assert!(amount("1.").is_err());
        assert_eq!(amount("0.5").unwrap(), "0.5");
    }
}
