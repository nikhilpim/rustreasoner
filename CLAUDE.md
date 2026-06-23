# CLAUDE.md — rustreasoner

An extensible SMT solver in Rust, built as a long-lived research platform for
linear-arithmetic decision procedures, eventually bridging to probabilistic
inference (Weighted Model Integration).

## Source of truth — read this first, every session

`MANIFESTO.md` holds the architecture, the phased roadmap, the ADR log, and the
live project state. **At the start of every session, open `MANIFESTO.md`, read
Section 9 "Current Status," then read the phase it names — before doing anything
else.** Sections 2 (principles) and 5 (ADRs) hold the full rules and their
rationale; the short list below is a distilled, always-in-context mirror of them.

## When you finish a unit of work

1. Check the task's box in `MANIFESTO.md`.
2. Update Section 9 (current sub-task / last completed milestone / next action).
3. If you made a non-obvious design choice, append an ADR to Section 5. Never
   silently contradict an existing ADR — supersede it with a new one and note it.

## Always-on rules

Distilled from §2 and §5 — these apply to *every* action, so they live here in
context (the full statements and rationale are in the manifesto):

- **Correctness before speed.** Obvious version first; keep the slow reference
  implementations as differential oracles and validate every result (ADR-004).
- **Index/arena data, not pointers** — no `Rc<RefCell<…>>` for core structures (ADR-002).
- **Exact rationals, never floats**, in arithmetic theories (ADR-005).
- **Optimizations need a `criterion` benchmark** in `benches/` to justify them.

## Commands

(Fill in as the workspace is built.)

- Check: `cargo fmt --check && cargo clippy -- -D warnings && cargo test`
- Run:   `cargo run -p cli -- <file.cnf | file.smt2>`
- Bench: `cargo bench`
