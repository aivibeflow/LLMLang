; Arbitrary slot in the two consecutive loops. a,b are the exact
; alternative scanner matches at this cursor. live includes "return"
; for the literal slots. Output is written even when neither matches.
(declare-const slot Int)
(declare-const slots Int)
(declare-const live Bool)
(declare-const a Bool)
(declare-const b Bool)
(declare-const stored Bool)
(declare-const close Bool)
(declare-const delimiter Bool)
(declare-const old Int)
(assert (and (<= 0 slots max-size) (<= 0 slot) (< slot 4)))
(define-fun write () Bool (= slots 4))
(define-fun byte () Int (ite write (ite (and live a) 0 1) old))
(define-fun selected () Bool (ite (and live a) true (and live b)))
(define-fun advanced () Bool
  (and write (ite (and (= slot 1) stored) (and selected close) selected) delimiter))
(assert (not (and
  (=> write (and (< slot slots) (<= 0 byte 1)
    (=> (< slot 2) (<= (+ slot 1) 2))
    (=> (>= slot 2) (<= (+ slot 1) 4))))
  (=> (not write) (= byte old))
  (= advanced (and write live (or a b) (or (distinct slot 1) (not stored) close) delimiter))
  (=> advanced (= byte (ite a 0 1)))
  (=> (and write (not live)) (= byte 1)))))
