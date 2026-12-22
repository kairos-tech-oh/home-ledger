// Whether each screen shows cards or a table, kept on this machine so leaving a
// screen and coming back finds it as it was left.

export type Layout = "cards" | "table" | "flow";

const KEY = "home-ledger.layouts";

function stored(): Record<string, Layout> {
  try {
    const raw = JSON.parse(localStorage.getItem(KEY) ?? "{}");
    return raw && typeof raw === "object" ? raw : {};
  } catch {
    return {};
  }
}

/** The layout last chosen on `screen`, or `fallback` if none was. */
export function layoutOf(screen: string, fallback: Layout): Layout {
  const v = stored()[screen];
  return v === "cards" || v === "table" || v === "flow" ? v : fallback;
}

/** Remembers `layout` for `screen` and returns it, for `view = keepLayout(...)`. */
export function keepLayout(screen: string, layout: Layout): Layout {
  try {
    localStorage.setItem(KEY, JSON.stringify({ ...stored(), [screen]: layout }));
  } catch {
    // Not kept past this visit; the switch still works.
  }
  return layout;
}
