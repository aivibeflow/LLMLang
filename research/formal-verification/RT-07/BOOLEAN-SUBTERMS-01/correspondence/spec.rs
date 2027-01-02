impl Term {
    spec fn valid(&self) -> bool
        decreases self,
    {
        match self {
            Self::Constant(_) => true,
            Self::Variable(i) => *i < 8,
            Self::Not(t) => t.valid(),
            Self::And(ts) =>
                forall|i: int| 0 <= i < ts.len() ==> (#[trigger] ts[i]).valid(),
            Self::Or(ts) =>
                forall|i: int| 0 <= i < ts.len() ==> (#[trigger] ts[i]).valid(),
            Self::Equal(a, b) | Self::Implies(a, b) => a.valid() && b.valid(),
        }
    }

    spec fn holds(&self, row: usize) -> bool
        decreases self,
    {
        match self {
            Self::Constant(b) => *b,
            Self::Variable(i) => bit(row, *i),
            Self::Not(t) => !t.holds(row),
            Self::And(ts) =>
                forall|i: int| 0 <= i < ts.len() ==> (#[trigger] ts[i]).holds(row),
            Self::Or(ts) =>
                exists|i: int| 0 <= i < ts.len() && (#[trigger] ts[i]).holds(row),
            Self::Equal(a, b) => a.holds(row) == b.holds(row),
            Self::Implies(a, b) => a.holds(row) ==> b.holds(row),
        }
    }
}

impl Query {
    spec fn eval(&self) -> spec_fn(usize, usize) -> bool {
        |r: usize, i: usize| self.assertions[i as int].holds(r)
    }
}

proof fn bit_at(row: usize, i: usize)
    requires i < 8,
    ensures ((row & (1usize << i)) != 0) == (((row >> i) & 1usize) == 1),
{
    assert(((row & (1usize << i)) != 0) == (((row >> i) & 1usize) == 1)) by(bit_vector)
        requires i < 8usize;
}

// Lift the checked interval to assignments in declaration order. The caller
// supplies the parser's declaration count and row count relation.
spec fn bit(row: usize, i: usize) -> bool {
    ((row >> i) & 1usize) == 1
}

proof fn encode(n: usize, assignment: spec_fn(usize) -> bool) -> (row: usize)
    requires n <= 8,
    ensures row < (1usize << n),
        forall|i: usize| i < n ==> #[trigger] bit(row, i) == assignment(i),
    decreases n,
{
    if n == 0 {
        assert((1usize << 0usize) == 1usize) by(bit_vector);
        0
    } else {
        let k = (n - 1) as usize;
        let low = encode(k, assignment);
        let high = assignment(k);
        let row = low | (if high { 1usize << k } else { 0usize });
        assert(row < (1usize << n) && (((row >> k) & 1usize) == 1) == high)
            by(bit_vector)
            requires 0usize < n <= 8usize, k == (n - 1usize) as usize,
                low < (1usize << k),
                row == (low | (if high { 1usize << k } else { 0usize }));
        assert forall|i: usize| i < n implies #[trigger] bit(row, i) == assignment(i) by {
            if i < k {
                assert(((row >> i) & 1usize) == ((low >> i) & 1usize))
                    by(bit_vector)
                    requires i < k < 8usize,
                        row == (low | (if high { 1usize << k } else { 0usize }));
                assert(bit(low, i) == assignment(i));
            }
        }
        row
    }
}

impl Query {
    proof fn refuted_assignment(&self, n: usize, assignment: spec_fn(usize) -> bool)
        requires n <= 8, self.valuations == (1usize << n),
            !(exists|r: usize| r < self.valuations &&
                #[trigger] rows::satisfies(self.eval(), r, self.assertions.len())),
        ensures exists|r: usize| r < self.valuations &&
            !#[trigger] rows::satisfies(self.eval(), r, self.assertions.len()) &&
            (forall|i: usize| i < n ==> #[trigger] bit(r, i) == assignment(i)),
    {
        let row = encode(n, assignment);
        assert(!rows::satisfies(self.eval(), row, self.assertions.len()));
    }
}
