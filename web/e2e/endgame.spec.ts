import { expect, test } from '@playwright/test';

test('game over: Play again and Home come before the replay bar', async ({ page }) => {
  await page.addInitScript(() => localStorage.setItem('uttt.tourSeen', 'true'));
  await page.goto('/play/local');
  // Play legal moves until the game ends (pass and play, so no waiting on a computer).
  for (let i = 0; i < 81 && !(await page.getByRole('button', { name: 'Play again' }).isVisible()); i++) {
    await page.locator('.cell[aria-disabled="false"]').first().click();
  }
  const again = page.getByRole('button', { name: 'Play again' });
  const replay = page.getByLabel(/Replay: move/);
  await expect(again).toBeVisible();
  const [a, r] = [await again.boundingBox(), await replay.boundingBox()];
  expect(a!.y).toBeLessThan(r!.y);
  await again.click();
  await expect(page.locator('.cell.mark-X, .cell.mark-O')).toHaveCount(0);
});
