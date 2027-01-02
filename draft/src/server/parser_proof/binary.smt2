; Abstract the exact scan chain by the success of each token at its
; reached cursor. A failed scan remains failed for all later calls.
(declare-const open Bool)
(declare-const ret Bool)
(declare-const lhs Bool)
(declare-const op Int)
(declare-const symbol Bool)
(declare-const rhs Bool)
(declare-const semi Bool)
(declare-const close Bool)
(declare-const eof Bool)
(assert (or (= op 0) (= op 42) (= op 43) (= op 45)))
(define-fun prefix () Bool (and open ret lhs))
(define-fun result () Int (ite (and prefix symbol rhs semi close eof) op 0))
(assert (not (and
  (= (distinct result 0) (and open ret lhs (distinct op 0) symbol rhs semi close eof))
  (=> (distinct result 0) (= result op)))))
