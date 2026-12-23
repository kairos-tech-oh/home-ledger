// The cash-flow calendar: a stream with a payday lands on it.
import { allShown, expectNoError, expectText, field, openPage, press } from "../support/app.mjs";

/** Today on this machine, `yyyy-mm-dd`. */
function today() {
  const d = new Date();
  const pad = (n) => String(n).padStart(2, "0");
  return `${d.getFullYear()}-${pad(d.getMonth() + 1)}-${pad(d.getDate())}`;
}

describe("cash-flow calendar", () => {
  it("lists a stream with no payday, then places it once it has one", async () => {
    await openPage("Cash flow", "Calendar");
    await expectText("Not on the calendar");
    await expectText("no payday set");
    await expectNoError();

    await openPage("Cash flow", "Income");
    await press("Edit");
    // Date fields read typing differently from one webview to the next, so
    // the value is set the way a picker sets it.
    const payday = await field("A payday");
    await browser.execute(
      (el, value) => {
        el.value = value;
        el.dispatchEvent(new Event("input", { bubbles: true }));
        el.dispatchEvent(new Event("change", { bubbles: true }));
      },
      payday,
      today(),
    );
    await press("Save");
    await expectNoError();

    await openPage("Cash flow", "Calendar");
    await browser.waitUntil(async () => (await allShown(".day .in")).length > 0, {
      timeoutMsg: "no payday showed on the calendar",
    });
    // A day with a payday shows what came in, went out and the difference,
    // and opens everything on it when clicked.
    const paidIn = (await allShown(".day .in"))[0];
    await (await paidIn.parentElement()).click();
    await expectText("Balances at the end of the day");
    await expectNoError();
  });
});
