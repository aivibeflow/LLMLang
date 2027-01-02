spec fn declaration(s: Seq<&str>, i: int, name: &str) -> bool {
    &&& s[5*i]@ == "("@
    &&& s[5*i+1]@ == "declare-const"@
    &&& s[5*i+2] == name
    &&& name@ != "true"@ && name@ != "false"@
    &&& s[5*i+3]@ == "Bool"@
    &&& s[5*i+4]@ == ")"@
}

spec fn declarations_at(s: Seq<&str>, names: Seq<&str>) -> bool {
    forall|i: int| 0 <= i < names.len() ==> declaration(s, i, #[trigger] names[i])
}

spec fn assertion(s: Seq<&str>, names: Seq<&str>, t: Term, a: usize, b: usize) -> bool {
    &&& a + 3 < b <= s.len()
    &&& s[a as int]@ == "("@
    &&& s[a+1]@ == "assert"@
    &&& s[b-1]@ == ")"@
    &&& reads(t, s, (a+2) as usize, (b-1) as usize, names, 0)
}

spec fn assertions_at(s: Seq<&str>, names: Seq<&str>, ts: Seq<Term>, cuts: Seq<usize>, end: usize) -> bool {
    &&& cuts.len() == ts.len() + 1
    &&& cuts[0] == 5 * names.len()
    &&& cuts[ts.len() as int] == end
    &&& forall|i: int| 0 <= i < ts.len() ==>
        assertion(s, names, #[trigger] ts[i], cuts[i], cuts[i+1])
}

impl Query {
    fn from_tokens(input: &[&str]) -> (result: Option<Self>)
        requires ordered(),
        ensures result.is_some() ==> {
            let q = result.unwrap();
            &&& 1 <= q.assertions.len() <= 256
            &&& forall|i: int| 0 <= i < q.assertions.len() ==> (#[trigger] q.assertions[i]).valid()
            &&& exists|names: Seq<&str>, cuts: Seq<usize>| {
                &&& names.len() <= 8 && distinct(names)
                &&& q.valuations == pow2(names.len())
                &&& declarations_at(input@, names)
                &&& #[trigger] assertions_at(input@, names, q.assertions@, cuts, input.len() as usize)
            }
        },
    {
        let mut tokens = Cursor { input, pos: 0 };
        let mut symbols = initial();
        let mut assertions = Vec::<Term>::new();
        let ghost mut names: Seq<&str> = Seq::empty();
        let ghost mut cuts = seq![0usize];
        /*LOOP*/
            invariant
                ordered(), bound(&symbols, names), distinct(names), declarations_at(input@, names),
                tokens.input == input, tokens.pos <= input.len(),
                assertions.len() <= 256,
                forall|i: int| 0 <= i < assertions.len() ==> (#[trigger] assertions@[i]).valid(),
                assertions_at(input@, names, assertions@, cuts, tokens.pos),
            decreases input.len() - tokens.pos,
        {
            let ghost prev_names = names;
            let ghost prev_args = assertions@;
            let ghost prev_cuts = cuts;
            let ghost start = tokens.pos;
            /*OPEN*/ { return None; }
            let command = tokens.next()?;
            if /*DECL*/ {
                assert(start == 5 * names.len());
                /*NAME*/
                if /*RESERVED*/ || /*SORT*/
                    || !declare(&mut symbols, name, Ghost(names)) {
                    return None;
                }
                /*END_DECL*/ { return None; }
                proof {
                    assert(input@[start+2] == name);
                    assert(names.push(name)[names.len() as int] == name);
                    names = names.push(name);
                    cuts = seq![tokens.pos];
                    assert forall|i: int| 0 <= i < names.len() implies
                        declaration(input@, i, #[trigger] names[i]) by {
                        if i < prev_names.len() { assert(names[i] == prev_names[i]); }
                        else { assert(5*i == start); }
                    }
                    assert(declarations_at(input@, names));
                    assert(assertions_at(input@, names, assertions@, cuts, tokens.pos));
                }
            } else if /*ASSERT*/ {
                /*PUSH*/
                /*END_ASSERT*/ { return None; }
                proof {
                    assert(cuts[assertions.len()-1] == start);
                    assert(reads(assertions[assertions.len()-1], input@, (start+2) as usize, (tokens.pos-1) as usize, names, 0));
                    cuts = cuts.push(tokens.pos);
                    assert forall|i: int| 0 <= i < assertions.len() implies
                        assertion(input@, names, #[trigger] assertions@[i], cuts[i], cuts[i+1]) by {
                        if i < prev_args.len() {
                            assert(assertions[i] == prev_args[i]);
                            assert(cuts[i] == prev_cuts[i] && cuts[i+1] == prev_cuts[i+1]);
                        } else {
                            assert(cuts[i] == start);
                            assert(cuts[i+1] == tokens.pos);
                        }
                    }
                    assert(assertions_at(input@, names, assertions@, cuts, tokens.pos));
                }
            } else {
                return None;
            }
        }
        if assertions.is_empty() { return None; }
        assert(tokens.pos == input.len());
        assert(assertions_at(input@, names, assertions@, cuts, input.len() as usize));
        Some(Self { valuations: count(&symbols, Ghost(names)), assertions })
    }
}
