import Cpc.Logos
import Cpc.SmtTyping
open Eo SmtEval Smtm
set_option maxHeartbeats 10000000
set_option maxRecDepth 4096

theorem stuck : __eo_typeof Term.Stuck ≠ Term.Bool := by decide +kernel
theorem negative : native_zleq 0 (native_zneg 1) = false := by decide +kernel
theorem literal : __eo_typeof (Term.Boolean true) = Term.Bool := by decide +kernel
theorem noneInvalid : __smtx_type_wf SmtType.None ≠ true := by decide +kernel
#print axioms stuck
#print axioms negative
#print axioms literal
#print axioms noneInvalid
