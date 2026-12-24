// Choosing how the household's costs are split between earners.
import { expectNoError, expectText, fill, openPage, press } from "../support/app.mjs";

describe("income split", () => {
  it("splits costs as chosen, then by income again", async () => {
    await openPage("Cash flow", "Income");
    await expectText("Costs are split by income:");

    await press("Change split");
    await (await $('//input[@type="radio"][@value="custom"]')).click();
    await fill("Alex, %", "50");
    await fill("Jordan, %", "40");
    await expectText("the shares must add up to 100%");
    await fill("Jordan, %", "50");
    await press("Save");
    await expectNoError();
    await expectText("Costs are split as chosen:");
    await expectText("Alex 50.0%");

    await press("Change split");
    await (await $('//input[@type="radio"][@value="income"]')).click();
    await press("Save");
    await expectNoError();
    await expectText("Costs are split by income:");
  });
});
