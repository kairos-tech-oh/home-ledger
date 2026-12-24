// A retirement plan with pay and an employer's share, and weights that buy
// the account's holdings.
import { allShown, expectNoError, expectText, fill, openPage, press } from "../support/app.mjs";

/** The "Buys" choice of the plan's first weight. */
async function buys() {
  const [select] = await allShown('//select[@aria-label="Buys"]');
  if (!select) throw new Error("no Buys choice on the plan");
  return select;
}

/** Opens the Plan form of the retirement account with this name. */
async function planOf(name) {
  const [button] = await allShown(
    `//*[contains(concat(" ", @class, " "), " row ") or contains(concat(" ", @class, " "), " card ")][.//*[normalize-space()="${name}"]]//button[normalize-space()="Plan"]`,
  );
  if (!button) throw new Error(`no Plan button for ${name}`);
  await button.click();
  await expectText(`Plan for ${name}`);
}

describe("retirement", () => {
  it("adds the employer's share and redraws the projection at once", async () => {
    await openPage("Wealth", "Retirement");
    await expectText("Contributions are held flat");

    await planOf("Alex 401(k)");
    // 750 a month of 150,000 is 6%: matched to 5% (625), plus 3% of pay
    // counted up to 100,000 (250).
    await fill("Salary a year, $", "150000");
    await fill("Raise each year, %", "3");
    await fill("Matches, % of what you put in", "100");
    await fill("On up to, % of salary", "5");
    await fill("Adds, % of salary", "3");
    await fill("Counting salary up to, $", "100000");
    // 7,500 match and 3,000 contribution a year, worked out before saving.
    await expectText("$10,500.00");
    await press("Save");
    await expectNoError();

    await expectText("$875.00 from the employer");
    // The chart below follows the save without leaving the page.
    await expectText("from employers");
    await expectText("Raises, bonuses and employer shares follow each account's plan");
  });

  it("points a weight at a holding, so top-ups buy it", async () => {
    await planOf("Jordan Roth IRA");
    await (await buys()).selectByVisibleText("Buys VFFVX");
    await expectText("Each automatic top-up buys 100.00% into the holdings named");
    await press("Save");
    await expectNoError();

    await planOf("Jordan Roth IRA");
    const chosen = await (await buys()).getValue();
    if (!chosen) throw new Error("the weight forgot the holding it buys");
    await press("Cancel");
  });
});
