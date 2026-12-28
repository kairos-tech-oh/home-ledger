// The budget drawn as a flow: a type's lines roll up from its band or label,
// not only from the narrow block between them.
import { expectNoError, openPage, press } from "../support/app.mjs";

const lineCount = () => browser.execute(() => document.querySelectorAll(".flow .node").length);

/** Clicks beside a type's block: left of it is its band, right its label. */
async function clickBeside(type, dx) {
  const at = await browser.execute(
    (type, dx) => {
      const node = [...document.querySelectorAll(".flow .node")].find((n) =>
        n.getAttribute("aria-label")?.startsWith(`${type},`),
      );
      const block = node.querySelector("rect:last-of-type");
      block.scrollIntoView({ block: "center" });
      const box = block.getBoundingClientRect();
      return { x: Math.round(box.left + dx), y: Math.round(box.top + box.height / 2) };
    },
    type,
    dx,
  );
  await browser.action("pointer").move({ ...at, origin: "viewport" }).down().up().perform();
}

describe("the budget flow", () => {
  for (const [where, dx] of [
    ["band", -30],
    ["label", 100],
  ]) {
    it(`rolls a type's lines up and opens them again from its ${where}`, async () => {
      await openPage("Cash flow", "Budget");
      await press("Flow");
      const open = await lineCount();
      await clickBeside("Living", dx);
      await browser.waitUntil(async () => (await lineCount()) === open - 8, {
        timeoutMsg: "the eight Living lines did not roll up",
      });
      await clickBeside("Living", dx);
      await browser.waitUntil(async () => (await lineCount()) === open, {
        timeoutMsg: "the Living lines did not open again",
      });
      await expectNoError();
    });
  }
});
