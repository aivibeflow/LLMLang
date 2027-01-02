spec fn legal(name: &str) -> bool {
    let bs = name.spec_bytes();
    &&& bs.len() > 0
    &&& bs[0].is_ascii_alphabetic()
    &&& forall|i: int| 0 <= i < bs.len() ==>
        (#[trigger] bs[i]).is_ascii_alphanumeric() || bs[i] == b'_'
}

fn identifier(name: &str) -> (r: Option<bool>)
    ensures r == Some(true) ==> legal(name),
{
    let bytes = name.as_bytes();
    let mut it = bytes.iter();
    let ghost xs = it.remaining();
    let pred = |ch: &u8| -> (ok: bool)
        ensures ok == (ch.is_ascii_alphanumeric() || *ch == b'_'),
        { let ch = *ch; /*PREDICATE*/ };
    if /*CHARS*/ { return Some(false); }
    assert(bytes.len() > 0);
    assert(bytes[0].is_ascii_alphabetic());
    assert forall|i: int| 0 <= i < bytes.len() implies
        ((#[trigger] bytes[i]).is_ascii_alphanumeric() || bytes[i] == b'_') by {
        assert(pred.ensures((xs[i],), true));
        assert(*xs[i] == bytes[i]);
    }
    Some(true)
}

spec fn parsed(input: Seq<&str>, q: Query, names: Seq<&str>, cuts: Seq<usize>) -> bool {
    &&& names.len() <= 8 && distinct(names)
    &&& q.valuations == pow2(names.len())
    &&& declarations_at(input, names)
    &&& assertions_at(input, names, q.assertions@, cuts, input.len() as usize)
}

spec fn rejects(q: Query, n: usize, f: spec_fn(usize) -> bool) -> bool {
    exists|r: usize| r < q.valuations &&
        !#[trigger] rows::satisfies(q.eval(), r, q.assertions.len()) &&
        (forall|i: usize| i < n ==> #[trigger] bit(r, i) == f(i))
}

fn checked(wire: &str, input: &[&str], key: &str, payload: &[u8]) -> (result: Option<Query>)
    requires ordered(), spells(input@, finish(scan(/*SPACED*/, false))),
    ensures result.is_some() ==> {
        let q = result.unwrap();
        &&& spells(input@, finish(scan(wire@, true)))
        &&& wire.spec_bytes().len() <= 8192 && wire.is_ascii()
        &&& 1 <= q.assertions.len() <= 256
        &&& key.spec_bytes().len() == 64 && payload.len() == 64 + q.valuations
        &&& forall|i: int| 0 <= i < 64 ==> payload[i] == key.spec_bytes()[i]
        &&& forall|r: int| 0 <= r < q.valuations ==>
            (#[trigger] payload[64+r] < q.assertions.len()
             && !q.assertions[payload[64+r] as int].holds(r as usize))
        &&& exists|names: Seq<&str>, cuts: Seq<usize>| {
            &&& #[trigger] parsed(input@, q, names, cuts)
            &&& forall|f: spec_fn(usize) -> bool| #[trigger] rejects(q, names.len() as usize, f)
        }
    },
{
    let bytes = wire.as_bytes();
    assert(bytes.len() == wire.spec_bytes().len());
    /*GUARD*/
    proof { spacing(wire@); }
    let q = Query::from_tokens(input)?;
    if !q.check(key, payload) { return None; }
    proof {
        let (names, cuts) = choose|names: Seq<&str>, cuts: Seq<usize>| {
            &&& names.len() <= 8 && distinct(names)
            &&& q.valuations == pow2(names.len())
            &&& declarations_at(input@, names)
            &&& #[trigger] assertions_at(input@, names, q.assertions@, cuts, input.len() as usize)
        };
        assert(parsed(input@, q, names, cuts));
        let n = names.len() as usize;
        lemma_usize_shl_is_mul(1, n);
        assert forall|f: spec_fn(usize) -> bool| #[trigger] rejects(q, n, f) by {
            q.refuted_assignment(n, f);
        }
    }
    Some(q)
}
