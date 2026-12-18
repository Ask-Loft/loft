// Exercise the page's connection state without shutting down the suite's shared server.
import { expect, test } from '@playwright/test';
import { address } from './yard.js';

test('a deliberate stop stays visible across disconnection until the server returns', async ({ page }) => {
  await page.addInitScript(() => {
    const Native = window.EventSource;
    window.EventSource = class extends Native {
      constructor(url) {
        super(url);
        window.yardStream = this;
      }
    };
  });
  await page.goto(address());
  await page.waitForFunction(() => window.yardStream?.readyState === EventSource.OPEN);
  const words = page.locator('.connection-words');
  await page.evaluate(() => {
    window.yardStream.close();
    window.yardStream.dispatchEvent(new Event('stopped'));
    window.yardStream.dispatchEvent(new Event('error'));
  });
  await expect(words).toContainText('Yard was stopped. Run loft yard start');
  await page.evaluate(() => window.yardStream.dispatchEvent(new MessageEvent('hello', { data: '{}' })));
  await expect(words).toHaveText('Live');
});
