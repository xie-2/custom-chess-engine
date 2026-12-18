# ♟️ Chess Engine: Rust + Go

A chess engine written in **Rust**, plus **Go** tooling that lets it play on Lichess and tests new versions against old ones.

Goals: learn Rust and Go by building something fun, measurable and finishable.

---

## Architecture

```
                ┌──────────────┐
                │ Lichess API  │
                └──────▲───────┘
                       │ HTTPS (NDJSON streams)
┌──────────────────────┴───┐            ┌──────────────────────────┐
│ Go: bridge               │            │ Rust engine binary       │
│ plays games on Lichess   ├──UCI──────►│                          │
└──────────────────────────┘ stdin/out  │  uci     protocol loop   │
┌──────────────────────────┐            │  search  alpha-beta      │
│ Go: arena                ├──UCI──────►│  eval    score position  │
│ engine vs engine testing │            │  movegen legal moves     │
└──────────────────────────┘            │  board   bitboards, FEN  │
                                        └──────────────────────────┘
```

**Key idea:** the Rust engine is a standalone program that speaks **UCI**, a plain-text protocol over stdin/stdout. The Go programs launch it as a child process and talk to it through pipes. No FFI or cgo needed, and the engine works in any chess GUI too.

---

## Repo structure

```
chess/
├── README.md
├── engine/                     # Rust: cargo new engine
│   ├── Cargo.toml
│   └── src/
│       ├── main.rs             # starts the UCI loop
│       ├── board.rs            # Position, bitboards, FEN, make_move
│       ├── movegen.rs          # attack tables, legal move generation
│       ├── search.rs           # negamax + alpha-beta, iterative deepening
│       ├── eval.rs             # material + piece-square tables
│       ├── uci.rs              # UCI command parsing
│       └── perft.rs            # move-generator correctness tests
└── go/
    ├── go.mod                  # go mod init github.com/<you>/chess
    ├── internal/
    │   ├── uci/                # client that drives the engine process
    │   └── lichess/            # Lichess API client
    ├── cmd/
    │   ├── bridge/main.go      # Lichess bot
    │   └── arena/main.go       # tournament runner
    └── openings/               # opening positions (FEN list) for arena
```

---

## Core types (Rust)

```rust
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Color { White, Black }

#[derive(Clone, Copy)]
pub enum Piece { Pawn, Knight, Bishop, Rook, Queen, King }

#[derive(Clone, Copy)]
pub struct Position {
    pieces: [[u64; 6]; 2],   // [color][piece] bitboards; bit i = square i (a1 = 0, h8 = 63)
    side: Color,
    castling: u8,            // bits: WK, WQ, BK, BQ
    ep_square: Option<u8>,
    halfmove: u16,
    fullmove: u16,
}

#[derive(Clone, Copy)]
pub struct Move(u16);        // from (6 bits) | to (6 bits) | flags (4 bits)
```

---

## Plan

### Week 1: Rust engine plays legal chess ⬜

| Day | Build | Rust concepts | Done |
|---|---|---|---|
| 1 | `cargo new engine`; `Position` struct; FEN parsing; print board | structs, enums, `match`, `Option`, ownership | ✅ |
| 2 | `Move` encoding; precomputed knight/king/pawn attack tables; their move gen | bit ops on `u64`, arrays, `const`, iterators | ✅ |
| 3 | Sliding pieces (bishop/rook/queen) with ray loops; `make_move` | borrowing (`&` vs `&mut`), modules | ⬜ |
| 4 | Legality filter (king not in check), castling, en passant, promotion | `#[test]`, unit tests | ⬜ |
| 5 | **Perft day:** match all reference numbers below | `cargo test --release`, debugging | ⬜ |
| 6 | `eval` (material + PSTs); `search` (negamax + alpha-beta, fixed depth) | recursion, slices, integer scores | ⬜ |
| 7 | UCI loop + iterative deepening + time control; play it in Cute Chess | stdin, `String` parsing, `std::time` | ⬜ |

**Milestone:** the engine plays a full game in a GUI without making an illegal move.

### Week 2: Go Lichess bridge ⬜

- [ ] `go mod init`; write `internal/uci`: start the engine with `os/exec`, send commands and read responses through pipes
- [ ] Create a **new** Lichess account (it must have played zero games), generate an API token with the `bot:play` scope, then upgrade it with `POST /api/bot/account/upgrade`
- [ ] Stream events: `GET /api/stream/event` (NDJSON: one JSON object per line)
- [ ] Accept challenges: `POST /api/challenge/{id}/accept` (filter by time control / variant)
- [ ] For each game, run a goroutine that streams `GET /api/bot/game/stream/{gameId}`, sends positions to its own engine process, and posts moves with `POST /api/bot/game/{gameId}/move/{uci}`
- [ ] Graceful shutdown with `context.Context` and signals

**Milestone:** the bot accepts a challenge and plays a full game on Lichess.

**Go concepts:** goroutines, channels, `context`, `os/exec`, `net/http`, `encoding/json`, `bufio.Scanner`

### Week 3: Go arena (tournament runner) ⬜

- [ ] Load opening FENs; each opening is played twice with colours swapped
- [ ] Worker pool: N goroutines, each running games between engine A and engine B
- [ ] Use a Go chess library (e.g. `github.com/corentings/chess`) to check legality and detect mate, stalemate, repetition and the 50-move rule
- [ ] Collect W/D/L totals and print a live summary
- [ ] Estimate the Elo difference from the score fraction $s$:

$$\Delta_{\text{Elo}} = -400 \log_{10}\!\left(\frac{1}{s} - 1\right)$$

**Milestone:** `arena -a ./engine-v1 -b ./engine-v2 -games 200 -concurrency 8` reports which version is stronger.

**Go concepts:** worker pools, `sync.WaitGroup`, `sync/atomic` or mutexes, CLI flags

### Week 4+: Make it stronger (test every change in arena) ⬜

- [ ] Move ordering: MVV-LVA for captures, killer moves, history heuristic
- [ ] Quiescence search (avoid the horizon effect)
- [ ] Transposition table with Zobrist hashing
- [ ] Magic bitboards (verify with perft!)
- [ ] Null-move pruning, late move reductions
- [ ] Better eval: tapered midgame/endgame, pawn structure, king safety, mobility
- [ ] Opening book / endgame tablebases (stretch)
- [ ] Show the bot's Lichess rating on exie.ca (stretch)

---

## Perft reference numbers

Perft counts every leaf node of the move tree to a given depth. If your numbers match, your move generator is correct.

**Starting position** `rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1`

| Depth | Nodes |
|---|---|
| 1 | 20 |
| 2 | 400 |
| 3 | 8,902 |
| 4 | 197,281 |
| 5 | 4,865,609 |

**Kiwipete** (tests castling, en passant, promotions) `r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1`

| Depth | Nodes |
|---|---|
| 1 | 48 |
| 2 | 2,039 |
| 3 | 97,862 |
| 4 | 4,085,603 |

**Debug tip:** use "divide" (perft count per root move) and compare against Stockfish's `go perft N` to find the exact move that's wrong.

---

## UCI cheat sheet (minimum to support)

| GUI → engine | Engine → GUI |
|---|---|
| `uci` | `id name <name>`, `id author Eric Xie`, `uciok` |
| `isready` | `readyok` |
| `ucinewgame` | (reset state) |
| `position startpos moves e2e4 e7e5` | — |
| `position fen <fen> moves ...` | — |
| `go wtime 60000 btime 60000 winc 0 binc 0` | `info depth 5 score cp 34 nodes 12345 pv e2e4 ...` |
| `go depth 6` / `go movetime 1000` | `bestmove e2e4` |
| `stop` | `bestmove ...` (immediately) |
| `quit` | (exit) |

**Simple time control:** spend about $\frac{\text{time left}}{30} + \frac{\text{increment}}{2}$ per move.

---

## Rules I'm following

1. **Copy-make, not unmake.** `Position` is `Copy`, so `make_move` returns a new position. Fewer bugs, fewer borrow-checker fights.
2. **Simple first, fast later.** Ray loops before magic bitboards. Correctness before speed.
3. **Always benchmark with `--release`.** Debug builds are 10–50× slower.
4. **Perft must pass before touching search.**
5. **No strength change without an arena run.** Feelings lie; the Elo number doesn't.
6. **Commit after every milestone** so I can bisect regressions.

---

## Quick commands

```bash
# Rust engine
cd engine
cargo run --release                 # run engine (type UCI commands)
cargo test --release                # run perft + unit tests

# Go tools
cd go
go run ./cmd/bridge                 # needs LICHESS_TOKEN env var
go run ./cmd/arena -a ../engine/target/release/engine -b ./engine-old
```

---

## Resources

- **Rust:** *The Rust Programming Language* (the Book), chapters 1–10 before Day 3
- **Go:** *A Tour of Go*, then *Go by Example* for goroutines and channels
- **Chess programming:** Chess Programming Wiki (bitboards, perft, alpha-beta, move ordering)
- **Lichess bots:** Lichess API docs, Bot section
- **GUI for testing:** Cute Chess (also has `cutechess-cli` to compare against your arena)
- **Reference engine:** Stockfish, for perft divide and sanity checks

---

## Log

| Date | Progress | Notes |
|---|---|---|
| 2026-12-12 | Day 1 done: `Position`, FEN parse/print, 7 unit tests passing | Lichess bot account `xhz-chess-engine` created and upgraded to BOT |
| 2026-12-18 | Day 2 done: `Move(u16)` encoding, const-built knight/king/pawn attack tables, pseudo-legal pawn/knight/king moves (incl. promotions, e.p.); 21 tests | Startpos gives 20 moves = perft(1) |
