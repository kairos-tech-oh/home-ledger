// The forms docs/STATUS.md lists as never submitted in the running app.
import {
  allShown,
  expectNoError,
  expectText,
  field,
  fill,
  fillDate,
  openPage,
  press,
  shows,
  yearsFromNow,
} from "../support/app.mjs";

describe("forms", () => {
  it("adds a bucket", async () => {
    await openPage("Wealth", "Buckets");
    await press("+ Bucket");
    await fill("Name", "Wedding");
    await (await field("Kept in")).selectByVisibleText("High-Yield Savings");
    await fill("Target", "5000");
    await press("Save");
    await expectNoError();
    await expectText("Wedding");
    // Buckets sit under the account they are kept in, which folds away.
    const [heading] = await allShown(
      '//button[contains(@class,"group-head")][.//span[normalize-space()="High-Yield Savings"]]',
    );
    if (!heading) throw new Error("no High-Yield Savings section on the Buckets page");
    await heading.click();
    await browser.waitUntil(async () => !(await shows("Wedding")), {
      timeoutMsg: "folding the section left its buckets showing",
    });
    await heading.click();
    await expectText("Wedding");
  });

  it("adds a goal saved in that bucket", async () => {
    await openPage("Plans", "Goals");
    await press("+ Goal");
    await fill("Name", "Wedding day");
    await fill("Target", "5000");
    await (await field("Saved in")).selectByVisibleText("Wedding");
    await fillDate("Wanted by", yearsFromNow(2));
    await press("Save");
    await expectText("Wedding day");
    await expectNoError();
    // The new bucket is empty and nothing in the budget feeds it.
    await expectText("nothing feeds its bucket");
  });

  it("saves the budget as a template and puts it back", async () => {
    await openPage("Cash flow", "Budget");
    await press("Templates");
    await fill("Save the budget you have now", "Before changes");
    await press("Save");
    await expectText("Before changes");
    await press("Put this back");
    await press("Put it back");
    await expectNoError();
  });
});
