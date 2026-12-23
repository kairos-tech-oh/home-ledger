// Taking back one change from the History page.
import { expectNoError, expectText, fill, openPage, press, shows } from "../support/app.mjs";

describe("undo", () => {
  it("undoes making a goal, and says so in the history", async () => {
    await openPage("Plans", "Goals");
    await press("+ Goal");
    await fill("Name", "Patio");
    await press("Save");
    await expectText("Patio");

    await openPage("Ledger", "History");
    // Open the entry that made it, to show its undo.
    const row = await $('//div[contains(@class,"entry")][.//span[normalize-space()="Patio"]]');
    await row.waitForDisplayed();
    await row.click();
    await press("Undo this change…");
    await expectText("Deletes Patio again.");
    await press("Undo it");
    await expectNoError();
    await expectText("undone");

    await openPage("Plans", "Goals");
    await browser.waitUntil(async () => !(await shows("Patio")), {
      timeoutMsg: "the goal was still there after its undo",
    });
  });

  it("undoes the undo, which brings the goal back", async () => {
    await openPage("Ledger", "History");
    const step = await $(
      '//div[contains(@class,"entry")][.//span[normalize-space()="Patio"]][.//span[contains(@class,"tag")][normalize-space()="undo"]]',
    );
    await step.waitForDisplayed();
    await step.click();
    await press("Undo this change…");
    await press("Undo it");
    await expectNoError();
    // The goal that was made is put back, so that newest step is now the one to undo.
    await expectText("redone");

    await openPage("Plans", "Goals");
    await expectText("Patio");
  });
});
