// A split state contains completed words and the unfinished final word.
type Words = Seq<Seq<char>>;
type State = (Words, Seq<char>);

spec fn finish(st: State) -> Words {
    if st.1.len() == 0 { st.0 } else { st.0.push(st.1) }
}

spec fn feed(st: State, c: char, direct: bool) -> State {
    if c == ' ' || c == '\t' || c == '\n' || c == '\r' || c == '\x0c' {
        (finish(st), Seq::empty())
    } else if direct && (c == '(' || c == ')') {
        (finish(st).push(seq![c]), Seq::empty())
    } else {
        (st.0, st.1.push(c))
    }
}

spec fn scan(s: Seq<char>, direct: bool) -> State
    decreases s.len(),
{
    if s.len() == 0 { (Seq::empty(), Seq::empty()) }
    else { feed(scan(s.drop_last(), direct), s.last(), direct) }
}

spec fn space(s: Seq<char>, target: char) -> Seq<char>
    decreases s.len(),
{
    if s.len() == 0 { Seq::empty() }
    else {
        let prefix = space(s.drop_last(), target);
        if s.last() == target { prefix.push(' ').push(target).push(' ') }
        else { prefix.push(s.last()) }
    }
}

proof fn scan_step(s: Seq<char>, c: char)
    ensures scan(s.push(c), false) == feed(scan(s, false), c, false),
{
    assert(s.push(c).drop_last() =~= s);
}

proof fn space_step(s: Seq<char>, c: char, target: char)
    ensures space(s.push(c), target) == if c == target {
        space(s, target).push(' ').push(c).push(' ')
    } else { space(s, target).push(c) },
{
    assert(s.push(c).drop_last() =~= s);
}

proof fn spacing(s: Seq<char>)
    ensures scan(space(space(s, '('), ')'), false) == scan(s, true),
    decreases s.len(),
{
    if s.len() > 0 {
        let p = s.drop_last();
        let c = s.last();
        assert(p.push(c) =~= s);
        spacing(p);
        space_step(p, c, '(');
        let a = space(p, '(');
        let b = space(a, ')');
        if c == '(' {
            space_step(a, ' ', ')');
            space_step(a.push(' '), c, ')');
            space_step(a.push(' ').push(c), ' ', ')');
        } else {
            space_step(a, c, ')');
        }
        if c == '(' || c == ')' {
            scan_step(b, ' ');
            scan_step(b.push(' '), c);
            scan_step(b.push(' ').push(c), ' ');
            assert(Seq::<char>::empty().push(c) =~= seq![c]);
        } else {
            scan_step(b, c);
        }
    }
}

spec fn spells(input: Seq<&str>, words: Words) -> bool {
    &&& input.len() == words.len()
    &&& forall|i: int| 0 <= i < input.len() ==> (#[trigger] input[i])@ == words[i]
}

// Observable Peekable contract expressed on the unread suffix. The
// underlying split iterator is fused, including after a peek at EOF.
spec fn unread<'a>(cursor: &Cursor<'a>) -> Seq<&'a str> {
    if cursor.pos >= cursor.input.len() { Seq::empty() }
    else { cursor.input@.skip(cursor.pos as int) }
}

spec fn head_of<'a>(s: Seq<&'a str>) -> Option<&'a str> {
    if s.len() == 0 { None } else { Some(s[0]) }
}

spec fn tail_of<'a>(s: Seq<&'a str>) -> Seq<&'a str> {
    if s.len() == 0 { s } else { s.skip(1) }
}
