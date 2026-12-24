//! What the screens are given.
//!
//! Deliberately not the stored records. Every amount crosses as a string, so
//! nothing reaches a JavaScript number on its way to being displayed, and
//! every derived figure is worked out here rather than in the interface.

use crate::commands::{Answer, CommandError};
use crate::state::AppState;
use ledger_domain::{Ledger, Money};
use rust_decimal::Decimal;
use serde::Serialize;

pub fn amount(value: Money) -> String {
    value.to_string()
}

fn maybe(value: Option<Money>) -> Option<String> {
    value.map(amount)
}

/// Every place kept, for share counts and prices, which carry four. A form
/// filled from a two-place figure would save the rounded one back.
fn exact(value: Money) -> String {
    value.inner().normalize().to_string()
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AccountView {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub institution: String,
    pub notes: String,
    /// The cash figure typed on the account. Holdings are priced separately.
    pub total: Option<String>,
    pub available_credit: Option<String>,
    /// Whether this is money owed rather than money held.
    pub liability: bool,
    /// What the holdings assigned to this account are worth now.
    pub holdings: String,
    pub holding_count: usize,
    /// Debt lines hanging off the account.
    pub debts: String,
    pub debt_count: usize,
    /// Cash plus holdings, less what is owed.
    pub net: String,
    /// On a property or vehicle, the loan secured against it.
    pub loan_account_id: String,
    pub loan_name: String,
    /// What that loan owes, and value less that: the equity.
    pub owed_against: Option<String>,
    pub equity: Option<String>,
    /// On a loan, the property or vehicle it is secured against.
    pub secures: String,
    /// How many buckets are kept here. Above zero, the total is their cash
    /// and cannot be typed.
    pub bucket_count: usize,
    /// Whether this account holds cash that buckets can be kept in.
    pub holds_cash: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BucketView {
    pub id: String,
    pub name: String,
    pub notes: String,
    pub cash: String,
    pub invested: String,
    pub contributions: String,
    pub total: String,
    pub target: Option<String>,
    /// How far along, 0..100, or None when nothing is being aimed at.
    pub progress: Option<f64>,
    pub locked: bool,
    /// What the budget puts in each month, and which lines do it.
    pub funded_monthly: String,
    pub funded_by: Vec<String>,
    /// What open statements together take from this bucket, and how much of
    /// that its cash cannot cover.
    pub committed: String,
    pub committed_short: Option<String>,
    /// What settling does when it runs short; empty to ask.
    pub when_short: String,
    pub cover_bucket_id: String,
    pub cover_bucket_name: String,
    /// The account the bucket's money is kept in, which a spend comes out
    /// of. Empty when it has none.
    pub account_id: String,
    pub account_name: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IncomeView {
    pub id: String,
    pub name: String,
    pub owner: String,
    pub monthly_total: String,
    pub frequency: String,
    pub account_id: String,
    /// Resolved here so the screen shows a name rather than an id.
    pub account_name: String,
    pub notes: String,
    /// The monthly total divided by how often this stream actually pays.
    pub per_paycheck: String,
    /// `yyyy-mm-dd` of one payday, or empty when none is set.
    pub pay_date: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SplitView {
    pub owner: String,
    pub amount: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct BudgetView {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub monthly_amount: String,
    /// Set for a line kept as a share of income: the percent, as entered.
    pub percent: Option<String>,
    /// The streams that share is of; empty means all income.
    pub income_ids: Vec<String>,
    /// What those streams bring in each month, which the percent is taken of.
    pub percent_of: Option<String>,
    pub account_id: String,
    pub account_name: String,
    pub bucket_id: String,
    pub bucket_name: String,
    pub notes: String,
    /// Planned draws sitting under this line.
    pub draws: usize,
    /// What those draws come to each month, so a premium every six months is
    /// comparable to the line it sits under.
    pub draws_monthly: String,
    /// Each earner's share, in proportion to what they bring in. These always
    /// add back up to the line's amount.
    pub split: Vec<SplitView>,
    pub planned: Vec<PlannedDrawView>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PlannedDrawView {
    pub id: String,
    pub name: String,
    pub amount: String,
    pub recurring: bool,
    pub draw_date: String,
    pub interval: String,
    pub end_date: String,
    pub account_id: String,
    pub account_name: String,
    pub notes: String,
    pub monthly: String,
    pub schedule: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct EarnerView {
    pub owner: String,
    pub monthly: String,
    /// The share of the household's costs carried: chosen, or by income.
    pub percent: f64,
    /// The share of the household's income earned.
    pub income_percent: f64,
    pub paychecks_per_month: f64,
    pub streams: usize,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct IncomeShareView {
    pub owner: String,
    pub percent: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HoldingView {
    pub id: String,
    pub name: String,
    pub ticker: String,
    pub kind: String,
    pub quantity: String,
    pub cost_basis: Option<String>,
    pub avg_cost: String,
    pub price: Option<String>,
    pub price_at: String,
    pub price_stale: bool,
    pub fixed_price: bool,
    pub value: String,
    /// None when the cost is unknown, rather than pretending it is all gain.
    pub gain: Option<String>,
    pub gain_percent: Option<f64>,
    pub account_id: String,
    pub account_name: String,
    pub bucket_id: String,
    pub bucket_name: String,
    pub purchase_date: String,
    pub asset_class: String,
    pub notes: String,
    pub trades: Vec<TradeView>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TradeView {
    pub kind: String,
    pub quantity: String,
    pub price: String,
    pub total: String,
    pub at: String,
    pub notes: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct SleeveView {
    pub id: String,
    pub name: String,
    pub percent: String,
    pub asset_class: String,
    /// The holding this share of each top-up buys, or empty for cash.
    pub holding_id: String,
}

/// A holding a retirement account's weights can buy into.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HoldingChoice {
    pub id: String,
    pub name: String,
    pub ticker: String,
    /// Whether it has a price a top-up can buy at.
    pub priced: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RetirementView {
    pub id: String,
    pub name: String,
    pub kind: String,
    pub institution: String,
    pub value: String,
    /// Typed on the account, separate from anything the budget sends.
    pub monthly: String,
    pub from_budget: String,
    pub contributions: String,
    /// The schedule's own figure, as typed, for the editor.
    pub contribution: Option<String>,
    pub auto_contribute: bool,
    /// `yyyy-mm` of the last month topped up, empty when that is off.
    pub accrued_through: String,
    pub sleeves: Vec<SleeveView>,
    pub holdings: usize,
    /// The holdings on this account, for a weight to buy into.
    pub holding_choices: Vec<HoldingChoice>,
    /// What the employer adds in an ordinary month now, and in a year with
    /// the bonus.
    pub employer: String,
    pub employer_yearly: String,
    // The plan's terms as typed, for the editor.
    pub salary: Option<String>,
    pub raise_percent: Option<String>,
    pub bonus_percent: Option<String>,
    pub match_percent: Option<String>,
    pub match_limit_percent: Option<String>,
    pub base_percent: Option<String>,
    pub base_salary_cap: Option<String>,
    pub base_yearly: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReconLineView {
    pub id: String,
    pub label: String,
    pub member: String,
    pub spent_on: String,
    pub amount: String,
    pub bucket_id: String,
    pub bucket_name: String,
    pub notes: String,
    pub split_group: String,
    pub split_total: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ReconciliationView {
    pub id: String,
    pub card: String,
    pub card_account_id: String,
    pub card_account_name: String,
    pub bucket_source_id: String,
    pub spend_source_id: String,
    pub adjust_accounts: bool,
    pub statement_date: String,
    pub balance: String,
    pub status: String,
    pub settled_at: String,
    pub notes: String,
    pub lines: Vec<ReconLineView>,
    /// What the lines come to, which is what makes a balance reconcile or not.
    pub lines_total: String,
    /// The account everyday spending is drawn from, by name.
    pub spend_source_name: String,
    /// The charges on no bucket, paid from the spending account.
    pub everyday_total: String,
    /// The charges on a bucket, paid from what the buckets hold.
    pub buckets_total: String,
    /// Refunds and credits, negative: they come off the charges above, and
    /// settling gives each back to its bucket or the spending account.
    pub refunds_total: String,
    /// Balance less the lines. Zero means it is ready to settle.
    pub unaccounted: String,
    /// Buckets this statement alone needs more from than they hold.
    pub shortfalls: Vec<ShortView>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShortView {
    pub bucket_id: String,
    pub bucket_name: String,
    pub needs: String,
    pub holds: String,
    pub short: String,
    /// The bucket's own default for covering it, offered first.
    pub when_short: String,
    pub cover_bucket_id: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GoalView {
    pub id: String,
    pub name: String,
    pub notes: String,
    pub bucket_id: String,
    /// Empty when the goal is linked to nothing, or to a bucket since deleted.
    pub bucket_name: String,
    pub target: Option<String>,
    /// What the bucket behind it holds.
    pub saved: String,
    /// 0..=100, or None when there is no target.
    pub progress: Option<f64>,
    /// Target less saved, never below zero. None without a target.
    pub remaining: Option<String>,
    /// `yyyy-mm-dd`, or empty when the goal has no date.
    pub target_date: String,
}

/// How a goal with a target and a date is doing, as of the window's today.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GoalPaceView {
    pub id: String,
    /// "reached", "on-track", "behind", "overdue" or "not-linked".
    pub status: &'static str,
    /// To one decimal place.
    pub months_left: f64,
    pub needed_monthly: Option<String>,
    /// None when no budget line feeds the bucket.
    pub going_in: Option<String>,
    /// What the bucket will hold on the date.
    pub projected: String,
    pub shortfall: Option<String>,
}

/// Every goal that has both a target and a date. `today` is the window's
/// own calendar day, as Planning takes it.
pub async fn goal_paces(state: &AppState, today: String) -> Answer<Vec<GoalPaceView>> {
    let Some(today) = ledger_math::planning::Day::parse(&today) else {
        return Err(CommandError::Message("dates must be yyyy-mm-dd".into()));
    };
    let shown = crate::commands::shown(state).await?;
    Ok(goal_paces_of(&shown.ledger, today))
}

pub fn goal_paces_of(doc: &Ledger, today: ledger_math::planning::Day) -> Vec<GoalPaceView> {
    use ledger_math::PaceStatus;
    use rust_decimal::prelude::ToPrimitive;
    doc.goals
        .iter()
        .filter_map(|goal| {
            let pace = ledger_math::goal_pace(doc, goal, today)?;
            Some(GoalPaceView {
                id: goal.id.clone(),
                status: match pace.status {
                    PaceStatus::Reached => "reached",
                    PaceStatus::OnTrack => "on-track",
                    PaceStatus::Behind => "behind",
                    PaceStatus::Overdue => "overdue",
                    PaceStatus::NotLinked => "not-linked",
                },
                months_left: pace.months_left.round_dp(1).to_f64().unwrap_or(0.0),
                needed_monthly: pace.needed_monthly.map(amount),
                going_in: pace.going_in.map(amount),
                projected: amount(pace.projected),
                shortfall: pace.shortfall.map(amount),
            })
        })
        .collect()
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GoalTotalsView {
    pub saved: String,
    pub target: String,
    pub with_target: usize,
    pub percent: Option<f64>,
    /// Still to find across the goals with a target.
    pub remaining: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TemplateView {
    pub id: String,
    pub name: String,
    pub notes: String,
    pub saved_at: String,
    pub lines: usize,
    /// What its lines come to in a month.
    pub monthly: String,
    /// Its monthly total less the live budget's: what putting it back would
    /// change by.
    pub against_now: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct PaydayView {
    pub owner: String,
    /// One paycheck's worth across every bucket this earner funds.
    pub total: String,
    /// What to add to each bucket, ready to send as a bucket-deposit.
    pub adjustments: Vec<AdjustmentView>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct AdjustmentView {
    pub id: String,
    pub delta: String,
}

#[derive(Serialize)]
pub struct FixedTypes {
    pub budget: &'static [&'static str],
    pub investment: &'static [&'static str],
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct LedgerView {
    pub accounts: Vec<AccountView>,
    pub buckets: Vec<BucketView>,
    pub income: Vec<IncomeView>,
    pub budget: Vec<BudgetView>,
    pub holdings: Vec<HoldingView>,
    pub retirement: Vec<RetirementView>,
    pub reconciliations: Vec<ReconciliationView>,
    pub earners: Vec<EarnerView>,
    /// The split chosen on the Income page, as stored, and whether it is the
    /// one in use: it stops applying when it no longer names every earner.
    pub income_split: Vec<IncomeShareView>,
    pub income_split_in_use: bool,
    /// Nearest to done first, goals without a target last.
    pub goals: Vec<GoalView>,
    pub goal_totals: GoalTotalsView,
    /// Family names to offer on a charge: this machine's list, income owners
    /// and names already used.
    pub members: Vec<String>,
    /// Each earner's paycheck into the savings buckets, largest earner first.
    pub paydays: Vec<PaydayView>,
    /// The Accounts page's section order as arranged; empty for the default.
    pub account_order: Vec<String>,
    /// Colour themes made for this ledger, as stored.
    pub themes: Vec<ledger_domain::themes::Theme>,
    /// Styles from the sponsor pack, as stored.
    pub styles: Vec<ledger_domain::styles::Style>,
    /// Saved budgets, as stored: oldest first.
    pub templates: Vec<TemplateView>,
    /// Every type the budget uses, in the order they are filed under.
    pub budget_types: Vec<String>,
    pub investment_types: Vec<String>,
    /// The built-in types, which cannot be removed.
    pub fixed_types: FixedTypes,
    /// True when this came from a backup because the source of truth could
    /// not be reached, so the screens can say it may be behind.
    pub stale: bool,
    pub loaded_from: String,
}

/// Everything the account and savings screens need, in one read.
pub async fn ledger(state: &AppState) -> Answer<LedgerView> {
    let shown = crate::commands::shown(state).await?;
    let doc = shown.ledger;

    Ok(LedgerView {
        accounts: accounts_of(&doc),
        buckets: buckets_of(&doc),
        income: income_of(&doc),
        budget: budget_of(&doc),
        holdings: holdings_of(&doc),
        retirement: retirement_of(&doc),
        reconciliations: reconciliations_of(&doc),
        earners: earners_of(&doc),
        income_split: doc
            .income_split()
            .into_iter()
            .map(|s| IncomeShareView {
                owner: s.owner,
                percent: amount(s.percent),
            })
            .collect(),
        income_split_in_use: ledger_math::income_split_in_use(&doc),
        goals: goals_of(&doc),
        goal_totals: goal_totals_of(&doc),
        templates: templates_of(&doc),
        account_order: doc.account_order(),
        themes: doc.themes(),
        styles: doc.styles(),
        paydays: ledger_math::payday::paydays(&doc)
            .into_iter()
            .map(|day| PaydayView {
                owner: day.owner,
                total: amount(day.total),
                adjustments: day
                    .contributions
                    .into_iter()
                    .map(|c| AdjustmentView {
                        id: c.bucket_id,
                        delta: amount(c.amount),
                    })
                    .collect(),
            })
            .collect(),
        members: ledger_math::spending::members(&doc, &state.family_members().await),
        budget_types: doc.budget_types.clone(),
        investment_types: doc.investment_types.clone(),
        fixed_types: FixedTypes {
            budget: ledger_domain::records::DEFAULT_BUDGET_TYPES,
            investment: ledger_domain::records::DEFAULT_INVESTMENT_TYPES,
        },
        stale: shown.stale,
        loaded_from: shown.from,
    })
}

fn accounts_of(doc: &Ledger) -> Vec<AccountView> {
    doc.accounts
        .iter()
        .map(|account| {
            let held: Vec<_> = doc
                .investments
                .iter()
                .filter(|h| h.account_id == account.id)
                .collect();
            let holdings: Money = held
                .iter()
                .map(|h| {
                    let price = h.price.unwrap_or(h.avg_cost);
                    Money::new(ledger_domain::money::product(
                        price.inner(),
                        h.quantity.inner(),
                    ))
                })
                .sum();
            let debts: Money = account.debts.iter().map(|d| d.balance.abs()).sum();
            let liability = account.is_liability();

            // Mirrors the balance sheet: a liability's typed total is what is
            // owed and replaces its debt lines rather than adding to them.
            let net = if liability {
                let owed = match account.total {
                    Some(total) => total.abs(),
                    None => debts,
                };
                Money::ZERO - owed
            } else {
                account.total.unwrap_or(Money::ZERO) + holdings - debts
            };

            // Only a link to an account that is still a loan counts; one whose
            // kind has since changed is shown as no link at all.
            let loan = doc
                .account(&account.loan_account_id)
                .filter(|l| account.can_secure_a_loan() && l.can_be_secured());
            let owed_against = loan.map(ledger_math::gross_owed);
            AccountView {
                loan_account_id: loan.map(|l| l.id.clone()).unwrap_or_default(),
                loan_name: loan.map(|l| l.name.clone()).unwrap_or_default(),
                owed_against: owed_against.map(amount),
                equity: owed_against.map(|o| amount(account.total.unwrap_or(Money::ZERO) - o)),
                secures: doc
                    .accounts
                    .iter()
                    .find(|a| a.can_secure_a_loan() && a.loan_account_id == account.id)
                    .map(|a| a.name.clone())
                    .unwrap_or_default(),
                id: account.id.clone(),
                name: account.name.clone(),
                kind: account.kind.clone(),
                institution: account.institution.clone(),
                notes: account.notes.clone(),
                total: maybe(account.total),
                available_credit: maybe(account.available_credit),
                liability,
                holdings: amount(holdings),
                holding_count: held.len(),
                debts: amount(debts),
                debt_count: account.debts.len(),
                net: amount(net),
                holds_cash: ledger_writer::holds_money(account),
                bucket_count: if ledger_writer::bucket_sum(doc, account).is_some() {
                    doc.buckets
                        .iter()
                        .filter(|b| b.linked_account_id == account.id)
                        .count()
                } else {
                    0
                },
            }
        })
        .collect()
}

fn buckets_of(doc: &Ledger) -> Vec<BucketView> {
    let committed = ledger_math::shortfall::committed(doc);
    doc.buckets
        .iter()
        .map(|bucket| {
            let worth = ledger_math::bucket_worth(doc, &bucket.id);
            let funding = ledger_math::bucket_funding(doc, &bucket.id);

            // Only where something is actually being aimed at, and never
            // dividing by a target of zero.
            let progress = bucket
                .target_amount
                .filter(|t| !t.is_zero())
                .map(|t| (worth.total.to_f64() / t.to_f64() * 100.0).clamp(0.0, 999.0));

            BucketView {
                id: bucket.id.clone(),
                name: bucket.name.clone(),
                notes: bucket.notes.clone(),
                cash: amount(worth.cash),
                invested: amount(worth.invested),
                contributions: amount(worth.contributions),
                total: amount(worth.total),
                target: maybe(bucket.target_amount),
                progress,
                locked: bucket.locked,
                funded_monthly: amount(funding.monthly),
                funded_by: funding.names,
                committed: committed
                    .iter()
                    .find(|n| n.bucket_id == bucket.id)
                    .map(|n| amount(n.needs))
                    .unwrap_or_else(|| amount(Money::ZERO)),
                committed_short: committed
                    .iter()
                    .find(|n| n.bucket_id == bucket.id && !n.short.is_zero())
                    .map(|n| amount(n.short)),
                when_short: bucket.when_short.clone(),
                cover_bucket_id: bucket.cover_bucket_id.clone(),
                cover_bucket_name: doc
                    .bucket(&bucket.cover_bucket_id)
                    .map(|b| b.name.clone())
                    .unwrap_or_default(),
                account_id: bucket.linked_account_id.clone(),
                account_name: doc
                    .account(&bucket.linked_account_id)
                    .map(|a| a.name.clone())
                    .unwrap_or_default(),
            }
        })
        .collect()
}

fn income_of(doc: &Ledger) -> Vec<IncomeView> {
    doc.income
        .iter()
        .map(|stream| {
            // Per paycheck for this stream alone, from its own cadence.
            let per_year = ledger_math::periods_per_year(&stream.frequency);
            let per_paycheck = Money::new(
                stream.monthly_total.inner() * rust_decimal::Decimal::from(12)
                    / rust_decimal::Decimal::from(per_year.max(1)),
            );
            IncomeView {
                id: stream.id.clone(),
                name: stream.name.clone(),
                owner: stream.owner.clone(),
                monthly_total: amount(stream.monthly_total),
                frequency: stream.frequency.clone(),
                account_id: stream.account_id.clone(),
                account_name: name_of_account(doc, &stream.account_id),
                notes: stream.notes.clone(),
                per_paycheck: amount(per_paycheck),
                pay_date: stream.pay_date.clone(),
            }
        })
        .collect()
}

fn budget_of(doc: &Ledger) -> Vec<BudgetView> {
    let earners = ledger_math::owner_shares(doc);

    doc.budget
        .iter()
        .map(|item| BudgetView {
            id: item.id.clone(),
            name: item.name.clone(),
            kind: item.kind.clone(),
            monthly_amount: amount(item.monthly_amount),
            percent: item.percent.map(|p| p.inner().normalize().to_string()),
            income_ids: item.income_ids.clone(),
            percent_of: item.percent.map(|_| amount(item.income_basis(&doc.income))),
            account_id: item.account_id.clone(),
            account_name: name_of_account(doc, &item.account_id),
            bucket_id: item.bucket_id.clone(),
            bucket_name: doc
                .bucket(&item.bucket_id)
                .map(|b| b.name.clone())
                .unwrap_or_default(),
            notes: item.notes.clone(),
            draws: item.expenses.len(),
            draws_monthly: amount(ledger_math::planned_monthly(item)),
            split: ledger_math::split(item.monthly_amount, &earners)
                .into_iter()
                .map(|share| SplitView {
                    owner: share.owner,
                    amount: amount(share.amount),
                })
                .collect(),
            planned: item
                .expenses
                .iter()
                .map(|e| PlannedDrawView {
                    id: e.id.clone(),
                    name: e.name.clone(),
                    amount: amount(e.amount),
                    recurring: e.recurring,
                    draw_date: e.draw_date.clone(),
                    interval: e.interval.clone(),
                    end_date: e.end_date.clone(),
                    account_id: e.account_id.clone(),
                    account_name: name_of_account(doc, &e.account_id),
                    notes: e.notes.clone(),
                    monthly: amount(ledger_math::expense_monthly(e)),
                    schedule: ledger_math::planning::schedule_label(e),
                })
                .collect(),
        })
        .collect()
}

fn holdings_of(doc: &Ledger) -> Vec<HoldingView> {
    doc.investments
        .iter()
        .map(|holding| {
            let value = ledger_math::holding_worth(holding);
            let gain = ledger_math::holding_gain(holding);
            let gain_percent = gain.and_then(|g| {
                let basis = holding.cost_basis?;
                if basis.is_zero() {
                    return None;
                }
                Some(g.to_f64() / basis.to_f64() * 100.0)
            });

            HoldingView {
                id: holding.id.clone(),
                name: holding.name.clone(),
                ticker: holding.ticker.clone(),
                kind: holding.kind.clone(),
                quantity: exact(holding.quantity),
                cost_basis: maybe(holding.cost_basis),
                avg_cost: exact(holding.avg_cost),
                price: holding.price.map(exact),
                price_at: holding.price_at.clone(),
                price_stale: holding.price_stale,
                fixed_price: holding.fixed_price,
                value: amount(value),
                gain: maybe(gain),
                gain_percent,
                account_id: holding.account_id.clone(),
                account_name: name_of_account(doc, &holding.account_id),
                bucket_id: holding.bucket_id.clone(),
                bucket_name: doc
                    .bucket(&holding.bucket_id)
                    .map(|b| b.name.clone())
                    .unwrap_or_default(),
                purchase_date: holding.purchase_date.clone(),
                asset_class: holding.asset_class.clone(),
                notes: holding.notes.clone(),
                trades: holding
                    .trades
                    .iter()
                    .map(|trade| TradeView {
                        kind: trade.kind.clone(),
                        quantity: exact(trade.quantity),
                        price: exact(trade.price),
                        total: amount(Money::new(ledger_domain::money::product(
                            trade.quantity.inner(),
                            trade.price.inner(),
                        ))),
                        at: trade.at.clone(),
                        notes: trade.notes.clone(),
                    })
                    .collect(),
            }
        })
        .collect()
}

fn retirement_of(doc: &Ledger) -> Vec<RetirementView> {
    doc.accounts
        .iter()
        .filter(|a| a.is_retirement())
        .map(|account| {
            let standing = ledger_math::retirement_standing(doc, &account.id);
            let block = account.retirement.as_ref();

            RetirementView {
                id: account.id.clone(),
                name: account.name.clone(),
                kind: account.kind.clone(),
                institution: account.institution.clone(),
                value: amount(standing.value),
                monthly: amount(standing.monthly),
                from_budget: amount(standing.from_budget),
                contributions: amount(standing.contributions),
                contribution: block.and_then(|b| b.monthly_contribution).map(amount),
                auto_contribute: block.is_some_and(|b| b.auto_contribute),
                accrued_through: block.map(|b| b.accrued_through.clone()).unwrap_or_default(),
                sleeves: block
                    .map(|b| {
                        b.sleeves
                            .iter()
                            .map(|s| SleeveView {
                                id: s.id.clone(),
                                name: s.name.clone(),
                                percent: amount(s.percent),
                                asset_class: s.asset_class.clone(),
                                holding_id: s.holding_id.clone(),
                            })
                            .collect()
                    })
                    .unwrap_or_default(),
                holdings: doc
                    .investments
                    .iter()
                    .filter(|h| h.account_id == account.id)
                    .count(),
                holding_choices: doc
                    .investments
                    .iter()
                    .filter(|h| h.account_id == account.id)
                    .map(|h| HoldingChoice {
                        id: h.id.clone(),
                        name: h.name.clone(),
                        ticker: h.ticker.clone(),
                        priced: h.price.unwrap_or(h.avg_cost) > Money::ZERO,
                    })
                    .collect(),
                employer: amount(standing.employer),
                employer_yearly: amount(Money::new(
                    ledger_math::retirement_terms(doc, &account.id).employer_yearly(),
                )),
                salary: block.and_then(|b| b.salary).map(amount),
                raise_percent: block.and_then(|b| b.raise_percent).map(amount),
                bonus_percent: block.and_then(|b| b.bonus_percent).map(amount),
                match_percent: block.and_then(|b| b.match_percent).map(amount),
                match_limit_percent: block.and_then(|b| b.match_limit_percent).map(amount),
                base_percent: block.and_then(|b| b.base_percent).map(amount),
                base_salary_cap: block.and_then(|b| b.base_salary_cap).map(amount),
                base_yearly: block.and_then(|b| b.base_yearly).map(amount),
            }
        })
        .collect()
}

fn reconciliations_of(doc: &Ledger) -> Vec<ReconciliationView> {
    doc.reconciliations
        .iter()
        .map(|record| {
            let lines_total = ledger_math::recon_lines_total(record);
            let charges = || record.lines.iter().filter(|l| l.amount > Money::ZERO);
            let everyday_total: Money = charges()
                .filter(|l| l.bucket_id.is_empty())
                .map(|l| l.amount)
                .sum();
            let buckets_total: Money = charges()
                .filter(|l| !l.bucket_id.is_empty())
                .map(|l| l.amount)
                .sum();
            ReconciliationView {
                id: record.id.clone(),
                card: record.card.clone(),
                card_account_id: record.card_account_id.clone(),
                bucket_source_id: record.bucket_source_id.clone(),
                spend_source_id: record.spend_source_id.clone(),
                adjust_accounts: record.adjust_accounts,
                card_account_name: name_of_account(doc, &record.card_account_id),
                statement_date: record.statement_date.clone(),
                balance: amount(record.balance),
                status: record.status.clone(),
                settled_at: record.settled_at.clone(),
                notes: record.notes.clone(),
                lines: record
                    .lines
                    .iter()
                    .map(|line| ReconLineView {
                        id: line.id.clone(),
                        label: line.label.clone(),
                        member: line.member.clone(),
                        spent_on: line.spent_on.clone(),
                        amount: amount(line.amount),
                        bucket_id: line.bucket_id.clone(),
                        notes: line.notes.clone(),
                        bucket_name: doc
                            .bucket(&line.bucket_id)
                            .map(|b| b.name.clone())
                            .unwrap_or_default(),
                        split_group: line.split_group.clone(),
                        split_total: if line.split_group.is_empty() {
                            String::new()
                        } else {
                            amount(
                                record
                                    .lines
                                    .iter()
                                    .filter(|o| o.split_group == line.split_group)
                                    .map(|o| o.amount)
                                    .sum(),
                            )
                        },
                    })
                    .collect(),
                lines_total: amount(lines_total),
                spend_source_name: name_of_account(doc, &record.spend_source_id),
                everyday_total: amount(everyday_total),
                buckets_total: amount(buckets_total),
                refunds_total: amount(lines_total - everyday_total - buckets_total),
                unaccounted: amount(record.balance - lines_total),
                shortfalls: if record.status == "settled" {
                    Vec::new()
                } else {
                    ledger_math::shortfall::short_on(doc, record)
                        .into_iter()
                        .map(|n| {
                            let bucket = doc.bucket(&n.bucket_id);
                            ShortView {
                                bucket_name: bucket.map(|b| b.name.clone()).unwrap_or_default(),
                                when_short: bucket
                                    .map(|b| b.when_short.clone())
                                    .unwrap_or_default(),
                                cover_bucket_id: bucket
                                    .map(|b| b.cover_bucket_id.clone())
                                    .unwrap_or_default(),
                                bucket_id: n.bucket_id,
                                needs: amount(n.needs),
                                holds: amount(n.holds),
                                short: amount(n.short),
                            }
                        })
                        .collect()
                },
            }
        })
        .collect()
}

fn templates_of(doc: &Ledger) -> Vec<TemplateView> {
    let live = ledger_math::monthly_budget(doc);
    doc.templates
        .iter()
        .map(|template| {
            let monthly: Money = template.items.iter().map(|i| i.monthly_amount).sum();
            TemplateView {
                id: template.id.clone(),
                name: template.name.clone(),
                notes: template.notes.clone(),
                saved_at: template.saved_at.clone(),
                lines: template.items.len(),
                monthly: amount(monthly),
                against_now: amount(monthly - live),
            }
        })
        .collect()
}

fn goals_of(doc: &Ledger) -> Vec<GoalView> {
    ledger_math::goals_in_order(doc)
        .into_iter()
        .map(|goal| {
            let saved = ledger_math::goal_saved(doc, goal);
            let target = goal
                .target_amount
                .filter(|t| !t.is_zero() && !t.is_negative());
            GoalView {
                id: goal.id.clone(),
                name: goal.name.clone(),
                notes: goal.notes.clone(),
                bucket_id: goal.bucket_id.clone(),
                bucket_name: doc
                    .bucket(&goal.bucket_id)
                    .map(|b| b.name.clone())
                    .unwrap_or_default(),
                target: maybe(goal.target_amount),
                saved: amount(saved),
                progress: ledger_math::goal_progress(doc, goal),
                remaining: target.map(|t| amount((t - saved).floor_at_zero())),
                target_date: goal.target_date.clone(),
            }
        })
        .collect()
}

fn goal_totals_of(doc: &Ledger) -> GoalTotalsView {
    let totals = ledger_math::goal_totals(doc);
    GoalTotalsView {
        saved: amount(totals.saved),
        target: amount(totals.target),
        with_target: totals.with_target,
        percent: totals.percent,
        remaining: amount((totals.target - totals.saved).floor_at_zero()),
    }
}

fn name_of_account(doc: &Ledger, id: &str) -> String {
    doc.account(id).map(|a| a.name.clone()).unwrap_or_default()
}

fn earners_of(doc: &Ledger) -> Vec<EarnerView> {
    use rust_decimal::prelude::ToPrimitive;
    ledger_math::owner_shares(doc)
        .into_iter()
        .map(|earner| EarnerView {
            owner: earner.owner,
            monthly: amount(earner.monthly),
            percent: earner.percent.to_f64().unwrap_or(0.0),
            income_percent: earner.income_percent.to_f64().unwrap_or(0.0),
            paychecks_per_month: earner.paychecks_per_month.to_f64().unwrap_or(0.0),
            streams: earner.count,
        })
        .collect()
}

/// The audit log, newest first.
pub async fn history(state: &AppState) -> Answer<HistoryView> {
    Ok(history_of(state).await)
}

/// Overrides the refusal of one machine's plain history, after the person
/// was told the risk: it is read as it is and encrypted in place. Returns how
/// many entries it held.
pub async fn history_trust(state: &AppState, install: String) -> Answer<usize> {
    state.not_in_demo("override a machine's history")?;
    if !ledger_store::shelf_name_ok(&install) {
        return Err(crate::CommandError::Message(
            "that is not a machine's id".into(),
        ));
    }
    let (primary, _) = state.primary_and_install().await;
    crate::audit::trust(primary.as_ref(), &install)
        .await
        .map_err(|e| crate::CommandError::Message(format!("Could not override it: {e}")))
}

/// Every machine's history, oldest first, made up to match in demo mode.
async fn gathered(state: &AppState) -> crate::audit::Gathered {
    let local = state.audit().read().await;
    let (primary, install) = {
        let live = state.live().await;
        (live.engine.primary().clone(), live.config.install.clone())
    };
    let mut gathered = crate::audit::gather(primary.as_ref(), &install, &local).await;
    if let Some(demo) = state.demo.lock().unwrap().as_ref() {
        gathered.entries = std::mem::take(&mut gathered.entries)
            .into_iter()
            .map(|e| demo.entry(e))
            .chain(demo.edits.iter().cloned())
            .collect();
    }
    gathered
}

/// The history entries themselves, oldest first, for figures worked out from
/// them.
pub async fn audit_entries(state: &AppState) -> Vec<ledger_domain::records::AuditEntry> {
    gathered(state).await.entries
}

/// Takes back the change one history entry records, by applying the edit
/// that reverses it. Refused when the change carries none, has been undone
/// already, or when what it changed has changed again since.
pub async fn history_undo(state: &AppState, id: String) -> Answer<crate::commands::Applied> {
    state.not_in_demo("undo a change")?;
    let entries = gathered(state).await.entries;
    let Some(entry) = entries.iter().find(|e| e.id == id) else {
        return Err(CommandError::Message(
            "that change is no longer in the history".into(),
        ));
    };
    let Some(undo) = entry.undo.clone() else {
        return Err(CommandError::Message(
            "that change cannot be undone from here".into(),
        ));
    };
    let all: Vec<_> = entries.iter().collect();
    if ledger_writer::undo::undone(&all).contains(&id) {
        return Err(CommandError::Message(
            "that change is undone already".into(),
        ));
    }
    // Put back by undoing its undo: that newer step is the one to take back,
    // or a money move would come out twice.
    if ledger_writer::undo::taken_back(&all).contains(&id) {
        return Err(CommandError::Message(
            "that change was put back by undoing its undo; undo the newest step instead".into(),
        ));
    }
    let current = crate::commands::shown(state).await?.ledger;
    ledger_writer::undo::check(&current, &undo)
        .map_err(|e| CommandError::Message(e.to_string()))?;
    crate::commands::apply_undoing(state, undo.op, &id)
        .await?
        .ok_or_else(|| CommandError::Message("there was nothing left to undo".into()))
}

/// Whether each entry can be undone now: "ready", "undone", "redone" (put
/// back by undoing its undo, so that newer step is the one to undo),
/// "changed" with why it cannot, or empty for a change that carries no undo.
fn undo_states(
    entries: &[ledger_domain::records::AuditEntry],
    current: Option<&Ledger>,
) -> std::collections::HashMap<String, (&'static str, String)> {
    let all: Vec<_> = entries.iter().collect();
    let undone = ledger_writer::undo::undone(&all);
    let taken_back = ledger_writer::undo::taken_back(&all);
    entries
        .iter()
        .filter_map(|entry| {
            let undo = entry.undo.as_ref()?;
            let state = if undone.contains(&entry.id) {
                ("undone", String::new())
            } else if taken_back.contains(&entry.id) {
                ("redone", String::new())
            } else {
                match current.map(|doc| ledger_writer::undo::check(doc, undo)) {
                    Some(Err(why)) => ("changed", why.to_string()),
                    _ => ("ready", String::new()),
                }
            };
            Some((entry.id.clone(), state))
        })
        .collect()
}

pub async fn history_of(state: &AppState) -> HistoryView {
    let gathered = gathered(state).await;
    // Not in demo mode: the made-up copy is not what an undo would change.
    let current = if state.demo.lock().unwrap().is_some() {
        None
    } else {
        crate::commands::shown(state).await.ok().map(|s| s.ledger)
    };
    let mut states = if current.is_some() {
        undo_states(&gathered.entries, current.as_ref())
    } else {
        Default::default()
    };

    HistoryView {
        problems: gathered.problems,
        untrusted: gathered.untrusted,
        shared: gathered.shared,
        entries: gathered
            .entries
            .into_iter()
            .rev()
            .take(200)
            .map(|entry| {
                let (undo, undo_blocked) = states.remove(&entry.id).unwrap_or(("", String::new()));
                (entry, undo, undo_blocked)
            })
            .map(|(entry, undo, undo_blocked)| HistoryEntry {
                undo,
                undo_blocked,
                undoes: !entry.undoes.is_empty(),
                id: entry.id,
                at: entry.at,
                action: entry.action,
                subject: entry.subject,
                name: entry.name,
                actor: entry.actor,
                client: entry.client,
                install: entry.install,
                version: entry.version,
                via: entry.via,
                amount: maybe(entry.amount),
                changes: entry
                    .changes
                    .into_iter()
                    .map(|c| format!("{}: {} → {}", c.field, c.from, c.to))
                    .collect(),
            })
            .collect(),
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryView {
    pub entries: Vec<HistoryEntry>,
    pub problems: Vec<String>,
    /// Machines whose history was left out because it is not encrypted while
    /// encryption is on; each can be overridden with [`history_trust`].
    pub untrusted: Vec<crate::audit::Untrusted>,
    pub shared: bool,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectionPointView {
    pub month: u32,
    pub value: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectionMonthView {
    pub value: String,
    pub contributed: String,
    pub employer: String,
    pub growth: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectionLineView {
    pub rate: String,
    pub points: Vec<ProjectionPointView>,
    pub months: Vec<ProjectionMonthView>,
    pub value: String,
    pub contributed: String,
    pub employer: String,
    pub growth: String,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProjectionView {
    pub years: String,
    pub months: u32,
    pub target_year: Option<i32>,
    pub start_month: i64,
    pub start: String,
    pub monthly: String,
    /// What employers add in an ordinary month now.
    pub employer: String,
    /// True when raises, a bonus or an employer's share are projected.
    pub planned: bool,
    pub lines: Vec<ProjectionLineView>,
}

pub async fn projection(state: &AppState) -> Answer<ProjectionView> {
    let shown = crate::commands::shown(state).await?;
    let doc = shown.ledger;
    let target_year = state.retirement_target_year().await;
    let (this_year, months_elapsed) = crate::clock::year_and_month();
    Ok(projection_view(
        &doc,
        target_year,
        this_year,
        months_elapsed,
    ))
}

pub fn projection_view(
    doc: &Ledger,
    target_year: Option<i32>,
    this_year: i32,
    months_elapsed: u32,
) -> ProjectionView {
    let years = match target_year {
        Some(year) => ledger_math::years_until(year, this_year, months_elapsed),
        None => Decimal::ZERO,
    };
    let rates: Vec<Decimal> = ledger_math::PROJECTION_RATES
        .iter()
        .map(|&r| Decimal::from(r))
        .collect();
    let projected = ledger_math::retirement_projection(doc, years, &rates);
    let start = projected.start;
    let start_month = target_year
        .map(|year| ((Decimal::from(year) - years) * Decimal::from(12)).round())
        .and_then(|m| i64::try_from(m).ok())
        .unwrap_or(i64::from(this_year) * 12 + i64::from(months_elapsed));

    ProjectionView {
        years: years.round_dp(2).to_string(),
        months: projected
            .lines
            .first()
            .and_then(|l| l.points.last())
            .map(|p| p.month)
            .unwrap_or(0),
        target_year,
        start_month,
        start: amount(start),
        monthly: amount(projected.monthly),
        employer: amount(projected.employer),
        planned: projected.planned,
        lines: projected
            .lines
            .into_iter()
            .map(|line| ProjectionLineView {
                rate: line.rate.normalize().to_string(),
                value: amount(line.value),
                contributed: amount(line.contributed),
                employer: amount(line.employer),
                growth: amount(line.growth),
                points: line
                    .points
                    .into_iter()
                    .map(|p| ProjectionPointView {
                        month: p.month,
                        value: amount(p.value),
                    })
                    .collect(),
                months: line
                    .months
                    .into_iter()
                    .map(|p| ProjectionMonthView {
                        value: amount(p.value),
                        contributed: amount(p.contributed),
                        employer: amount(p.employer),
                        growth: amount(p.value - start - p.contributed),
                    })
                    .collect(),
            })
            .collect(),
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryEntry {
    pub id: String,
    pub at: String,
    pub action: String,
    pub subject: String,
    pub name: String,
    pub actor: String,
    /// "desktop", "cli", "mobile", "plugin", or empty on older entries.
    pub client: String,
    pub install: String,
    pub version: String,
    pub via: String,
    pub amount: Option<String>,
    pub changes: Vec<String>,
    /// "ready" to undo, "undone" already, "redone" by undoing its undo (so
    /// that newer step is the one to undo), "changed" since so it cannot
    /// be, or empty for a change that carries no undo.
    pub undo: &'static str,
    /// With "changed": why it cannot be undone.
    pub undo_blocked: String,
    /// True for an entry that was itself an undo.
    pub undoes: bool,
}

#[cfg(test)]
mod projection_tests {
    use super::*;

    #[test]
    fn the_projection_uses_the_plugins_rates_and_calendar() {
        let view = projection_view(&Ledger::default(), Some(2046), 2026, 8);
        let rates: Vec<&str> = view.lines.iter().map(|l| l.rate.as_str()).collect();
        assert_eq!(rates, vec!["4", "6", "8", "10"]);
        assert_eq!(view.months, 232);
        assert_eq!(view.start_month, 2026 * 12 + 8);
        assert!(view.lines.iter().all(|l| l.months.len() == 233));
    }

    #[test]
    fn no_target_year_projects_nothing() {
        let view = projection_view(&Ledger::default(), None, 2026, 8);
        assert_eq!(view.years, "0");
        assert_eq!(view.months, 0);
        assert_eq!(view.target_year, None);
    }
}
