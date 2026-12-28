import { expectNoError, expectText, openPage } from "../support/app.mjs";

const pages = [
  ["Wealth", "Accounts"],
  ["Wealth", "Holdings"],
  ["Wealth", "Retirement"],
  ["Wealth", "Buckets"],
  ["Cash flow", "Income"],
  ["Cash flow", "Budget"],
  ["Cash flow", "Statements"],
  ["Cash flow", "Spending"],
  ["Plans", "Goals"],
  ["Plans", "Wishlist"],
  ["Plans", "Planning"],
  ["Ledger", "History"],
  ["Ledger", "Settings"],
  ["Dashboard"],
];

describe("every page", () => {
  it("opens on the invented household's figures", async () => {
    // Digits only: the currency sign's place depends on the system locale.
    await expectText("322,849.20");
    await expectNoError();
  });

  for (const [group, page] of pages) {
    it(`opens ${page ?? group} without an error`, async () => {
      await openPage(group, page);
      await expectNoError();
    });
  }
});
