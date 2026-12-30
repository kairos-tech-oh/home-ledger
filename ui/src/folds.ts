// Which sections of a page are folded, kept on this machine so a page looks
// the way it was left when it is come back to.
import { SvelteSet } from "svelte/reactivity";

function saved(key: string): string[] {
  try {
    const kept = JSON.parse(localStorage.getItem(key) ?? "[]");
    return Array.isArray(kept) ? kept.filter((n) => typeof n === "string") : [];
  } catch {
    return [];
  }
}

/**
 * The sections of `page` that were clicked away from how they start: folded
 * where they start open, opened where they start folded.
 */
export function keptFolds(page: string) {
  const key = `home-ledger.${page}-folded`;
  const set = new SvelteSet<string>(saved(key));

  function keep() {
    try {
      localStorage.setItem(key, JSON.stringify([...set]));
    } catch {
      // Storage refused: folding still works for this visit.
    }
  }

  return {
    set: set as ReadonlySet<string>,
    toggle(section: string) {
      if (!set.delete(section)) set.add(section);
      keep();
    },
    /** Puts every one of `sections` in the set, or takes them all out. */
    setAll(sections: string[], on: boolean) {
      for (const s of sections) {
        if (on) set.add(s);
        else set.delete(s);
      }
      keep();
    },
  };
}
