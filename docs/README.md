# TicTacTicTacToe docs

TicTacTicTacToe is a small, fast website for playing Ultimate TicTacToe against the computer or a friend.

| Doc | Read it to learn |
|---|---|
| [requirements.md](requirements.md) | What the game must do, for whom, and how well |
| [features.md](features.md) | Every feature in version 1, how it behaves, and what comes later |
| [design-high-level.md](design-high-level.md) | The big parts, how they connect, and why we chose them |
| [design-low-level.md](design-low-level.md) | Data layouts, messages, algorithms, numbers, and tests |
| [deploy.md](deploy.md) | How to deploy to real AWS (not done yet) |
| [checklist.md](checklist.md) | Every feature, tapped through and checked off |

## Status (2026-12-03)

| Part | State |
|---|---|
| Rules engine (Rust) | Built, unit tested |
| Computer players (Easy, Medium, Hard, Legend) | Built in `crates/engine/src/ai.rs`; Legend's neural net in `crates/engine/src/nn.rs` |
| Game server: rooms, moves, rejoin, forfeit, rematch | Built, tested end to end locally |
| AWS infrastructure (CDK) | Built, unit tested, deployed to AWS Emulator |
| Web app | Built (`web/`); every feature checked in `checklist.md` |
| GitHub Actions deploy | Workflow and role written; not run (see `deploy.md`) |

Planning notes, research and raw benchmark numbers are in [`../ultimate-tictactoe/`](../ultimate-tictactoe/).
