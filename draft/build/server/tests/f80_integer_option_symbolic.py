"""Check integral F80 conversions and their tagged Option contracts with Z3."""

import ctypes
from ctypes.util import find_library


LAYOUT = """
(set-logic QF_BVFP)
(declare-const head (_ BitVec 16))
(declare-const significand (_ BitVec 64))
(define-fun sign () (_ BitVec 1) ((_ extract 15 15) head))
(define-fun exponent () (_ BitVec 15) ((_ extract 14 0) head))
(define-fun fraction () (_ BitVec 63) ((_ extract 62 0) significand))
(define-fun explicit () (_ BitVec 1) ((_ extract 63 63) significand))
; F80::from_words normalizes any mismatched explicit bit to canonical NaN.
(assert (= (= exponent #b000000000000000) (= explicit #b0)))
(define-fun value () (_ FloatingPoint 15 64)
  ((_ to_fp 15 64) (concat sign exponent fraction)))
(define-fun negative () Bool (= sign #b1))
(define-fun zero () Bool (= significand #x0000000000000000))
(define-fun unbiased () (_ BitVec 32)
  (bvsub ((_ zero_extend 17) exponent) #x00003fff))
(define-fun in_exponent_range () Bool
  (and (bvsge unbiased #x00000000) (bvsle unbiased #x0000003f)))
(define-fun shift () (_ BitVec 64)
  (bvand ((_ zero_extend 32) (bvsub #x0000003f unbiased)) #x000000000000003f))
(define-fun magnitude () (_ BitVec 64)
  (ite (bvslt unbiased #x00000000) #x0000000000000000 (bvlshr significand shift)))
(define-fun integral_magnitude () Bool
  (= (bvshl magnitude shift) significand))
"""


def query(width, signed, mutation=None):
    limit = 1 << (width - signed)
    lower = f"(- {limit}.0)" if signed else "0.0"
    maximum = f"#x{limit - 1:016x}"
    negative_bound = f"#x{limit:016x}" if signed else "#x0000000000000000"
    if not signed and width == 64:
        below = "true"
    else:
        below = f"(bvule magnitude {maximum})"
    signed_payload = "(ite negative (bvneg magnitude) magnitude)" if signed else "magnitude"
    good_magnitude = "true" if mutation == "allow_fraction" else "integral_magnitude"
    accepted = "(ite negative (bvule magnitude " + negative_bound + ") " + below + ")"
    if mutation == "allow_out_of_range":
        accepted = "true"
    payload = f"((_ extract {width - 1} 0) {signed_payload})"
    if mutation == "bad_payload":
        payload = f"(bvxor {payload} (_ bv1 {width}))"
    to_word = "fp.to_sbv" if signed else "fp.to_ubv"

    return LAYOUT + f"""
(define-fun native_some () Bool
  (and (or zero (and in_exponent_range {good_magnitude})) {accepted}))
(define-fun payload () (_ BitVec {width}) {payload})
(define-fun actual () (_ BitVec {width + 1})
  (ite native_some (concat #b1 payload) (_ bv0 {width + 1})))
(define-fun fits () Bool
  (and (fp.geq value ((_ to_fp 15 64) RNE {lower}))
       (fp.lt value ((_ to_fp 15 64) RNE {limit}.0))
       (fp.eq value (fp.roundToIntegral RTZ value))))
(define-fun integer () (_ BitVec {width}) ((_ {to_word} {width}) RTZ value))
(define-fun expected () (_ BitVec {width + 1})
  (ite fits (concat #b1 integer) (_ bv0 {width + 1})))
; Either a checked Some/None difference or a wrong proof-only value in its domain.
(assert (or (distinct actual expected) (and fits (distinct payload integer))))
(check-sat)
"""


def solver():
    library = find_library("z3")
    assert library, "libz3 is required"
    z3 = ctypes.CDLL(library)
    z3.Z3_mk_config.restype = ctypes.c_void_p
    z3.Z3_mk_context.argtypes = [ctypes.c_void_p]
    z3.Z3_mk_context.restype = ctypes.c_void_p
    z3.Z3_del_config.argtypes = [ctypes.c_void_p]
    z3.Z3_del_context.argtypes = [ctypes.c_void_p]
    z3.Z3_eval_smtlib2_string.argtypes = [ctypes.c_void_p, ctypes.c_char_p]
    z3.Z3_eval_smtlib2_string.restype = ctypes.c_char_p

    def prove(program):
        config = z3.Z3_mk_config()
        context = z3.Z3_mk_context(config)
        z3.Z3_del_config(config)
        try:
            timed_program = "(set-option :timeout 15000)\n" + program
            return z3.Z3_eval_smtlib2_string(context, timed_program.encode()).decode().strip()
        finally:
            z3.Z3_del_context(context)
    return prove


def main():
    prove = solver()
    for signed in (False, True):
        for width in (8, 16, 32, 64):
            name = f"{'I' if signed else 'U'}{width}"
            actual = prove(query(width, signed))
            assert actual == "unsat", (name, actual)
            print(f"{name}: verified Option tag and exact integer payload", flush=True)
    for mutation in ("allow_fraction", "allow_out_of_range", "bad_payload"):
        actual = prove(query(64, True, mutation))
        assert actual == "sat", (mutation, actual)
        print(f"{mutation}: counterexample found", flush=True)


if __name__ == "__main__":
    main()
