# Structurally symmetric recursive terms

```ucm
scratch/main> builtins.merge
```

```unison
tick : Nat -> Boolean
tick number = match number with
  0 -> false
  _ -> odd (Nat.drop number 1)

odd : Nat -> Boolean
odd number = match number with
  0 -> false
  _ -> tick (Nat.drop number 1)
```

```ucm
scratch/main> update
```
