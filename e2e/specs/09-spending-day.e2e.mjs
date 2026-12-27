// The daily spending calendar on the Spending page: a day's charges on click.
import { allShown, expectNoError, field, openPage } from "../support/app.mjs";

describe("daily spending", () => {
  it("lists a day's charges when its square is clicked", async () => {
    await openPage("Cash flow", "Spending");
    // All time, so the invented charges fall inside the window whatever today is.
    await (await field("Period")).selectByVisibleText("All time");
    await browser.waitUntil(
      async () => (await allShown("rect.day.l1, rect.day.l2, rect.day.l3, rect.day.l4")).length > 0,
      { timeoutMsg: "no day with spending showed" },
    );
    const busy = await allShown("rect.day.l1, rect.day.l2, rect.day.l3, rect.day.l4");
    // A click on an SVG square, sent the way a pointer sends it.
    await browser.execute((el) => el.dispatchEvent(new MouseEvent("click", { bubbles: true })), busy[0]);
    await browser.waitUntil(async () => (await allShown(".day-charges li")).length > 0, {
      timeoutMsg: "the day's charges never showed",
    });
    await expectNoError();
  });
});
