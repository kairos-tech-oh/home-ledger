// The supporters list, read from SUPPORTERS.md at the top of the repository
// when the app is built, so the repository and the app show the same names.
import raw from "../../SUPPORTERS.md?raw";

export interface Supporters {
  patrons: string[];
  supporters: string[];
}

/** The "- " lines under "## Patrons" and "## Supporters"; comments skipped. */
export function parseSupporters(text: string): Supporters {
  const out: Supporters = { patrons: [], supporters: [] };
  let list: string[] | null = null;
  for (const line of text.replace(/<!--[\s\S]*?-->/g, "").split(/\r?\n/)) {
    const heading = line.match(/^##\s+(.+?)\s*$/);
    if (heading) {
      const name = heading[1].toLowerCase();
      list = name === "patrons" ? out.patrons : name === "supporters" ? out.supporters : null;
      continue;
    }
    const entry = line.match(/^\s*[-*]\s+(.+?)\s*$/);
    if (list && entry) list.push(entry[1]);
  }
  return out;
}

export const supporters = parseSupporters(raw);
