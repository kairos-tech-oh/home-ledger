// Putting back an earlier copy of the ledger from the History page.
import {
  allShown,
  button,
  expectNoError,
  expectText,
  field,
  fill,
  openPage,
  press,
  shows,
} from "../support/app.mjs";

describe("earlier copies", () => {
  it("puts back the copy saved before a mistake", async () => {
    await openPage("Wealth", "Buckets");
    await press("+ Bucket");
    await fill("Name", "Mistake");
    await (await field("Kept in")).selectByVisibleText("High-Yield Savings");
    await press("Save");
    await expectText("Mistake");

    await openPage("Ledger", "History");
    await (await $('//button[contains(normalize-space(),"Earlier copies")]')).click();
    // The newest earlier copy: the one saved just before the mistake.
    await button("Look");
    const looks = await allShown('//button[normalize-space()="Look"]');
    await looks[0].click();
    await expectText("This copy holds");
    await press("Put this copy back");
    await expectText("That copy is the ledger again");
    await expectNoError();

    await openPage("Wealth", "Buckets");
    await expectText("Emergency Fund");
    expect(await shows("Mistake")).toBe(false);
  });
});
