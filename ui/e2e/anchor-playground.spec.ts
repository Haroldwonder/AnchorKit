import { test, expect } from '@playwright/test';

const STORY_URL = '/iframe.html?id=components-anchorplayground--default&viewMode=story';

test.describe('AnchorPlayground E2E (#1761)', () => {
  test('renders playground shell and execute request button', async ({ page }) => {
    await page.goto(STORY_URL);
    const executeBtn = page.getByRole('button', { name: /Execute Request/i });
    await expect(executeBtn).toBeVisible();
  });

  test('executes mocked anchor request and renders response panel', async ({ page }) => {
    await page.route('**/*', (route) => {
      const url = route.request().url();
      if (url.includes('127.0.0.1:6006') || url.includes('localhost:6006')) {
        return route.continue();
      }
      return route.fulfill({
        status: 200,
        contentType: 'application/json',
        body: JSON.stringify({ status: 'ok', assets: ['USDC', 'XLM'] }),
      });
    });

    await page.goto(STORY_URL);
    const executeBtn = page.getByRole('button', { name: /Execute Request/i });
    await executeBtn.click();
    await expect(page.locator('body')).toContainText(/200|ok|USDC/i);
  });
});
