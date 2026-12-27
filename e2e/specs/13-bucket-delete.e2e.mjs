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

const onCard = async (name, title) => {
  const [b] = await allShown(
    `//article[contains(concat(" ", @class, " "), " card ")][.//button[normalize-space()="${name}"]]//button[@title="${title}"]`,
  );
  if (!b) throw new Error(`no "${title}" button on the ${name} card`);
  await b.click();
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
