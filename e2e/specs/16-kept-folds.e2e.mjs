// Sections folded on a page are still folded after a visit to another one, and
// a budget line shows what the bucket it feeds comes to.
import { allShown, expectNoError, expectText, openPage, press } from "../support/app.mjs";

const headings = () => allShown('//button[contains(@class,"group-head")]');
const states = async () => {
  const out = [];
  for (const h of await headings()) out.push(await h.getAttribute("aria-expanded"));
  return out;
};

describe("folded sections", () => {
  for (const page of [
    ["Cash flow", "Budget"],
    ["Wealth", "Accounts"],
  ]) {
    it(`stay folded on ${page[1]} after going to another page`, async () => {
      await openPage(...page);
      // The view is kept from one spec to the next, and Flow has no headings.
      if (page[1] === "Budget") await press("Table");
      const before = await states();
      if (before[0] !== "true") throw new Error("the first section did not start open");
      await (await headings())[0].click();
      const folded = ["false", ...before.slice(1)].join();
      await browser.waitUntil(async () => (await states()).join() === folded, {
        timeoutMsg: "the first section did not fold",
      });
      await openPage("Plans", "Goals");
      await openPage(...page);
      await browser.waitUntil(async () => (await states()).join() === folded, {
        timeoutMsg: "the sections did not stay as they were left",
      });
      await (await headings())[0].click();
      await expectNoError();
    });
  }
});

describe("a budget line that feeds a bucket", () => {
  for (const view of ["Table", "Cards"]) {
    it(`shows the bucket's total in ${view}`, async () => {
      await openPage("Cash flow", "Budget");
      await press(view);
      await expectText("Vacation total $");
    });
  }
});
