// Turning encryption on, changing the passphrase, and replacing the recovery
// code, through Settings > Security as a person would.
import { expectNoError, expectText, fill, openPage, press } from "../support/app.mjs";

const FIRST = "correct horse battery staple";
const SECOND = "a different passphrase entirely";

async function savedTheCode() {
  await expectText("Save your recovery code");
  const code = await (await $("p.code")).getText();
  const tick = await $$('//label[.//span[contains(normalize-space(),"I have saved the recovery code")]]//input');
  await tick[0].click();
  await press("Done");
  return code;
}

describe("encryption", () => {
  let firstCode = "";

  it("turns on with a passphrase and shows the recovery code once", async () => {
    await openPage("Ledger", "Settings");
    await press("Security");
    await press("Turn on encryption…");
    await fill("Passphrase (at least 10 characters)", FIRST);
    await fill("The same again", FIRST);
    await press("Turn on encryption");
    firstCode = await savedTheCode();
    expect(firstCode.length).toBeGreaterThan(20);
    await expectText("On.");
    await expectNoError();
  });

  it("changes the passphrase after checking the current one", async () => {
    await press("Change passphrase…");
    await fill("Current passphrase", "not the passphrase");
    await fill("New passphrase (at least 10 characters)", SECOND);
    await fill("The new one again", SECOND);
    await press("Change passphrase");
    await expectText("does not open this ledger");

    await fill("Current passphrase", FIRST);
    await press("Change passphrase");
    await expectText("The passphrase is changed");
    await expectNoError();
  });

  it("makes a new recovery code, shown once, after the new passphrase", async () => {
    await press("New recovery code…");
    await fill("Passphrase", SECOND);
    await press("Make a new recovery code");
    const newCode = await savedTheCode();
    expect(newCode).not.toBe(firstCode);
    await expectText("The old recovery code no longer opens your ledger");
  });
});
