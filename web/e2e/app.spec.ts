import { expect, test, type Page } from '@playwright/test';
import { readdirSync, readFileSync } from 'node:fs';
import { gzipSync } from 'node:zlib';
import { join } from 'node:path';

// Skip the first-visit tour unless a test wants it.
async function open(page: Page, path = '/', tour = false) {
  if (!tour) await page.addInitScript(() => localStorage.setItem('uttt.tourSeen', 'true'));
  await page.goto(path);
}

const marks = (page: Page) => page.locator('.cell.mark-X, .cell.mark-O');
const playable = (page: Page) => page.locator('.cell[aria-disabled="false"]');

test('first visit shows the rules tour; Skip closes it for good', async ({ page }) => {
  await open(page, '/', true);
  const tour = page.getByRole('dialog', { name: 'How to play' });
  await expect(tour).toBeVisible();
  await tour.getByRole('button', { name: 'Next' }).click();
  await expect(tour).toContainText('2 of 5');
  await tour.getByRole('button', { name: 'Skip' }).click();
  await expect(tour).toBeHidden();
  await page.reload();
  await expect(page.getByRole('heading', { level: 1 })).toBeVisible();
  await expect(tour).toBeHidden();
});

test('theme toggle switches and is remembered', async ({ page }) => {
  await open(page);
  const html = page.locator('html');
  const before = await page.evaluate(() => matchMedia('(prefers-color-scheme: dark)').matches);
  await page.getByRole('button', { name: /Switch to (light|dark) theme/ }).click();
  await expect(html).toHaveAttribute('data-theme', before ? 'light' : 'dark');
  await page.reload();
  await expect(html).toHaveAttribute('data-theme', before ? 'light' : 'dark');
});

test('vs Easy: move, computer reply, undo, resume after refresh', async ({ page }) => {
  await open(page);
  await page.getByRole('link', { name: 'Play vs Computer' }).click();
  await page.getByText('Easy', { exact: true }).click();
  await page.getByRole('button', { name: 'Start' }).click();

  // X starts anywhere: all 81 cells playable.
  await expect(playable(page)).toHaveCount(81);
  await page.locator('[data-mv="40"]').click(); // center of center
  await expect(marks(page)).toHaveCount(2); // the computer replied
  await expect(page.locator('.small.glow').first()).toBeVisible();

  // Only cells in the glowing board(s) are playable now.
  const n = await playable(page).count();
  expect(n).toBeGreaterThan(0);
  expect(n).toBeLessThanOrEqual(81);

  // Two full turns, then one undo takes back only the last turn.
  await playable(page).first().click();
  await expect(marks(page)).toHaveCount(4);
  const undo = page.getByRole('button', { name: 'Undo' });
  await undo.click();
  await expect(marks(page)).toHaveCount(2);
  await expect(undo).toBeDisabled(); // one undo at a time

  await playable(page).first().click();
  await expect(marks(page)).toHaveCount(4);
  await expect(undo).toBeEnabled(); // a new move makes it available again
  await page.goto('/');
  await page.getByRole('link', { name: 'Continue your game' }).click();
  await expect(marks(page)).toHaveCount(4);
});

test('Undo works on Hard too, one move back', async ({ page }) => {
  await open(page, '/play/computer?level=hard&side=X');
  await page.locator('[data-mv="40"]').click();
  await expect(marks(page)).toHaveCount(2, { timeout: 10000 });
  await page.getByRole('button', { name: 'Undo' }).click();
  await expect(marks(page)).toHaveCount(0);
  await expect(page.getByRole('button', { name: 'Undo' })).toBeDisabled();
});

test('Continue resumes the most recent game, including pass and play', async ({ page }) => {
  await open(page, '/play/computer?level=easy&side=X');
  await page.locator('[data-mv="40"]').click();
  await expect(marks(page)).toHaveCount(2);

  // A newer pass-and-play game takes over the Continue button.
  await page.goto('/play/local');
  await page.locator('[data-mv="10"]').click();
  await page.goto('/');
  const cont = page.getByRole('link', { name: /Continue your game/ });
  await expect(cont).toContainText('pass and play');
  await cont.click();
  await expect(page).toHaveURL(/\/play\/local/);
  await expect(page.locator('[data-mv="10"]')).toHaveClass(/mark-X/);
  await expect(marks(page)).toHaveCount(1);

  // Starting an untouched new game doesn't wipe that save.
  await page.goto('/play/setup');
  await page.getByRole('button', { name: 'Start' }).click();
  await page.goto('/');
  await expect(page.getByRole('link', { name: /Continue your game/ })).toContainText('pass and play');
});

test('Continue is hidden until the player has really started a game', async ({ page }) => {
  const cont = page.getByRole('link', { name: /Continue your game/ });
  const home = async () => {
    await page.goto('/');
    await page.getByRole('link', { name: 'Play vs Computer' }).waitFor();
  };
  await open(page);
  await expect(cont).toHaveCount(0); // fresh visit

  await page.goto('/play/computer?level=easy&side=X');
  await page.locator('[data-mv="40"]').waitFor();
  await home();
  await expect(cont).toHaveCount(0); // opened a game, no move

  await page.goto('/play/computer?level=easy&side=O');
  await expect(page.locator('.cell.mark-X')).toHaveCount(1); // computer opened
  await home();
  await expect(cont).toHaveCount(0); // only the computer moved

  await page.goto('/play/local');
  await page.locator('[data-mv="40"]').waitFor();
  await home();
  await expect(cont).toHaveCount(0); // pass and play, no move

  await page.goto('/play/computer?level=easy&side=O');
  await expect(page.locator('.cell.mark-X')).toHaveCount(1);
  await playable(page).first().click();
  await home();
  await expect(cont).toContainText('vs Easy'); // the player moved
});

test('Continue disappears once the game is over', async ({ page }) => {
  await open(page, '/play/local');
  await page.locator('[data-mv="40"]').click();
  for (let i = 0; i < 81 && !(await page.getByRole('button', { name: 'Play again' }).isVisible()); i++) {
    await playable(page).first().click();
  }
  await page.goto('/');
  await page.getByRole('link', { name: 'Play vs Computer' }).waitFor();
  await expect(page.getByRole('link', { name: /Continue your game/ })).toHaveCount(0);
});

test('animated replay: plays from the start, pauses, resumes, ends', async ({ page }) => {
  await open(page, '/play/local');
  for (let i = 0; i < 81 && !(await page.getByRole('button', { name: 'Play again' }).isVisible()); i++) {
    await playable(page).first().click();
  }
  const total = await marks(page).count();
  const label = page.getByText(/Replay: move \d+ of/);
  const slider = page.getByLabel(/Replay: move/);

  await page.getByRole('button', { name: 'Replay from the start' }).click();
  await expect(label).toContainText(`move 0 of ${total}`);
  await expect(label).toContainText(`move 2 of ${total}`, { timeout: 3000 }); // it moves on its own

  await page.getByRole('button', { name: 'Pause replay' }).click();
  const at = Number(await slider.inputValue());
  await page.waitForTimeout(1500);
  expect(Number(await slider.inputValue())).toBe(at); // paused: no change
  expect(await marks(page).count()).toBe(at);

  await page.getByRole('button', { name: 'Resume replay' }).click();
  await expect(slider).not.toHaveValue(String(at), { timeout: 3000 });

  // Stepping by hand pauses it.
  await page.getByRole('button', { name: 'Next move' }).click();
  await expect(page.getByRole('button', { name: 'Resume replay' })).toBeVisible();
});

test('keyboard: arrows move focus, Enter plays', async ({ page }) => {
  await open(page, '/play/local');
  await page.locator('[data-mv="40"]').focus();
  await page.keyboard.press('ArrowRight');
  await expect(page.locator('[data-mv="41"]')).toBeFocused();
  await page.keyboard.press('Enter');
  await expect(page.locator('[data-mv="41"]')).toHaveClass(/mark-X/);
  await expect(page.locator('[data-mv="41"]')).toHaveAttribute('aria-label', /Board center, cell right, X/);
});

test('pass and play alternates X and O', async ({ page }) => {
  await open(page, '/play/local');
  await page.locator('[data-mv="40"]').click();
  await expect(page.getByText('O to move')).toBeVisible();
  await playable(page).first().click();
  await expect(page.getByText('X to move')).toBeVisible();
});

test('hint highlights a legal cell', async ({ page }) => {
  await open(page, '/play/computer?level=easy&side=X');
  await page.getByRole('button', { name: 'Hint' }).click();
  await expect(page.locator('.cell.hint')).toHaveCount(1, { timeout: 5000 });
});

test('the board fits the screen width', async ({ page }) => {
  await open(page, '/play/local');
  const box = await page.locator('.board').boundingBox();
  const width = page.viewportSize()!.width;
  expect(box!.x).toBeGreaterThanOrEqual(0);
  expect(box!.x + box!.width).toBeLessThanOrEqual(width);
});

test('join rejects a bad code', async ({ page }) => {
  await open(page, '/join');
  await page.getByLabel('Room code').fill('AB0');
  await page.getByRole('button', { name: 'Join' }).click();
  await expect(page.getByText("That doesn't look like a room code.")).toBeVisible();
});

test('first load stays under 150 KB gzipped (N1)', async () => {
  const dir = 'dist/assets';
  const firstLoad = readdirSync(dir).filter((f) => !f.startsWith('worker'));
  const files = [...firstLoad.map((f) => join(dir, f)), 'dist/index.html'];
  const total = files.reduce((sum, f) => sum + gzipSync(readFileSync(f), { level: 9 }).length, 0);
  console.log(`first load: ${(total / 1024).toFixed(1)} KB gzipped`);
  expect(total).toBeLessThan(150 * 1024);
});
