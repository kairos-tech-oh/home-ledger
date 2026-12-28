// The ledger side of the app. Every amount arrives as a string, already
// rounded by Rust, so nothing here does arithmetic on money.
import { invoke } from "@tauri-apps/api/core";

export interface AccountView {
  id: string;
  name: string;
  kind: string;
  institution: string;
  notes: string;
  total: string | null;
  availableCredit: string | null;
  liability: boolean;
  holdings: string;
  holdingCount: number;
  debts: string;
  debtCount: number;
  net: string;
  loanAccountId: string;
  loanName: string;
  owedAgainst: string | null;
  equity: string | null;
  secures: string;
  /** Buckets kept here; above zero, the total is their cash. */
  bucketCount: number;
  /** Whether this account holds cash that buckets can be kept in. */
  holdsCash: boolean;
}

export interface BucketView {
  id: string;
  name: string;
  notes: string;
  cash: string;
  invested: string;
  contributions: string;
  total: string;
  target: string | null;
  progress: number | null;
  locked: boolean;
  fundedMonthly: string;
  fundedBy: string[];
  committed: string;
  committedShort: string | null;
  whenShort: "" | "bucket" | "everyday" | "negative";
  coverBucketId: string;
  coverBucketName: string;
  /** The account its money is kept in, which a spend comes out of. */
  accountId: string;
  accountName: string;
}

export interface IncomeView {
  id: string;
  name: string;
  owner: string;
  monthlyTotal: string;
  frequency: string;
  accountId: string;
  accountName: string;
  notes: string;
  perPaycheck: string;
  /** `yyyy-mm-dd` of one payday, or empty when none is set. */
  payDate: string;
}

export interface SplitView {
  owner: string;
  amount: string;
}

export interface BudgetView {
  id: string;
  name: string;
  kind: string;
  monthlyAmount: string;
  /** Set for a line kept as a share of income: the percent, as entered. */
  percent: string | null;
  /** The streams that share is of; empty means all income. */
  incomeIds: string[];
  /** What those streams bring in each month. */
  percentOf: string | null;
  accountId: string;
  accountName: string;
  bucketId: string;
  bucketName: string;
  notes: string;
  draws: number;
  drawsMonthly: string;
  split: SplitView[];
  planned: PlannedDrawView[];
}

export interface PlannedDrawView {
  id: string;
  name: string;
  amount: string;
  recurring: boolean;
  drawDate: string;
  interval: string;
  endDate: string;
  accountId: string;
  accountName: string;
  notes: string;
  monthly: string;
  schedule: string;
}

export interface HoldingView {
  id: string;
  name: string;
  ticker: string;
  kind: string;
  quantity: string;
  costBasis: string | null;
  avgCost: string;
  price: string | null;
  priceAt: string;
  priceStale: boolean;
  fixedPrice: boolean;
  value: string;
  gain: string | null;
  gainPercent: number | null;
  accountId: string;
  accountName: string;
  bucketId: string;
  bucketName: string;
  purchaseDate: string;
  assetClass: string;
  notes: string;
  trades: TradeView[];
}

export interface SleeveView {
  id: string;
  name: string;
  percent: string;
  assetClass: string;
  /** The holding this share of each top-up buys, or "" to keep it as cash. */
  holdingId: string;
}

export interface HoldingChoice {
  id: string;
  name: string;
  ticker: string;
  /** Whether it has a price a top-up can buy at. */
  priced: boolean;
}

export interface RetirementView {
  id: string;
  name: string;
  kind: string;
  institution: string;
  value: string;
  monthly: string;
  fromBudget: string;
  contributions: string;
  contribution: string | null;
  autoContribute: boolean;
  accruedThrough: string;
  sleeves: SleeveView[];
  holdings: number;
  holdingChoices: HoldingChoice[];
  /** What the employer adds in an ordinary month now, and in a year with the bonus. */
  employer: string;
  employerYearly: string;
  salary: string | null;
  raisePercent: string | null;
  bonusPercent: string | null;
  matchPercent: string | null;
  matchLimitPercent: string | null;
  basePercent: string | null;
  baseSalaryCap: string | null;
  baseYearly: string | null;
}

export interface ReconLineView {
  id: string;
  label: string;
  member: string;
  spentOn: string;
  amount: string;
  bucketId: string;
  bucketName: string;
  notes: string;
  splitGroup: string;
  splitTotal: string;
}

export interface ReconciliationView {
  id: string;
  card: string;
  cardAccountId: string;
  cardAccountName: string;
  bucketSourceId: string;
  spendSourceId: string;
  adjustAccounts: boolean;
  statementDate: string;
  balance: string;
  status: string;
  settledAt: string;
  notes: string;
  lines: ReconLineView[];
  linesTotal: string;
  spendSourceName: string;
  everydayTotal: string;
  bucketsTotal: string;
  refundsTotal: string;
  unaccounted: string;
  shortfalls: ShortView[];
}

export interface ShortView {
  bucketId: string;
  bucketName: string;
  needs: string;
  holds: string;
  short: string;
  whenShort: "" | "bucket" | "everyday" | "negative";
  coverBucketId: string;
}

/** How one short bucket is covered when a statement is settled. */
export interface Cover {
  bucketId: string;
  how: "bucket" | "everyday" | "negative";
  fromBucketId: string;
}

export interface EarnerView {
  owner: string;
  monthly: string;
  /** The share of the household's costs carried: chosen, or by income. */
  percent: number;
  /** The share of the household's income earned. */
  incomePercent: number;
  paychecksPerMonth: number;
  streams: number;
}

export interface GoalView {
  id: string;
  name: string;
  notes: string;
  bucketId: string;
  bucketName: string;
  target: string | null;
  saved: string;
  progress: number | null;
  remaining: string | null;
  /** `yyyy-mm-dd`, or empty when the goal has no date. */
  targetDate: string;
}

/** How a goal with a target and a date is doing, as of today on this machine. */
export interface GoalPaceView {
  id: string;
  status: "reached" | "on-track" | "behind" | "overdue" | "not-linked";
  monthsLeft: number;
  neededMonthly: string | null;
  /** Null when no budget line feeds the bucket. */
  goingIn: string | null;
  /** What the bucket will hold on the date. */
  projected: string;
  shortfall: string | null;
}

export interface GoalTotalsView {
  saved: string;
  target: string;
  withTarget: number;
  percent: number | null;
  remaining: string;
}

/** When a price can be met by the bucket behind it. */
export interface WhenView {
  status: "no-price" | "no-bucket" | "now" | "on" | "not-fed" | "out-of-reach";
  /** `yyyy-mm-dd` with "on", else empty. */
  date: string;
  months: number;
}

export interface WishView {
  id: string;
  name: string;
  price: string | null;
  link: string;
  priority: string;
  bucketId: string;
  bucketName: string;
  notes: string;
  addedOn: string;
  daysListed: number | null;
  /** Bought before anything else on the list. */
  alone: WhenView;
  /** The bucket holds the price today, but planned draws need it. */
  spokenFor: boolean;
  /** The wishes on the same bucket that come first, by name. */
  ahead: string[];
  /** Bought after those. */
  inTurn: WhenView;
}

export interface ClosedWishView {
  id: string;
  name: string;
  price: string | null;
  status: "bought" | "goal" | "planned" | "dropped";
  closedOn: string;
  paid: string | null;
  daysListed: number | null;
}

export interface WishlistView {
  wishes: WishView[];
  /** Newest first. */
  closed: ClosedWishView[];
  total: string;
  priced: number;
  coveredNow: number;
}

export interface DrawView {
  name: string;
  amount: string;
  occurrences: number;
  impact: string;
  schedule: string;
}

export interface BucketPlanView {
  id: string;
  name: string;
  current: string;
  projected: string;
  change: string;
  velocity: string | null;
  contributions: string;
  deductions: string;
  target: string | null;
  percent: number | null;
  monthsToGoal: number | null;
  draws: DrawView[];
}

export interface PlanningView {
  from: string;
  to: string;
  months: number;
  buckets: BucketPlanView[];
  current: string;
  contributions: string;
  deductions: string;
  projected: string;
  change: string;
}

export interface TemplateView {
  id: string;
  name: string;
  notes: string;
  savedAt: string;
  lines: number;
  monthly: string;
  againstNow: string;
}

export interface GroupView {
  key: string;
  name: string;
  amount: string;
  count: number;
  share: number;
}

export interface ChargeView {
  date: string;
  inferred: boolean;
  name: string;
  member: string;
  bucket: string;
  card: string;
  status: "open" | "settled";
  amount: string;
  reconciliationId: string;
  lineId: string;
  /** Who spent it as the charge says, "" for no one; `member` is how it is shown. */
  spentBy: string;
}

export interface PersonView {
  key: string;
  name: string;
  total: string;
  count: number;
  open: string;
  settled: string;
  everyday: string;
  fromBuckets: string;
  buckets: GroupView[];
  cards: GroupView[];
  items: GroupView[];
  months: GroupView[];
}

export interface SpendingView {
  valid: boolean;
  start: string;
  end: string;
  total: string;
  count: number;
  open: string;
  settled: string;
  fromBuckets: string;
  everyday: string;
  withdrawn: string;
  unattributed: string;
  average: string;
  undated: number;
  inferredDates: number;
  unitemized: string;
  missingSettlementHistory: number;
  undatedWithdrawals: number;
  people: GroupView[];
  /** One per row of `people`, in its order. */
  perPerson: PersonView[];
  items: GroupView[];
  months: GroupView[];
  cards: GroupView[];
  bucketSpending: GroupView[];
  withdrawals: GroupView[];
  transactions: ChargeView[];
  members: string[];
  familyMembers: string[];
}

export const spendingPeriods = [
  { value: "1m", label: "1 month" },
  { value: "3m", label: "3 months" },
  { value: "6m", label: "6 months" },
  { value: "1y", label: "1 year" },
  { value: "all", label: "All time" },
  { value: "custom", label: "Custom range" },
] as const;

export const spendingStatuses = [
  { value: "all", label: "Open and settled" },
  { value: "settled", label: "Settled only" },
  { value: "open", label: "Open only" },
] as const;

/** Today on this machine's calendar, as `yyyy-mm-dd`. */
export function localToday(): string {
  const d = new Date();
  const pad = (n: number) => String(n).padStart(2, "0");
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`;
}

export interface SpendingOptions {
  period: string;
  status: string;
  from: string;
  to: string;
  stats: string[];
  breakdowns: string[];
  limit: number;
}

/** A dashboard widget as stored. */
export interface Widget {
  id: string;
  kind: string;
  title: string;
  span: 1 | 2;
  refs: string[];
  options?: SpendingOptions;
}

export interface WidgetRow {
  id: string;
  name: string;
  note: string;
  kind: string;
  available: string | null;
  value: string;
  target: string | null;
  percent: number | null;
  owes: boolean;
}

export interface WidgetStat {
  key: string;
  label: string;
  money: boolean;
  value: string;
}

export interface WidgetBreakdown {
  key: string;
  label: string;
  frequency: boolean;
  rows: { name: string; amount: string; count: number; share: number }[];
  more: number;
}

export type Figures =
  | { type: "networth"; net: string; assets: string; debts: string; change: string | null; history: number[] }
  | { type: "rows"; rows: WidgetRow[]; total: string | null; missing: number }
  | {
      type: "retirement";
      total: string;
      roth: string;
      traditional: string;
      rothShare: number;
      rothContributions: string;
    }
  | {
      type: "reconciliation";
      daysSince: number | null;
      open: number;
      openBalance: string;
      year: number;
      yearSpending: string;
      yearBuckets: string;
    }
  | { type: "cashflow"; income: string; budgeted: string; left: string; percent: number | null }
  | {
      type: "credit";
      available: string;
      limit: string;
      count: number;
      recorded: number;
      utilisation: number | null;
    }
  | { type: "holdings"; value: string; basis: string; gain: string; percent: number | null; count: number }
  | {
      type: "spending";
      valid: boolean;
      period: string;
      count: number;
      stats: WidgetStat[];
      breakdowns: WidgetBreakdown[];
    }
  | { type: "unknown" };

export interface WidgetView extends Widget {
  label: string;
  page: string;
  figures: Figures;
}

export interface WidgetKind {
  kind: string;
  label: string;
  picks: "" | "buckets" | "accounts" | "goals";
  span: 1 | 2;
  description: string;
}

export interface Choice {
  id: string;
  name: string;
  value: string;
  target: string | null;
  percent: number | null;
  kind: string;
  owes: boolean;
}

export interface DashboardView {
  widgets: WidgetView[];
  isDefault: boolean;
  kinds: WidgetKind[];
  choices: { buckets: Choice[]; accounts: Choice[]; goals: Choice[] };
  suggested: { buckets: string[]; accounts: string[]; goals: string[] };
  defaultLayout: Widget[];
  historyDays: number;
}

export interface SnapshotImport {
  path: string;
  points: number;
  new: number;
  first: string;
  last: string;
  overlap: number;
}

export const spendingStatOptions = [
  { value: "total", label: "Itemized spending" },
  { value: "count", label: "Charges" },
  { value: "open", label: "Open charges" },
  { value: "settled", label: "Settled charges" },
  { value: "withdrawn", label: "Buckets withdrawn" },
  { value: "fromBuckets", label: "Bucket-funded" },
  { value: "everyday", label: "Everyday spending" },
  { value: "average", label: "Average charge" },
  { value: "unattributed", label: "Unattributed" },
] as const;

export const spendingBreakdownOptions = [
  { value: "people", label: "Who spent the most" },
  { value: "items", label: "Most frequent items" },
  { value: "months", label: "Monthly spending" },
  { value: "cards", label: "Spending by card" },
  { value: "bucketSpending", label: "Charges assigned to buckets" },
  { value: "withdrawals", label: "Actual bucket withdrawals" },
] as const;

export const spendingLimits = [3, 5, 10] as const;

/** A widget id in the shape the writer accepts: 32 lowercase hex. */
export function widgetId(): string {
  const bytes = new Uint8Array(16);
  crypto.getRandomValues(bytes);
  return Array.from(bytes, (b) => b.toString(16).padStart(2, "0")).join("");
}

export interface BankMapping {
  date: number | null;
  description: number | null;
  amount: number | null;
  debit: number | null;
  credit: number | null;
  category: number | null;
  kind: number | null;
  chargesNegative: boolean;
  dayFirst: boolean;
}

export interface ImportRow {
  line: number;
  date: string;
  description: string;
  category: string;
  kind: string;
  amount: string;
  charge: boolean;
  problem: string;
  value: string;
  duplicate: boolean;
  afterStatement: boolean;
  suggested: boolean;
  /** On an earlier statement's dates; only a bank fetch sets it. */
  earlier: boolean;
  /** From a bank connection: its id for the charge, and the bank's own words. */
  bankRef?: string;
  bankText?: string;
  /** Where this merchant's charges went last: a bucket id, "" for everyday. */
  suggestedBucket: string | null;
}

export interface ImportPreview {
  headers: string[];
  mapping: BankMapping;
  hadHeaders: boolean;
  notes: string[];
  rows: ImportRow[];
  charges: number;
  duplicates: number;
  setAside: number;
}

/** One movement of a bucket's cash, read back out of the change history. */
export interface BucketMovement {
  id: string;
  at: string;
  kind: "add" | "spend" | "move";
  action: string;
  label: string;
  delta: string;
  /** The bucket's cash just after. */
  balance: string;
  actor: string;
}

export interface BucketDetail {
  id: string;
  /** Newest first. */
  recent: BucketMovement[];
  recentFrom: string;
  /** Days of change history the monthly figures are averaged over. */
  historyDays: number;
  addedMonthly: string;
  spentMonthly: string;
  movedMonthly: string;
  /** From the daily snapshots, investments included. */
  growth: {
    fromAt: string;
    toAt: string;
    from: string;
    to: string;
    delta: string;
    monthly: string;
  } | null;
  /** Oldest first. */
  months: { month: string; end: string; change: string | null }[];
  /** Seconds since the epoch, and the bucket's total. */
  series: [number, number][];
}

export interface PaydayView {
  owner: string;
  total: string;
  adjustments: { id: string; delta: string }[];
}

export interface LedgerView {
  accounts: AccountView[];
  buckets: BucketView[];
  income: IncomeView[];
  budget: BudgetView[];
  holdings: HoldingView[];
  retirement: RetirementView[];
  reconciliations: ReconciliationView[];
  earners: EarnerView[];
  /** The split chosen on the Income page, and whether it is the one in use. */
  incomeSplit: { owner: string; percent: string }[];
  incomeSplitInUse: boolean;
  goals: GoalView[];
  goalTotals: GoalTotalsView;
  templates: TemplateView[];
  accountOrder: string[];
  /** Colour themes made for this ledger; which one is worn is chosen per device. */
  themes: ColorTheme[];
  /** Styles from the sponsor pack; which style is worn is chosen per device. */
  styles: PackStyle[];
  paydays: PaydayView[];
  members: string[];
  budgetTypes: string[];
  investmentTypes: string[];
  fixedTypes: { budget: string[]; investment: string[] };
  stale: boolean;
  loadedFrom: string;
}

export interface HistoryView {
  entries: HistoryEntry[];
  problems: string[];
  /** Machines whose history was left out: plain while encryption is on. */
  untrusted: { install: string; machine: string }[];
  shared: boolean;
}

export interface HistoryEntry {
  id: string;
  at: string;
  action: string;
  subject: string;
  name: string;
  actor: string;
  client: string;
  install: string;
  version: string;
  via: string;
  amount: string | null;
  changes: string[];
  /**
   * "ready" to undo, "undone" already, "redone" by undoing its undo (that
   * newer step is the one to undo), "changed" since, or "" when it cannot be.
   */
  undo: "" | "ready" | "undone" | "redone" | "changed";
  /** With "changed": why it cannot be undone. */
  undoBlocked: string;
  /** True for an entry that was itself an undo. */
  undoes: boolean;
}

/** One payday or planned draw on the cash-flow calendar. */
export interface CashEvent {
  source: "payday" | "draw";
  label: string;
  /** Positive in, negative out. */
  amount: string;
  accountId: string;
  account: string;
  /** False on an account with no running balance here, such as a card. */
  counted: boolean;
  /** True when no account was named and the usual one was taken. */
  assumed: boolean;
}

export interface CashAccountFlow {
  id: string;
  name: string;
  start: string;
  end: string;
  lowest: string;
  lowestOn: string;
  firstBelow: string | null;
  dailySpending: string;
  paidIn: string;
  paidOut: string;
  /** The balance at the end of each day, the first day first. */
  balances: string[];
}

export interface CashFlowView {
  from: string;
  to: string;
  floor: string;
  /** Only the days something lands on, earliest first. */
  days: { date: string; events: CashEvent[] }[];
  accounts: CashAccountFlow[];
  unplaced: { label: string; missing: "pay-date" | "account" | "draw-date" }[];
  /** The account taken for what names none; empty when nothing did. */
  assumed: string;
}

/** An edit, shaped the way the writer expects it. */
export type Op =
  | { op: "set"; kind: RecordKind; id: string; record: Record<string, unknown> }
  | { op: "delete"; kind: RecordKind; id: string }
  | { op: "bucket-adjust"; adjustments: { id: string; delta: string }[]; label: string }
  | { op: "bucket-deposit"; adjustments: { id: string; delta: string }[]; label: string }
  | { op: "bucket-spend"; id: string; amount: string; label: string }
  | { op: "buckets-link"; ids: string[]; accountId: string }
  | { op: "bucket-total"; id: string; amount: string }
  | { op: "bucket-move"; fromId: string; toId: string; amount: string }
  | {
      op: "trade";
      id: string;
      side: "buy" | "sell";
      quantity: string;
      price: string;
      notes: string;
    }
  | { op: "retirement-set"; id: string; record: Record<string, unknown> }
  | { op: "retirement-accrue"; id: string }
  | { op: "reconcile-set"; id: string; record: Record<string, unknown> }
  | { op: "reconcile-delete"; id: string }
  | { op: "reconcile-member"; id: string; lineId: string; member: string }
  | { op: "reconcile-settle"; id: string; cover?: Cover[] }
  | { op: "reconcile-undo"; id: string }
  | { op: "reconcile-import"; id: string; lines: Record<string, unknown>[] }
  | { op: "template-activate"; id: string; keepCurrent: boolean }
  | { op: "type-add"; list: "budget" | "investment"; name: string }
  | { op: "type-delete"; list: "budget" | "investment"; name: string }
  | { op: "dashboard-set"; dashboard: { v: 1; widgets: Widget[] } }
  | { op: "account-order-set"; order: string[] }
  | { op: "income-split-set"; shares: { owner: string; percent: string }[] }
  | { op: "theme-set"; theme: ColorTheme }
  | { op: "theme-delete"; id: string }
  | { op: "style-set"; style: PackStyle }
  | { op: "style-delete"; id: string }
  | { op: "review-delete"; id: string }
  | { op: "draw-set"; budgetId: string; id: string; record: Record<string, unknown> }
  | { op: "draw-delete"; budgetId: string; id: string }
  | { op: "wish-goal"; id: string; on: string }
  | { op: "wish-draw"; id: string; budgetId: string; date: string; on: string }
  | {
      op: "wish-buy";
      id: string;
      paid: string | null;
      bucketId: string;
      on: string;
      cover?: Cover;
    };

/** Token name to hex colour, for one mode. A token left out keeps the style's own. */
export type Palette = Record<string, string>;

/** A colour theme as stored in the ledger. An empty id saves it as new. */
export interface ColorTheme {
  id: string;
  name: string;
  light: Palette;
  dark: Palette;
}

/** What a pack style changes; anything left out keeps its base style's own. */
export interface Shape {
  font?: "mono" | "sans" | "humanist" | "geometric" | "serif" | "rounded";
  size?: number;
  corners?: number;
  density?: "compact" | "regular" | "roomy";
  lines?: number;
  headingCase?: "upper" | "normal";
  headingWeight?: number;
}

/** A style from the sponsor pack: its own stylesheet, or a built-in style it starts from. */
export interface PackStyle {
  id: string;
  name: string;
  base: "terminal" | "trading";
  shape: Shape;
  /** Its own rules, each scoped to this style's id, for light and dark alike. */
  css?: string;
  light?: Palette;
  dark?: Palette;
}

export type RecordKind =
  | "account"
  | "income"
  | "budget"
  | "bucket"
  | "holding"
  | "goal"
  | "wish"
  | "template";

export interface Applied {
  entry: HistoryEntry;
  queued: number;
  sync: unknown;
}

export interface Series {
  label: string;
  colour: string;
  points: [number, number][];
  fill?: boolean;
}

export interface TradeView {
  kind: string;
  quantity: string;
  price: string;
  total: string;
  at: string;
  notes: string;
}

export interface ProjectionPointView {
  month: number;
  value: string;
}

export interface ProjectionMonthView {
  value: string;
  /** Everything paid in so far, the employer's share included. */
  contributed: string;
  employer: string;
  growth: string;
}

export interface ProjectionLineView {
  rate: string;
  points: ProjectionPointView[];
  months: ProjectionMonthView[];
  value: string;
  contributed: string;
  employer: string;
  growth: string;
}

export interface ProjectionView {
  years: string;
  months: number;
  targetYear: number | null;
  startMonth: number;
  start: string;
  monthly: string;
  /** What employers add in an ordinary month now. */
  employer: string;
  /** True when raises, a bonus or an employer's share are projected. */
  planned: boolean;
  lines: ProjectionLineView[];
}

export interface Chart {
  points: [number, number, number, number][];
  price: number | null;
  dayHigh: number | null;
  dayLow: number | null;
  yearHigh: number | null;
  yearLow: number | null;
  currency: string;
  exchange: string;
  name: string;
  instrument: string;
  fetchedAt: number;
}

export interface Detail {
  ticker: string;
  range: string;
  chart: Chart | null;
  error: string;
  fromCache: boolean;
}

export const chartRanges = [
  { value: "5d", label: "5D" },
  { value: "1mo", label: "1M" },
  { value: "1y", label: "1Y" },
  { value: "5y", label: "5Y" },
] as const;

export interface Refreshed {
  attempted: number;
  priced: number;
  failed: number;
  errors: string[];
}

export const quotes = {
  refresh: () => invoke<Refreshed>("refresh_prices"),
  hasKey: () => invoke<boolean>("has_api_key"),
  saveKey: (key: string) => invoke<boolean>("save_api_key", { key }),
  forgetKey: () => invoke<boolean>("forget_api_key"),
};

export interface AiProvider {
  id: string;
  label: string;
  needsKey: boolean;
  hasKey: boolean;
}

export interface AiStatus {
  provider: string;
  model: string;
  endpoint: string;
  basePrompt: string;
  defaultBasePrompt: string;
  /** The rubric and answer format sent after the base prompt; not editable. */
  fixedPrompt: string;
  defaultModel: string;
  defaultEndpoint: string;
  previewed: boolean;
  ready: boolean;
  providers: AiProvider[];
}

export interface ReviewFigure {
  label: string;
  value: string;
}

export interface AreaScore {
  key: string;
  name: string;
  score: number;
  max: number;
  note: string;
}

export interface Improvement {
  title: string;
  detail: string;
  impact: "high" | "medium" | "low";
  area: string;
}

export interface AiReview {
  id: string;
  at: string;
  provider: string;
  model: string;
  score: number;
  summary: string;
  areas: AreaScore[];
  strengths: string[];
  improvements: Improvement[];
  figures: ReviewFigure[];
}

export interface AiPreview {
  provider: string;
  model: string;
  destination: string;
  system: string;
  message: string;
  figures: ReviewFigure[];
}

const day = () => ({ today: localToday(), offsetMinutes: -new Date().getTimezoneOffset() });

export const ai = {
  status: () => invoke<AiStatus>("ai_status"),
  saveSettings: (providerId: string, model: string, endpoint: string, basePrompt: string) =>
    invoke<AiStatus>("ai_save_settings", { providerId, model, endpoint, basePrompt }),
  saveKey: (providerId: string, key: string) => invoke<AiStatus>("ai_save_key", { providerId, key }),
  forgetKey: (providerId: string) => invoke<AiStatus>("ai_forget_key", { providerId }),
  models: (providerId: string, endpoint: string) =>
    invoke<string[]>("ai_models", { providerId, endpoint }),
  preview: () => invoke<AiPreview>("ai_preview", day()),
  acceptPreview: () => invoke<AiStatus>("ai_accept_preview"),
  run: () => invoke<AiReview>("ai_run", day()),
  reviews: () => invoke<AiReview[]>("ai_reviews"),
};

export interface BankAccountView {
  id: string;
  name: string;
  mask: string;
  kind: string;
  subtype: string;
  linked: string;
  linkedName: string;
  current: string | null;
  available: string | null;
}

export interface BankItemView {
  id: string;
  institution: string;
  connectedAt: string;
  fetchedAt: string;
  gathering: boolean;
  problem: string;
  needsSignIn: boolean;
  transactions: number;
  accounts: BankAccountView[];
}

export interface BankStatus {
  environment: string | null;
  keychain: boolean;
  items: BankItemView[];
}

export interface BankConnecting {
  state: "waiting" | "exited" | "connected" | "updated";
  message: string;
  item: BankItemView | null;
}

export interface BankFetched {
  items: {
    id: string;
    institution: string;
    added: number;
    changed: number;
    removed: number;
    gathering: boolean;
    problem: string;
    needsSignIn: boolean;
  }[];
}

export interface BalanceProposal {
  accountId: string;
  account: string;
  institution: string;
  bankAccount: string;
  from: string | null;
  to: string;
  availableCredit: string | null;
  /** The account holds what its buckets hold; shown, never applied. */
  fromBuckets: boolean;
}

/** Bank connections through Plaid, with the person's own keys. */
export const bank = {
  status: () => invoke<BankStatus>("bank_status"),
  saveKeys: (clientId: string, secret: string, environment: string) =>
    invoke<BankStatus>("bank_save_keys", { clientId, secret, environment }),
  forgetKeys: () => invoke<BankStatus>("bank_forget_keys"),
  connect: (item: string | null) => invoke<{ token: string; url: string }>("bank_connect", { item }),
  connectCheck: (token: string, item: string | null) =>
    invoke<BankConnecting>("bank_connect_check", { token, item }),
  link: (item: string, account: string, ledgerAccount: string) =>
    invoke<BankStatus>("bank_link", { item, account, ledgerAccount }),
  disconnect: (item: string) => invoke<BankStatus>("bank_disconnect", { item }),
  fetch: (only: string | null = null) => invoke<BankFetched>("bank_fetch", { only }),
  preview: (id: string, fetch: boolean) => invoke<ImportPreview>("bank_preview", { id, fetch }),
  import: (id: string, lines: Record<string, unknown>[]) =>
    invoke<Applied | null>("bank_import", { id, lines }),
  balances: () => invoke<BalanceProposal[]>("bank_balances"),
  applyBalances: (accounts: string[]) => invoke<number>("bank_apply_balances", { accounts }),
};

/** An earlier copy of the ledger the source of truth kept. */
export interface Saved {
  id: string;
  savedAt: string;
  size: number;
  current: boolean;
}

export interface RestorePoints {
  store: string;
  points: Saved[];
  note: string;
}

/** What making a document the ledger would bring, counted by kind. */
export interface DocumentReport {
  accounts: number;
  income: number;
  budget: number;
  buckets: number;
  holdings: number;
  goals: number;
  wishes: number;
  templates: number;
  reconciliations: number;
  skipped: string[];
  carried: string[];
}

export interface DocumentPreview {
  report: DocumentReport;
  /** Records the current ledger holds, all replaced. */
  replaces: number;
}

export const restore = {
  points: () => invoke<RestorePoints>("restore_points"),
  preview: (id: string) => invoke<DocumentPreview>("restore_preview", { id }),
  apply: (id: string) => invoke<DocumentReport>("restore_apply", { id }),
};

export const ledger = {
  read: () => invoke<LedgerView>("ledger"),
  /** Every goal with both a target and a date. */
  goalPaces: () => invoke<GoalPaceView[]>("goal_paces", { today: localToday() }),
  /** The wishlist, with when each could be bought as of today here. */
  wishlist: () => invoke<WishlistView>("wishlist", { today: localToday() }),
  /** Opens a wish's page in the person's own browser. */
  wishOpen: (id: string) => invoke<boolean>("wish_open", { id }),
  history: () => invoke<HistoryView>("history"),
  /** Reads one machine's plain history as it is and encrypts it in place. */
  historyTrust: (install: string) => invoke<number>("history_trust", { install }),
  /** Takes back the change one history entry records. */
  historyUndo: (id: string) => invoke<Applied>("history_undo", { id }),
  bucketDetail: (id: string) =>
    invoke<BucketDetail>("bucket_detail", {
      id,
      today: localToday(),
      offsetMinutes: -new Date().getTimezoneOffset(),
    }),
  /** Null when the edit was valid but had nothing to do. */
  apply: (op: Op) => invoke<Applied | null>("apply", { op }),
  projection: () => invoke<ProjectionView>("projection"),
  /** Both dates as `yyyy-mm-dd`; `from` is today on this machine's calendar. */
  planning: (from: string, to: string) => invoke<PlanningView>("planning", { from, to }),
  /** From today on this machine to `to`, warning of a balance below `floor`. */
  cashFlow: (to: string, floor: string) =>
    invoke<CashFlowView>("cash_flow", { from: localToday(), to, floor }),
  /** Periods end today on this machine, and settlements land on its days. */
  spending: (period: string, from: string, to: string, status: string) =>
    invoke<SpendingView>("spending", {
      period,
      from,
      to,
      status,
      today: localToday(),
      offsetMinutes: -new Date().getTimezoneOffset(),
    }),
  /** A bank export read against one statement; `mapping` overrides the guess. */
  transactionsPreview: (id: string, text: string, mapping: BankMapping | null) =>
    invoke<ImportPreview>("transactions_preview", { id, text, mapping }),
  setFamilyMembers: (names: string[]) => invoke<string[]>("set_family_members", { names }),
  dashboard: () =>
    invoke<DashboardView>("dashboard", {
      today: localToday(),
      offsetMinutes: -new Date().getTimezoneOffset(),
    }),
  /** True when today's point was taken; false when there already was one. */
  takeSnapshot: () => invoke<boolean>("take_snapshot", { today: localToday() }),
  pluginSnapshotsPath: () => invoke<string | null>("plugin_snapshots_path"),
  snapshotImportPreview: (path: string) => invoke<SnapshotImport>("snapshot_import_preview", { path }),
  snapshotImport: (path: string) => invoke<number>("snapshot_import", { path }),
  detail: (ticker: string, range: string, force = false) =>
    invoke<Detail>("holding_detail", { ticker, range, force }),
};

export const accountKinds = [
  { value: "checking", label: "Checking" },
  { value: "savings", label: "Savings" },
  { value: "investment", label: "Investment" },
  { value: "property", label: "Property" },
  { value: "vehicle", label: "Vehicle" },
  { value: "retirement-roth", label: "Retirement (Roth)" },
  { value: "retirement-traditional", label: "Retirement (Traditional)" },
  { value: "credit", label: "Credit card" },
  { value: "heloc", label: "HELOC" },
  { value: "loan", label: "Loan" },
  { value: "other", label: "Other" },
] as const;

export const frequencies = [
  { value: "weekly", label: "Weekly", perYear: 52 },
  { value: "biweekly", label: "Every 2 weeks", perYear: 26 },
  { value: "semimonthly", label: "Twice a month", perYear: 24 },
  { value: "monthly", label: "Monthly", perYear: 12 },
  { value: "quarterly", label: "Quarterly", perYear: 4 },
  { value: "annual", label: "Annually", perYear: 1 },
] as const;

/** Paychecks a year at this cadence; every two weeks when it is not known, as in the ledger. */
export function paychecksPerYear(frequency: string): number {
  return frequencies.find((f) => f.value === frequency)?.perYear ?? 26;
}

export const drawIntervals = [
  { value: "weekly", label: "Weekly" },
  { value: "biweekly", label: "Every 2 weeks" },
  { value: "monthly", label: "Monthly" },
  { value: "quarterly", label: "Quarterly" },
  { value: "every6months", label: "Every 6 months" },
  { value: "yearly", label: "Yearly" },
] as const;

export const assetClasses = [
  { value: "", label: "Work it out from the name" },
  { value: "us-large", label: "US large cap" },
  { value: "us-mid", label: "US mid cap" },
  { value: "us-small", label: "US small cap" },
  { value: "international", label: "International" },
  { value: "emerging", label: "Emerging markets" },
  { value: "bonds", label: "Bonds" },
  { value: "real-estate", label: "Real estate" },
  { value: "target-date", label: "Target date" },
  { value: "cash", label: "Cash" },
  { value: "crypto", label: "Crypto" },
  { value: "other", label: "Other" },
] as const;

export function frequencyLabel(value: string): string {
  return frequencies.find((f) => f.value === value)?.label ?? value;
}

export function kindLabel(kind: string): string {
  return accountKinds.find((k) => k.value === kind)?.label ?? kind;
}

/** Amounts arrive already rounded; this only adds the currency and grouping. */
export function money(value: string | null): string {
  if (value === null) return "—";
  const n = Number(value);
  if (!Number.isFinite(n)) return value;
  return n.toLocaleString(undefined, {
    style: "currency",
    currency: "USD",
    minimumFractionDigits: 2,
    maximumFractionDigits: 2,
  });
}

export function wholeMoney(value: string): string {
  const n = Number(value);
  if (!Number.isFinite(n)) return value;
  const whole = Math.abs(n).toFixed(0).replace(/\B(?=(\d{3})+(?!\d))/g, ",");
  return (n < 0 ? "−$" : "$") + whole;
}

/** A quantity, trimmed of the trailing zeros money keeps. */
export function units(value: string): string {
  const n = Number(value);
  if (!Number.isFinite(n)) return value;
  return n.toLocaleString(undefined, { maximumFractionDigits: 4 });
}

export function when(iso: string): string {
  if (!iso) return "";
  const at = new Date(iso);
  return Number.isNaN(at.getTime()) ? iso : at.toLocaleString();
}
