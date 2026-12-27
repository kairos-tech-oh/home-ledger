// What a new ledger still needs, read from the ledger itself.
// Only whether to show the list is kept, and only on this machine.

import type { LedgerView } from "./ledger";

const KEY = "home-ledger.checklist";
const OFF_KEY = "home-ledger.checklist-off";

type Stage = "started" | "done";

export interface Step {
  /** The page it is done on, as the menu knows it. */
  page: string;
  /** That page's name in the menu. */
  where: string;
  title: string;
  hint: string;
  /** What the pop-up says once it is done. */
  finished: string;
  done: boolean;
  optional: boolean;
}

/** In the guide's order: a bucket has to be kept in an account. */
export function stepsOf(view: LedgerView): Step[] {
  return [
    {
      page: "income",
      where: "Income",
      title: "Set up income",
      hint: "Add each paycheck or other regular income.",
      finished: "Your income is set up",
      done: view.income.length > 0,
      optional: false,
    },
    {
      page: "accounts",
      where: "Accounts",
      title: "Set up accounts",
      hint: "Add where your money is now, and what you owe.",
      finished: "Your first account is in",
      done: view.accounts.length > 0,
      optional: false,
    },
    {
      page: "budget",
      where: "Budget",
      title: "Set up a budget",
      hint: "Add a line for each kind of spending.",
      finished: "Your budget is started",
      done: view.budget.length > 0,
      optional: false,
    },
    {
      page: "savings",
      where: "Buckets",
      title: "Set up buckets",
      hint: "Say what the cash in each account is for.",
      finished: "Your first bucket is ready",
      done: view.buckets.length > 0,
      optional: false,
    },
    {
      page: "reconcile",
      where: "Statements",
      title: "Add your first transaction",
      hint: "Add a card statement, then put a charge on it.",
      finished: "Your first transaction is in",
      done: view.reconciliations.some((r) => r.lines.length > 0),
      optional: true,
    },
  ];
}

function stage(): Stage | null {
  try {
    const v = localStorage.getItem(KEY);
    return v === "started" || v === "done" ? v : null;
  } catch {
    return null;
  }
}

function keep(next: Stage) {
  try {
    localStorage.setItem(KEY, next);
  } catch {
    // Not kept: a ledger still missing a step brings the list back next time.
  }
}

function storedOn(): boolean {
  try {
    return localStorage.getItem(OFF_KEY) === null;
  } catch {
    return true;
  }
}

/** The switch in Settings. Off hides the list and its pop-ups. */
export const checklist = $state({ on: storedOn() });

export function setChecklist(on: boolean) {
  checklist.on = on;
  try {
    if (on) localStorage.removeItem(OFF_KEY);
    else localStorage.setItem(OFF_KEY, "1");
  } catch {
    // Not kept past this session; the switch still works.
  }
}

/** Whether this ledger has a list to follow. A ledger already set up never starts one. */
export function wantsChecklist(steps: Step[]): boolean {
  const now = stage();
  if (now !== null) return now === "started";
  if (steps.every((s) => s.done || s.optional)) return false;
  keep("started");
  return true;
}

/** Follows the guide, so the optional step is offered even when the rest is done. */
export function startChecklist() {
  if (stage() === null) keep("started");
}

export function finishChecklist() {
  keep("done");
}
