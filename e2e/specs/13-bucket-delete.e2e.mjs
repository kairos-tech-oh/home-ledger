// A bucket that still holds money is deleted by moving the money first.
import {
  allShown,
  expectNoError,
  expectText,
  field,
  fill,
  openPage,
  press,
  shows,
} from "../support/app.mjs";

/** Clicks a card's button once it shows and can be pressed: a card just saved
 * is drawn, and its buttons freed, a moment after the form closes. */
const onCard = async (name, title) => {
  const selector = `//article[contains(concat(" ", @class, " "), " card ")][.//button[normalize-space()="${name}"]]//button[@title="${title}"]`;
  let found;
  await browser.waitUntil(
    async () => {
      [found] = await allShown(selector);
      return found !== undefined && (await found.isEnabled());
    },
    { timeoutMsg: `no "${title}" button to press on the ${name} card` },
  );
  await found.click();
};

describe("deleting a bucket", () => {
  it("moves what it holds to another bucket, then deletes it", async () => {
    await openPage("Wealth", "Buckets");
    await press("+ Bucket");
    await fill("Name", "Spare change");
    await (await field("Kept in")).selectByVisibleText("High-Yield Savings");
    await press("Save");
    await expectNoError();

    await onCard("Spare change", "Set balance");
    await fill("Amount", "120");
    await press("Confirm");
    await expectNoError();

    await onCard("Spare change", "Delete");
    await expectText("It holds $120.00, which moves to another bucket first.");
    await (await field("Move $120.00 to")).selectByIndex(1);
    await press("Move and delete");
    await expectNoError();
    await browser.waitUntil(async () => !(await shows("Spare change")), {
      timeoutMsg: "the bucket was still listed after deleting it",
    });
  });
});
