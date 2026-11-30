// Lean compiler output
// Module: SourceQuerySemantics
// Imports: public import Init public meta import Init
#include <lean/lean.h>
#if defined(__clang__)
#pragma clang diagnostic ignored "-Wunused-parameter"
#pragma clang diagnostic ignored "-Wunused-label"
#elif defined(__GNUC__) && !defined(__CLANG__)
#pragma GCC diagnostic ignored "-Wunused-parameter"
#pragma GCC diagnostic ignored "-Wunused-label"
#pragma GCC diagnostic ignored "-Wunused-but-set-variable"
#endif
#ifdef __cplusplus
extern "C" {
#endif
lean_object* lean_obj_tag_nat(lean_object*);
lean_object* lean_int_neg(lean_object*);
lean_object* lean_int_add(lean_object*, lean_object*);
lean_object* lean_int_sub(lean_object*, lean_object*);
lean_object* lean_int_mul(lean_object*, lean_object*);
uint8_t lean_int_dec_eq(lean_object*, lean_object*);
uint8_t lean_int_dec_lt(lean_object*, lean_object*);
uint8_t lean_int_dec_le(lean_object*, lean_object*);
lean_object* l_Repr_addAppParen(lean_object*, lean_object*);
uint8_t lean_nat_dec_le(lean_object*, lean_object*);
lean_object* lean_nat_to_int(lean_object*);
uint8_t lean_nat_dec_le(lean_object*, lean_object*);
uint8_t lean_nat_dec_eq(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_ExprSort_ctorIdx___impl(uint8_t);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_ExprSort_ctorIdx___impl___boxed(lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_ExprSort_ctorElim___redArg(lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_ExprSort_ctorElim___redArg___boxed(lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_ExprSort_ctorElim(lean_object*, lean_object*, uint8_t, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_ExprSort_ctorElim___boxed(lean_object*, lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_ExprSort_int_elim___redArg(lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_ExprSort_int_elim___redArg___boxed(lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_ExprSort_int_elim(lean_object*, uint8_t, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_ExprSort_int_elim___boxed(lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_ExprSort_bool_elim___redArg(lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_ExprSort_bool_elim___redArg___boxed(lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_ExprSort_bool_elim(lean_object*, uint8_t, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_ExprSort_bool_elim___boxed(lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT uint8_t lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_ExprSort_ofNat(lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_ExprSort_ofNat___boxed(lean_object*);
LEAN_EXPORT uint8_t lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_instDecidableEqExprSort(uint8_t, uint8_t);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_instDecidableEqExprSort___boxed(lean_object*, lean_object*);
static const lean_string_object lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_instReprExprSort_repr___closed__0_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 42, .m_capacity = 42, .m_length = 41, .m_data = "LLMLang.SourceQuerySemantics.ExprSort.int"};
static const lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_instReprExprSort_repr___closed__0 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_instReprExprSort_repr___closed__0_value;
static const lean_ctor_object lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_instReprExprSort_repr___closed__1_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 3}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_instReprExprSort_repr___closed__0_value)}};
static const lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_instReprExprSort_repr___closed__1 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_instReprExprSort_repr___closed__1_value;
static const lean_string_object lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_instReprExprSort_repr___closed__2_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 43, .m_capacity = 43, .m_length = 42, .m_data = "LLMLang.SourceQuerySemantics.ExprSort.bool"};
static const lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_instReprExprSort_repr___closed__2 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_instReprExprSort_repr___closed__2_value;
static const lean_ctor_object lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_instReprExprSort_repr___closed__3_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 3}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_instReprExprSort_repr___closed__2_value)}};
static const lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_instReprExprSort_repr___closed__3 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_instReprExprSort_repr___closed__3_value;
static lean_once_cell_t lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_instReprExprSort_repr___closed__4_once = LEAN_ONCE_CELL_INITIALIZER;
static lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_instReprExprSort_repr___closed__4;
static lean_once_cell_t lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_instReprExprSort_repr___closed__5_once = LEAN_ONCE_CELL_INITIALIZER;
static lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_instReprExprSort_repr___closed__5;
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_instReprExprSort_repr(uint8_t, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_instReprExprSort_repr___boxed(lean_object*, lean_object*);
static const lean_closure_object lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_instReprExprSort___closed__0_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_closure_object) + sizeof(void*)*0, .m_other = 0, .m_tag = 245}, .m_fun = (void*)lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_instReprExprSort_repr___boxed, .m_arity = 2, .m_num_fixed = 0, .m_objs = {} };
static const lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_instReprExprSort___closed__0 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_instReprExprSort___closed__0_value;
LEAN_EXPORT const lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_instReprExprSort = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_instReprExprSort___closed__0_value;
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Value_ctorIdx___impl___redArg(lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Value_ctorIdx___impl___redArg___boxed(lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Value_ctorIdx___impl(uint8_t, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Value_ctorIdx___impl___boxed(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Value_ctorElim___redArg(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Value_ctorElim(lean_object*, lean_object*, uint8_t, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Value_ctorElim___boxed(lean_object*, lean_object*, lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Value_intValue_elim___redArg(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Value_intValue_elim(lean_object*, uint8_t, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Value_intValue_elim___boxed(lean_object*, lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Value_boolValue_elim___redArg(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Value_boolValue_elim(lean_object*, uint8_t, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Value_boolValue_elim___boxed(lean_object*, lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_asInt(lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_asInt___boxed(lean_object*);
LEAN_EXPORT uint8_t lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_asBool(lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_asBool___boxed(lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_ctorIdx___impl___redArg(lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_ctorIdx___impl___redArg___boxed(lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_ctorIdx___impl(uint8_t, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_ctorIdx___impl___boxed(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_ctorElim___redArg(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_ctorElim(lean_object*, lean_object*, uint8_t, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_ctorElim___boxed(lean_object*, lean_object*, lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_intLit_elim___redArg(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_intLit_elim(lean_object*, uint8_t, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_intLit_elim___boxed(lean_object*, lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_boolLit_elim___redArg(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_boolLit_elim(lean_object*, uint8_t, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_boolLit_elim___boxed(lean_object*, lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_intVar_elim___redArg(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_intVar_elim(lean_object*, uint8_t, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_intVar_elim___boxed(lean_object*, lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_boolVar_elim___redArg(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_boolVar_elim(lean_object*, uint8_t, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_boolVar_elim___boxed(lean_object*, lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_neg_elim___redArg(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_neg_elim(lean_object*, uint8_t, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_neg_elim___boxed(lean_object*, lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_add_elim___redArg(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_add_elim(lean_object*, uint8_t, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_add_elim___boxed(lean_object*, lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_sub_elim___redArg(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_sub_elim(lean_object*, uint8_t, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_sub_elim___boxed(lean_object*, lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_mulConst_elim___redArg(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_mulConst_elim(lean_object*, uint8_t, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_mulConst_elim___boxed(lean_object*, lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_not_elim___redArg(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_not_elim(lean_object*, uint8_t, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_not_elim___boxed(lean_object*, lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_eqInt_elim___redArg(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_eqInt_elim(lean_object*, uint8_t, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_eqInt_elim___boxed(lean_object*, lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_eqBool_elim___redArg(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_eqBool_elim(lean_object*, uint8_t, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_eqBool_elim___boxed(lean_object*, lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_lt_elim___redArg(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_lt_elim(lean_object*, uint8_t, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_lt_elim___boxed(lean_object*, lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_le_elim___redArg(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_le_elim(lean_object*, uint8_t, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_le_elim___boxed(lean_object*, lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_and_elim___redArg(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_and_elim(lean_object*, uint8_t, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_and_elim___boxed(lean_object*, lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_or_elim___redArg(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_or_elim(lean_object*, uint8_t, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_or_elim___boxed(lean_object*, lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_iteInt_elim___redArg(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_iteInt_elim(lean_object*, uint8_t, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_iteInt_elim___boxed(lean_object*, lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_iteBool_elim___redArg(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_iteBool_elim(lean_object*, uint8_t, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_iteBool_elim___boxed(lean_object*, lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_ctorIdx___impl___redArg(lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_ctorIdx___impl___redArg___boxed(lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_ctorIdx___impl(uint8_t, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_ctorIdx___impl___boxed(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_ctorElim___redArg(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_ctorElim(lean_object*, lean_object*, uint8_t, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_ctorElim___boxed(lean_object*, lean_object*, lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_intLit_elim___redArg(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_intLit_elim(lean_object*, uint8_t, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_intLit_elim___boxed(lean_object*, lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_boolLit_elim___redArg(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_boolLit_elim(lean_object*, uint8_t, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_boolLit_elim___boxed(lean_object*, lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_symbolInt_elim___redArg(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_symbolInt_elim(lean_object*, uint8_t, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_symbolInt_elim___boxed(lean_object*, lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_symbolBool_elim___redArg(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_symbolBool_elim(lean_object*, uint8_t, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_symbolBool_elim___boxed(lean_object*, lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_neg_elim___redArg(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_neg_elim(lean_object*, uint8_t, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_neg_elim___boxed(lean_object*, lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_add_elim___redArg(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_add_elim(lean_object*, uint8_t, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_add_elim___boxed(lean_object*, lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_sub_elim___redArg(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_sub_elim(lean_object*, uint8_t, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_sub_elim___boxed(lean_object*, lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_mulConst_elim___redArg(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_mulConst_elim(lean_object*, uint8_t, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_mulConst_elim___boxed(lean_object*, lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_not_elim___redArg(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_not_elim(lean_object*, uint8_t, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_not_elim___boxed(lean_object*, lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_eqInt_elim___redArg(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_eqInt_elim(lean_object*, uint8_t, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_eqInt_elim___boxed(lean_object*, lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_eqBool_elim___redArg(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_eqBool_elim(lean_object*, uint8_t, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_eqBool_elim___boxed(lean_object*, lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_lt_elim___redArg(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_lt_elim(lean_object*, uint8_t, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_lt_elim___boxed(lean_object*, lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_le_elim___redArg(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_le_elim(lean_object*, uint8_t, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_le_elim___boxed(lean_object*, lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_and_elim___redArg(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_and_elim(lean_object*, uint8_t, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_and_elim___boxed(lean_object*, lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_or_elim___redArg(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_or_elim(lean_object*, uint8_t, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_or_elim___boxed(lean_object*, lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_iteInt_elim___redArg(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_iteInt_elim(lean_object*, uint8_t, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_iteInt_elim___boxed(lean_object*, lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_iteBool_elim___redArg(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_iteBool_elim(lean_object*, uint8_t, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_iteBool_elim___boxed(lean_object*, lean_object*, lean_object*, lean_object*, lean_object*);
static const lean_ctor_object lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_evalExpr___closed__0_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*0 + 8, .m_other = 0, .m_tag = 1}, .m_objs = {LEAN_SCALAR_PTR_LITERAL(1, 0, 0, 0, 0, 0, 0, 0)}};
static const lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_evalExpr___closed__0 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_evalExpr___closed__0_value;
static const lean_ctor_object lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_evalExpr___closed__1_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*0 + 8, .m_other = 0, .m_tag = 1}, .m_objs = {LEAN_SCALAR_PTR_LITERAL(0, 0, 0, 0, 0, 0, 0, 0)}};
static const lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_evalExpr___closed__1 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_evalExpr___closed__1_value;
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_evalExpr(uint8_t, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_evalExpr___boxed(lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_translateExpr(uint8_t, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_translateExpr___boxed(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_evalQuery(uint8_t, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_evalQuery___boxed(lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SourceQuerySemantics_0__LLMLang_SourceQuerySemantics_asInt_match__1_splitter___redArg(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SourceQuerySemantics_0__LLMLang_SourceQuerySemantics_asInt_match__1_splitter(lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SourceQuerySemantics_0__LLMLang_SourceQuerySemantics_asBool_match__1_splitter___redArg(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SourceQuerySemantics_0__LLMLang_SourceQuerySemantics_asBool_match__1_splitter___redArg___boxed(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SourceQuerySemantics_0__LLMLang_SourceQuerySemantics_asBool_match__1_splitter(lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SourceQuerySemantics_0__LLMLang_SourceQuerySemantics_asBool_match__1_splitter___boxed(lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_ExprSort_ctorIdx___impl(uint8_t v_x_1_){
_start:
{
lean_object* v___x_2_; lean_object* v___x_3_; 
v___x_2_ = lean_box(v_x_1_);
v___x_3_ = lean_obj_tag_nat(v___x_2_);
lean_dec(v___x_2_);
return v___x_3_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_ExprSort_ctorIdx___impl___boxed(lean_object* v_x_4_){
_start:
{
uint8_t v_x_4__boxed_5_; lean_object* v_res_6_; 
v_x_4__boxed_5_ = lean_unbox(v_x_4_);
v_res_6_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_ExprSort_ctorIdx___impl(v_x_4__boxed_5_);
return v_res_6_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_ExprSort_ctorElim___redArg(lean_object* v_k_7_){
_start:
{
lean_inc(v_k_7_);
return v_k_7_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_ExprSort_ctorElim___redArg___boxed(lean_object* v_k_8_){
_start:
{
lean_object* v_res_9_; 
v_res_9_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_ExprSort_ctorElim___redArg(v_k_8_);
lean_dec(v_k_8_);
return v_res_9_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_ExprSort_ctorElim(lean_object* v_motive_10_, lean_object* v_ctorIdx_11_, uint8_t v_t_12_, lean_object* v_h_13_, lean_object* v_k_14_){
_start:
{
lean_inc(v_k_14_);
return v_k_14_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_ExprSort_ctorElim___boxed(lean_object* v_motive_15_, lean_object* v_ctorIdx_16_, lean_object* v_t_17_, lean_object* v_h_18_, lean_object* v_k_19_){
_start:
{
uint8_t v_t_boxed_20_; lean_object* v_res_21_; 
v_t_boxed_20_ = lean_unbox(v_t_17_);
v_res_21_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_ExprSort_ctorElim(v_motive_15_, v_ctorIdx_16_, v_t_boxed_20_, v_h_18_, v_k_19_);
lean_dec(v_k_19_);
lean_dec(v_ctorIdx_16_);
return v_res_21_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_ExprSort_int_elim___redArg(lean_object* v_int_22_){
_start:
{
lean_inc(v_int_22_);
return v_int_22_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_ExprSort_int_elim___redArg___boxed(lean_object* v_int_23_){
_start:
{
lean_object* v_res_24_; 
v_res_24_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_ExprSort_int_elim___redArg(v_int_23_);
lean_dec(v_int_23_);
return v_res_24_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_ExprSort_int_elim(lean_object* v_motive_25_, uint8_t v_t_26_, lean_object* v_h_27_, lean_object* v_int_28_){
_start:
{
lean_inc(v_int_28_);
return v_int_28_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_ExprSort_int_elim___boxed(lean_object* v_motive_29_, lean_object* v_t_30_, lean_object* v_h_31_, lean_object* v_int_32_){
_start:
{
uint8_t v_t_boxed_33_; lean_object* v_res_34_; 
v_t_boxed_33_ = lean_unbox(v_t_30_);
v_res_34_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_ExprSort_int_elim(v_motive_29_, v_t_boxed_33_, v_h_31_, v_int_32_);
lean_dec(v_int_32_);
return v_res_34_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_ExprSort_bool_elim___redArg(lean_object* v_bool_35_){
_start:
{
lean_inc(v_bool_35_);
return v_bool_35_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_ExprSort_bool_elim___redArg___boxed(lean_object* v_bool_36_){
_start:
{
lean_object* v_res_37_; 
v_res_37_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_ExprSort_bool_elim___redArg(v_bool_36_);
lean_dec(v_bool_36_);
return v_res_37_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_ExprSort_bool_elim(lean_object* v_motive_38_, uint8_t v_t_39_, lean_object* v_h_40_, lean_object* v_bool_41_){
_start:
{
lean_inc(v_bool_41_);
return v_bool_41_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_ExprSort_bool_elim___boxed(lean_object* v_motive_42_, lean_object* v_t_43_, lean_object* v_h_44_, lean_object* v_bool_45_){
_start:
{
uint8_t v_t_boxed_46_; lean_object* v_res_47_; 
v_t_boxed_46_ = lean_unbox(v_t_43_);
v_res_47_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_ExprSort_bool_elim(v_motive_42_, v_t_boxed_46_, v_h_44_, v_bool_45_);
lean_dec(v_bool_45_);
return v_res_47_;
}
}
LEAN_EXPORT uint8_t lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_ExprSort_ofNat(lean_object* v_n_48_){
_start:
{
lean_object* v___x_49_; uint8_t v___x_50_; 
v___x_49_ = lean_unsigned_to_nat(0u);
v___x_50_ = lean_nat_dec_le(v_n_48_, v___x_49_);
if (v___x_50_ == 0)
{
uint8_t v___x_51_; 
v___x_51_ = 1;
return v___x_51_;
}
else
{
uint8_t v___x_52_; 
v___x_52_ = 0;
return v___x_52_;
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_ExprSort_ofNat___boxed(lean_object* v_n_53_){
_start:
{
uint8_t v_res_54_; lean_object* v_r_55_; 
v_res_54_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_ExprSort_ofNat(v_n_53_);
lean_dec(v_n_53_);
v_r_55_ = lean_box(v_res_54_);
return v_r_55_;
}
}
LEAN_EXPORT uint8_t lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_instDecidableEqExprSort(uint8_t v_x_56_, uint8_t v_y_57_){
_start:
{
lean_object* v___x_58_; lean_object* v___x_59_; lean_object* v___x_60_; lean_object* v___x_61_; uint8_t v___x_62_; 
v___x_58_ = lean_box(v_x_56_);
v___x_59_ = lean_obj_tag_nat(v___x_58_);
lean_dec(v___x_58_);
v___x_60_ = lean_box(v_y_57_);
v___x_61_ = lean_obj_tag_nat(v___x_60_);
lean_dec(v___x_60_);
v___x_62_ = lean_nat_dec_eq(v___x_59_, v___x_61_);
return v___x_62_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_instDecidableEqExprSort___boxed(lean_object* v_x_63_, lean_object* v_y_64_){
_start:
{
uint8_t v_x_23__boxed_65_; uint8_t v_y_24__boxed_66_; uint8_t v_res_67_; lean_object* v_r_68_; 
v_x_23__boxed_65_ = lean_unbox(v_x_63_);
v_y_24__boxed_66_ = lean_unbox(v_y_64_);
v_res_67_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_instDecidableEqExprSort(v_x_23__boxed_65_, v_y_24__boxed_66_);
v_r_68_ = lean_box(v_res_67_);
return v_r_68_;
}
}
static lean_object* _init_lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_instReprExprSort_repr___closed__4(void){
_start:
{
lean_object* v___x_75_; lean_object* v___x_76_; 
v___x_75_ = lean_unsigned_to_nat(2u);
v___x_76_ = lean_nat_to_int(v___x_75_);
return v___x_76_;
}
}
static lean_object* _init_lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_instReprExprSort_repr___closed__5(void){
_start:
{
lean_object* v___x_77_; lean_object* v___x_78_; 
v___x_77_ = lean_unsigned_to_nat(1u);
v___x_78_ = lean_nat_to_int(v___x_77_);
return v___x_78_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_instReprExprSort_repr(uint8_t v_x_79_, lean_object* v_prec_80_){
_start:
{
lean_object* v___y_82_; lean_object* v___y_89_; 
if (v_x_79_ == 0)
{
lean_object* v___x_95_; uint8_t v___x_96_; 
v___x_95_ = lean_unsigned_to_nat(1024u);
v___x_96_ = lean_nat_dec_le(v___x_95_, v_prec_80_);
if (v___x_96_ == 0)
{
lean_object* v___x_97_; 
v___x_97_ = lean_obj_once(&lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_instReprExprSort_repr___closed__4, &lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_instReprExprSort_repr___closed__4_once, _init_lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_instReprExprSort_repr___closed__4);
v___y_82_ = v___x_97_;
goto v___jp_81_;
}
else
{
lean_object* v___x_98_; 
v___x_98_ = lean_obj_once(&lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_instReprExprSort_repr___closed__5, &lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_instReprExprSort_repr___closed__5_once, _init_lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_instReprExprSort_repr___closed__5);
v___y_82_ = v___x_98_;
goto v___jp_81_;
}
}
else
{
lean_object* v___x_99_; uint8_t v___x_100_; 
v___x_99_ = lean_unsigned_to_nat(1024u);
v___x_100_ = lean_nat_dec_le(v___x_99_, v_prec_80_);
if (v___x_100_ == 0)
{
lean_object* v___x_101_; 
v___x_101_ = lean_obj_once(&lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_instReprExprSort_repr___closed__4, &lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_instReprExprSort_repr___closed__4_once, _init_lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_instReprExprSort_repr___closed__4);
v___y_89_ = v___x_101_;
goto v___jp_88_;
}
else
{
lean_object* v___x_102_; 
v___x_102_ = lean_obj_once(&lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_instReprExprSort_repr___closed__5, &lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_instReprExprSort_repr___closed__5_once, _init_lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_instReprExprSort_repr___closed__5);
v___y_89_ = v___x_102_;
goto v___jp_88_;
}
}
v___jp_81_:
{
lean_object* v___x_83_; lean_object* v___x_84_; uint8_t v___x_85_; lean_object* v___x_86_; lean_object* v___x_87_; 
v___x_83_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_instReprExprSort_repr___closed__1));
lean_inc(v___y_82_);
v___x_84_ = lean_alloc_ctor(4, 2, 0);
lean_ctor_set(v___x_84_, 0, v___y_82_);
lean_ctor_set(v___x_84_, 1, v___x_83_);
v___x_85_ = 0;
v___x_86_ = lean_alloc_ctor(6, 1, 1);
lean_ctor_set(v___x_86_, 0, v___x_84_);
lean_ctor_set_uint8(v___x_86_, sizeof(void*)*1, v___x_85_);
v___x_87_ = l_Repr_addAppParen(v___x_86_, v_prec_80_);
return v___x_87_;
}
v___jp_88_:
{
lean_object* v___x_90_; lean_object* v___x_91_; uint8_t v___x_92_; lean_object* v___x_93_; lean_object* v___x_94_; 
v___x_90_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_instReprExprSort_repr___closed__3));
lean_inc(v___y_89_);
v___x_91_ = lean_alloc_ctor(4, 2, 0);
lean_ctor_set(v___x_91_, 0, v___y_89_);
lean_ctor_set(v___x_91_, 1, v___x_90_);
v___x_92_ = 0;
v___x_93_ = lean_alloc_ctor(6, 1, 1);
lean_ctor_set(v___x_93_, 0, v___x_91_);
lean_ctor_set_uint8(v___x_93_, sizeof(void*)*1, v___x_92_);
v___x_94_ = l_Repr_addAppParen(v___x_93_, v_prec_80_);
return v___x_94_;
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_instReprExprSort_repr___boxed(lean_object* v_x_103_, lean_object* v_prec_104_){
_start:
{
uint8_t v_x_117__boxed_105_; lean_object* v_res_106_; 
v_x_117__boxed_105_ = lean_unbox(v_x_103_);
v_res_106_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_instReprExprSort_repr(v_x_117__boxed_105_, v_prec_104_);
lean_dec(v_prec_104_);
return v_res_106_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Value_ctorIdx___impl___redArg(lean_object* v_x_109_){
_start:
{
lean_object* v___x_110_; 
v___x_110_ = lean_obj_tag_nat(v_x_109_);
return v___x_110_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Value_ctorIdx___impl___redArg___boxed(lean_object* v_x_111_){
_start:
{
lean_object* v_res_112_; 
v_res_112_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Value_ctorIdx___impl___redArg(v_x_111_);
lean_dec_ref(v_x_111_);
return v_res_112_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Value_ctorIdx___impl(uint8_t v_a_113_, lean_object* v_x_114_){
_start:
{
lean_object* v___x_115_; 
v___x_115_ = lean_obj_tag_nat(v_x_114_);
return v___x_115_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Value_ctorIdx___impl___boxed(lean_object* v_a_116_, lean_object* v_x_117_){
_start:
{
uint8_t v_a_14__boxed_118_; lean_object* v_res_119_; 
v_a_14__boxed_118_ = lean_unbox(v_a_116_);
v_res_119_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Value_ctorIdx___impl(v_a_14__boxed_118_, v_x_117_);
lean_dec_ref(v_x_117_);
return v_res_119_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Value_ctorElim___redArg(lean_object* v_t_120_, lean_object* v_k_121_){
_start:
{
if (lean_obj_tag(v_t_120_) == 0)
{
lean_object* v_a_122_; lean_object* v___x_123_; 
v_a_122_ = lean_ctor_get(v_t_120_, 0);
lean_inc(v_a_122_);
lean_dec_ref_known(v_t_120_, 1);
v___x_123_ = lean_apply_1(v_k_121_, v_a_122_);
return v___x_123_;
}
else
{
uint8_t v_a_124_; lean_object* v___x_125_; lean_object* v___x_126_; 
v_a_124_ = lean_ctor_get_uint8(v_t_120_, 0);
lean_dec_ref_known(v_t_120_, 0);
v___x_125_ = lean_box(v_a_124_);
v___x_126_ = lean_apply_1(v_k_121_, v___x_125_);
return v___x_126_;
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Value_ctorElim(lean_object* v_motive_127_, lean_object* v_ctorIdx_128_, uint8_t v_a_129_, lean_object* v_t_130_, lean_object* v_h_131_, lean_object* v_k_132_){
_start:
{
lean_object* v___x_133_; 
v___x_133_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Value_ctorElim___redArg(v_t_130_, v_k_132_);
return v___x_133_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Value_ctorElim___boxed(lean_object* v_motive_134_, lean_object* v_ctorIdx_135_, lean_object* v_a_136_, lean_object* v_t_137_, lean_object* v_h_138_, lean_object* v_k_139_){
_start:
{
uint8_t v_a_22__boxed_140_; lean_object* v_res_141_; 
v_a_22__boxed_140_ = lean_unbox(v_a_136_);
v_res_141_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Value_ctorElim(v_motive_134_, v_ctorIdx_135_, v_a_22__boxed_140_, v_t_137_, v_h_138_, v_k_139_);
lean_dec(v_ctorIdx_135_);
return v_res_141_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Value_intValue_elim___redArg(lean_object* v_t_142_, lean_object* v_intValue_143_){
_start:
{
lean_object* v___x_144_; 
v___x_144_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Value_ctorElim___redArg(v_t_142_, v_intValue_143_);
return v___x_144_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Value_intValue_elim(lean_object* v_motive_145_, uint8_t v_a_146_, lean_object* v_t_147_, lean_object* v_h_148_, lean_object* v_intValue_149_){
_start:
{
lean_object* v___x_150_; 
v___x_150_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Value_ctorElim___redArg(v_t_147_, v_intValue_149_);
return v___x_150_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Value_intValue_elim___boxed(lean_object* v_motive_151_, lean_object* v_a_152_, lean_object* v_t_153_, lean_object* v_h_154_, lean_object* v_intValue_155_){
_start:
{
uint8_t v_a_12__boxed_156_; lean_object* v_res_157_; 
v_a_12__boxed_156_ = lean_unbox(v_a_152_);
v_res_157_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Value_intValue_elim(v_motive_151_, v_a_12__boxed_156_, v_t_153_, v_h_154_, v_intValue_155_);
return v_res_157_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Value_boolValue_elim___redArg(lean_object* v_t_158_, lean_object* v_boolValue_159_){
_start:
{
lean_object* v___x_160_; 
v___x_160_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Value_ctorElim___redArg(v_t_158_, v_boolValue_159_);
return v___x_160_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Value_boolValue_elim(lean_object* v_motive_161_, uint8_t v_a_162_, lean_object* v_t_163_, lean_object* v_h_164_, lean_object* v_boolValue_165_){
_start:
{
lean_object* v___x_166_; 
v___x_166_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Value_ctorElim___redArg(v_t_163_, v_boolValue_165_);
return v___x_166_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Value_boolValue_elim___boxed(lean_object* v_motive_167_, lean_object* v_a_168_, lean_object* v_t_169_, lean_object* v_h_170_, lean_object* v_boolValue_171_){
_start:
{
uint8_t v_a_12__boxed_172_; lean_object* v_res_173_; 
v_a_12__boxed_172_ = lean_unbox(v_a_168_);
v_res_173_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Value_boolValue_elim(v_motive_167_, v_a_12__boxed_172_, v_t_169_, v_h_170_, v_boolValue_171_);
return v_res_173_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_asInt(lean_object* v_x_174_){
_start:
{
lean_object* v_a_175_; 
v_a_175_ = lean_ctor_get(v_x_174_, 0);
lean_inc(v_a_175_);
return v_a_175_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_asInt___boxed(lean_object* v_x_176_){
_start:
{
lean_object* v_res_177_; 
v_res_177_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_asInt(v_x_176_);
lean_dec_ref(v_x_176_);
return v_res_177_;
}
}
LEAN_EXPORT uint8_t lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_asBool(lean_object* v_x_178_){
_start:
{
uint8_t v_a_179_; 
v_a_179_ = lean_ctor_get_uint8(v_x_178_, 0);
return v_a_179_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_asBool___boxed(lean_object* v_x_180_){
_start:
{
uint8_t v_res_181_; lean_object* v_r_182_; 
v_res_181_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_asBool(v_x_180_);
lean_dec_ref(v_x_180_);
v_r_182_ = lean_box(v_res_181_);
return v_r_182_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_ctorIdx___impl___redArg(lean_object* v_x_183_){
_start:
{
lean_object* v___x_184_; 
v___x_184_ = lean_obj_tag_nat(v_x_183_);
return v___x_184_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_ctorIdx___impl___redArg___boxed(lean_object* v_x_185_){
_start:
{
lean_object* v_res_186_; 
v_res_186_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_ctorIdx___impl___redArg(v_x_185_);
lean_dec_ref(v_x_185_);
return v_res_186_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_ctorIdx___impl(uint8_t v_a_187_, lean_object* v_x_188_){
_start:
{
lean_object* v___x_189_; 
v___x_189_ = lean_obj_tag_nat(v_x_188_);
return v___x_189_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_ctorIdx___impl___boxed(lean_object* v_a_190_, lean_object* v_x_191_){
_start:
{
uint8_t v_a_14__boxed_192_; lean_object* v_res_193_; 
v_a_14__boxed_192_ = lean_unbox(v_a_190_);
v_res_193_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_ctorIdx___impl(v_a_14__boxed_192_, v_x_191_);
lean_dec_ref(v_x_191_);
return v_res_193_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_ctorElim___redArg(lean_object* v_t_194_, lean_object* v_k_195_){
_start:
{
switch(lean_obj_tag(v_t_194_))
{
case 0:
{
lean_object* v_a_196_; lean_object* v___x_197_; 
v_a_196_ = lean_ctor_get(v_t_194_, 0);
lean_inc(v_a_196_);
lean_dec_ref_known(v_t_194_, 1);
v___x_197_ = lean_apply_1(v_k_195_, v_a_196_);
return v___x_197_;
}
case 1:
{
uint8_t v_a_198_; lean_object* v___x_199_; lean_object* v___x_200_; 
v_a_198_ = lean_ctor_get_uint8(v_t_194_, 0);
lean_dec_ref_known(v_t_194_, 0);
v___x_199_ = lean_box(v_a_198_);
v___x_200_ = lean_apply_1(v_k_195_, v___x_199_);
return v___x_200_;
}
case 2:
{
lean_object* v_a_201_; lean_object* v___x_202_; 
v_a_201_ = lean_ctor_get(v_t_194_, 0);
lean_inc_ref(v_a_201_);
lean_dec_ref_known(v_t_194_, 1);
v___x_202_ = lean_apply_1(v_k_195_, v_a_201_);
return v___x_202_;
}
case 3:
{
lean_object* v_a_203_; lean_object* v___x_204_; 
v_a_203_ = lean_ctor_get(v_t_194_, 0);
lean_inc_ref(v_a_203_);
lean_dec_ref_known(v_t_194_, 1);
v___x_204_ = lean_apply_1(v_k_195_, v_a_203_);
return v___x_204_;
}
case 4:
{
lean_object* v_a_205_; lean_object* v___x_206_; 
v_a_205_ = lean_ctor_get(v_t_194_, 0);
lean_inc_ref(v_a_205_);
lean_dec_ref_known(v_t_194_, 1);
v___x_206_ = lean_apply_1(v_k_195_, v_a_205_);
return v___x_206_;
}
case 7:
{
lean_object* v_a_207_; lean_object* v_a_208_; lean_object* v___x_209_; 
v_a_207_ = lean_ctor_get(v_t_194_, 0);
lean_inc(v_a_207_);
v_a_208_ = lean_ctor_get(v_t_194_, 1);
lean_inc_ref(v_a_208_);
lean_dec_ref_known(v_t_194_, 2);
v___x_209_ = lean_apply_2(v_k_195_, v_a_207_, v_a_208_);
return v___x_209_;
}
case 8:
{
lean_object* v_a_210_; lean_object* v___x_211_; 
v_a_210_ = lean_ctor_get(v_t_194_, 0);
lean_inc_ref(v_a_210_);
lean_dec_ref_known(v_t_194_, 1);
v___x_211_ = lean_apply_1(v_k_195_, v_a_210_);
return v___x_211_;
}
case 15:
{
lean_object* v_a_212_; lean_object* v_a_213_; lean_object* v_a_214_; lean_object* v___x_215_; 
v_a_212_ = lean_ctor_get(v_t_194_, 0);
lean_inc_ref(v_a_212_);
v_a_213_ = lean_ctor_get(v_t_194_, 1);
lean_inc_ref(v_a_213_);
v_a_214_ = lean_ctor_get(v_t_194_, 2);
lean_inc_ref(v_a_214_);
lean_dec_ref_known(v_t_194_, 3);
v___x_215_ = lean_apply_3(v_k_195_, v_a_212_, v_a_213_, v_a_214_);
return v___x_215_;
}
case 16:
{
lean_object* v_a_216_; lean_object* v_a_217_; lean_object* v_a_218_; lean_object* v___x_219_; 
v_a_216_ = lean_ctor_get(v_t_194_, 0);
lean_inc_ref(v_a_216_);
v_a_217_ = lean_ctor_get(v_t_194_, 1);
lean_inc_ref(v_a_217_);
v_a_218_ = lean_ctor_get(v_t_194_, 2);
lean_inc_ref(v_a_218_);
lean_dec_ref_known(v_t_194_, 3);
v___x_219_ = lean_apply_3(v_k_195_, v_a_216_, v_a_217_, v_a_218_);
return v___x_219_;
}
default: 
{
lean_object* v_a_220_; lean_object* v_a_221_; lean_object* v___x_222_; 
v_a_220_ = lean_ctor_get(v_t_194_, 0);
lean_inc_ref(v_a_220_);
v_a_221_ = lean_ctor_get(v_t_194_, 1);
lean_inc_ref(v_a_221_);
lean_dec_ref(v_t_194_);
v___x_222_ = lean_apply_2(v_k_195_, v_a_220_, v_a_221_);
return v___x_222_;
}
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_ctorElim(lean_object* v_motive_223_, lean_object* v_ctorIdx_224_, uint8_t v_a_225_, lean_object* v_t_226_, lean_object* v_h_227_, lean_object* v_k_228_){
_start:
{
lean_object* v___x_229_; 
v___x_229_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_ctorElim___redArg(v_t_226_, v_k_228_);
return v___x_229_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_ctorElim___boxed(lean_object* v_motive_230_, lean_object* v_ctorIdx_231_, lean_object* v_a_232_, lean_object* v_t_233_, lean_object* v_h_234_, lean_object* v_k_235_){
_start:
{
uint8_t v_a_145__boxed_236_; lean_object* v_res_237_; 
v_a_145__boxed_236_ = lean_unbox(v_a_232_);
v_res_237_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_ctorElim(v_motive_230_, v_ctorIdx_231_, v_a_145__boxed_236_, v_t_233_, v_h_234_, v_k_235_);
lean_dec(v_ctorIdx_231_);
return v_res_237_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_intLit_elim___redArg(lean_object* v_t_238_, lean_object* v_intLit_239_){
_start:
{
lean_object* v___x_240_; 
v___x_240_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_ctorElim___redArg(v_t_238_, v_intLit_239_);
return v___x_240_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_intLit_elim(lean_object* v_motive_241_, uint8_t v_a_242_, lean_object* v_t_243_, lean_object* v_h_244_, lean_object* v_intLit_245_){
_start:
{
lean_object* v___x_246_; 
v___x_246_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_ctorElim___redArg(v_t_243_, v_intLit_245_);
return v___x_246_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_intLit_elim___boxed(lean_object* v_motive_247_, lean_object* v_a_248_, lean_object* v_t_249_, lean_object* v_h_250_, lean_object* v_intLit_251_){
_start:
{
uint8_t v_a_12__boxed_252_; lean_object* v_res_253_; 
v_a_12__boxed_252_ = lean_unbox(v_a_248_);
v_res_253_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_intLit_elim(v_motive_247_, v_a_12__boxed_252_, v_t_249_, v_h_250_, v_intLit_251_);
return v_res_253_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_boolLit_elim___redArg(lean_object* v_t_254_, lean_object* v_boolLit_255_){
_start:
{
lean_object* v___x_256_; 
v___x_256_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_ctorElim___redArg(v_t_254_, v_boolLit_255_);
return v___x_256_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_boolLit_elim(lean_object* v_motive_257_, uint8_t v_a_258_, lean_object* v_t_259_, lean_object* v_h_260_, lean_object* v_boolLit_261_){
_start:
{
lean_object* v___x_262_; 
v___x_262_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_ctorElim___redArg(v_t_259_, v_boolLit_261_);
return v___x_262_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_boolLit_elim___boxed(lean_object* v_motive_263_, lean_object* v_a_264_, lean_object* v_t_265_, lean_object* v_h_266_, lean_object* v_boolLit_267_){
_start:
{
uint8_t v_a_12__boxed_268_; lean_object* v_res_269_; 
v_a_12__boxed_268_ = lean_unbox(v_a_264_);
v_res_269_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_boolLit_elim(v_motive_263_, v_a_12__boxed_268_, v_t_265_, v_h_266_, v_boolLit_267_);
return v_res_269_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_intVar_elim___redArg(lean_object* v_t_270_, lean_object* v_intVar_271_){
_start:
{
lean_object* v___x_272_; 
v___x_272_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_ctorElim___redArg(v_t_270_, v_intVar_271_);
return v___x_272_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_intVar_elim(lean_object* v_motive_273_, uint8_t v_a_274_, lean_object* v_t_275_, lean_object* v_h_276_, lean_object* v_intVar_277_){
_start:
{
lean_object* v___x_278_; 
v___x_278_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_ctorElim___redArg(v_t_275_, v_intVar_277_);
return v___x_278_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_intVar_elim___boxed(lean_object* v_motive_279_, lean_object* v_a_280_, lean_object* v_t_281_, lean_object* v_h_282_, lean_object* v_intVar_283_){
_start:
{
uint8_t v_a_12__boxed_284_; lean_object* v_res_285_; 
v_a_12__boxed_284_ = lean_unbox(v_a_280_);
v_res_285_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_intVar_elim(v_motive_279_, v_a_12__boxed_284_, v_t_281_, v_h_282_, v_intVar_283_);
return v_res_285_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_boolVar_elim___redArg(lean_object* v_t_286_, lean_object* v_boolVar_287_){
_start:
{
lean_object* v___x_288_; 
v___x_288_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_ctorElim___redArg(v_t_286_, v_boolVar_287_);
return v___x_288_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_boolVar_elim(lean_object* v_motive_289_, uint8_t v_a_290_, lean_object* v_t_291_, lean_object* v_h_292_, lean_object* v_boolVar_293_){
_start:
{
lean_object* v___x_294_; 
v___x_294_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_ctorElim___redArg(v_t_291_, v_boolVar_293_);
return v___x_294_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_boolVar_elim___boxed(lean_object* v_motive_295_, lean_object* v_a_296_, lean_object* v_t_297_, lean_object* v_h_298_, lean_object* v_boolVar_299_){
_start:
{
uint8_t v_a_12__boxed_300_; lean_object* v_res_301_; 
v_a_12__boxed_300_ = lean_unbox(v_a_296_);
v_res_301_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_boolVar_elim(v_motive_295_, v_a_12__boxed_300_, v_t_297_, v_h_298_, v_boolVar_299_);
return v_res_301_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_neg_elim___redArg(lean_object* v_t_302_, lean_object* v_neg_303_){
_start:
{
lean_object* v___x_304_; 
v___x_304_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_ctorElim___redArg(v_t_302_, v_neg_303_);
return v___x_304_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_neg_elim(lean_object* v_motive_305_, uint8_t v_a_306_, lean_object* v_t_307_, lean_object* v_h_308_, lean_object* v_neg_309_){
_start:
{
lean_object* v___x_310_; 
v___x_310_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_ctorElim___redArg(v_t_307_, v_neg_309_);
return v___x_310_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_neg_elim___boxed(lean_object* v_motive_311_, lean_object* v_a_312_, lean_object* v_t_313_, lean_object* v_h_314_, lean_object* v_neg_315_){
_start:
{
uint8_t v_a_12__boxed_316_; lean_object* v_res_317_; 
v_a_12__boxed_316_ = lean_unbox(v_a_312_);
v_res_317_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_neg_elim(v_motive_311_, v_a_12__boxed_316_, v_t_313_, v_h_314_, v_neg_315_);
return v_res_317_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_add_elim___redArg(lean_object* v_t_318_, lean_object* v_add_319_){
_start:
{
lean_object* v___x_320_; 
v___x_320_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_ctorElim___redArg(v_t_318_, v_add_319_);
return v___x_320_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_add_elim(lean_object* v_motive_321_, uint8_t v_a_322_, lean_object* v_t_323_, lean_object* v_h_324_, lean_object* v_add_325_){
_start:
{
lean_object* v___x_326_; 
v___x_326_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_ctorElim___redArg(v_t_323_, v_add_325_);
return v___x_326_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_add_elim___boxed(lean_object* v_motive_327_, lean_object* v_a_328_, lean_object* v_t_329_, lean_object* v_h_330_, lean_object* v_add_331_){
_start:
{
uint8_t v_a_12__boxed_332_; lean_object* v_res_333_; 
v_a_12__boxed_332_ = lean_unbox(v_a_328_);
v_res_333_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_add_elim(v_motive_327_, v_a_12__boxed_332_, v_t_329_, v_h_330_, v_add_331_);
return v_res_333_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_sub_elim___redArg(lean_object* v_t_334_, lean_object* v_sub_335_){
_start:
{
lean_object* v___x_336_; 
v___x_336_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_ctorElim___redArg(v_t_334_, v_sub_335_);
return v___x_336_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_sub_elim(lean_object* v_motive_337_, uint8_t v_a_338_, lean_object* v_t_339_, lean_object* v_h_340_, lean_object* v_sub_341_){
_start:
{
lean_object* v___x_342_; 
v___x_342_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_ctorElim___redArg(v_t_339_, v_sub_341_);
return v___x_342_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_sub_elim___boxed(lean_object* v_motive_343_, lean_object* v_a_344_, lean_object* v_t_345_, lean_object* v_h_346_, lean_object* v_sub_347_){
_start:
{
uint8_t v_a_12__boxed_348_; lean_object* v_res_349_; 
v_a_12__boxed_348_ = lean_unbox(v_a_344_);
v_res_349_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_sub_elim(v_motive_343_, v_a_12__boxed_348_, v_t_345_, v_h_346_, v_sub_347_);
return v_res_349_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_mulConst_elim___redArg(lean_object* v_t_350_, lean_object* v_mulConst_351_){
_start:
{
lean_object* v___x_352_; 
v___x_352_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_ctorElim___redArg(v_t_350_, v_mulConst_351_);
return v___x_352_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_mulConst_elim(lean_object* v_motive_353_, uint8_t v_a_354_, lean_object* v_t_355_, lean_object* v_h_356_, lean_object* v_mulConst_357_){
_start:
{
lean_object* v___x_358_; 
v___x_358_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_ctorElim___redArg(v_t_355_, v_mulConst_357_);
return v___x_358_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_mulConst_elim___boxed(lean_object* v_motive_359_, lean_object* v_a_360_, lean_object* v_t_361_, lean_object* v_h_362_, lean_object* v_mulConst_363_){
_start:
{
uint8_t v_a_12__boxed_364_; lean_object* v_res_365_; 
v_a_12__boxed_364_ = lean_unbox(v_a_360_);
v_res_365_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_mulConst_elim(v_motive_359_, v_a_12__boxed_364_, v_t_361_, v_h_362_, v_mulConst_363_);
return v_res_365_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_not_elim___redArg(lean_object* v_t_366_, lean_object* v_not_367_){
_start:
{
lean_object* v___x_368_; 
v___x_368_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_ctorElim___redArg(v_t_366_, v_not_367_);
return v___x_368_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_not_elim(lean_object* v_motive_369_, uint8_t v_a_370_, lean_object* v_t_371_, lean_object* v_h_372_, lean_object* v_not_373_){
_start:
{
lean_object* v___x_374_; 
v___x_374_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_ctorElim___redArg(v_t_371_, v_not_373_);
return v___x_374_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_not_elim___boxed(lean_object* v_motive_375_, lean_object* v_a_376_, lean_object* v_t_377_, lean_object* v_h_378_, lean_object* v_not_379_){
_start:
{
uint8_t v_a_12__boxed_380_; lean_object* v_res_381_; 
v_a_12__boxed_380_ = lean_unbox(v_a_376_);
v_res_381_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_not_elim(v_motive_375_, v_a_12__boxed_380_, v_t_377_, v_h_378_, v_not_379_);
return v_res_381_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_eqInt_elim___redArg(lean_object* v_t_382_, lean_object* v_eqInt_383_){
_start:
{
lean_object* v___x_384_; 
v___x_384_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_ctorElim___redArg(v_t_382_, v_eqInt_383_);
return v___x_384_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_eqInt_elim(lean_object* v_motive_385_, uint8_t v_a_386_, lean_object* v_t_387_, lean_object* v_h_388_, lean_object* v_eqInt_389_){
_start:
{
lean_object* v___x_390_; 
v___x_390_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_ctorElim___redArg(v_t_387_, v_eqInt_389_);
return v___x_390_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_eqInt_elim___boxed(lean_object* v_motive_391_, lean_object* v_a_392_, lean_object* v_t_393_, lean_object* v_h_394_, lean_object* v_eqInt_395_){
_start:
{
uint8_t v_a_12__boxed_396_; lean_object* v_res_397_; 
v_a_12__boxed_396_ = lean_unbox(v_a_392_);
v_res_397_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_eqInt_elim(v_motive_391_, v_a_12__boxed_396_, v_t_393_, v_h_394_, v_eqInt_395_);
return v_res_397_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_eqBool_elim___redArg(lean_object* v_t_398_, lean_object* v_eqBool_399_){
_start:
{
lean_object* v___x_400_; 
v___x_400_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_ctorElim___redArg(v_t_398_, v_eqBool_399_);
return v___x_400_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_eqBool_elim(lean_object* v_motive_401_, uint8_t v_a_402_, lean_object* v_t_403_, lean_object* v_h_404_, lean_object* v_eqBool_405_){
_start:
{
lean_object* v___x_406_; 
v___x_406_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_ctorElim___redArg(v_t_403_, v_eqBool_405_);
return v___x_406_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_eqBool_elim___boxed(lean_object* v_motive_407_, lean_object* v_a_408_, lean_object* v_t_409_, lean_object* v_h_410_, lean_object* v_eqBool_411_){
_start:
{
uint8_t v_a_12__boxed_412_; lean_object* v_res_413_; 
v_a_12__boxed_412_ = lean_unbox(v_a_408_);
v_res_413_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_eqBool_elim(v_motive_407_, v_a_12__boxed_412_, v_t_409_, v_h_410_, v_eqBool_411_);
return v_res_413_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_lt_elim___redArg(lean_object* v_t_414_, lean_object* v_lt_415_){
_start:
{
lean_object* v___x_416_; 
v___x_416_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_ctorElim___redArg(v_t_414_, v_lt_415_);
return v___x_416_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_lt_elim(lean_object* v_motive_417_, uint8_t v_a_418_, lean_object* v_t_419_, lean_object* v_h_420_, lean_object* v_lt_421_){
_start:
{
lean_object* v___x_422_; 
v___x_422_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_ctorElim___redArg(v_t_419_, v_lt_421_);
return v___x_422_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_lt_elim___boxed(lean_object* v_motive_423_, lean_object* v_a_424_, lean_object* v_t_425_, lean_object* v_h_426_, lean_object* v_lt_427_){
_start:
{
uint8_t v_a_12__boxed_428_; lean_object* v_res_429_; 
v_a_12__boxed_428_ = lean_unbox(v_a_424_);
v_res_429_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_lt_elim(v_motive_423_, v_a_12__boxed_428_, v_t_425_, v_h_426_, v_lt_427_);
return v_res_429_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_le_elim___redArg(lean_object* v_t_430_, lean_object* v_le_431_){
_start:
{
lean_object* v___x_432_; 
v___x_432_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_ctorElim___redArg(v_t_430_, v_le_431_);
return v___x_432_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_le_elim(lean_object* v_motive_433_, uint8_t v_a_434_, lean_object* v_t_435_, lean_object* v_h_436_, lean_object* v_le_437_){
_start:
{
lean_object* v___x_438_; 
v___x_438_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_ctorElim___redArg(v_t_435_, v_le_437_);
return v___x_438_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_le_elim___boxed(lean_object* v_motive_439_, lean_object* v_a_440_, lean_object* v_t_441_, lean_object* v_h_442_, lean_object* v_le_443_){
_start:
{
uint8_t v_a_12__boxed_444_; lean_object* v_res_445_; 
v_a_12__boxed_444_ = lean_unbox(v_a_440_);
v_res_445_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_le_elim(v_motive_439_, v_a_12__boxed_444_, v_t_441_, v_h_442_, v_le_443_);
return v_res_445_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_and_elim___redArg(lean_object* v_t_446_, lean_object* v_and_447_){
_start:
{
lean_object* v___x_448_; 
v___x_448_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_ctorElim___redArg(v_t_446_, v_and_447_);
return v___x_448_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_and_elim(lean_object* v_motive_449_, uint8_t v_a_450_, lean_object* v_t_451_, lean_object* v_h_452_, lean_object* v_and_453_){
_start:
{
lean_object* v___x_454_; 
v___x_454_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_ctorElim___redArg(v_t_451_, v_and_453_);
return v___x_454_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_and_elim___boxed(lean_object* v_motive_455_, lean_object* v_a_456_, lean_object* v_t_457_, lean_object* v_h_458_, lean_object* v_and_459_){
_start:
{
uint8_t v_a_12__boxed_460_; lean_object* v_res_461_; 
v_a_12__boxed_460_ = lean_unbox(v_a_456_);
v_res_461_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_and_elim(v_motive_455_, v_a_12__boxed_460_, v_t_457_, v_h_458_, v_and_459_);
return v_res_461_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_or_elim___redArg(lean_object* v_t_462_, lean_object* v_or_463_){
_start:
{
lean_object* v___x_464_; 
v___x_464_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_ctorElim___redArg(v_t_462_, v_or_463_);
return v___x_464_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_or_elim(lean_object* v_motive_465_, uint8_t v_a_466_, lean_object* v_t_467_, lean_object* v_h_468_, lean_object* v_or_469_){
_start:
{
lean_object* v___x_470_; 
v___x_470_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_ctorElim___redArg(v_t_467_, v_or_469_);
return v___x_470_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_or_elim___boxed(lean_object* v_motive_471_, lean_object* v_a_472_, lean_object* v_t_473_, lean_object* v_h_474_, lean_object* v_or_475_){
_start:
{
uint8_t v_a_12__boxed_476_; lean_object* v_res_477_; 
v_a_12__boxed_476_ = lean_unbox(v_a_472_);
v_res_477_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_or_elim(v_motive_471_, v_a_12__boxed_476_, v_t_473_, v_h_474_, v_or_475_);
return v_res_477_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_iteInt_elim___redArg(lean_object* v_t_478_, lean_object* v_iteInt_479_){
_start:
{
lean_object* v___x_480_; 
v___x_480_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_ctorElim___redArg(v_t_478_, v_iteInt_479_);
return v___x_480_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_iteInt_elim(lean_object* v_motive_481_, uint8_t v_a_482_, lean_object* v_t_483_, lean_object* v_h_484_, lean_object* v_iteInt_485_){
_start:
{
lean_object* v___x_486_; 
v___x_486_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_ctorElim___redArg(v_t_483_, v_iteInt_485_);
return v___x_486_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_iteInt_elim___boxed(lean_object* v_motive_487_, lean_object* v_a_488_, lean_object* v_t_489_, lean_object* v_h_490_, lean_object* v_iteInt_491_){
_start:
{
uint8_t v_a_12__boxed_492_; lean_object* v_res_493_; 
v_a_12__boxed_492_ = lean_unbox(v_a_488_);
v_res_493_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_iteInt_elim(v_motive_487_, v_a_12__boxed_492_, v_t_489_, v_h_490_, v_iteInt_491_);
return v_res_493_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_iteBool_elim___redArg(lean_object* v_t_494_, lean_object* v_iteBool_495_){
_start:
{
lean_object* v___x_496_; 
v___x_496_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_ctorElim___redArg(v_t_494_, v_iteBool_495_);
return v___x_496_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_iteBool_elim(lean_object* v_motive_497_, uint8_t v_a_498_, lean_object* v_t_499_, lean_object* v_h_500_, lean_object* v_iteBool_501_){
_start:
{
lean_object* v___x_502_; 
v___x_502_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_ctorElim___redArg(v_t_499_, v_iteBool_501_);
return v___x_502_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_iteBool_elim___boxed(lean_object* v_motive_503_, lean_object* v_a_504_, lean_object* v_t_505_, lean_object* v_h_506_, lean_object* v_iteBool_507_){
_start:
{
uint8_t v_a_12__boxed_508_; lean_object* v_res_509_; 
v_a_12__boxed_508_ = lean_unbox(v_a_504_);
v_res_509_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_Expr_iteBool_elim(v_motive_503_, v_a_12__boxed_508_, v_t_505_, v_h_506_, v_iteBool_507_);
return v_res_509_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_ctorIdx___impl___redArg(lean_object* v_x_510_){
_start:
{
lean_object* v___x_511_; 
v___x_511_ = lean_obj_tag_nat(v_x_510_);
return v___x_511_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_ctorIdx___impl___redArg___boxed(lean_object* v_x_512_){
_start:
{
lean_object* v_res_513_; 
v_res_513_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_ctorIdx___impl___redArg(v_x_512_);
lean_dec_ref(v_x_512_);
return v_res_513_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_ctorIdx___impl(uint8_t v_a_514_, lean_object* v_x_515_){
_start:
{
lean_object* v___x_516_; 
v___x_516_ = lean_obj_tag_nat(v_x_515_);
return v___x_516_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_ctorIdx___impl___boxed(lean_object* v_a_517_, lean_object* v_x_518_){
_start:
{
uint8_t v_a_14__boxed_519_; lean_object* v_res_520_; 
v_a_14__boxed_519_ = lean_unbox(v_a_517_);
v_res_520_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_ctorIdx___impl(v_a_14__boxed_519_, v_x_518_);
lean_dec_ref(v_x_518_);
return v_res_520_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_ctorElim___redArg(lean_object* v_t_521_, lean_object* v_k_522_){
_start:
{
switch(lean_obj_tag(v_t_521_))
{
case 0:
{
lean_object* v_a_523_; lean_object* v___x_524_; 
v_a_523_ = lean_ctor_get(v_t_521_, 0);
lean_inc(v_a_523_);
lean_dec_ref_known(v_t_521_, 1);
v___x_524_ = lean_apply_1(v_k_522_, v_a_523_);
return v___x_524_;
}
case 1:
{
uint8_t v_a_525_; lean_object* v___x_526_; lean_object* v___x_527_; 
v_a_525_ = lean_ctor_get_uint8(v_t_521_, 0);
lean_dec_ref_known(v_t_521_, 0);
v___x_526_ = lean_box(v_a_525_);
v___x_527_ = lean_apply_1(v_k_522_, v___x_526_);
return v___x_527_;
}
case 2:
{
lean_object* v_a_528_; lean_object* v___x_529_; 
v_a_528_ = lean_ctor_get(v_t_521_, 0);
lean_inc_ref(v_a_528_);
lean_dec_ref_known(v_t_521_, 1);
v___x_529_ = lean_apply_1(v_k_522_, v_a_528_);
return v___x_529_;
}
case 3:
{
lean_object* v_a_530_; lean_object* v___x_531_; 
v_a_530_ = lean_ctor_get(v_t_521_, 0);
lean_inc_ref(v_a_530_);
lean_dec_ref_known(v_t_521_, 1);
v___x_531_ = lean_apply_1(v_k_522_, v_a_530_);
return v___x_531_;
}
case 4:
{
lean_object* v_a_532_; lean_object* v___x_533_; 
v_a_532_ = lean_ctor_get(v_t_521_, 0);
lean_inc_ref(v_a_532_);
lean_dec_ref_known(v_t_521_, 1);
v___x_533_ = lean_apply_1(v_k_522_, v_a_532_);
return v___x_533_;
}
case 7:
{
lean_object* v_a_534_; lean_object* v_a_535_; lean_object* v___x_536_; 
v_a_534_ = lean_ctor_get(v_t_521_, 0);
lean_inc(v_a_534_);
v_a_535_ = lean_ctor_get(v_t_521_, 1);
lean_inc_ref(v_a_535_);
lean_dec_ref_known(v_t_521_, 2);
v___x_536_ = lean_apply_2(v_k_522_, v_a_534_, v_a_535_);
return v___x_536_;
}
case 8:
{
lean_object* v_a_537_; lean_object* v___x_538_; 
v_a_537_ = lean_ctor_get(v_t_521_, 0);
lean_inc_ref(v_a_537_);
lean_dec_ref_known(v_t_521_, 1);
v___x_538_ = lean_apply_1(v_k_522_, v_a_537_);
return v___x_538_;
}
case 15:
{
lean_object* v_a_539_; lean_object* v_a_540_; lean_object* v_a_541_; lean_object* v___x_542_; 
v_a_539_ = lean_ctor_get(v_t_521_, 0);
lean_inc_ref(v_a_539_);
v_a_540_ = lean_ctor_get(v_t_521_, 1);
lean_inc_ref(v_a_540_);
v_a_541_ = lean_ctor_get(v_t_521_, 2);
lean_inc_ref(v_a_541_);
lean_dec_ref_known(v_t_521_, 3);
v___x_542_ = lean_apply_3(v_k_522_, v_a_539_, v_a_540_, v_a_541_);
return v___x_542_;
}
case 16:
{
lean_object* v_a_543_; lean_object* v_a_544_; lean_object* v_a_545_; lean_object* v___x_546_; 
v_a_543_ = lean_ctor_get(v_t_521_, 0);
lean_inc_ref(v_a_543_);
v_a_544_ = lean_ctor_get(v_t_521_, 1);
lean_inc_ref(v_a_544_);
v_a_545_ = lean_ctor_get(v_t_521_, 2);
lean_inc_ref(v_a_545_);
lean_dec_ref_known(v_t_521_, 3);
v___x_546_ = lean_apply_3(v_k_522_, v_a_543_, v_a_544_, v_a_545_);
return v___x_546_;
}
default: 
{
lean_object* v_a_547_; lean_object* v_a_548_; lean_object* v___x_549_; 
v_a_547_ = lean_ctor_get(v_t_521_, 0);
lean_inc_ref(v_a_547_);
v_a_548_ = lean_ctor_get(v_t_521_, 1);
lean_inc_ref(v_a_548_);
lean_dec_ref(v_t_521_);
v___x_549_ = lean_apply_2(v_k_522_, v_a_547_, v_a_548_);
return v___x_549_;
}
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_ctorElim(lean_object* v_motive_550_, lean_object* v_ctorIdx_551_, uint8_t v_a_552_, lean_object* v_t_553_, lean_object* v_h_554_, lean_object* v_k_555_){
_start:
{
lean_object* v___x_556_; 
v___x_556_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_ctorElim___redArg(v_t_553_, v_k_555_);
return v___x_556_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_ctorElim___boxed(lean_object* v_motive_557_, lean_object* v_ctorIdx_558_, lean_object* v_a_559_, lean_object* v_t_560_, lean_object* v_h_561_, lean_object* v_k_562_){
_start:
{
uint8_t v_a_145__boxed_563_; lean_object* v_res_564_; 
v_a_145__boxed_563_ = lean_unbox(v_a_559_);
v_res_564_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_ctorElim(v_motive_557_, v_ctorIdx_558_, v_a_145__boxed_563_, v_t_560_, v_h_561_, v_k_562_);
lean_dec(v_ctorIdx_558_);
return v_res_564_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_intLit_elim___redArg(lean_object* v_t_565_, lean_object* v_intLit_566_){
_start:
{
lean_object* v___x_567_; 
v___x_567_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_ctorElim___redArg(v_t_565_, v_intLit_566_);
return v___x_567_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_intLit_elim(lean_object* v_motive_568_, uint8_t v_a_569_, lean_object* v_t_570_, lean_object* v_h_571_, lean_object* v_intLit_572_){
_start:
{
lean_object* v___x_573_; 
v___x_573_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_ctorElim___redArg(v_t_570_, v_intLit_572_);
return v___x_573_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_intLit_elim___boxed(lean_object* v_motive_574_, lean_object* v_a_575_, lean_object* v_t_576_, lean_object* v_h_577_, lean_object* v_intLit_578_){
_start:
{
uint8_t v_a_12__boxed_579_; lean_object* v_res_580_; 
v_a_12__boxed_579_ = lean_unbox(v_a_575_);
v_res_580_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_intLit_elim(v_motive_574_, v_a_12__boxed_579_, v_t_576_, v_h_577_, v_intLit_578_);
return v_res_580_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_boolLit_elim___redArg(lean_object* v_t_581_, lean_object* v_boolLit_582_){
_start:
{
lean_object* v___x_583_; 
v___x_583_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_ctorElim___redArg(v_t_581_, v_boolLit_582_);
return v___x_583_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_boolLit_elim(lean_object* v_motive_584_, uint8_t v_a_585_, lean_object* v_t_586_, lean_object* v_h_587_, lean_object* v_boolLit_588_){
_start:
{
lean_object* v___x_589_; 
v___x_589_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_ctorElim___redArg(v_t_586_, v_boolLit_588_);
return v___x_589_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_boolLit_elim___boxed(lean_object* v_motive_590_, lean_object* v_a_591_, lean_object* v_t_592_, lean_object* v_h_593_, lean_object* v_boolLit_594_){
_start:
{
uint8_t v_a_12__boxed_595_; lean_object* v_res_596_; 
v_a_12__boxed_595_ = lean_unbox(v_a_591_);
v_res_596_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_boolLit_elim(v_motive_590_, v_a_12__boxed_595_, v_t_592_, v_h_593_, v_boolLit_594_);
return v_res_596_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_symbolInt_elim___redArg(lean_object* v_t_597_, lean_object* v_symbolInt_598_){
_start:
{
lean_object* v___x_599_; 
v___x_599_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_ctorElim___redArg(v_t_597_, v_symbolInt_598_);
return v___x_599_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_symbolInt_elim(lean_object* v_motive_600_, uint8_t v_a_601_, lean_object* v_t_602_, lean_object* v_h_603_, lean_object* v_symbolInt_604_){
_start:
{
lean_object* v___x_605_; 
v___x_605_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_ctorElim___redArg(v_t_602_, v_symbolInt_604_);
return v___x_605_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_symbolInt_elim___boxed(lean_object* v_motive_606_, lean_object* v_a_607_, lean_object* v_t_608_, lean_object* v_h_609_, lean_object* v_symbolInt_610_){
_start:
{
uint8_t v_a_12__boxed_611_; lean_object* v_res_612_; 
v_a_12__boxed_611_ = lean_unbox(v_a_607_);
v_res_612_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_symbolInt_elim(v_motive_606_, v_a_12__boxed_611_, v_t_608_, v_h_609_, v_symbolInt_610_);
return v_res_612_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_symbolBool_elim___redArg(lean_object* v_t_613_, lean_object* v_symbolBool_614_){
_start:
{
lean_object* v___x_615_; 
v___x_615_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_ctorElim___redArg(v_t_613_, v_symbolBool_614_);
return v___x_615_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_symbolBool_elim(lean_object* v_motive_616_, uint8_t v_a_617_, lean_object* v_t_618_, lean_object* v_h_619_, lean_object* v_symbolBool_620_){
_start:
{
lean_object* v___x_621_; 
v___x_621_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_ctorElim___redArg(v_t_618_, v_symbolBool_620_);
return v___x_621_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_symbolBool_elim___boxed(lean_object* v_motive_622_, lean_object* v_a_623_, lean_object* v_t_624_, lean_object* v_h_625_, lean_object* v_symbolBool_626_){
_start:
{
uint8_t v_a_12__boxed_627_; lean_object* v_res_628_; 
v_a_12__boxed_627_ = lean_unbox(v_a_623_);
v_res_628_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_symbolBool_elim(v_motive_622_, v_a_12__boxed_627_, v_t_624_, v_h_625_, v_symbolBool_626_);
return v_res_628_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_neg_elim___redArg(lean_object* v_t_629_, lean_object* v_neg_630_){
_start:
{
lean_object* v___x_631_; 
v___x_631_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_ctorElim___redArg(v_t_629_, v_neg_630_);
return v___x_631_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_neg_elim(lean_object* v_motive_632_, uint8_t v_a_633_, lean_object* v_t_634_, lean_object* v_h_635_, lean_object* v_neg_636_){
_start:
{
lean_object* v___x_637_; 
v___x_637_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_ctorElim___redArg(v_t_634_, v_neg_636_);
return v___x_637_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_neg_elim___boxed(lean_object* v_motive_638_, lean_object* v_a_639_, lean_object* v_t_640_, lean_object* v_h_641_, lean_object* v_neg_642_){
_start:
{
uint8_t v_a_12__boxed_643_; lean_object* v_res_644_; 
v_a_12__boxed_643_ = lean_unbox(v_a_639_);
v_res_644_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_neg_elim(v_motive_638_, v_a_12__boxed_643_, v_t_640_, v_h_641_, v_neg_642_);
return v_res_644_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_add_elim___redArg(lean_object* v_t_645_, lean_object* v_add_646_){
_start:
{
lean_object* v___x_647_; 
v___x_647_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_ctorElim___redArg(v_t_645_, v_add_646_);
return v___x_647_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_add_elim(lean_object* v_motive_648_, uint8_t v_a_649_, lean_object* v_t_650_, lean_object* v_h_651_, lean_object* v_add_652_){
_start:
{
lean_object* v___x_653_; 
v___x_653_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_ctorElim___redArg(v_t_650_, v_add_652_);
return v___x_653_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_add_elim___boxed(lean_object* v_motive_654_, lean_object* v_a_655_, lean_object* v_t_656_, lean_object* v_h_657_, lean_object* v_add_658_){
_start:
{
uint8_t v_a_12__boxed_659_; lean_object* v_res_660_; 
v_a_12__boxed_659_ = lean_unbox(v_a_655_);
v_res_660_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_add_elim(v_motive_654_, v_a_12__boxed_659_, v_t_656_, v_h_657_, v_add_658_);
return v_res_660_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_sub_elim___redArg(lean_object* v_t_661_, lean_object* v_sub_662_){
_start:
{
lean_object* v___x_663_; 
v___x_663_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_ctorElim___redArg(v_t_661_, v_sub_662_);
return v___x_663_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_sub_elim(lean_object* v_motive_664_, uint8_t v_a_665_, lean_object* v_t_666_, lean_object* v_h_667_, lean_object* v_sub_668_){
_start:
{
lean_object* v___x_669_; 
v___x_669_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_ctorElim___redArg(v_t_666_, v_sub_668_);
return v___x_669_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_sub_elim___boxed(lean_object* v_motive_670_, lean_object* v_a_671_, lean_object* v_t_672_, lean_object* v_h_673_, lean_object* v_sub_674_){
_start:
{
uint8_t v_a_12__boxed_675_; lean_object* v_res_676_; 
v_a_12__boxed_675_ = lean_unbox(v_a_671_);
v_res_676_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_sub_elim(v_motive_670_, v_a_12__boxed_675_, v_t_672_, v_h_673_, v_sub_674_);
return v_res_676_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_mulConst_elim___redArg(lean_object* v_t_677_, lean_object* v_mulConst_678_){
_start:
{
lean_object* v___x_679_; 
v___x_679_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_ctorElim___redArg(v_t_677_, v_mulConst_678_);
return v___x_679_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_mulConst_elim(lean_object* v_motive_680_, uint8_t v_a_681_, lean_object* v_t_682_, lean_object* v_h_683_, lean_object* v_mulConst_684_){
_start:
{
lean_object* v___x_685_; 
v___x_685_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_ctorElim___redArg(v_t_682_, v_mulConst_684_);
return v___x_685_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_mulConst_elim___boxed(lean_object* v_motive_686_, lean_object* v_a_687_, lean_object* v_t_688_, lean_object* v_h_689_, lean_object* v_mulConst_690_){
_start:
{
uint8_t v_a_12__boxed_691_; lean_object* v_res_692_; 
v_a_12__boxed_691_ = lean_unbox(v_a_687_);
v_res_692_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_mulConst_elim(v_motive_686_, v_a_12__boxed_691_, v_t_688_, v_h_689_, v_mulConst_690_);
return v_res_692_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_not_elim___redArg(lean_object* v_t_693_, lean_object* v_not_694_){
_start:
{
lean_object* v___x_695_; 
v___x_695_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_ctorElim___redArg(v_t_693_, v_not_694_);
return v___x_695_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_not_elim(lean_object* v_motive_696_, uint8_t v_a_697_, lean_object* v_t_698_, lean_object* v_h_699_, lean_object* v_not_700_){
_start:
{
lean_object* v___x_701_; 
v___x_701_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_ctorElim___redArg(v_t_698_, v_not_700_);
return v___x_701_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_not_elim___boxed(lean_object* v_motive_702_, lean_object* v_a_703_, lean_object* v_t_704_, lean_object* v_h_705_, lean_object* v_not_706_){
_start:
{
uint8_t v_a_12__boxed_707_; lean_object* v_res_708_; 
v_a_12__boxed_707_ = lean_unbox(v_a_703_);
v_res_708_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_not_elim(v_motive_702_, v_a_12__boxed_707_, v_t_704_, v_h_705_, v_not_706_);
return v_res_708_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_eqInt_elim___redArg(lean_object* v_t_709_, lean_object* v_eqInt_710_){
_start:
{
lean_object* v___x_711_; 
v___x_711_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_ctorElim___redArg(v_t_709_, v_eqInt_710_);
return v___x_711_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_eqInt_elim(lean_object* v_motive_712_, uint8_t v_a_713_, lean_object* v_t_714_, lean_object* v_h_715_, lean_object* v_eqInt_716_){
_start:
{
lean_object* v___x_717_; 
v___x_717_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_ctorElim___redArg(v_t_714_, v_eqInt_716_);
return v___x_717_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_eqInt_elim___boxed(lean_object* v_motive_718_, lean_object* v_a_719_, lean_object* v_t_720_, lean_object* v_h_721_, lean_object* v_eqInt_722_){
_start:
{
uint8_t v_a_12__boxed_723_; lean_object* v_res_724_; 
v_a_12__boxed_723_ = lean_unbox(v_a_719_);
v_res_724_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_eqInt_elim(v_motive_718_, v_a_12__boxed_723_, v_t_720_, v_h_721_, v_eqInt_722_);
return v_res_724_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_eqBool_elim___redArg(lean_object* v_t_725_, lean_object* v_eqBool_726_){
_start:
{
lean_object* v___x_727_; 
v___x_727_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_ctorElim___redArg(v_t_725_, v_eqBool_726_);
return v___x_727_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_eqBool_elim(lean_object* v_motive_728_, uint8_t v_a_729_, lean_object* v_t_730_, lean_object* v_h_731_, lean_object* v_eqBool_732_){
_start:
{
lean_object* v___x_733_; 
v___x_733_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_ctorElim___redArg(v_t_730_, v_eqBool_732_);
return v___x_733_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_eqBool_elim___boxed(lean_object* v_motive_734_, lean_object* v_a_735_, lean_object* v_t_736_, lean_object* v_h_737_, lean_object* v_eqBool_738_){
_start:
{
uint8_t v_a_12__boxed_739_; lean_object* v_res_740_; 
v_a_12__boxed_739_ = lean_unbox(v_a_735_);
v_res_740_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_eqBool_elim(v_motive_734_, v_a_12__boxed_739_, v_t_736_, v_h_737_, v_eqBool_738_);
return v_res_740_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_lt_elim___redArg(lean_object* v_t_741_, lean_object* v_lt_742_){
_start:
{
lean_object* v___x_743_; 
v___x_743_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_ctorElim___redArg(v_t_741_, v_lt_742_);
return v___x_743_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_lt_elim(lean_object* v_motive_744_, uint8_t v_a_745_, lean_object* v_t_746_, lean_object* v_h_747_, lean_object* v_lt_748_){
_start:
{
lean_object* v___x_749_; 
v___x_749_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_ctorElim___redArg(v_t_746_, v_lt_748_);
return v___x_749_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_lt_elim___boxed(lean_object* v_motive_750_, lean_object* v_a_751_, lean_object* v_t_752_, lean_object* v_h_753_, lean_object* v_lt_754_){
_start:
{
uint8_t v_a_12__boxed_755_; lean_object* v_res_756_; 
v_a_12__boxed_755_ = lean_unbox(v_a_751_);
v_res_756_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_lt_elim(v_motive_750_, v_a_12__boxed_755_, v_t_752_, v_h_753_, v_lt_754_);
return v_res_756_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_le_elim___redArg(lean_object* v_t_757_, lean_object* v_le_758_){
_start:
{
lean_object* v___x_759_; 
v___x_759_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_ctorElim___redArg(v_t_757_, v_le_758_);
return v___x_759_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_le_elim(lean_object* v_motive_760_, uint8_t v_a_761_, lean_object* v_t_762_, lean_object* v_h_763_, lean_object* v_le_764_){
_start:
{
lean_object* v___x_765_; 
v___x_765_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_ctorElim___redArg(v_t_762_, v_le_764_);
return v___x_765_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_le_elim___boxed(lean_object* v_motive_766_, lean_object* v_a_767_, lean_object* v_t_768_, lean_object* v_h_769_, lean_object* v_le_770_){
_start:
{
uint8_t v_a_12__boxed_771_; lean_object* v_res_772_; 
v_a_12__boxed_771_ = lean_unbox(v_a_767_);
v_res_772_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_le_elim(v_motive_766_, v_a_12__boxed_771_, v_t_768_, v_h_769_, v_le_770_);
return v_res_772_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_and_elim___redArg(lean_object* v_t_773_, lean_object* v_and_774_){
_start:
{
lean_object* v___x_775_; 
v___x_775_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_ctorElim___redArg(v_t_773_, v_and_774_);
return v___x_775_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_and_elim(lean_object* v_motive_776_, uint8_t v_a_777_, lean_object* v_t_778_, lean_object* v_h_779_, lean_object* v_and_780_){
_start:
{
lean_object* v___x_781_; 
v___x_781_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_ctorElim___redArg(v_t_778_, v_and_780_);
return v___x_781_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_and_elim___boxed(lean_object* v_motive_782_, lean_object* v_a_783_, lean_object* v_t_784_, lean_object* v_h_785_, lean_object* v_and_786_){
_start:
{
uint8_t v_a_12__boxed_787_; lean_object* v_res_788_; 
v_a_12__boxed_787_ = lean_unbox(v_a_783_);
v_res_788_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_and_elim(v_motive_782_, v_a_12__boxed_787_, v_t_784_, v_h_785_, v_and_786_);
return v_res_788_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_or_elim___redArg(lean_object* v_t_789_, lean_object* v_or_790_){
_start:
{
lean_object* v___x_791_; 
v___x_791_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_ctorElim___redArg(v_t_789_, v_or_790_);
return v___x_791_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_or_elim(lean_object* v_motive_792_, uint8_t v_a_793_, lean_object* v_t_794_, lean_object* v_h_795_, lean_object* v_or_796_){
_start:
{
lean_object* v___x_797_; 
v___x_797_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_ctorElim___redArg(v_t_794_, v_or_796_);
return v___x_797_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_or_elim___boxed(lean_object* v_motive_798_, lean_object* v_a_799_, lean_object* v_t_800_, lean_object* v_h_801_, lean_object* v_or_802_){
_start:
{
uint8_t v_a_12__boxed_803_; lean_object* v_res_804_; 
v_a_12__boxed_803_ = lean_unbox(v_a_799_);
v_res_804_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_or_elim(v_motive_798_, v_a_12__boxed_803_, v_t_800_, v_h_801_, v_or_802_);
return v_res_804_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_iteInt_elim___redArg(lean_object* v_t_805_, lean_object* v_iteInt_806_){
_start:
{
lean_object* v___x_807_; 
v___x_807_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_ctorElim___redArg(v_t_805_, v_iteInt_806_);
return v___x_807_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_iteInt_elim(lean_object* v_motive_808_, uint8_t v_a_809_, lean_object* v_t_810_, lean_object* v_h_811_, lean_object* v_iteInt_812_){
_start:
{
lean_object* v___x_813_; 
v___x_813_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_ctorElim___redArg(v_t_810_, v_iteInt_812_);
return v___x_813_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_iteInt_elim___boxed(lean_object* v_motive_814_, lean_object* v_a_815_, lean_object* v_t_816_, lean_object* v_h_817_, lean_object* v_iteInt_818_){
_start:
{
uint8_t v_a_12__boxed_819_; lean_object* v_res_820_; 
v_a_12__boxed_819_ = lean_unbox(v_a_815_);
v_res_820_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_iteInt_elim(v_motive_814_, v_a_12__boxed_819_, v_t_816_, v_h_817_, v_iteInt_818_);
return v_res_820_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_iteBool_elim___redArg(lean_object* v_t_821_, lean_object* v_iteBool_822_){
_start:
{
lean_object* v___x_823_; 
v___x_823_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_ctorElim___redArg(v_t_821_, v_iteBool_822_);
return v___x_823_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_iteBool_elim(lean_object* v_motive_824_, uint8_t v_a_825_, lean_object* v_t_826_, lean_object* v_h_827_, lean_object* v_iteBool_828_){
_start:
{
lean_object* v___x_829_; 
v___x_829_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_ctorElim___redArg(v_t_826_, v_iteBool_828_);
return v___x_829_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_iteBool_elim___boxed(lean_object* v_motive_830_, lean_object* v_a_831_, lean_object* v_t_832_, lean_object* v_h_833_, lean_object* v_iteBool_834_){
_start:
{
uint8_t v_a_12__boxed_835_; lean_object* v_res_836_; 
v_a_12__boxed_835_ = lean_unbox(v_a_831_);
v_res_836_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_QueryTerm_iteBool_elim(v_motive_830_, v_a_12__boxed_835_, v_t_832_, v_h_833_, v_iteBool_834_);
return v_res_836_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_evalExpr(uint8_t v_x_841_, lean_object* v_x_842_, lean_object* v_x_843_){
_start:
{
if (v_x_841_ == 0)
{
switch(lean_obj_tag(v_x_842_))
{
case 0:
{
lean_object* v_a_844_; lean_object* v___x_846_; uint8_t v_isShared_847_; uint8_t v_isSharedCheck_851_; 
lean_dec_ref(v_x_843_);
v_a_844_ = lean_ctor_get(v_x_842_, 0);
v_isSharedCheck_851_ = !lean_is_exclusive(v_x_842_);
if (v_isSharedCheck_851_ == 0)
{
v___x_846_ = v_x_842_;
v_isShared_847_ = v_isSharedCheck_851_;
goto v_resetjp_845_;
}
else
{
lean_inc(v_a_844_);
lean_dec(v_x_842_);
v___x_846_ = lean_box(0);
v_isShared_847_ = v_isSharedCheck_851_;
goto v_resetjp_845_;
}
v_resetjp_845_:
{
lean_object* v___x_849_; 
if (v_isShared_847_ == 0)
{
v___x_849_ = v___x_846_;
goto v_reusejp_848_;
}
else
{
lean_object* v_reuseFailAlloc_850_; 
v_reuseFailAlloc_850_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v_reuseFailAlloc_850_, 0, v_a_844_);
v___x_849_ = v_reuseFailAlloc_850_;
goto v_reusejp_848_;
}
v_reusejp_848_:
{
return v___x_849_;
}
}
}
case 2:
{
lean_object* v_a_852_; lean_object* v___x_853_; lean_object* v___x_854_; 
v_a_852_ = lean_ctor_get(v_x_842_, 0);
lean_inc_ref(v_a_852_);
lean_dec_ref_known(v_x_842_, 1);
v___x_853_ = lean_box(v_x_841_);
v___x_854_ = lean_apply_2(v_x_843_, v_a_852_, v___x_853_);
return v___x_854_;
}
case 4:
{
lean_object* v_a_855_; lean_object* v___x_856_; lean_object* v_a_857_; lean_object* v___x_859_; uint8_t v_isShared_860_; uint8_t v_isSharedCheck_865_; 
v_a_855_ = lean_ctor_get(v_x_842_, 0);
lean_inc_ref(v_a_855_);
lean_dec_ref_known(v_x_842_, 1);
v___x_856_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_evalExpr(v_x_841_, v_a_855_, v_x_843_);
v_a_857_ = lean_ctor_get(v___x_856_, 0);
v_isSharedCheck_865_ = !lean_is_exclusive(v___x_856_);
if (v_isSharedCheck_865_ == 0)
{
v___x_859_ = v___x_856_;
v_isShared_860_ = v_isSharedCheck_865_;
goto v_resetjp_858_;
}
else
{
lean_inc(v_a_857_);
lean_dec(v___x_856_);
v___x_859_ = lean_box(0);
v_isShared_860_ = v_isSharedCheck_865_;
goto v_resetjp_858_;
}
v_resetjp_858_:
{
lean_object* v___x_861_; lean_object* v___x_863_; 
v___x_861_ = lean_int_neg(v_a_857_);
lean_dec(v_a_857_);
if (v_isShared_860_ == 0)
{
lean_ctor_set(v___x_859_, 0, v___x_861_);
v___x_863_ = v___x_859_;
goto v_reusejp_862_;
}
else
{
lean_object* v_reuseFailAlloc_864_; 
v_reuseFailAlloc_864_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v_reuseFailAlloc_864_, 0, v___x_861_);
v___x_863_ = v_reuseFailAlloc_864_;
goto v_reusejp_862_;
}
v_reusejp_862_:
{
return v___x_863_;
}
}
}
case 5:
{
lean_object* v_a_866_; lean_object* v_a_867_; lean_object* v___x_868_; lean_object* v_a_869_; lean_object* v___x_870_; lean_object* v_a_871_; lean_object* v___x_873_; uint8_t v_isShared_874_; uint8_t v_isSharedCheck_879_; 
v_a_866_ = lean_ctor_get(v_x_842_, 0);
lean_inc_ref(v_a_866_);
v_a_867_ = lean_ctor_get(v_x_842_, 1);
lean_inc_ref(v_a_867_);
lean_dec_ref_known(v_x_842_, 2);
lean_inc_ref(v_x_843_);
v___x_868_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_evalExpr(v_x_841_, v_a_866_, v_x_843_);
v_a_869_ = lean_ctor_get(v___x_868_, 0);
lean_inc(v_a_869_);
lean_dec_ref(v___x_868_);
v___x_870_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_evalExpr(v_x_841_, v_a_867_, v_x_843_);
v_a_871_ = lean_ctor_get(v___x_870_, 0);
v_isSharedCheck_879_ = !lean_is_exclusive(v___x_870_);
if (v_isSharedCheck_879_ == 0)
{
v___x_873_ = v___x_870_;
v_isShared_874_ = v_isSharedCheck_879_;
goto v_resetjp_872_;
}
else
{
lean_inc(v_a_871_);
lean_dec(v___x_870_);
v___x_873_ = lean_box(0);
v_isShared_874_ = v_isSharedCheck_879_;
goto v_resetjp_872_;
}
v_resetjp_872_:
{
lean_object* v___x_875_; lean_object* v___x_877_; 
v___x_875_ = lean_int_add(v_a_869_, v_a_871_);
lean_dec(v_a_871_);
lean_dec(v_a_869_);
if (v_isShared_874_ == 0)
{
lean_ctor_set(v___x_873_, 0, v___x_875_);
v___x_877_ = v___x_873_;
goto v_reusejp_876_;
}
else
{
lean_object* v_reuseFailAlloc_878_; 
v_reuseFailAlloc_878_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v_reuseFailAlloc_878_, 0, v___x_875_);
v___x_877_ = v_reuseFailAlloc_878_;
goto v_reusejp_876_;
}
v_reusejp_876_:
{
return v___x_877_;
}
}
}
case 6:
{
lean_object* v_a_880_; lean_object* v_a_881_; lean_object* v___x_882_; lean_object* v_a_883_; lean_object* v___x_884_; lean_object* v_a_885_; lean_object* v___x_887_; uint8_t v_isShared_888_; uint8_t v_isSharedCheck_893_; 
v_a_880_ = lean_ctor_get(v_x_842_, 0);
lean_inc_ref(v_a_880_);
v_a_881_ = lean_ctor_get(v_x_842_, 1);
lean_inc_ref(v_a_881_);
lean_dec_ref_known(v_x_842_, 2);
lean_inc_ref(v_x_843_);
v___x_882_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_evalExpr(v_x_841_, v_a_880_, v_x_843_);
v_a_883_ = lean_ctor_get(v___x_882_, 0);
lean_inc(v_a_883_);
lean_dec_ref(v___x_882_);
v___x_884_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_evalExpr(v_x_841_, v_a_881_, v_x_843_);
v_a_885_ = lean_ctor_get(v___x_884_, 0);
v_isSharedCheck_893_ = !lean_is_exclusive(v___x_884_);
if (v_isSharedCheck_893_ == 0)
{
v___x_887_ = v___x_884_;
v_isShared_888_ = v_isSharedCheck_893_;
goto v_resetjp_886_;
}
else
{
lean_inc(v_a_885_);
lean_dec(v___x_884_);
v___x_887_ = lean_box(0);
v_isShared_888_ = v_isSharedCheck_893_;
goto v_resetjp_886_;
}
v_resetjp_886_:
{
lean_object* v___x_889_; lean_object* v___x_891_; 
v___x_889_ = lean_int_sub(v_a_883_, v_a_885_);
lean_dec(v_a_885_);
lean_dec(v_a_883_);
if (v_isShared_888_ == 0)
{
lean_ctor_set(v___x_887_, 0, v___x_889_);
v___x_891_ = v___x_887_;
goto v_reusejp_890_;
}
else
{
lean_object* v_reuseFailAlloc_892_; 
v_reuseFailAlloc_892_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v_reuseFailAlloc_892_, 0, v___x_889_);
v___x_891_ = v_reuseFailAlloc_892_;
goto v_reusejp_890_;
}
v_reusejp_890_:
{
return v___x_891_;
}
}
}
case 7:
{
lean_object* v_a_894_; lean_object* v_a_895_; lean_object* v___x_896_; lean_object* v_a_897_; lean_object* v___x_899_; uint8_t v_isShared_900_; uint8_t v_isSharedCheck_905_; 
v_a_894_ = lean_ctor_get(v_x_842_, 0);
lean_inc(v_a_894_);
v_a_895_ = lean_ctor_get(v_x_842_, 1);
lean_inc_ref(v_a_895_);
lean_dec_ref_known(v_x_842_, 2);
v___x_896_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_evalExpr(v_x_841_, v_a_895_, v_x_843_);
v_a_897_ = lean_ctor_get(v___x_896_, 0);
v_isSharedCheck_905_ = !lean_is_exclusive(v___x_896_);
if (v_isSharedCheck_905_ == 0)
{
v___x_899_ = v___x_896_;
v_isShared_900_ = v_isSharedCheck_905_;
goto v_resetjp_898_;
}
else
{
lean_inc(v_a_897_);
lean_dec(v___x_896_);
v___x_899_ = lean_box(0);
v_isShared_900_ = v_isSharedCheck_905_;
goto v_resetjp_898_;
}
v_resetjp_898_:
{
lean_object* v___x_901_; lean_object* v___x_903_; 
v___x_901_ = lean_int_mul(v_a_894_, v_a_897_);
lean_dec(v_a_897_);
lean_dec(v_a_894_);
if (v_isShared_900_ == 0)
{
lean_ctor_set(v___x_899_, 0, v___x_901_);
v___x_903_ = v___x_899_;
goto v_reusejp_902_;
}
else
{
lean_object* v_reuseFailAlloc_904_; 
v_reuseFailAlloc_904_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v_reuseFailAlloc_904_, 0, v___x_901_);
v___x_903_ = v_reuseFailAlloc_904_;
goto v_reusejp_902_;
}
v_reusejp_902_:
{
return v___x_903_;
}
}
}
default: 
{
lean_object* v_a_906_; lean_object* v_a_907_; lean_object* v_a_908_; uint8_t v___x_909_; lean_object* v___x_910_; uint8_t v_a_911_; 
v_a_906_ = lean_ctor_get(v_x_842_, 0);
lean_inc_ref(v_a_906_);
v_a_907_ = lean_ctor_get(v_x_842_, 1);
lean_inc_ref(v_a_907_);
v_a_908_ = lean_ctor_get(v_x_842_, 2);
lean_inc_ref(v_a_908_);
lean_dec_ref_known(v_x_842_, 3);
v___x_909_ = 1;
lean_inc_ref(v_x_843_);
v___x_910_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_evalExpr(v___x_909_, v_a_906_, v_x_843_);
v_a_911_ = lean_ctor_get_uint8(v___x_910_, 0);
lean_dec_ref(v___x_910_);
if (v_a_911_ == 0)
{
lean_dec_ref(v_a_907_);
v_x_842_ = v_a_908_;
goto _start;
}
else
{
lean_dec_ref(v_a_908_);
v_x_842_ = v_a_907_;
goto _start;
}
}
}
}
else
{
switch(lean_obj_tag(v_x_842_))
{
case 1:
{
uint8_t v_a_914_; lean_object* v___x_916_; uint8_t v_isShared_917_; uint8_t v_isSharedCheck_921_; 
lean_dec_ref(v_x_843_);
v_a_914_ = lean_ctor_get_uint8(v_x_842_, 0);
v_isSharedCheck_921_ = !lean_is_exclusive(v_x_842_);
if (v_isSharedCheck_921_ == 0)
{
v___x_916_ = v_x_842_;
v_isShared_917_ = v_isSharedCheck_921_;
goto v_resetjp_915_;
}
else
{
lean_dec(v_x_842_);
v___x_916_ = lean_box(0);
v_isShared_917_ = v_isSharedCheck_921_;
goto v_resetjp_915_;
}
v_resetjp_915_:
{
lean_object* v___x_919_; 
if (v_isShared_917_ == 0)
{
v___x_919_ = v___x_916_;
goto v_reusejp_918_;
}
else
{
lean_object* v_reuseFailAlloc_920_; 
v_reuseFailAlloc_920_ = lean_alloc_ctor(1, 0, 1);
lean_ctor_set_uint8(v_reuseFailAlloc_920_, 0, v_a_914_);
v___x_919_ = v_reuseFailAlloc_920_;
goto v_reusejp_918_;
}
v_reusejp_918_:
{
return v___x_919_;
}
}
}
case 3:
{
lean_object* v_a_922_; lean_object* v___x_923_; lean_object* v___x_924_; 
v_a_922_ = lean_ctor_get(v_x_842_, 0);
lean_inc_ref(v_a_922_);
lean_dec_ref_known(v_x_842_, 1);
v___x_923_ = lean_box(v_x_841_);
v___x_924_ = lean_apply_2(v_x_843_, v_a_922_, v___x_923_);
return v___x_924_;
}
case 8:
{
lean_object* v_a_925_; lean_object* v___x_926_; uint8_t v_a_927_; 
v_a_925_ = lean_ctor_get(v_x_842_, 0);
lean_inc_ref(v_a_925_);
lean_dec_ref_known(v_x_842_, 1);
v___x_926_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_evalExpr(v_x_841_, v_a_925_, v_x_843_);
v_a_927_ = lean_ctor_get_uint8(v___x_926_, 0);
lean_dec_ref(v___x_926_);
if (v_a_927_ == 0)
{
lean_object* v___x_928_; 
v___x_928_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_evalExpr___closed__0));
return v___x_928_;
}
else
{
lean_object* v___x_929_; 
v___x_929_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_evalExpr___closed__1));
return v___x_929_;
}
}
case 9:
{
lean_object* v_a_930_; lean_object* v_a_931_; uint8_t v___x_932_; lean_object* v___x_933_; lean_object* v_a_934_; lean_object* v___x_935_; lean_object* v_a_936_; uint8_t v___x_937_; lean_object* v___x_938_; 
v_a_930_ = lean_ctor_get(v_x_842_, 0);
lean_inc_ref(v_a_930_);
v_a_931_ = lean_ctor_get(v_x_842_, 1);
lean_inc_ref(v_a_931_);
lean_dec_ref_known(v_x_842_, 2);
v___x_932_ = 0;
lean_inc_ref(v_x_843_);
v___x_933_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_evalExpr(v___x_932_, v_a_930_, v_x_843_);
v_a_934_ = lean_ctor_get(v___x_933_, 0);
lean_inc(v_a_934_);
lean_dec_ref(v___x_933_);
v___x_935_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_evalExpr(v___x_932_, v_a_931_, v_x_843_);
v_a_936_ = lean_ctor_get(v___x_935_, 0);
lean_inc(v_a_936_);
lean_dec_ref(v___x_935_);
v___x_937_ = lean_int_dec_eq(v_a_934_, v_a_936_);
lean_dec(v_a_936_);
lean_dec(v_a_934_);
v___x_938_ = lean_alloc_ctor(1, 0, 1);
lean_ctor_set_uint8(v___x_938_, 0, v___x_937_);
return v___x_938_;
}
case 10:
{
lean_object* v_a_939_; lean_object* v_a_940_; lean_object* v___x_941_; uint8_t v_a_942_; lean_object* v___x_943_; uint8_t v_a_944_; 
v_a_939_ = lean_ctor_get(v_x_842_, 0);
lean_inc_ref(v_a_939_);
v_a_940_ = lean_ctor_get(v_x_842_, 1);
lean_inc_ref(v_a_940_);
lean_dec_ref_known(v_x_842_, 2);
lean_inc_ref(v_x_843_);
v___x_941_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_evalExpr(v_x_841_, v_a_939_, v_x_843_);
v_a_942_ = lean_ctor_get_uint8(v___x_941_, 0);
v___x_943_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_evalExpr(v_x_841_, v_a_940_, v_x_843_);
v_a_944_ = lean_ctor_get_uint8(v___x_943_, 0);
if (v_a_944_ == 0)
{
lean_dec_ref(v___x_941_);
if (v_a_942_ == 0)
{
lean_object* v___x_945_; 
lean_dec_ref(v___x_943_);
v___x_945_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_evalExpr___closed__0));
return v___x_945_;
}
else
{
return v___x_943_;
}
}
else
{
lean_dec_ref(v___x_943_);
return v___x_941_;
}
}
case 11:
{
lean_object* v_a_946_; lean_object* v_a_947_; uint8_t v___x_948_; lean_object* v___x_949_; lean_object* v_a_950_; lean_object* v___x_951_; lean_object* v_a_952_; uint8_t v___x_953_; lean_object* v___x_954_; 
v_a_946_ = lean_ctor_get(v_x_842_, 0);
lean_inc_ref(v_a_946_);
v_a_947_ = lean_ctor_get(v_x_842_, 1);
lean_inc_ref(v_a_947_);
lean_dec_ref_known(v_x_842_, 2);
v___x_948_ = 0;
lean_inc_ref(v_x_843_);
v___x_949_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_evalExpr(v___x_948_, v_a_946_, v_x_843_);
v_a_950_ = lean_ctor_get(v___x_949_, 0);
lean_inc(v_a_950_);
lean_dec_ref(v___x_949_);
v___x_951_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_evalExpr(v___x_948_, v_a_947_, v_x_843_);
v_a_952_ = lean_ctor_get(v___x_951_, 0);
lean_inc(v_a_952_);
lean_dec_ref(v___x_951_);
v___x_953_ = lean_int_dec_lt(v_a_950_, v_a_952_);
lean_dec(v_a_952_);
lean_dec(v_a_950_);
v___x_954_ = lean_alloc_ctor(1, 0, 1);
lean_ctor_set_uint8(v___x_954_, 0, v___x_953_);
return v___x_954_;
}
case 12:
{
lean_object* v_a_955_; lean_object* v_a_956_; uint8_t v___x_957_; lean_object* v___x_958_; lean_object* v_a_959_; lean_object* v___x_960_; lean_object* v_a_961_; uint8_t v___x_962_; lean_object* v___x_963_; 
v_a_955_ = lean_ctor_get(v_x_842_, 0);
lean_inc_ref(v_a_955_);
v_a_956_ = lean_ctor_get(v_x_842_, 1);
lean_inc_ref(v_a_956_);
lean_dec_ref_known(v_x_842_, 2);
v___x_957_ = 0;
lean_inc_ref(v_x_843_);
v___x_958_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_evalExpr(v___x_957_, v_a_955_, v_x_843_);
v_a_959_ = lean_ctor_get(v___x_958_, 0);
lean_inc(v_a_959_);
lean_dec_ref(v___x_958_);
v___x_960_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_evalExpr(v___x_957_, v_a_956_, v_x_843_);
v_a_961_ = lean_ctor_get(v___x_960_, 0);
lean_inc(v_a_961_);
lean_dec_ref(v___x_960_);
v___x_962_ = lean_int_dec_le(v_a_959_, v_a_961_);
lean_dec(v_a_961_);
lean_dec(v_a_959_);
v___x_963_ = lean_alloc_ctor(1, 0, 1);
lean_ctor_set_uint8(v___x_963_, 0, v___x_962_);
return v___x_963_;
}
case 13:
{
lean_object* v_a_964_; lean_object* v_a_965_; lean_object* v___x_966_; uint8_t v_a_967_; 
v_a_964_ = lean_ctor_get(v_x_842_, 0);
lean_inc_ref(v_a_964_);
v_a_965_ = lean_ctor_get(v_x_842_, 1);
lean_inc_ref(v_a_965_);
lean_dec_ref_known(v_x_842_, 2);
lean_inc_ref(v_x_843_);
v___x_966_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_evalExpr(v_x_841_, v_a_964_, v_x_843_);
v_a_967_ = lean_ctor_get_uint8(v___x_966_, 0);
if (v_a_967_ == 0)
{
lean_dec_ref(v_a_965_);
lean_dec_ref(v_x_843_);
return v___x_966_;
}
else
{
lean_dec_ref(v___x_966_);
v_x_842_ = v_a_965_;
goto _start;
}
}
case 14:
{
lean_object* v_a_969_; lean_object* v_a_970_; lean_object* v___x_971_; uint8_t v_a_972_; 
v_a_969_ = lean_ctor_get(v_x_842_, 0);
lean_inc_ref(v_a_969_);
v_a_970_ = lean_ctor_get(v_x_842_, 1);
lean_inc_ref(v_a_970_);
lean_dec_ref_known(v_x_842_, 2);
lean_inc_ref(v_x_843_);
v___x_971_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_evalExpr(v_x_841_, v_a_969_, v_x_843_);
v_a_972_ = lean_ctor_get_uint8(v___x_971_, 0);
if (v_a_972_ == 0)
{
lean_dec_ref(v___x_971_);
v_x_842_ = v_a_970_;
goto _start;
}
else
{
lean_dec_ref(v_a_970_);
lean_dec_ref(v_x_843_);
return v___x_971_;
}
}
default: 
{
lean_object* v_a_974_; lean_object* v_a_975_; lean_object* v_a_976_; lean_object* v___x_977_; uint8_t v_a_978_; 
v_a_974_ = lean_ctor_get(v_x_842_, 0);
lean_inc_ref(v_a_974_);
v_a_975_ = lean_ctor_get(v_x_842_, 1);
lean_inc_ref(v_a_975_);
v_a_976_ = lean_ctor_get(v_x_842_, 2);
lean_inc_ref(v_a_976_);
lean_dec_ref_known(v_x_842_, 3);
lean_inc_ref(v_x_843_);
v___x_977_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_evalExpr(v_x_841_, v_a_974_, v_x_843_);
v_a_978_ = lean_ctor_get_uint8(v___x_977_, 0);
lean_dec_ref(v___x_977_);
if (v_a_978_ == 0)
{
lean_dec_ref(v_a_975_);
v_x_842_ = v_a_976_;
goto _start;
}
else
{
lean_dec_ref(v_a_976_);
v_x_842_ = v_a_975_;
goto _start;
}
}
}
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_evalExpr___boxed(lean_object* v_x_981_, lean_object* v_x_982_, lean_object* v_x_983_){
_start:
{
uint8_t v_x_919__boxed_984_; lean_object* v_res_985_; 
v_x_919__boxed_984_ = lean_unbox(v_x_981_);
v_res_985_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_evalExpr(v_x_919__boxed_984_, v_x_982_, v_x_983_);
return v_res_985_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_translateExpr(uint8_t v_x_986_, lean_object* v_x_987_){
_start:
{
if (v_x_986_ == 0)
{
switch(lean_obj_tag(v_x_987_))
{
case 0:
{
lean_object* v_a_988_; lean_object* v___x_990_; uint8_t v_isShared_991_; uint8_t v_isSharedCheck_995_; 
v_a_988_ = lean_ctor_get(v_x_987_, 0);
v_isSharedCheck_995_ = !lean_is_exclusive(v_x_987_);
if (v_isSharedCheck_995_ == 0)
{
v___x_990_ = v_x_987_;
v_isShared_991_ = v_isSharedCheck_995_;
goto v_resetjp_989_;
}
else
{
lean_inc(v_a_988_);
lean_dec(v_x_987_);
v___x_990_ = lean_box(0);
v_isShared_991_ = v_isSharedCheck_995_;
goto v_resetjp_989_;
}
v_resetjp_989_:
{
lean_object* v___x_993_; 
if (v_isShared_991_ == 0)
{
v___x_993_ = v___x_990_;
goto v_reusejp_992_;
}
else
{
lean_object* v_reuseFailAlloc_994_; 
v_reuseFailAlloc_994_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v_reuseFailAlloc_994_, 0, v_a_988_);
v___x_993_ = v_reuseFailAlloc_994_;
goto v_reusejp_992_;
}
v_reusejp_992_:
{
return v___x_993_;
}
}
}
case 2:
{
lean_object* v_a_996_; lean_object* v___x_998_; uint8_t v_isShared_999_; uint8_t v_isSharedCheck_1003_; 
v_a_996_ = lean_ctor_get(v_x_987_, 0);
v_isSharedCheck_1003_ = !lean_is_exclusive(v_x_987_);
if (v_isSharedCheck_1003_ == 0)
{
v___x_998_ = v_x_987_;
v_isShared_999_ = v_isSharedCheck_1003_;
goto v_resetjp_997_;
}
else
{
lean_inc(v_a_996_);
lean_dec(v_x_987_);
v___x_998_ = lean_box(0);
v_isShared_999_ = v_isSharedCheck_1003_;
goto v_resetjp_997_;
}
v_resetjp_997_:
{
lean_object* v___x_1001_; 
if (v_isShared_999_ == 0)
{
v___x_1001_ = v___x_998_;
goto v_reusejp_1000_;
}
else
{
lean_object* v_reuseFailAlloc_1002_; 
v_reuseFailAlloc_1002_ = lean_alloc_ctor(2, 1, 0);
lean_ctor_set(v_reuseFailAlloc_1002_, 0, v_a_996_);
v___x_1001_ = v_reuseFailAlloc_1002_;
goto v_reusejp_1000_;
}
v_reusejp_1000_:
{
return v___x_1001_;
}
}
}
case 4:
{
lean_object* v_a_1004_; lean_object* v___x_1006_; uint8_t v_isShared_1007_; uint8_t v_isSharedCheck_1012_; 
v_a_1004_ = lean_ctor_get(v_x_987_, 0);
v_isSharedCheck_1012_ = !lean_is_exclusive(v_x_987_);
if (v_isSharedCheck_1012_ == 0)
{
v___x_1006_ = v_x_987_;
v_isShared_1007_ = v_isSharedCheck_1012_;
goto v_resetjp_1005_;
}
else
{
lean_inc(v_a_1004_);
lean_dec(v_x_987_);
v___x_1006_ = lean_box(0);
v_isShared_1007_ = v_isSharedCheck_1012_;
goto v_resetjp_1005_;
}
v_resetjp_1005_:
{
lean_object* v___x_1008_; lean_object* v___x_1010_; 
v___x_1008_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_translateExpr(v_x_986_, v_a_1004_);
if (v_isShared_1007_ == 0)
{
lean_ctor_set(v___x_1006_, 0, v___x_1008_);
v___x_1010_ = v___x_1006_;
goto v_reusejp_1009_;
}
else
{
lean_object* v_reuseFailAlloc_1011_; 
v_reuseFailAlloc_1011_ = lean_alloc_ctor(4, 1, 0);
lean_ctor_set(v_reuseFailAlloc_1011_, 0, v___x_1008_);
v___x_1010_ = v_reuseFailAlloc_1011_;
goto v_reusejp_1009_;
}
v_reusejp_1009_:
{
return v___x_1010_;
}
}
}
case 5:
{
lean_object* v_a_1013_; lean_object* v_a_1014_; lean_object* v___x_1016_; uint8_t v_isShared_1017_; uint8_t v_isSharedCheck_1023_; 
v_a_1013_ = lean_ctor_get(v_x_987_, 0);
v_a_1014_ = lean_ctor_get(v_x_987_, 1);
v_isSharedCheck_1023_ = !lean_is_exclusive(v_x_987_);
if (v_isSharedCheck_1023_ == 0)
{
v___x_1016_ = v_x_987_;
v_isShared_1017_ = v_isSharedCheck_1023_;
goto v_resetjp_1015_;
}
else
{
lean_inc(v_a_1014_);
lean_inc(v_a_1013_);
lean_dec(v_x_987_);
v___x_1016_ = lean_box(0);
v_isShared_1017_ = v_isSharedCheck_1023_;
goto v_resetjp_1015_;
}
v_resetjp_1015_:
{
lean_object* v___x_1018_; lean_object* v___x_1019_; lean_object* v___x_1021_; 
v___x_1018_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_translateExpr(v_x_986_, v_a_1013_);
v___x_1019_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_translateExpr(v_x_986_, v_a_1014_);
if (v_isShared_1017_ == 0)
{
lean_ctor_set(v___x_1016_, 1, v___x_1019_);
lean_ctor_set(v___x_1016_, 0, v___x_1018_);
v___x_1021_ = v___x_1016_;
goto v_reusejp_1020_;
}
else
{
lean_object* v_reuseFailAlloc_1022_; 
v_reuseFailAlloc_1022_ = lean_alloc_ctor(5, 2, 0);
lean_ctor_set(v_reuseFailAlloc_1022_, 0, v___x_1018_);
lean_ctor_set(v_reuseFailAlloc_1022_, 1, v___x_1019_);
v___x_1021_ = v_reuseFailAlloc_1022_;
goto v_reusejp_1020_;
}
v_reusejp_1020_:
{
return v___x_1021_;
}
}
}
case 6:
{
lean_object* v_a_1024_; lean_object* v_a_1025_; lean_object* v___x_1027_; uint8_t v_isShared_1028_; uint8_t v_isSharedCheck_1034_; 
v_a_1024_ = lean_ctor_get(v_x_987_, 0);
v_a_1025_ = lean_ctor_get(v_x_987_, 1);
v_isSharedCheck_1034_ = !lean_is_exclusive(v_x_987_);
if (v_isSharedCheck_1034_ == 0)
{
v___x_1027_ = v_x_987_;
v_isShared_1028_ = v_isSharedCheck_1034_;
goto v_resetjp_1026_;
}
else
{
lean_inc(v_a_1025_);
lean_inc(v_a_1024_);
lean_dec(v_x_987_);
v___x_1027_ = lean_box(0);
v_isShared_1028_ = v_isSharedCheck_1034_;
goto v_resetjp_1026_;
}
v_resetjp_1026_:
{
lean_object* v___x_1029_; lean_object* v___x_1030_; lean_object* v___x_1032_; 
v___x_1029_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_translateExpr(v_x_986_, v_a_1024_);
v___x_1030_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_translateExpr(v_x_986_, v_a_1025_);
if (v_isShared_1028_ == 0)
{
lean_ctor_set(v___x_1027_, 1, v___x_1030_);
lean_ctor_set(v___x_1027_, 0, v___x_1029_);
v___x_1032_ = v___x_1027_;
goto v_reusejp_1031_;
}
else
{
lean_object* v_reuseFailAlloc_1033_; 
v_reuseFailAlloc_1033_ = lean_alloc_ctor(6, 2, 0);
lean_ctor_set(v_reuseFailAlloc_1033_, 0, v___x_1029_);
lean_ctor_set(v_reuseFailAlloc_1033_, 1, v___x_1030_);
v___x_1032_ = v_reuseFailAlloc_1033_;
goto v_reusejp_1031_;
}
v_reusejp_1031_:
{
return v___x_1032_;
}
}
}
case 7:
{
lean_object* v_a_1035_; lean_object* v_a_1036_; lean_object* v___x_1038_; uint8_t v_isShared_1039_; uint8_t v_isSharedCheck_1044_; 
v_a_1035_ = lean_ctor_get(v_x_987_, 0);
v_a_1036_ = lean_ctor_get(v_x_987_, 1);
v_isSharedCheck_1044_ = !lean_is_exclusive(v_x_987_);
if (v_isSharedCheck_1044_ == 0)
{
v___x_1038_ = v_x_987_;
v_isShared_1039_ = v_isSharedCheck_1044_;
goto v_resetjp_1037_;
}
else
{
lean_inc(v_a_1036_);
lean_inc(v_a_1035_);
lean_dec(v_x_987_);
v___x_1038_ = lean_box(0);
v_isShared_1039_ = v_isSharedCheck_1044_;
goto v_resetjp_1037_;
}
v_resetjp_1037_:
{
lean_object* v___x_1040_; lean_object* v___x_1042_; 
v___x_1040_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_translateExpr(v_x_986_, v_a_1036_);
if (v_isShared_1039_ == 0)
{
lean_ctor_set(v___x_1038_, 1, v___x_1040_);
v___x_1042_ = v___x_1038_;
goto v_reusejp_1041_;
}
else
{
lean_object* v_reuseFailAlloc_1043_; 
v_reuseFailAlloc_1043_ = lean_alloc_ctor(7, 2, 0);
lean_ctor_set(v_reuseFailAlloc_1043_, 0, v_a_1035_);
lean_ctor_set(v_reuseFailAlloc_1043_, 1, v___x_1040_);
v___x_1042_ = v_reuseFailAlloc_1043_;
goto v_reusejp_1041_;
}
v_reusejp_1041_:
{
return v___x_1042_;
}
}
}
default: 
{
lean_object* v_a_1045_; lean_object* v_a_1046_; lean_object* v_a_1047_; lean_object* v___x_1049_; uint8_t v_isShared_1050_; uint8_t v_isSharedCheck_1058_; 
v_a_1045_ = lean_ctor_get(v_x_987_, 0);
v_a_1046_ = lean_ctor_get(v_x_987_, 1);
v_a_1047_ = lean_ctor_get(v_x_987_, 2);
v_isSharedCheck_1058_ = !lean_is_exclusive(v_x_987_);
if (v_isSharedCheck_1058_ == 0)
{
v___x_1049_ = v_x_987_;
v_isShared_1050_ = v_isSharedCheck_1058_;
goto v_resetjp_1048_;
}
else
{
lean_inc(v_a_1047_);
lean_inc(v_a_1046_);
lean_inc(v_a_1045_);
lean_dec(v_x_987_);
v___x_1049_ = lean_box(0);
v_isShared_1050_ = v_isSharedCheck_1058_;
goto v_resetjp_1048_;
}
v_resetjp_1048_:
{
uint8_t v___x_1051_; lean_object* v___x_1052_; lean_object* v___x_1053_; lean_object* v___x_1054_; lean_object* v___x_1056_; 
v___x_1051_ = 1;
v___x_1052_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_translateExpr(v___x_1051_, v_a_1045_);
v___x_1053_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_translateExpr(v_x_986_, v_a_1046_);
v___x_1054_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_translateExpr(v_x_986_, v_a_1047_);
if (v_isShared_1050_ == 0)
{
lean_ctor_set(v___x_1049_, 2, v___x_1054_);
lean_ctor_set(v___x_1049_, 1, v___x_1053_);
lean_ctor_set(v___x_1049_, 0, v___x_1052_);
v___x_1056_ = v___x_1049_;
goto v_reusejp_1055_;
}
else
{
lean_object* v_reuseFailAlloc_1057_; 
v_reuseFailAlloc_1057_ = lean_alloc_ctor(15, 3, 0);
lean_ctor_set(v_reuseFailAlloc_1057_, 0, v___x_1052_);
lean_ctor_set(v_reuseFailAlloc_1057_, 1, v___x_1053_);
lean_ctor_set(v_reuseFailAlloc_1057_, 2, v___x_1054_);
v___x_1056_ = v_reuseFailAlloc_1057_;
goto v_reusejp_1055_;
}
v_reusejp_1055_:
{
return v___x_1056_;
}
}
}
}
}
else
{
switch(lean_obj_tag(v_x_987_))
{
case 1:
{
uint8_t v_a_1059_; lean_object* v___x_1061_; uint8_t v_isShared_1062_; uint8_t v_isSharedCheck_1066_; 
v_a_1059_ = lean_ctor_get_uint8(v_x_987_, 0);
v_isSharedCheck_1066_ = !lean_is_exclusive(v_x_987_);
if (v_isSharedCheck_1066_ == 0)
{
v___x_1061_ = v_x_987_;
v_isShared_1062_ = v_isSharedCheck_1066_;
goto v_resetjp_1060_;
}
else
{
lean_dec(v_x_987_);
v___x_1061_ = lean_box(0);
v_isShared_1062_ = v_isSharedCheck_1066_;
goto v_resetjp_1060_;
}
v_resetjp_1060_:
{
lean_object* v___x_1064_; 
if (v_isShared_1062_ == 0)
{
v___x_1064_ = v___x_1061_;
goto v_reusejp_1063_;
}
else
{
lean_object* v_reuseFailAlloc_1065_; 
v_reuseFailAlloc_1065_ = lean_alloc_ctor(1, 0, 1);
lean_ctor_set_uint8(v_reuseFailAlloc_1065_, 0, v_a_1059_);
v___x_1064_ = v_reuseFailAlloc_1065_;
goto v_reusejp_1063_;
}
v_reusejp_1063_:
{
return v___x_1064_;
}
}
}
case 3:
{
lean_object* v_a_1067_; lean_object* v___x_1069_; uint8_t v_isShared_1070_; uint8_t v_isSharedCheck_1074_; 
v_a_1067_ = lean_ctor_get(v_x_987_, 0);
v_isSharedCheck_1074_ = !lean_is_exclusive(v_x_987_);
if (v_isSharedCheck_1074_ == 0)
{
v___x_1069_ = v_x_987_;
v_isShared_1070_ = v_isSharedCheck_1074_;
goto v_resetjp_1068_;
}
else
{
lean_inc(v_a_1067_);
lean_dec(v_x_987_);
v___x_1069_ = lean_box(0);
v_isShared_1070_ = v_isSharedCheck_1074_;
goto v_resetjp_1068_;
}
v_resetjp_1068_:
{
lean_object* v___x_1072_; 
if (v_isShared_1070_ == 0)
{
v___x_1072_ = v___x_1069_;
goto v_reusejp_1071_;
}
else
{
lean_object* v_reuseFailAlloc_1073_; 
v_reuseFailAlloc_1073_ = lean_alloc_ctor(3, 1, 0);
lean_ctor_set(v_reuseFailAlloc_1073_, 0, v_a_1067_);
v___x_1072_ = v_reuseFailAlloc_1073_;
goto v_reusejp_1071_;
}
v_reusejp_1071_:
{
return v___x_1072_;
}
}
}
case 8:
{
lean_object* v_a_1075_; lean_object* v___x_1077_; uint8_t v_isShared_1078_; uint8_t v_isSharedCheck_1083_; 
v_a_1075_ = lean_ctor_get(v_x_987_, 0);
v_isSharedCheck_1083_ = !lean_is_exclusive(v_x_987_);
if (v_isSharedCheck_1083_ == 0)
{
v___x_1077_ = v_x_987_;
v_isShared_1078_ = v_isSharedCheck_1083_;
goto v_resetjp_1076_;
}
else
{
lean_inc(v_a_1075_);
lean_dec(v_x_987_);
v___x_1077_ = lean_box(0);
v_isShared_1078_ = v_isSharedCheck_1083_;
goto v_resetjp_1076_;
}
v_resetjp_1076_:
{
lean_object* v___x_1079_; lean_object* v___x_1081_; 
v___x_1079_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_translateExpr(v_x_986_, v_a_1075_);
if (v_isShared_1078_ == 0)
{
lean_ctor_set(v___x_1077_, 0, v___x_1079_);
v___x_1081_ = v___x_1077_;
goto v_reusejp_1080_;
}
else
{
lean_object* v_reuseFailAlloc_1082_; 
v_reuseFailAlloc_1082_ = lean_alloc_ctor(8, 1, 0);
lean_ctor_set(v_reuseFailAlloc_1082_, 0, v___x_1079_);
v___x_1081_ = v_reuseFailAlloc_1082_;
goto v_reusejp_1080_;
}
v_reusejp_1080_:
{
return v___x_1081_;
}
}
}
case 9:
{
lean_object* v_a_1084_; lean_object* v_a_1085_; lean_object* v___x_1087_; uint8_t v_isShared_1088_; uint8_t v_isSharedCheck_1095_; 
v_a_1084_ = lean_ctor_get(v_x_987_, 0);
v_a_1085_ = lean_ctor_get(v_x_987_, 1);
v_isSharedCheck_1095_ = !lean_is_exclusive(v_x_987_);
if (v_isSharedCheck_1095_ == 0)
{
v___x_1087_ = v_x_987_;
v_isShared_1088_ = v_isSharedCheck_1095_;
goto v_resetjp_1086_;
}
else
{
lean_inc(v_a_1085_);
lean_inc(v_a_1084_);
lean_dec(v_x_987_);
v___x_1087_ = lean_box(0);
v_isShared_1088_ = v_isSharedCheck_1095_;
goto v_resetjp_1086_;
}
v_resetjp_1086_:
{
uint8_t v___x_1089_; lean_object* v___x_1090_; lean_object* v___x_1091_; lean_object* v___x_1093_; 
v___x_1089_ = 0;
v___x_1090_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_translateExpr(v___x_1089_, v_a_1084_);
v___x_1091_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_translateExpr(v___x_1089_, v_a_1085_);
if (v_isShared_1088_ == 0)
{
lean_ctor_set(v___x_1087_, 1, v___x_1091_);
lean_ctor_set(v___x_1087_, 0, v___x_1090_);
v___x_1093_ = v___x_1087_;
goto v_reusejp_1092_;
}
else
{
lean_object* v_reuseFailAlloc_1094_; 
v_reuseFailAlloc_1094_ = lean_alloc_ctor(9, 2, 0);
lean_ctor_set(v_reuseFailAlloc_1094_, 0, v___x_1090_);
lean_ctor_set(v_reuseFailAlloc_1094_, 1, v___x_1091_);
v___x_1093_ = v_reuseFailAlloc_1094_;
goto v_reusejp_1092_;
}
v_reusejp_1092_:
{
return v___x_1093_;
}
}
}
case 10:
{
lean_object* v_a_1096_; lean_object* v_a_1097_; lean_object* v___x_1099_; uint8_t v_isShared_1100_; uint8_t v_isSharedCheck_1106_; 
v_a_1096_ = lean_ctor_get(v_x_987_, 0);
v_a_1097_ = lean_ctor_get(v_x_987_, 1);
v_isSharedCheck_1106_ = !lean_is_exclusive(v_x_987_);
if (v_isSharedCheck_1106_ == 0)
{
v___x_1099_ = v_x_987_;
v_isShared_1100_ = v_isSharedCheck_1106_;
goto v_resetjp_1098_;
}
else
{
lean_inc(v_a_1097_);
lean_inc(v_a_1096_);
lean_dec(v_x_987_);
v___x_1099_ = lean_box(0);
v_isShared_1100_ = v_isSharedCheck_1106_;
goto v_resetjp_1098_;
}
v_resetjp_1098_:
{
lean_object* v___x_1101_; lean_object* v___x_1102_; lean_object* v___x_1104_; 
v___x_1101_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_translateExpr(v_x_986_, v_a_1096_);
v___x_1102_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_translateExpr(v_x_986_, v_a_1097_);
if (v_isShared_1100_ == 0)
{
lean_ctor_set(v___x_1099_, 1, v___x_1102_);
lean_ctor_set(v___x_1099_, 0, v___x_1101_);
v___x_1104_ = v___x_1099_;
goto v_reusejp_1103_;
}
else
{
lean_object* v_reuseFailAlloc_1105_; 
v_reuseFailAlloc_1105_ = lean_alloc_ctor(10, 2, 0);
lean_ctor_set(v_reuseFailAlloc_1105_, 0, v___x_1101_);
lean_ctor_set(v_reuseFailAlloc_1105_, 1, v___x_1102_);
v___x_1104_ = v_reuseFailAlloc_1105_;
goto v_reusejp_1103_;
}
v_reusejp_1103_:
{
return v___x_1104_;
}
}
}
case 11:
{
lean_object* v_a_1107_; lean_object* v_a_1108_; lean_object* v___x_1110_; uint8_t v_isShared_1111_; uint8_t v_isSharedCheck_1118_; 
v_a_1107_ = lean_ctor_get(v_x_987_, 0);
v_a_1108_ = lean_ctor_get(v_x_987_, 1);
v_isSharedCheck_1118_ = !lean_is_exclusive(v_x_987_);
if (v_isSharedCheck_1118_ == 0)
{
v___x_1110_ = v_x_987_;
v_isShared_1111_ = v_isSharedCheck_1118_;
goto v_resetjp_1109_;
}
else
{
lean_inc(v_a_1108_);
lean_inc(v_a_1107_);
lean_dec(v_x_987_);
v___x_1110_ = lean_box(0);
v_isShared_1111_ = v_isSharedCheck_1118_;
goto v_resetjp_1109_;
}
v_resetjp_1109_:
{
uint8_t v___x_1112_; lean_object* v___x_1113_; lean_object* v___x_1114_; lean_object* v___x_1116_; 
v___x_1112_ = 0;
v___x_1113_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_translateExpr(v___x_1112_, v_a_1107_);
v___x_1114_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_translateExpr(v___x_1112_, v_a_1108_);
if (v_isShared_1111_ == 0)
{
lean_ctor_set(v___x_1110_, 1, v___x_1114_);
lean_ctor_set(v___x_1110_, 0, v___x_1113_);
v___x_1116_ = v___x_1110_;
goto v_reusejp_1115_;
}
else
{
lean_object* v_reuseFailAlloc_1117_; 
v_reuseFailAlloc_1117_ = lean_alloc_ctor(11, 2, 0);
lean_ctor_set(v_reuseFailAlloc_1117_, 0, v___x_1113_);
lean_ctor_set(v_reuseFailAlloc_1117_, 1, v___x_1114_);
v___x_1116_ = v_reuseFailAlloc_1117_;
goto v_reusejp_1115_;
}
v_reusejp_1115_:
{
return v___x_1116_;
}
}
}
case 12:
{
lean_object* v_a_1119_; lean_object* v_a_1120_; lean_object* v___x_1122_; uint8_t v_isShared_1123_; uint8_t v_isSharedCheck_1130_; 
v_a_1119_ = lean_ctor_get(v_x_987_, 0);
v_a_1120_ = lean_ctor_get(v_x_987_, 1);
v_isSharedCheck_1130_ = !lean_is_exclusive(v_x_987_);
if (v_isSharedCheck_1130_ == 0)
{
v___x_1122_ = v_x_987_;
v_isShared_1123_ = v_isSharedCheck_1130_;
goto v_resetjp_1121_;
}
else
{
lean_inc(v_a_1120_);
lean_inc(v_a_1119_);
lean_dec(v_x_987_);
v___x_1122_ = lean_box(0);
v_isShared_1123_ = v_isSharedCheck_1130_;
goto v_resetjp_1121_;
}
v_resetjp_1121_:
{
uint8_t v___x_1124_; lean_object* v___x_1125_; lean_object* v___x_1126_; lean_object* v___x_1128_; 
v___x_1124_ = 0;
v___x_1125_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_translateExpr(v___x_1124_, v_a_1119_);
v___x_1126_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_translateExpr(v___x_1124_, v_a_1120_);
if (v_isShared_1123_ == 0)
{
lean_ctor_set(v___x_1122_, 1, v___x_1126_);
lean_ctor_set(v___x_1122_, 0, v___x_1125_);
v___x_1128_ = v___x_1122_;
goto v_reusejp_1127_;
}
else
{
lean_object* v_reuseFailAlloc_1129_; 
v_reuseFailAlloc_1129_ = lean_alloc_ctor(12, 2, 0);
lean_ctor_set(v_reuseFailAlloc_1129_, 0, v___x_1125_);
lean_ctor_set(v_reuseFailAlloc_1129_, 1, v___x_1126_);
v___x_1128_ = v_reuseFailAlloc_1129_;
goto v_reusejp_1127_;
}
v_reusejp_1127_:
{
return v___x_1128_;
}
}
}
case 13:
{
lean_object* v_a_1131_; lean_object* v_a_1132_; lean_object* v___x_1134_; uint8_t v_isShared_1135_; uint8_t v_isSharedCheck_1141_; 
v_a_1131_ = lean_ctor_get(v_x_987_, 0);
v_a_1132_ = lean_ctor_get(v_x_987_, 1);
v_isSharedCheck_1141_ = !lean_is_exclusive(v_x_987_);
if (v_isSharedCheck_1141_ == 0)
{
v___x_1134_ = v_x_987_;
v_isShared_1135_ = v_isSharedCheck_1141_;
goto v_resetjp_1133_;
}
else
{
lean_inc(v_a_1132_);
lean_inc(v_a_1131_);
lean_dec(v_x_987_);
v___x_1134_ = lean_box(0);
v_isShared_1135_ = v_isSharedCheck_1141_;
goto v_resetjp_1133_;
}
v_resetjp_1133_:
{
lean_object* v___x_1136_; lean_object* v___x_1137_; lean_object* v___x_1139_; 
v___x_1136_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_translateExpr(v_x_986_, v_a_1131_);
v___x_1137_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_translateExpr(v_x_986_, v_a_1132_);
if (v_isShared_1135_ == 0)
{
lean_ctor_set(v___x_1134_, 1, v___x_1137_);
lean_ctor_set(v___x_1134_, 0, v___x_1136_);
v___x_1139_ = v___x_1134_;
goto v_reusejp_1138_;
}
else
{
lean_object* v_reuseFailAlloc_1140_; 
v_reuseFailAlloc_1140_ = lean_alloc_ctor(13, 2, 0);
lean_ctor_set(v_reuseFailAlloc_1140_, 0, v___x_1136_);
lean_ctor_set(v_reuseFailAlloc_1140_, 1, v___x_1137_);
v___x_1139_ = v_reuseFailAlloc_1140_;
goto v_reusejp_1138_;
}
v_reusejp_1138_:
{
return v___x_1139_;
}
}
}
case 14:
{
lean_object* v_a_1142_; lean_object* v_a_1143_; lean_object* v___x_1145_; uint8_t v_isShared_1146_; uint8_t v_isSharedCheck_1152_; 
v_a_1142_ = lean_ctor_get(v_x_987_, 0);
v_a_1143_ = lean_ctor_get(v_x_987_, 1);
v_isSharedCheck_1152_ = !lean_is_exclusive(v_x_987_);
if (v_isSharedCheck_1152_ == 0)
{
v___x_1145_ = v_x_987_;
v_isShared_1146_ = v_isSharedCheck_1152_;
goto v_resetjp_1144_;
}
else
{
lean_inc(v_a_1143_);
lean_inc(v_a_1142_);
lean_dec(v_x_987_);
v___x_1145_ = lean_box(0);
v_isShared_1146_ = v_isSharedCheck_1152_;
goto v_resetjp_1144_;
}
v_resetjp_1144_:
{
lean_object* v___x_1147_; lean_object* v___x_1148_; lean_object* v___x_1150_; 
v___x_1147_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_translateExpr(v_x_986_, v_a_1142_);
v___x_1148_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_translateExpr(v_x_986_, v_a_1143_);
if (v_isShared_1146_ == 0)
{
lean_ctor_set(v___x_1145_, 1, v___x_1148_);
lean_ctor_set(v___x_1145_, 0, v___x_1147_);
v___x_1150_ = v___x_1145_;
goto v_reusejp_1149_;
}
else
{
lean_object* v_reuseFailAlloc_1151_; 
v_reuseFailAlloc_1151_ = lean_alloc_ctor(14, 2, 0);
lean_ctor_set(v_reuseFailAlloc_1151_, 0, v___x_1147_);
lean_ctor_set(v_reuseFailAlloc_1151_, 1, v___x_1148_);
v___x_1150_ = v_reuseFailAlloc_1151_;
goto v_reusejp_1149_;
}
v_reusejp_1149_:
{
return v___x_1150_;
}
}
}
default: 
{
lean_object* v_a_1153_; lean_object* v_a_1154_; lean_object* v_a_1155_; lean_object* v___x_1157_; uint8_t v_isShared_1158_; uint8_t v_isSharedCheck_1165_; 
v_a_1153_ = lean_ctor_get(v_x_987_, 0);
v_a_1154_ = lean_ctor_get(v_x_987_, 1);
v_a_1155_ = lean_ctor_get(v_x_987_, 2);
v_isSharedCheck_1165_ = !lean_is_exclusive(v_x_987_);
if (v_isSharedCheck_1165_ == 0)
{
v___x_1157_ = v_x_987_;
v_isShared_1158_ = v_isSharedCheck_1165_;
goto v_resetjp_1156_;
}
else
{
lean_inc(v_a_1155_);
lean_inc(v_a_1154_);
lean_inc(v_a_1153_);
lean_dec(v_x_987_);
v___x_1157_ = lean_box(0);
v_isShared_1158_ = v_isSharedCheck_1165_;
goto v_resetjp_1156_;
}
v_resetjp_1156_:
{
lean_object* v___x_1159_; lean_object* v___x_1160_; lean_object* v___x_1161_; lean_object* v___x_1163_; 
v___x_1159_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_translateExpr(v_x_986_, v_a_1153_);
v___x_1160_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_translateExpr(v_x_986_, v_a_1154_);
v___x_1161_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_translateExpr(v_x_986_, v_a_1155_);
if (v_isShared_1158_ == 0)
{
lean_ctor_set(v___x_1157_, 2, v___x_1161_);
lean_ctor_set(v___x_1157_, 1, v___x_1160_);
lean_ctor_set(v___x_1157_, 0, v___x_1159_);
v___x_1163_ = v___x_1157_;
goto v_reusejp_1162_;
}
else
{
lean_object* v_reuseFailAlloc_1164_; 
v_reuseFailAlloc_1164_ = lean_alloc_ctor(16, 3, 0);
lean_ctor_set(v_reuseFailAlloc_1164_, 0, v___x_1159_);
lean_ctor_set(v_reuseFailAlloc_1164_, 1, v___x_1160_);
lean_ctor_set(v_reuseFailAlloc_1164_, 2, v___x_1161_);
v___x_1163_ = v_reuseFailAlloc_1164_;
goto v_reusejp_1162_;
}
v_reusejp_1162_:
{
return v___x_1163_;
}
}
}
}
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_translateExpr___boxed(lean_object* v_x_1166_, lean_object* v_x_1167_){
_start:
{
uint8_t v_x_415__boxed_1168_; lean_object* v_res_1169_; 
v_x_415__boxed_1168_ = lean_unbox(v_x_1166_);
v_res_1169_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_translateExpr(v_x_415__boxed_1168_, v_x_1167_);
return v_res_1169_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_evalQuery(uint8_t v_x_1170_, lean_object* v_x_1171_, lean_object* v_x_1172_){
_start:
{
if (v_x_1170_ == 0)
{
switch(lean_obj_tag(v_x_1171_))
{
case 0:
{
lean_object* v_a_1173_; lean_object* v___x_1175_; uint8_t v_isShared_1176_; uint8_t v_isSharedCheck_1180_; 
lean_dec_ref(v_x_1172_);
v_a_1173_ = lean_ctor_get(v_x_1171_, 0);
v_isSharedCheck_1180_ = !lean_is_exclusive(v_x_1171_);
if (v_isSharedCheck_1180_ == 0)
{
v___x_1175_ = v_x_1171_;
v_isShared_1176_ = v_isSharedCheck_1180_;
goto v_resetjp_1174_;
}
else
{
lean_inc(v_a_1173_);
lean_dec(v_x_1171_);
v___x_1175_ = lean_box(0);
v_isShared_1176_ = v_isSharedCheck_1180_;
goto v_resetjp_1174_;
}
v_resetjp_1174_:
{
lean_object* v___x_1178_; 
if (v_isShared_1176_ == 0)
{
v___x_1178_ = v___x_1175_;
goto v_reusejp_1177_;
}
else
{
lean_object* v_reuseFailAlloc_1179_; 
v_reuseFailAlloc_1179_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v_reuseFailAlloc_1179_, 0, v_a_1173_);
v___x_1178_ = v_reuseFailAlloc_1179_;
goto v_reusejp_1177_;
}
v_reusejp_1177_:
{
return v___x_1178_;
}
}
}
case 2:
{
lean_object* v_a_1181_; lean_object* v___x_1182_; lean_object* v___x_1183_; 
v_a_1181_ = lean_ctor_get(v_x_1171_, 0);
lean_inc_ref(v_a_1181_);
lean_dec_ref_known(v_x_1171_, 1);
v___x_1182_ = lean_box(v_x_1170_);
v___x_1183_ = lean_apply_2(v_x_1172_, v_a_1181_, v___x_1182_);
return v___x_1183_;
}
case 4:
{
lean_object* v_a_1184_; lean_object* v___x_1185_; lean_object* v_a_1186_; lean_object* v___x_1188_; uint8_t v_isShared_1189_; uint8_t v_isSharedCheck_1194_; 
v_a_1184_ = lean_ctor_get(v_x_1171_, 0);
lean_inc_ref(v_a_1184_);
lean_dec_ref_known(v_x_1171_, 1);
v___x_1185_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_evalQuery(v_x_1170_, v_a_1184_, v_x_1172_);
v_a_1186_ = lean_ctor_get(v___x_1185_, 0);
v_isSharedCheck_1194_ = !lean_is_exclusive(v___x_1185_);
if (v_isSharedCheck_1194_ == 0)
{
v___x_1188_ = v___x_1185_;
v_isShared_1189_ = v_isSharedCheck_1194_;
goto v_resetjp_1187_;
}
else
{
lean_inc(v_a_1186_);
lean_dec(v___x_1185_);
v___x_1188_ = lean_box(0);
v_isShared_1189_ = v_isSharedCheck_1194_;
goto v_resetjp_1187_;
}
v_resetjp_1187_:
{
lean_object* v___x_1190_; lean_object* v___x_1192_; 
v___x_1190_ = lean_int_neg(v_a_1186_);
lean_dec(v_a_1186_);
if (v_isShared_1189_ == 0)
{
lean_ctor_set(v___x_1188_, 0, v___x_1190_);
v___x_1192_ = v___x_1188_;
goto v_reusejp_1191_;
}
else
{
lean_object* v_reuseFailAlloc_1193_; 
v_reuseFailAlloc_1193_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v_reuseFailAlloc_1193_, 0, v___x_1190_);
v___x_1192_ = v_reuseFailAlloc_1193_;
goto v_reusejp_1191_;
}
v_reusejp_1191_:
{
return v___x_1192_;
}
}
}
case 5:
{
lean_object* v_a_1195_; lean_object* v_a_1196_; lean_object* v___x_1197_; lean_object* v_a_1198_; lean_object* v___x_1199_; lean_object* v_a_1200_; lean_object* v___x_1202_; uint8_t v_isShared_1203_; uint8_t v_isSharedCheck_1208_; 
v_a_1195_ = lean_ctor_get(v_x_1171_, 0);
lean_inc_ref(v_a_1195_);
v_a_1196_ = lean_ctor_get(v_x_1171_, 1);
lean_inc_ref(v_a_1196_);
lean_dec_ref_known(v_x_1171_, 2);
lean_inc_ref(v_x_1172_);
v___x_1197_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_evalQuery(v_x_1170_, v_a_1195_, v_x_1172_);
v_a_1198_ = lean_ctor_get(v___x_1197_, 0);
lean_inc(v_a_1198_);
lean_dec_ref(v___x_1197_);
v___x_1199_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_evalQuery(v_x_1170_, v_a_1196_, v_x_1172_);
v_a_1200_ = lean_ctor_get(v___x_1199_, 0);
v_isSharedCheck_1208_ = !lean_is_exclusive(v___x_1199_);
if (v_isSharedCheck_1208_ == 0)
{
v___x_1202_ = v___x_1199_;
v_isShared_1203_ = v_isSharedCheck_1208_;
goto v_resetjp_1201_;
}
else
{
lean_inc(v_a_1200_);
lean_dec(v___x_1199_);
v___x_1202_ = lean_box(0);
v_isShared_1203_ = v_isSharedCheck_1208_;
goto v_resetjp_1201_;
}
v_resetjp_1201_:
{
lean_object* v___x_1204_; lean_object* v___x_1206_; 
v___x_1204_ = lean_int_add(v_a_1198_, v_a_1200_);
lean_dec(v_a_1200_);
lean_dec(v_a_1198_);
if (v_isShared_1203_ == 0)
{
lean_ctor_set(v___x_1202_, 0, v___x_1204_);
v___x_1206_ = v___x_1202_;
goto v_reusejp_1205_;
}
else
{
lean_object* v_reuseFailAlloc_1207_; 
v_reuseFailAlloc_1207_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v_reuseFailAlloc_1207_, 0, v___x_1204_);
v___x_1206_ = v_reuseFailAlloc_1207_;
goto v_reusejp_1205_;
}
v_reusejp_1205_:
{
return v___x_1206_;
}
}
}
case 6:
{
lean_object* v_a_1209_; lean_object* v_a_1210_; lean_object* v___x_1211_; lean_object* v_a_1212_; lean_object* v___x_1213_; lean_object* v_a_1214_; lean_object* v___x_1216_; uint8_t v_isShared_1217_; uint8_t v_isSharedCheck_1222_; 
v_a_1209_ = lean_ctor_get(v_x_1171_, 0);
lean_inc_ref(v_a_1209_);
v_a_1210_ = lean_ctor_get(v_x_1171_, 1);
lean_inc_ref(v_a_1210_);
lean_dec_ref_known(v_x_1171_, 2);
lean_inc_ref(v_x_1172_);
v___x_1211_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_evalQuery(v_x_1170_, v_a_1209_, v_x_1172_);
v_a_1212_ = lean_ctor_get(v___x_1211_, 0);
lean_inc(v_a_1212_);
lean_dec_ref(v___x_1211_);
v___x_1213_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_evalQuery(v_x_1170_, v_a_1210_, v_x_1172_);
v_a_1214_ = lean_ctor_get(v___x_1213_, 0);
v_isSharedCheck_1222_ = !lean_is_exclusive(v___x_1213_);
if (v_isSharedCheck_1222_ == 0)
{
v___x_1216_ = v___x_1213_;
v_isShared_1217_ = v_isSharedCheck_1222_;
goto v_resetjp_1215_;
}
else
{
lean_inc(v_a_1214_);
lean_dec(v___x_1213_);
v___x_1216_ = lean_box(0);
v_isShared_1217_ = v_isSharedCheck_1222_;
goto v_resetjp_1215_;
}
v_resetjp_1215_:
{
lean_object* v___x_1218_; lean_object* v___x_1220_; 
v___x_1218_ = lean_int_sub(v_a_1212_, v_a_1214_);
lean_dec(v_a_1214_);
lean_dec(v_a_1212_);
if (v_isShared_1217_ == 0)
{
lean_ctor_set(v___x_1216_, 0, v___x_1218_);
v___x_1220_ = v___x_1216_;
goto v_reusejp_1219_;
}
else
{
lean_object* v_reuseFailAlloc_1221_; 
v_reuseFailAlloc_1221_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v_reuseFailAlloc_1221_, 0, v___x_1218_);
v___x_1220_ = v_reuseFailAlloc_1221_;
goto v_reusejp_1219_;
}
v_reusejp_1219_:
{
return v___x_1220_;
}
}
}
case 7:
{
lean_object* v_a_1223_; lean_object* v_a_1224_; lean_object* v___x_1225_; lean_object* v_a_1226_; lean_object* v___x_1228_; uint8_t v_isShared_1229_; uint8_t v_isSharedCheck_1234_; 
v_a_1223_ = lean_ctor_get(v_x_1171_, 0);
lean_inc(v_a_1223_);
v_a_1224_ = lean_ctor_get(v_x_1171_, 1);
lean_inc_ref(v_a_1224_);
lean_dec_ref_known(v_x_1171_, 2);
v___x_1225_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_evalQuery(v_x_1170_, v_a_1224_, v_x_1172_);
v_a_1226_ = lean_ctor_get(v___x_1225_, 0);
v_isSharedCheck_1234_ = !lean_is_exclusive(v___x_1225_);
if (v_isSharedCheck_1234_ == 0)
{
v___x_1228_ = v___x_1225_;
v_isShared_1229_ = v_isSharedCheck_1234_;
goto v_resetjp_1227_;
}
else
{
lean_inc(v_a_1226_);
lean_dec(v___x_1225_);
v___x_1228_ = lean_box(0);
v_isShared_1229_ = v_isSharedCheck_1234_;
goto v_resetjp_1227_;
}
v_resetjp_1227_:
{
lean_object* v___x_1230_; lean_object* v___x_1232_; 
v___x_1230_ = lean_int_mul(v_a_1223_, v_a_1226_);
lean_dec(v_a_1226_);
lean_dec(v_a_1223_);
if (v_isShared_1229_ == 0)
{
lean_ctor_set(v___x_1228_, 0, v___x_1230_);
v___x_1232_ = v___x_1228_;
goto v_reusejp_1231_;
}
else
{
lean_object* v_reuseFailAlloc_1233_; 
v_reuseFailAlloc_1233_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v_reuseFailAlloc_1233_, 0, v___x_1230_);
v___x_1232_ = v_reuseFailAlloc_1233_;
goto v_reusejp_1231_;
}
v_reusejp_1231_:
{
return v___x_1232_;
}
}
}
default: 
{
lean_object* v_a_1235_; lean_object* v_a_1236_; lean_object* v_a_1237_; uint8_t v___x_1238_; lean_object* v___x_1239_; uint8_t v_a_1240_; 
v_a_1235_ = lean_ctor_get(v_x_1171_, 0);
lean_inc_ref(v_a_1235_);
v_a_1236_ = lean_ctor_get(v_x_1171_, 1);
lean_inc_ref(v_a_1236_);
v_a_1237_ = lean_ctor_get(v_x_1171_, 2);
lean_inc_ref(v_a_1237_);
lean_dec_ref_known(v_x_1171_, 3);
v___x_1238_ = 1;
lean_inc_ref(v_x_1172_);
v___x_1239_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_evalQuery(v___x_1238_, v_a_1235_, v_x_1172_);
v_a_1240_ = lean_ctor_get_uint8(v___x_1239_, 0);
lean_dec_ref(v___x_1239_);
if (v_a_1240_ == 0)
{
lean_dec_ref(v_a_1236_);
v_x_1171_ = v_a_1237_;
goto _start;
}
else
{
lean_dec_ref(v_a_1237_);
v_x_1171_ = v_a_1236_;
goto _start;
}
}
}
}
else
{
switch(lean_obj_tag(v_x_1171_))
{
case 1:
{
uint8_t v_a_1243_; lean_object* v___x_1245_; uint8_t v_isShared_1246_; uint8_t v_isSharedCheck_1250_; 
lean_dec_ref(v_x_1172_);
v_a_1243_ = lean_ctor_get_uint8(v_x_1171_, 0);
v_isSharedCheck_1250_ = !lean_is_exclusive(v_x_1171_);
if (v_isSharedCheck_1250_ == 0)
{
v___x_1245_ = v_x_1171_;
v_isShared_1246_ = v_isSharedCheck_1250_;
goto v_resetjp_1244_;
}
else
{
lean_dec(v_x_1171_);
v___x_1245_ = lean_box(0);
v_isShared_1246_ = v_isSharedCheck_1250_;
goto v_resetjp_1244_;
}
v_resetjp_1244_:
{
lean_object* v___x_1248_; 
if (v_isShared_1246_ == 0)
{
v___x_1248_ = v___x_1245_;
goto v_reusejp_1247_;
}
else
{
lean_object* v_reuseFailAlloc_1249_; 
v_reuseFailAlloc_1249_ = lean_alloc_ctor(1, 0, 1);
lean_ctor_set_uint8(v_reuseFailAlloc_1249_, 0, v_a_1243_);
v___x_1248_ = v_reuseFailAlloc_1249_;
goto v_reusejp_1247_;
}
v_reusejp_1247_:
{
return v___x_1248_;
}
}
}
case 3:
{
lean_object* v_a_1251_; lean_object* v___x_1252_; lean_object* v___x_1253_; 
v_a_1251_ = lean_ctor_get(v_x_1171_, 0);
lean_inc_ref(v_a_1251_);
lean_dec_ref_known(v_x_1171_, 1);
v___x_1252_ = lean_box(v_x_1170_);
v___x_1253_ = lean_apply_2(v_x_1172_, v_a_1251_, v___x_1252_);
return v___x_1253_;
}
case 8:
{
lean_object* v_a_1254_; lean_object* v___x_1255_; uint8_t v_a_1256_; 
v_a_1254_ = lean_ctor_get(v_x_1171_, 0);
lean_inc_ref(v_a_1254_);
lean_dec_ref_known(v_x_1171_, 1);
v___x_1255_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_evalQuery(v_x_1170_, v_a_1254_, v_x_1172_);
v_a_1256_ = lean_ctor_get_uint8(v___x_1255_, 0);
lean_dec_ref(v___x_1255_);
if (v_a_1256_ == 0)
{
lean_object* v___x_1257_; 
v___x_1257_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_evalExpr___closed__0));
return v___x_1257_;
}
else
{
lean_object* v___x_1258_; 
v___x_1258_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_evalExpr___closed__1));
return v___x_1258_;
}
}
case 9:
{
lean_object* v_a_1259_; lean_object* v_a_1260_; uint8_t v___x_1261_; lean_object* v___x_1262_; lean_object* v_a_1263_; lean_object* v___x_1264_; lean_object* v_a_1265_; uint8_t v___x_1266_; lean_object* v___x_1267_; 
v_a_1259_ = lean_ctor_get(v_x_1171_, 0);
lean_inc_ref(v_a_1259_);
v_a_1260_ = lean_ctor_get(v_x_1171_, 1);
lean_inc_ref(v_a_1260_);
lean_dec_ref_known(v_x_1171_, 2);
v___x_1261_ = 0;
lean_inc_ref(v_x_1172_);
v___x_1262_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_evalQuery(v___x_1261_, v_a_1259_, v_x_1172_);
v_a_1263_ = lean_ctor_get(v___x_1262_, 0);
lean_inc(v_a_1263_);
lean_dec_ref(v___x_1262_);
v___x_1264_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_evalQuery(v___x_1261_, v_a_1260_, v_x_1172_);
v_a_1265_ = lean_ctor_get(v___x_1264_, 0);
lean_inc(v_a_1265_);
lean_dec_ref(v___x_1264_);
v___x_1266_ = lean_int_dec_eq(v_a_1263_, v_a_1265_);
lean_dec(v_a_1265_);
lean_dec(v_a_1263_);
v___x_1267_ = lean_alloc_ctor(1, 0, 1);
lean_ctor_set_uint8(v___x_1267_, 0, v___x_1266_);
return v___x_1267_;
}
case 10:
{
lean_object* v_a_1268_; lean_object* v_a_1269_; lean_object* v___x_1270_; uint8_t v_a_1271_; lean_object* v___x_1272_; uint8_t v_a_1273_; 
v_a_1268_ = lean_ctor_get(v_x_1171_, 0);
lean_inc_ref(v_a_1268_);
v_a_1269_ = lean_ctor_get(v_x_1171_, 1);
lean_inc_ref(v_a_1269_);
lean_dec_ref_known(v_x_1171_, 2);
lean_inc_ref(v_x_1172_);
v___x_1270_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_evalQuery(v_x_1170_, v_a_1268_, v_x_1172_);
v_a_1271_ = lean_ctor_get_uint8(v___x_1270_, 0);
v___x_1272_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_evalQuery(v_x_1170_, v_a_1269_, v_x_1172_);
v_a_1273_ = lean_ctor_get_uint8(v___x_1272_, 0);
if (v_a_1273_ == 0)
{
lean_dec_ref(v___x_1270_);
if (v_a_1271_ == 0)
{
lean_object* v___x_1274_; 
lean_dec_ref(v___x_1272_);
v___x_1274_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_evalExpr___closed__0));
return v___x_1274_;
}
else
{
return v___x_1272_;
}
}
else
{
lean_dec_ref(v___x_1272_);
return v___x_1270_;
}
}
case 11:
{
lean_object* v_a_1275_; lean_object* v_a_1276_; uint8_t v___x_1277_; lean_object* v___x_1278_; lean_object* v_a_1279_; lean_object* v___x_1280_; lean_object* v_a_1281_; uint8_t v___x_1282_; lean_object* v___x_1283_; 
v_a_1275_ = lean_ctor_get(v_x_1171_, 0);
lean_inc_ref(v_a_1275_);
v_a_1276_ = lean_ctor_get(v_x_1171_, 1);
lean_inc_ref(v_a_1276_);
lean_dec_ref_known(v_x_1171_, 2);
v___x_1277_ = 0;
lean_inc_ref(v_x_1172_);
v___x_1278_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_evalQuery(v___x_1277_, v_a_1275_, v_x_1172_);
v_a_1279_ = lean_ctor_get(v___x_1278_, 0);
lean_inc(v_a_1279_);
lean_dec_ref(v___x_1278_);
v___x_1280_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_evalQuery(v___x_1277_, v_a_1276_, v_x_1172_);
v_a_1281_ = lean_ctor_get(v___x_1280_, 0);
lean_inc(v_a_1281_);
lean_dec_ref(v___x_1280_);
v___x_1282_ = lean_int_dec_lt(v_a_1279_, v_a_1281_);
lean_dec(v_a_1281_);
lean_dec(v_a_1279_);
v___x_1283_ = lean_alloc_ctor(1, 0, 1);
lean_ctor_set_uint8(v___x_1283_, 0, v___x_1282_);
return v___x_1283_;
}
case 12:
{
lean_object* v_a_1284_; lean_object* v_a_1285_; uint8_t v___x_1286_; lean_object* v___x_1287_; lean_object* v_a_1288_; lean_object* v___x_1289_; lean_object* v_a_1290_; uint8_t v___x_1291_; lean_object* v___x_1292_; 
v_a_1284_ = lean_ctor_get(v_x_1171_, 0);
lean_inc_ref(v_a_1284_);
v_a_1285_ = lean_ctor_get(v_x_1171_, 1);
lean_inc_ref(v_a_1285_);
lean_dec_ref_known(v_x_1171_, 2);
v___x_1286_ = 0;
lean_inc_ref(v_x_1172_);
v___x_1287_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_evalQuery(v___x_1286_, v_a_1284_, v_x_1172_);
v_a_1288_ = lean_ctor_get(v___x_1287_, 0);
lean_inc(v_a_1288_);
lean_dec_ref(v___x_1287_);
v___x_1289_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_evalQuery(v___x_1286_, v_a_1285_, v_x_1172_);
v_a_1290_ = lean_ctor_get(v___x_1289_, 0);
lean_inc(v_a_1290_);
lean_dec_ref(v___x_1289_);
v___x_1291_ = lean_int_dec_le(v_a_1288_, v_a_1290_);
lean_dec(v_a_1290_);
lean_dec(v_a_1288_);
v___x_1292_ = lean_alloc_ctor(1, 0, 1);
lean_ctor_set_uint8(v___x_1292_, 0, v___x_1291_);
return v___x_1292_;
}
case 13:
{
lean_object* v_a_1293_; lean_object* v_a_1294_; lean_object* v___x_1295_; uint8_t v_a_1296_; 
v_a_1293_ = lean_ctor_get(v_x_1171_, 0);
lean_inc_ref(v_a_1293_);
v_a_1294_ = lean_ctor_get(v_x_1171_, 1);
lean_inc_ref(v_a_1294_);
lean_dec_ref_known(v_x_1171_, 2);
lean_inc_ref(v_x_1172_);
v___x_1295_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_evalQuery(v_x_1170_, v_a_1293_, v_x_1172_);
v_a_1296_ = lean_ctor_get_uint8(v___x_1295_, 0);
if (v_a_1296_ == 0)
{
lean_dec_ref(v_a_1294_);
lean_dec_ref(v_x_1172_);
return v___x_1295_;
}
else
{
lean_dec_ref(v___x_1295_);
v_x_1171_ = v_a_1294_;
goto _start;
}
}
case 14:
{
lean_object* v_a_1298_; lean_object* v_a_1299_; lean_object* v___x_1300_; uint8_t v_a_1301_; 
v_a_1298_ = lean_ctor_get(v_x_1171_, 0);
lean_inc_ref(v_a_1298_);
v_a_1299_ = lean_ctor_get(v_x_1171_, 1);
lean_inc_ref(v_a_1299_);
lean_dec_ref_known(v_x_1171_, 2);
lean_inc_ref(v_x_1172_);
v___x_1300_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_evalQuery(v_x_1170_, v_a_1298_, v_x_1172_);
v_a_1301_ = lean_ctor_get_uint8(v___x_1300_, 0);
if (v_a_1301_ == 0)
{
lean_dec_ref(v___x_1300_);
v_x_1171_ = v_a_1299_;
goto _start;
}
else
{
lean_dec_ref(v_a_1299_);
lean_dec_ref(v_x_1172_);
return v___x_1300_;
}
}
default: 
{
lean_object* v_a_1303_; lean_object* v_a_1304_; lean_object* v_a_1305_; lean_object* v___x_1306_; uint8_t v_a_1307_; 
v_a_1303_ = lean_ctor_get(v_x_1171_, 0);
lean_inc_ref(v_a_1303_);
v_a_1304_ = lean_ctor_get(v_x_1171_, 1);
lean_inc_ref(v_a_1304_);
v_a_1305_ = lean_ctor_get(v_x_1171_, 2);
lean_inc_ref(v_a_1305_);
lean_dec_ref_known(v_x_1171_, 3);
lean_inc_ref(v_x_1172_);
v___x_1306_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_evalQuery(v_x_1170_, v_a_1303_, v_x_1172_);
v_a_1307_ = lean_ctor_get_uint8(v___x_1306_, 0);
lean_dec_ref(v___x_1306_);
if (v_a_1307_ == 0)
{
lean_dec_ref(v_a_1304_);
v_x_1171_ = v_a_1305_;
goto _start;
}
else
{
lean_dec_ref(v_a_1305_);
v_x_1171_ = v_a_1304_;
goto _start;
}
}
}
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_evalQuery___boxed(lean_object* v_x_1310_, lean_object* v_x_1311_, lean_object* v_x_1312_){
_start:
{
uint8_t v_x_915__boxed_1313_; lean_object* v_res_1314_; 
v_x_915__boxed_1313_ = lean_unbox(v_x_1310_);
v_res_1314_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_evalQuery(v_x_915__boxed_1313_, v_x_1311_, v_x_1312_);
return v_res_1314_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SourceQuerySemantics_0__LLMLang_SourceQuerySemantics_asInt_match__1_splitter___redArg(lean_object* v_x_1315_, lean_object* v_h__1_1316_){
_start:
{
lean_object* v_a_1317_; lean_object* v___x_1318_; 
v_a_1317_ = lean_ctor_get(v_x_1315_, 0);
lean_inc(v_a_1317_);
lean_dec_ref(v_x_1315_);
v___x_1318_ = lean_apply_1(v_h__1_1316_, v_a_1317_);
return v___x_1318_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SourceQuerySemantics_0__LLMLang_SourceQuerySemantics_asInt_match__1_splitter(lean_object* v_motive_1319_, lean_object* v_x_1320_, lean_object* v_h__1_1321_){
_start:
{
lean_object* v_a_1322_; lean_object* v___x_1323_; 
v_a_1322_ = lean_ctor_get(v_x_1320_, 0);
lean_inc(v_a_1322_);
lean_dec_ref(v_x_1320_);
v___x_1323_ = lean_apply_1(v_h__1_1321_, v_a_1322_);
return v___x_1323_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SourceQuerySemantics_0__LLMLang_SourceQuerySemantics_asBool_match__1_splitter___redArg(lean_object* v_x_1324_, lean_object* v_h__1_1325_){
_start:
{
uint8_t v_a_1326_; lean_object* v___x_1327_; lean_object* v___x_1328_; 
v_a_1326_ = lean_ctor_get_uint8(v_x_1324_, 0);
v___x_1327_ = lean_box(v_a_1326_);
v___x_1328_ = lean_apply_1(v_h__1_1325_, v___x_1327_);
return v___x_1328_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SourceQuerySemantics_0__LLMLang_SourceQuerySemantics_asBool_match__1_splitter___redArg___boxed(lean_object* v_x_1329_, lean_object* v_h__1_1330_){
_start:
{
lean_object* v_res_1331_; 
v_res_1331_ = lp_llmlangLogosBinding___private_SourceQuerySemantics_0__LLMLang_SourceQuerySemantics_asBool_match__1_splitter___redArg(v_x_1329_, v_h__1_1330_);
lean_dec_ref(v_x_1329_);
return v_res_1331_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SourceQuerySemantics_0__LLMLang_SourceQuerySemantics_asBool_match__1_splitter(lean_object* v_motive_1332_, lean_object* v_x_1333_, lean_object* v_h__1_1334_){
_start:
{
uint8_t v_a_1335_; lean_object* v___x_1336_; lean_object* v___x_1337_; 
v_a_1335_ = lean_ctor_get_uint8(v_x_1333_, 0);
v___x_1336_ = lean_box(v_a_1335_);
v___x_1337_ = lean_apply_1(v_h__1_1334_, v___x_1336_);
return v___x_1337_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SourceQuerySemantics_0__LLMLang_SourceQuerySemantics_asBool_match__1_splitter___boxed(lean_object* v_motive_1338_, lean_object* v_x_1339_, lean_object* v_h__1_1340_){
_start:
{
lean_object* v_res_1341_; 
v_res_1341_ = lp_llmlangLogosBinding___private_SourceQuerySemantics_0__LLMLang_SourceQuerySemantics_asBool_match__1_splitter(v_motive_1338_, v_x_1339_, v_h__1_1340_);
lean_dec_ref(v_x_1339_);
return v_res_1341_;
}
}
lean_object* initialize_Init(uint8_t builtin);
lean_object* initialize_Init(uint8_t builtin);
void lean_initialize_runtime_module();
static bool _G_initialized = false;
LEAN_EXPORT lean_object* initialize_llmlangLogosBinding_SourceQuerySemantics(uint8_t builtin) {
lean_object * res;
if (_G_initialized) return lean_io_result_mk_ok(lean_box(0));
_G_initialized = true;
lean_initialize_runtime_module();
res = initialize_Init(builtin);
if (lean_io_result_is_error(res)) return res;
lean_dec_ref(res);
res = initialize_Init(builtin);
if (lean_io_result_is_error(res)) return res;
lean_dec_ref(res);
return lean_io_result_mk_ok(lean_box(0));
}
#ifdef __cplusplus
}
#endif
