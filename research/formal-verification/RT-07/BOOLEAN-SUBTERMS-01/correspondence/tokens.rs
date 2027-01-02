struct Cursor<'a> {
    input: &'a [&'a str],
    pos: usize,
}

impl<'a> Cursor<'a> {
    fn peek(&self) -> (out: Option<&'a str>)
        ensures out == if self.pos < self.input.len() { Some(self.input[self.pos as int]) } else { None },
    {
        if self.pos < self.input.len() { Some(self.input[self.pos]) } else { None }
    }

    fn next(&mut self) -> (out: Option<&'a str>)
        ensures final(self).input == old(self).input,
            out.is_some() ==> old(self).pos < old(self).input.len()
                && out.unwrap() == old(self).input[old(self).pos as int]
                && final(self).pos == old(self).pos + 1,
    {
        let x = self.peek()?;
        self.pos += 1;
        Some(x)
    }
}

spec fn builds(op: &str, args: Seq<Term>, t: Term) -> bool {
    match t {
        Term::Not(a) => op@ == "not"@ && args.len() == 1 && *a == args[0],
        Term::And(ts) => op@ == "and"@ && args.len() >= 2 && ts@ == args,
        Term::Or(ts) => op@ == "or"@ && args.len() >= 2 && ts@ == args,
        Term::Equal(a,b) => op@ == "="@ && args.len() == 2 && *a == args[0] && *b == args[1],
        Term::Implies(a,b) => op@ == "=>"@ && args.len() == 2 && *a == args[0] && *b == args[1],
        _ => false,
    }
}

spec fn reads(t: Term, s: Seq<&str>, lo: usize, hi: usize, names: Seq<&str>, d: int) -> bool
    decreases 65 - d,
{
    &&& lo < hi <= s.len()
    &&& d <= 64
    &&& if s[lo as int]@ != "("@ {
        &&& hi == lo + 1
        &&& match t {
            Term::Constant(v) => s[lo as int]@ == (if v { "true"@ } else { "false"@ }),
            Term::Variable(i) => i < names.len() && names[i as int]@ == s[lo as int]@
                && s[lo as int]@ != "true"@ && s[lo as int]@ != "false"@,
            _ => false,
        }
    } else {
        &&& hi >= lo + 3
        &&& s[hi - 1]@ == ")"@
        &&& exists|args: Seq<Term>, cuts: Seq<usize>| {
            &&& builds(s[lo + 1], args, t)
            &&& cuts.len() == args.len() + 1
            &&& cuts[0] == lo + 2 && cuts[args.len() as int] == hi - 1
            &&& forall|i: int| 0 <= i < args.len() ==>
                reads(#[trigger] args[i], s, cuts[i], cuts[i+1], names, d+1)
        }
    }
}

impl Term {
    fn parse(tokens: &mut Cursor, symbols: &Symbols, depth: usize,
        Ghost(names): Ghost<Seq<&str>>) -> (out: Option<Self>)
        requires ordered(), bound(symbols, names),
        ensures out.is_some() ==> final(tokens).input == old(tokens).input
            && old(tokens).pos < final(tokens).pos <= old(tokens).input.len()
            && out.unwrap().valid()
            && reads(out.unwrap(), old(tokens).input@, old(tokens).pos, final(tokens).pos, names, depth as int),
        decreases 65 - depth,
    {
        let ghost start = tokens.pos;
        let ghost mut cuts = seq![(start + 2) as usize];
        /*BODY*/
        let t = Self::reduce(op, args)?;
        assert(reads(t, tokens.input@, start, tokens.pos, names, depth as int));
        Some(t)
    }
// BEGIN LOOP
        invariant
            ordered(), bound(symbols, names), depth <= 64,
            tokens.input == old(tokens).input,
            start == old(tokens).pos,
            start + 2 <= tokens.pos <= tokens.input.len(),
            tokens.input[start as int]@ == "("@, tokens.input[start + 1] == op,
            cuts.len() == args.len() + 1, cuts[0] == start + 2,
            cuts[args.len() as int] == tokens.pos,
            forall|i: int| 0 <= i < args.len() ==> (#[trigger] args[i]).valid()
                && reads(args[i], tokens.input@, cuts[i], cuts[i+1], names, depth + 1),
        decreases tokens.input.len() - tokens.pos,
// END LOOP
    fn reduce(op: &str, mut args: Vec<Term>) -> (out: Option<Self>)
        requires forall|i: int| 0 <= i < args.len() ==> (#[trigger] args[i]).valid(),
        ensures out.is_some() ==> out.unwrap().valid() && builds(op, args@, out.unwrap()),
    {
        /*REDUCTION*/
