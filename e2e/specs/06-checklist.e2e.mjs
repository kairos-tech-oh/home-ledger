// The getting-started checklist, on a ledger with only its income set up.
import { button, expectNoError, expectText, field, fill, openPage, press, shows } from "../support/app.mjs";

describe("the getting-started checklist", () => {
  // The webview keeps this between runs on one machine, so start it over.
  before(async () => {
    await browser.execute(() => {
      localStorage.removeItem("home-ledger.checklist");
      localStorage.removeItem("home-ledger.checklist-off");
      location.reload();
    });
    await expectText("Getting started");
  });

  it("ticks what the ledger already has", async () => {
    await expectText("1 of 4 done");
    if (await shows("Go to Income")) throw new Error("income is done but still offered");
  });

  it("points from a finished step to the next one", async () => {
    await press("Go to Accounts");
    await press("+ Account");
    await fill("Name", "Everyday Checking");
    await fill("Cash balance", "1000");
    await press("Save");
    await expectText("Your first account is in");
    await press("Go to Budget");
    await button("+ Line");
    await expectNoError();
  });

  it("does not repeat itself for a second item of the same kind", async () => {
    await openPage("Cash flow", "Income");
    await press("+ Stream");
    await fill("Name", "Side work");
    await press("A month");
    await fill("Monthly total", "200");
    await press("Save");
    await expectText("Side work");
    if (await shows("Your income is set up")) throw new Error("the pop-up came up again");
  });

  it("offers a first transaction once the rest is done", async () => {
    await openPage("Cash flow", "Budget");
    await press("+ Line");
    await fill("Name", "Groceries");
    await fill("Monthly amount", "400");
    await press("Save");
    await press("Go to Buckets");
    await press("+ Bucket");
    await fill("Name", "Rainy day");
    await (await field("Kept in")).selectByVisibleText("Everyday Checking");
    await press("Save");
    await expectText("Everything you need is set up");
    await press("Stay on this page");
    await openPage("Dashboard");
    await expectText("Ready to use");
  });

  it("stays hidden once hidden, until Settings turns it back on", async () => {
    await press("Hide this checklist");
    await browser.execute(() => location.reload());
    await button("Customize");
    if (await shows("Getting started")) throw new Error("the checklist came back");
    await openPage("Ledger", "Settings");
    await (await $("#checklist")).click();
    await openPage("Dashboard");
    await expectText("Getting started");
  });
});
