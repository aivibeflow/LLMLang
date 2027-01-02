# Rename, recursion, and replacement in Unison

```ucm
scratch/main> builtins.merge
```

```unison
left : Nat
left = 3

choose : Boolean -> Nat
choose gate = if gate then left else 7

even : Nat -> Boolean
even n = match n with
  0 -> true
  _ -> odd (Nat.drop n 1)

odd : Nat -> Boolean
odd n = match n with
  0 -> false
  _ -> even (Nat.drop n 1)
```

```ucm
scratch/main> update
scratch/main> find.verbose choose
scratch/main> find.verbose left
scratch/main> find.verbose even
scratch/main> find.verbose odd
scratch/main> dependents left
```

```unison
> (choose true, choose false, even 2, odd 2)
```

```ucm
scratch/main> move.term left renamed
scratch/main> move.term even tick
scratch/main> find.verbose choose
scratch/main> find.verbose renamed
scratch/main> find.verbose tick
scratch/main> find.verbose odd
scratch/main> dependents renamed
```

```unison
odd : Nat -> Boolean
odd number = match number with
  0 -> false
  _ -> tick (Nat.drop number 1)

tick : Nat -> Boolean
tick number = match number with
  0 -> true
  _ -> odd (Nat.drop number 1)

choose : Boolean -> Nat
choose enabled = if enabled then renamed else 7
```

```ucm
scratch/main> update
scratch/main> find.verbose choose
scratch/main> find.verbose renamed
scratch/main> find.verbose tick
scratch/main> find.verbose odd
```

```unison
renamed : Nat
renamed = 4
```

```ucm
scratch/main> update
scratch/main> find.verbose choose
scratch/main> find.verbose renamed
scratch/main> find.verbose tick
scratch/main> find.verbose odd
scratch/main> dependents renamed
```

```unison
> (choose true, choose false, tick 2, odd 2)
```

```unison
tick : Nat -> Boolean
tick number = match number with
  0 -> true
  _ -> odd (Nat.drop number 2)

odd : Nat -> Boolean
odd number = match number with
  0 -> false
  _ -> tick (Nat.drop number 1)
```

```ucm
scratch/main> update
scratch/main> find.verbose choose
scratch/main> find.verbose renamed
scratch/main> find.verbose tick
scratch/main> find.verbose odd
```

```unison
> (choose true, choose false, tick 2, odd 2)
```
