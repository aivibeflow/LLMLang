// Lean compiler output
// Module: QfLiaQuery
// Imports: public import Init public meta import Init public import SourceSyntax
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
lean_object* l_List_lengthTR___redArg(lean_object*);
uint8_t lean_nat_dec_le(lean_object*, lean_object*);
lean_object* l_List_appendTR___redArg(lean_object*, lean_object*);
uint8_t lean_string_dec_eq(lean_object*, lean_object*);
uint8_t lean_nat_dec_eq(lean_object*, lean_object*);
lean_object* lean_nat_to_int(lean_object*);
lean_object* l_String_quote(lean_object*);
lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_instReprExprSort_repr(uint8_t, lean_object*);
lean_object* lean_string_length(lean_object*);
LEAN_EXPORT uint8_t lp_llmlangLogosBinding_LLMLang_LogosBinding_instDecidableEqWireDeclaration_decEq(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_instDecidableEqWireDeclaration_decEq___boxed(lean_object*, lean_object*);
LEAN_EXPORT uint8_t lp_llmlangLogosBinding_LLMLang_LogosBinding_instDecidableEqWireDeclaration(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_instDecidableEqWireDeclaration___boxed(lean_object*, lean_object*);
static const lean_string_object lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprWireDeclaration_repr___redArg___closed__0_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 3, .m_capacity = 3, .m_length = 2, .m_data = "{ "};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprWireDeclaration_repr___redArg___closed__0 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprWireDeclaration_repr___redArg___closed__0_value;
static const lean_string_object lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprWireDeclaration_repr___redArg___closed__1_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 5, .m_capacity = 5, .m_length = 4, .m_data = "name"};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprWireDeclaration_repr___redArg___closed__1 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprWireDeclaration_repr___redArg___closed__1_value;
static const lean_ctor_object lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprWireDeclaration_repr___redArg___closed__2_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 3}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprWireDeclaration_repr___redArg___closed__1_value)}};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprWireDeclaration_repr___redArg___closed__2 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprWireDeclaration_repr___redArg___closed__2_value;
static const lean_ctor_object lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprWireDeclaration_repr___redArg___closed__3_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*2 + 0, .m_other = 2, .m_tag = 5}, .m_objs = {((lean_object*)(((size_t)(0) << 1) | 1)),((lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprWireDeclaration_repr___redArg___closed__2_value)}};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprWireDeclaration_repr___redArg___closed__3 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprWireDeclaration_repr___redArg___closed__3_value;
static const lean_string_object lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprWireDeclaration_repr___redArg___closed__4_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 5, .m_capacity = 5, .m_length = 4, .m_data = " := "};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprWireDeclaration_repr___redArg___closed__4 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprWireDeclaration_repr___redArg___closed__4_value;
static const lean_ctor_object lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprWireDeclaration_repr___redArg___closed__5_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 3}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprWireDeclaration_repr___redArg___closed__4_value)}};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprWireDeclaration_repr___redArg___closed__5 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprWireDeclaration_repr___redArg___closed__5_value;
static const lean_ctor_object lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprWireDeclaration_repr___redArg___closed__6_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*2 + 0, .m_other = 2, .m_tag = 5}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprWireDeclaration_repr___redArg___closed__3_value),((lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprWireDeclaration_repr___redArg___closed__5_value)}};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprWireDeclaration_repr___redArg___closed__6 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprWireDeclaration_repr___redArg___closed__6_value;
static lean_once_cell_t lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprWireDeclaration_repr___redArg___closed__7_once = LEAN_ONCE_CELL_INITIALIZER;
static lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprWireDeclaration_repr___redArg___closed__7;
static const lean_string_object lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprWireDeclaration_repr___redArg___closed__8_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 2, .m_capacity = 2, .m_length = 1, .m_data = ","};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprWireDeclaration_repr___redArg___closed__8 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprWireDeclaration_repr___redArg___closed__8_value;
static const lean_ctor_object lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprWireDeclaration_repr___redArg___closed__9_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 3}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprWireDeclaration_repr___redArg___closed__8_value)}};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprWireDeclaration_repr___redArg___closed__9 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprWireDeclaration_repr___redArg___closed__9_value;
static const lean_string_object lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprWireDeclaration_repr___redArg___closed__10_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 5, .m_capacity = 5, .m_length = 4, .m_data = "sort"};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprWireDeclaration_repr___redArg___closed__10 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprWireDeclaration_repr___redArg___closed__10_value;
static const lean_ctor_object lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprWireDeclaration_repr___redArg___closed__11_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 3}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprWireDeclaration_repr___redArg___closed__10_value)}};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprWireDeclaration_repr___redArg___closed__11 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprWireDeclaration_repr___redArg___closed__11_value;
static const lean_string_object lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprWireDeclaration_repr___redArg___closed__12_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 3, .m_capacity = 3, .m_length = 2, .m_data = " }"};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprWireDeclaration_repr___redArg___closed__12 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprWireDeclaration_repr___redArg___closed__12_value;
static lean_once_cell_t lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprWireDeclaration_repr___redArg___closed__13_once = LEAN_ONCE_CELL_INITIALIZER;
static lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprWireDeclaration_repr___redArg___closed__13;
static lean_once_cell_t lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprWireDeclaration_repr___redArg___closed__14_once = LEAN_ONCE_CELL_INITIALIZER;
static lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprWireDeclaration_repr___redArg___closed__14;
static const lean_ctor_object lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprWireDeclaration_repr___redArg___closed__15_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 3}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprWireDeclaration_repr___redArg___closed__0_value)}};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprWireDeclaration_repr___redArg___closed__15 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprWireDeclaration_repr___redArg___closed__15_value;
static const lean_ctor_object lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprWireDeclaration_repr___redArg___closed__16_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 3}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprWireDeclaration_repr___redArg___closed__12_value)}};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprWireDeclaration_repr___redArg___closed__16 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprWireDeclaration_repr___redArg___closed__16_value;
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprWireDeclaration_repr___redArg(lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprWireDeclaration_repr(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprWireDeclaration_repr___boxed(lean_object*, lean_object*);
static const lean_closure_object lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprWireDeclaration___closed__0_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_closure_object) + sizeof(void*)*0, .m_other = 0, .m_tag = 245}, .m_fun = (void*)lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprWireDeclaration_repr___boxed, .m_arity = 2, .m_num_fixed = 0, .m_objs = {} };
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprWireDeclaration___closed__0 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprWireDeclaration___closed__0_value;
LEAN_EXPORT const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprWireDeclaration = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprWireDeclaration___closed__0_value;
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_ctorIdx___impl___redArg(lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_ctorIdx___impl___redArg___boxed(lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_ctorIdx___impl(uint8_t, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_ctorIdx___impl___boxed(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_ctorElim___redArg(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_ctorElim(lean_object*, lean_object*, uint8_t, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_ctorElim___boxed(lean_object*, lean_object*, lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_intLit_elim___redArg(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_intLit_elim(lean_object*, uint8_t, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_intLit_elim___boxed(lean_object*, lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_boolLit_elim___redArg(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_boolLit_elim(lean_object*, uint8_t, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_boolLit_elim___boxed(lean_object*, lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_intSymbol_elim___redArg(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_intSymbol_elim(lean_object*, uint8_t, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_intSymbol_elim___boxed(lean_object*, lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_boolSymbol_elim___redArg(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_boolSymbol_elim(lean_object*, uint8_t, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_boolSymbol_elim___boxed(lean_object*, lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_not_elim___redArg(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_not_elim(lean_object*, uint8_t, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_not_elim___boxed(lean_object*, lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_neg_elim___redArg(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_neg_elim(lean_object*, uint8_t, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_neg_elim___boxed(lean_object*, lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_add_elim___redArg(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_add_elim(lean_object*, uint8_t, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_add_elim___boxed(lean_object*, lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_sub_elim___redArg(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_sub_elim(lean_object*, uint8_t, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_sub_elim___boxed(lean_object*, lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_mul_elim___redArg(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_mul_elim(lean_object*, uint8_t, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_mul_elim___boxed(lean_object*, lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_eqInt_elim___redArg(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_eqInt_elim(lean_object*, uint8_t, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_eqInt_elim___boxed(lean_object*, lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_eqBool_elim___redArg(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_eqBool_elim(lean_object*, uint8_t, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_eqBool_elim___boxed(lean_object*, lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_lt_elim___redArg(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_lt_elim(lean_object*, uint8_t, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_lt_elim___boxed(lean_object*, lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_le_elim___redArg(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_le_elim(lean_object*, uint8_t, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_le_elim___boxed(lean_object*, lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_and_elim___redArg(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_and_elim(lean_object*, uint8_t, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_and_elim___boxed(lean_object*, lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_or_elim___redArg(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_or_elim(lean_object*, uint8_t, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_or_elim___boxed(lean_object*, lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_iteInt_elim___redArg(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_iteInt_elim(lean_object*, uint8_t, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_iteInt_elim___boxed(lean_object*, lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_iteBool_elim___redArg(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_iteBool_elim(lean_object*, uint8_t, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_iteBool_elim___boxed(lean_object*, lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT uint8_t lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_isIntLiteral(lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_isIntLiteral___boxed(lean_object*);
LEAN_EXPORT uint8_t lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_isQfLia___redArg(lean_object*);
LEAN_EXPORT uint8_t lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_allQfLia(lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_allQfLia___boxed(lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_isQfLia___redArg___boxed(lean_object*);
LEAN_EXPORT uint8_t lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_isQfLia(uint8_t, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_isQfLia___boxed(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_symbols___redArg(lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_symbolsList(lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_symbolsList___boxed(lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_symbols___redArg___boxed(lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_symbols(uint8_t, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_symbols___boxed(lean_object*, lean_object*);
LEAN_EXPORT uint8_t lp_llmlangLogosBinding_LLMLang_LogosBinding_instDecidableEqWireDeclaration_decEq(lean_object* v_x_1_, lean_object* v_x_2_){
_start:
{
lean_object* v_name_3_; uint8_t v_sort_4_; lean_object* v_name_5_; uint8_t v_sort_6_; uint8_t v___x_7_; 
v_name_3_ = lean_ctor_get(v_x_1_, 0);
v_sort_4_ = lean_ctor_get_uint8(v_x_1_, sizeof(void*)*1);
v_name_5_ = lean_ctor_get(v_x_2_, 0);
v_sort_6_ = lean_ctor_get_uint8(v_x_2_, sizeof(void*)*1);
v___x_7_ = lean_string_dec_eq(v_name_3_, v_name_5_);
if (v___x_7_ == 0)
{
return v___x_7_;
}
else
{
lean_object* v___x_8_; lean_object* v___x_9_; lean_object* v___x_10_; lean_object* v___x_11_; uint8_t v___x_12_; 
v___x_8_ = lean_box(v_sort_4_);
v___x_9_ = lean_obj_tag_nat(v___x_8_);
lean_dec(v___x_8_);
v___x_10_ = lean_box(v_sort_6_);
v___x_11_ = lean_obj_tag_nat(v___x_10_);
lean_dec(v___x_10_);
v___x_12_ = lean_nat_dec_eq(v___x_9_, v___x_11_);
return v___x_12_;
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_instDecidableEqWireDeclaration_decEq___boxed(lean_object* v_x_13_, lean_object* v_x_14_){
_start:
{
uint8_t v_res_15_; lean_object* v_r_16_; 
v_res_15_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_instDecidableEqWireDeclaration_decEq(v_x_13_, v_x_14_);
lean_dec_ref(v_x_14_);
lean_dec_ref(v_x_13_);
v_r_16_ = lean_box(v_res_15_);
return v_r_16_;
}
}
LEAN_EXPORT uint8_t lp_llmlangLogosBinding_LLMLang_LogosBinding_instDecidableEqWireDeclaration(lean_object* v_x_17_, lean_object* v_x_18_){
_start:
{
uint8_t v___x_19_; 
v___x_19_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_instDecidableEqWireDeclaration_decEq(v_x_17_, v_x_18_);
return v___x_19_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_instDecidableEqWireDeclaration___boxed(lean_object* v_x_20_, lean_object* v_x_21_){
_start:
{
uint8_t v_res_22_; lean_object* v_r_23_; 
v_res_22_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_instDecidableEqWireDeclaration(v_x_20_, v_x_21_);
lean_dec_ref(v_x_21_);
lean_dec_ref(v_x_20_);
v_r_23_ = lean_box(v_res_22_);
return v_r_23_;
}
}
static lean_object* _init_lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprWireDeclaration_repr___redArg___closed__7(void){
_start:
{
lean_object* v___x_37_; lean_object* v___x_38_; 
v___x_37_ = lean_unsigned_to_nat(8u);
v___x_38_ = lean_nat_to_int(v___x_37_);
return v___x_38_;
}
}
static lean_object* _init_lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprWireDeclaration_repr___redArg___closed__13(void){
_start:
{
lean_object* v___x_46_; lean_object* v___x_47_; 
v___x_46_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprWireDeclaration_repr___redArg___closed__0));
v___x_47_ = lean_string_length(v___x_46_);
return v___x_47_;
}
}
static lean_object* _init_lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprWireDeclaration_repr___redArg___closed__14(void){
_start:
{
lean_object* v___x_48_; lean_object* v___x_49_; 
v___x_48_ = lean_obj_once(&lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprWireDeclaration_repr___redArg___closed__13, &lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprWireDeclaration_repr___redArg___closed__13_once, _init_lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprWireDeclaration_repr___redArg___closed__13);
v___x_49_ = lean_nat_to_int(v___x_48_);
return v___x_49_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprWireDeclaration_repr___redArg(lean_object* v_x_54_){
_start:
{
lean_object* v_name_55_; uint8_t v_sort_56_; lean_object* v___x_58_; uint8_t v_isShared_59_; uint8_t v_isSharedCheck_90_; 
v_name_55_ = lean_ctor_get(v_x_54_, 0);
v_sort_56_ = lean_ctor_get_uint8(v_x_54_, sizeof(void*)*1);
v_isSharedCheck_90_ = !lean_is_exclusive(v_x_54_);
if (v_isSharedCheck_90_ == 0)
{
v___x_58_ = v_x_54_;
v_isShared_59_ = v_isSharedCheck_90_;
goto v_resetjp_57_;
}
else
{
lean_inc(v_name_55_);
lean_dec(v_x_54_);
v___x_58_ = lean_box(0);
v_isShared_59_ = v_isSharedCheck_90_;
goto v_resetjp_57_;
}
v_resetjp_57_:
{
lean_object* v___x_60_; lean_object* v___x_61_; lean_object* v___x_62_; lean_object* v___x_63_; lean_object* v___x_64_; lean_object* v___x_65_; uint8_t v___x_66_; lean_object* v___x_68_; 
v___x_60_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprWireDeclaration_repr___redArg___closed__5));
v___x_61_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprWireDeclaration_repr___redArg___closed__6));
v___x_62_ = lean_obj_once(&lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprWireDeclaration_repr___redArg___closed__7, &lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprWireDeclaration_repr___redArg___closed__7_once, _init_lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprWireDeclaration_repr___redArg___closed__7);
v___x_63_ = l_String_quote(v_name_55_);
v___x_64_ = lean_alloc_ctor(3, 1, 0);
lean_ctor_set(v___x_64_, 0, v___x_63_);
v___x_65_ = lean_alloc_ctor(4, 2, 0);
lean_ctor_set(v___x_65_, 0, v___x_62_);
lean_ctor_set(v___x_65_, 1, v___x_64_);
v___x_66_ = 0;
if (v_isShared_59_ == 0)
{
lean_ctor_set_tag(v___x_58_, 6);
lean_ctor_set(v___x_58_, 0, v___x_65_);
v___x_68_ = v___x_58_;
goto v_reusejp_67_;
}
else
{
lean_object* v_reuseFailAlloc_89_; 
v_reuseFailAlloc_89_ = lean_alloc_ctor(6, 1, 1);
lean_ctor_set(v_reuseFailAlloc_89_, 0, v___x_65_);
v___x_68_ = v_reuseFailAlloc_89_;
goto v_reusejp_67_;
}
v_reusejp_67_:
{
lean_object* v___x_69_; lean_object* v___x_70_; lean_object* v___x_71_; lean_object* v___x_72_; lean_object* v___x_73_; lean_object* v___x_74_; lean_object* v___x_75_; lean_object* v___x_76_; lean_object* v___x_77_; lean_object* v___x_78_; lean_object* v___x_79_; lean_object* v___x_80_; lean_object* v___x_81_; lean_object* v___x_82_; lean_object* v___x_83_; lean_object* v___x_84_; lean_object* v___x_85_; lean_object* v___x_86_; lean_object* v___x_87_; lean_object* v___x_88_; 
lean_ctor_set_uint8(v___x_68_, sizeof(void*)*1, v___x_66_);
v___x_69_ = lean_alloc_ctor(5, 2, 0);
lean_ctor_set(v___x_69_, 0, v___x_61_);
lean_ctor_set(v___x_69_, 1, v___x_68_);
v___x_70_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprWireDeclaration_repr___redArg___closed__9));
v___x_71_ = lean_alloc_ctor(5, 2, 0);
lean_ctor_set(v___x_71_, 0, v___x_69_);
lean_ctor_set(v___x_71_, 1, v___x_70_);
v___x_72_ = lean_box(1);
v___x_73_ = lean_alloc_ctor(5, 2, 0);
lean_ctor_set(v___x_73_, 0, v___x_71_);
lean_ctor_set(v___x_73_, 1, v___x_72_);
v___x_74_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprWireDeclaration_repr___redArg___closed__11));
v___x_75_ = lean_alloc_ctor(5, 2, 0);
lean_ctor_set(v___x_75_, 0, v___x_73_);
lean_ctor_set(v___x_75_, 1, v___x_74_);
v___x_76_ = lean_alloc_ctor(5, 2, 0);
lean_ctor_set(v___x_76_, 0, v___x_75_);
lean_ctor_set(v___x_76_, 1, v___x_60_);
v___x_77_ = lean_unsigned_to_nat(0u);
v___x_78_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_instReprExprSort_repr(v_sort_56_, v___x_77_);
v___x_79_ = lean_alloc_ctor(4, 2, 0);
lean_ctor_set(v___x_79_, 0, v___x_62_);
lean_ctor_set(v___x_79_, 1, v___x_78_);
v___x_80_ = lean_alloc_ctor(6, 1, 1);
lean_ctor_set(v___x_80_, 0, v___x_79_);
lean_ctor_set_uint8(v___x_80_, sizeof(void*)*1, v___x_66_);
v___x_81_ = lean_alloc_ctor(5, 2, 0);
lean_ctor_set(v___x_81_, 0, v___x_76_);
lean_ctor_set(v___x_81_, 1, v___x_80_);
v___x_82_ = lean_obj_once(&lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprWireDeclaration_repr___redArg___closed__14, &lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprWireDeclaration_repr___redArg___closed__14_once, _init_lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprWireDeclaration_repr___redArg___closed__14);
v___x_83_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprWireDeclaration_repr___redArg___closed__15));
v___x_84_ = lean_alloc_ctor(5, 2, 0);
lean_ctor_set(v___x_84_, 0, v___x_83_);
lean_ctor_set(v___x_84_, 1, v___x_81_);
v___x_85_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprWireDeclaration_repr___redArg___closed__16));
v___x_86_ = lean_alloc_ctor(5, 2, 0);
lean_ctor_set(v___x_86_, 0, v___x_84_);
lean_ctor_set(v___x_86_, 1, v___x_85_);
v___x_87_ = lean_alloc_ctor(4, 2, 0);
lean_ctor_set(v___x_87_, 0, v___x_82_);
lean_ctor_set(v___x_87_, 1, v___x_86_);
v___x_88_ = lean_alloc_ctor(6, 1, 1);
lean_ctor_set(v___x_88_, 0, v___x_87_);
lean_ctor_set_uint8(v___x_88_, sizeof(void*)*1, v___x_66_);
return v___x_88_;
}
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprWireDeclaration_repr(lean_object* v_x_91_, lean_object* v_prec_92_){
_start:
{
lean_object* v___x_93_; 
v___x_93_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprWireDeclaration_repr___redArg(v_x_91_);
return v___x_93_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprWireDeclaration_repr___boxed(lean_object* v_x_94_, lean_object* v_prec_95_){
_start:
{
lean_object* v_res_96_; 
v_res_96_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprWireDeclaration_repr(v_x_94_, v_prec_95_);
lean_dec(v_prec_95_);
return v_res_96_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_ctorIdx___impl___redArg(lean_object* v_x_99_){
_start:
{
lean_object* v___x_100_; 
v___x_100_ = lean_obj_tag_nat(v_x_99_);
return v___x_100_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_ctorIdx___impl___redArg___boxed(lean_object* v_x_101_){
_start:
{
lean_object* v_res_102_; 
v_res_102_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_ctorIdx___impl___redArg(v_x_101_);
lean_dec_ref(v_x_101_);
return v_res_102_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_ctorIdx___impl(uint8_t v_a_103_, lean_object* v_x_104_){
_start:
{
lean_object* v___x_105_; 
v___x_105_ = lean_obj_tag_nat(v_x_104_);
return v___x_105_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_ctorIdx___impl___boxed(lean_object* v_a_106_, lean_object* v_x_107_){
_start:
{
uint8_t v_a_14__boxed_108_; lean_object* v_res_109_; 
v_a_14__boxed_108_ = lean_unbox(v_a_106_);
v_res_109_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_ctorIdx___impl(v_a_14__boxed_108_, v_x_107_);
lean_dec_ref(v_x_107_);
return v_res_109_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_ctorElim___redArg(lean_object* v_t_110_, lean_object* v_k_111_){
_start:
{
switch(lean_obj_tag(v_t_110_))
{
case 0:
{
lean_object* v_a_112_; lean_object* v___x_113_; 
v_a_112_ = lean_ctor_get(v_t_110_, 0);
lean_inc(v_a_112_);
lean_dec_ref_known(v_t_110_, 1);
v___x_113_ = lean_apply_1(v_k_111_, v_a_112_);
return v___x_113_;
}
case 1:
{
uint8_t v_a_114_; lean_object* v___x_115_; lean_object* v___x_116_; 
v_a_114_ = lean_ctor_get_uint8(v_t_110_, 0);
lean_dec_ref_known(v_t_110_, 0);
v___x_115_ = lean_box(v_a_114_);
v___x_116_ = lean_apply_1(v_k_111_, v___x_115_);
return v___x_116_;
}
case 2:
{
lean_object* v_a_117_; lean_object* v___x_118_; 
v_a_117_ = lean_ctor_get(v_t_110_, 0);
lean_inc_ref(v_a_117_);
lean_dec_ref_known(v_t_110_, 1);
v___x_118_ = lean_apply_1(v_k_111_, v_a_117_);
return v___x_118_;
}
case 3:
{
lean_object* v_a_119_; lean_object* v___x_120_; 
v_a_119_ = lean_ctor_get(v_t_110_, 0);
lean_inc_ref(v_a_119_);
lean_dec_ref_known(v_t_110_, 1);
v___x_120_ = lean_apply_1(v_k_111_, v_a_119_);
return v___x_120_;
}
case 4:
{
lean_object* v_a_121_; lean_object* v___x_122_; 
v_a_121_ = lean_ctor_get(v_t_110_, 0);
lean_inc_ref(v_a_121_);
lean_dec_ref_known(v_t_110_, 1);
v___x_122_ = lean_apply_1(v_k_111_, v_a_121_);
return v___x_122_;
}
case 5:
{
lean_object* v_a_123_; lean_object* v___x_124_; 
v_a_123_ = lean_ctor_get(v_t_110_, 0);
lean_inc_ref(v_a_123_);
lean_dec_ref_known(v_t_110_, 1);
v___x_124_ = lean_apply_1(v_k_111_, v_a_123_);
return v___x_124_;
}
case 13:
{
lean_object* v_a_125_; lean_object* v___x_126_; 
v_a_125_ = lean_ctor_get(v_t_110_, 0);
lean_inc(v_a_125_);
lean_dec_ref_known(v_t_110_, 1);
v___x_126_ = lean_apply_1(v_k_111_, v_a_125_);
return v___x_126_;
}
case 14:
{
lean_object* v_a_127_; lean_object* v___x_128_; 
v_a_127_ = lean_ctor_get(v_t_110_, 0);
lean_inc(v_a_127_);
lean_dec_ref_known(v_t_110_, 1);
v___x_128_ = lean_apply_1(v_k_111_, v_a_127_);
return v___x_128_;
}
case 15:
{
lean_object* v_a_129_; lean_object* v_a_130_; lean_object* v_a_131_; lean_object* v___x_132_; 
v_a_129_ = lean_ctor_get(v_t_110_, 0);
lean_inc_ref(v_a_129_);
v_a_130_ = lean_ctor_get(v_t_110_, 1);
lean_inc_ref(v_a_130_);
v_a_131_ = lean_ctor_get(v_t_110_, 2);
lean_inc_ref(v_a_131_);
lean_dec_ref_known(v_t_110_, 3);
v___x_132_ = lean_apply_3(v_k_111_, v_a_129_, v_a_130_, v_a_131_);
return v___x_132_;
}
case 16:
{
lean_object* v_a_133_; lean_object* v_a_134_; lean_object* v_a_135_; lean_object* v___x_136_; 
v_a_133_ = lean_ctor_get(v_t_110_, 0);
lean_inc_ref(v_a_133_);
v_a_134_ = lean_ctor_get(v_t_110_, 1);
lean_inc_ref(v_a_134_);
v_a_135_ = lean_ctor_get(v_t_110_, 2);
lean_inc_ref(v_a_135_);
lean_dec_ref_known(v_t_110_, 3);
v___x_136_ = lean_apply_3(v_k_111_, v_a_133_, v_a_134_, v_a_135_);
return v___x_136_;
}
default: 
{
lean_object* v_a_137_; lean_object* v_a_138_; lean_object* v___x_139_; 
v_a_137_ = lean_ctor_get(v_t_110_, 0);
lean_inc_ref(v_a_137_);
v_a_138_ = lean_ctor_get(v_t_110_, 1);
lean_inc_ref(v_a_138_);
lean_dec_ref(v_t_110_);
v___x_139_ = lean_apply_2(v_k_111_, v_a_137_, v_a_138_);
return v___x_139_;
}
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_ctorElim(lean_object* v_motive__1_140_, lean_object* v_ctorIdx_141_, uint8_t v_a_142_, lean_object* v_t_143_, lean_object* v_h_144_, lean_object* v_k_145_){
_start:
{
lean_object* v___x_146_; 
v___x_146_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_ctorElim___redArg(v_t_143_, v_k_145_);
return v___x_146_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_ctorElim___boxed(lean_object* v_motive__1_147_, lean_object* v_ctorIdx_148_, lean_object* v_a_149_, lean_object* v_t_150_, lean_object* v_h_151_, lean_object* v_k_152_){
_start:
{
uint8_t v_a_142__boxed_153_; lean_object* v_res_154_; 
v_a_142__boxed_153_ = lean_unbox(v_a_149_);
v_res_154_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_ctorElim(v_motive__1_147_, v_ctorIdx_148_, v_a_142__boxed_153_, v_t_150_, v_h_151_, v_k_152_);
lean_dec(v_ctorIdx_148_);
return v_res_154_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_intLit_elim___redArg(lean_object* v_t_155_, lean_object* v_intLit_156_){
_start:
{
lean_object* v___x_157_; 
v___x_157_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_ctorElim___redArg(v_t_155_, v_intLit_156_);
return v___x_157_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_intLit_elim(lean_object* v_motive__1_158_, uint8_t v_a_159_, lean_object* v_t_160_, lean_object* v_h_161_, lean_object* v_intLit_162_){
_start:
{
lean_object* v___x_163_; 
v___x_163_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_ctorElim___redArg(v_t_160_, v_intLit_162_);
return v___x_163_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_intLit_elim___boxed(lean_object* v_motive__1_164_, lean_object* v_a_165_, lean_object* v_t_166_, lean_object* v_h_167_, lean_object* v_intLit_168_){
_start:
{
uint8_t v_a_12__boxed_169_; lean_object* v_res_170_; 
v_a_12__boxed_169_ = lean_unbox(v_a_165_);
v_res_170_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_intLit_elim(v_motive__1_164_, v_a_12__boxed_169_, v_t_166_, v_h_167_, v_intLit_168_);
return v_res_170_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_boolLit_elim___redArg(lean_object* v_t_171_, lean_object* v_boolLit_172_){
_start:
{
lean_object* v___x_173_; 
v___x_173_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_ctorElim___redArg(v_t_171_, v_boolLit_172_);
return v___x_173_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_boolLit_elim(lean_object* v_motive__1_174_, uint8_t v_a_175_, lean_object* v_t_176_, lean_object* v_h_177_, lean_object* v_boolLit_178_){
_start:
{
lean_object* v___x_179_; 
v___x_179_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_ctorElim___redArg(v_t_176_, v_boolLit_178_);
return v___x_179_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_boolLit_elim___boxed(lean_object* v_motive__1_180_, lean_object* v_a_181_, lean_object* v_t_182_, lean_object* v_h_183_, lean_object* v_boolLit_184_){
_start:
{
uint8_t v_a_12__boxed_185_; lean_object* v_res_186_; 
v_a_12__boxed_185_ = lean_unbox(v_a_181_);
v_res_186_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_boolLit_elim(v_motive__1_180_, v_a_12__boxed_185_, v_t_182_, v_h_183_, v_boolLit_184_);
return v_res_186_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_intSymbol_elim___redArg(lean_object* v_t_187_, lean_object* v_intSymbol_188_){
_start:
{
lean_object* v___x_189_; 
v___x_189_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_ctorElim___redArg(v_t_187_, v_intSymbol_188_);
return v___x_189_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_intSymbol_elim(lean_object* v_motive__1_190_, uint8_t v_a_191_, lean_object* v_t_192_, lean_object* v_h_193_, lean_object* v_intSymbol_194_){
_start:
{
lean_object* v___x_195_; 
v___x_195_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_ctorElim___redArg(v_t_192_, v_intSymbol_194_);
return v___x_195_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_intSymbol_elim___boxed(lean_object* v_motive__1_196_, lean_object* v_a_197_, lean_object* v_t_198_, lean_object* v_h_199_, lean_object* v_intSymbol_200_){
_start:
{
uint8_t v_a_12__boxed_201_; lean_object* v_res_202_; 
v_a_12__boxed_201_ = lean_unbox(v_a_197_);
v_res_202_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_intSymbol_elim(v_motive__1_196_, v_a_12__boxed_201_, v_t_198_, v_h_199_, v_intSymbol_200_);
return v_res_202_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_boolSymbol_elim___redArg(lean_object* v_t_203_, lean_object* v_boolSymbol_204_){
_start:
{
lean_object* v___x_205_; 
v___x_205_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_ctorElim___redArg(v_t_203_, v_boolSymbol_204_);
return v___x_205_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_boolSymbol_elim(lean_object* v_motive__1_206_, uint8_t v_a_207_, lean_object* v_t_208_, lean_object* v_h_209_, lean_object* v_boolSymbol_210_){
_start:
{
lean_object* v___x_211_; 
v___x_211_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_ctorElim___redArg(v_t_208_, v_boolSymbol_210_);
return v___x_211_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_boolSymbol_elim___boxed(lean_object* v_motive__1_212_, lean_object* v_a_213_, lean_object* v_t_214_, lean_object* v_h_215_, lean_object* v_boolSymbol_216_){
_start:
{
uint8_t v_a_12__boxed_217_; lean_object* v_res_218_; 
v_a_12__boxed_217_ = lean_unbox(v_a_213_);
v_res_218_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_boolSymbol_elim(v_motive__1_212_, v_a_12__boxed_217_, v_t_214_, v_h_215_, v_boolSymbol_216_);
return v_res_218_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_not_elim___redArg(lean_object* v_t_219_, lean_object* v_not_220_){
_start:
{
lean_object* v___x_221_; 
v___x_221_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_ctorElim___redArg(v_t_219_, v_not_220_);
return v___x_221_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_not_elim(lean_object* v_motive__1_222_, uint8_t v_a_223_, lean_object* v_t_224_, lean_object* v_h_225_, lean_object* v_not_226_){
_start:
{
lean_object* v___x_227_; 
v___x_227_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_ctorElim___redArg(v_t_224_, v_not_226_);
return v___x_227_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_not_elim___boxed(lean_object* v_motive__1_228_, lean_object* v_a_229_, lean_object* v_t_230_, lean_object* v_h_231_, lean_object* v_not_232_){
_start:
{
uint8_t v_a_12__boxed_233_; lean_object* v_res_234_; 
v_a_12__boxed_233_ = lean_unbox(v_a_229_);
v_res_234_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_not_elim(v_motive__1_228_, v_a_12__boxed_233_, v_t_230_, v_h_231_, v_not_232_);
return v_res_234_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_neg_elim___redArg(lean_object* v_t_235_, lean_object* v_neg_236_){
_start:
{
lean_object* v___x_237_; 
v___x_237_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_ctorElim___redArg(v_t_235_, v_neg_236_);
return v___x_237_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_neg_elim(lean_object* v_motive__1_238_, uint8_t v_a_239_, lean_object* v_t_240_, lean_object* v_h_241_, lean_object* v_neg_242_){
_start:
{
lean_object* v___x_243_; 
v___x_243_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_ctorElim___redArg(v_t_240_, v_neg_242_);
return v___x_243_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_neg_elim___boxed(lean_object* v_motive__1_244_, lean_object* v_a_245_, lean_object* v_t_246_, lean_object* v_h_247_, lean_object* v_neg_248_){
_start:
{
uint8_t v_a_12__boxed_249_; lean_object* v_res_250_; 
v_a_12__boxed_249_ = lean_unbox(v_a_245_);
v_res_250_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_neg_elim(v_motive__1_244_, v_a_12__boxed_249_, v_t_246_, v_h_247_, v_neg_248_);
return v_res_250_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_add_elim___redArg(lean_object* v_t_251_, lean_object* v_add_252_){
_start:
{
lean_object* v___x_253_; 
v___x_253_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_ctorElim___redArg(v_t_251_, v_add_252_);
return v___x_253_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_add_elim(lean_object* v_motive__1_254_, uint8_t v_a_255_, lean_object* v_t_256_, lean_object* v_h_257_, lean_object* v_add_258_){
_start:
{
lean_object* v___x_259_; 
v___x_259_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_ctorElim___redArg(v_t_256_, v_add_258_);
return v___x_259_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_add_elim___boxed(lean_object* v_motive__1_260_, lean_object* v_a_261_, lean_object* v_t_262_, lean_object* v_h_263_, lean_object* v_add_264_){
_start:
{
uint8_t v_a_12__boxed_265_; lean_object* v_res_266_; 
v_a_12__boxed_265_ = lean_unbox(v_a_261_);
v_res_266_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_add_elim(v_motive__1_260_, v_a_12__boxed_265_, v_t_262_, v_h_263_, v_add_264_);
return v_res_266_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_sub_elim___redArg(lean_object* v_t_267_, lean_object* v_sub_268_){
_start:
{
lean_object* v___x_269_; 
v___x_269_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_ctorElim___redArg(v_t_267_, v_sub_268_);
return v___x_269_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_sub_elim(lean_object* v_motive__1_270_, uint8_t v_a_271_, lean_object* v_t_272_, lean_object* v_h_273_, lean_object* v_sub_274_){
_start:
{
lean_object* v___x_275_; 
v___x_275_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_ctorElim___redArg(v_t_272_, v_sub_274_);
return v___x_275_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_sub_elim___boxed(lean_object* v_motive__1_276_, lean_object* v_a_277_, lean_object* v_t_278_, lean_object* v_h_279_, lean_object* v_sub_280_){
_start:
{
uint8_t v_a_12__boxed_281_; lean_object* v_res_282_; 
v_a_12__boxed_281_ = lean_unbox(v_a_277_);
v_res_282_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_sub_elim(v_motive__1_276_, v_a_12__boxed_281_, v_t_278_, v_h_279_, v_sub_280_);
return v_res_282_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_mul_elim___redArg(lean_object* v_t_283_, lean_object* v_mul_284_){
_start:
{
lean_object* v___x_285_; 
v___x_285_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_ctorElim___redArg(v_t_283_, v_mul_284_);
return v___x_285_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_mul_elim(lean_object* v_motive__1_286_, uint8_t v_a_287_, lean_object* v_t_288_, lean_object* v_h_289_, lean_object* v_mul_290_){
_start:
{
lean_object* v___x_291_; 
v___x_291_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_ctorElim___redArg(v_t_288_, v_mul_290_);
return v___x_291_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_mul_elim___boxed(lean_object* v_motive__1_292_, lean_object* v_a_293_, lean_object* v_t_294_, lean_object* v_h_295_, lean_object* v_mul_296_){
_start:
{
uint8_t v_a_12__boxed_297_; lean_object* v_res_298_; 
v_a_12__boxed_297_ = lean_unbox(v_a_293_);
v_res_298_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_mul_elim(v_motive__1_292_, v_a_12__boxed_297_, v_t_294_, v_h_295_, v_mul_296_);
return v_res_298_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_eqInt_elim___redArg(lean_object* v_t_299_, lean_object* v_eqInt_300_){
_start:
{
lean_object* v___x_301_; 
v___x_301_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_ctorElim___redArg(v_t_299_, v_eqInt_300_);
return v___x_301_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_eqInt_elim(lean_object* v_motive__1_302_, uint8_t v_a_303_, lean_object* v_t_304_, lean_object* v_h_305_, lean_object* v_eqInt_306_){
_start:
{
lean_object* v___x_307_; 
v___x_307_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_ctorElim___redArg(v_t_304_, v_eqInt_306_);
return v___x_307_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_eqInt_elim___boxed(lean_object* v_motive__1_308_, lean_object* v_a_309_, lean_object* v_t_310_, lean_object* v_h_311_, lean_object* v_eqInt_312_){
_start:
{
uint8_t v_a_12__boxed_313_; lean_object* v_res_314_; 
v_a_12__boxed_313_ = lean_unbox(v_a_309_);
v_res_314_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_eqInt_elim(v_motive__1_308_, v_a_12__boxed_313_, v_t_310_, v_h_311_, v_eqInt_312_);
return v_res_314_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_eqBool_elim___redArg(lean_object* v_t_315_, lean_object* v_eqBool_316_){
_start:
{
lean_object* v___x_317_; 
v___x_317_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_ctorElim___redArg(v_t_315_, v_eqBool_316_);
return v___x_317_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_eqBool_elim(lean_object* v_motive__1_318_, uint8_t v_a_319_, lean_object* v_t_320_, lean_object* v_h_321_, lean_object* v_eqBool_322_){
_start:
{
lean_object* v___x_323_; 
v___x_323_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_ctorElim___redArg(v_t_320_, v_eqBool_322_);
return v___x_323_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_eqBool_elim___boxed(lean_object* v_motive__1_324_, lean_object* v_a_325_, lean_object* v_t_326_, lean_object* v_h_327_, lean_object* v_eqBool_328_){
_start:
{
uint8_t v_a_12__boxed_329_; lean_object* v_res_330_; 
v_a_12__boxed_329_ = lean_unbox(v_a_325_);
v_res_330_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_eqBool_elim(v_motive__1_324_, v_a_12__boxed_329_, v_t_326_, v_h_327_, v_eqBool_328_);
return v_res_330_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_lt_elim___redArg(lean_object* v_t_331_, lean_object* v_lt_332_){
_start:
{
lean_object* v___x_333_; 
v___x_333_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_ctorElim___redArg(v_t_331_, v_lt_332_);
return v___x_333_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_lt_elim(lean_object* v_motive__1_334_, uint8_t v_a_335_, lean_object* v_t_336_, lean_object* v_h_337_, lean_object* v_lt_338_){
_start:
{
lean_object* v___x_339_; 
v___x_339_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_ctorElim___redArg(v_t_336_, v_lt_338_);
return v___x_339_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_lt_elim___boxed(lean_object* v_motive__1_340_, lean_object* v_a_341_, lean_object* v_t_342_, lean_object* v_h_343_, lean_object* v_lt_344_){
_start:
{
uint8_t v_a_12__boxed_345_; lean_object* v_res_346_; 
v_a_12__boxed_345_ = lean_unbox(v_a_341_);
v_res_346_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_lt_elim(v_motive__1_340_, v_a_12__boxed_345_, v_t_342_, v_h_343_, v_lt_344_);
return v_res_346_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_le_elim___redArg(lean_object* v_t_347_, lean_object* v_le_348_){
_start:
{
lean_object* v___x_349_; 
v___x_349_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_ctorElim___redArg(v_t_347_, v_le_348_);
return v___x_349_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_le_elim(lean_object* v_motive__1_350_, uint8_t v_a_351_, lean_object* v_t_352_, lean_object* v_h_353_, lean_object* v_le_354_){
_start:
{
lean_object* v___x_355_; 
v___x_355_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_ctorElim___redArg(v_t_352_, v_le_354_);
return v___x_355_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_le_elim___boxed(lean_object* v_motive__1_356_, lean_object* v_a_357_, lean_object* v_t_358_, lean_object* v_h_359_, lean_object* v_le_360_){
_start:
{
uint8_t v_a_12__boxed_361_; lean_object* v_res_362_; 
v_a_12__boxed_361_ = lean_unbox(v_a_357_);
v_res_362_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_le_elim(v_motive__1_356_, v_a_12__boxed_361_, v_t_358_, v_h_359_, v_le_360_);
return v_res_362_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_and_elim___redArg(lean_object* v_t_363_, lean_object* v_and_364_){
_start:
{
lean_object* v___x_365_; 
v___x_365_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_ctorElim___redArg(v_t_363_, v_and_364_);
return v___x_365_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_and_elim(lean_object* v_motive__1_366_, uint8_t v_a_367_, lean_object* v_t_368_, lean_object* v_h_369_, lean_object* v_and_370_){
_start:
{
lean_object* v___x_371_; 
v___x_371_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_ctorElim___redArg(v_t_368_, v_and_370_);
return v___x_371_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_and_elim___boxed(lean_object* v_motive__1_372_, lean_object* v_a_373_, lean_object* v_t_374_, lean_object* v_h_375_, lean_object* v_and_376_){
_start:
{
uint8_t v_a_12__boxed_377_; lean_object* v_res_378_; 
v_a_12__boxed_377_ = lean_unbox(v_a_373_);
v_res_378_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_and_elim(v_motive__1_372_, v_a_12__boxed_377_, v_t_374_, v_h_375_, v_and_376_);
return v_res_378_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_or_elim___redArg(lean_object* v_t_379_, lean_object* v_or_380_){
_start:
{
lean_object* v___x_381_; 
v___x_381_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_ctorElim___redArg(v_t_379_, v_or_380_);
return v___x_381_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_or_elim(lean_object* v_motive__1_382_, uint8_t v_a_383_, lean_object* v_t_384_, lean_object* v_h_385_, lean_object* v_or_386_){
_start:
{
lean_object* v___x_387_; 
v___x_387_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_ctorElim___redArg(v_t_384_, v_or_386_);
return v___x_387_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_or_elim___boxed(lean_object* v_motive__1_388_, lean_object* v_a_389_, lean_object* v_t_390_, lean_object* v_h_391_, lean_object* v_or_392_){
_start:
{
uint8_t v_a_12__boxed_393_; lean_object* v_res_394_; 
v_a_12__boxed_393_ = lean_unbox(v_a_389_);
v_res_394_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_or_elim(v_motive__1_388_, v_a_12__boxed_393_, v_t_390_, v_h_391_, v_or_392_);
return v_res_394_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_iteInt_elim___redArg(lean_object* v_t_395_, lean_object* v_iteInt_396_){
_start:
{
lean_object* v___x_397_; 
v___x_397_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_ctorElim___redArg(v_t_395_, v_iteInt_396_);
return v___x_397_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_iteInt_elim(lean_object* v_motive__1_398_, uint8_t v_a_399_, lean_object* v_t_400_, lean_object* v_h_401_, lean_object* v_iteInt_402_){
_start:
{
lean_object* v___x_403_; 
v___x_403_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_ctorElim___redArg(v_t_400_, v_iteInt_402_);
return v___x_403_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_iteInt_elim___boxed(lean_object* v_motive__1_404_, lean_object* v_a_405_, lean_object* v_t_406_, lean_object* v_h_407_, lean_object* v_iteInt_408_){
_start:
{
uint8_t v_a_12__boxed_409_; lean_object* v_res_410_; 
v_a_12__boxed_409_ = lean_unbox(v_a_405_);
v_res_410_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_iteInt_elim(v_motive__1_404_, v_a_12__boxed_409_, v_t_406_, v_h_407_, v_iteInt_408_);
return v_res_410_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_iteBool_elim___redArg(lean_object* v_t_411_, lean_object* v_iteBool_412_){
_start:
{
lean_object* v___x_413_; 
v___x_413_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_ctorElim___redArg(v_t_411_, v_iteBool_412_);
return v___x_413_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_iteBool_elim(lean_object* v_motive__1_414_, uint8_t v_a_415_, lean_object* v_t_416_, lean_object* v_h_417_, lean_object* v_iteBool_418_){
_start:
{
lean_object* v___x_419_; 
v___x_419_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_ctorElim___redArg(v_t_416_, v_iteBool_418_);
return v___x_419_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_iteBool_elim___boxed(lean_object* v_motive__1_420_, lean_object* v_a_421_, lean_object* v_t_422_, lean_object* v_h_423_, lean_object* v_iteBool_424_){
_start:
{
uint8_t v_a_12__boxed_425_; lean_object* v_res_426_; 
v_a_12__boxed_425_ = lean_unbox(v_a_421_);
v_res_426_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_iteBool_elim(v_motive__1_420_, v_a_12__boxed_425_, v_t_422_, v_h_423_, v_iteBool_424_);
return v_res_426_;
}
}
LEAN_EXPORT uint8_t lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_isIntLiteral(lean_object* v_x_427_){
_start:
{
if (lean_obj_tag(v_x_427_) == 0)
{
uint8_t v___x_428_; 
v___x_428_ = 1;
return v___x_428_;
}
else
{
uint8_t v___x_429_; 
v___x_429_ = 0;
return v___x_429_;
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_isIntLiteral___boxed(lean_object* v_x_430_){
_start:
{
uint8_t v_res_431_; lean_object* v_r_432_; 
v_res_431_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_isIntLiteral(v_x_430_);
lean_dec_ref(v_x_430_);
v_r_432_ = lean_box(v_res_431_);
return v_r_432_;
}
}
LEAN_EXPORT uint8_t lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_isQfLia___redArg(lean_object* v_x_433_){
_start:
{
lean_object* v_terms_435_; lean_object* v_left_441_; lean_object* v_right_442_; 
switch(lean_obj_tag(v_x_433_))
{
case 4:
{
lean_object* v_a_445_; 
v_a_445_ = lean_ctor_get(v_x_433_, 0);
v_x_433_ = v_a_445_;
goto _start;
}
case 5:
{
lean_object* v_a_447_; 
v_a_447_ = lean_ctor_get(v_x_433_, 0);
v_x_433_ = v_a_447_;
goto _start;
}
case 6:
{
lean_object* v_a_449_; lean_object* v_a_450_; 
v_a_449_ = lean_ctor_get(v_x_433_, 0);
v_a_450_ = lean_ctor_get(v_x_433_, 1);
v_left_441_ = v_a_449_;
v_right_442_ = v_a_450_;
goto v___jp_440_;
}
case 7:
{
lean_object* v_a_451_; lean_object* v_a_452_; 
v_a_451_ = lean_ctor_get(v_x_433_, 0);
v_a_452_ = lean_ctor_get(v_x_433_, 1);
v_left_441_ = v_a_451_;
v_right_442_ = v_a_452_;
goto v___jp_440_;
}
case 8:
{
lean_object* v_a_453_; lean_object* v_a_454_; uint8_t v___x_458_; 
v_a_453_ = lean_ctor_get(v_x_433_, 0);
v_a_454_ = lean_ctor_get(v_x_433_, 1);
v___x_458_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_isIntLiteral(v_a_453_);
if (v___x_458_ == 0)
{
uint8_t v___x_459_; 
v___x_459_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_isIntLiteral(v_a_454_);
if (v___x_459_ == 0)
{
return v___x_459_;
}
else
{
goto v___jp_455_;
}
}
else
{
goto v___jp_455_;
}
v___jp_455_:
{
uint8_t v___x_456_; 
v___x_456_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_isQfLia___redArg(v_a_453_);
if (v___x_456_ == 0)
{
return v___x_456_;
}
else
{
v_x_433_ = v_a_454_;
goto _start;
}
}
}
case 9:
{
lean_object* v_a_460_; lean_object* v_a_461_; 
v_a_460_ = lean_ctor_get(v_x_433_, 0);
v_a_461_ = lean_ctor_get(v_x_433_, 1);
v_left_441_ = v_a_460_;
v_right_442_ = v_a_461_;
goto v___jp_440_;
}
case 10:
{
lean_object* v_a_462_; lean_object* v_a_463_; uint8_t v___x_464_; 
v_a_462_ = lean_ctor_get(v_x_433_, 0);
v_a_463_ = lean_ctor_get(v_x_433_, 1);
v___x_464_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_isQfLia___redArg(v_a_462_);
if (v___x_464_ == 0)
{
return v___x_464_;
}
else
{
v_x_433_ = v_a_463_;
goto _start;
}
}
case 11:
{
lean_object* v_a_466_; lean_object* v_a_467_; 
v_a_466_ = lean_ctor_get(v_x_433_, 0);
v_a_467_ = lean_ctor_get(v_x_433_, 1);
v_left_441_ = v_a_466_;
v_right_442_ = v_a_467_;
goto v___jp_440_;
}
case 12:
{
lean_object* v_a_468_; lean_object* v_a_469_; 
v_a_468_ = lean_ctor_get(v_x_433_, 0);
v_a_469_ = lean_ctor_get(v_x_433_, 1);
v_left_441_ = v_a_468_;
v_right_442_ = v_a_469_;
goto v___jp_440_;
}
case 13:
{
lean_object* v_a_470_; 
v_a_470_ = lean_ctor_get(v_x_433_, 0);
v_terms_435_ = v_a_470_;
goto v___jp_434_;
}
case 14:
{
lean_object* v_a_471_; 
v_a_471_ = lean_ctor_get(v_x_433_, 0);
v_terms_435_ = v_a_471_;
goto v___jp_434_;
}
case 15:
{
lean_object* v_a_472_; lean_object* v_a_473_; lean_object* v_a_474_; uint8_t v___x_475_; 
v_a_472_ = lean_ctor_get(v_x_433_, 0);
v_a_473_ = lean_ctor_get(v_x_433_, 1);
v_a_474_ = lean_ctor_get(v_x_433_, 2);
v___x_475_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_isQfLia___redArg(v_a_472_);
if (v___x_475_ == 0)
{
return v___x_475_;
}
else
{
uint8_t v___x_476_; 
v___x_476_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_isQfLia___redArg(v_a_473_);
if (v___x_476_ == 0)
{
return v___x_476_;
}
else
{
v_x_433_ = v_a_474_;
goto _start;
}
}
}
case 16:
{
lean_object* v_a_478_; lean_object* v_a_479_; lean_object* v_a_480_; uint8_t v___x_481_; 
v_a_478_ = lean_ctor_get(v_x_433_, 0);
v_a_479_ = lean_ctor_get(v_x_433_, 1);
v_a_480_ = lean_ctor_get(v_x_433_, 2);
v___x_481_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_isQfLia___redArg(v_a_478_);
if (v___x_481_ == 0)
{
return v___x_481_;
}
else
{
uint8_t v___x_482_; 
v___x_482_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_isQfLia___redArg(v_a_479_);
if (v___x_482_ == 0)
{
return v___x_482_;
}
else
{
v_x_433_ = v_a_480_;
goto _start;
}
}
}
default: 
{
uint8_t v___x_484_; 
v___x_484_ = 1;
return v___x_484_;
}
}
v___jp_434_:
{
lean_object* v___x_436_; lean_object* v___x_437_; uint8_t v___x_438_; 
v___x_436_ = lean_unsigned_to_nat(2u);
v___x_437_ = l_List_lengthTR___redArg(v_terms_435_);
v___x_438_ = lean_nat_dec_le(v___x_436_, v___x_437_);
lean_dec(v___x_437_);
if (v___x_438_ == 0)
{
return v___x_438_;
}
else
{
uint8_t v___x_439_; 
v___x_439_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_allQfLia(v_terms_435_);
return v___x_439_;
}
}
v___jp_440_:
{
uint8_t v___x_443_; 
v___x_443_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_isQfLia___redArg(v_left_441_);
if (v___x_443_ == 0)
{
return v___x_443_;
}
else
{
v_x_433_ = v_right_442_;
goto _start;
}
}
}
}
LEAN_EXPORT uint8_t lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_allQfLia(lean_object* v_x_485_){
_start:
{
if (lean_obj_tag(v_x_485_) == 0)
{
uint8_t v___x_486_; 
v___x_486_ = 1;
return v___x_486_;
}
else
{
lean_object* v_head_487_; lean_object* v_tail_488_; uint8_t v___x_489_; 
v_head_487_ = lean_ctor_get(v_x_485_, 0);
v_tail_488_ = lean_ctor_get(v_x_485_, 1);
v___x_489_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_isQfLia___redArg(v_head_487_);
if (v___x_489_ == 0)
{
return v___x_489_;
}
else
{
v_x_485_ = v_tail_488_;
goto _start;
}
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_allQfLia___boxed(lean_object* v_x_491_){
_start:
{
uint8_t v_res_492_; lean_object* v_r_493_; 
v_res_492_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_allQfLia(v_x_491_);
lean_dec(v_x_491_);
v_r_493_ = lean_box(v_res_492_);
return v_r_493_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_isQfLia___redArg___boxed(lean_object* v_x_494_){
_start:
{
uint8_t v_res_495_; lean_object* v_r_496_; 
v_res_495_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_isQfLia___redArg(v_x_494_);
lean_dec_ref(v_x_494_);
v_r_496_ = lean_box(v_res_495_);
return v_r_496_;
}
}
LEAN_EXPORT uint8_t lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_isQfLia(uint8_t v_x_497_, lean_object* v_x_498_){
_start:
{
uint8_t v___x_499_; 
v___x_499_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_isQfLia___redArg(v_x_498_);
return v___x_499_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_isQfLia___boxed(lean_object* v_x_500_, lean_object* v_x_501_){
_start:
{
uint8_t v_x_635__boxed_502_; uint8_t v_res_503_; lean_object* v_r_504_; 
v_x_635__boxed_502_ = lean_unbox(v_x_500_);
v_res_503_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_isQfLia(v_x_635__boxed_502_, v_x_501_);
lean_dec_ref(v_x_501_);
v_r_504_ = lean_box(v_res_503_);
return v_r_504_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_symbols___redArg(lean_object* v_x_505_){
_start:
{
lean_object* v_left_507_; lean_object* v_right_508_; 
switch(lean_obj_tag(v_x_505_))
{
case 2:
{
lean_object* v_a_512_; uint8_t v___x_513_; lean_object* v___x_514_; lean_object* v___x_515_; lean_object* v___x_516_; 
v_a_512_ = lean_ctor_get(v_x_505_, 0);
v___x_513_ = 0;
lean_inc_ref(v_a_512_);
v___x_514_ = lean_alloc_ctor(0, 1, 1);
lean_ctor_set(v___x_514_, 0, v_a_512_);
lean_ctor_set_uint8(v___x_514_, sizeof(void*)*1, v___x_513_);
v___x_515_ = lean_box(0);
v___x_516_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v___x_516_, 0, v___x_514_);
lean_ctor_set(v___x_516_, 1, v___x_515_);
return v___x_516_;
}
case 3:
{
lean_object* v_a_517_; uint8_t v___x_518_; lean_object* v___x_519_; lean_object* v___x_520_; lean_object* v___x_521_; 
v_a_517_ = lean_ctor_get(v_x_505_, 0);
v___x_518_ = 1;
lean_inc_ref(v_a_517_);
v___x_519_ = lean_alloc_ctor(0, 1, 1);
lean_ctor_set(v___x_519_, 0, v_a_517_);
lean_ctor_set_uint8(v___x_519_, sizeof(void*)*1, v___x_518_);
v___x_520_ = lean_box(0);
v___x_521_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v___x_521_, 0, v___x_519_);
lean_ctor_set(v___x_521_, 1, v___x_520_);
return v___x_521_;
}
case 4:
{
lean_object* v_a_522_; 
v_a_522_ = lean_ctor_get(v_x_505_, 0);
v_x_505_ = v_a_522_;
goto _start;
}
case 5:
{
lean_object* v_a_524_; 
v_a_524_ = lean_ctor_get(v_x_505_, 0);
v_x_505_ = v_a_524_;
goto _start;
}
case 6:
{
lean_object* v_a_526_; lean_object* v_a_527_; 
v_a_526_ = lean_ctor_get(v_x_505_, 0);
v_a_527_ = lean_ctor_get(v_x_505_, 1);
v_left_507_ = v_a_526_;
v_right_508_ = v_a_527_;
goto v___jp_506_;
}
case 7:
{
lean_object* v_a_528_; lean_object* v_a_529_; 
v_a_528_ = lean_ctor_get(v_x_505_, 0);
v_a_529_ = lean_ctor_get(v_x_505_, 1);
v_left_507_ = v_a_528_;
v_right_508_ = v_a_529_;
goto v___jp_506_;
}
case 8:
{
lean_object* v_a_530_; lean_object* v_a_531_; 
v_a_530_ = lean_ctor_get(v_x_505_, 0);
v_a_531_ = lean_ctor_get(v_x_505_, 1);
v_left_507_ = v_a_530_;
v_right_508_ = v_a_531_;
goto v___jp_506_;
}
case 9:
{
lean_object* v_a_532_; lean_object* v_a_533_; 
v_a_532_ = lean_ctor_get(v_x_505_, 0);
v_a_533_ = lean_ctor_get(v_x_505_, 1);
v_left_507_ = v_a_532_;
v_right_508_ = v_a_533_;
goto v___jp_506_;
}
case 10:
{
lean_object* v_a_534_; lean_object* v_a_535_; lean_object* v___x_536_; lean_object* v___x_537_; lean_object* v___x_538_; 
v_a_534_ = lean_ctor_get(v_x_505_, 0);
v_a_535_ = lean_ctor_get(v_x_505_, 1);
v___x_536_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_symbols___redArg(v_a_534_);
v___x_537_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_symbols___redArg(v_a_535_);
v___x_538_ = l_List_appendTR___redArg(v___x_536_, v___x_537_);
return v___x_538_;
}
case 11:
{
lean_object* v_a_539_; lean_object* v_a_540_; 
v_a_539_ = lean_ctor_get(v_x_505_, 0);
v_a_540_ = lean_ctor_get(v_x_505_, 1);
v_left_507_ = v_a_539_;
v_right_508_ = v_a_540_;
goto v___jp_506_;
}
case 12:
{
lean_object* v_a_541_; lean_object* v_a_542_; 
v_a_541_ = lean_ctor_get(v_x_505_, 0);
v_a_542_ = lean_ctor_get(v_x_505_, 1);
v_left_507_ = v_a_541_;
v_right_508_ = v_a_542_;
goto v___jp_506_;
}
case 13:
{
lean_object* v_a_543_; lean_object* v___x_544_; 
v_a_543_ = lean_ctor_get(v_x_505_, 0);
v___x_544_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_symbolsList(v_a_543_);
return v___x_544_;
}
case 14:
{
lean_object* v_a_545_; lean_object* v___x_546_; 
v_a_545_ = lean_ctor_get(v_x_505_, 0);
v___x_546_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_symbolsList(v_a_545_);
return v___x_546_;
}
case 15:
{
lean_object* v_a_547_; lean_object* v_a_548_; lean_object* v_a_549_; lean_object* v___x_550_; lean_object* v___x_551_; lean_object* v___x_552_; lean_object* v___x_553_; lean_object* v___x_554_; 
v_a_547_ = lean_ctor_get(v_x_505_, 0);
v_a_548_ = lean_ctor_get(v_x_505_, 1);
v_a_549_ = lean_ctor_get(v_x_505_, 2);
v___x_550_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_symbols___redArg(v_a_547_);
v___x_551_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_symbols___redArg(v_a_548_);
v___x_552_ = l_List_appendTR___redArg(v___x_550_, v___x_551_);
v___x_553_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_symbols___redArg(v_a_549_);
v___x_554_ = l_List_appendTR___redArg(v___x_552_, v___x_553_);
return v___x_554_;
}
case 16:
{
lean_object* v_a_555_; lean_object* v_a_556_; lean_object* v_a_557_; lean_object* v___x_558_; lean_object* v___x_559_; lean_object* v___x_560_; lean_object* v___x_561_; lean_object* v___x_562_; 
v_a_555_ = lean_ctor_get(v_x_505_, 0);
v_a_556_ = lean_ctor_get(v_x_505_, 1);
v_a_557_ = lean_ctor_get(v_x_505_, 2);
v___x_558_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_symbols___redArg(v_a_555_);
v___x_559_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_symbols___redArg(v_a_556_);
v___x_560_ = l_List_appendTR___redArg(v___x_558_, v___x_559_);
v___x_561_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_symbols___redArg(v_a_557_);
v___x_562_ = l_List_appendTR___redArg(v___x_560_, v___x_561_);
return v___x_562_;
}
default: 
{
lean_object* v___x_563_; 
v___x_563_ = lean_box(0);
return v___x_563_;
}
}
v___jp_506_:
{
lean_object* v___x_509_; lean_object* v___x_510_; lean_object* v___x_511_; 
v___x_509_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_symbols___redArg(v_left_507_);
v___x_510_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_symbols___redArg(v_right_508_);
v___x_511_ = l_List_appendTR___redArg(v___x_509_, v___x_510_);
return v___x_511_;
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_symbolsList(lean_object* v_x_564_){
_start:
{
if (lean_obj_tag(v_x_564_) == 0)
{
lean_object* v___x_565_; 
v___x_565_ = lean_box(0);
return v___x_565_;
}
else
{
lean_object* v_head_566_; lean_object* v_tail_567_; lean_object* v___x_568_; lean_object* v___x_569_; lean_object* v___x_570_; 
v_head_566_ = lean_ctor_get(v_x_564_, 0);
v_tail_567_ = lean_ctor_get(v_x_564_, 1);
v___x_568_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_symbols___redArg(v_head_566_);
v___x_569_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_symbolsList(v_tail_567_);
v___x_570_ = l_List_appendTR___redArg(v___x_568_, v___x_569_);
return v___x_570_;
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_symbolsList___boxed(lean_object* v_x_571_){
_start:
{
lean_object* v_res_572_; 
v_res_572_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_symbolsList(v_x_571_);
lean_dec(v_x_571_);
return v_res_572_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_symbols___redArg___boxed(lean_object* v_x_573_){
_start:
{
lean_object* v_res_574_; 
v_res_574_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_symbols___redArg(v_x_573_);
lean_dec_ref(v_x_573_);
return v_res_574_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_symbols(uint8_t v_x_575_, lean_object* v_x_576_){
_start:
{
lean_object* v___x_577_; 
v___x_577_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_symbols___redArg(v_x_576_);
return v___x_577_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_symbols___boxed(lean_object* v_x_578_, lean_object* v_x_579_){
_start:
{
uint8_t v_x_462__boxed_580_; lean_object* v_res_581_; 
v_x_462__boxed_580_ = lean_unbox(v_x_578_);
v_res_581_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_symbols(v_x_462__boxed_580_, v_x_579_);
lean_dec_ref(v_x_579_);
return v_res_581_;
}
}
lean_object* initialize_Init(uint8_t builtin);
lean_object* initialize_Init(uint8_t builtin);
lean_object* initialize_llmlangLogosBinding_SourceSyntax(uint8_t builtin);
void lean_initialize_runtime_module();
static bool _G_initialized = false;
LEAN_EXPORT lean_object* initialize_llmlangLogosBinding_QfLiaQuery(uint8_t builtin) {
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
res = initialize_llmlangLogosBinding_SourceSyntax(builtin);
if (lean_io_result_is_error(res)) return res;
lean_dec_ref(res);
return lean_io_result_mk_ok(lean_box(0));
}
#ifdef __cplusplus
}
#endif
