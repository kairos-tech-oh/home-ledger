// Income typed per paycheck: every two weeks is 26 a year, not 24.
import { expectNoError, expectText, fill, openPage, press } from "../support/app.mjs";

describe("income per paycheck", () => {
  it("works the monthly total out from a paycheck every two weeks", async () => {
    await openPage("Cash flow", "Income");
    await press("+ Stream");
    await fill("Name", "Weekend shifts");
    await fill("Each paycheck", "1500");
    await expectText("26 paychecks a year: $1,500.00 each is $3,250.00 a month on average.");
    await press("Save");
    await expectNoError();
    await expectText("Weekend shifts");
    await expectText("$3,250.00");
    await expectText("$1,500.00 per paycheck");
  });
});
