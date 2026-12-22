import { openPage, press } from "../support/app.mjs";

const rows = async () => (await $$("li.holding-row")).length;
const heading = (account) =>
  $(`//button[contains(@class,"group-head")][.//span[normalize-space()="${account}"]]`);

describe("holdings", () => {
  it("folds each account down to its total, and all of them at once", async () => {
    await openPage("Wealth", "Holdings");
    await browser.waitUntil(async () => (await rows()) === 4, { timeoutMsg: "4 holdings never showed" });

    await (await heading("Brokerage")).click();
    await browser.waitUntil(async () => (await rows()) === 1, { timeoutMsg: "Brokerage did not fold" });
    expect(await (await heading("Brokerage")).getAttribute("aria-expanded")).toBe("false");

    await press("Collapse all");
    await browser.waitUntil(async () => (await rows()) === 0, { timeoutMsg: "not everything folded" });
    await press("Expand all");
    await browser.waitUntil(async () => (await rows()) === 4, { timeoutMsg: "not everything unfolded" });
  });
});
