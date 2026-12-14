# CLAUDE.md

## Git commits and PRs
- Never add `Co-Authored-By: Claude` (or any co-author line for Claude/Anthropic) to commit messages.
- No Claude watermarks anywhere: no "Generated with Claude Code" lines, 🤖 footers, or Claude attribution in commits, PR descriptions, code, or docs.
- Commits are authored as the user only.

## Project
- See README.md for the plan and architecture (Rust UCI engine in `engine/`, Go tools in `go/`).
- Rust comes from Homebrew's keg-only rustup: `export PATH=/opt/homebrew/opt/rustup/bin:$PATH` if `cargo` isn't found.
- Test: `cd engine && cargo test --release`. Perft must pass before touching search.
- `.env` holds `LICHESS_TOKEN`; it is gitignored and must never be committed or printed.
