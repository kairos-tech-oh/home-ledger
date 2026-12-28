//! The only thing that changes a ledger.
//!
//! Every mutation is an [`Op`]. Applying one validates the input, clamps it to
//! the caps, produces an audit entry, and leaves the document changed — or
//! refuses and changes nothing. There is no other write path.
//!
//! Port target: `helper/ledger.py` from the Omarchy plugin, with
//! `tools/check-helper.py` there as the oracle. See `docs/PORT.md`.

pub mod audit;
pub mod bank_csv;
pub mod clean;
mod dashboard;
mod draws;
mod holdings;
pub mod import;
mod layout;
pub mod reconcile;
mod retirement;
mod reviews;
mod styles;
mod templates;
mod themes;
mod types;
pub mod undo;
mod wishes;

pub use layout::IncomeShareIn;
pub use types::TypeList;

use ledger_domain::records::{AuditChange, AuditEntry, caps};
use ledger_domain::text::{NAME_MAX, new_id, plain, valid_id};
use ledger_domain::{Ledger, Lineage, Money, Relation};
use ledger_store::{Document, PendingOp};
use serde::{Deserialize, Serialize};
use serde_json::Value;

#[derive(Debug, thiserror::Error)]
pub enum WriteError {
    /// A rule said no. The message is shown to the person, so it names what to
    /// fix rather than what failed internally.
    #[error("{0}")]
    Refused(String),
    /// The record an op names is not there.
    #[error("{0}")]
    Missing(String),
    #[error("document is not readable: {0}")]
    Corrupt(String),
    /// Valid, but there was nothing to do, so nothing is written or logged.
    #[error("{0}")]
    Unchanged(String),
}

/// Which collection a record op acts on.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Kind {
    Account,
    Income,
    Budget,
    Bucket,
    Holding,
    Goal,
    Wish,
    Template,
}

impl Kind {
    /// What the audit log calls one of these.
    fn label(self) -> &'static str {
        match self {
            Kind::Account => "account",
            Kind::Income => "income stream",
            Kind::Budget => "budget line",
            Kind::Bucket => "savings bucket",
            Kind::Holding => "holding",
            Kind::Goal => "goal",
            Kind::Wish => "wish",
            Kind::Template => "budget template",
        }
    }

    fn limit(self) -> usize {
        match self {
            Kind::Account => caps::ACCOUNTS,
            Kind::Income => caps::INCOME,
            Kind::Budget => caps::BUDGET,
            Kind::Bucket => caps::BUCKETS,
            Kind::Holding => caps::INVESTMENTS,
            Kind::Goal => caps::GOALS,
            Kind::Wish => caps::WISHES,
            Kind::Template => caps::TEMPLATES,
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Adjustment {
    pub id: String,
    pub delta: Money,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Side {
    Buy,
    Sell,
}

/// An edit, named the way the audit log names it. Fields are camelCase, as
/// the interface sends them.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(tag = "op", rename_all = "kebab-case", rename_all_fields = "camelCase")]
pub enum Op {
    /// Create or replace one record. **Merges**: a field the caller leaves out
    /// keeps what is stored, so saving an account from one editor cannot wipe
    /// what another editor set. To clear a field, send it explicitly.
    Set {
        kind: Kind,
        #[serde(default)]
        id: String,
        record: Value,
    },
    Delete {
        kind: Kind,
        id: String,
    },
    /// One atomic list of bucket balance deltas: a contribution, everyone's at
    /// once, the undo of either, or an expense split across buckets.
    BucketAdjust {
        adjustments: Vec<Adjustment>,
        #[serde(default)]
        label: String,
    },
    /// Money put into buckets that also arrived in their accounts, as a
    /// payday's transfer into savings does; negative amounts take it back
    /// out of both, as its undo does. A bucket with no account changes alone.
    BucketDeposit {
        adjustments: Vec<Adjustment>,
        #[serde(default)]
        label: String,
    },
    /// Money spent out of a bucket. The account the bucket is kept in follows
    /// it down. More than the bucket holds is covered as asked, or by the
    /// bucket's own "when short"; with neither the spend is refused.
    BucketSpend {
        id: String,
        amount: Money,
        #[serde(default)]
        label: String,
        #[serde(default)]
        cover: Option<reconcile::Cover>,
    },
    /// Keep each listed bucket in one account, as one edit.
    BucketsLink {
        ids: Vec<String>,
        account_id: String,
    },
    /// Set a bucket's balance by hand, to match a real account.
    BucketTotal {
        id: String,
        amount: Money,
    },
    BucketMove {
        from_id: String,
        to_id: String,
        amount: Money,
    },
    /// What a quote refresh found. One op for the whole sweep, so a slow
    /// network costs one write rather than one per holding.
    PriceHoldings {
        #[serde(default)]
        priced: Vec<Priced>,
        /// Looked up and not answered. The last price is kept and flagged,
        /// because a stale figure is worth more than no figure.
        #[serde(default)]
        stale: Vec<String>,
    },
    /// Buy or sell shares of a holding, re-deriving its average cost.
    Trade {
        id: String,
        side: Side,
        quantity: Money,
        price: Money,
        #[serde(default)]
        notes: String,
    },
    /// An employer account's schedule. Merges like `Set`, one level down.
    RetirementSet {
        id: String,
        record: Value,
    },
    /// Add the months gone by since each automatic top-up last ran. An empty
    /// id means every account.
    RetirementAccrue {
        #[serde(default)]
        id: String,
    },
    /// Start or edit an open statement. Replaces rather than merges: a
    /// statement is edited whole, lines included.
    ReconcileSet {
        #[serde(default)]
        id: String,
        record: Value,
    },
    ReconcileDelete {
        id: String,
    },
    /// Append charges read from a bank export to an open statement.
    ReconcileImport {
        id: String,
        lines: Vec<Value>,
    },
    /// Say who made one charge. The one edit a settled statement takes: who
    /// spent it moves no money, so the settle and its undo are unchanged.
    ReconcileMember {
        id: String,
        line_id: String,
        #[serde(default)]
        member: String,
    },
    /// Pay the statement: draw from buckets and accounts, pay down the card.
    ReconcileSettle {
        id: String,
        /// How to cover a bucket that holds less than this statement takes
        /// from it. A bucket not named here uses its own default, and with
        /// neither the settle is refused before anything moves.
        #[serde(default)]
        cover: Vec<reconcile::Cover>,
    },
    /// Return exactly what the settle moved, and reopen the statement.
    ReconcileUndo {
        id: String,
    },
    /// Replace the live budget with a template's lines.
    TemplateActivate {
        id: String,
        #[serde(default = "yes")]
        keep_current: bool,
    },
    TypeAdd {
        list: TypeList,
        name: String,
    },
    TypeDelete {
        list: TypeList,
        name: String,
    },
    /// Replace the dashboard layout whole.
    DashboardSet {
        dashboard: Value,
    },
    /// The order of the Accounts page's sections; empty for the default.
    AccountOrderSet {
        #[serde(default)]
        order: Vec<String>,
    },
    /// How the household's costs are split between earners; empty to split
    /// them by income again.
    IncomeSplitSet {
        #[serde(default)]
        shares: Vec<IncomeShareIn>,
    },
    /// Add a colour theme, or replace the one with the same id.
    ThemeSet {
        theme: Value,
    },
    ThemeDelete {
        id: String,
    },
    /// Add a style, or replace the one with the same id.
    StyleSet {
        style: Value,
    },
    StyleDelete {
        id: String,
    },
    /// Keep an AI review of the ledger; the oldest goes once there are too many.
    ReviewAdd {
        review: Value,
    },
    ReviewDelete {
        id: String,
    },
    DrawSet {
        budget_id: String,
        #[serde(default)]
        id: String,
        record: Value,
    },
    DrawDelete {
        budget_id: String,
        id: String,
    },
    /// Start saving for a wish: a goal made from it, and the wish off the
    /// list. The goal takes the wish's own id, so a queued edit replayed
    /// makes the same goal, and one wish never makes two.
    WishGoal {
        id: String,
        /// The person's own calendar day, for when it left the list.
        #[serde(default)]
        on: String,
    },
    /// Plan the day a wish is bought: a one-time draw under a budget line,
    /// under the wish's own id, and the wish off the list.
    WishDraw {
        id: String,
        budget_id: String,
        /// The day the money leaves.
        date: String,
        #[serde(default)]
        on: String,
    },
    /// A wish bought. With a bucket named the money is spent out of it, as
    /// `BucketSpend` does; without one no balance changes.
    WishBuy {
        id: String,
        #[serde(default)]
        paid: Option<Money>,
        #[serde(default)]
        bucket_id: String,
        #[serde(default)]
        cover: Option<reconcile::Cover>,
        #[serde(default)]
        on: String,
    },
}

#[derive(Clone, Debug, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Priced {
    pub id: String,
    pub price: Money,
}

/// Who is making changes, stamped on every audit entry.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Attribution {
    /// The install's name for itself.
    pub device: String,
    /// "desktop", "cli" or "mobile".
    pub client: String,
    /// The install's permanent id.
    pub install: String,
    pub version: String,
    /// A script's label for itself, from `--via`.
    pub via: String,
}

/// Applies ops to a document. Holds no state, so it can be shared freely.
#[derive(Default)]
pub struct Writer {
    pub device: String,
    pub by: Attribution,
}

impl Writer {
    /// Named only by device: for tests and tools that are no particular client.
    pub fn new(device: impl Into<String>) -> Self {
        let device = device.into();
        Self {
            by: Attribution {
                device: device.clone(),
                ..Default::default()
            },
            device,
        }
    }

    pub fn attributed(by: Attribution) -> Self {
        Self {
            device: by.device.clone(),
            by,
        }
    }

    /// Apply one op. Returns the audit entry describing what changed.
    ///
    /// Either the document is changed and an entry returned, or an error is
    /// returned and the document is untouched — never half of each.
    pub fn apply(&self, ledger: &mut Ledger, op: &Op) -> Result<AuditEntry, WriteError> {
        let mut entry = match op {
            Op::Set { kind, id, record } => self.set(ledger, *kind, id, record)?,
            Op::Delete { kind, id } => self.delete(ledger, *kind, id)?,
            Op::BucketAdjust { adjustments, label } => self.adjust(ledger, adjustments, label)?,
            Op::BucketDeposit { adjustments, label } => self.deposit(ledger, adjustments, label)?,
            Op::BucketSpend {
                id,
                amount,
                label,
                cover,
            } => self.spend(ledger, id, *amount, label, cover.as_ref())?,
            Op::BucketsLink { ids, account_id } => self.link(ledger, ids, account_id)?,
            Op::BucketTotal { id, amount } => self.bucket_total(ledger, id, *amount)?,
            Op::BucketMove {
                from_id,
                to_id,
                amount,
            } => self.mv(ledger, from_id, to_id, *amount)?,
            Op::PriceHoldings { priced, stale } => self.price(ledger, priced, stale)?,
            Op::Trade {
                id,
                side,
                quantity,
                price,
                notes,
            } => self.trade(ledger, id, *side, *quantity, *price, notes)?,
            Op::RetirementSet { id, record } => self.retirement_set(ledger, id, record)?,
            Op::RetirementAccrue { id } => self.accrue(ledger, id, &this_month())?,
            Op::ReconcileSet { id, record } => self.reconcile_set(ledger, id, record)?,
            Op::ReconcileDelete { id } => self.reconcile_delete(ledger, id)?,
            Op::ReconcileImport { id, lines } => self.reconcile_import(ledger, id, lines)?,
            Op::ReconcileMember {
                id,
                line_id,
                member,
            } => self.reconcile_member(ledger, id, line_id, member)?,
            Op::ReconcileSettle { id, cover } => self.settle(ledger, id, cover)?,
            Op::ReconcileUndo { id } => self.undo(ledger, id)?,
            Op::TemplateActivate { id, keep_current } => {
                self.activate(ledger, id, *keep_current)?
            }
            Op::TypeAdd { list, name } => self.type_add(ledger, *list, name)?,
            Op::TypeDelete { list, name } => self.type_delete(ledger, *list, name)?,
            Op::DashboardSet { dashboard } => self.dashboard_set(ledger, dashboard)?,
            Op::AccountOrderSet { order } => self.account_order_set(ledger, order)?,
            Op::IncomeSplitSet { shares } => self.income_split_set(ledger, shares)?,
            Op::ThemeSet { theme } => self.theme_set(ledger, theme)?,
            Op::ThemeDelete { id } => self.theme_delete(ledger, id)?,
            Op::StyleSet { style } => self.style_set(ledger, style)?,
            Op::StyleDelete { id } => self.style_delete(ledger, id)?,
            Op::ReviewAdd { review } => self.review_add(ledger, review)?,
            Op::ReviewDelete { id } => self.review_delete(ledger, id)?,
            Op::DrawSet {
                budget_id,
                id,
                record,
            } => self.draw_set(ledger, budget_id, id, record)?,
            Op::DrawDelete { budget_id, id } => self.draw_delete(ledger, budget_id, id)?,
            Op::WishGoal { id, on } => self.wish_goal(ledger, id, on)?,
            Op::WishDraw {
                id,
                budget_id,
                date,
                on,
            } => self.wish_draw(ledger, id, budget_id, date, on)?,
            Op::WishBuy {
                id,
                paid,
                bucket_id,
                cover,
                on,
            } => self.wish_buy(ledger, id, *paid, bucket_id, cover.as_ref(), on)?,
        };
        // A line kept as a share of income follows the income, whichever
        // edit moved it, and the history says so.
        for change in percent_lines(ledger) {
            if entry.changes.len() < caps::CHANGES {
                entry.changes.push(change);
            }
        }
        // Whatever moved a bucket moved its account with it, and the history
        // says so.
        for change in bucket_balances(ledger) {
            if entry.changes.len() < caps::CHANGES {
                entry.changes.push(change);
            }
        }
        // Sealed last, so the fingerprint is of the record as everything
        // above left it.
        entry.undo = entry
            .undo
            .take()
            .or_else(|| undo::of_money(op))
            .and_then(|u| undo::seal(ledger, &entry.op, u));
        Ok(entry)
    }

    /// Finish an audit entry: give it an identity, a time and an author.
    fn finish(&self, mut entry: AuditEntry, op: &str) -> AuditEntry {
        entry.id = new_id();
        entry.op = op.into();
        entry.actor = self.device.clone();
        entry.client = self.by.client.clone();
        entry.install = self.by.install.clone();
        entry.version = self.by.version.clone();
        entry.via = self.by.via.clone();
        entry.at = now_iso();
        entry
    }

    // --------------------------------------------------------------- set

    fn set(
        &self,
        ledger: &mut Ledger,
        kind: Kind,
        id: &str,
        supplied: &Value,
    ) -> Result<AuditEntry, WriteError> {
        if !supplied.is_object() {
            return Err(WriteError::Refused(format!(
                "{} is not an object",
                kind.label()
            )));
        }
        let wanted = valid_id(id);
        let names = audit::name_index(ledger);

        // Read the stored record as JSON, merge what was supplied over it, and
        // clean the result. Merging here rather than on the typed record is
        // what preserves "a field left out keeps its stored value".
        let existing: Option<Value> = match kind {
            Kind::Account => find_json(&ledger.accounts, &wanted, |a| &a.id),
            Kind::Income => find_json(&ledger.income, &wanted, |a| &a.id),
            Kind::Budget => find_json(&ledger.budget, &wanted, |a| &a.id),
            Kind::Bucket => find_json(&ledger.buckets, &wanted, |a| &a.id),
            Kind::Holding => find_json(&ledger.investments, &wanted, |a| &a.id),
            Kind::Goal => find_json(&ledger.goals, &wanted, |a| &a.id),
            Kind::Wish => find_json(&ledger.wishes, &wanted, |a| &a.id),
            Kind::Template => find_json(&ledger.templates, &wanted, |a| &a.id),
        };

        let merged = match &existing {
            Some(before) => merge(before, supplied),
            None => supplied.clone(),
        };
        // A create keeps an id it is given that nothing has: that is how an
        // edit queued here makes the same record on the source of truth, so
        // the history and its undo name the record that is really there.
        let keep = wanted.as_str();

        let creating = existing.is_none();
        if creating {
            let count = match kind {
                Kind::Account => ledger.accounts.len(),
                Kind::Income => ledger.income.len(),
                Kind::Budget => ledger.budget.len(),
                Kind::Bucket => ledger.buckets.len(),
                Kind::Holding => ledger.investments.len(),
                Kind::Goal => ledger.goals.len(),
                Kind::Wish => ledger.wishes.len(),
                Kind::Template => ledger.templates.len(),
            };
            if count >= kind.limit() {
                return Err(WriteError::Refused(format!(
                    "no room for another {}",
                    kind.label()
                )));
            }
        }

        let (after, name) = match kind {
            Kind::Account => {
                let record = clean::account(from_json(&merged)?, keep)?;
                check_secured_loan(ledger, &record)?;
                if let Some(sum) = bucket_sum(ledger, &record)
                    && record.total != Some(sum)
                {
                    return Err(WriteError::Refused(format!(
                        "{} holds what its buckets hold, {sum}; change the buckets instead",
                        record.name
                    )));
                }
                let name = record.name.clone();
                (store(&mut ledger.accounts, record, |a| &a.id)?, name)
            }
            Kind::Income => {
                let record = clean::income(from_json(&merged)?, keep)?;
                let name = record.name.clone();
                (store(&mut ledger.income, record, |a| &a.id)?, name)
            }
            Kind::Budget => {
                let mut record = clean::budget(from_json(&merged)?, keep)?;
                if let Some(amount) = record.share_of(&ledger.income) {
                    record.monthly_amount = amount;
                }
                let name = record.name.clone();
                (store(&mut ledger.budget, record, |a| &a.id)?, name)
            }
            Kind::Bucket => {
                let record = clean::bucket(from_json(&merged)?, keep)?;
                if !record.cover_bucket_id.is_empty()
                    && (record.cover_bucket_id == record.id
                        || ledger.bucket(&record.cover_bucket_id).is_none())
                {
                    return Err(WriteError::Refused(
                        "choose another bucket to cover this one when it runs short".into(),
                    ));
                }
                let name = record.name.clone();
                (store(&mut ledger.buckets, record, |a| &a.id)?, name)
            }
            Kind::Holding => {
                let record = clean::holding(from_json(&merged)?, keep)?;
                let name = record.name.clone();
                (store(&mut ledger.investments, record, |a| &a.id)?, name)
            }
            Kind::Goal => {
                let record = clean::goal(from_json(&merged)?, keep)?;
                let name = record.name.clone();
                (store(&mut ledger.goals, record, |a| &a.id)?, name)
            }
            Kind::Wish => {
                let record = wishes::prepare(from_json(&merged)?, keep)?;
                let name = record.name.clone();
                (store(&mut ledger.wishes, record, |a| &a.id)?, name)
            }
            Kind::Template => {
                let record = clean::template(from_json(&merged)?, keep)?;
                let name = record.name.clone();
                (store(&mut ledger.templates, record, |a| &a.id)?, name)
            }
        };

        let changes = audit::diff_fields(existing.as_ref(), &after, &names);
        let stored_id = after
            .get("id")
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string();
        let undo = match &existing {
            None => undo::of_create(kind, &stored_id),
            Some(before) => undo::of_update(kind, &stored_id, before, &after),
        };
        Ok(self.finish(
            AuditEntry {
                action: if creating { "Create" } else { "Update" }.into(),
                subject: kind.label().into(),
                name,
                changes,
                undo: Some(undo),
                ..Default::default()
            },
            if creating { "create" } else { "update" },
        ))
    }

    // ------------------------------------------------------------ delete

    fn delete(&self, ledger: &mut Ledger, kind: Kind, id: &str) -> Result<AuditEntry, WriteError> {
        let wanted = valid_id(id);
        if kind == Kind::Bucket {
            bucket_can_go(ledger, &wanted)?;
        }
        let before = undo::record(ledger, kind, &wanted);
        let gone = match kind {
            Kind::Account => take(&mut ledger.accounts, &wanted, |a| &a.id).map(|a| a.name),
            Kind::Income => take(&mut ledger.income, &wanted, |a| &a.id).map(|a| a.name),
            Kind::Budget => take(&mut ledger.budget, &wanted, |a| &a.id).map(|a| a.name),
            Kind::Bucket => take(&mut ledger.buckets, &wanted, |a| &a.id).map(|a| a.name),
            Kind::Holding => take(&mut ledger.investments, &wanted, |a| &a.id).map(|a| a.name),
            Kind::Goal => take(&mut ledger.goals, &wanted, |a| &a.id).map(|a| a.name),
            Kind::Wish => take(&mut ledger.wishes, &wanted, |a| &a.id).map(|a| a.name),
            Kind::Template => take(&mut ledger.templates, &wanted, |a| &a.id).map(|a| a.name),
        };
        let Some(name) = gone else {
            return Err(WriteError::Missing(format!("no such {}", kind.label())));
        };

        unlink(ledger, kind, &wanted);

        Ok(self.finish(
            AuditEntry {
                action: "Delete".into(),
                subject: kind.label().into(),
                name,
                undo: before.map(|record| undo::of_delete(kind, &wanted, record)),
                ..Default::default()
            },
            "delete",
        ))
    }

    // ------------------------------------------------------------ buckets

    fn adjust(
        &self,
        ledger: &mut Ledger,
        adjustments: &[Adjustment],
        label: &str,
    ) -> Result<AuditEntry, WriteError> {
        if adjustments.is_empty() || adjustments.len() > caps::BUCKETS {
            return Err(WriteError::Refused(
                "adjustments must be a non-empty list".into(),
            ));
        }

        // Resolve every target before moving anything: the whole list applies
        // or none of it does.
        let mut targets = Vec::with_capacity(adjustments.len());
        let mut seen: Vec<String> = Vec::new();
        for row in adjustments {
            let id = valid_id(&row.id);
            let Some(index) = ledger.buckets.iter().position(|b| b.id == id) else {
                return Err(WriteError::Missing("no such bucket".into()));
            };
            if seen.contains(&id) {
                return Err(WriteError::Refused(
                    "the same bucket twice in one adjustment".into(),
                ));
            }
            seen.push(id);
            targets.push((index, row.delta));
        }

        let mut changes = Vec::new();
        let mut net = Money::ZERO;
        for (index, delta) in targets {
            let bucket = &mut ledger.buckets[index];
            let before = bucket.current_total;
            // Never below zero, and never lower than a bucket already overdrawn
            // by a settle: money added fills it back up, and nothing can be
            // spent from it until it is above zero again.
            let floor = if before.is_negative() {
                before
            } else {
                Money::ZERO
            };
            let after = (before + delta).max(floor);
            bucket.current_total = after;
            net += after - before;
            if changes.len() < caps::CHANGES {
                changes.push(AuditChange {
                    field: bucket.name.clone(),
                    from: before.to_string(),
                    to: after.to_string(),
                });
            }
        }

        let named = plain(label, NAME_MAX);
        let count = adjustments.len();
        Ok(self.finish(
            AuditEntry {
                action: if net.is_negative() { "Remove" } else { "Add" }.into(),
                subject: "savings".into(),
                name: if named.is_empty() {
                    format!("{count} bucket{}", if count == 1 { "" } else { "s" })
                } else {
                    named
                },
                amount: Some(net),
                changes,
                ..Default::default()
            },
            "bucket-adjust",
        ))
    }

    /// A payday's transfer into savings, or its undo. The buckets move as an
    /// adjustment does, and each account they are kept in follows them.
    fn deposit(
        &self,
        ledger: &mut Ledger,
        adjustments: &[Adjustment],
        label: &str,
    ) -> Result<AuditEntry, WriteError> {
        let mut entry = self.adjust(ledger, adjustments, label)?;
        entry.op = "bucket-deposit".into();
        Ok(entry)
    }

    /// Prices are written where they are found and flagged where they are not.
    /// A holding priced by hand is never touched, whatever was sent for it.
    fn price(
        &self,
        ledger: &mut Ledger,
        priced: &[Priced],
        stale: &[String],
    ) -> Result<AuditEntry, WriteError> {
        let mut changes = Vec::new();
        let mut done = 0usize;
        let mut flagged = 0usize;

        for found in priced {
            let wanted = valid_id(&found.id);
            let Some(holding) = ledger
                .investments
                .iter_mut()
                .find(|h| h.id == wanted && !h.fixed_price)
            else {
                continue;
            };
            let was = Money::new(ledger_domain::money::product(
                holding.price.unwrap_or(holding.avg_cost).inner(),
                holding.quantity.inner(),
            ));
            holding.price = Some(Money::price(found.price.inner()));
            holding.price_at = now_iso();
            holding.price_stale = false;
            let now = Money::new(ledger_domain::money::product(
                holding.price.unwrap_or_default().inner(),
                holding.quantity.inner(),
            ));
            done += 1;
            if was != now && changes.len() < caps::CHANGES {
                changes.push(AuditChange {
                    field: holding.name.clone(),
                    from: was.to_string(),
                    to: now.to_string(),
                });
            }
        }

        for id in stale {
            let wanted = valid_id(id);
            if let Some(holding) = ledger
                .investments
                .iter_mut()
                .find(|h| h.id == wanted && !h.fixed_price)
            {
                holding.price_stale = true;
                flagged += 1;
            }
        }

        if done == 0 && flagged == 0 {
            return Err(WriteError::Refused("no holding to price".into()));
        }

        Ok(self.finish(
            AuditEntry {
                action: "Quote".into(),
                subject: "prices".into(),
                name: format!("{done} priced, {flagged} left stale"),
                changes,
                ..Default::default()
            },
            "price-holdings",
        ))
    }

    fn bucket_total(
        &self,
        ledger: &mut Ledger,
        id: &str,
        amount: Money,
    ) -> Result<AuditEntry, WriteError> {
        let wanted = valid_id(id);
        let Some(bucket) = ledger.buckets.iter_mut().find(|b| b.id == wanted) else {
            return Err(WriteError::Missing("no such bucket".into()));
        };
        let was = bucket.current_total;
        bucket.current_total = Money::new(amount.inner()).floor_at_zero();
        let now = bucket.current_total;

        Ok(self.finish(
            AuditEntry {
                action: "Manual".into(),
                subject: "savings bucket".into(),
                name: bucket.name.clone(),
                amount: Some(now - was),
                changes: vec![AuditChange {
                    field: "balance".into(),
                    from: was.to_string(),
                    to: now.to_string(),
                }],
                ..Default::default()
            },
            "bucket-total",
        ))
    }

    fn mv(
        &self,
        ledger: &mut Ledger,
        from_id: &str,
        to_id: &str,
        amount: Money,
    ) -> Result<AuditEntry, WriteError> {
        let amount = Money::new(amount.inner());
        if amount <= Money::ZERO {
            return Err(WriteError::Refused(
                "the amount to move must be positive".into(),
            ));
        }
        let from = valid_id(from_id);
        let to = valid_id(to_id);
        let (Some(source), Some(target)) = (
            ledger.buckets.iter().position(|b| b.id == from),
            ledger.buckets.iter().position(|b| b.id == to),
        ) else {
            return Err(WriteError::Missing("no such bucket".into()));
        };
        if source == target {
            return Err(WriteError::Refused("that is the same bucket".into()));
        }
        if ledger.buckets[source].locked {
            return Err(WriteError::Refused(format!(
                "{} is locked, so funds cannot be moved out of it",
                ledger.buckets[source].name
            )));
        }
        if ledger.buckets[source].current_total < amount {
            return Err(WriteError::Refused(format!(
                "{} does not hold that much",
                ledger.buckets[source].name
            )));
        }

        // Between buckets kept in two different accounts, the accounts follow
        // their buckets, so the money moves between them too.
        let from_before = ledger.buckets[source].current_total;
        let to_before = ledger.buckets[target].current_total;
        ledger.buckets[source].current_total = from_before - amount;
        ledger.buckets[target].current_total = to_before + amount;

        let name = format!(
            "{} → {}",
            ledger.buckets[source].name, ledger.buckets[target].name
        );
        let changes = vec![
            AuditChange {
                field: ledger.buckets[source].name.clone(),
                from: from_before.to_string(),
                to: ledger.buckets[source].current_total.to_string(),
            },
            AuditChange {
                field: ledger.buckets[target].name.clone(),
                from: to_before.to_string(),
                to: ledger.buckets[target].current_total.to_string(),
            },
        ];

        Ok(self.finish(
            AuditEntry {
                action: "Move".into(),
                subject: "savings".into(),
                name,
                amount: Some(amount),
                changes,
                ..Default::default()
            },
            "bucket-move",
        ))
    }

    fn spend(
        &self,
        ledger: &mut Ledger,
        id: &str,
        amount: Money,
        label: &str,
        cover: Option<&reconcile::Cover>,
    ) -> Result<AuditEntry, WriteError> {
        let amount = Money::new(amount.inner().abs());
        if amount.is_zero() {
            return Err(WriteError::Unchanged("nothing spent".into()));
        }
        let wanted = valid_id(id);
        let Some(index) = ledger.buckets.iter().position(|b| b.id == wanted) else {
            return Err(WriteError::Missing("no such bucket".into()));
        };

        // A bucket holding less is covered the way a statement covers it: as
        // asked, or by the bucket's own "when short". Every check runs before
        // anything moves. The accounts follow their buckets.
        let bucket = &ledger.buckets[index];
        let held = bucket.current_total.floor_at_zero();
        let mut moves: Vec<(usize, Money)> = vec![(index, amount)];
        if held < amount {
            let short = amount - held;
            let how = cover
                .map(|c| c.how.as_str())
                .filter(|h| !h.is_empty())
                .unwrap_or(bucket.when_short.as_str());
            match how {
                "bucket" => {
                    let from_id = cover
                        .map(|c| c.from_bucket_id.as_str())
                        .filter(|f| !f.is_empty())
                        .unwrap_or(bucket.cover_bucket_id.as_str());
                    let Some(f) = ledger
                        .buckets
                        .iter()
                        .position(|x| x.id == from_id && x.id != bucket.id)
                    else {
                        return Err(WriteError::Refused(format!(
                            "choose the bucket the other {short} for {} comes from",
                            bucket.name
                        )));
                    };
                    let from = &ledger.buckets[f];
                    if from.locked {
                        return Err(WriteError::Refused(format!(
                            "{} is locked, so it cannot cover {}",
                            from.name, bucket.name
                        )));
                    }
                    if from.current_total.floor_at_zero() < short {
                        return Err(WriteError::Refused(format!(
                            "{} holds {} but would give up {short}",
                            from.name,
                            from.current_total.floor_at_zero()
                        )));
                    }
                    moves = vec![(index, held), (f, short)];
                }
                // The rest was paid from everyday money, not from savings.
                "everyday" => moves = vec![(index, held)],
                "negative" => {}
                _ => {
                    return Err(WriteError::Refused(format!(
                        "{} holds {held} but this spends {amount}; choose where the other {short} comes from",
                        bucket.name
                    )));
                }
            }
        }

        let mut changes = Vec::new();
        for (b, out) in moves {
            if out.is_zero() {
                continue;
            }
            let bucket = &mut ledger.buckets[b];
            let before = bucket.current_total;
            bucket.current_total = before - out;
            changes.push(AuditChange {
                field: bucket.name.clone(),
                from: before.to_string(),
                to: bucket.current_total.to_string(),
            });
        }
        let named = plain(label, NAME_MAX);
        let name = if named.is_empty() {
            format!("Spent from {}", ledger.buckets[index].name)
        } else {
            named
        };

        Ok(self.finish(
            AuditEntry {
                action: "Spend".into(),
                subject: "savings".into(),
                name,
                amount: Some(-amount),
                changes,
                ..Default::default()
            },
            "bucket-spend",
        ))
    }

    fn link(
        &self,
        ledger: &mut Ledger,
        ids: &[String],
        account_id: &str,
    ) -> Result<AuditEntry, WriteError> {
        let account = valid_id(account_id);
        let Some(target) = ledger.accounts.iter().find(|a| a.id == account) else {
            return Err(WriteError::Missing("no such account".into()));
        };
        // A bucket is money put aside, so it lives where money is held: not
        // on a card or a loan, and not in a home or a car.
        if !holds_money(target) {
            return Err(WriteError::Refused(format!(
                "{} is a {} account, which holds no money to keep a bucket in",
                target.name, target.kind
            )));
        }
        let name = target.name.clone();
        let mut changes = Vec::new();
        let mut linked = 0;
        for id in ids.iter().take(caps::BUCKETS) {
            let wanted = valid_id(id);
            let Some(bucket) = ledger.buckets.iter_mut().find(|b| b.id == wanted) else {
                return Err(WriteError::Missing("no such bucket".into()));
            };
            if bucket.linked_account_id == account {
                continue;
            }
            bucket.linked_account_id = account.clone();
            linked += 1;
            if changes.len() < caps::CHANGES {
                changes.push(AuditChange {
                    field: bucket.name.clone(),
                    from: String::new(),
                    to: name.clone(),
                });
            }
        }
        if linked == 0 {
            return Err(WriteError::Unchanged("already kept there".into()));
        }
        Ok(self.finish(
            AuditEntry {
                action: "Link".into(),
                subject: "savings".into(),
                name: format!(
                    "{linked} bucket{} to {name}",
                    if linked == 1 { "" } else { "s" }
                ),
                changes,
                ..Default::default()
            },
            "buckets-link",
        ))
    }
}

/// Whether a bucket's money can be kept in this account.
/// Whether an account holds cash that buckets can be kept in: not a debt,
/// and not a property or vehicle.
pub fn holds_money(account: &ledger_domain::records::Account) -> bool {
    !account.is_liability() && !account.can_secure_a_loan()
}

/// What an account holds when buckets are kept in it: the cash in those
/// buckets, and nothing else. `None` for an account whose balance is typed.
/// Holdings and Roth contributions credited to a bucket are not counted;
/// they sit in other accounts.
pub fn bucket_sum(ledger: &Ledger, account: &ledger_domain::records::Account) -> Option<Money> {
    if account.id.is_empty() || !holds_money(account) {
        return None;
    }
    let mut kept = ledger
        .buckets
        .iter()
        .filter(|b| b.linked_account_id == account.id)
        .peekable();
    kept.peek()?;
    Some(kept.map(|b| b.current_total).sum())
}

/// Set every account that keeps buckets to the cash in them, and say which
/// moved. The buckets are the record; the account follows.
pub fn bucket_balances(ledger: &mut Ledger) -> Vec<AuditChange> {
    let sums: Vec<(usize, Money)> = ledger
        .accounts
        .iter()
        .enumerate()
        .filter_map(|(i, a)| bucket_sum(ledger, a).map(|sum| (i, sum)))
        .collect();
    let mut changes = Vec::new();
    for (i, sum) in sums {
        let account = &mut ledger.accounts[i];
        if account.total == Some(sum) {
            continue;
        }
        changes.push(AuditChange {
            field: account.name.clone(),
            from: account.total.map(|m| m.to_string()).unwrap_or_default(),
            to: sum.to_string(),
        });
        account.total = Some(sum);
    }
    changes
}

/// Bring every budget line kept as a share of income to what that share now
/// comes to. Returns what changed, for the audit entry.
pub fn percent_lines(ledger: &mut Ledger) -> Vec<AuditChange> {
    let mut changes = Vec::new();
    for item in ledger.budget.iter_mut() {
        let Some(amount) = item.share_of(&ledger.income) else {
            continue;
        };
        if item.monthly_amount == amount {
            continue;
        }
        changes.push(AuditChange {
            field: item.name.clone(),
            from: item.monthly_amount.to_string(),
            to: amount.to_string(),
        });
        item.monthly_amount = amount;
    }
    changes
}

// ------------------------------------------------------------------ helpers

/// Parse a document the way every screen and replay should see it: with card
/// balances brought in line with their open statements, and each account that
/// keeps buckets holding what its buckets hold.
pub fn read(bytes: &[u8]) -> Result<Ledger, serde_json::Error> {
    let mut ledger = Ledger::from_bytes(bytes)?;
    reconcile::card_balances(&mut ledger);
    // Income edited by a client that does not keep percent lines.
    percent_lines(&mut ledger);
    bucket_balances(&mut ledger);
    Ok(ledger)
}

fn yes() -> bool {
    true
}

/// The current `yyyy-mm`, in UTC: `time` will not read a local offset from a
/// threaded process. A top-up can land a few hours early or late, never twice.
pub fn this_month() -> String {
    let now = time::OffsetDateTime::now_utc();
    format!("{:04}-{:02}", now.year(), u8::from(now.month()))
}

/// Today in UTC, for an edit that did not say the person's own day.
pub(crate) fn today() -> String {
    now_iso()[..10].to_string()
}

/// UTC, to the second. Audit entries are ordered and read by people; a
/// sub-second timestamp would add noise and no information.
pub fn now_iso() -> String {
    const SHAPE: &[time::format_description::FormatItem<'_>] =
        time::macros::format_description!("[year]-[month]-[day]T[hour]:[minute]:[second]Z");
    time::OffsetDateTime::now_utc()
        .format(SHAPE)
        .unwrap_or_default()
}

fn find_json<T: Serialize>(rows: &[T], id: &str, key: impl Fn(&T) -> &String) -> Option<Value> {
    if id.is_empty() {
        return None;
    }
    rows.iter()
        .find(|row| key(row) == id)
        .and_then(|row| serde_json::to_value(row).ok())
}

fn from_json<T: for<'de> Deserialize<'de>>(value: &Value) -> Result<T, WriteError> {
    serde_json::from_value(value.clone()).map_err(|e| WriteError::Refused(e.to_string()))
}

/// Shallow merge, matching the prototype: a key the caller supplied replaces
/// the stored one outright, including a list.
fn merge(before: &Value, supplied: &Value) -> Value {
    let (Some(base), Some(over)) = (before.as_object(), supplied.as_object()) else {
        return supplied.clone();
    };
    let mut out = base.clone();
    for (key, value) in over {
        out.insert(key.clone(), value.clone());
    }
    Value::Object(out)
}

/// Put the record where it belongs, replacing one with the same id. Returns
/// the stored record as JSON, for the audit diff.
fn store<T: Serialize>(
    rows: &mut Vec<T>,
    record: T,
    key: impl Fn(&T) -> &String,
) -> Result<Value, WriteError> {
    let as_json = serde_json::to_value(&record).map_err(|e| WriteError::Corrupt(e.to_string()))?;
    match rows.iter().position(|row| key(row) == key(&record)) {
        Some(index) => rows[index] = record,
        None => rows.push(record),
    }
    Ok(as_json)
}

fn take<T>(rows: &mut Vec<T>, id: &str, key: impl Fn(&T) -> &String) -> Option<T> {
    if id.is_empty() {
        return None;
    }
    rows.iter()
        .position(|row| key(row) == id)
        .map(|index| rows.remove(index))
}

/// A property or vehicle may name one loan or HELOC that exists, and that no
/// other property or vehicle already names; otherwise the equity it shows
/// would count one loan twice.
fn check_secured_loan(ledger: &Ledger, record: &ledger_domain::Account) -> Result<(), WriteError> {
    let wanted = &record.loan_account_id;
    if wanted.is_empty() {
        return Ok(());
    }
    match ledger.account(wanted) {
        Some(loan) if loan.can_be_secured() && loan.id != record.id => {}
        _ => {
            return Err(WriteError::Refused(
                "choose a loan or HELOC account for this to secure".into(),
            ));
        }
    }
    if let Some(other) = ledger
        .accounts
        .iter()
        .find(|a| a.id != record.id && &a.loan_account_id == wanted)
    {
        return Err(WriteError::Refused(format!(
            "that loan is already secured against {}",
            other.name
        )));
    }
    Ok(())
}

/// A bucket goes only when it is empty and nothing open is waiting on it. An
/// account that keeps buckets holds exactly the cash in them, so deleting one
/// with money in it would take that money out of its account unrecorded, and
/// an open statement charging it could no longer be settled.
fn bucket_can_go(ledger: &Ledger, id: &str) -> Result<(), WriteError> {
    let Some(bucket) = ledger.bucket(id) else {
        return Ok(());
    };
    if !bucket.current_total.is_zero() {
        return Err(WriteError::Refused(format!(
            "{} still holds ${}; spend it or move it to another bucket first",
            bucket.name, bucket.current_total
        )));
    }
    if let Some(open) = ledger
        .reconciliations
        .iter()
        .find(|r| r.status == "open" && r.lines.iter().any(|l| l.bucket_id == id))
    {
        return Err(WriteError::Refused(format!(
            "{} has charges on the open statement {}; give them another bucket first",
            bucket.name,
            reconcile::title(open)
        )));
    }
    Ok(())
}

/// Clear references to a record that has just been deleted, so nothing points
/// at an id that is no longer there.
fn unlink(ledger: &mut Ledger, kind: Kind, id: &str) {
    // The dashboard layout is not modelled here, but its widgets name
    // accounts, buckets and goals, and must not point at one that is gone.
    if matches!(kind, Kind::Account | Kind::Bucket | Kind::Goal)
        && let Some(widgets) = ledger
            .unknown
            .get_mut("dashboard")
            .and_then(|d| d.get_mut("widgets"))
            .and_then(Value::as_array_mut)
    {
        for widget in widgets.iter_mut() {
            if let Some(refs) = widget.get_mut("refs").and_then(Value::as_array_mut) {
                refs.retain(|r| r.as_str() != Some(id));
            }
        }
    }
    match kind {
        Kind::Account => {
            for account in ledger.accounts.iter_mut() {
                if account.loan_account_id == id {
                    account.loan_account_id.clear();
                }
            }
            for stream in ledger.income.iter_mut() {
                if stream.account_id == id {
                    stream.account_id.clear();
                }
            }
            for item in ledger.budget.iter_mut() {
                if item.account_id == id {
                    item.account_id.clear();
                }
                for expense in item.expenses.iter_mut() {
                    if expense.account_id == id {
                        expense.account_id.clear();
                    }
                }
            }
            for bucket in ledger.buckets.iter_mut() {
                if bucket.linked_account_id == id {
                    bucket.linked_account_id.clear();
                }
            }
            for holding in ledger.investments.iter_mut() {
                if holding.account_id == id {
                    holding.account_id.clear();
                }
            }
        }
        Kind::Bucket => {
            for item in ledger.budget.iter_mut() {
                if item.bucket_id == id {
                    item.bucket_id.clear();
                }
            }
            for holding in ledger.investments.iter_mut() {
                if holding.bucket_id == id {
                    holding.bucket_id.clear();
                }
            }
            for goal in ledger.goals.iter_mut() {
                if goal.bucket_id == id {
                    goal.bucket_id.clear();
                }
            }
            for wish in ledger.wishes.iter_mut() {
                if wish.bucket_id == id {
                    wish.bucket_id.clear();
                }
            }
            // A bucket that was covered by this one goes back to asking.
            for bucket in ledger.buckets.iter_mut() {
                if bucket.cover_bucket_id == id {
                    bucket.cover_bucket_id.clear();
                    bucket.when_short.clear();
                }
            }
            for account in ledger.accounts.iter_mut() {
                account
                    .contribution_allocations
                    .retain(|a| a.bucket_id != id);
            }
        }
        // A share of streams that are all gone would read as a share of all
        // income, so such a line keeps the amount it last came to instead.
        Kind::Income => {
            for item in ledger.budget.iter_mut() {
                if item.income_ids.iter().any(|i| i == id) {
                    item.income_ids.retain(|i| i != id);
                    if item.income_ids.is_empty() {
                        item.percent = None;
                    }
                }
            }
        }
        Kind::Budget | Kind::Holding | Kind::Goal | Kind::Wish | Kind::Template => {}
    }
}

/// What the store engine needs from something that understands the document:
/// replay a queued outbox onto it, stamp its lineage, and place two copies
/// against each other.
impl Document for Writer {
    fn replay(&self, document: Option<&[u8]>, ops: &[PendingOp]) -> Result<Vec<u8>, String> {
        let mut ledger = match document {
            Some(bytes) => read(bytes).map_err(|e| e.to_string())?,
            None => Ledger::default(),
        };
        for pending in ops {
            let op: Op = serde_json::from_value(pending.op.clone()).map_err(|e| e.to_string())?;
            self.apply(&mut ledger, &op).map_err(|e| e.to_string())?;
        }
        ledger.to_bytes().map_err(|e| e.to_string())
    }

    fn stamp(&self, document: &[u8], writer: &str) -> Result<Vec<u8>, String> {
        let mut ledger = Ledger::from_bytes(document).map_err(|e| e.to_string())?;
        // A document with no lineage is starting one here rather than being
        // given a history it never had.
        ledger.lineage = Some(match &ledger.lineage {
            Some(previous) => previous.next(writer),
            None => Lineage::start(writer),
        });
        ledger.updated_at = now_iso();
        ledger.updated_by = self.device.clone();
        ledger.to_bytes().map_err(|e| e.to_string())
    }

    fn relation(&self, ours: &[u8], theirs: &[u8]) -> Relation {
        let ours = Ledger::from_bytes(ours).ok();
        let theirs = Ledger::from_bytes(theirs).ok();
        ledger_domain::lineage::compare(
            ours.as_ref().and_then(|l| l.lineage.as_ref()),
            theirs.as_ref().and_then(|l| l.lineage.as_ref()),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn writer() -> Writer {
        Writer::new("test")
    }

    fn make(ledger: &mut Ledger, kind: Kind, record: Value) -> String {
        writer()
            .apply(
                ledger,
                &Op::Set {
                    kind,
                    id: String::new(),
                    record,
                },
            )
            .expect("created");
        match kind {
            Kind::Account => ledger.accounts.last().unwrap().id.clone(),
            Kind::Income => ledger.income.last().unwrap().id.clone(),
            Kind::Budget => ledger.budget.last().unwrap().id.clone(),
            Kind::Bucket => ledger.buckets.last().unwrap().id.clone(),
            Kind::Holding => ledger.investments.last().unwrap().id.clone(),
            Kind::Goal => ledger.goals.last().unwrap().id.clone(),
            Kind::Wish => ledger.wishes.last().unwrap().id.clone(),
            Kind::Template => ledger.templates.last().unwrap().id.clone(),
        }
    }

    fn bucket_with(ledger: &mut Ledger, name: &str, total: i64) -> String {
        make(
            ledger,
            Kind::Bucket,
            json!({ "name": name, "currentTotal": total }),
        )
    }

    // ------------------------------------------------------------- set

    #[test]
    fn creating_a_record_gives_it_an_id_and_logs_a_create() {
        let mut ledger = Ledger::default();
        let entry = writer()
            .apply(
                &mut ledger,
                &Op::Set {
                    kind: Kind::Account,
                    id: String::new(),
                    record: json!({ "name": "Checking", "type": "checking", "total": 100 }),
                },
            )
            .expect("created");

        assert_eq!(ledger.accounts.len(), 1);
        assert_eq!(entry.action, "Create");
        assert_eq!(entry.name, "Checking");
        assert_eq!(valid_id(&ledger.accounts[0].id).len(), 32);
    }

    #[test]
    fn a_goal_keeps_a_real_date_and_drops_one_that_does_not_exist() {
        let mut ledger = Ledger::default();
        let id = make(
            &mut ledger,
            Kind::Goal,
            json!({ "name": "Roof", "targetAmount": 9000, "targetDate": "2028-06-30" }),
        );
        assert_eq!(ledger.goals[0].target_date, "2028-06-30");

        for bad in ["2028-02-30", "June 2028", "2028-6-30"] {
            writer()
                .apply(
                    &mut ledger,
                    &Op::Set {
                        kind: Kind::Goal,
                        id: id.clone(),
                        record: json!({ "targetDate": bad }),
                    },
                )
                .expect("a bad date is cleaned, not refused");
            assert_eq!(ledger.goals[0].target_date, "", "{bad}");
        }
        // No date is no field, so a document from before dates reads back as it was.
        let stored = serde_json::to_value(&ledger.goals[0]).unwrap();
        assert!(stored.get("targetDate").is_none());
    }

    #[test]
    fn a_field_left_out_of_an_update_keeps_what_was_stored() {
        // The rule that matters most: saving an account from one editor must
        // not erase what another editor set on it.
        let mut ledger = Ledger::default();
        let id = make(
            &mut ledger,
            Kind::Account,
            json!({
                "name": "Roth", "type": "retirement-roth",
                "total": 5000, "institution": "Vanguard", "contributionsAmount": 1200
            }),
        );

        writer()
            .apply(
                &mut ledger,
                &Op::Set {
                    kind: Kind::Account,
                    id: id.clone(),
                    record: json!({ "total": 6000 }),
                },
            )
            .expect("updated");

        let account = ledger.account(&id).unwrap();
        assert_eq!(account.total, Some(Money::from(6000)));
        assert_eq!(account.institution, "Vanguard", "institution was wiped");
        assert_eq!(
            account.contributions_amount,
            Some(Money::from(1200)),
            "contributions were wiped"
        );
        assert_eq!(account.name, "Roth");
    }

    #[test]
    fn a_field_can_be_cleared_by_sending_it_explicitly() {
        let mut ledger = Ledger::default();
        let id = make(
            &mut ledger,
            Kind::Account,
            json!({
                "name": "Checking", "type": "checking", "institution": "Chase"
            }),
        );

        writer()
            .apply(
                &mut ledger,
                &Op::Set {
                    kind: Kind::Account,
                    id: id.clone(),
                    record: json!({ "institution": "" }),
                },
            )
            .expect("updated");

        assert_eq!(ledger.account(&id).unwrap().institution, "");
    }

    #[test]
    fn an_update_keeps_the_id_rather_than_adding_a_second_record() {
        let mut ledger = Ledger::default();
        let id = make(&mut ledger, Kind::Bucket, json!({ "name": "Emergency" }));
        writer()
            .apply(
                &mut ledger,
                &Op::Set {
                    kind: Kind::Bucket,
                    id: id.clone(),
                    record: json!({ "name": "Emergency fund" }),
                },
            )
            .expect("updated");

        assert_eq!(ledger.buckets.len(), 1);
        assert_eq!(ledger.buckets[0].id, id);
        assert_eq!(ledger.buckets[0].name, "Emergency fund");
    }

    #[test]
    fn a_record_with_no_name_is_refused_and_nothing_is_stored() {
        let mut ledger = Ledger::default();
        let refused = writer().apply(
            &mut ledger,
            &Op::Set {
                kind: Kind::Account,
                id: String::new(),
                record: json!({ "type": "checking", "total": 100 }),
            },
        );

        assert!(matches!(refused, Err(WriteError::Refused(_))));
        assert!(
            ledger.accounts.is_empty(),
            "a refused write left something behind"
        );
    }

    #[test]
    fn a_credit_limit_is_dropped_when_the_type_is_not_a_card() {
        let mut ledger = Ledger::default();
        let id = make(
            &mut ledger,
            Kind::Account,
            json!({
                "name": "Card", "type": "credit", "availableCredit": 4000
            }),
        );
        assert!(ledger.account(&id).unwrap().available_credit.is_some());

        writer()
            .apply(
                &mut ledger,
                &Op::Set {
                    kind: Kind::Account,
                    id: id.clone(),
                    record: json!({ "type": "checking" }),
                },
            )
            .expect("updated");

        assert!(
            ledger.account(&id).unwrap().available_credit.is_none(),
            "a stale credit limit survived a type change"
        );
    }

    #[test]
    fn allocating_more_contributions_than_are_recorded_is_refused() {
        let mut ledger = Ledger::default();
        let bucket = bucket_with(&mut ledger, "Emergency", 0);
        let refused = writer().apply(
            &mut ledger,
            &Op::Set {
                kind: Kind::Account,
                id: String::new(),
                record: json!({
                    "name": "Roth", "type": "retirement-roth", "contributionsAmount": 100,
                    "contributionAllocations": [ { "bucketId": bucket, "amount": 500 } ]
                }),
            },
        );
        assert!(matches!(refused, Err(WriteError::Refused(_))));
    }

    // ---------------------------------------------------------- delete

    #[test]
    fn deleting_an_account_clears_what_pointed_at_it() {
        let mut ledger = Ledger::default();
        let account = make(&mut ledger, Kind::Account, json!({ "name": "Checking" }));
        make(
            &mut ledger,
            Kind::Income,
            json!({ "name": "Salary", "accountId": account }),
        );
        make(
            &mut ledger,
            Kind::Budget,
            json!({ "name": "Rent", "accountId": account }),
        );

        writer()
            .apply(
                &mut ledger,
                &Op::Delete {
                    kind: Kind::Account,
                    id: account,
                },
            )
            .expect("deleted");

        assert!(ledger.accounts.is_empty());
        assert_eq!(
            ledger.income[0].account_id, "",
            "income still points at a deleted account"
        );
        assert_eq!(
            ledger.budget[0].account_id, "",
            "budget still points at a deleted account"
        );
    }

    #[test]
    fn deleting_something_that_is_not_there_is_reported_not_ignored() {
        let mut ledger = Ledger::default();
        let missing = writer().apply(
            &mut ledger,
            &Op::Delete {
                kind: Kind::Bucket,
                id: new_id(),
            },
        );
        assert!(matches!(missing, Err(WriteError::Missing(_))));
    }

    // --------------------------------------------------------- buckets

    #[test]
    fn an_adjustment_moves_every_balance_and_reports_the_net() {
        let mut ledger = Ledger::default();
        let a = bucket_with(&mut ledger, "Emergency", 100);
        let b = bucket_with(&mut ledger, "Car", 50);

        let entry = writer()
            .apply(
                &mut ledger,
                &Op::BucketAdjust {
                    adjustments: vec![
                        Adjustment {
                            id: a,
                            delta: Money::from(25),
                        },
                        Adjustment {
                            id: b,
                            delta: Money::from(-10),
                        },
                    ],
                    label: "payday".into(),
                },
            )
            .expect("adjusted");

        assert_eq!(ledger.buckets[0].current_total, Money::from(125));
        assert_eq!(ledger.buckets[1].current_total, Money::from(40));
        assert_eq!(entry.amount, Some(Money::from(15)));
        assert_eq!(entry.action, "Add");
        assert_eq!(entry.name, "payday");
    }

    #[test]
    fn an_adjustment_naming_a_missing_bucket_moves_nothing() {
        // Resolved up front on purpose: a partial application would leave one
        // bucket credited and the other not.
        let mut ledger = Ledger::default();
        let a = bucket_with(&mut ledger, "Emergency", 100);

        let refused = writer().apply(
            &mut ledger,
            &Op::BucketAdjust {
                adjustments: vec![
                    Adjustment {
                        id: a,
                        delta: Money::from(25),
                    },
                    Adjustment {
                        id: new_id(),
                        delta: Money::from(25),
                    },
                ],
                label: String::new(),
            },
        );

        assert!(matches!(refused, Err(WriteError::Missing(_))));
        assert_eq!(
            ledger.buckets[0].current_total,
            Money::from(100),
            "a balance moved anyway"
        );
    }

    #[test]
    fn the_same_bucket_twice_in_one_adjustment_is_refused() {
        let mut ledger = Ledger::default();
        let a = bucket_with(&mut ledger, "Emergency", 100);
        let refused = writer().apply(
            &mut ledger,
            &Op::BucketAdjust {
                adjustments: vec![
                    Adjustment {
                        id: a.clone(),
                        delta: Money::from(25),
                    },
                    Adjustment {
                        id: a,
                        delta: Money::from(25),
                    },
                ],
                label: String::new(),
            },
        );
        assert!(matches!(refused, Err(WriteError::Refused(_))));
    }

    #[test]
    fn a_bucket_cannot_be_driven_negative() {
        let mut ledger = Ledger::default();
        let a = bucket_with(&mut ledger, "Emergency", 30);
        writer()
            .apply(
                &mut ledger,
                &Op::BucketAdjust {
                    adjustments: vec![Adjustment {
                        id: a,
                        delta: Money::from(-100),
                    }],
                    label: String::new(),
                },
            )
            .expect("adjusted");
        assert_eq!(ledger.buckets[0].current_total, Money::ZERO);
    }

    #[test]
    fn moving_funds_leaves_the_total_unchanged() {
        let mut ledger = Ledger::default();
        let a = bucket_with(&mut ledger, "Emergency", 100);
        let b = bucket_with(&mut ledger, "Car", 50);

        writer()
            .apply(
                &mut ledger,
                &Op::BucketMove {
                    from_id: a,
                    to_id: b,
                    amount: Money::from(30),
                },
            )
            .expect("moved");

        assert_eq!(ledger.buckets[0].current_total, Money::from(70));
        assert_eq!(ledger.buckets[1].current_total, Money::from(80));
    }

    #[test]
    fn funds_cannot_be_moved_out_of_a_locked_bucket() {
        let mut ledger = Ledger::default();
        let a = make(
            &mut ledger,
            Kind::Bucket,
            json!({ "name": "Retirement", "currentTotal": 500, "locked": true }),
        );
        let b = bucket_with(&mut ledger, "Car", 0);

        let refused = writer().apply(
            &mut ledger,
            &Op::BucketMove {
                from_id: a,
                to_id: b,
                amount: Money::from(100),
            },
        );

        assert!(matches!(refused, Err(WriteError::Refused(_))));
        assert_eq!(ledger.buckets[0].current_total, Money::from(500));
        assert_eq!(ledger.buckets[1].current_total, Money::ZERO);
    }

    #[test]
    fn a_bucket_cannot_pay_out_more_than_it_holds() {
        let mut ledger = Ledger::default();
        let a = bucket_with(&mut ledger, "Emergency", 20);
        let b = bucket_with(&mut ledger, "Car", 0);
        let refused = writer().apply(
            &mut ledger,
            &Op::BucketMove {
                from_id: a,
                to_id: b,
                amount: Money::from(100),
            },
        );
        assert!(matches!(refused, Err(WriteError::Refused(_))));
        assert_eq!(ledger.buckets[0].current_total, Money::from(20));
    }

    #[test]
    fn ops_read_the_field_names_the_interface_sends() {
        // Fields were snake_case, so the UI's `fromId` never parsed and every
        // bucket move was refused before it reached the writer.
        let from = new_id();
        let op: Op = serde_json::from_value(json!({
            "op": "bucket-move", "fromId": from, "toId": new_id(), "amount": "5"
        }))
        .expect("the interface's bucket move parses");
        assert!(matches!(op, Op::BucketMove { from_id, .. } if from_id == from));

        let op: Op = serde_json::from_value(json!({
            "op": "trade", "id": new_id(), "side": "sell", "quantity": 1, "price": 2
        }))
        .expect("a trade parses");
        assert!(matches!(
            op,
            Op::Trade {
                side: Side::Sell,
                ..
            }
        ));
    }

    #[test]
    fn moving_to_the_same_bucket_is_refused() {
        let mut ledger = Ledger::default();
        let a = bucket_with(&mut ledger, "Emergency", 100);
        let refused = writer().apply(
            &mut ledger,
            &Op::BucketMove {
                from_id: a.clone(),
                to_id: a,
                amount: Money::from(10),
            },
        );
        assert!(matches!(refused, Err(WriteError::Refused(_))));
    }

    // ----------------------------------------------------- spend and link

    fn account_with(ledger: &mut Ledger, name: &str, kind: &str, total: i64) -> String {
        make(
            ledger,
            Kind::Account,
            json!({ "name": name, "type": kind, "total": total }),
        )
    }

    fn total_of(ledger: &Ledger, id: &str) -> Money {
        ledger.account(id).unwrap().total.unwrap()
    }

    fn link(ledger: &mut Ledger, buckets: &[&str], account: &str) -> AuditEntry {
        writer()
            .apply(
                ledger,
                &Op::BucketsLink {
                    ids: buckets.iter().map(|b| b.to_string()).collect(),
                    account_id: account.into(),
                },
            )
            .unwrap()
    }

    fn spend(ledger: &mut Ledger, bucket: &str, amount: Money) -> Result<AuditEntry, WriteError> {
        writer().apply(
            ledger,
            &Op::BucketSpend {
                id: bucket.into(),
                amount,
                label: "Mortgage Payment".into(),
                cover: None,
            },
        )
    }

    fn bucket_mut<'a>(ledger: &'a mut Ledger, id: &str) -> &'a mut ledger_domain::records::Bucket {
        ledger.buckets.iter_mut().find(|x| x.id == id).unwrap()
    }

    fn cash(ledger: &Ledger, id: &str) -> Money {
        ledger.bucket(id).unwrap().current_total
    }

    #[test]
    fn an_account_with_buckets_holds_what_they_hold() {
        let mut ledger = Ledger::default();
        let fidelity = account_with(&mut ledger, "Fidelity Savings", "savings", 28608);
        let mortgage = bucket_with(&mut ledger, "Mortgage", 1896);
        let japan = bucket_with(&mut ledger, "Japan", 104);
        let entry = link(&mut ledger, &[&mortgage, &japan], &fidelity);
        assert_eq!(total_of(&ledger, &fidelity), Money::from(2000));
        assert!(
            entry
                .changes
                .iter()
                .any(|c| c.field == "Fidelity Savings" && c.to == "2000.00"),
            "the history says the account moved: {:?}",
            entry.changes
        );

        // Typing another balance is refused; saving the same one is not.
        let typed = writer().apply(
            &mut ledger,
            &Op::Set {
                kind: Kind::Account,
                id: fidelity.clone(),
                record: json!({ "total": 5000 }),
            },
        );
        assert!(matches!(typed, Err(WriteError::Refused(_))));
        writer()
            .apply(
                &mut ledger,
                &Op::Set {
                    kind: Kind::Account,
                    id: fidelity.clone(),
                    record: json!({ "total": 2000, "notes": "joint" }),
                },
            )
            .unwrap();

        // Read back from bytes, a stale stored figure gives way too.
        ledger.accounts[0].total = Some(Money::from(1));
        let read = read(&ledger.to_bytes().unwrap()).unwrap();
        assert_eq!(total_of(&read, &fidelity), Money::from(2000));
    }

    #[test]
    fn an_account_with_no_buckets_keeps_its_typed_balance() {
        let mut ledger = Ledger::default();
        let chase = account_with(&mut ledger, "Chase Joint", "checking", 1255);
        let loose = bucket_with(&mut ledger, "Loose", 100);
        spend(&mut ledger, &loose, Money::from(30)).unwrap();
        assert_eq!(total_of(&ledger, &chase), Money::from(1255));
        writer()
            .apply(
                &mut ledger,
                &Op::Set {
                    kind: Kind::Account,
                    id: chase.clone(),
                    record: json!({ "total": 900 }),
                },
            )
            .unwrap();
        assert_eq!(total_of(&ledger, &chase), Money::from(900));
        assert!(matches!(
            spend(&mut ledger, &loose, Money::ZERO),
            Err(WriteError::Unchanged(_))
        ));
    }

    #[test]
    fn a_spend_leaves_the_bucket_and_its_account_together() {
        let mut ledger = Ledger::default();
        let fidelity = account_with(&mut ledger, "Fidelity Savings", "savings", 0);
        let mortgage = bucket_with(&mut ledger, "Mortgage", 1896);
        link(&mut ledger, &[&mortgage], &fidelity);

        let paid = Money::new(rust_decimal::Decimal::new(175161, 2));
        let entry = spend(&mut ledger, &mortgage, paid).unwrap();
        assert_eq!(entry.action, "Spend");
        assert_eq!(entry.name, "Mortgage Payment");
        assert_eq!(entry.amount, Some(-paid));
        assert_eq!(cash(&ledger, &mortgage).to_string(), "144.39");
        assert_eq!(total_of(&ledger, &fidelity).to_string(), "144.39");
        assert_eq!(entry.changes.len(), 2, "the bucket and the account");
        assert_eq!(entry.changes[1].field, "Fidelity Savings");
    }

    #[test]
    fn a_short_spend_is_covered_as_the_bucket_says() {
        let mut ledger = Ledger::default();
        let fidelity = account_with(&mut ledger, "Fidelity Savings", "savings", 0);
        let small = bucket_with(&mut ledger, "Small", 40);
        let big = bucket_with(&mut ledger, "Emergency", 500);
        link(&mut ledger, &[&small, &big], &fidelity);

        // With no rule and nothing asked, nothing moves.
        let Err(WriteError::Refused(why)) = spend(&mut ledger, &small, Money::from(100)) else {
            panic!("a short spend with no cover went through");
        };
        assert!(why.contains("the other 60"), "{why}");
        assert_eq!(cash(&ledger, &small), Money::from(40));
        assert_eq!(total_of(&ledger, &fidelity), Money::from(540));

        // The bucket's own rule: the rest from the designated bucket.
        bucket_mut(&mut ledger, &small).when_short = "bucket".into();
        bucket_mut(&mut ledger, &small).cover_bucket_id = big.clone();
        let entry = spend(&mut ledger, &small, Money::from(100)).unwrap();
        assert_eq!(cash(&ledger, &small), Money::ZERO);
        assert_eq!(cash(&ledger, &big), Money::from(440));
        assert_eq!(total_of(&ledger, &fidelity), Money::from(440));
        assert_eq!(entry.amount, Some(Money::from(-100)));

        // Asked at the time, over the rule: let it go negative.
        let negative = reconcile::Cover {
            how: "negative".into(),
            ..Default::default()
        };
        writer()
            .apply(
                &mut ledger,
                &Op::BucketSpend {
                    id: small.clone(),
                    amount: Money::from(25),
                    label: String::new(),
                    cover: Some(negative),
                },
            )
            .unwrap();
        assert_eq!(cash(&ledger, &small), Money::from(-25));
        assert_eq!(total_of(&ledger, &fidelity), Money::from(415));

        // Paid from everyday money: only what the bucket held leaves savings.
        bucket_mut(&mut ledger, &big).when_short = "everyday".into();
        spend(&mut ledger, &big, Money::from(1000)).unwrap();
        assert_eq!(cash(&ledger, &big), Money::ZERO);
        assert_eq!(total_of(&ledger, &fidelity), Money::from(-25));
    }

    #[test]
    fn a_cover_bucket_that_is_locked_or_too_small_refuses() {
        let mut ledger = Ledger::default();
        let fidelity = account_with(&mut ledger, "Fidelity Savings", "savings", 0);
        let small = bucket_with(&mut ledger, "Small", 10);
        let cover = bucket_with(&mut ledger, "Cover", 30);
        link(&mut ledger, &[&small, &cover], &fidelity);
        bucket_mut(&mut ledger, &small).when_short = "bucket".into();
        bucket_mut(&mut ledger, &small).cover_bucket_id = cover.clone();

        assert!(matches!(
            spend(&mut ledger, &small, Money::from(50)),
            Err(WriteError::Refused(_))
        ));
        bucket_mut(&mut ledger, &cover).locked = true;
        assert!(matches!(
            spend(&mut ledger, &small, Money::from(20)),
            Err(WriteError::Refused(_))
        ));
        assert_eq!(cash(&ledger, &small), Money::from(10));
        assert_eq!(cash(&ledger, &cover), Money::from(30));
        assert_eq!(total_of(&ledger, &fidelity), Money::from(40));
    }

    #[test]
    fn a_bucket_kept_on_a_card_is_not_counted_in_it() {
        let mut ledger = Ledger::default();
        let card = make(
            &mut ledger,
            Kind::Account,
            json!({ "name": "Card", "type": "credit", "total": 200, "availableCredit": 800 }),
        );
        let bucket = bucket_with(&mut ledger, "On card", 50);
        // Not linkable now, but an older client could have linked it.
        let refused = writer().apply(
            &mut ledger,
            &Op::BucketsLink {
                ids: vec![bucket.clone()],
                account_id: card.clone(),
            },
        );
        assert!(matches!(refused, Err(WriteError::Refused(_))));
        bucket_mut(&mut ledger, &bucket).linked_account_id = card.clone();
        spend(&mut ledger, &bucket, Money::from(50)).unwrap();
        let account = ledger.account(&card).unwrap();
        assert_eq!(account.total, Some(Money::from(200)));
        assert_eq!(account.available_credit, Some(Money::from(800)));
    }

    #[test]
    fn an_adjustment_moves_the_account_with_the_bucket() {
        let mut ledger = Ledger::default();
        let fidelity = account_with(&mut ledger, "Fidelity Savings", "savings", 0);
        let bucket = bucket_with(&mut ledger, "Mortgage", 125);
        link(&mut ledger, &[&bucket], &fidelity);
        let adjust = |ledger: &mut Ledger, delta: i64| {
            writer()
                .apply(
                    ledger,
                    &Op::BucketAdjust {
                        adjustments: vec![Adjustment {
                            id: bucket.clone(),
                            delta: Money::from(delta),
                        }],
                        label: "payday".into(),
                    },
                )
                .unwrap()
        };
        adjust(&mut ledger, 875);
        assert_eq!(total_of(&ledger, &fidelity), Money::from(1000));
        adjust(&mut ledger, -875);
        assert_eq!(total_of(&ledger, &fidelity), Money::from(125));
        writer()
            .apply(
                &mut ledger,
                &Op::BucketTotal {
                    id: bucket.clone(),
                    amount: Money::from(300),
                },
            )
            .unwrap();
        assert_eq!(total_of(&ledger, &fidelity), Money::from(300));
    }

    #[test]
    fn a_move_between_accounts_moves_the_money_between_them() {
        let mut ledger = Ledger::default();
        let fidelity = account_with(&mut ledger, "Fidelity Savings", "savings", 0);
        let chase = account_with(&mut ledger, "Chase Joint", "checking", 0);
        let a = bucket_with(&mut ledger, "A", 300);
        let b = bucket_with(&mut ledger, "B", 0);
        let c = bucket_with(&mut ledger, "C", 100);
        link(&mut ledger, &[&a, &b], &fidelity);
        link(&mut ledger, &[&c], &chase);
        let mv = |ledger: &mut Ledger, from: &str, to: &str| {
            writer().apply(
                ledger,
                &Op::BucketMove {
                    from_id: from.into(),
                    to_id: to.into(),
                    amount: Money::from(50),
                },
            )
        };

        let entry = mv(&mut ledger, &a, &b).unwrap();
        assert_eq!(
            total_of(&ledger, &fidelity),
            Money::from(300),
            "one account"
        );
        assert_eq!(entry.changes.len(), 2);
        let entry = mv(&mut ledger, &a, &c).unwrap();
        assert_eq!(total_of(&ledger, &fidelity), Money::from(250));
        assert_eq!(total_of(&ledger, &chase), Money::from(150));
        assert_eq!(entry.changes.len(), 4);
    }

    #[test]
    fn linking_buckets_is_one_edit_naming_each() {
        let mut ledger = Ledger::default();
        let fidelity = account_with(&mut ledger, "Fidelity Savings", "savings", 1000);
        let a = bucket_with(&mut ledger, "A", 1);
        let b = bucket_with(&mut ledger, "B", 1);
        let entry = link(&mut ledger, &[&a, &b], &fidelity);
        assert_eq!(entry.name, "2 buckets to Fidelity Savings");
        assert!(
            ledger
                .buckets
                .iter()
                .all(|x| x.linked_account_id == fidelity)
        );
        let again = writer().apply(
            &mut ledger,
            &Op::BucketsLink {
                ids: vec![a.clone()],
                account_id: fidelity.clone(),
            },
        );
        assert!(matches!(again, Err(WriteError::Unchanged(_))));
        let nowhere = writer().apply(
            &mut ledger,
            &Op::BucketsLink {
                ids: vec![a],
                account_id: "e".repeat(32),
            },
        );
        assert!(matches!(nowhere, Err(WriteError::Missing(_))));
    }

    #[test]
    fn a_spend_reads_from_the_json_the_screens_send() {
        let op: Op = serde_json::from_value(json!({
            "op": "bucket-spend", "id": "a", "amount": "12.50", "label": "x" }))
        .unwrap();
        assert!(matches!(op, Op::BucketSpend { cover: None, .. }));
        let op: Op = serde_json::from_value(json!({
            "op": "bucket-spend", "id": "a", "amount": "12.50",
            "cover": { "how": "bucket", "fromBucketId": "b" } }))
        .unwrap();
        assert!(matches!(op, Op::BucketSpend { cover: Some(_), .. }));
        let op: Op = serde_json::from_value(json!({
            "op": "buckets-link", "ids": ["a"], "accountId": "b" }))
        .unwrap();
        assert!(matches!(op, Op::BucketsLink { .. }));
    }

    fn deposit(ledger: &mut Ledger, rows: &[(&str, i64)]) -> Result<AuditEntry, WriteError> {
        writer().apply(
            ledger,
            &Op::BucketDeposit {
                adjustments: rows
                    .iter()
                    .map(|(id, delta)| Adjustment {
                        id: id.to_string(),
                        delta: Money::from(*delta),
                    })
                    .collect(),
                label: "Alex's payday".into(),
            },
        )
    }

    #[test]
    fn a_payday_puts_the_money_in_the_buckets_and_their_account() {
        let mut ledger = Ledger::default();
        let fidelity = account_with(&mut ledger, "Fidelity Savings", "savings", 0);
        let chase = account_with(&mut ledger, "Chase Joint", "checking", 900);
        let mortgage = bucket_with(&mut ledger, "Mortgage", 100);
        let groceries = bucket_with(&mut ledger, "Groceries", 50);
        let loose = bucket_with(&mut ledger, "Loose", 0);
        link(&mut ledger, &[&mortgage, &groceries], &fidelity);

        let entry = deposit(
            &mut ledger,
            &[(&mortgage, 875), (&groceries, 300), (&loose, 25)],
        )
        .unwrap();
        assert_eq!(entry.op, "bucket-deposit");
        assert_eq!(entry.action, "Add");
        assert_eq!(total_of(&ledger, &fidelity), Money::from(1325));
        assert_eq!(
            total_of(&ledger, &chase),
            Money::from(900),
            "the source is not guessed at"
        );
        assert_eq!(cash(&ledger, &loose), Money::from(25));
        let fidelity_lines = entry
            .changes
            .iter()
            .filter(|c| c.field == "Fidelity Savings")
            .count();
        assert_eq!(fidelity_lines, 1, "one line per account, not per bucket");

        deposit(
            &mut ledger,
            &[(&mortgage, -875), (&groceries, -300), (&loose, -25)],
        )
        .unwrap();
        assert_eq!(total_of(&ledger, &fidelity), Money::from(150));
    }

    #[test]
    fn setting_a_balance_by_hand_records_the_difference() {
        let mut ledger = Ledger::default();
        let a = bucket_with(&mut ledger, "Emergency", 100);
        let entry = writer()
            .apply(
                &mut ledger,
                &Op::BucketTotal {
                    id: a,
                    amount: Money::from(175),
                },
            )
            .expect("set");

        assert_eq!(ledger.buckets[0].current_total, Money::from(175));
        assert_eq!(entry.amount, Some(Money::from(75)));
        assert_eq!(entry.action, "Manual");
    }

    // ----------------------------------------------------------- audit

    #[test]
    fn every_entry_carries_the_device_and_an_id() {
        let mut ledger = Ledger::default();
        let entry = writer()
            .apply(
                &mut ledger,
                &Op::Set {
                    kind: Kind::Bucket,
                    id: String::new(),
                    record: json!({ "name": "Emergency" }),
                },
            )
            .expect("created");
        assert_eq!(entry.actor, "test");
        assert_eq!(valid_id(&entry.id).len(), 32);
    }

    #[test]
    fn every_entry_is_timestamped_to_the_second_in_utc() {
        let mut ledger = Ledger::default();
        let entry = writer()
            .apply(
                &mut ledger,
                &Op::Set {
                    kind: Kind::Bucket,
                    id: String::new(),
                    record: json!({ "name": "Emergency" }),
                },
            )
            .expect("created");
        assert_eq!(
            entry.at.len(),
            20,
            "unexpected timestamp shape: {}",
            entry.at
        );
        assert!(entry.at.ends_with('Z'));
    }

    #[test]
    fn a_queued_op_replays_onto_a_document_someone_else_changed() {
        // What the outbox does after the primary was unreachable: the edit is
        // applied to whatever is there now, not to the copy it was made against.
        let mut theirs = Ledger::default();
        make(&mut theirs, Kind::Bucket, json!({ "name": "Theirs" }));
        let document = theirs.to_bytes().unwrap();

        let queued = PendingOp {
            id: new_id(),
            at: now_iso(),
            device: "laptop".into(),
            op: serde_json::to_value(Op::Set {
                kind: Kind::Bucket,
                id: String::new(),
                record: json!({ "name": "Ours" }),
            })
            .unwrap(),
        };

        let merged = writer()
            .replay(Some(&document), &[queued])
            .expect("replayed");
        let after = Ledger::from_bytes(&merged).unwrap();

        let names: Vec<&str> = after.buckets.iter().map(|b| b.name.as_str()).collect();
        assert_eq!(names, vec!["Theirs", "Ours"], "a replay lost one side");
    }

    #[test]
    fn a_replay_that_breaks_a_rule_fails_rather_than_writing_half_of_it() {
        let mut ledger = Ledger::default();
        let locked = make(
            &mut ledger,
            Kind::Bucket,
            json!({ "name": "Retirement", "currentTotal": 100, "locked": true }),
        );
        let other = bucket_with(&mut ledger, "Car", 0);
        let document = ledger.to_bytes().unwrap();

        let queued = PendingOp {
            id: new_id(),
            at: now_iso(),
            device: "laptop".into(),
            op: serde_json::to_value(Op::BucketMove {
                from_id: locked,
                to_id: other,
                amount: Money::from(50),
            })
            .unwrap(),
        };

        assert!(writer().replay(Some(&document), &[queued]).is_err());
    }

    // --------------------------------------------------------- lineage

    #[test]
    fn a_document_with_no_lineage_starts_one_rather_than_inventing_a_history() {
        let plain = Ledger::default().to_bytes().unwrap();
        let stamped = writer().stamp(&plain, "s3").expect("stamped");
        let doc = Ledger::from_bytes(&stamped).unwrap();

        let lineage = doc.lineage.expect("a lineage was started");
        assert_eq!(lineage.generation, 1);
        assert_eq!(lineage.writer, "s3");
        assert!(lineage.history.is_empty(), "claimed a history it never had");
    }

    #[test]
    fn stamping_again_advances_rather_than_restarting() {
        let w = writer();
        let first = w
            .stamp(&Ledger::default().to_bytes().unwrap(), "s3")
            .unwrap();
        let second = w.stamp(&first, "s3").unwrap();

        let a = Ledger::from_bytes(&first).unwrap().lineage.unwrap();
        let b = Ledger::from_bytes(&second).unwrap().lineage.unwrap();
        assert_eq!(b.generation, 2);
        assert_eq!(b.history[0], a.revision);
    }

    #[test]
    fn a_backup_left_behind_is_recognised_as_safe_to_fast_forward() {
        let w = writer();
        let backup = w
            .stamp(&Ledger::default().to_bytes().unwrap(), "s3")
            .unwrap();
        let truth = w.stamp(&backup, "s3").unwrap();

        assert_eq!(w.relation(&truth, &backup), Relation::Ahead);
        assert_eq!(w.relation(&backup, &truth), Relation::Behind);
    }

    #[test]
    fn two_stores_that_both_moved_on_are_reported_as_forked() {
        // Promotion must never resolve this by itself.
        let w = writer();
        let shared = w
            .stamp(&Ledger::default().to_bytes().unwrap(), "s3")
            .unwrap();
        let ours = w.stamp(&shared, "s3").unwrap();
        let theirs = w.stamp(&shared, "drive").unwrap();

        assert_eq!(w.relation(&ours, &theirs), Relation::Forked);
    }

    #[test]
    fn a_document_from_the_app_this_replaces_cannot_be_placed() {
        let w = writer();
        let stamped = w
            .stamp(&Ledger::default().to_bytes().unwrap(), "s3")
            .unwrap();
        let unstamped = Ledger::default().to_bytes().unwrap();

        assert_eq!(w.relation(&stamped, &unstamped), Relation::TooFarApart);
    }

    #[test]
    fn stamping_leaves_every_record_alone() {
        let mut ledger = Ledger::default();
        make(
            &mut ledger,
            Kind::Bucket,
            json!({ "name": "Emergency", "currentTotal": 100 }),
        );
        let before = ledger.to_bytes().unwrap();

        let after = writer().stamp(&before, "s3").expect("stamped");
        let doc = Ledger::from_bytes(&after).unwrap();

        assert_eq!(doc.buckets.len(), 1);
        assert_eq!(doc.buckets[0].name, "Emergency");
        assert_eq!(doc.buckets[0].current_total, Money::from(100));
    }

    #[test]
    fn an_update_names_a_referenced_bucket_rather_than_its_id() {
        let mut ledger = Ledger::default();
        let bucket = bucket_with(&mut ledger, "Emergency fund", 0);
        let item = make(&mut ledger, Kind::Budget, json!({ "name": "Savings" }));

        let entry = writer()
            .apply(
                &mut ledger,
                &Op::Set {
                    kind: Kind::Budget,
                    id: item,
                    record: json!({ "bucketId": bucket }),
                },
            )
            .expect("updated");

        let change = entry
            .changes
            .iter()
            .find(|c| c.field == "bucketId")
            .expect("named");
        assert_eq!(change.from, "none");
        assert_eq!(change.to, "Emergency fund");
    }

    fn priceable(ledger: &mut Ledger, ticker: &str, fixed: bool) -> String {
        let id = new_id();
        ledger.investments.push(ledger_domain::records::Holding {
            id: id.clone(),
            name: format!("{ticker} holding"),
            ticker: ticker.into(),
            quantity: Money::from(10),
            avg_cost: Money::from(100),
            fixed_price: fixed,
            ..Default::default()
        });
        id
    }

    #[test]
    fn a_holding_priced_by_hand_is_never_overwritten_by_a_quote() {
        let mut ledger = Ledger::default();
        let live = priceable(&mut ledger, "VOO", false);
        let fixed = priceable(&mut ledger, "GOLD", true);

        writer()
            .apply(
                &mut ledger,
                &Op::PriceHoldings {
                    priced: vec![
                        Priced {
                            id: live.clone(),
                            price: Money::from(200),
                        },
                        Priced {
                            id: fixed.clone(),
                            price: Money::from(999),
                        },
                    ],
                    stale: vec![],
                },
            )
            .expect("applies");

        let moved = ledger.investments.iter().find(|h| h.id == live).unwrap();
        let untouched = ledger.investments.iter().find(|h| h.id == fixed).unwrap();
        assert_eq!(moved.price, Some(Money::from(200)));
        assert!(!moved.price_stale);
        assert!(!moved.price_at.is_empty());
        assert_eq!(untouched.price, None);
    }

    #[test]
    fn a_symbol_that_did_not_answer_keeps_its_last_price_and_is_flagged() {
        let mut ledger = Ledger::default();
        let id = priceable(&mut ledger, "VOO", false);
        ledger.investments[0].price = Some(Money::from(150));

        writer()
            .apply(
                &mut ledger,
                &Op::PriceHoldings {
                    priced: vec![],
                    stale: vec![id],
                },
            )
            .expect("applies");

        let held = &ledger.investments[0];
        assert_eq!(held.price, Some(Money::from(150)));
        assert!(held.price_stale);
    }

    #[test]
    fn a_sweep_that_touched_nothing_is_refused_rather_than_logged() {
        let mut ledger = Ledger::default();
        priceable(&mut ledger, "VOO", false);
        assert!(
            writer()
                .apply(
                    &mut ledger,
                    &Op::PriceHoldings {
                        priced: vec![Priced {
                            id: "nosuchholding".into(),
                            price: Money::from(1),
                        }],
                        stale: vec![],
                    },
                )
                .is_err()
        );
    }

    #[test]
    fn an_income_stream_keeps_a_real_payday_and_drops_one_that_does_not_exist() {
        let mut ledger = Ledger::default();
        let id = make(
            &mut ledger,
            Kind::Income,
            json!({ "name": "Salary", "monthlyTotal": 4000, "payDate": "2027-01-08" }),
        );
        assert_eq!(ledger.income[0].pay_date, "2027-01-08");
        writer()
            .apply(
                &mut ledger,
                &Op::Set {
                    kind: Kind::Income,
                    id,
                    record: json!({ "payDate": "2027-02-30" }),
                },
            )
            .expect("a bad date is cleaned, not refused");
        assert_eq!(ledger.income[0].pay_date, "");
        // No payday is no field, so a document from before reads back as it was.
        let stored = serde_json::to_value(&ledger.income[0]).unwrap();
        assert!(stored.get("payDate").is_none());
    }
}

#[cfg(test)]
mod secured_tests {
    use crate::{Kind, Op, Writer};
    use ledger_domain::Ledger;
    use serde_json::{Value, json};

    fn set(ledger: &mut Ledger, id: &str, record: Value) -> Result<String, crate::WriteError> {
        Writer::new("test").apply(
            ledger,
            &Op::Set {
                kind: Kind::Account,
                id: id.into(),
                record,
            },
        )?;
        Ok(if id.is_empty() {
            ledger.accounts.last().unwrap().id.clone()
        } else {
            id.to_string()
        })
    }

    #[test]
    fn a_home_names_the_mortgage_against_it() {
        let mut ledger = Ledger::default();
        let mortgage = set(
            &mut ledger,
            "",
            json!({ "name": "Mortgage", "type": "loan", "total": 195494 }),
        )
        .unwrap();
        let condo = set(
            &mut ledger,
            "",
            json!({ "name": "Condo", "type": "property", "total": 260000, "loanAccountId": mortgage }),
        )
        .unwrap();
        assert_eq!(ledger.account(&condo).unwrap().loan_account_id, mortgage);
        // Value is an asset and the loan a debt: net is the equity.
        let worth = ledger_math::net_worth(&ledger);
        assert_eq!(worth.net, ledger_domain::Money::from(260000 - 195494));
    }

    #[test]
    fn only_a_loan_or_heloc_can_be_named_and_only_once() {
        let mut ledger = Ledger::default();
        let checking = set(
            &mut ledger,
            "",
            json!({ "name": "Checking", "type": "checking" }),
        )
        .unwrap();
        assert!(
            set(
                &mut ledger,
                "",
                json!({ "name": "Condo", "type": "property", "loanAccountId": checking })
            )
            .is_err()
        );
        assert!(
            set(
                &mut ledger,
                "",
                json!({ "name": "Condo", "type": "property", "loanAccountId": "a".repeat(32) })
            )
            .is_err()
        );

        let loan = set(
            &mut ledger,
            "",
            json!({ "name": "Auto Loan", "type": "loan" }),
        )
        .unwrap();
        set(
            &mut ledger,
            "",
            json!({ "name": "Car", "type": "vehicle", "loanAccountId": loan }),
        )
        .unwrap();
        let err = set(
            &mut ledger,
            "",
            json!({ "name": "Second car", "type": "vehicle", "loanAccountId": loan }),
        );
        assert!(err.is_err_and(|e| e.to_string().contains("Car")));
    }

    #[test]
    fn only_a_property_or_vehicle_keeps_a_link() {
        let mut ledger = Ledger::default();
        let loan = set(&mut ledger, "", json!({ "name": "Loan", "type": "loan" })).unwrap();
        let car = set(
            &mut ledger,
            "",
            json!({ "name": "Car", "type": "vehicle", "loanAccountId": loan }),
        )
        .unwrap();
        set(&mut ledger, &car, json!({ "type": "other" })).unwrap();
        assert!(ledger.account(&car).unwrap().loan_account_id.is_empty());
    }

    #[test]
    fn deleting_the_loan_lets_go_of_the_link() {
        let mut ledger = Ledger::default();
        let loan = set(&mut ledger, "", json!({ "name": "Loan", "type": "loan" })).unwrap();
        let car = set(
            &mut ledger,
            "",
            json!({ "name": "Car", "type": "vehicle", "loanAccountId": loan }),
        )
        .unwrap();
        Writer::new("test")
            .apply(
                &mut ledger,
                &Op::Delete {
                    kind: Kind::Account,
                    id: loan,
                },
            )
            .unwrap();
        assert!(ledger.account(&car).unwrap().loan_account_id.is_empty());
    }

    #[test]
    fn an_account_without_a_link_writes_no_link() {
        let mut ledger = Ledger::default();
        set(
            &mut ledger,
            "",
            json!({ "name": "Checking", "type": "checking" }),
        )
        .unwrap();
        let out = String::from_utf8(ledger.to_bytes().unwrap()).unwrap();
        assert!(!out.contains("loanAccountId"));
    }
}

#[cfg(test)]
mod percent_tests {
    use crate::{Kind, Op, Writer, read};
    use ledger_domain::{Ledger, Money};
    use rust_decimal_macros::dec;
    use serde_json::{Value, json};

    fn apply(
        ledger: &mut Ledger,
        op: Op,
    ) -> Result<ledger_domain::records::AuditEntry, crate::WriteError> {
        Writer::new("test").apply(ledger, &op)
    }

    fn set(ledger: &mut Ledger, kind: Kind, id: &str, record: Value) {
        apply(
            ledger,
            Op::Set {
                kind,
                id: id.into(),
                record,
            },
        )
        .expect("applies");
    }

    fn stream(ledger: &mut Ledger, name: &str, monthly: &str) -> String {
        set(
            ledger,
            Kind::Income,
            "",
            json!({ "name": name, "monthlyTotal": monthly }),
        );
        ledger.income.last().unwrap().id.clone()
    }

    fn line(ledger: &mut Ledger, record: Value) -> String {
        set(ledger, Kind::Budget, "", record);
        ledger.budget.last().unwrap().id.clone()
    }

    fn amount_of(ledger: &Ledger, id: &str) -> Money {
        ledger
            .budget
            .iter()
            .find(|b| b.id == id)
            .unwrap()
            .monthly_amount
    }

    #[test]
    fn a_percent_line_takes_its_share_of_all_income() {
        let mut ledger = Ledger::default();
        stream(&mut ledger, "Salary", "4000");
        stream(&mut ledger, "Side work", "1234.56");
        let food = line(&mut ledger, json!({ "name": "Food", "percent": 7 }));
        // 7% of 5,234.56 is 366.4192.
        assert_eq!(amount_of(&ledger, &food).inner(), dec!(366.42));
    }

    #[test]
    fn a_percent_line_naming_streams_takes_only_their_share() {
        let mut ledger = Ledger::default();
        stream(&mut ledger, "Salary", "4000");
        let side = stream(&mut ledger, "Side work", "1234.56");
        let food = line(
            &mut ledger,
            json!({ "name": "Food", "percent": 7, "incomeIds": [side] }),
        );
        // 7% of 1,234.56 is 86.4192.
        assert_eq!(amount_of(&ledger, &food).inner(), dec!(86.42));
    }

    #[test]
    fn a_share_is_rounded_half_away_from_zero() {
        let mut ledger = Ledger::default();
        stream(&mut ledger, "Salary", "1001");
        let gifts = line(&mut ledger, json!({ "name": "Gifts", "percent": "0.5" }));
        // 5.005 exactly: banker's rounding would make it 5.00.
        assert_eq!(amount_of(&ledger, &gifts).inner(), dec!(5.01));
    }

    #[test]
    fn a_percent_line_follows_an_income_edit_and_the_history_says_so() {
        let mut ledger = Ledger::default();
        let salary = stream(&mut ledger, "Salary", "4000");
        let food = line(&mut ledger, json!({ "name": "Food", "percent": 10 }));
        assert_eq!(amount_of(&ledger, &food).inner(), dec!(400));

        let entry = apply(
            &mut ledger,
            Op::Set {
                kind: Kind::Income,
                id: salary,
                record: json!({ "monthlyTotal": "5000" }),
            },
        )
        .unwrap();
        assert_eq!(amount_of(&ledger, &food).inner(), dec!(500));
        assert!(
            entry
                .changes
                .iter()
                .any(|c| c.field == "Food" && c.from == "400.00" && c.to == "500.00"),
            "the income edit's entry records the line it moved: {:?}",
            entry.changes
        );
    }

    #[test]
    fn a_share_over_a_hundred_percent_is_refused_and_changes_nothing() {
        let mut ledger = Ledger::default();
        stream(&mut ledger, "Salary", "4000");
        let before = ledger.to_bytes().unwrap();
        let refused = apply(
            &mut ledger,
            Op::Set {
                kind: Kind::Budget,
                id: String::new(),
                record: json!({ "name": "Food", "percent": 101 }),
            },
        );
        assert!(refused.is_err());
        assert_eq!(ledger.to_bytes().unwrap(), before);
    }

    #[test]
    fn a_line_set_back_to_an_amount_stops_following_income() {
        let mut ledger = Ledger::default();
        let salary = stream(&mut ledger, "Salary", "4000");
        let food = line(&mut ledger, json!({ "name": "Food", "percent": 10 }));
        set(
            &mut ledger,
            Kind::Budget,
            &food,
            json!({ "percent": null, "monthlyAmount": "350" }),
        );
        set(
            &mut ledger,
            Kind::Income,
            &salary,
            json!({ "monthlyTotal": "9000" }),
        );
        assert_eq!(amount_of(&ledger, &food).inner(), dec!(350));
        assert!(ledger.budget[0].income_ids.is_empty());
    }

    #[test]
    fn deleting_the_only_named_stream_keeps_the_line_at_its_last_amount() {
        let mut ledger = Ledger::default();
        stream(&mut ledger, "Salary", "4000");
        let side = stream(&mut ledger, "Side work", "1000");
        let food = line(
            &mut ledger,
            json!({ "name": "Food", "percent": 10, "incomeIds": [side] }),
        );
        apply(
            &mut ledger,
            Op::Delete {
                kind: Kind::Income,
                id: side,
            },
        )
        .unwrap();
        // Not 10% of the salary that is left, which is what an empty list means.
        assert_eq!(amount_of(&ledger, &food).inner(), dec!(100));
        assert_eq!(ledger.budget[0].percent, None);
    }

    #[test]
    fn a_ledger_without_percent_lines_writes_neither_field() {
        let mut ledger = Ledger::default();
        line(
            &mut ledger,
            json!({ "name": "Rent", "monthlyAmount": "1500" }),
        );
        let out = String::from_utf8(ledger.to_bytes().unwrap()).unwrap();
        assert!(!out.contains("percent"));
        assert!(!out.contains("incomeIds"));
    }

    #[test]
    fn reading_brings_a_line_in_line_with_income_another_client_changed() {
        let mut ledger = Ledger::default();
        let salary = stream(&mut ledger, "Salary", "4000");
        line(&mut ledger, json!({ "name": "Food", "percent": 10 }));
        // An older client edits the income and knows nothing of percent lines.
        let mut raw: Value = serde_json::from_slice(&ledger.to_bytes().unwrap()).unwrap();
        for s in raw["income"].as_array_mut().unwrap() {
            if s["id"] == salary.as_str() {
                s["monthlyTotal"] = json!(6000);
            }
        }
        let back = read(&serde_json::to_vec(&raw).unwrap()).unwrap();
        assert_eq!(back.budget[0].monthly_amount.inner(), dec!(600));
    }

    #[test]
    fn a_template_puts_a_percent_line_back_as_a_percent_line() {
        let mut ledger = Ledger::default();
        let salary = stream(&mut ledger, "Salary", "4000");
        line(
            &mut ledger,
            json!({ "name": "Food", "percent": 10, "incomeIds": [salary.clone()] }),
        );
        let template = {
            apply(
                &mut ledger,
                Op::Set {
                    kind: Kind::Template,
                    id: String::new(),
                    record: json!({ "name": "Lean", "items": [] }),
                },
            )
            .unwrap();
            ledger.templates.last().unwrap().id.clone()
        };
        // Switching to the empty template saves the percent line as a template.
        apply(
            &mut ledger,
            Op::TemplateActivate {
                id: template,
                keep_current: true,
            },
        )
        .unwrap();
        assert!(ledger.budget.is_empty());
        let saved = ledger.templates.last().unwrap().id.clone();
        set(
            &mut ledger,
            Kind::Income,
            &salary,
            json!({ "monthlyTotal": "5000" }),
        );
        apply(
            &mut ledger,
            Op::TemplateActivate {
                id: saved,
                keep_current: false,
            },
        )
        .unwrap();
        let food = &ledger.budget[0];
        assert_eq!(food.percent.map(|p| p.inner()), Some(dec!(10)));
        assert_eq!(food.income_ids, vec![salary]);
        assert_eq!(food.monthly_amount.inner(), dec!(500));
    }
}
