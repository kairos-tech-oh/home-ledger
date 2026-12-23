// Small helpers for driving the screens by what a person sees: page names,
// button text and field labels.

/** The last element matching this that is on show. Selectors here often
 * match more than one (a closed menu, the page behind a dialog), and
 * WebdriverIO refuses a selector that matches more than one element. The
 * last is the one in an open dialog, which is drawn after the page. */
async function shown(selector, what) {
  let found;
  await browser.waitUntil(
    async () => {
      found = undefined;
      for (const el of await $$(selector)) if (await el.isDisplayed()) found = el;
      return found !== undefined;
    },
    { timeoutMsg: `${what} never showed` },
  );
  return found;
}

/** Every element matching this that is on show, in page order. */
export async function allShown(selector) {
  const out = [];
  for (const el of await $$(selector)) if (await el.isDisplayed()) out.push(el);
  return out;
}

/** Opens a page from the menu: a group such as "Wealth", then its page. */
export async function openPage(group, page = group) {
  const head = await shown(
    `//nav[@aria-label="Pages"]//button[contains(@class,"group")][starts-with(normalize-space(),"${group}")]`,
    `the "${group}" menu`,
  );
  if (page === group) {
    await head.click();
  } else {
    const item = `//nav[@aria-label="Pages"]//*[@role="menuitem"][normalize-space()="${page}"]`;
    const open = async () => {
      for (const el of await $$(item)) if (await el.isDisplayed()) return el;
      return null;
    };
    // The menu opens on hover and toggles on click, so try until it shows.
    for (let i = 0; i < 4 && !(await open()); i++) {
      if (i % 2 === 0) await head.moveTo();
      else await head.click();
      await browser.pause(250);
    }
    await (await shown(item, `"${page}" in the menu`)).click();
  }
  await browser.pause(500);
}

/** The button whose text is exactly this. */
export const button = (text) => shown(`//button[normalize-space()="${text}"]`, `the "${text}" button`);

export async function press(text) {
  const b = await button(text);
  await b.waitForClickable();
  await b.click();
}

/** The input, select or text area inside the field labelled with this text. */
export const field = (label) =>
  shown(
    `//label[.//span[normalize-space()="${label}"]]//*[self::input or self::select or self::textarea]`,
    `the "${label}" field`,
  );

export async function fill(label, value) {
  await (await field(label)).setValue(value);
}

/** Sets a date field to `yyyy-mm-dd`. Typing into one is read differently
 * from one webview to the next, so the value is set the way a picker sets it. */
export async function fillDate(label, iso) {
  const input = await field(label);
  await browser.execute(
    (el, value) => {
      el.value = value;
      el.dispatchEvent(new Event("input", { bubbles: true }));
      el.dispatchEvent(new Event("change", { bubbles: true }));
    },
    input,
    iso,
  );
}

/** `yyyy-mm-dd`, this many years from today on this machine. */
export function yearsFromNow(years) {
  const d = new Date();
  d.setFullYear(d.getFullYear() + years);
  const pad = (n) => String(n).padStart(2, "0");
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`;
}

/** Fails if the page shows an error message. */
export async function expectNoError() {
  const shownErrors = [];
  for (const e of await $$(".error")) if (await e.isDisplayed()) shownErrors.push(await e.getText());
  if (shownErrors.length) throw new Error(`the page shows an error: ${shownErrors.join(" | ")}`);
}

const visibleText = () => browser.execute(() => document.body.innerText.replace(/\s+/g, " "));

/** Waits for this text to show anywhere on the page. */
export async function expectText(text) {
  await browser.waitUntil(async () => (await visibleText()).includes(text), {
    timeoutMsg: `"${text}" never appeared`,
  });
}

/** Whether this text shows anywhere on the page now. */
export async function shows(text) {
  return (await visibleText()).includes(text);
}
