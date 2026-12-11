// Exercises saved-result Escape and trigger focus in the real App against the Rust core.
import assert from "node:assert/strict";
import { withLive } from "./harness.mjs";

await withLive({ name: "orders.csv", csv: "amount,city\n10,Paris\n20,Berlin\n" }, async ({ page, url }) => {
  await page.emulateMedia({ reducedMotion: "reduce" });
  await page.goto(url);
  await page.getByRole("button", { name: /Live/ }).click();
  await page.locator("aside .row", { hasText: "orders.csv" }).click();
  await page.locator("aside button.row").nth(1).click();
  await page.locator('th[data-column="city"]').waitFor();

  // Hold the auto-close timer: only Escape can make these assertions pass.
  await page.clock.install();
  await page.clock.pauseAt(new Date(Date.now() + 1000));
  const trigger = page.getByRole("button", { name: "Export data", exact: true });
  const menu = page.getByRole("group", { name: "Export", exact: true });
  for (const format of ["csv", "parquet", "json", "xlsx"]) {
    await trigger.click();
    const downloading = page.waitForEvent("download");
    if (format === "json") {
      await menu.getByRole("button", { name: /^JSON/ }).click();
      await menu.getByRole("button", { name: /^One object per row/ }).click();
    } else if (format === "xlsx") {
      await menu.getByRole("button", { name: /^Excel workbook/ }).click();
      await menu.getByRole("button", { name: "Export", exact: true }).click();
    } else {
      await menu.getByRole("button", { name: format === "csv" ? /^CSV/ : /^Parquet/ }).click();
    }
    assert.match((await downloading).suggestedFilename(), new RegExp(`\\.${format}$`));
    await menu.getByRole("status").waitFor();
    // Move focus away from the trigger before Escape, including for root-pane formats.
    await menu.getByRole("status").evaluate(node => { node.tabIndex = -1; node.focus(); });
    assert.equal(await trigger.evaluate(node => node === document.activeElement), false);
    await page.keyboard.press("Escape");
    await menu.waitFor({ state: "detached" });
    assert.equal(await trigger.evaluate(node => node === document.activeElement), true, `${format}: one Escape returns focus`);
    console.log(`ok download_saved_${format}_escape_restores_trigger_focus`);
  }
});
