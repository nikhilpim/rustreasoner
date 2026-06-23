/// A propositional variable, 0-indexed internally.
/// DIMACS uses 1-indexed variables; the parser is responsible for the conversion.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Var(pub u32);

/// A literal: a variable with a polarity (negated or not).
/// Compact encoding: `inner = 2 * var + sign`, where sign = 0 (positive) or 1 (negative).
/// This makes `!lit` a single XOR and keeps literals small and copy-cheap.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Lit(u32);

impl Lit {
    pub fn new(var: Var, positive: bool) -> Self {
        Lit(var.0 * 2 + (!positive as u32))
    }

    pub fn positive(var: Var) -> Self {
        Lit::new(var, true)
    }

    pub fn negative(var: Var) -> Self {
        Lit::new(var, false)
    }

    pub fn var(self) -> Var {
        Var(self.0 >> 1)
    }

    pub fn is_positive(self) -> bool {
        self.0 & 1 == 0
    }

    pub fn is_negative(self) -> bool {
        self.0 & 1 == 1
    }
}

impl std::ops::Not for Lit {
    type Output = Self;

    fn not(self) -> Self {
        Lit(self.0 ^ 1)
    }
}

impl std::fmt::Debug for Lit {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if self.is_positive() {
            write!(f, "Lit(+{})", self.var().0)
        } else {
            write!(f, "Lit(-{})", self.var().0)
        }
    }
}

/// Index into a `Formula`'s clause list. Newtype-wrapped per ADR-002.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct ClauseId(pub u32);

/// A disjunction of literals.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Clause {
    pub lits: Vec<Lit>,
}

impl Clause {
    pub fn new(lits: Vec<Lit>) -> Self {
        Clause { lits }
    }

    pub fn is_empty(&self) -> bool {
        self.lits.is_empty()
    }

    pub fn len(&self) -> usize {
        self.lits.len()
    }
}

/// A CNF formula: a conjunction of clauses over `num_vars` variables.
#[derive(Debug, Clone)]
pub struct Formula {
    pub num_vars: u32,
    pub clauses: Vec<Clause>,
}

impl Formula {
    pub fn new(num_vars: u32) -> Self {
        Formula {
            num_vars,
            clauses: Vec::new(),
        }
    }

    pub fn add_clause(&mut self, clause: Clause) -> ClauseId {
        let id = ClauseId(self.clauses.len() as u32);
        self.clauses.push(clause);
        id
    }

    pub fn num_clauses(&self) -> u32 {
        self.clauses.len() as u32
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lit_encoding_roundtrip() {
        for v in 0..16u32 {
            let var = Var(v);
            let pos = Lit::positive(var);
            let neg = Lit::negative(var);
            assert_eq!(pos.var(), var);
            assert_eq!(neg.var(), var);
            assert!(pos.is_positive());
            assert!(neg.is_negative());
        }
    }

    #[test]
    fn lit_negation() {
        let var = Var(3);
        let pos = Lit::positive(var);
        let neg = Lit::negative(var);
        assert_eq!(!pos, neg);
        assert_eq!(!neg, pos);
        assert_eq!(!!pos, pos);
    }

    #[test]
    fn lit_ordering_groups_by_var() {
        // Both polarities of var N sort before both polarities of var N+1.
        let v0_pos = Lit::positive(Var(0));
        let v0_neg = Lit::negative(Var(0));
        let v1_pos = Lit::positive(Var(1));
        assert!(v0_pos < v1_pos);
        assert!(v0_neg < v1_pos);
    }

    #[test]
    fn formula_add_clause_returns_sequential_ids() {
        let mut f = Formula::new(3);
        let id0 = f.add_clause(Clause::new(vec![Lit::positive(Var(0))]));
        let id1 = f.add_clause(Clause::new(vec![Lit::negative(Var(1))]));
        assert_eq!(id0, ClauseId(0));
        assert_eq!(id1, ClauseId(1));
        assert_eq!(f.num_clauses(), 2);
    }
}
