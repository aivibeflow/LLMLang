// P01: Snapshot the initial source so overlapping ranges have exact semantics.
method Copy(a: array<int>, src: nat, dst: nat, len: nat)
  requires src + len <= a.Length && dst + len <= a.Length
  modifies a
  ensures a[dst..dst + len] == old(a[src..src + len])
  ensures a[..dst] == old(a[..dst]) && a[dst + len..] == old(a[dst + len..])
{
  ghost var before := a[..];
  var saved := a[src..src + len];
  var i := 0;
  while i < len
    invariant 0 <= i <= len
    invariant a[dst..dst + i] == saved[..i]
    invariant a[..dst] == before[..dst] && a[dst + len..] == before[dst + len..]
    decreases len - i
  {
    a[dst + i] := saved[i]; // P01 write
    i := i + 1;
  }
}

predicate Sorted(s: seq<int>)
{
  forall i, j :: 0 <= i <= j < |s| ==> s[i] <= s[j]
}

// P02: Preserve the complete remaining search interval.
method Search(a: array<int>, key: int) returns (index: int)
  requires Sorted(a[..])
  ensures index == -1 || (0 <= index < a.Length && a[index] == key)
  ensures index == -1 ==> key !in a[..]
{
  var lo, hi := 0, a.Length;
  while lo < hi
    invariant 0 <= lo <= hi <= a.Length
    invariant forall j :: 0 <= j < a.Length && (j < lo || hi <= j) ==> a[j] != key
    decreases hi - lo
  {
    var mid := lo + (hi - lo) / 2;
    if a[mid] < key {
      assert forall j :: lo <= j <= mid ==> a[j] <= a[mid];
      lo := mid + 1; // P02 lower
    } else if key < a[mid] {
      assert forall j :: mid <= j < hi ==> a[mid] <= a[j];
      hi := mid;
    } else {
      return mid;
    }
  }
  assert forall j :: 0 <= j < a.Length ==> a[..][j] != key;
  return -1;
}

// P03: Select the minimum of the remaining range and swap it into place.
method {:isolate_assertions} Sort(a: array<int>, start: nat, len: nat)
  requires start + len <= a.Length
  modifies a
  ensures Sorted(a[start..start + len])
  ensures multiset(a[start..start + len]) == multiset(old(a[start..start + len]))
  ensures a[..start] == old(a[..start]) && a[start + len..] == old(a[start + len..])
{
  var end := start + len;
  var head := start;
  while head < end
    invariant start <= head <= end
    invariant forall i, j :: start <= i <= j < head ==> a[i] <= a[j]
    invariant forall i, j :: start <= i < head <= j < end ==> a[i] <= a[j]
    invariant multiset(a[start..end]) == multiset(old(a[start..end]))
    invariant a[..start] == old(a[..start]) && a[end..] == old(a[end..])
    decreases end - head
  {
    var best, scan := head, head + 1;
    while scan < end
      invariant head <= best < scan <= end
      invariant forall k :: head <= k < scan ==> a[best] <= a[k]
      decreases end - scan
    {
      if a[scan] < a[best] {
        best := scan;
      }
      scan := scan + 1;
    }
    if best != head {
      ghost var before := a[..];
      var left, right := a[head], a[best];
      assert a[start..end] == a[start..head] + [left] + a[head + 1..best] + [right] + a[best + 1..end];
      a[head], a[best] := right, left; // P03 swap
      assert a[start..end] ==
        before[start..head] + [a[head]] + before[head + 1..best] + [a[best]] + before[best + 1..end];
      assert multiset(a[start..end]) == multiset(before[start..end]); // P03 multiset guidance
    }
    head := head + 1;
  }
  assert forall i, j :: 0 <= i <= j < len ==> a[start..end][i] <= a[start..end][j];
}

// P04: A bidirectional two-node link, with an unrelated node in the frame.
class Node {
  var next: Node?
  var prev: Node?
}

predicate Valid(n: Node)
  reads n, n.next, n.prev
{
  (n.next == null || n.next.prev == n) && (n.prev == null || n.prev.next == n)
}

method Link(a: Node, b: Node, unrelated: Node)
  requires a != b && a != unrelated && b != unrelated
  requires a.next == null && b.prev == null
  requires Valid(a) && Valid(b) && Valid(unrelated)
  modifies a, b
  ensures a.next == b && b.prev == a
  ensures Valid(a) && Valid(b) && Valid(unrelated)
  ensures a.prev == old(a.prev) && b.next == old(b.next)
  ensures unrelated.next == old(unrelated.next) && unrelated.prev == old(unrelated.prev)
{
  a.next := b;
  b.prev := a; // P04 reciprocal
}

datatype Tree = Empty | Branch(left: Tree, right: Tree)
newtype Count = value: int | 0 <= value < 0x1_0000_0000_0000_0000 witness 0

function Nodes(t: Tree): nat
{
  match t
  case Empty => 0
  case Branch(left, right) => 1 + Nodes(left) + Nodes(right)
}

// P05: The bound is stated independently of the structural recursion.
method CountNodes(t: Tree) returns (count: Count)
  requires Nodes(t) < 0x1_0000_0000_0000_0000
  ensures count as int == Nodes(t)
  decreases t
{
  match t
  case Empty =>
    count := 0;
  case Branch(left, right) =>
    var l := CountNodes(left);
    var r := CountNodes(right); // P05 right
    count := (1 + (l as int) + (r as int)) as Count;
}
