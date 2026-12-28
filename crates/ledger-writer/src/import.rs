//! Reading a ledger written by something else.
//!
//! The document this app stores is the same shape the prototype wrote, so an
//! import is not a translation — it is a validation pass. Every record goes
//! through the same cleaning a hand edit gets, so anything malformed is caught
//! here rather than on the first screen that tries to add it up.

use crate::{WriteError, clean};
use ledger_domain::Ledger;

/// What an import would do, shown before it is allowed to do it.
#[derive(Clone, Debug, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportReport {
    pub accounts: usize,
    pub income: usize,
    pub budget: usize,
    pub buckets: usize,
    pub holdings: usize,
    pub goals: usize,
    #[serde(default)]
    pub wishes: usize,
    pub templates: usize,
    pub reconciliations: usize,
    /// Rows that could not be cleaned, named so they can be chased in the
    /// source rather than silently vanishing.
    pub skipped: Vec<String>,
    /// Top-level keys this build does not model. Carried through untouched.
    pub carried: Vec<String>,
}

impl ImportReport {
    pub fn records(&self) -> usize {
        self.accounts
            + self.income
            + self.budget
            + self.buckets
            + self.holdings
            + self.goals
            + self.wishes
            + self.templates
            + self.reconciliations
    }
}

pub struct Imported {
    pub ledger: Ledger,
    pub report: ImportReport,
}

/// How many bad rows are named before the list is cut.
const MAX_SKIPPED: usize = 20;

/// Parse and validate a document. One unusable row is skipped and reported;
/// only a document that cannot be read at all is an error, because failing a
/// 200-record import over a single bad row helps nobody.
pub fn read(raw: &[u8]) -> Result<Imported, WriteError> {
    if raw.is_empty() {
        return Err(WriteError::Refused("that file is empty".into()));
    }
    let mut ledger = Ledger::from_bytes(raw).map_err(|e| {
        WriteError::Refused(format!("that file is not a ledger this app can read: {e}"))
    })?;

    let mut report = ImportReport {
        holdings: ledger.investments.len(),
        goals: ledger.goals.len(),
        templates: ledger.templates.len(),
        reconciliations: ledger.reconciliations.len(),
        carried: ledger.unknown.keys().cloned().collect(),
        ..Default::default()
    };

    let mut skipped: Vec<String> = Vec::new();

    let accounts = std::mem::take(&mut ledger.accounts);
    for record in accounts {
        let id = record.id.clone();
        let label = describe("account", &record.name, &id);
        match clean::account(record, &id) {
            Ok(clean) => ledger.accounts.push(clean),
            Err(e) => skipped.push(format!("{label}: {e}")),
        }
    }

    let income = std::mem::take(&mut ledger.income);
    for record in income {
        let id = record.id.clone();
        let label = describe("income stream", &record.name, &id);
        match clean::income(record, &id) {
            Ok(clean) => ledger.income.push(clean),
            Err(e) => skipped.push(format!("{label}: {e}")),
        }
    }

    let budget = std::mem::take(&mut ledger.budget);
    for record in budget {
        let id = record.id.clone();
        let label = describe("budget line", &record.name, &id);
        match clean::budget(record, &id) {
            Ok(clean) => ledger.budget.push(clean),
            Err(e) => skipped.push(format!("{label}: {e}")),
        }
    }

    let buckets = std::mem::take(&mut ledger.buckets);
    for record in buckets {
        let id = record.id.clone();
        let label = describe("savings bucket", &record.name, &id);
        match clean::bucket(record, &id) {
            Ok(clean) => ledger.buckets.push(clean),
            Err(e) => skipped.push(format!("{label}: {e}")),
        }
    }

    // The rest get the same cleaning a hand edit gets too: a holding's
    // quantity and price are what every worth is multiplied from.
    let holdings = std::mem::take(&mut ledger.investments);
    for record in holdings {
        let id = record.id.clone();
        let label = describe("holding", &record.name, &id);
        match clean::holding(record, &id) {
            Ok(clean) => ledger.investments.push(clean),
            Err(e) => skipped.push(format!("{label}: {e}")),
        }
    }

    let goals = std::mem::take(&mut ledger.goals);
    for record in goals {
        let id = record.id.clone();
        let label = describe("goal", &record.name, &id);
        match clean::goal(record, &id) {
            Ok(clean) => ledger.goals.push(clean),
            Err(e) => skipped.push(format!("{label}: {e}")),
        }
    }

    let wishes = std::mem::take(&mut ledger.wishes);
    for record in wishes {
        let id = record.id.clone();
        let label = describe("wish", &record.name, &id);
        match clean::wish(record, &id) {
            Ok(clean) => ledger.wishes.push(clean),
            Err(e) => skipped.push(format!("{label}: {e}")),
        }
    }

    let templates = std::mem::take(&mut ledger.templates);
    for record in templates {
        let id = record.id.clone();
        let label = describe("template", &record.name, &id);
        match clean::template(record, &id) {
            Ok(clean) => ledger.templates.push(clean),
            Err(e) => skipped.push(format!("{label}: {e}")),
        }
    }

    let reconciliations = std::mem::take(&mut ledger.reconciliations);
    for record in reconciliations {
        let id = record.id.clone();
        let label = describe("statement", &record.card, &id);
        match clean::reconciliation(record, &id, true) {
            Ok(clean) => ledger.reconciliations.push(clean),
            Err(e) => skipped.push(format!("{label}: {e}")),
        }
    }

    report.accounts = ledger.accounts.len();
    report.holdings = ledger.investments.len();
    report.goals = ledger.goals.len();
    report.wishes = ledger.wishes.len();
    report.templates = ledger.templates.len();
    report.reconciliations = ledger.reconciliations.len();
    report.income = ledger.income.len();
    report.budget = ledger.budget.len();
    report.buckets = ledger.buckets.len();
    report.skipped = skipped.into_iter().take(MAX_SKIPPED).collect();

    if report.records() == 0 {
        return Err(WriteError::Refused(
            "that file holds no records this app understands".into(),
        ));
    }

    Ok(Imported { ledger, report })
}

fn describe(kind: &str, name: &str, id: &str) -> String {
    if name.trim().is_empty() {
        // By characters: an id from a file is not always ASCII, and cutting
        // inside a character would panic.
        let short: String = id.chars().take(8).collect();
        format!("an unnamed {kind} ({short})")
    } else {
        format!("{kind} \"{name}\"")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ledger_domain::Money;

    fn document(body: &str) -> Vec<u8> {
        body.as_bytes().to_vec()
    }

    #[test]
    fn an_empty_file_is_refused_by_name() {
        let refused = read(b"");
        assert!(matches!(refused, Err(WriteError::Refused(_))));
    }

    #[test]
    fn something_that_is_not_a_ledger_is_refused() {
        assert!(read(b"not json at all").is_err());
        assert!(read(document("{\"accounts\":[]}").as_slice()).is_err());
    }

    #[test]
    fn a_real_looking_document_imports_with_counts() {
        let raw = document(
            r#"{
              "v": 2,
              "accounts": [{ "id": "a", "name": "Checking", "type": "checking", "total": 100 }],
              "buckets": [{ "id": "b", "name": "Emergency", "currentTotal": 50 }],
              "budget": [{ "id": "c", "name": "Rent", "monthlyAmount": 1200 }]
            }"#,
        );
        let out = read(&raw).expect("imported");
        assert_eq!(out.report.accounts, 1);
        assert_eq!(out.report.buckets, 1);
        assert_eq!(out.report.budget, 1);
        assert_eq!(out.report.records(), 3);
        assert!(out.report.skipped.is_empty());
    }

    #[test]
    fn one_bad_row_is_skipped_and_named_rather_than_failing_the_import() {
        // Failing 200 records over a single unnamed row helps nobody, but
        // dropping it silently is worse.
        let raw = document(
            r#"{
              "accounts": [
                { "id": "a", "name": "Checking", "type": "checking" },
                { "id": "b", "name": "", "type": "checking" }
              ]
            }"#,
        );
        let out = read(&raw).expect("imported");
        assert_eq!(out.report.accounts, 1);
        assert_eq!(out.report.skipped.len(), 1);
        assert!(out.report.skipped[0].contains("unnamed account"));
    }

    #[test]
    fn an_unnamed_row_with_a_non_ascii_id_is_named_not_a_crash() {
        // Cut at byte 8 this id falls inside a character, which panicked.
        let raw = document(
            r#"{
              "accounts": [
                { "id": "a", "name": "Checking", "type": "checking" },
                { "id": "abcdefgé-rest", "name": "", "type": "checking" }
              ]
            }"#,
        );
        let out = read(&raw).expect("imported");
        assert!(
            out.report.skipped[0].contains("(abcdefgé)"),
            "{:?}",
            out.report.skipped
        );
    }

    #[test]
    fn holdings_and_the_other_collections_are_cleaned_like_hand_edits() {
        let raw = document(
            r#"{
              "accounts": [{ "id": "a", "name": "Brokerage", "type": "investment" }],
              "investments": [
                { "id": "h", "name": "A fund", "accountId": "a", "quantity": -5,
                  "costBasis": 100, "avgCost": 999 }
              ],
              "goals": [{ "id": "g", "name": "" }]
            }"#,
        );
        let out = read(&raw).expect("imported");
        let fund = &out.ledger.investments[0];
        // A negative quantity is none, and average cost is derived, not taken.
        assert_eq!(fund.quantity, Money::ZERO);
        assert_eq!(fund.avg_cost, Money::ZERO);
        assert_eq!(out.report.goals, 0, "an unnamed goal is skipped");
        assert!(
            out.report
                .skipped
                .iter()
                .any(|s| s.contains("unnamed goal"))
        );
    }

    #[test]
    fn imported_amounts_are_normalised_to_cents() {
        let raw = document(
            r#"{ "buckets": [{ "id": "b", "name": "Emergency", "currentTotal": 10.005 }] }"#,
        );
        let out = read(&raw).expect("imported");
        assert_eq!(
            out.ledger.buckets[0].current_total,
            Money::from(10) + Money::new("0.01".parse().unwrap())
        );
    }

    #[test]
    fn an_overdrawn_bucket_stays_overdrawn_on_the_way_in() {
        // Only a settle told to let a bucket go negative writes one, and its
        // undo needs the debt to still be there. Raising it to zero here
        // would forgive it silently.
        let raw =
            document(r#"{ "buckets": [{ "id": "b", "name": "Emergency", "currentTotal": -40 }] }"#);
        let out = read(&raw).expect("imported");
        assert_eq!(out.ledger.buckets[0].current_total, Money::from(-40));
    }

    #[test]
    fn a_collection_this_build_does_not_model_is_carried_and_reported() {
        let raw = document(
            r#"{
              "buckets": [{ "id": "b", "name": "Emergency" }],
              "dashboard": { "widgets": [1, 2] }
            }"#,
        );
        let out = read(&raw).expect("imported");
        assert!(out.report.carried.contains(&"dashboard".to_string()));
        // And it survives being written back out.
        let round = String::from_utf8(out.ledger.to_bytes().unwrap()).unwrap();
        assert!(round.contains("dashboard"));
    }

    #[test]
    fn ids_are_kept_so_references_between_records_still_resolve() {
        let raw = document(
            r#"{
              "accounts": [{ "id": "00000000000000000000000000000001", "name": "Checking" }],
              "income": [{ "id": "00000000000000000000000000000002", "name": "Salary",
                           "accountId": "00000000000000000000000000000001" }]
            }"#,
        );
        let out = read(&raw).expect("imported");
        assert_eq!(out.ledger.income[0].account_id, out.ledger.accounts[0].id);
    }
}
