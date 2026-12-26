; Independent arithmetic cross-check of two returning short transfers
; around an Interrupted result. No syscall, address validity or liveness axiom.
(set-logic QF_LIA)
(declare-const n Int)
(declare-const p Int)
(declare-const a Int)
(declare-const b Int)
(declare-const base Int)
(declare-const byte Int)
(define-fun max () Int 18446744073709551615)
(assert (and (<= 0 base) (<= (+ base n) max) (<= 0 p) (< p n)))
; Exact positive and pre-transfer error updates on reported counts.
(define-fun step ((offset Int) (result Int)) Int
  (ite (> result 0) (+ offset result) offset))
(define-fun q () Int (step p a))
(define-fun retry () Int (step q (- 4)))
(define-fun done () Int (step retry b))
(assert (and (< 0 a) (< a (- n p)) (<= a 2147479552)))
(assert (and (< 0 b) (<= b (- n retry)) (<= b 2147479552)))
; Reachable completion on the second success.
(push)
(assert (= done n))
(check-sat)
(pop)
; Same suffix after interruption, two disjoint progress segments,
; endpoint safety, and a strictly smaller remainder on each success.
(push)
(assert (or (distinct (+ base retry) (+ base q))
            (distinct (- n retry) (- n q))
            (<= q p) (<= done retry) (> done n) (> (+ base done) max)
            (distinct done (+ p a b))
            (and (<= p byte) (< byte done)
                 (not (xor (and (<= p byte) (< byte q))
                           (and (<= retry byte) (< byte done)))))))
(check-sat)
(pop)
; A positive advance can consume less than the entire remainder.
; Neither EOF nor a terminal EFBIG changes that count.
(assert (< done n))
(push)
(assert (or (distinct (step done 0) (+ p a b))
            (distinct (step done (- 27)) (+ p a b))))
(check-sat)
(pop)
; Concrete negative controls, both positive results are short.
(assert (and (= n 6) (= p 0) (= a 2) (= b 2)))
(check-sat)
(push)
(assert (or (distinct retry 2) (distinct (- n retry) 4) (distinct done 4)))
(check-sat)
(pop)
; Reset replays an accepted byte. Increment skips one.
(push)
(assert (and (<= 0 byte) (< byte q) (< byte b)))
(check-sat)
(pop)
(push)
(assert (and (= byte q) (< byte (+ retry 1)) (< byte done)))
(check-sat)
(pop)
; A returning Interrupted step preserves the open guard and rank.
; A second interrupt can repeat the same state.
(push)
(assert (and (< retry n) (= (- n retry) (- n q)) (= (step retry (- 4)) retry)))
(check-sat)
(pop)
