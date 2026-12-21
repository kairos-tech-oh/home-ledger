// Whether the first-run guide is under way, kept on this machine. It starts
// for a ledger with nothing in it, and once started it stays until finished,
// so closing the app halfway through comes back to it.

import type { LedgerView } from "./ledger";

const KEY = "home-ledger.guide";

type Stage = "started" | "done";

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
    // Not kept: an empty ledger brings the guide back next time, which is fine.
  }
}

/** A ledger nobody has started on: nothing earned, held, budgeted or saved. */
export function isEmpty(view: LedgerView): boolean {
  return (
    view.income.length === 0 &&
    view.accounts.length === 0 &&
    view.budget.length === 0 &&
    view.buckets.length === 0
  );
}

/** Whether to show the guide for this ledger. Marks it started when it is. */
export function wantsGuide(view: LedgerView): boolean {
  const now = stage();
  if (now === "done") return false;
  if (now === "started") return true;
  if (!isEmpty(view)) return false;
  keep("started");
  return true;
}

export function finishGuide() {
  keep("done");
}
