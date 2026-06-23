# `rustreasoner` — An Extensible SMT Solver in Rust

(`rustreasoner`: a reasoning engine — SAT/SMT decision procedures — written in Rust.)

**Author:** Nikhil Pimpalkhare
**Status:** Phase 0 — not yet started
**Last updated:** 2026-06-23

---

## 0. How to use this document

This file is both a **manifesto** (the architectural north star) and a **live project
state machine**. It is written for two readers: Nikhil, and Claude Code.

**Conventions:**

- The **Current Status** block (Section 8) is the single source of truth for "where are
  we." Read it first, every session.
- Tasks are checkboxes (`- [ ]` / `- [x]`). When a task is completed, check its box **and**
  update Section 8.
- Architectural decisions are recorded as ADRs (Section 5). Do not silently contradict an
  ADR; if a decision needs revisiting, add a new ADR that supersedes the old one and note
  the supersession.
- Phases are roughly sequential, but sub-tasks within a phase can be reordered. Do not
  start a new *phase* without the previous phase's milestone being met.
- **Correctness-first**: a slow correct version always precedes a fast one, and the slow
  version is *kept* as a differential-testing oracle. Never delete the reference
  implementations.

**Instruction to Claude Code:** At the start of a working session, read Section 8, then the
relevant phase. When you finish a unit of work, (1) check the box, (2) update Section 8's
"Current sub-task" / "Next action," and (3) if you made a non-obvious design choice, append
an ADR. Prefer clarity over cleverness; optimizations must be justified by a benchmark in
`benches/`.

---

## 1. Vision & goals

Build a well-architected, fully-understood SMT solver in Rust that serves as a long-lived
research platform.

1. **Comprehension & extensibility.** Every component is understood end-to-end. New ideas
   from papers can be slotted in without fighting the architecture. The central
   extensibility seam is the `Theory` trait (ADR-007).
2. **Linear-arithmetic research.** The LRA/LIA theory solvers are first-class, heavily
   instrumented, and easy to A/B test. The long-term aim is novel linear-arithmetic
   techniques.
3. **Learn Rust by building.** Idiomatic Rust throughout — traits for interfaces,
   index/arena data structures for graph-shaped data, `cargo` workspace hygiene, property
   testing, fuzzing, and benchmarking.

**Non-goals (for now):** beating Z3/cvc5 on raw speed; supporting every SMT-LIB theory;
quantifiers; bit-vectors; strings. These can come later but are explicitly out of scope
until the LRA platform is solid.

---

## 2. Guiding architectural principles

- **Correctness before speed.** Build the obvious version, prove it correct by testing, then
  optimize against benchmarks. Keep the slow version as an oracle.
- **The theory interface is sacred.** The SAT core and the theory solvers communicate
  *only* through the `Theory` trait. The SAT core knows nothing about arithmetic.
- **Index-based, not pointer-based.** Terms, clauses, e-nodes, tableau rows, etc. live in
  `Vec`s and are referred to by newtype-wrapped integer indices (`Var(u32)`,
  `ClauseId(u32)`, `TermId(u32)`). Avoid `Rc<RefCell<…>>` for the core data structures —
  it fights the borrow checker, fragments the heap, and is slow. (ADR-002)
- **Validate every answer.** SAT models are checked against the formula; UNSAT results emit
  a checkable proof (DRAT for SAT). Soundness bugs must be loud.
- **Standard formats in, standard formats out.** DIMACS for SAT, SMT-LIB 2 for SMT, so the
  whole SAT-COMP / SMT-COMP benchmark world is available for testing.


---

## 3. Repository structure

A `cargo` workspace of focused crates. The `sat` crate has **no dependency** on the SMT
machinery, so it remains a usable standalone SAT solver (ADR-003).

```
rustreasoner/
├── Cargo.toml                 # workspace manifest
├── MANIFESTO.md               # this file
├── rust-toolchain.toml        # pinned stable toolchain
├── rustfmt.toml, clippy config
├── crates/
│   ├── sat/                   # CDCL SAT solver (standalone, theory-free)
│   ├── logic/                 # sorts, terms, hash-consing, formula DAG, CNF/Tseitin
│   ├── smt/                   # DPLL(T) core, Theory trait, theory combination
│   ├── theories/              # diff-logic, EUF, LRA, LIA  (one module each)
│   ├── parser/                # DIMACS + SMT-LIB 2
│   └── cli/                   # binary: read file, solve, print result/model/proof
├── benches/                   # criterion benchmarks
├── fuzz/                      # cargo-fuzz targets
└── tests/                     # integration tests + benchmark corpora
```

Crate dependency order (build them in this order): `sat` → `parser` → `cli` (SAT
milestone), then `logic` → `smt` → `theories` (SMT milestone).

---

## 4. The roadmap

### Phase 0 — Foundations & scaffolding

- [x] Install Rust via `rustup`; pin stable in `rust-toolchain.toml`.
- [ ] Create the cargo workspace; scaffold `sat`, `parser`, `cli`.
- [ ] Core SAT types in `sat`
- [ ] DIMACS CNF parser in `parser`.
- [ ] `cli` skeleton: parse a `.cnf`

**Milestone:** `cargo run -- problem.cnf` parses and reports the instance.

### Phase 1 — DPLL baseline (correct, simple)

**Milestone:** a correct reference solver. 

### Phase 2 — CDCL (the real SAT solver)

**Milestone:** solves non-trivial SAT-COMP-style instances in reasonable time; results match the Phase 1 oracle on every test where the oracle terminates.

### Phase 3 — SAT: trust & performance infrastructure

**Milestone:** every UNSAT answer is proof-checked; fuzzing finds no discrepancies vs. the
oracle.

### Phase 4 — SMT core (DPLL(T))

- [ ] `logic` crate: sorts, terms, **hash-consing** interner (maximal subterm sharing),
      Boolean structure over a formula DAG.
- [ ] SMT-LIB 2 parser in `parser` (start with the subset you need; grow it).
- [ ] Tseitin CNF conversion from arbitrary Boolean structure.
- [ ] **The `Theory` trait** — the central extensibility seam (ADR-007). Illustrative shape:

  ```rust
  /// The contract between the DPLL(T) core and a theory solver.
  /// The core asserts theory atoms as the SAT search assigns them, and
  /// expects the theory to (a) detect T-inconsistency, (b) propagate
  /// T-implied literals, and (c) *explain* every conflict/propagation so
  /// the SAT core can learn a clause.
  pub trait Theory {
      /// A theory atom became true (or false, encoded in the Lit).
      /// Returns a conflict explanation if this makes the state T-inconsistent.
      fn assert(&mut self, lit: Lit) -> Result<(), Conflict>;

      /// Full consistency check (called at decision-complete points,
      /// and optionally eagerly). `final_check` distinguishes the two.
      fn check(&mut self, final_check: bool) -> Result<(), Conflict>;

      /// Theory propagation: literals T-implied by the current assertions,
      /// each paired with a lazily-producible explanation.
      fn propagate(&mut self) -> Vec<Lit>;

      /// The clause justifying a previously propagated literal
      /// (or the empty/learned clause for a conflict).
      fn explain(&mut self, lit: Lit) -> Clause;

      /// Incremental backtracking, in lockstep with SAT decision levels.
      fn push(&mut self);
      fn pop(&mut self, levels: usize);

      /// Produce a theory model once SAT+T is satisfiable.
      fn model(&self) -> TheoryModel;
  }
  ```

- [ ] Online DPLL(T) loop: drive the SAT core, route theory literals to `assert`, do theory
      propagation, turn theory conflicts into learned clauses, keep `push/pop` synced to
      decision levels.
- [ ] A trivial stub theory (always-consistent) to exercise the plumbing end-to-end.

**Milestone:** the SAT core + stub theory solve purely-Boolean SMT-LIB instances; the
theory interface is exercised through assert/propagate/explain/push/pop.

### Phase 5 — First real theory: Difference Logic (arithmetic warm-up)

Constraints of the form `x − y ≤ c`. Simplest theory that genuinely exercises propagation
*and* explanation; a natural runway to LRA.

**Milestone:** the full DPLL(T) loop produces correct, explained results on difference-logic
benchmarks.

### Phase 6 — Linear Real Arithmetic (the research-platform core)

The heart of the project. Built for instrumentation and iteration.

- [ ] General Simplex à la **Dutertre & de Moura (CAV'06)**: a tableau plus per-variable
      bounds, with the "general simplex for DPLL(T)" pivoting.
- [ ] Bland's rule (or similar) for guaranteed termination.
- [ ] Theory propagation from bound implications.
- [ ] Conflict explanation: a minimal infeasible set of bounds.
- [ ] **Exact rational arithmetic** (soundness requires it — floats are wrong at
      boundaries). Start with `num-rational`; revisit with `rug`/`malachite` if profiling
      demands (ADR-005).
- [ ] Model extraction (a rational point) + validation.
- [ ] Differential-test against Z3/cvc5 on QF_LRA benchmarks.
- [ ] Instrumentation: pivot counts, conflict stats, time breakdowns; pluggable pivot rules
      for experiments.

**Milestone:** correct, explained, exact QF_LRA solving, with an instrumented simplex you
can experiment on.

### Phase 7 — Linear Integer Arithmetic



**Milestone:** correct QF_LIA / QF_LIRA solving, cross-checked against an external solver.

### Phase 8 — Theory combination

- [ ] Nelson–Oppen combination for disjoint, stably-infinite theories (e.g., EUF + LRA).
- [ ] EUF via congruence closure / e-graph, if not already built. *(EUF is the conventional
      "first theory"; here it is deferred in favor of the arithmetic path — see ADR-008.)*
- [ ] Variable purification; equality propagation between theories.

**Milestone:** EUF + LRA combined correctly on QF_UFLRA benchmarks.

### Phase 9 — Research platform 

Where goal #2 connects to the new job. 

**Milestone:** new LRA ideas can be implemented and
benchmarked against a baseline with one command.

---

## 5. Architectural Decision Records (ADRs)

- **ADR-001 — Rust, cargo workspace, multi-crate.** Chosen for performance, the trait
  system (clean theory interface), and to satisfy goal #3.
- **ADR-002 — Index/arena data structures instead of `Rc<RefCell>`.** Newtype-wrapped integer
  indices into `Vec`s for all core graph-shaped data. Faster, cache-friendly, and avoids
  fighting the borrow checker.
- **ADR-003 — `sat` is standalone.** No dependency on `smt`/`logic`; remains a usable
  standalone CDCL solver.
- **ADR-004 — Correctness-first with a retained oracle.** A slow, obvious reference
  implementation (Phase 1 DPLL) is kept permanently for differential testing.
- **ADR-005 — Exact rational arithmetic for LRA.** Required for soundness. Start with
  `num-rational`; reconsider after profiling.
- **ADR-006 — DIMACS + SMT-LIB 2 as I/O formats.** Unlocks the SAT-COMP / SMT-COMP
  benchmark ecosystem.
- **ADR-007 — The `Theory` trait is the sole extensibility seam.** The SAT core is
  theory-agnostic; all theory interaction goes through assert/check/propagate/explain/
  push/pop.
- **ADR-008 — Difference logic before EUF; EUF deferred to Phase 8.** Prioritizes the
  arithmetic research path. Revisit if EUF is needed earlier for combination work.

*(Append new ADRs here as decisions are made.)*

---

## 6. Testing & correctness strategy

- **Unit tests** per module, colocated.
- **Property tests** (`proptest`): e.g., a found model always satisfies the formula; UNSAT
  is stable under clause reordering.
- **Differential testing**: fast solver vs. the Phase 1 oracle (SAT); our solver vs.
  Z3/cvc5 (SMT). Disagreements are bugs.
- **Fuzzing** (`cargo-fuzz`): random CNF / SMT-LIB inputs, differential oracle.
- **Proof checking**: DRAT proofs for SAT UNSAT, verified by `drat-trim`.
- **Model validation**: every SAT/SMT model is substituted back and checked.
- **Benchmark regression** (`criterion`): performance changes are visible per commit;
  optimizations must show a win here before landing.

---

## 7. Research directions (goal #2)

## 8. Current status  ⟵ *read this first; keep it updated*

- **Current phase:** Phase 0 — Foundations & scaffolding
- **Current sub-task:** scaffold cargo workspace with `sat`, `parser`, `cli` crates
- **Last completed milestone:** none yet
- **Next action:** Create the cargo workspace manifest and scaffold the `sat`, `parser`, and `cli` crates (Phase 0, task 2).
- **Open questions / parking lot:**
  - Confirm difference-logic-before-EUF ordering (ADR-008) still matches priorities.
  - Pick the exact-rational library when Phase 6 begins (ADR-005).
