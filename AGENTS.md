# AGENTS.md

Instructions for any coding agent (Claude Code, Codex, Cursor, etc.) working in this repo.

## Project

**NetEvade** is a local desktop app that gets past SNI-based firewalls (campus, office, ISP) without a VPN, with first-class support for gaming and live streaming. It is a better, friendlier successor to [Sidestep](https://github.com/Cosmic-Infinity/Sidestep).

- **Shell:** Tauri v2 (`src-tauri/`, Rust)
- **UI:** React 19 + TypeScript + Vite + Tailwind CSS v4 + shadcn/ui conventions (`src/`)
- **Engine:** a local CONNECT proxy inside the app (`src-tauri/src/proxy.rs`) that splits the TLS ClientHello; no admin rights. `sysproxy.rs` sets and restores the Windows proxy (Windows only).
- **Engine (later, for games and UDP):** zapret2 run by a separate elevated helper service. The UI never runs elevated.
- **Design system:** [DESIGN.md](DESIGN.md). Read it before touching any UI.
- **Research and plan:** `docs/` is local-only (gitignored). Read `docs/research-and-plan.md` if it exists for architecture context.

## Commands

```sh
pnpm install          # install JS deps
pnpm tauri dev        # run the desktop app (Vite on :1420 + Rust)
pnpm build            # type-check + build the front end
pnpm tauri build      # production bundle
cd src-tauri && cargo check   # check Rust only
cd src-tauri && cargo test    # Rust tests
```

Use **pnpm**, never npm or yarn.

## Layout

```
src/                  React front end
  components/         pages (Services, Settings); shadcn-style primitives go in ui/ when needed
  lib/utils.ts        cn() helper, shared focus ring
  index.css           design tokens (Tailwind v4 @theme)
src-tauri/            Tauri Rust app
  src/lib.rs          app builder, commands
  tauri.conf.json     window, bundle, security config
  capabilities/       Tauri permission sets
DESIGN.md             visual design system and component library rules
docs/                 local-only research (gitignored)
```

---

## Behavioural guidelines

Based on [Andrej Karpathy's observations on LLM coding mistakes](https://github.com/forrestchang/andrej-karpathy-skills). These lean toward caution over speed. For trivial tasks, use judgement.

### 1. Think before coding

**Don't assume. Don't hide confusion. Surface tradeoffs.**

- State your assumptions. If unsure, ask.
- If a request has more than one reading, lay them out. Don't pick one silently.
- If a simpler approach exists, say so. Push back when it's warranted.
- If something is unclear, stop, name what's confusing, and ask.

### 2. Simplicity first

**The least code that solves the problem. Nothing speculative.**

- No features beyond what was asked.
- No abstractions for code used once.
- No "flexibility" or config nobody asked for.
- No error handling for cases that can't happen.
- If 200 lines could be 50, rewrite it.

Test: would a senior engineer call this overcomplicated? If yes, simplify.

### 3. Surgical changes

**Touch only what you must. Clean up only your own mess.**

- Don't "improve" nearby code, comments or formatting.
- Don't refactor what isn't broken.
- Match the existing style, even if you'd do it differently.
- Spot unrelated dead code? Mention it; don't delete it.
- Remove imports, variables and functions that *your* change made unused. Leave pre-existing dead code alone unless asked.

Test: every changed line traces back to the request.

### 4. Goal-driven execution

**Define success. Loop until it's verified.**

Turn tasks into checkable goals:

- "Add validation" → write tests for bad input, then make them pass.
- "Fix the bug" → write a test that reproduces it, then make it pass.
- "Refactor X" → tests pass before and after.

For multi-step work, state a short plan first:

```
1. [step] → verify: [check]
2. [step] → verify: [check]
```

---

## Project rules

### Safety (this app touches the network stack)

- **Never leave the network broken.** Any process that installs a packet filter (WinDivert, nftables rules) must be tied to a lifetime guard (Windows Job Object with KILL_ON_JOB_CLOSE, or cleanup on start for Linux rules).
- **Any change to the Windows proxy setting goes through `sysproxy.rs`**, which restores it on disconnect, exit, crash and next logon.
- **The UI process never runs elevated.** Privileged work goes through the helper over an ACL'd named pipe / Unix socket.
- **Verify bundled engine binaries** (SHA-256) before spawning them.
- **No telemetry, no accounts, no remote servers** unless the user explicitly opts in.
- Validate everything that crosses a trust boundary: Tauri commands, pipe messages, imported profiles.

### Front end

- Follow [DESIGN.md](DESIGN.md): tokens from `src/index.css`, no hard-coded colours, Manrope only, rounded and minimal.
- Use the library picked for the job in DESIGN.md. Don't hand-roll dialogs, menus, toasts or command palettes.
- Keep it accessible: keyboard reachable, visible focus, WCAG AA contrast, honour `prefers-reduced-motion`.

### Rust

- `cargo fmt` and `cargo clippy` clean.
- No `unwrap()` on anything that can fail at runtime outside tests; return errors to the UI with a plain-English message.

### Git

- **Commit and push straight to `main`** for now. No feature branches unless asked.
- **Never open a pull request without the owner's explicit permission.**
- **Do not add AI co-author or "generated with" lines** to commits or PRs. No `Co-Authored-By:` trailers.
- Commit messages: short imperative subject (≤ 72 chars), optional body explaining *why*.
- Never commit secrets, `.env` files, or anything under `docs/`.
