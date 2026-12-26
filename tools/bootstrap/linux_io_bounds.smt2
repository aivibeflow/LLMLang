; Arithmetic of the pinned ITER_UBUF fall-through. No model of a kernel,
; translation, callbacks, architectural faults or physical memory.
(set-logic QF_BV)
(define-sort Word () (_ BitVec 64))
(declare-const b Word)
(declare-const p Word)
(declare-const n Word)
(declare-const request Word)
(declare-const u Word)
(declare-const i Word)
(define-fun left () Word (bvsub n p))
; cmovbe in R, cmova in W
(define-fun m () Word (ite (bvule left request) left request))
(define-fun copied () Word (bvsub m u))
(define-fun next () Word (bvadd p copied))
(define-fun remaining () Word (bvsub (bvadd left u) m))
(define-fun end () Word (bvadd b n))
(push)
(assert (bvule p n))
(assert (bvule n (_ bv16384 64)))
(push)
; Zero, partial and full residual are all included. Fault fixup is
; conditional on a valid RCX residual. Failed access_ok keeps u=m.
(assert (bvule u m))
(check-sat)
(assert (or (bvugt copied m) (bvugt m left)
            (distinct remaining (bvsub n next))))
(check-sat)
(pop)
(push)
(assert (bvugt copied m))
(check-sat)
(pop)
; Apply to copied and to any byte offset i<m respectively.
(push)
(assert (bvule i left))
(assert (or (bvult (bvadd p i) p) (bvugt (bvadd p i) n)
            (and (bvult i left) (= (bvadd p i) n))))
(check-sat)
(pop)
; For q = p+i with p <= q < n.
(declare-const q Word)
(assert (bvule p q))
(assert (bvult q n))
(assert (bvugt b (_ bv0 64)))
(assert (bvule end #x00007fffffffefff))
(assert (or (bvult (bvadd b q) (bvadd b p)) (bvuge (bvadd b q) end)))
(push)
(assert (bvuge end b))
(check-sat)
(pop)
(check-sat)
(pop)

; The little-endian word test marks the first zero byte. Later bits
; may also be set after a borrow, so only compare the first set bit.
(declare-const x Word)
(define-fun mask () Word
  (bvand (bvadd x #xfefefefefefefeff) (bvnot x) #x8080808080808080))
(define-fun lowest ((v Word)) Word (bvand v (bvneg v)))
(define-fun first () Word
  (ite (= ((_ extract 7 0) x) #x00) #x0000000000000080
  (ite (= ((_ extract 15 8) x) #x00) #x0000000000008000
  (ite (= ((_ extract 23 16) x) #x00) #x0000000000800000
  (ite (= ((_ extract 31 24) x) #x00) #x0000000080000000
  (ite (= ((_ extract 39 32) x) #x00) #x0000008000000000
  (ite (= ((_ extract 47 40) x) #x00) #x0000800000000000
  (ite (= ((_ extract 55 48) x) #x00) #x0080000000000000
  (ite (= ((_ extract 63 56) x) #x00) #x8000000000000000
                                    #x0000000000000000)))))))))
(push)
(assert (distinct (lowest mask) first))
(check-sat)
(pop)
(assert (distinct mask first))
(check-sat)
