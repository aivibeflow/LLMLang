; Byte at the first non-space, or -1 at an invalid/exhausted cursor.
(declare-const next Int)
(assert (<= (- 1) next 255))
(define-fun op () Int @operator@)
(assert (not (= op (ite (or (= next 42) (= next 43) (= next 45)) next 0))))
