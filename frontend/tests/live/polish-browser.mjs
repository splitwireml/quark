// SPL-18 desktop polish in the real App against the Rust core: the Find counter, the Chart canvas choice across a
// reload, the page box and upload line sizes, one error per failed upload, and grouped counts under a POSIX locale.
import assert from "node:assert/strict";
import { runSteps, withLive } from "./harness.mjs";

const cities = ["Paris", "Berlin", "Lisbon", "Madrid"];
const needles = [3, 500, 1100];
const total = 1200;
const csv = ["n,city,note", ...Array.from({ length: total }, (_, index) => `${index},${cities[index % cities.length]},${needles.includes(index) ? "needle" : "hay"}`)].join("\n") + "\n";

// Makes the default locale behave like ICU's en-US-POSIX: no grouping unless a caller asks for it.
// That is what a webview with a POSIX default locale does, and how "2000000 rows" reached the screen.
const posixDefaultLocale = () => {
  const ungrouped = (locales, options) => locales === undefined && options?.useGrouping === undefined ? { ...options, useGrouping: false } : options;
  const NumberFormat = Intl.NumberFormat;
  const Posix = function (locales, options) { return new NumberFormat(locales, ungrouped(locales, options)); };
  Posix.prototype = NumberFormat.prototype;
  Posix.supportedLocalesOf = NumberFormat.supportedLocalesOf;
  Intl.NumberFormat = Posix;
  for (const type of [Number, BigInt]) {
    const toLocaleString = type.prototype.toLocaleString;
    type.prototype.toLocaleString = function (locales, options) { return toLocaleString.call(this, locales, ungrouped(locales, options)); };
  }
};

const openView = async (page, column = "city") => {
  await page.getByRole("button", { name: /Live/ }).click();
  await page.locator("aside .row", { hasText: "orders.csv" }).click();
  await page.locator("aside button.row").nth(1).click();
  await page.locator(`th[data-column="${column}"]`).waitFor();
};

// Waits until the finder shows `text` overlaid on its input, not beside it (ledger L79: inside the Find field).
const expectInFindField = (page, text) => page.waitForFunction(text => {
  const input = document.querySelector(".finder input");
  if (!input) return false;
  const field = input.getBoundingClientRect();
  return [...document.querySelectorAll(".finder *")].some(element => {
    if (element === input || element.textContent.trim() !== text || !element.getClientRects().length) return false;
    const box = element.getBoundingClientRect();
    return box.width > 0 && box.left >= field.left - 1 && box.right <= field.right + 1 && box.top >= field.top - 1 && box.bottom <= field.bottom + 1;
  });
}, text, { timeout: 10000 }).catch(async () => {
  assert.fail(`expected "${text}" inside the Find field; the finder reads "${(await page.locator(".finder").innerText()).replace(/\s+/g, " ")}"`);
});

const openRailUpload = async page => {
  const input = page.locator("aside input[type=file]");
  if (!await input.count()) await page.getByRole("button", { name: "+ Add source" }).click();
  return input.first();
};

await withLive({ name: "orders.csv", csv }, async ({ page, url }) => {
  await page.goto(url);
  await openView(page);

  await runSteps({
    async find_counter_counts_and_steps() {
      await page.locator("body").click({ position: { x: 5, y: 5 } });
      await page.keyboard.press("Control+f");
      await page.keyboard.press("f");
      const finder = page.locator(".finder input");
      await finder.waitFor();
      await finder.fill("needle");
      const geometry = async () => Promise.all([finder.boundingBox(), page.locator(".finder").getByRole("button", { name: "Previous", exact: true }).boundingBox()]);
      const beforeCounter = await geometry();
      const step = async (key, expected, how) => {
        await finder.press(key);
        await expectInFindField(page, expected);
        assert.deepEqual(await geometry(), beforeCounter, "the counter does not resize the input or shift its actions");
        for (const stale of ["1 of 3", "2 of 3", "3 of 3"].filter(text => text !== expected)) {
          assert.equal(await page.locator(".finder").getByText(stale, { exact: true }).count(), 0, `${how}: "${stale}" is gone`);
        }
      };
      await step("Enter", "1 of 3", "first match");
      await step("Enter", "2 of 3", "next match, on another page");
      await step("Enter", "3 of 3", "last match");
      await step("Enter", "1 of 3", "next wraps to the first match");
      await step("Shift+Enter", "3 of 3", "previous wraps to the last match");
      await step("Shift+Enter", "2 of 3", "previous steps back");
      await finder.fill("Atlantis");
      await finder.press("Enter");
      await expectInFindField(page, "No matches");
      assert.deepEqual(await geometry(), beforeCounter, "the longer miss label does not reflow the field");
      assert.equal(await page.locator(".finder .counter").getAttribute("aria-live"), "off", "the status region alone announces a miss");
      assert.equal(await page.locator(".finder [role=status]").innerText(), "No matching values in this View.");
      await finder.press("Escape");
    },

    async find_counter_clears_when_a_filter_changes_the_result() {
      await page.locator("body").click({ position: { x: 5, y: 5 } });
      await page.keyboard.press("Control+f");
      await page.keyboard.press("f");
      const finder = page.locator(".finder input");
      await finder.fill("needle");
      await finder.press("Enter");
      await expectInFindField(page, "1 of 3");
      await page.getByRole("button", { name: "Filter city", exact: true }).click();
      await page.locator('.inspector .list .row', { hasText: "Paris" }).click();
      await page.getByRole("button", { name: "Apply categories" }).click();
      await page.waitForFunction(() => /of 300$/.test(document.querySelector(".pagination .range")?.textContent ?? ""));
      assert.equal(await page.locator(".finder .counter").innerText(), "", "the old total is cleared after applying a filter");
      await finder.press("Enter");
      await expectInFindField(page, "1 of 2");
      await page.getByRole("button", { name: "Clear conditions", exact: true }).click();
      await page.waitForFunction(() => /of 1,200$/.test(document.querySelector(".pagination .range")?.textContent ?? ""));
      assert.equal(await page.locator(".finder .counter").innerText(), "", "clearing the filter also clears the counter");
      await finder.press("Enter");
      await expectInFindField(page, "1 of 3");
      await finder.press("Escape");
    },

    async chart_choice_survives_a_reload() {
      const stage = page.locator('section[aria-label="Chart"]');
      const pane = page.locator('aside[aria-label="Chart options"]');
      const city = pane.locator('button.field:has(> span[title="city"])');
      const bars = () => page.waitForFunction(expected => document.querySelectorAll('section[aria-label="Chart"] rect.bar').length === expected, cities.length);
      await page.getByRole("group", { name: "Canvas" }).getByRole("button", { name: "Chart", exact: true }).click();
      await pane.waitFor();
      await city.click();
      await page.getByRole("group", { name: "Chart type" }).getByRole("button", { name: "Bar", exact: true }).click();
      await bars();

      await page.reload();
      await openView(page);
      await page.getByRole("group", { name: "Canvas" }).getByRole("button", { name: "Chart", exact: true }).click();
      await pane.waitFor();
      await bars().catch(async () => assert.fail(`the saved city bar chart is not drawn after a reload; the canvas reads "${(await stage.innerText()).replace(/\s+/g, " ")}"`));
      assert.equal(await city.getAttribute("aria-pressed"), "true", "city is still chosen");
      assert.equal(await stage.getByText("Choose a column").count(), 0, "a saved choice never shows as empty");
    },

    async chart_choice_survives_a_missing_column() {
      const original = await page.evaluate(() => localStorage.getItem("quark.versioning.v2"));
      const saved = await page.evaluate(() => localStorage.getItem("quark.chart-drafts.v1"));
      const missing = JSON.parse(original);
      for (const history of missing) {
        for (const version of history.versions) {
          version.sql = `SELECT n, note FROM (${version.sql})`;
          if (version.controls) version.controls.sql = `SELECT n, note FROM (${version.controls.sql})`;
          version.columns = ["n", "note"];
        }
      }
      const chart = () => page.getByRole("group", { name: "Canvas" }).getByRole("button", { name: "Chart", exact: true }).click();
      const reopen = async (history, column) => {
        await page.evaluate(value => localStorage.setItem("quark.versioning.v2", value), history);
        await page.reload();
        await openView(page, column);
        await chart();
      };
      await reopen(JSON.stringify(missing), "note");
      await page.locator('section[aria-label="Chart"]').getByText("Choose a column").waitFor();
      assert.equal(await page.evaluate(() => localStorage.getItem("quark.chart-drafts.v1")), saved, "opening the fallback must preserve the saved draft");
      await reopen(original, "city");
      await page.waitForFunction(expected => document.querySelectorAll('section[aria-label="Chart"] rect.bar').length === expected, cities.length);
      // The first actual edit on the fallback replaces the old choice, rather than guarding writes forever.
      await reopen(JSON.stringify(missing), "note");
      await page.locator('aside[aria-label="Chart options"] button.field:has(> span[title="note"])').click();
      const edited = await page.evaluate(() => Object.values(JSON.parse(localStorage.getItem("quark.chart-drafts.v1"))));
      assert.deepEqual(edited[0].columns, ["note"]);
      await reopen(original, "city");
      await page.waitForFunction(() => document.querySelectorAll('section[aria-label="Chart"] rect.bar').length === 2);
    },

    // Windows A4 and SPL-18: page 10,000 is clipped. The box must hold five digits next to its stepper.
    async page_box_fits_five_digits() {
      await page.getByRole("group", { name: "Canvas" }).getByRole("button", { name: "Rows", exact: true }).click();
      await page.locator("#page-number").waitFor();
      const fit = await page.evaluate(() => {
        const input = document.getElementById("page-number");
        const style = getComputedStyle(input);
        const context = document.createElement("canvas").getContext("2d");
        context.font = `${style.fontStyle} ${style.fontWeight} ${style.fontSize} ${style.fontFamily}`;
        const digits = context.measureText("99999").width;
        const room = input.clientWidth - parseFloat(style.paddingLeft) - parseFloat(style.paddingRight);
        return { digits, room };
      });
      // ponytail: 14px stands in for WebKit's number stepper, which a page cannot measure.
      assert.ok(fit.room >= fit.digits + 14, `the page box has ${fit.room.toFixed(1)}px for ${fit.digits.toFixed(1)}px of digits plus a 14px stepper`);
    },

    async counts_group_thousands_under_a_posix_locale() {
      const posix = await page.context().browser().newPage({ viewport: { width: 1280, height: 900 } });
      try {
        await posix.addInitScript(posixDefaultLocale);
        await posix.goto(url);
        assert.equal(await posix.evaluate(() => (1200).toLocaleString()), "1200", "the stand-in locale groups nothing by default");
        await openView(posix);
        const rows = await posix.locator("header.head .meta").first().innerText();
        assert.equal(rows, "1,200 rows", "the header row count");
        const range = await posix.locator(".pagination .range").innerText();
        assert.match(range, /of 1,200$/, `the footer total in "${range}"`);
        await posix.getByRole("button", { name: "Profile column n", exact: true }).click();
        await posix.locator('.inspector dl.summary dt:text-is("Range")').waitFor();
        const statsRange = await posix.locator('.inspector dl.summary div:has(dt:text-is("Range")) dd').innerText();
        assert.match(statsRange, /1,199/, "the stats maximum also groups under POSIX");
      } finally {
        await posix.close();
      }
    },

    // SPL-18 says the line is tiny; macOS H2 A3 did not see it at all. 3px is the proposed floor (see the report).
    async upload_progress_line_is_visible() {
      let release;
      const held = new Promise(resolve => { release = resolve; });
      await page.route("**/sources/upload", async route => { await held; await route.continue().catch(() => {}); });
      const input = await openRailUpload(page);
      await input.setInputFiles({ name: "extra.csv", mimeType: "text/csv", buffer: Buffer.from("a\n1\n") });
      const bar = page.locator('aside label[aria-busy="true"] .bar');
      await bar.waitFor();
      await page.getByText("Uploading extra.csv…").waitFor();
      const height = (await bar.boundingBox())?.height ?? 0;
      release();
      await page.unroute("**/sources/upload");
      await page.locator('aside label[aria-busy="true"]').waitFor({ state: "detached" });
      assert.ok(height >= 3, `the upload progress line is ${height}px tall`);
    },

    // Guard: at this commit a failed upload shows the error once, on the welcome screen and in a View (see the report).
    async a_failed_upload_shows_its_error_once() {
      const input = await openRailUpload(page);
      await input.setInputFiles({ name: "bad.xlsx", mimeType: "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet", buffer: Buffer.from("plain text, not a workbook\n") });
      await page.getByRole("alert").filter({ hasText: "Could not open source" }).first().waitFor();
      const shown = (await page.locator("body").innerText()).split("Could not open source").length - 1;
      assert.equal(shown, 1, `"Could not open source" appears ${shown} times`);
    }
  });
});
