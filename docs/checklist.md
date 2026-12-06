# Feature checklist (2026-12-04)

Checked by tapping through the app in a headless phone-sized browser (390×844, touch) against the full local stack: AWS Emulator + local game server + web app (`scripts/dev.sh`). Script: `web/checklist.mjs`. Screenshots: `web/test-results/checklist/`.

## This device

- [x] Rules tour shows on first visit; Next through all 5 steps; "Let's play" closes it
- [x] Rules tour replays from the `?` button
- [x] Home: Play vs Computer and Play a Friend (with icons), Join with Code, Pass and Play
- [x] Theme toggle switches and is remembered after reload
- [x] Setup shows 4 levels; Legend reads "Good luck."
- [x] vs Easy: tap a cell, computer replies, next board glows, phone vibrates (2 calls seen)
- [x] Undo takes back your move and the reply (Easy)
- [x] Hint highlights one playable cell
- [x] Continue your game · vs Easy restores the board after leaving
- [x] Pass and play alternates X and O; Continue then points to it
- [x] Play as O vs Medium: computer moves first
- [x] Hard replies in ~1 s; Undo goes back one move only
- [x] Legend loads its net (HTTP 200) and replies in ~3.3 s
- [x] Keyboard: arrows move focus, Enter plays
- [x] Game over: winner shown, win line drawn, Play again above the replay bar, replay steps back and forward, Play again clears the board
- [x] Join with Code rejects a bad code
- [x] Offline: with the web server stopped, home loads and Easy and Legend both play (built app)

## Online (two browsers)

- [x] Play a Friend shows a room code; Share link copies it
- [x] Friend opens the link and joins; sides are opposite
- [x] Join with Code works (lower case too); a third device sees "That room is full."
- [x] Moves show up on both screens; the waiting player can't tap
- [x] Refresh mid-game: rejoins the same seat with the board restored
- [x] Continue your game · friend, room CODE
- [x] Game ends on both screens with the same result
- [x] Rematch: one asks ("Waiting for your friend…"), the other accepts, sides swap
- [x] Friend closes the tab: countdown from 5:00, Claim the win locked
- [x] After 5 minutes: Claim the win ends the game ("You win!")

## Found and fixed while checking

| Bug | Fix |
|---|---|
| Offline play never worked: the service worker's cache stayed empty | De-duplicate the precache list; ignore `Vary` on lookups (`0d86e7c`) |
| Continue your game showed with no real game vs the computer (as O, after only the computer's opening) | Save only after the player's own first move (`a2fe836`) |
| Continue your game for online rooms | Shown once both players are seated, and only if the server's new `roomStatus` says the room is still on (seated, not over, not expired). Room lifetime is decided on the server alone. |

## Not checked here

| Item | Why | How to check |
|---|---|---|
| Speed and feel on a real phone | Headless desktop browser only | Open the app on your phone through the tunnel |
| Real vibration | Headless browsers can't vibrate | Android phone |
| Phone share menu | Headless browser has no share sheet; the copy fallback was used | Phone |
| Install to home screen | Manifest is served (`standalone`), but the install prompt needs a real browser and HTTPS | After a real deploy |
| Real AWS | Held off on purpose | `docs/deploy.md` |
