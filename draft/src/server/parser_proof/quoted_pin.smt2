; at is the opening quote scanner's returned cursor, including fail.
(declare-const at Int)
(declare-const expected Int)
(declare-const same Bool)
(declare-const close Int)
(assert (and (<= 0 at fail) (<= 0 expected max-size) (<= 0 close 255)))
(define-fun short () Bool (or (> at n) (< (- n at) @required@)))
(define-fun result () Int (ite (or short (distinct close 34)
                                    (not (and (= expected 64) same))) fail (+ at 65)))
(assert (not (and
  (=> (not short) (< (+ at 64) n))
  (= result (ite (and (<= (+ at 65) n) (= expected 64) same (= close 34)) (+ at 65) fail))
  (=> (<= result n) (<= at result n)))))
