# Product features

This page describes each version 1 feature the way a player sees it. Requirement IDs (F1, N3, …) point to [requirements.md](requirements.md).

## Screens

```
Home ──► Play vs Computer ──► pick level + side ──► Game ──► Game over ──► Replay / Play again
  │
  ├──► Play a Friend ──► Room lobby (code + share) ──► Game ──► Game over ──► Rematch
  │
  ├──► Join with Code ──► Game
  │
  ├──► Pass and play ──► Game
  │
  └──► How to Play (rules tour) · Theme toggle
```

Opening a room link (`/r/K7Q2XM`) jumps straight into joining that room.

## The board (F10)

- The whole 9×9 board fits on one screen, as large as the device allows.
- The small board you must play in **glows**. When you may play anywhere, every open board glows.
- The **last move** has a marker, so you can see what your opponent just did.
- A won small board shows one big X or O over it. A full board with no winner is greyed out.
- When the game is won, a line draws across the three winning boards.
- Moves work by **tap**, **click**, or **keyboard**: arrow keys move a focus ring, Enter places a mark.
- Every cell has a screen-reader label such as "Board top-right, cell center, empty, playable".

## Computer levels

The player picks a level and a side (X or O). The computer thinks in a background thread, so the page never freezes. A short "thinking…" hint shows on Hard and Legend.

| Level | For | How it plays | Target human win rate* |
|---|---|---|---|
| Easy | Adults new to the game | Takes small-board wins, blocks half the time, otherwise random. Ignores where it sends you. | 70–80% for a new player |
| Medium | Players who have played a few times | Scores every move one step ahead and picks the best, with 15% random moves. | ~50% for a returning player |
| Hard | Players who want a challenge | Tree search for ~1 second | Strong players win sometimes |
| Legend | Players who beat Hard, or want to study strong play | Neural-net-guided tree search that proves forced wins and losses, keeps its work between moves, ~3 seconds | Rare |

\* These are design targets, not measurements. Playtests will tune them (open question O3).

**Why Easy ignores where it sends you.** Choosing your move to control your opponent's next board is the core skill of this game. A computer that never does it gives a new player room to discover it.

**Why thinking time is the dial for Hard.** In our tests, a search three times longer won 13 games, lost 1, and drew 6 out of 20. More time means a stronger computer, with no extra code.

**Why Legend is more than "Hard with more time".** In equal-time tests, the version that proves forced wins and losses scored 68% against plain search over 40 games. That is about two standard errors above an even 50%. Smarter random play-outs gave no clear gain (52%), so Legend does not use them.

**Why Legend uses a neural net.** A small net (63k weights, 51 KB download) trained on our own search's games replaces random play-outs. Over 400 games at 1 second a move, it scored 81% (int8 weights, as shipped) against the solver-only Legend. The net loads only when Legend is picked, so it doesn't slow the first visit.

### Undo (F13)

Undo takes back your last move and the computer's reply. It works on every computer level, one move at a time: after one undo, it waits until you play again. Online games have no undo.

### Hint (F14)

The hint button highlights one good move. It works at every level. Against Easy and Medium, the Hard search picks it in about 1 s. Against Hard and Legend, Legend's own search (with its neural net) picks it in about 3 s, so the hint is at least as strong as the computer you face.

### Resume after refresh (F15)

A game against the computer is saved in the browser after each move. Reopening the site offers "Continue your game".

## Playing a friend online

### Create and share (F6, F16)

1. Tap **Play a Friend**.
2. The lobby shows a 6-character code, such as `K7Q2XM`, and a **Share** button.
3. Share opens the phone's share menu (WhatsApp, Messages, and so on). On desktop it copies the link.
4. When the friend joins, the game starts for both. X and O are picked at random.

Codes use 31 characters: no 0, O, 1, I or L, so they are easy to read aloud. Lower case works when typing.

### Join (F6)

Open the link, or tap **Join with Code** and type it. Clear messages cover the failure cases:

| Situation | Message |
|---|---|
| Code doesn't exist or has expired | "No room with that code" |
| Room already has two players | "That room is full" |
| Code has a typo (wrong length or characters) | "That doesn't look like a room code" |

### Fair play (F7)

The server checks every move against the rules. A modified client cannot place an illegal move or move out of turn.

### Rejoin (F8)

- If you refresh, close the tab, or lose signal, you have **5 minutes** to come back. Opening the room link again puts you back in your seat with the board as it was.
- Your opponent sees "Waiting for X to come back" and a countdown.
- After 5 minutes, your opponent can claim the win.

**Why 5 minutes.** A refresh takes seconds. A tunnel or switching apps takes a minute or two. Five minutes covers both with room to spare, while a longer wait would keep dead games open.

### Rematch (F9)

After a game, either player can ask for a rematch. When both agree, a new game starts in the same room with X and O swapped.

## Pass and play (F9b)

Two people share one device and take turns. A banner shows whose turn it is.

## Learning the game

### Animated rules tour (F12)

Shown on the first visit, replayable from **How to Play**. Each step loops a short animation (about 3 seconds) on a mini board, with **Next** and **Skip**.

| Step | What you see | Caption |
|---|---|---|
| 1 | A mark drops into a cell | "Play in any cell to start." |
| 2 | An arrow runs from that cell to the matching small board, which glows | "Your cell picks their board." |
| 3 | Three in a row wins a small board; it turns into one big X | "Three in a row wins a small board." |
| 4 | Three won boards in a row; a line draws across | "Three small boards in a row wins the game." |
| 5 | A player is sent to a won board; every open board glows | "Sent to a finished board? Play anywhere." |

If the device is set to reduce motion, the tour shows still pictures instead. It is built from SVG and CSS only, a few KB, with no animation library.

### Replay (F19)

After any game, step through the moves with back and forward buttons, or drag a slider. The glow and last-move marker update at each step.

## Look and feel

### Design direction

The look is a **modern, app-like card style**. Every new screen and component should follow it.

- Each small board is a white card with rounded corners and a soft shadow, on a pale blue-grey page (`#F1F5F9`). There is no grey frame around the board; space between the cards marks the big grid.
- Cells inside a card are split by faint hairlines (`#E2E8F0`).
- X is blue (`#2563EB`, `#60A5FA` in dark). O is orange (`#EA580C`, `#FB923C` in dark).
- Dark theme: near-black page (`#070B14`) with dark cards (`#111827`), so the marks pop.
- Panels such as the replay bar and lobby use the same card look.

### Light and dark theme (F11)

The site starts in the device's theme. A sun/moon toggle in the corner switches it, and the choice is remembered.

### Vibration (F17)

A short buzz on each move, where the browser supports it (most Android browsers; iPhone Safari ignores it).

### Install as an app, play offline (F18)

Browsers offer "Add to Home Screen". The installed app opens full screen. Playing the computer and pass-and-play work with no signal. Online play needs a connection.

## Later

Candidates once version 1 is live, roughly in order of value:

| Feature | Notes |
|---|---|
| Sound effects | Small audio files, off by default |
| Emoji reactions in online games | A fixed set, so no moderation needed |
| Spectators | Read-only seat in a room |
| Online turn timer | Optional per room |
| Mistake review | Legend marks the moves where the win slipped away |
| Local win statistics | Stored in the browser only |
| Other languages | Captions are short, so translation is cheap |

Not planned: quick-match queue, leaderboards, accounts, chat. See [requirements.md](requirements.md#6-out-of-scope-for-version-1).
