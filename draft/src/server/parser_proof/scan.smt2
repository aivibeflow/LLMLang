; One arbitrary whitespace step and the exit relation at the first
; non-space or exhausted cursor. eq is exact shared slice equality.
(declare-const at Int)
(declare-const width Int)
(declare-const eq Bool)
(declare-const tail Int)
(declare-const next Int)
(assert (and (<= 0 at max-size) (<= 0 width max-size) (<= 0 tail 255) (<= 0 next 255)))
(define-fun space () Bool (or (= next 32) (= next 9) (= next 13) (= next 10)))
(define-fun word ((x Int)) Bool (or (<= 97 x 122) (<= 65 x 90) (<= 48 x 57) (= x 95)))
(define-fun end () Int (+ at width))
(define-fun matched () Bool (not (or (> at n) (> width (- n at)) (not eq))))
(define-fun blocked () Bool (and (> width 0) (< end n) @tail@
                                @next@))
(define-fun result () Int (ite matched (ite blocked fail end) fail))
(assert (not (and
  (= space (or (<= 9 next 10) (= next 13) (= next 32)))
  (=> (and (< at n) space) (and (<= (+ at 1) n) (< (- n (+ at 1)) (- n at))))
  (=> matched (and (<= at end n) (=> (> width 0) (<= 0 (- width 1)))))
  (= (<= result n) (and (<= end n) eq
     (or (= width 0) (= end n) (not (word tail)) (and (< next 128) (not (word next))))))
  (= result (ite (<= result n) end fail))
  (=> (> at n) (= result fail)))))
