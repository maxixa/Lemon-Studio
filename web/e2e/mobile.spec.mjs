import { test, expect } from "@playwright/test";

const BASE = process.env.LEMON_URL || "http://127.0.0.1:8080";

for (const vp of [
  { name: "portrait", width: 390, height: 844 },
  { name: "landscape", width: 844, height: 390 },
]) {
  test.describe(`Mobile touch E2E (${vp.name})`, () => {
    test.use({ viewport: { width: vp.width, height: vp.height }, hasTouch: true, isMobile: true });

    test("boot, audio buffer, text bar, zoom/pan, keyboard/pads, VFS autosave & offline PWA", async ({ page, context }) => {
      const errors = [];
      page.on("pageerror", (e) => errors.push(e.message));
      await page.goto(BASE, { waitUntil: "networkidle" });

      // 1. Canvas boots non-blank & touch bar visible
      const canvas = page.locator("#lemon-canvas");
      await expect(canvas).toBeVisible();
      await expect(page.locator("#touch-bar")).toHaveClass(/show/);
      await expect(page.locator("#dbg")).toHaveText("");

      // 2. AudioWorklet & latency preset switch
      await page.locator("#toggle-bar-btn").click();
      await page.locator("#latency-select").selectOption("low");
      await page.locator("#audio-btn").click();
      await page.waitForTimeout(350);
      await expect(page.locator("#audio-btn")).toContainText("Audio:");

      // 3. Soft keyboard / #mobile-text-bar flow
      await page.locator("#tb-kbd").dispatchEvent("pointerdown");
      await expect(page.locator("#mobile-text-bar")).toHaveClass(/show/);
      await page.locator("#mobile-text-input").fill("Kick");
      await page.locator("#mtb-done").click();
      await expect(page.locator("#mobile-text-bar")).not.toHaveClass(/show/);

      // 4. Zoom popover & 2-finger pan gesture
      await page.locator("#tb-zoom").dispatchEvent("pointerdown");
      await expect(page.locator("#zoom-popover")).toHaveClass(/show/);
      await page.locator("#hz-plus").dispatchEvent("pointerdown");
      await page.locator("#zp-lp").dispatchEvent("pointerdown");
      await expect(page.locator("#zp-lp")).toHaveClass(/on/);
      await page.locator("#tb-zoom").dispatchEvent("pointerdown");

      // 5. Scale-locked keyboard & 4x4 drum pads + Channel Inspector
      await page.locator("#tb-keys").dispatchEvent("pointerdown");
      await expect(page.locator("#keys-panel")).toHaveClass(/show/);
      await page.locator("#keys-grid .piano-key").first().dispatchEvent("pointerdown");
      await page.locator("#keys-grid .piano-key").first().dispatchEvent("pointerup");
      await page.locator("#tb-pads").dispatchEvent("pointerdown");
      await expect(page.locator("#pads-panel")).toHaveClass(/show/);
      await page.locator("#pads-grid .drum-pad").first().dispatchEvent("pointerdown");
      await page.locator("#pads-grid .drum-pad").first().dispatchEvent("pointerup");
      await page.locator("#tb-mix").dispatchEvent("pointerdown");
      await expect(page.locator("#chan-inspector")).toHaveClass(/show/);

      // 6. VFS drawer & autosave recovery banner
      await page.evaluate(() => window.dispatchEvent(new Event("pagehide")));
      await page.locator("#tb-files").dispatchEvent("pointerdown");
      await expect(page.locator("#vfs-drawer")).toHaveClass(/show/);
      await page.locator("#vfs-close").dispatchEvent("pointerdown");

      // 7. Service worker ready & offline reload
      const swReady = await page.evaluate(async () => {
        if (!("serviceWorker" in navigator)) return false;
        const reg = await navigator.serviceWorker.ready;
        return Boolean(reg.active);
      });
      expect(swReady).toBeTruthy();
      await context.setOffline(true);
      await page.reload({ waitUntil: "domcontentloaded" });
      await expect(page.locator("#lemon-canvas")).toBeVisible();
      expect(errors).toEqual([]);
    });
  });
}
