; start and n are USize. Only rejection needs room for the sentinel.
(declare-const start Int)
(declare-const a Int)
(declare-const b Int)
(declare-const c Int)
(declare-const d Int)
(assert (and (<= 0 start max-size) (<= 0 a 255) (<= 0 b 255) (<= 0 c 255) (<= 0 d 255)))
(define-fun header () Bool (not (or (> start n) (< (- n start) 4))))
(define-fun size () Int @decoded@)
(define-fun end () Int (+ start 4 size))
(define-fun result () Int
  (ite header (ite (> size (- n start 4)) fail end) fail))
(define-fun decoded () Int (+ a (* 256 (+ b (* 256 (+ c (* 256 d)))))))
(assert (not (and
  (=> header (and (<= 0 start (+ start 3)) (< (+ start 3) n)
                  (<= 0 size 4294967295) (= size decoded)))
  (= result (ite (<= (+ start 4 decoded) n) (+ start 4 decoded) fail))
  (=> (<= result n) (<= (+ start 4) result max-size)))))
