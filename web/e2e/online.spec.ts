// Needs the local game server: run scripts/web-online-test.sh, which starts it.
import { expect, test } from '@playwright/test';

test.skip(!process.env.ONLINE, 'set ONLINE=1 with the local game server running');

test('host creates a room, friend joins by link, both get opposite sides', async ({ browser }) => {
  const host = await (await browser.newContext()).newPage();
  const guest = await (await browser.newContext()).newPage();
  for (const p of [host, guest]) await p.addInitScript(() => localStorage.setItem('uttt.tourSeen', 'true'));

  await host.goto('/r/new');
  const code = host.locator('.lobby .code');
  await expect(code).toHaveText(/^[A-HJKMNP-Z2-9]{6}$/);
  await expect(host).toHaveURL(/\/r\/[A-Z0-9]{6}$/);
  const roomUrl = host.url();

  await guest.goto(roomUrl);
  await expect(host.locator('.board')).toBeVisible();
  await expect(guest.locator('.board')).toBeVisible();
  const hostStatus = await host.locator('.status').textContent();
  const guestStatus = await guest.locator('.status').textContent();
  // Exactly one of them is told to move first, as X.
  expect([hostStatus, guestStatus].filter((s) => s?.includes('Your move (X)'))).toHaveLength(1);

  // Continue stays hidden until someone moves, then points at the room.
  const peek = async (p: typeof guest) => {
    const tab = await p.context().newPage();
    await tab.goto('/');
    await tab.getByRole('link', { name: 'Play vs Computer' }).waitFor();
    const n = await tab.getByRole('link', { name: /Continue your game/ }).count();
    const text = n ? await tab.getByRole('link', { name: /Continue your game/ }).textContent() : '';
    await tab.close();
    return text;
  };
  expect(await peek(guest)).toBe('');
  const xPage = hostStatus?.includes('(X)') ? host : guest;
  await xPage.locator('[data-mv="40"]').click();
  await expect(guest.locator('[data-mv="40"]')).toHaveClass(/mark-X/);
  expect(await peek(guest)).toContain(roomUrl.split('/').pop()!);

  // A third device is turned away.
  const third = await (await browser.newContext()).newPage();
  await third.goto(roomUrl);
  await expect(third.getByRole('alert')).toHaveText('That room is full.');
});
