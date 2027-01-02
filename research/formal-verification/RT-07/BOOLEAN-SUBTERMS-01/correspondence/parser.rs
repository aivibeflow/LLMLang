use std::collections::BTreeMap;
use vstd::prelude::*;
use vstd::laws_cmp::*;
use vstd::arithmetic::power2::*;
use vstd::bits::lemma_usize_shl_is_mul;
use vstd::std_specs::btree::*;
use vstd::std_specs::cmp::OrdSpec;

verus! {
/*LIMIT*/

type Symbols<'a> = BTreeMap<&'a str, usize>;

spec fn ordered() -> bool {
    &&& obeys_cmp::<&str>()
    &&& forall|x: &str, y: &str| (#[trigger] x.cmp_spec(y) is Equal) <==> x@ == y@
}

spec fn bound(symbols: &Symbols, names: Seq<&str>) -> bool {
    &&& btree_map_inv(symbols)
    &&& names.len() <= MAX_VARIABLES
    &&& symbols@.len() == names.len()
    &&& forall|i: int| 0 <= i < names.len() ==>
        symbols@.contains_key(#[trigger] names[i]) && symbols@[names[i]] == i
    &&& forall|k: &str| #[trigger] symbols@.contains_key(k) ==>
        symbols@[k] < names.len() && names[symbols@[k] as int] == k
}

fn initial<'a>() -> (symbols: Symbols<'a>)
    requires ordered(),
    ensures bound(&symbols, Seq::empty()),
{
    /*INITIAL*/
}

fn declare<'a>(symbols: &mut Symbols<'a>, name: &'a str, Ghost(names): Ghost<Seq<&'a str>>) -> (ok: bool)
    requires ordered(), bound(old(symbols), names),
    ensures
        ok == (names.len() < 8 && !(exists|i: int| 0 <= i < names.len() && (#[trigger] names[i])@ == name@)),
        ok ==> bound(final(symbols), names.push(name)),
{
    if /*GUARD*/ || /*INSERT*/ {
        return false;
    }
    true
}

fn lookup(symbols: &Symbols, name: &str, Ghost(names): Ghost<Seq<&str>>) -> (out: Option<usize>)
    requires ordered(), bound(symbols, names),
    ensures
        out.is_some() ==> out.unwrap() < names.len(),
        forall|i: usize| (out == Some(i)) <==>
            (i < names.len() && (#[trigger] names[i as int])@ == name@),
{
    Some(/*LOOKUP*/)
}

fn count(symbols: &Symbols, Ghost(names): Ghost<Seq<&str>>) -> (rows: usize)
    requires ordered(), bound(symbols, names),
    ensures rows == pow2(names.len()), rows == (1usize << (names.len() as usize)), 1 <= rows <= 256,
{
    let ghost n = names.len() as usize;
    proof {
        reveal_with_fuel(vstd::arithmetic::power::pow, 10);
        assert(pow2(8) == 256) by(compute);
        lemma_pow2_pos(n as nat);
        if n < 8 { lemma_pow2_strictly_increases(n as nat, 8); }
        lemma_usize_shl_is_mul(1, n);
    }
    /*COUNT*/
}

// Compose the extracted transitions over an arbitrary declaration prefix.
// The input omits punctuation and has already passed the lexical guards.
spec fn distinct(names: Seq<&str>) -> bool {
    forall|i: int, j: int| 0 <= i < j < names.len() ==>
        (#[trigger] names[i])@ != (#[trigger] names[j])@
}

fn declarations<'a>(names: &[&'a str]) -> (result: Option<(Symbols<'a>, usize)>)
    requires ordered(),
    ensures
        result.is_some() == (names.len() <= 8 && distinct(names@)),
        result.is_some() ==> bound(&result.unwrap().0, names@)
            && result.unwrap().1 == pow2(names.len() as nat),
{
    let mut symbols = initial();
    let mut j = 0;
    while j < names.len()
        invariant
            ordered(),
            j <= names.len(),
            bound(&symbols, names@.take(j as int)),
            distinct(names@.take(j as int)),
        decreases names.len() - j,
    {
        let ghost prefix = names@.take(j as int);
        if !declare(&mut symbols, names[j], Ghost(prefix)) {
            return None;
        }
        assert(names@.take(j + 1) =~= prefix.push(names[j as int]));
        j += 1;
    }
    assert(names@.take(j as int) =~= names@);
    let rows = count(&symbols, Ghost(names@));
    Some((symbols, rows))
}
}
