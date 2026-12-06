import { expect, test } from '@playwright/test';

test('Legend loads its net on first move and replies', async ({ page }) => {
  await page.addInitScript(() => localStorage.setItem('uttt.tourSeen', 'true'));
  const net = page.waitForResponse((r) => r.url().endsWith('/nets/legend-r1.i8'));
  await page.goto('/play/computer?level=legend&side=X');
  await page.locator('[data-mv="40"]').click();
  expect((await net).status()).toBe(200);
  await expect(page.locator('.cell.mark-O')).toHaveCount(1, { timeout: 10_000 });
});

test('Legend still plays if the net fails to load', async ({ page }) => {
  await page.addInitScript(() => localStorage.setItem('uttt.tourSeen', 'true'));
  await page.route('**/nets/legend-r1.i8', (r) => r.fulfill({ status: 404 }));
  await page.goto('/play/computer?level=legend&side=X');
  await page.locator('[data-mv="40"]').click();
  await expect(page.locator('.cell.mark-O')).toHaveCount(1, { timeout: 10_000 });
});

test('Hint vs Hard uses the Legend net', async ({ page }) => {
  await page.addInitScript(() => localStorage.setItem('uttt.tourSeen', 'true'));
  await page.goto('/play/computer?level=hard&side=X');
  const net = page.waitForResponse((r) => r.url().endsWith('/nets/legend-r1.i8'));
  await page.getByRole('button', { name: 'Hint' }).click();
  expect((await net).status()).toBe(200);
  await expect(page.locator('.cell.hint')).toHaveCount(1, { timeout: 10_000 });
});

test('the net is not part of the first load', async ({ page }) => {
  const urls: string[] = [];
  page.on('request', (r) => urls.push(r.url()));
  await page.goto('/');
  await page.waitForLoadState('networkidle');
  expect(urls.some((u) => u.includes('/nets/'))).toBe(false);
});
