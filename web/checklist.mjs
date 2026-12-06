// Click-through of every feature against the running local stack (scripts/dev.sh).
// Run: cd web && node checklist.mjs   (about 7 minutes; includes the 5-minute forfeit wait)
import { chromium } from '@playwright/test';
import { mkdirSync } from 'node:fs';

const BASE = 'http://127.0.0.1:5173';
const OUT = '/local/home/pranavsb/projects/tictactictactoe/web/test-results/checklist';
mkdirSync(OUT, { recursive: true });
const results = [];
const b = await chromium.launch();
const phone = { viewport: { width: 390, height: 844 }, deviceScaleFactor: 2, isMobile: true, hasTouch: true };

async function item(name, fn) {
  try {
    const note = await fn();
    results.push(['PASS', name, note ?? '']);
  } catch (e) {
    results.push(['FAIL', name, String(e.message || e).split('\n')[0]]);
  }
  console.log(results.at(-1).join(' | '));
}
function must(cond, msg) {
  if (!cond) throw new Error(msg);
}
async function newPage(opts = phone, skipTour = true) {
  const ctx = await b.newContext({ ...opts, permissions: ['clipboard-read', 'clipboard-write'] });
  const p = await ctx.newPage();
  await p.addInitScript((skip) => {
    if (skip) localStorage.setItem('uttt.tourSeen', 'true');
    window.__buzz = 0;
    navigator.vibrate = () => { window.__buzz++; return true; };
  }, skipTour);
  return p;
}
const marks = (p) => p.locator('.cell.mark-X, .cell.mark-O');
const playable = (p) => p.locator('.cell[aria-disabled="false"]');
const tap = (p, mv) => p.locator(`[data-mv="${mv}"]`).tap();

// ---------------- this device ----------------
const p = await newPage(phone, false);
await item('Rules tour shows on first visit and steps through 5 pages', async () => {
  await p.goto(BASE);
  const d = p.getByRole('dialog', { name: 'How to play' });
  await d.waitFor();
  for (let i = 2; i <= 5; i++) {
    await d.getByRole('button', { name: 'Next' }).tap();
    await d.getByText(`${i} of 5`).waitFor();
  }
  await p.waitForTimeout(1500);
  await p.screenshot({ path: `${OUT}/tour-5.png` });
  await d.getByRole('button', { name: "Let's play" }).tap();
  await d.waitFor({ state: 'hidden' });
});
await item('Rules tour replays from the ? button', async () => {
  await p.getByRole('button', { name: 'How to play' }).tap();
  await p.getByRole('dialog').waitFor();
  await p.getByRole('button', { name: 'Skip' }).tap();
});
await item('Home: Play vs Computer / Play a Friend with icons, Join, Pass and Play', async () => {
  for (const n of ['Play vs Computer', 'Play a Friend', 'Join with Code', 'Pass and Play']) await p.getByRole('link', { name: n }).waitFor();
  must((await p.locator('.menu .with-icon svg').count()) === 4, 'expected 4 icons');
  await p.screenshot({ path: `${OUT}/home.png` });
});
await item('Theme toggle switches and is remembered', async () => {
  const before = (await p.locator('html').getAttribute('data-theme')) ?? 'light';
  await p.getByRole('button', { name: /Switch to/ }).tap();
  const after = await p.locator('html').getAttribute('data-theme');
  must(after && after !== before, 'theme did not change');
  await p.reload();
  must((await p.locator('html').getAttribute('data-theme')) === after, 'not remembered');
  await p.screenshot({ path: `${OUT}/home-${after}.png` });
  await p.getByRole('button', { name: /Switch to/ }).tap();
});
await item('Setup lists 4 levels; Legend says "Good luck."', async () => {
  await p.getByRole('link', { name: 'Play vs Computer' }).tap();
  for (const n of ['Easy', 'Medium', 'Hard', 'Legend']) await p.getByText(n, { exact: true }).waitFor();
  await p.getByText('Good luck.', { exact: true }).waitFor();
  must(!(await p.getByText(/strongest/).count()), 'old copy still there');
  await p.screenshot({ path: `${OUT}/setup.png` });
});
await item('vs Easy: move, computer replies, next board glows, phone buzzes', async () => {
  await p.getByText('Easy', { exact: true }).tap();
  await p.getByRole('button', { name: 'Start' }).tap();
  await tap(p, 40);
  await p.waitForFunction(() => document.querySelectorAll('.cell.mark-O').length === 1);
  must((await p.locator('.small.glow').count()) >= 1, 'no glowing board');
  const buzz = await p.evaluate(() => window.__buzz);
  must(buzz >= 1, 'no vibrate call');
  return `vibrate called ${buzz}x`;
});
await item('Undo takes back move and reply (Easy)', async () => {
  await p.getByRole('button', { name: 'Undo' }).tap();
  await p.waitForFunction(() => document.querySelectorAll('.cell.mark-X, .cell.mark-O').length === 0);
});
await item('Hint highlights a legal cell', async () => {
  await tap(p, 40);
  await p.waitForFunction(() => document.querySelectorAll('.cell.mark-O').length === 1);
  await p.getByRole('button', { name: 'Hint' }).tap();
  await p.locator('.cell.hint').waitFor({ timeout: 5000 });
  must((await p.locator('.cell.hint[aria-disabled="false"]').count()) === 1, 'hint not on a playable cell');
  await p.screenshot({ path: `${OUT}/hint.png` });
});
await item('Resume: Continue your game · vs Easy restores the board', async () => {
  await p.goto(BASE);
  const c = p.getByRole('link', { name: /Continue your game/ });
  must((await c.textContent()).includes('vs Easy'), 'label: ' + (await c.textContent()));
  await c.tap();
  await p.waitForFunction(() => document.querySelectorAll('.cell.mark-X, .cell.mark-O').length === 2);
});
await item('Pass and play alternates; Continue then points to it', async () => {
  await p.goto(BASE + '/play/local');
  await tap(p, 40);
  await p.getByText('O to move').waitFor();
  await playable(p).first().tap();
  await p.getByText('X to move').waitFor();
  await p.goto(BASE);
  must((await p.getByRole('link', { name: /Continue your game/ }).textContent()).includes('pass and play'), 'Continue not pass and play');
});
await item('Play as O vs Medium: computer moves first', async () => {
  await p.goto(BASE + '/play/setup');
  await p.getByText('Medium', { exact: true }).tap();
  await p.getByText('O', { exact: true }).tap();
  await p.getByRole('button', { name: 'Start' }).tap();
  await p.waitForFunction(() => document.querySelectorAll('.cell.mark-X').length === 1);
  await p.getByText('Your move (O)').waitFor();
});
await item('Hard replies in about 1 s; Undo goes back one move only', async () => {
  await p.goto(BASE + '/play/computer?level=hard&side=X');
  await tap(p, 40);
  const t = Date.now();
  await p.locator('.cell.mark-O').waitFor({ timeout: 10000 });
  const ms = Date.now() - t;
  const undo = p.getByRole('button', { name: 'Undo' });
  await undo.tap();
  await p.waitForFunction(() => document.querySelectorAll('.cell.mark-X, .cell.mark-O').length === 0);
  must(await undo.isDisabled(), 'second undo allowed');
  return `${ms} ms`;
});
await item('Legend fetches its net and replies in about 3 s', async () => {
  await p.goto(BASE + '/play/computer?level=legend&side=X');
  const net = p.waitForResponse((r) => r.url().endsWith('/nets/legend-r1.i8'));
  await tap(p, 40);
  const t = Date.now();
  const r = await net;
  await p.locator('.cell.mark-O').waitFor({ timeout: 15000 });
  return `net HTTP ${r.status()}, reply ${Date.now() - t} ms`;
});
await item('Keyboard: arrows move focus, Enter plays', async () => {
  const d = await newPage({ viewport: { width: 1280, height: 860 } });
  await d.goto(BASE + '/play/local');
  await d.locator('[data-mv="40"]').focus();
  await d.keyboard.press('ArrowRight');
  await d.keyboard.press('Enter');
  must(/mark-X/.test(await d.locator('[data-mv="41"]').getAttribute('class')), 'Enter did not play');
  await d.context().close();
});
await item('Finished game: win line, Play again above replay, replay steps', async () => {
  await p.goto(BASE + '/play/local');
  let n = 0;
  while (!(await p.getByRole('button', { name: 'Play again' }).count()) && n++ < 81) await playable(p).first().tap();
  const status = await p.locator('.status').textContent();
  const [a, r] = [await p.getByRole('button', { name: 'Play again' }).boundingBox(), await p.getByLabel(/Replay: move/).boundingBox()];
  must(a.y < r.y, 'Play again not above replay');
  await p.waitForTimeout(900);
  await p.screenshot({ path: `${OUT}/game-over.png` });
  const total = await marks(p).count();
  await p.getByRole('button', { name: 'Previous move' }).tap();
  must((await marks(p).count()) === total - 1, 'replay back did not remove a mark');
  await p.getByRole('button', { name: 'Next move' }).tap();
  must((await marks(p).count()) === total, 'replay forward did not restore');
  await p.getByRole('button', { name: 'Play again' }).tap();
  must((await marks(p).count()) === 0, 'board not cleared');
  return `"${status}" after ${total} moves${(await p.locator('.winline').count()) ? '' : ' (draw/no line)'}`;
});
await item('Join with Code rejects a bad code', async () => {
  await p.goto(BASE + '/join');
  await p.getByLabel('Room code').fill('AB0');
  await p.getByRole('button', { name: 'Join' }).tap();
  await p.getByText("That doesn't look like a room code.").waitFor();
});

// ---------------- online ----------------
const host = await newPage();
const guest = await newPage();
let code;
await item('Play a Friend: room code and Share/copy link', async () => {
  await host.goto(BASE);
  await host.getByRole('link', { name: 'Play a Friend' }).tap();
  code = (await host.locator('.lobby .code').textContent({ timeout: 10000 })).trim();
  await host.getByRole('button', { name: /Share link|Link copied/ }).tap();
  await host.screenshot({ path: `${OUT}/lobby.png` });
  return `code ${code}`;
});
await item('Friend joins by link; sides are opposite', async () => {
  await guest.goto(`${BASE}/r/${code}`);
  await host.locator('.board').waitFor();
  await guest.locator('.board').waitFor();
  await host.waitForFunction(() => /Your move|Friend's move/.test(document.querySelector('.status')?.textContent ?? ''));
  const hs = await host.locator('.status').textContent();
  const gs = await guest.locator('.status').textContent();
  must(hs.includes('X') !== gs.includes('X'), `${hs} / ${gs}`);
  return `host "${hs}", guest "${gs}"`;
});
await item('Join with Code works and a third device gets "That room is full."', async () => {
  const third = await newPage();
  await third.goto(BASE + '/join');
  await third.getByLabel('Room code').fill(code.toLowerCase());
  await third.getByRole('button', { name: 'Join' }).tap();
  await third.getByRole('alert').getByText('That room is full.').waitFor();
  await third.context().close();
});
let xPage, oPage;
await item('Moves sync both ways; the waiting player cannot tap', async () => {
  const hostIsX = (await host.locator('.status').textContent()).includes('(X)');
  [xPage, oPage] = hostIsX ? [host, guest] : [guest, host];
  must((await playable(oPage).count()) === 0, 'O can tap before X moved');
  await tap(xPage, 40);
  await oPage.waitForFunction(() => document.querySelector('[data-mv="40"]')?.classList.contains('mark-X'));
  await oPage.getByText('Your move (O)').waitFor();
  await playable(oPage).first().tap();
  await xPage.waitForFunction(() => document.querySelectorAll('.cell.mark-O').length === 1);
  await xPage.getByText('Your move (X)').waitFor();
  await xPage.screenshot({ path: `${OUT}/online-play.png` });
});
await item('Refresh mid-game: rejoins the same seat, board restored', async () => {
  await guest.reload();
  await guest.waitForFunction(() => document.querySelectorAll('.cell.mark-X, .cell.mark-O').length === 2, null, { timeout: 10000 });
  await guest.locator('.status').filter({ hasText: /Your move|Friend's move/ }).waitFor();
});
await item('Continue your game · friend, room CODE', async () => {
  const g2 = await guest.context().newPage();
  await g2.goto(BASE);
  const t = await g2.getByRole('link', { name: /Continue your game/ }).textContent();
  must(t.includes(code), t);
  await g2.close();
  return t.trim();
});

// Finish the online game to test rematch: play legal moves until it ends.
await item('Game ends for both players', async () => {
  for (let i = 0; i < 81; i++) {
    if (await host.getByRole('button', { name: /Rematch|Accept rematch/ }).count()) break;
    const mover = (await xPage.locator('.status').textContent()).startsWith('Your move') ? xPage : oPage;
    const n = await marks(mover).count();
    await playable(mover).first().tap();
    await mover.waitForFunction((k) => document.querySelectorAll('.cell.mark-X, .cell.mark-O').length > k, n);
    const other = mover === xPage ? oPage : xPage;
    await other.waitForFunction((k) => document.querySelectorAll('.cell.mark-X, .cell.mark-O').length > k, n);
  }
  await guest.getByRole('button', { name: /Rematch|Accept rematch/ }).waitFor();
  return `host "${await host.locator('.status').textContent()}", guest "${await guest.locator('.status').textContent()}"`;
});
await item('Rematch: one asks, the other accepts, sides swap', async () => {
  const before = (await host.locator('.board').count()) && (xPage === host ? 'X' : 'O');
  await host.getByRole('button', { name: 'Rematch' }).tap();
  await host.getByRole('button', { name: 'Waiting for your friend…' }).waitFor();
  await guest.getByRole('button', { name: 'Accept rematch' }).tap();
  await host.waitForFunction(() => document.querySelectorAll('.cell.mark-X, .cell.mark-O').length === 0);
  await host.locator('.status').filter({ hasText: /Your move|Friend's move/ }).waitFor();
  const now = (await host.locator('.status').textContent()).includes('(X)') ? 'X' : 'O';
  must(now !== before, `host was ${before}, still ${now}`);
  return `host ${before} -> ${now}`;
});
await item('Friend drops: countdown shows, Claim the win is locked', async () => {
  await guest.context().close();
  await host.getByText(/Waiting for your friend to come back… 4:5\d/).waitFor({ timeout: 10000 });
  must(await host.getByRole('button', { name: 'Claim the win' }).isDisabled(), 'claim not locked');
  await host.screenshot({ path: `${OUT}/countdown.png` });
});
await item('After 5 minutes: Claim the win ends the game', async () => {
  const claim = host.getByRole('button', { name: 'Claim the win' });
  await claim.waitFor();
  await host.waitForFunction(() => !document.querySelector('.card button.btn:disabled'), null, { timeout: 320000, polling: 1000 });
  await claim.tap();
  await host.getByText('You win!').waitFor({ timeout: 10000 });
  await host.screenshot({ path: `${OUT}/forfeit-win.png` });
});

console.log('\n==== CHECKLIST ====');
for (const r of results) console.log(r.join(' | '));
await b.close();
