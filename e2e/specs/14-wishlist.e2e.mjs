// A wish is added, says when it can be bought, and leaves the list each way.
import {
  expectNoError,
  expectText,
  field,
  fill,
  openPage,
  press,
  shows,
} from "../support/app.mjs";

const add = async (name, price, priority) => {
  await press("+ Wish");
  await fill("Name", name);
  await fill("Price", price);
  await (await field("Priority")).selectByVisibleText(priority);
  await (await field("Buy it from")).selectByVisibleText("Vacation");
  await press("Save");
  await expectNoError();
  await expectText(name);
};

const onCard = async (name, text) => {
  const b = await $(
    `//article[contains(concat(" ", @class, " "), " card ")][.//*[normalize-space()="${name}"]]//button[normalize-space()="${text}"]`,
  );
  await b.waitForClickable();
  await b.click();
};

const gone = (name) =>
  browser.waitUntil(async () => !(await shows(name)), {
    timeoutMsg: `${name} was still on the list`,
  });

describe("the wishlist", () => {
  it("says what the bucket covers, and what the wish ahead holds up", async () => {
    await openPage("Plans", "Wishlist");
    await add("Snorkel set", "120", "High");
    await expectText("Vacation covers this now");
    await add("Carry-on case", "3150", "Low");
    await expectText("If Snorkel set comes first");
  });

  it("refuses a link that is not a web page", async () => {
    await onCard("Snorkel set", "Edit");
    await fill("Link", "file:///etc/hosts");
    await press("Save");
    await expectText("not a web address");
    await fill("Link", "shop.example/snorkel");
    await press("Save");
    await expectText("Open page");
  });

  it("makes a wish a goal", async () => {
    await onCard("Carry-on case", "Make it a goal");
    await press("Create the goal");
    await gone("Carry-on case");
    await openPage("Plans", "Goals");
    await expectText("Carry-on case");
  });

  it("drops a wish and puts it back", async () => {
    await openPage("Plans", "Wishlist");
    await onCard("Snorkel set", "Drop");
    await gone("Snorkel set");
    await press("▸ Off the list 2");
    await expectText("Dropped");
    // The dropped one: the goal's row is in the same list.
    const back = await $(
      '//li[.//*[normalize-space()="Snorkel set"]]//button[normalize-space()="Put back"]',
    );
    await back.click();
    await expectText("Vacation covers this now");
  });

  it("buys a wish out of its bucket", async () => {
    await onCard("Snorkel set", "Bought");
    await (await field("Take it out of")).selectByIndex(1);
    await press("Mark it bought");
    await expectNoError();
    await expectText("Nothing on the list");
  });
});
