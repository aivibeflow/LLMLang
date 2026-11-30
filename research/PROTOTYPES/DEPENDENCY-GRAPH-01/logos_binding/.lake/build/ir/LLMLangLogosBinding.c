// Lean compiler output
// Module: LLMLangLogosBinding
// Imports: public import Init public meta import Init public import QfLiaQuery public import Lean public import Cpc.Parser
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
lean_object* l_Lean_Json_getObjVal_x3f(lean_object*, lean_object*);
uint8_t l___private_Lean_Data_Json_Basic_0__Lean_Json_beq_x27(lean_object*, lean_object*);
lean_object* lean_string_append(lean_object*, lean_object*);
lean_object* l_Lean_Json_getObj_x3f(lean_object*);
lean_object* l_List_reverse___redArg(lean_object*);
lean_object* l_List_lengthTR___redArg(lean_object*);
uint8_t lean_nat_dec_eq(lean_object*, lean_object*);
uint8_t lp_Cpc_List_elem___at___00Logos_Parser_expandMacro_spec__10(lean_object*, lean_object*);
lean_object* l_Lean_Json_getStr_x3f(lean_object*);
lean_object* l_Lean_Json_getArr_x3f(lean_object*);
uint8_t lean_string_dec_eq(lean_object*, lean_object*);
lean_object* lean_array_get_size(lean_object*);
lean_object* lean_array_get_borrowed(lean_object*, lean_object*, lean_object*);
lean_object* lean_array_get(lean_object*, lean_object*, lean_object*);
uint8_t lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_isIntLiteral(lean_object*);
lean_object* l_String_toListImpl(lean_object*);
uint8_t lean_uint32_dec_le(uint32_t, uint32_t);
uint8_t lean_uint32_dec_eq(uint32_t, uint32_t);
lean_object* l_Lean_Json_getInt_x3f(lean_object*);
uint8_t lean_nat_dec_lt(lean_object*, lean_object*);
lean_object* lean_array_to_list(lean_object*);
lean_object* l_Lean_Json_getBool_x3f(lean_object*);
lean_object* lp_Cpc_Std_DHashMap_Internal_Raw_u2080_Const_getD___at___00Logos_Parser_State_ofOps_spec__0___redArg(lean_object*, lean_object*, lean_object*);
lean_object* lp_Cpc_List_eraseDups___at___00Logos_Parser_parseDatatypeBody_spec__1(lean_object*);
size_t lean_usize_of_nat(lean_object*);
uint8_t lean_usize_dec_eq(size_t, size_t);
size_t lean_usize_sub(size_t, size_t);
lean_object* lean_array_uget_borrowed(lean_object*, size_t);
lean_object* l_List_head_x3f___redArg(lean_object*);
lean_object* lp_Cpc_Eo_____eo__typeof(lean_object*);
lean_object* lp_Cpc_Eo_____eo__nil(lean_object*, lean_object*);
lean_object* lean_array_mk(lean_object*);
lean_object* l_Repr_addAppParen(lean_object*, lean_object*);
uint8_t lean_nat_dec_le(lean_object*, lean_object*);
lean_object* lean_nat_to_int(lean_object*);
lean_object* lean_mk_array(lean_object*, lean_object*);
lean_object* l_String_quote(lean_object*);
lean_object* lean_string_length(lean_object*);
lean_object* lean_obj_tag_nat(lean_object*);
lean_object* lp_Cpc_Logos_Sexp_Parser_manySexps_x21(lean_object*);
lean_object* l_Std_Internal_Parsec_String_Parser_run___redArg(lean_object*, lean_object*);
extern lean_object* lp_Cpc_Eo_parserConfig;
lean_object* lp_Cpc_Logos_Parser_State_ofOps___redArg(lean_object*);
lean_object* lp_Cpc_List_forIn_x27_loop___at___00Std_DHashMap_Internal_Raw_u2080_Const_insertMany___at___00__private_Logos_Parser_Datatypes_0__Logos_Parser_parseConfigured___at___00Logos_Parser_parseProof___at___00Eo_parseProof_spec__0_spec__0_spec__1_spec__2___redArg(lean_object*, lean_object*);
lean_object* lp_Cpc_Logos_Parser_parseCommands___redArg(lean_object*, lean_object*, lean_object*);
lean_object* lp_Cpc_Eo_parseProof(lean_object*);
lean_object* lp_Cpc_Eo_instDecidableEqTerm___boxed(lean_object*, lean_object*);
uint8_t l_instDecidableEqList___redArg(lean_object*, lean_object*, lean_object*);
lean_object* lean_string_utf8_byte_size(lean_object*);
lean_object* lean_nat_sub(lean_object*, lean_object*);
uint8_t lean_string_memcmp(lean_object*, lean_object*, lean_object*, lean_object*, lean_object*);
uint8_t lp_Cpc_Eo_instDecidableEqTerm_decEq__1(lean_object*, lean_object*);
uint8_t lean_nat_dec_le(lean_object*, lean_object*);
lean_object* l_Lean_Json_parse(lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_ExpectedSort_ctorIdx___impl(uint8_t);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_ExpectedSort_ctorIdx___impl___boxed(lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_ExpectedSort_ctorElim___redArg(lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_ExpectedSort_ctorElim___redArg___boxed(lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_ExpectedSort_ctorElim(lean_object*, lean_object*, uint8_t, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_ExpectedSort_ctorElim___boxed(lean_object*, lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_ExpectedSort_int_elim___redArg(lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_ExpectedSort_int_elim___redArg___boxed(lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_ExpectedSort_int_elim(lean_object*, uint8_t, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_ExpectedSort_int_elim___boxed(lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_ExpectedSort_bool_elim___redArg(lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_ExpectedSort_bool_elim___redArg___boxed(lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_ExpectedSort_bool_elim(lean_object*, uint8_t, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_ExpectedSort_bool_elim___boxed(lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT uint8_t lp_llmlangLogosBinding_LLMLang_LogosBinding_ExpectedSort_ofNat(lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_ExpectedSort_ofNat___boxed(lean_object*);
LEAN_EXPORT uint8_t lp_llmlangLogosBinding_LLMLang_LogosBinding_instDecidableEqExpectedSort(uint8_t, uint8_t);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_instDecidableEqExpectedSort___boxed(lean_object*, lean_object*);
static const lean_string_object lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedSort_repr___closed__0_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 38, .m_capacity = 38, .m_length = 37, .m_data = "LLMLang.LogosBinding.ExpectedSort.int"};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedSort_repr___closed__0 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedSort_repr___closed__0_value;
static const lean_ctor_object lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedSort_repr___closed__1_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 3}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedSort_repr___closed__0_value)}};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedSort_repr___closed__1 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedSort_repr___closed__1_value;
static const lean_string_object lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedSort_repr___closed__2_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 39, .m_capacity = 39, .m_length = 38, .m_data = "LLMLang.LogosBinding.ExpectedSort.bool"};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedSort_repr___closed__2 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedSort_repr___closed__2_value;
static const lean_ctor_object lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedSort_repr___closed__3_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 3}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedSort_repr___closed__2_value)}};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedSort_repr___closed__3 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedSort_repr___closed__3_value;
static lean_once_cell_t lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedSort_repr___closed__4_once = LEAN_ONCE_CELL_INITIALIZER;
static lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedSort_repr___closed__4;
static lean_once_cell_t lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedSort_repr___closed__5_once = LEAN_ONCE_CELL_INITIALIZER;
static lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedSort_repr___closed__5;
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedSort_repr(uint8_t, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedSort_repr___boxed(lean_object*, lean_object*);
static const lean_closure_object lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedSort___closed__0_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_closure_object) + sizeof(void*)*0, .m_other = 0, .m_tag = 245}, .m_fun = (void*)lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedSort_repr___boxed, .m_arity = 2, .m_num_fixed = 0, .m_objs = {} };
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedSort___closed__0 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedSort___closed__0_value;
LEAN_EXPORT const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedSort = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedSort___closed__0_value;
LEAN_EXPORT uint8_t lp_llmlangLogosBinding_LLMLang_LogosBinding_instDecidableEqExpectedDeclaration_decEq(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_instDecidableEqExpectedDeclaration_decEq___boxed(lean_object*, lean_object*);
LEAN_EXPORT uint8_t lp_llmlangLogosBinding_LLMLang_LogosBinding_instDecidableEqExpectedDeclaration(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_instDecidableEqExpectedDeclaration___boxed(lean_object*, lean_object*);
static const lean_string_object lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedDeclaration_repr___redArg___closed__0_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 3, .m_capacity = 3, .m_length = 2, .m_data = "{ "};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedDeclaration_repr___redArg___closed__0 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedDeclaration_repr___redArg___closed__0_value;
static const lean_string_object lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedDeclaration_repr___redArg___closed__1_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 5, .m_capacity = 5, .m_length = 4, .m_data = "name"};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedDeclaration_repr___redArg___closed__1 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedDeclaration_repr___redArg___closed__1_value;
static const lean_ctor_object lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedDeclaration_repr___redArg___closed__2_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 3}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedDeclaration_repr___redArg___closed__1_value)}};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedDeclaration_repr___redArg___closed__2 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedDeclaration_repr___redArg___closed__2_value;
static const lean_ctor_object lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedDeclaration_repr___redArg___closed__3_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*2 + 0, .m_other = 2, .m_tag = 5}, .m_objs = {((lean_object*)(((size_t)(0) << 1) | 1)),((lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedDeclaration_repr___redArg___closed__2_value)}};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedDeclaration_repr___redArg___closed__3 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedDeclaration_repr___redArg___closed__3_value;
static const lean_string_object lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedDeclaration_repr___redArg___closed__4_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 5, .m_capacity = 5, .m_length = 4, .m_data = " := "};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedDeclaration_repr___redArg___closed__4 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedDeclaration_repr___redArg___closed__4_value;
static const lean_ctor_object lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedDeclaration_repr___redArg___closed__5_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 3}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedDeclaration_repr___redArg___closed__4_value)}};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedDeclaration_repr___redArg___closed__5 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedDeclaration_repr___redArg___closed__5_value;
static const lean_ctor_object lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedDeclaration_repr___redArg___closed__6_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*2 + 0, .m_other = 2, .m_tag = 5}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedDeclaration_repr___redArg___closed__3_value),((lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedDeclaration_repr___redArg___closed__5_value)}};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedDeclaration_repr___redArg___closed__6 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedDeclaration_repr___redArg___closed__6_value;
static lean_once_cell_t lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedDeclaration_repr___redArg___closed__7_once = LEAN_ONCE_CELL_INITIALIZER;
static lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedDeclaration_repr___redArg___closed__7;
static const lean_string_object lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedDeclaration_repr___redArg___closed__8_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 2, .m_capacity = 2, .m_length = 1, .m_data = ","};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedDeclaration_repr___redArg___closed__8 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedDeclaration_repr___redArg___closed__8_value;
static const lean_ctor_object lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedDeclaration_repr___redArg___closed__9_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 3}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedDeclaration_repr___redArg___closed__8_value)}};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedDeclaration_repr___redArg___closed__9 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedDeclaration_repr___redArg___closed__9_value;
static const lean_string_object lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedDeclaration_repr___redArg___closed__10_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 5, .m_capacity = 5, .m_length = 4, .m_data = "sort"};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedDeclaration_repr___redArg___closed__10 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedDeclaration_repr___redArg___closed__10_value;
static const lean_ctor_object lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedDeclaration_repr___redArg___closed__11_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 3}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedDeclaration_repr___redArg___closed__10_value)}};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedDeclaration_repr___redArg___closed__11 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedDeclaration_repr___redArg___closed__11_value;
static const lean_string_object lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedDeclaration_repr___redArg___closed__12_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 3, .m_capacity = 3, .m_length = 2, .m_data = " }"};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedDeclaration_repr___redArg___closed__12 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedDeclaration_repr___redArg___closed__12_value;
static lean_once_cell_t lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedDeclaration_repr___redArg___closed__13_once = LEAN_ONCE_CELL_INITIALIZER;
static lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedDeclaration_repr___redArg___closed__13;
static lean_once_cell_t lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedDeclaration_repr___redArg___closed__14_once = LEAN_ONCE_CELL_INITIALIZER;
static lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedDeclaration_repr___redArg___closed__14;
static const lean_ctor_object lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedDeclaration_repr___redArg___closed__15_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 3}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedDeclaration_repr___redArg___closed__0_value)}};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedDeclaration_repr___redArg___closed__15 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedDeclaration_repr___redArg___closed__15_value;
static const lean_ctor_object lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedDeclaration_repr___redArg___closed__16_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 3}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedDeclaration_repr___redArg___closed__12_value)}};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedDeclaration_repr___redArg___closed__16 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedDeclaration_repr___redArg___closed__16_value;
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedDeclaration_repr___redArg(lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedDeclaration_repr(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedDeclaration_repr___boxed(lean_object*, lean_object*);
static const lean_closure_object lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedDeclaration___closed__0_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_closure_object) + sizeof(void*)*0, .m_other = 0, .m_tag = 245}, .m_fun = (void*)lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedDeclaration_repr___boxed, .m_arity = 2, .m_num_fixed = 0, .m_objs = {} };
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedDeclaration___closed__0 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedDeclaration___closed__0_value;
LEAN_EXPORT const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedDeclaration = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedDeclaration___closed__0_value;
static const lean_ctor_object lp_llmlangLogosBinding_LLMLang_LogosBinding_parseProofEvidence___closed__0_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*6 + 0, .m_other = 6, .m_tag = 0}, .m_objs = {((lean_object*)(((size_t)(0) << 1) | 1)),((lean_object*)(((size_t)(0) << 1) | 1)),((lean_object*)(((size_t)(0) << 1) | 1)),((lean_object*)(((size_t)(0) << 1) | 1)),((lean_object*)(((size_t)(0) << 1) | 1)),((lean_object*)(((size_t)(0) << 1) | 1))}};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_parseProofEvidence___closed__0 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_parseProofEvidence___closed__0_value;
static lean_once_cell_t lp_llmlangLogosBinding_LLMLang_LogosBinding_parseProofEvidence___closed__1_once = LEAN_ONCE_CELL_INITIALIZER;
static lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_parseProofEvidence___closed__1;
static lean_once_cell_t lp_llmlangLogosBinding_LLMLang_LogosBinding_parseProofEvidence___closed__2_once = LEAN_ONCE_CELL_INITIALIZER;
static lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_parseProofEvidence___closed__2;
static const lean_string_object lp_llmlangLogosBinding_LLMLang_LogosBinding_parseProofEvidence___closed__3_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 69, .m_capacity = 69, .m_length = 68, .m_data = "state-preserving CPC parser disagrees with Eo.parseProof assumptions"};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_parseProofEvidence___closed__3 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_parseProofEvidence___closed__3_value;
static const lean_ctor_object lp_llmlangLogosBinding_LLMLang_LogosBinding_parseProofEvidence___closed__4_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 0}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_parseProofEvidence___closed__3_value)}};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_parseProofEvidence___closed__4 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_parseProofEvidence___closed__4_value;
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_parseProofEvidence(lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_parseProofWithState(lean_object*);
LEAN_EXPORT uint8_t lp_llmlangLogosBinding_LLMLang_LogosBinding_hasExpectedSort(lean_object*, uint8_t);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_hasExpectedSort___boxed(lean_object*, lean_object*);
static const lean_string_object lp_llmlangLogosBinding_LLMLang_LogosBinding_lookupDeclaration___closed__0_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 40, .m_capacity = 40, .m_length = 39, .m_data = "ambiguous or repeated CPC declaration: "};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_lookupDeclaration___closed__0 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_lookupDeclaration___closed__0_value;
static const lean_string_object lp_llmlangLogosBinding_LLMLang_LogosBinding_lookupDeclaration___closed__1_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 26, .m_capacity = 26, .m_length = 25, .m_data = "missing CPC declaration: "};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_lookupDeclaration___closed__1 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_lookupDeclaration___closed__1_value;
static const lean_string_object lp_llmlangLogosBinding_LLMLang_LogosBinding_lookupDeclaration___closed__2_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 38, .m_capacity = 38, .m_length = 37, .m_data = "unexpected sort for CPC declaration: "};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_lookupDeclaration___closed__2 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_lookupDeclaration___closed__2_value;
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_lookupDeclaration(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_lookupDeclaration___boxed(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_mapM_loop___at___00LLMLang_LogosBinding_bindExpectedDeclarations_spec__0(lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_mapM_loop___at___00LLMLang_LogosBinding_bindExpectedDeclarations_spec__0___boxed(lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_Std_DHashMap_Internal_AssocList_foldrM___at___00LLMLang_LogosBinding_bindExpectedDeclarations_spec__2(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_Std_DHashMap_Internal_AssocList_foldrM___at___00LLMLang_LogosBinding_bindExpectedDeclarations_spec__2___boxed(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_Init_Data_Array_Basic_0__Array_foldrMUnsafe_fold___at___00LLMLang_LogosBinding_bindExpectedDeclarations_spec__3(lean_object*, size_t, size_t, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_Init_Data_Array_Basic_0__Array_foldrMUnsafe_fold___at___00LLMLang_LogosBinding_bindExpectedDeclarations_spec__3___boxed(lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_mapTR_loop___at___00LLMLang_LogosBinding_bindExpectedDeclarations_spec__1(lean_object*, lean_object*);
static const lean_string_object lp_llmlangLogosBinding_LLMLang_LogosBinding_bindExpectedDeclarations___closed__0_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 59, .m_capacity = 59, .m_length = 58, .m_data = "CPC declaration table contains missing or unexpected names"};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_bindExpectedDeclarations___closed__0 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_bindExpectedDeclarations___closed__0_value;
static const lean_ctor_object lp_llmlangLogosBinding_LLMLang_LogosBinding_bindExpectedDeclarations___closed__1_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 0}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_bindExpectedDeclarations___closed__0_value)}};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_bindExpectedDeclarations___closed__1 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_bindExpectedDeclarations___closed__1_value;
static const lean_string_object lp_llmlangLogosBinding_LLMLang_LogosBinding_bindExpectedDeclarations___closed__2_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 47, .m_capacity = 47, .m_length = 46, .m_data = "duplicate name in expected CPC declaration set"};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_bindExpectedDeclarations___closed__2 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_bindExpectedDeclarations___closed__2_value;
static const lean_ctor_object lp_llmlangLogosBinding_LLMLang_LogosBinding_bindExpectedDeclarations___closed__3_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 0}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_bindExpectedDeclarations___closed__2_value)}};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_bindExpectedDeclarations___closed__3 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_bindExpectedDeclarations___closed__3_value;
static const lean_string_object lp_llmlangLogosBinding_LLMLang_LogosBinding_bindExpectedDeclarations___closed__4_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 73, .m_capacity = 73, .m_length = 72, .m_data = "CPC uninterpreted-constant count differs from expected declaration count"};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_bindExpectedDeclarations___closed__4 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_bindExpectedDeclarations___closed__4_value;
static const lean_ctor_object lp_llmlangLogosBinding_LLMLang_LogosBinding_bindExpectedDeclarations___closed__5_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 0}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_bindExpectedDeclarations___closed__4_value)}};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_bindExpectedDeclarations___closed__5 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_bindExpectedDeclarations___closed__5_value;
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_bindExpectedDeclarations(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_bindExpectedDeclarations___boxed(lean_object*, lean_object*);
LEAN_EXPORT uint8_t lp_llmlangLogosBinding_LLMLang_LogosBinding_QuerySort_expected(uint8_t);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QuerySort_expected___boxed(lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_apply1(uint8_t, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_apply1___boxed(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_apply2(uint8_t, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_apply2___boxed(lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_apply3(uint8_t, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_apply3___boxed(lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_Init_Data_Array_Basic_0__Array_foldrMUnsafe_fold___at___00List_foldrTR___at___00LLMLang_LogosBinding_applyRightAssocNil_spec__0_spec__0(lean_object*, lean_object*, size_t, size_t, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_Init_Data_Array_Basic_0__Array_foldrMUnsafe_fold___at___00List_foldrTR___at___00LLMLang_LogosBinding_applyRightAssocNil_spec__0_spec__0___boxed(lean_object*, lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_foldrTR___at___00LLMLang_LogosBinding_applyRightAssocNil_spec__0(lean_object*, lean_object*, lean_object*);
static const lean_string_object lp_llmlangLogosBinding_LLMLang_LogosBinding_applyRightAssocNil___closed__0_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 57, .m_capacity = 57, .m_length = 56, .m_data = "right-associative operator requires at least one operand"};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_applyRightAssocNil___closed__0 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_applyRightAssocNil___closed__0_value;
static const lean_ctor_object lp_llmlangLogosBinding_LLMLang_LogosBinding_applyRightAssocNil___closed__1_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 0}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_applyRightAssocNil___closed__0_value)}};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_applyRightAssocNil___closed__1 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_applyRightAssocNil___closed__1_value;
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_applyRightAssocNil(uint8_t, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_applyRightAssocNil___boxed(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_filterTR_loop___at___00LLMLang_LogosBinding_resolveQuerySymbol_spec__0(lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_filterTR_loop___at___00LLMLang_LogosBinding_resolveQuerySymbol_spec__0___boxed(lean_object*, lean_object*, lean_object*);
static const lean_string_object lp_llmlangLogosBinding_LLMLang_LogosBinding_resolveQuerySymbol___closed__0_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 49, .m_capacity = 49, .m_length = 48, .m_data = "query symbol is not bound to a CPC declaration: "};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_resolveQuerySymbol___closed__0 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_resolveQuerySymbol___closed__0_value;
static const lean_string_object lp_llmlangLogosBinding_LLMLang_LogosBinding_resolveQuerySymbol___closed__1_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 36, .m_capacity = 36, .m_length = 35, .m_data = "query symbol has wrong bound sort: "};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_resolveQuerySymbol___closed__1 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_resolveQuerySymbol___closed__1_value;
static const lean_string_object lp_llmlangLogosBinding_LLMLang_LogosBinding_resolveQuerySymbol___closed__2_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 42, .m_capacity = 42, .m_length = 41, .m_data = "query symbol has ambiguous CPC bindings: "};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_resolveQuerySymbol___closed__2 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_resolveQuerySymbol___closed__2_value;
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_resolveQuerySymbol(lean_object*, lean_object*, uint8_t);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_resolveQuerySymbol___boxed(lean_object*, lean_object*, lean_object*);
static const lean_string_object lp_llmlangLogosBinding_LLMLang_LogosBinding_renderQueryTerm___closed__0_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 35, .m_capacity = 35, .m_length = 34, .m_data = "and requires at least two operands"};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_renderQueryTerm___closed__0 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_renderQueryTerm___closed__0_value;
static const lean_ctor_object lp_llmlangLogosBinding_LLMLang_LogosBinding_renderQueryTerm___closed__1_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 0}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_renderQueryTerm___closed__0_value)}};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_renderQueryTerm___closed__1 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_renderQueryTerm___closed__1_value;
static const lean_string_object lp_llmlangLogosBinding_LLMLang_LogosBinding_renderQueryTerm___closed__2_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 34, .m_capacity = 34, .m_length = 33, .m_data = "or requires at least two operands"};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_renderQueryTerm___closed__2 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_renderQueryTerm___closed__2_value;
static const lean_ctor_object lp_llmlangLogosBinding_LLMLang_LogosBinding_renderQueryTerm___closed__3_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 0}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_renderQueryTerm___closed__2_value)}};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_renderQueryTerm___closed__3 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_renderQueryTerm___closed__3_value;
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_renderQueryTerm(uint8_t, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_mapM_loop___at___00LLMLang_LogosBinding_renderQueryTerm_spec__0(uint8_t, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_mapM_loop___at___00LLMLang_LogosBinding_renderQueryTerm_spec__0___boxed(lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_renderQueryTerm___boxed(lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_renderQueryTerm_match__1_splitter___redArg(uint8_t, lean_object*, lean_object*, lean_object*, lean_object*, lean_object*, lean_object*, lean_object*, lean_object*, lean_object*, lean_object*, lean_object*, lean_object*, lean_object*, lean_object*, lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_renderQueryTerm_match__1_splitter___redArg___boxed(lean_object**);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_renderQueryTerm_match__1_splitter(lean_object*, uint8_t, lean_object*, lean_object*, lean_object*, lean_object*, lean_object*, lean_object*, lean_object*, lean_object*, lean_object*, lean_object*, lean_object*, lean_object*, lean_object*, lean_object*, lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_renderQueryTerm_match__1_splitter___boxed(lean_object**);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__List_foldlM__unattach_match__1_splitter___redArg(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__List_foldlM__unattach_match__1_splitter(lean_object*, lean_object*, lean_object*, lean_object*, lean_object*);
static const lean_string_object lp_llmlangLogosBinding_LLMLang_LogosBinding_renderRelationalAssumptions___closed__0_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 65, .m_capacity = 65, .m_length = 64, .m_data = "factor-difference query term disagrees with bound factor symbols"};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_renderRelationalAssumptions___closed__0 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_renderRelationalAssumptions___closed__0_value;
static const lean_ctor_object lp_llmlangLogosBinding_LLMLang_LogosBinding_renderRelationalAssumptions___closed__1_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 0}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_renderRelationalAssumptions___closed__0_value)}};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_renderRelationalAssumptions___closed__1 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_renderRelationalAssumptions___closed__1_value;
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_renderRelationalAssumptions(lean_object*, uint8_t, lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_renderRelationalAssumptions___boxed(lean_object*, lean_object*, lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_jsonField(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_jsonField___boxed(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_jsonStringField(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_jsonStringField___boxed(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_jsonArrayField(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_jsonArrayField___boxed(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_jsonInt(lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_jsonBool(lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_jsonBool___boxed(lean_object*);
LEAN_EXPORT uint8_t lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_asciiLetter(uint32_t);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_asciiLetter___boxed(lean_object*);
LEAN_EXPORT uint8_t lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_asciiDigit(uint32_t);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_asciiDigit___boxed(lean_object*);
LEAN_EXPORT uint8_t lp_llmlangLogosBinding_List_all___at___00__private_LLMLangLogosBinding_0__LLMLang_LogosBinding_validIdentifier_spec__0(lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_all___at___00__private_LLMLangLogosBinding_0__LLMLang_LogosBinding_validIdentifier_spec__0___boxed(lean_object*);
LEAN_EXPORT uint8_t lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_validIdentifier(lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_validIdentifier___boxed(lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_mapTR_loop___at___00__private_LLMLangLogosBinding_0__LLMLang_LogosBinding_requireExactFields_spec__1(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_Std_DTreeMap_Internal_Impl_foldrM___at___00__private_LLMLangLogosBinding_0__LLMLang_LogosBinding_requireExactFields_spec__0(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_Std_DTreeMap_Internal_Impl_foldrM___at___00__private_LLMLangLogosBinding_0__LLMLang_LogosBinding_requireExactFields_spec__0___boxed(lean_object*, lean_object*);
LEAN_EXPORT uint8_t lp_llmlangLogosBinding_List_any___at___00__private_LLMLangLogosBinding_0__LLMLang_LogosBinding_requireExactFields_spec__2(lean_object*, uint8_t, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_any___at___00__private_LLMLangLogosBinding_0__LLMLang_LogosBinding_requireExactFields_spec__2___boxed(lean_object*, lean_object*, lean_object*);
static const lean_string_object lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_requireExactFields___closed__0_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 42, .m_capacity = 42, .m_length = 41, .m_data = "JSON object has missing or unknown fields"};
static const lean_object* lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_requireExactFields___closed__0 = (const lean_object*)&lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_requireExactFields___closed__0_value;
static const lean_ctor_object lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_requireExactFields___closed__1_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 0}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_requireExactFields___closed__0_value)}};
static const lean_object* lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_requireExactFields___closed__1 = (const lean_object*)&lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_requireExactFields___closed__1_value;
static const lean_ctor_object lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_requireExactFields___closed__2_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 1}, .m_objs = {((lean_object*)(((size_t)(0) << 1) | 1))}};
static const lean_object* lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_requireExactFields___closed__2 = (const lean_object*)&lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_requireExactFields___closed__2_value;
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_requireExactFields(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_requireExactFields___boxed(lean_object*, lean_object*);
static const lean_string_object lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_requireNullField___closed__0_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 21, .m_capacity = 21, .m_length = 20, .m_data = "field must be null: "};
static const lean_object* lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_requireNullField___closed__0 = (const lean_object*)&lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_requireNullField___closed__0_value;
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_requireNullField(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_requireNullField___boxed(lean_object*, lean_object*);
static const lean_string_object lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__0_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 3, .m_capacity = 3, .m_length = 2, .m_data = "op"};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__0 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__0_value;
static const lean_string_object lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__1_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 5, .m_capacity = 5, .m_length = 4, .m_data = "args"};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__1 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__1_value;
static const lean_string_object lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__2_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 5, .m_capacity = 5, .m_length = 4, .m_data = "atom"};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__2 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__2_value;
static const lean_ctor_object lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__3_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*2 + 0, .m_other = 2, .m_tag = 1}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__2_value),((lean_object*)(((size_t)(0) << 1) | 1))}};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__3 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__3_value;
static const lean_ctor_object lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__4_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*2 + 0, .m_other = 2, .m_tag = 1}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__1_value),((lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__3_value)}};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__4 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__4_value;
static const lean_ctor_object lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__5_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*2 + 0, .m_other = 2, .m_tag = 1}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedDeclaration_repr___redArg___closed__10_value),((lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__4_value)}};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__5 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__5_value;
static const lean_ctor_object lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__6_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*2 + 0, .m_other = 2, .m_tag = 1}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__0_value),((lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__5_value)}};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__6 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__6_value;
static const lean_string_object lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__7_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 4, .m_capacity = 4, .m_length = 3, .m_data = "Int"};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__7 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__7_value;
static const lean_string_object lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__8_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 36, .m_capacity = 36, .m_length = 35, .m_data = "integer query node has non-Int sort"};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__8 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__8_value;
static const lean_ctor_object lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__9_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 0}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__8_value)}};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__9 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__9_value;
static const lean_string_object lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__10_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 4, .m_capacity = 4, .m_length = 3, .m_data = "int"};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__10 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__10_value;
static const lean_string_object lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__11_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 7, .m_capacity = 7, .m_length = 6, .m_data = "symbol"};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__11 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__11_value;
static const lean_string_object lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__12_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 4, .m_capacity = 4, .m_length = 3, .m_data = "neg"};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__12 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__12_value;
static const lean_string_object lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__13_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 4, .m_capacity = 4, .m_length = 3, .m_data = "add"};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__13 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__13_value;
static const lean_string_object lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__14_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 4, .m_capacity = 4, .m_length = 3, .m_data = "sub"};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__14 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__14_value;
static const lean_string_object lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__15_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 4, .m_capacity = 4, .m_length = 3, .m_data = "mul"};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__15 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__15_value;
static const lean_string_object lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__16_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 4, .m_capacity = 4, .m_length = 3, .m_data = "ite"};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__16 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__16_value;
static const lean_string_object lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__17_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 33, .m_capacity = 33, .m_length = 32, .m_data = "unsupported Int query operator: "};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__17 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__17_value;
static const lean_string_object lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__18_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 36, .m_capacity = 36, .m_length = 35, .m_data = "ite expects exactly three arguments"};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__18 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__18_value;
static const lean_ctor_object lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__19_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 0}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__18_value)}};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__19 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__19_value;
static const lean_string_object lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__20_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 34, .m_capacity = 34, .m_length = 33, .m_data = "mul expects exactly two arguments"};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__20 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__20_value;
static const lean_ctor_object lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__21_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 0}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__20_value)}};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__21 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__21_value;
static const lean_string_object lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__22_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 62, .m_capacity = 62, .m_length = 61, .m_data = "nonlinear multiplication is outside the strict QF_LIA profile"};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__22 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__22_value;
static const lean_ctor_object lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__23_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 0}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__22_value)}};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__23 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__23_value;
static const lean_string_object lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__24_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 34, .m_capacity = 34, .m_length = 33, .m_data = "sub expects exactly two arguments"};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__24 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__24_value;
static const lean_ctor_object lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__25_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 0}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__24_value)}};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__25 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__25_value;
static const lean_string_object lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__26_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 34, .m_capacity = 34, .m_length = 33, .m_data = "add expects exactly two arguments"};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__26 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__26_value;
static const lean_ctor_object lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__27_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 0}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__26_value)}};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__27 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__27_value;
static const lean_string_object lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__28_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 33, .m_capacity = 33, .m_length = 32, .m_data = "neg expects exactly one argument"};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__28 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__28_value;
static const lean_ctor_object lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__29_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 0}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__28_value)}};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__29 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__29_value;
static const lean_string_object lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__30_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 30, .m_capacity = 30, .m_length = 29, .m_data = "symbol must have no arguments"};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__30 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__30_value;
static const lean_ctor_object lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__31_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 0}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__30_value)}};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__31 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__31_value;
static const lean_string_object lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__32_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 34, .m_capacity = 34, .m_length = 33, .m_data = "invalid integer symbol identifier"};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__32 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__32_value;
static const lean_ctor_object lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__33_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 0}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__32_value)}};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__33 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__33_value;
static const lean_string_object lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__34_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 39, .m_capacity = 39, .m_length = 38, .m_data = "integer literal must have no arguments"};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__34 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__34_value;
static const lean_ctor_object lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__35_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 0}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__34_value)}};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__35 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__35_value;
static const lean_string_object lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__36_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 5, .m_capacity = 5, .m_length = 4, .m_data = "Bool"};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__36 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__36_value;
static const lean_string_object lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__37_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 37, .m_capacity = 37, .m_length = 36, .m_data = "Boolean query node has non-Bool sort"};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__37 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__37_value;
static const lean_ctor_object lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__38_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 0}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__37_value)}};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__38 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__38_value;
static const lean_string_object lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__39_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 5, .m_capacity = 5, .m_length = 4, .m_data = "bool"};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__39 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__39_value;
static const lean_string_object lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__40_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 4, .m_capacity = 4, .m_length = 3, .m_data = "not"};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__40 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__40_value;
static const lean_string_object lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__41_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 3, .m_capacity = 3, .m_length = 2, .m_data = "eq"};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__41 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__41_value;
static const lean_string_object lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__42_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 3, .m_capacity = 3, .m_length = 2, .m_data = "lt"};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__42 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__42_value;
static const lean_string_object lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__43_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 3, .m_capacity = 3, .m_length = 2, .m_data = "le"};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__43 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__43_value;
static const lean_string_object lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__44_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 4, .m_capacity = 4, .m_length = 3, .m_data = "and"};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__44 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__44_value;
static const lean_string_object lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__45_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 3, .m_capacity = 3, .m_length = 2, .m_data = "or"};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__45 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__45_value;
static const lean_string_object lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__46_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 34, .m_capacity = 34, .m_length = 33, .m_data = "unsupported Bool query operator: "};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__46 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__46_value;
static const lean_string_object lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__47_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 34, .m_capacity = 34, .m_length = 33, .m_data = "or expects at least two arguments"};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__47 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__47_value;
static const lean_ctor_object lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__48_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 0}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__47_value)}};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__48 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__48_value;
static const lean_string_object lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__49_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 35, .m_capacity = 35, .m_length = 34, .m_data = "and expects at least two arguments"};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__49 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__49_value;
static const lean_ctor_object lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__50_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 0}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__49_value)}};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__50 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__50_value;
static const lean_string_object lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__51_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 33, .m_capacity = 33, .m_length = 32, .m_data = "le expects exactly two arguments"};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__51 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__51_value;
static const lean_ctor_object lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__52_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 0}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__51_value)}};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__52 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__52_value;
static const lean_string_object lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__53_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 33, .m_capacity = 33, .m_length = 32, .m_data = "lt expects exactly two arguments"};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__53 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__53_value;
static const lean_ctor_object lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__54_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 0}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__53_value)}};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__54 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__54_value;
static const lean_string_object lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__55_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 33, .m_capacity = 33, .m_length = 32, .m_data = "eq expects exactly two arguments"};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__55 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__55_value;
static const lean_ctor_object lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__56_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 0}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__55_value)}};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__56 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__56_value;
static const lean_string_object lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__57_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 33, .m_capacity = 33, .m_length = 32, .m_data = "eq operands have different sorts"};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__57 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__57_value;
static const lean_ctor_object lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__58_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 0}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__57_value)}};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__58 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__58_value;
static const lean_string_object lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__59_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 39, .m_capacity = 39, .m_length = 38, .m_data = "eq supports only Int and Bool operands"};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__59 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__59_value;
static const lean_ctor_object lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__60_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 0}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__59_value)}};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__60 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__60_value;
static const lean_string_object lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__61_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 33, .m_capacity = 33, .m_length = 32, .m_data = "not expects exactly one argument"};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__61 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__61_value;
static const lean_ctor_object lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__62_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 0}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__61_value)}};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__62 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__62_value;
static const lean_string_object lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__63_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 34, .m_capacity = 34, .m_length = 33, .m_data = "invalid Boolean symbol identifier"};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__63 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__63_value;
static const lean_ctor_object lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__64_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 0}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__63_value)}};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__64 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__64_value;
static const lean_string_object lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__65_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 39, .m_capacity = 39, .m_length = 38, .m_data = "Boolean literal must have no arguments"};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__65 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__65_value;
static const lean_ctor_object lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__66_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 0}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__65_value)}};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__66 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__66_value;
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm(uint8_t, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_mapM_loop___at___00LLMLang_LogosBinding_decodeQueryTerm_spec__0(uint8_t, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_mapM_loop___at___00LLMLang_LogosBinding_decodeQueryTerm_spec__0___boxed(lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___boxed(lean_object*, lean_object*);
static const lean_ctor_object lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_decodeWireDeclaration___closed__0_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*2 + 0, .m_other = 2, .m_tag = 1}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedDeclaration_repr___redArg___closed__10_value),((lean_object*)(((size_t)(0) << 1) | 1))}};
static const lean_object* lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_decodeWireDeclaration___closed__0 = (const lean_object*)&lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_decodeWireDeclaration___closed__0_value;
static const lean_ctor_object lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_decodeWireDeclaration___closed__1_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*2 + 0, .m_other = 2, .m_tag = 1}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedDeclaration_repr___redArg___closed__1_value),((lean_object*)&lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_decodeWireDeclaration___closed__0_value)}};
static const lean_object* lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_decodeWireDeclaration___closed__1 = (const lean_object*)&lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_decodeWireDeclaration___closed__1_value;
static const lean_string_object lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_decodeWireDeclaration___closed__2_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 37, .m_capacity = 37, .m_length = 36, .m_data = "invalid query declaration identifier"};
static const lean_object* lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_decodeWireDeclaration___closed__2 = (const lean_object*)&lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_decodeWireDeclaration___closed__2_value;
static const lean_ctor_object lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_decodeWireDeclaration___closed__3_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 0}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_decodeWireDeclaration___closed__2_value)}};
static const lean_object* lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_decodeWireDeclaration___closed__3 = (const lean_object*)&lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_decodeWireDeclaration___closed__3_value;
static const lean_string_object lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_decodeWireDeclaration___closed__4_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 43, .m_capacity = 43, .m_length = 42, .m_data = "query declaration sort must be Int or Bool"};
static const lean_object* lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_decodeWireDeclaration___closed__4 = (const lean_object*)&lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_decodeWireDeclaration___closed__4_value;
static const lean_ctor_object lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_decodeWireDeclaration___closed__5_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 0}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_decodeWireDeclaration___closed__4_value)}};
static const lean_object* lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_decodeWireDeclaration___closed__5 = (const lean_object*)&lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_decodeWireDeclaration___closed__5_value;
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_decodeWireDeclaration(lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_mapTR_loop___at___00LLMLang_LogosBinding_decodeCanonicalRelationalQuery_spec__1(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_mapM_loop___at___00LLMLang_LogosBinding_decodeCanonicalRelationalQuery_spec__0(lean_object*, lean_object*);
static const lean_string_object lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeCanonicalRelationalQuery___closed__0_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 64, .m_capacity = 64, .m_length = 63, .m_data = "factor_left and factor_right must be distinct valid identifiers"};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeCanonicalRelationalQuery___closed__0 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeCanonicalRelationalQuery___closed__0_value;
static const lean_ctor_object lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeCanonicalRelationalQuery___closed__1_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 0}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeCanonicalRelationalQuery___closed__0_value)}};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeCanonicalRelationalQuery___closed__1 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeCanonicalRelationalQuery___closed__1_value;
static const lean_string_object lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeCanonicalRelationalQuery___closed__2_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 7, .m_capacity = 7, .m_length = 6, .m_data = "schema"};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeCanonicalRelationalQuery___closed__2 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeCanonicalRelationalQuery___closed__2_value;
static const lean_string_object lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeCanonicalRelationalQuery___closed__3_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 7, .m_capacity = 7, .m_length = 6, .m_data = "factor"};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeCanonicalRelationalQuery___closed__3 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeCanonicalRelationalQuery___closed__3_value;
static const lean_string_object lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeCanonicalRelationalQuery___closed__4_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 12, .m_capacity = 12, .m_length = 11, .m_data = "factor_left"};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeCanonicalRelationalQuery___closed__4 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeCanonicalRelationalQuery___closed__4_value;
static const lean_string_object lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeCanonicalRelationalQuery___closed__5_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 13, .m_capacity = 13, .m_length = 12, .m_data = "factor_right"};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeCanonicalRelationalQuery___closed__5 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeCanonicalRelationalQuery___closed__5_value;
static const lean_string_object lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeCanonicalRelationalQuery___closed__6_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 13, .m_capacity = 13, .m_length = 12, .m_data = "declarations"};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeCanonicalRelationalQuery___closed__6 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeCanonicalRelationalQuery___closed__6_value;
static const lean_string_object lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeCanonicalRelationalQuery___closed__7_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 18, .m_capacity = 18, .m_length = 17, .m_data = "factor_difference"};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeCanonicalRelationalQuery___closed__7 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeCanonicalRelationalQuery___closed__7_value;
static const lean_string_object lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeCanonicalRelationalQuery___closed__8_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 20, .m_capacity = 20, .m_length = 19, .m_data = "observations_differ"};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeCanonicalRelationalQuery___closed__8 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeCanonicalRelationalQuery___closed__8_value;
static const lean_string_object lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeCanonicalRelationalQuery___closed__9_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 21, .m_capacity = 21, .m_length = 20, .m_data = "observation_contract"};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeCanonicalRelationalQuery___closed__9 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeCanonicalRelationalQuery___closed__9_value;
static const lean_ctor_object lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeCanonicalRelationalQuery___closed__10_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*2 + 0, .m_other = 2, .m_tag = 1}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeCanonicalRelationalQuery___closed__9_value),((lean_object*)(((size_t)(0) << 1) | 1))}};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeCanonicalRelationalQuery___closed__10 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeCanonicalRelationalQuery___closed__10_value;
static const lean_ctor_object lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeCanonicalRelationalQuery___closed__11_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*2 + 0, .m_other = 2, .m_tag = 1}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeCanonicalRelationalQuery___closed__8_value),((lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeCanonicalRelationalQuery___closed__10_value)}};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeCanonicalRelationalQuery___closed__11 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeCanonicalRelationalQuery___closed__11_value;
static const lean_ctor_object lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeCanonicalRelationalQuery___closed__12_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*2 + 0, .m_other = 2, .m_tag = 1}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeCanonicalRelationalQuery___closed__7_value),((lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeCanonicalRelationalQuery___closed__11_value)}};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeCanonicalRelationalQuery___closed__12 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeCanonicalRelationalQuery___closed__12_value;
static const lean_ctor_object lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeCanonicalRelationalQuery___closed__13_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*2 + 0, .m_other = 2, .m_tag = 1}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeCanonicalRelationalQuery___closed__6_value),((lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeCanonicalRelationalQuery___closed__12_value)}};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeCanonicalRelationalQuery___closed__13 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeCanonicalRelationalQuery___closed__13_value;
static const lean_ctor_object lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeCanonicalRelationalQuery___closed__14_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*2 + 0, .m_other = 2, .m_tag = 1}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeCanonicalRelationalQuery___closed__5_value),((lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeCanonicalRelationalQuery___closed__13_value)}};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeCanonicalRelationalQuery___closed__14 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeCanonicalRelationalQuery___closed__14_value;
static const lean_ctor_object lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeCanonicalRelationalQuery___closed__15_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*2 + 0, .m_other = 2, .m_tag = 1}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeCanonicalRelationalQuery___closed__4_value),((lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeCanonicalRelationalQuery___closed__14_value)}};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeCanonicalRelationalQuery___closed__15 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeCanonicalRelationalQuery___closed__15_value;
static const lean_ctor_object lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeCanonicalRelationalQuery___closed__16_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*2 + 0, .m_other = 2, .m_tag = 1}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeCanonicalRelationalQuery___closed__3_value),((lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeCanonicalRelationalQuery___closed__15_value)}};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeCanonicalRelationalQuery___closed__16 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeCanonicalRelationalQuery___closed__16_value;
static const lean_ctor_object lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeCanonicalRelationalQuery___closed__17_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*2 + 0, .m_other = 2, .m_tag = 1}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeCanonicalRelationalQuery___closed__2_value),((lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeCanonicalRelationalQuery___closed__16_value)}};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeCanonicalRelationalQuery___closed__17 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeCanonicalRelationalQuery___closed__17_value;
static const lean_string_object lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeCanonicalRelationalQuery___closed__18_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 34, .m_capacity = 34, .m_length = 33, .m_data = "llmlang.qf_lia.relational-query/2"};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeCanonicalRelationalQuery___closed__18 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeCanonicalRelationalQuery___closed__18_value;
static const lean_string_object lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeCanonicalRelationalQuery___closed__19_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 43, .m_capacity = 43, .m_length = 42, .m_data = "unsupported canonical query schema version"};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeCanonicalRelationalQuery___closed__19 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeCanonicalRelationalQuery___closed__19_value;
static const lean_ctor_object lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeCanonicalRelationalQuery___closed__20_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 0}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeCanonicalRelationalQuery___closed__19_value)}};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeCanonicalRelationalQuery___closed__20 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeCanonicalRelationalQuery___closed__20_value;
static const lean_string_object lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeCanonicalRelationalQuery___closed__21_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 34, .m_capacity = 34, .m_length = 33, .m_data = "factor must be a valid identifier"};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeCanonicalRelationalQuery___closed__21 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeCanonicalRelationalQuery___closed__21_value;
static const lean_ctor_object lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeCanonicalRelationalQuery___closed__22_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 0}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeCanonicalRelationalQuery___closed__21_value)}};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeCanonicalRelationalQuery___closed__22 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeCanonicalRelationalQuery___closed__22_value;
static const lean_string_object lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeCanonicalRelationalQuery___closed__23_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 38, .m_capacity = 38, .m_length = 37, .m_data = "duplicate canonical query declaration"};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeCanonicalRelationalQuery___closed__23 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeCanonicalRelationalQuery___closed__23_value;
static const lean_ctor_object lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeCanonicalRelationalQuery___closed__24_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 0}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeCanonicalRelationalQuery___closed__23_value)}};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeCanonicalRelationalQuery___closed__24 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeCanonicalRelationalQuery___closed__24_value;
static const lean_string_object lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeCanonicalRelationalQuery___closed__25_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 33, .m_capacity = 33, .m_length = 32, .m_data = "observation contract is required"};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeCanonicalRelationalQuery___closed__25 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeCanonicalRelationalQuery___closed__25_value;
static const lean_ctor_object lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeCanonicalRelationalQuery___closed__26_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 0}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeCanonicalRelationalQuery___closed__25_value)}};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeCanonicalRelationalQuery___closed__26 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeCanonicalRelationalQuery___closed__26_value;
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeCanonicalRelationalQuery(lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_mapTR_loop___at___00LLMLang_LogosBinding_bindDecodedQueryDeclarations_spec__0(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_bindDecodedQueryDeclarations(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_bindDecodedQueryDeclarations___boxed(lean_object*, lean_object*);
static const lean_string_object lp_llmlangLogosBinding_List_filterTR_loop___at___00__private_LLMLangLogosBinding_0__LLMLang_LogosBinding_queryFactorSort_spec__1___closed__0_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 3, .m_capacity = 3, .m_length = 2, .m_data = "_R"};
static const lean_object* lp_llmlangLogosBinding_List_filterTR_loop___at___00__private_LLMLangLogosBinding_0__LLMLang_LogosBinding_queryFactorSort_spec__1___closed__0 = (const lean_object*)&lp_llmlangLogosBinding_List_filterTR_loop___at___00__private_LLMLangLogosBinding_0__LLMLang_LogosBinding_queryFactorSort_spec__1___closed__0_value;
static const lean_string_object lp_llmlangLogosBinding_List_filterTR_loop___at___00__private_LLMLangLogosBinding_0__LLMLang_LogosBinding_queryFactorSort_spec__1___closed__1_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 3, .m_capacity = 3, .m_length = 2, .m_data = "_L"};
static const lean_object* lp_llmlangLogosBinding_List_filterTR_loop___at___00__private_LLMLangLogosBinding_0__LLMLang_LogosBinding_queryFactorSort_spec__1___closed__1 = (const lean_object*)&lp_llmlangLogosBinding_List_filterTR_loop___at___00__private_LLMLangLogosBinding_0__LLMLang_LogosBinding_queryFactorSort_spec__1___closed__1_value;
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_filterTR_loop___at___00__private_LLMLangLogosBinding_0__LLMLang_LogosBinding_queryFactorSort_spec__1(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_find_x3f___at___00__private_LLMLangLogosBinding_0__LLMLang_LogosBinding_queryFactorSort_spec__2(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_find_x3f___at___00__private_LLMLangLogosBinding_0__LLMLang_LogosBinding_queryFactorSort_spec__2___boxed(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_find_x3f___at___00__private_LLMLangLogosBinding_0__LLMLang_LogosBinding_queryFactorSort_spec__0(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_find_x3f___at___00__private_LLMLangLogosBinding_0__LLMLang_LogosBinding_queryFactorSort_spec__0___boxed(lean_object*, lean_object*);
static const lean_string_object lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_queryFactorSort___closed__0_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 71, .m_capacity = 71, .m_length = 70, .m_data = "factor pair does not follow the canonical left/right naming convention"};
static const lean_object* lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_queryFactorSort___closed__0 = (const lean_object*)&lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_queryFactorSort___closed__0_value;
static const lean_ctor_object lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_queryFactorSort___closed__1_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 0}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_queryFactorSort___closed__0_value)}};
static const lean_object* lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_queryFactorSort___closed__1 = (const lean_object*)&lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_queryFactorSort___closed__1_value;
static const lean_string_object lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_queryFactorSort___closed__2_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 46, .m_capacity = 46, .m_length = 45, .m_data = "factor pair declarations have different sorts"};
static const lean_object* lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_queryFactorSort___closed__2 = (const lean_object*)&lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_queryFactorSort___closed__2_value;
static const lean_ctor_object lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_queryFactorSort___closed__3_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 0}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_queryFactorSort___closed__2_value)}};
static const lean_object* lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_queryFactorSort___closed__3 = (const lean_object*)&lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_queryFactorSort___closed__3_value;
static const lean_string_object lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_queryFactorSort___closed__4_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 64, .m_capacity = 64, .m_length = 63, .m_data = "query must contain exactly one selected factor declaration pair"};
static const lean_object* lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_queryFactorSort___closed__4 = (const lean_object*)&lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_queryFactorSort___closed__4_value;
static const lean_ctor_object lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_queryFactorSort___closed__5_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 0}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_queryFactorSort___closed__4_value)}};
static const lean_object* lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_queryFactorSort___closed__5 = (const lean_object*)&lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_queryFactorSort___closed__5_value;
static const lean_string_object lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_queryFactorSort___closed__6_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 50, .m_capacity = 50, .m_length = 49, .m_data = "factor_right does not reference a declared symbol"};
static const lean_object* lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_queryFactorSort___closed__6 = (const lean_object*)&lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_queryFactorSort___closed__6_value;
static const lean_ctor_object lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_queryFactorSort___closed__7_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 0}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_queryFactorSort___closed__6_value)}};
static const lean_object* lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_queryFactorSort___closed__7 = (const lean_object*)&lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_queryFactorSort___closed__7_value;
static const lean_string_object lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_queryFactorSort___closed__8_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 49, .m_capacity = 49, .m_length = 48, .m_data = "factor_left does not reference a declared symbol"};
static const lean_object* lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_queryFactorSort___closed__8 = (const lean_object*)&lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_queryFactorSort___closed__8_value;
static const lean_ctor_object lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_queryFactorSort___closed__9_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 0}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_queryFactorSort___closed__8_value)}};
static const lean_object* lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_queryFactorSort___closed__9 = (const lean_object*)&lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_queryFactorSort___closed__9_value;
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_queryFactorSort(lean_object*);
static const lean_string_object lp_llmlangLogosBinding_LLMLang_LogosBinding_checkQueryAssumptions___closed__0_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 64, .m_capacity = 64, .m_length = 63, .m_data = "complete CPC assumption list differs from canonical query terms"};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_checkQueryAssumptions___closed__0 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_checkQueryAssumptions___closed__0_value;
static const lean_ctor_object lp_llmlangLogosBinding_LLMLang_LogosBinding_checkQueryAssumptions___closed__1_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 0}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_checkQueryAssumptions___closed__0_value)}};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_checkQueryAssumptions___closed__1 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosBinding_checkQueryAssumptions___closed__1_value;
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_checkQueryAssumptions(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_checkCanonicalQueryAssumptions(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_ExpectedSort_ctorIdx___impl(uint8_t v_x_1_){
_start:
{
lean_object* v___x_2_; lean_object* v___x_3_; 
v___x_2_ = lean_box(v_x_1_);
v___x_3_ = lean_obj_tag_nat(v___x_2_);
lean_dec(v___x_2_);
return v___x_3_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_ExpectedSort_ctorIdx___impl___boxed(lean_object* v_x_4_){
_start:
{
uint8_t v_x_4__boxed_5_; lean_object* v_res_6_; 
v_x_4__boxed_5_ = lean_unbox(v_x_4_);
v_res_6_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_ExpectedSort_ctorIdx___impl(v_x_4__boxed_5_);
return v_res_6_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_ExpectedSort_ctorElim___redArg(lean_object* v_k_7_){
_start:
{
lean_inc(v_k_7_);
return v_k_7_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_ExpectedSort_ctorElim___redArg___boxed(lean_object* v_k_8_){
_start:
{
lean_object* v_res_9_; 
v_res_9_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_ExpectedSort_ctorElim___redArg(v_k_8_);
lean_dec(v_k_8_);
return v_res_9_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_ExpectedSort_ctorElim(lean_object* v_motive_10_, lean_object* v_ctorIdx_11_, uint8_t v_t_12_, lean_object* v_h_13_, lean_object* v_k_14_){
_start:
{
lean_inc(v_k_14_);
return v_k_14_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_ExpectedSort_ctorElim___boxed(lean_object* v_motive_15_, lean_object* v_ctorIdx_16_, lean_object* v_t_17_, lean_object* v_h_18_, lean_object* v_k_19_){
_start:
{
uint8_t v_t_boxed_20_; lean_object* v_res_21_; 
v_t_boxed_20_ = lean_unbox(v_t_17_);
v_res_21_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_ExpectedSort_ctorElim(v_motive_15_, v_ctorIdx_16_, v_t_boxed_20_, v_h_18_, v_k_19_);
lean_dec(v_k_19_);
lean_dec(v_ctorIdx_16_);
return v_res_21_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_ExpectedSort_int_elim___redArg(lean_object* v_int_22_){
_start:
{
lean_inc(v_int_22_);
return v_int_22_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_ExpectedSort_int_elim___redArg___boxed(lean_object* v_int_23_){
_start:
{
lean_object* v_res_24_; 
v_res_24_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_ExpectedSort_int_elim___redArg(v_int_23_);
lean_dec(v_int_23_);
return v_res_24_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_ExpectedSort_int_elim(lean_object* v_motive_25_, uint8_t v_t_26_, lean_object* v_h_27_, lean_object* v_int_28_){
_start:
{
lean_inc(v_int_28_);
return v_int_28_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_ExpectedSort_int_elim___boxed(lean_object* v_motive_29_, lean_object* v_t_30_, lean_object* v_h_31_, lean_object* v_int_32_){
_start:
{
uint8_t v_t_boxed_33_; lean_object* v_res_34_; 
v_t_boxed_33_ = lean_unbox(v_t_30_);
v_res_34_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_ExpectedSort_int_elim(v_motive_29_, v_t_boxed_33_, v_h_31_, v_int_32_);
lean_dec(v_int_32_);
return v_res_34_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_ExpectedSort_bool_elim___redArg(lean_object* v_bool_35_){
_start:
{
lean_inc(v_bool_35_);
return v_bool_35_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_ExpectedSort_bool_elim___redArg___boxed(lean_object* v_bool_36_){
_start:
{
lean_object* v_res_37_; 
v_res_37_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_ExpectedSort_bool_elim___redArg(v_bool_36_);
lean_dec(v_bool_36_);
return v_res_37_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_ExpectedSort_bool_elim(lean_object* v_motive_38_, uint8_t v_t_39_, lean_object* v_h_40_, lean_object* v_bool_41_){
_start:
{
lean_inc(v_bool_41_);
return v_bool_41_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_ExpectedSort_bool_elim___boxed(lean_object* v_motive_42_, lean_object* v_t_43_, lean_object* v_h_44_, lean_object* v_bool_45_){
_start:
{
uint8_t v_t_boxed_46_; lean_object* v_res_47_; 
v_t_boxed_46_ = lean_unbox(v_t_43_);
v_res_47_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_ExpectedSort_bool_elim(v_motive_42_, v_t_boxed_46_, v_h_44_, v_bool_45_);
lean_dec(v_bool_45_);
return v_res_47_;
}
}
LEAN_EXPORT uint8_t lp_llmlangLogosBinding_LLMLang_LogosBinding_ExpectedSort_ofNat(lean_object* v_n_48_){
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
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_ExpectedSort_ofNat___boxed(lean_object* v_n_53_){
_start:
{
uint8_t v_res_54_; lean_object* v_r_55_; 
v_res_54_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_ExpectedSort_ofNat(v_n_53_);
lean_dec(v_n_53_);
v_r_55_ = lean_box(v_res_54_);
return v_r_55_;
}
}
LEAN_EXPORT uint8_t lp_llmlangLogosBinding_LLMLang_LogosBinding_instDecidableEqExpectedSort(uint8_t v_x_56_, uint8_t v_y_57_){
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
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_instDecidableEqExpectedSort___boxed(lean_object* v_x_63_, lean_object* v_y_64_){
_start:
{
uint8_t v_x_23__boxed_65_; uint8_t v_y_24__boxed_66_; uint8_t v_res_67_; lean_object* v_r_68_; 
v_x_23__boxed_65_ = lean_unbox(v_x_63_);
v_y_24__boxed_66_ = lean_unbox(v_y_64_);
v_res_67_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_instDecidableEqExpectedSort(v_x_23__boxed_65_, v_y_24__boxed_66_);
v_r_68_ = lean_box(v_res_67_);
return v_r_68_;
}
}
static lean_object* _init_lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedSort_repr___closed__4(void){
_start:
{
lean_object* v___x_75_; lean_object* v___x_76_; 
v___x_75_ = lean_unsigned_to_nat(2u);
v___x_76_ = lean_nat_to_int(v___x_75_);
return v___x_76_;
}
}
static lean_object* _init_lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedSort_repr___closed__5(void){
_start:
{
lean_object* v___x_77_; lean_object* v___x_78_; 
v___x_77_ = lean_unsigned_to_nat(1u);
v___x_78_ = lean_nat_to_int(v___x_77_);
return v___x_78_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedSort_repr(uint8_t v_x_79_, lean_object* v_prec_80_){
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
v___x_97_ = lean_obj_once(&lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedSort_repr___closed__4, &lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedSort_repr___closed__4_once, _init_lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedSort_repr___closed__4);
v___y_82_ = v___x_97_;
goto v___jp_81_;
}
else
{
lean_object* v___x_98_; 
v___x_98_ = lean_obj_once(&lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedSort_repr___closed__5, &lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedSort_repr___closed__5_once, _init_lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedSort_repr___closed__5);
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
v___x_101_ = lean_obj_once(&lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedSort_repr___closed__4, &lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedSort_repr___closed__4_once, _init_lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedSort_repr___closed__4);
v___y_89_ = v___x_101_;
goto v___jp_88_;
}
else
{
lean_object* v___x_102_; 
v___x_102_ = lean_obj_once(&lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedSort_repr___closed__5, &lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedSort_repr___closed__5_once, _init_lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedSort_repr___closed__5);
v___y_89_ = v___x_102_;
goto v___jp_88_;
}
}
v___jp_81_:
{
lean_object* v___x_83_; lean_object* v___x_84_; uint8_t v___x_85_; lean_object* v___x_86_; lean_object* v___x_87_; 
v___x_83_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedSort_repr___closed__1));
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
v___x_90_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedSort_repr___closed__3));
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
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedSort_repr___boxed(lean_object* v_x_103_, lean_object* v_prec_104_){
_start:
{
uint8_t v_x_117__boxed_105_; lean_object* v_res_106_; 
v_x_117__boxed_105_ = lean_unbox(v_x_103_);
v_res_106_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedSort_repr(v_x_117__boxed_105_, v_prec_104_);
lean_dec(v_prec_104_);
return v_res_106_;
}
}
LEAN_EXPORT uint8_t lp_llmlangLogosBinding_LLMLang_LogosBinding_instDecidableEqExpectedDeclaration_decEq(lean_object* v_x_109_, lean_object* v_x_110_){
_start:
{
lean_object* v_name_111_; uint8_t v_sort_112_; lean_object* v_name_113_; uint8_t v_sort_114_; uint8_t v___x_115_; 
v_name_111_ = lean_ctor_get(v_x_109_, 0);
v_sort_112_ = lean_ctor_get_uint8(v_x_109_, sizeof(void*)*1);
v_name_113_ = lean_ctor_get(v_x_110_, 0);
v_sort_114_ = lean_ctor_get_uint8(v_x_110_, sizeof(void*)*1);
v___x_115_ = lean_string_dec_eq(v_name_111_, v_name_113_);
if (v___x_115_ == 0)
{
return v___x_115_;
}
else
{
lean_object* v___x_116_; lean_object* v___x_117_; lean_object* v___x_118_; lean_object* v___x_119_; uint8_t v___x_120_; 
v___x_116_ = lean_box(v_sort_112_);
v___x_117_ = lean_obj_tag_nat(v___x_116_);
lean_dec(v___x_116_);
v___x_118_ = lean_box(v_sort_114_);
v___x_119_ = lean_obj_tag_nat(v___x_118_);
lean_dec(v___x_118_);
v___x_120_ = lean_nat_dec_eq(v___x_117_, v___x_119_);
return v___x_120_;
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_instDecidableEqExpectedDeclaration_decEq___boxed(lean_object* v_x_121_, lean_object* v_x_122_){
_start:
{
uint8_t v_res_123_; lean_object* v_r_124_; 
v_res_123_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_instDecidableEqExpectedDeclaration_decEq(v_x_121_, v_x_122_);
lean_dec_ref(v_x_122_);
lean_dec_ref(v_x_121_);
v_r_124_ = lean_box(v_res_123_);
return v_r_124_;
}
}
LEAN_EXPORT uint8_t lp_llmlangLogosBinding_LLMLang_LogosBinding_instDecidableEqExpectedDeclaration(lean_object* v_x_125_, lean_object* v_x_126_){
_start:
{
uint8_t v___x_127_; 
v___x_127_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_instDecidableEqExpectedDeclaration_decEq(v_x_125_, v_x_126_);
return v___x_127_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_instDecidableEqExpectedDeclaration___boxed(lean_object* v_x_128_, lean_object* v_x_129_){
_start:
{
uint8_t v_res_130_; lean_object* v_r_131_; 
v_res_130_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_instDecidableEqExpectedDeclaration(v_x_128_, v_x_129_);
lean_dec_ref(v_x_129_);
lean_dec_ref(v_x_128_);
v_r_131_ = lean_box(v_res_130_);
return v_r_131_;
}
}
static lean_object* _init_lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedDeclaration_repr___redArg___closed__7(void){
_start:
{
lean_object* v___x_145_; lean_object* v___x_146_; 
v___x_145_ = lean_unsigned_to_nat(8u);
v___x_146_ = lean_nat_to_int(v___x_145_);
return v___x_146_;
}
}
static lean_object* _init_lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedDeclaration_repr___redArg___closed__13(void){
_start:
{
lean_object* v___x_154_; lean_object* v___x_155_; 
v___x_154_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedDeclaration_repr___redArg___closed__0));
v___x_155_ = lean_string_length(v___x_154_);
return v___x_155_;
}
}
static lean_object* _init_lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedDeclaration_repr___redArg___closed__14(void){
_start:
{
lean_object* v___x_156_; lean_object* v___x_157_; 
v___x_156_ = lean_obj_once(&lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedDeclaration_repr___redArg___closed__13, &lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedDeclaration_repr___redArg___closed__13_once, _init_lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedDeclaration_repr___redArg___closed__13);
v___x_157_ = lean_nat_to_int(v___x_156_);
return v___x_157_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedDeclaration_repr___redArg(lean_object* v_x_162_){
_start:
{
lean_object* v_name_163_; uint8_t v_sort_164_; lean_object* v___x_166_; uint8_t v_isShared_167_; uint8_t v_isSharedCheck_198_; 
v_name_163_ = lean_ctor_get(v_x_162_, 0);
v_sort_164_ = lean_ctor_get_uint8(v_x_162_, sizeof(void*)*1);
v_isSharedCheck_198_ = !lean_is_exclusive(v_x_162_);
if (v_isSharedCheck_198_ == 0)
{
v___x_166_ = v_x_162_;
v_isShared_167_ = v_isSharedCheck_198_;
goto v_resetjp_165_;
}
else
{
lean_inc(v_name_163_);
lean_dec(v_x_162_);
v___x_166_ = lean_box(0);
v_isShared_167_ = v_isSharedCheck_198_;
goto v_resetjp_165_;
}
v_resetjp_165_:
{
lean_object* v___x_168_; lean_object* v___x_169_; lean_object* v___x_170_; lean_object* v___x_171_; lean_object* v___x_172_; lean_object* v___x_173_; uint8_t v___x_174_; lean_object* v___x_176_; 
v___x_168_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedDeclaration_repr___redArg___closed__5));
v___x_169_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedDeclaration_repr___redArg___closed__6));
v___x_170_ = lean_obj_once(&lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedDeclaration_repr___redArg___closed__7, &lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedDeclaration_repr___redArg___closed__7_once, _init_lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedDeclaration_repr___redArg___closed__7);
v___x_171_ = l_String_quote(v_name_163_);
v___x_172_ = lean_alloc_ctor(3, 1, 0);
lean_ctor_set(v___x_172_, 0, v___x_171_);
v___x_173_ = lean_alloc_ctor(4, 2, 0);
lean_ctor_set(v___x_173_, 0, v___x_170_);
lean_ctor_set(v___x_173_, 1, v___x_172_);
v___x_174_ = 0;
if (v_isShared_167_ == 0)
{
lean_ctor_set_tag(v___x_166_, 6);
lean_ctor_set(v___x_166_, 0, v___x_173_);
v___x_176_ = v___x_166_;
goto v_reusejp_175_;
}
else
{
lean_object* v_reuseFailAlloc_197_; 
v_reuseFailAlloc_197_ = lean_alloc_ctor(6, 1, 1);
lean_ctor_set(v_reuseFailAlloc_197_, 0, v___x_173_);
v___x_176_ = v_reuseFailAlloc_197_;
goto v_reusejp_175_;
}
v_reusejp_175_:
{
lean_object* v___x_177_; lean_object* v___x_178_; lean_object* v___x_179_; lean_object* v___x_180_; lean_object* v___x_181_; lean_object* v___x_182_; lean_object* v___x_183_; lean_object* v___x_184_; lean_object* v___x_185_; lean_object* v___x_186_; lean_object* v___x_187_; lean_object* v___x_188_; lean_object* v___x_189_; lean_object* v___x_190_; lean_object* v___x_191_; lean_object* v___x_192_; lean_object* v___x_193_; lean_object* v___x_194_; lean_object* v___x_195_; lean_object* v___x_196_; 
lean_ctor_set_uint8(v___x_176_, sizeof(void*)*1, v___x_174_);
v___x_177_ = lean_alloc_ctor(5, 2, 0);
lean_ctor_set(v___x_177_, 0, v___x_169_);
lean_ctor_set(v___x_177_, 1, v___x_176_);
v___x_178_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedDeclaration_repr___redArg___closed__9));
v___x_179_ = lean_alloc_ctor(5, 2, 0);
lean_ctor_set(v___x_179_, 0, v___x_177_);
lean_ctor_set(v___x_179_, 1, v___x_178_);
v___x_180_ = lean_box(1);
v___x_181_ = lean_alloc_ctor(5, 2, 0);
lean_ctor_set(v___x_181_, 0, v___x_179_);
lean_ctor_set(v___x_181_, 1, v___x_180_);
v___x_182_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedDeclaration_repr___redArg___closed__11));
v___x_183_ = lean_alloc_ctor(5, 2, 0);
lean_ctor_set(v___x_183_, 0, v___x_181_);
lean_ctor_set(v___x_183_, 1, v___x_182_);
v___x_184_ = lean_alloc_ctor(5, 2, 0);
lean_ctor_set(v___x_184_, 0, v___x_183_);
lean_ctor_set(v___x_184_, 1, v___x_168_);
v___x_185_ = lean_unsigned_to_nat(0u);
v___x_186_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedSort_repr(v_sort_164_, v___x_185_);
v___x_187_ = lean_alloc_ctor(4, 2, 0);
lean_ctor_set(v___x_187_, 0, v___x_170_);
lean_ctor_set(v___x_187_, 1, v___x_186_);
v___x_188_ = lean_alloc_ctor(6, 1, 1);
lean_ctor_set(v___x_188_, 0, v___x_187_);
lean_ctor_set_uint8(v___x_188_, sizeof(void*)*1, v___x_174_);
v___x_189_ = lean_alloc_ctor(5, 2, 0);
lean_ctor_set(v___x_189_, 0, v___x_184_);
lean_ctor_set(v___x_189_, 1, v___x_188_);
v___x_190_ = lean_obj_once(&lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedDeclaration_repr___redArg___closed__14, &lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedDeclaration_repr___redArg___closed__14_once, _init_lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedDeclaration_repr___redArg___closed__14);
v___x_191_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedDeclaration_repr___redArg___closed__15));
v___x_192_ = lean_alloc_ctor(5, 2, 0);
lean_ctor_set(v___x_192_, 0, v___x_191_);
lean_ctor_set(v___x_192_, 1, v___x_189_);
v___x_193_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedDeclaration_repr___redArg___closed__16));
v___x_194_ = lean_alloc_ctor(5, 2, 0);
lean_ctor_set(v___x_194_, 0, v___x_192_);
lean_ctor_set(v___x_194_, 1, v___x_193_);
v___x_195_ = lean_alloc_ctor(4, 2, 0);
lean_ctor_set(v___x_195_, 0, v___x_190_);
lean_ctor_set(v___x_195_, 1, v___x_194_);
v___x_196_ = lean_alloc_ctor(6, 1, 1);
lean_ctor_set(v___x_196_, 0, v___x_195_);
lean_ctor_set_uint8(v___x_196_, sizeof(void*)*1, v___x_174_);
return v___x_196_;
}
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedDeclaration_repr(lean_object* v_x_199_, lean_object* v_prec_200_){
_start:
{
lean_object* v___x_201_; 
v___x_201_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedDeclaration_repr___redArg(v_x_199_);
return v___x_201_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedDeclaration_repr___boxed(lean_object* v_x_202_, lean_object* v_prec_203_){
_start:
{
lean_object* v_res_204_; 
v_res_204_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedDeclaration_repr(v_x_202_, v_prec_203_);
lean_dec(v_prec_203_);
return v_res_204_;
}
}
static lean_object* _init_lp_llmlangLogosBinding_LLMLang_LogosBinding_parseProofEvidence___closed__1(void){
_start:
{
lean_object* v___x_210_; lean_object* v___x_211_; lean_object* v___x_212_; 
v___x_210_ = lean_box(0);
v___x_211_ = lean_unsigned_to_nat(16u);
v___x_212_ = lean_mk_array(v___x_211_, v___x_210_);
return v___x_212_;
}
}
static lean_object* _init_lp_llmlangLogosBinding_LLMLang_LogosBinding_parseProofEvidence___closed__2(void){
_start:
{
lean_object* v___x_213_; lean_object* v___x_214_; lean_object* v___x_215_; 
v___x_213_ = lean_obj_once(&lp_llmlangLogosBinding_LLMLang_LogosBinding_parseProofEvidence___closed__1, &lp_llmlangLogosBinding_LLMLang_LogosBinding_parseProofEvidence___closed__1_once, _init_lp_llmlangLogosBinding_LLMLang_LogosBinding_parseProofEvidence___closed__1);
v___x_214_ = lean_unsigned_to_nat(0u);
v___x_215_ = lean_alloc_ctor(0, 2, 0);
lean_ctor_set(v___x_215_, 0, v___x_214_);
lean_ctor_set(v___x_215_, 1, v___x_213_);
return v___x_215_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_parseProofEvidence(lean_object* v_proof_219_){
_start:
{
lean_object* v___x_220_; lean_object* v___x_221_; 
v___x_220_ = lean_alloc_closure((void*)(lp_Cpc_Logos_Sexp_Parser_manySexps_x21), 1, 0);
lean_inc_ref(v_proof_219_);
v___x_221_ = l_Std_Internal_Parsec_String_Parser_run___redArg(v___x_220_, v_proof_219_);
if (lean_obj_tag(v___x_221_) == 0)
{
lean_object* v_a_222_; lean_object* v___x_224_; uint8_t v_isShared_225_; uint8_t v_isSharedCheck_229_; 
lean_dec_ref(v_proof_219_);
v_a_222_ = lean_ctor_get(v___x_221_, 0);
v_isSharedCheck_229_ = !lean_is_exclusive(v___x_221_);
if (v_isSharedCheck_229_ == 0)
{
v___x_224_ = v___x_221_;
v_isShared_225_ = v_isSharedCheck_229_;
goto v_resetjp_223_;
}
else
{
lean_inc(v_a_222_);
lean_dec(v___x_221_);
v___x_224_ = lean_box(0);
v_isShared_225_ = v_isSharedCheck_229_;
goto v_resetjp_223_;
}
v_resetjp_223_:
{
lean_object* v___x_227_; 
if (v_isShared_225_ == 0)
{
v___x_227_ = v___x_224_;
goto v_reusejp_226_;
}
else
{
lean_object* v_reuseFailAlloc_228_; 
v_reuseFailAlloc_228_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v_reuseFailAlloc_228_, 0, v_a_222_);
v___x_227_ = v_reuseFailAlloc_228_;
goto v_reusejp_226_;
}
v_reusejp_226_:
{
return v___x_227_;
}
}
}
else
{
lean_object* v_a_230_; lean_object* v___x_231_; lean_object* v_ops_232_; lean_object* v_macros_233_; lean_object* v_parseLiteral_234_; lean_object* v_isType_235_; lean_object* v_wellTyped_236_; lean_object* v_mkUSort_237_; lean_object* v_mkUConst_238_; lean_object* v_apply_239_; lean_object* v_parseRule_240_; lean_object* v_mkAssumePush_241_; lean_object* v_mkStep_242_; lean_object* v_mkStepPop_243_; lean_object* v_mkCheckProven_244_; lean_object* v_mkCmdList_245_; lean_object* v_mkVar_246_; lean_object* v___x_247_; lean_object* v___x_248_; lean_object* v___x_249_; lean_object* v___x_250_; lean_object* v_idToPos_251_; lean_object* v_terms_252_; lean_object* v_ops_253_; lean_object* v_parametricSorts_254_; lean_object* v___x_256_; uint8_t v_isShared_257_; uint8_t v_isSharedCheck_303_; 
v_a_230_ = lean_ctor_get(v___x_221_, 0);
lean_inc(v_a_230_);
lean_dec_ref_known(v___x_221_, 1);
v___x_231_ = lp_Cpc_Eo_parserConfig;
v_ops_232_ = lean_ctor_get(v___x_231_, 0);
v_macros_233_ = lean_ctor_get(v___x_231_, 1);
v_parseLiteral_234_ = lean_ctor_get(v___x_231_, 2);
v_isType_235_ = lean_ctor_get(v___x_231_, 3);
v_wellTyped_236_ = lean_ctor_get(v___x_231_, 5);
v_mkUSort_237_ = lean_ctor_get(v___x_231_, 6);
v_mkUConst_238_ = lean_ctor_get(v___x_231_, 8);
v_apply_239_ = lean_ctor_get(v___x_231_, 9);
v_parseRule_240_ = lean_ctor_get(v___x_231_, 10);
v_mkAssumePush_241_ = lean_ctor_get(v___x_231_, 11);
v_mkStep_242_ = lean_ctor_get(v___x_231_, 12);
v_mkStepPop_243_ = lean_ctor_get(v___x_231_, 13);
v_mkCheckProven_244_ = lean_ctor_get(v___x_231_, 14);
v_mkCmdList_245_ = lean_ctor_get(v___x_231_, 15);
v_mkVar_246_ = lean_ctor_get(v___x_231_, 18);
v___x_247_ = lean_box(0);
v___x_248_ = lean_box(13);
lean_inc(v_mkVar_246_);
lean_inc(v_mkCmdList_245_);
lean_inc(v_mkCheckProven_244_);
lean_inc(v_mkStepPop_243_);
lean_inc(v_mkStep_242_);
lean_inc(v_mkAssumePush_241_);
lean_inc_ref(v_parseRule_240_);
lean_inc(v_apply_239_);
lean_inc(v_mkUConst_238_);
lean_inc(v_mkUSort_237_);
lean_inc_ref(v_wellTyped_236_);
lean_inc_ref(v_isType_235_);
lean_inc_ref(v_parseLiteral_234_);
lean_inc(v_macros_233_);
lean_inc_n(v_ops_232_, 2);
v___x_249_ = lean_alloc_ctor(0, 19, 0);
lean_ctor_set(v___x_249_, 0, v_ops_232_);
lean_ctor_set(v___x_249_, 1, v_macros_233_);
lean_ctor_set(v___x_249_, 2, v_parseLiteral_234_);
lean_ctor_set(v___x_249_, 3, v_isType_235_);
lean_ctor_set(v___x_249_, 4, v___x_248_);
lean_ctor_set(v___x_249_, 5, v_wellTyped_236_);
lean_ctor_set(v___x_249_, 6, v_mkUSort_237_);
lean_ctor_set(v___x_249_, 7, v___x_247_);
lean_ctor_set(v___x_249_, 8, v_mkUConst_238_);
lean_ctor_set(v___x_249_, 9, v_apply_239_);
lean_ctor_set(v___x_249_, 10, v_parseRule_240_);
lean_ctor_set(v___x_249_, 11, v_mkAssumePush_241_);
lean_ctor_set(v___x_249_, 12, v_mkStep_242_);
lean_ctor_set(v___x_249_, 13, v_mkStepPop_243_);
lean_ctor_set(v___x_249_, 14, v_mkCheckProven_244_);
lean_ctor_set(v___x_249_, 15, v_mkCmdList_245_);
lean_ctor_set(v___x_249_, 16, v___x_247_);
lean_ctor_set(v___x_249_, 17, v___x_247_);
lean_ctor_set(v___x_249_, 18, v_mkVar_246_);
v___x_250_ = lp_Cpc_Logos_Parser_State_ofOps___redArg(v_ops_232_);
v_idToPos_251_ = lean_ctor_get(v___x_250_, 4);
v_terms_252_ = lean_ctor_get(v___x_250_, 5);
v_ops_253_ = lean_ctor_get(v___x_250_, 8);
v_parametricSorts_254_ = lean_ctor_get(v___x_250_, 9);
v_isSharedCheck_303_ = !lean_is_exclusive(v___x_250_);
if (v_isSharedCheck_303_ == 0)
{
lean_object* v_unused_304_; lean_object* v_unused_305_; lean_object* v_unused_306_; lean_object* v_unused_307_; lean_object* v_unused_308_; lean_object* v_unused_309_; 
v_unused_304_ = lean_ctor_get(v___x_250_, 7);
lean_dec(v_unused_304_);
v_unused_305_ = lean_ctor_get(v___x_250_, 6);
lean_dec(v_unused_305_);
v_unused_306_ = lean_ctor_get(v___x_250_, 3);
lean_dec(v_unused_306_);
v_unused_307_ = lean_ctor_get(v___x_250_, 2);
lean_dec(v_unused_307_);
v_unused_308_ = lean_ctor_get(v___x_250_, 1);
lean_dec(v_unused_308_);
v_unused_309_ = lean_ctor_get(v___x_250_, 0);
lean_dec(v_unused_309_);
v___x_256_ = v___x_250_;
v_isShared_257_ = v_isSharedCheck_303_;
goto v_resetjp_255_;
}
else
{
lean_inc(v_parametricSorts_254_);
lean_inc(v_ops_253_);
lean_inc(v_terms_252_);
lean_inc(v_idToPos_251_);
lean_dec(v___x_250_);
v___x_256_ = lean_box(0);
v_isShared_257_ = v_isSharedCheck_303_;
goto v_resetjp_255_;
}
v_resetjp_255_:
{
lean_object* v___x_258_; lean_object* v___x_259_; lean_object* v___x_260_; lean_object* v___x_261_; lean_object* v___x_262_; lean_object* v___x_264_; 
v___x_258_ = lean_box(0);
v___x_259_ = lean_unsigned_to_nat(0u);
v___x_260_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_LogosBinding_parseProofEvidence___closed__0));
v___x_261_ = lean_obj_once(&lp_llmlangLogosBinding_LLMLang_LogosBinding_parseProofEvidence___closed__2, &lp_llmlangLogosBinding_LLMLang_LogosBinding_parseProofEvidence___closed__2_once, _init_lp_llmlangLogosBinding_LLMLang_LogosBinding_parseProofEvidence___closed__2);
v___x_262_ = lp_Cpc_List_forIn_x27_loop___at___00Std_DHashMap_Internal_Raw_u2080_Const_insertMany___at___00__private_Logos_Parser_Datatypes_0__Logos_Parser_parseConfigured___at___00Logos_Parser_parseProof___at___00Eo_parseProof_spec__0_spec__0_spec__1_spec__2___redArg(v_macros_233_, v___x_261_);
if (v_isShared_257_ == 0)
{
lean_ctor_set(v___x_256_, 7, v___x_258_);
lean_ctor_set(v___x_256_, 6, v___x_262_);
lean_ctor_set(v___x_256_, 3, v___x_258_);
lean_ctor_set(v___x_256_, 2, v___x_259_);
lean_ctor_set(v___x_256_, 1, v___x_259_);
lean_ctor_set(v___x_256_, 0, v___x_260_);
v___x_264_ = v___x_256_;
goto v_reusejp_263_;
}
else
{
lean_object* v_reuseFailAlloc_302_; 
v_reuseFailAlloc_302_ = lean_alloc_ctor(0, 10, 0);
lean_ctor_set(v_reuseFailAlloc_302_, 0, v___x_260_);
lean_ctor_set(v_reuseFailAlloc_302_, 1, v___x_259_);
lean_ctor_set(v_reuseFailAlloc_302_, 2, v___x_259_);
lean_ctor_set(v_reuseFailAlloc_302_, 3, v___x_258_);
lean_ctor_set(v_reuseFailAlloc_302_, 4, v_idToPos_251_);
lean_ctor_set(v_reuseFailAlloc_302_, 5, v_terms_252_);
lean_ctor_set(v_reuseFailAlloc_302_, 6, v___x_262_);
lean_ctor_set(v_reuseFailAlloc_302_, 7, v___x_258_);
lean_ctor_set(v_reuseFailAlloc_302_, 8, v_ops_253_);
lean_ctor_set(v_reuseFailAlloc_302_, 9, v_parametricSorts_254_);
v___x_264_ = v_reuseFailAlloc_302_;
goto v_reusejp_263_;
}
v_reusejp_263_:
{
lean_object* v___x_265_; 
v___x_265_ = lp_Cpc_Logos_Parser_parseCommands___redArg(v___x_249_, v_a_230_, v___x_264_);
lean_dec(v_a_230_);
if (lean_obj_tag(v___x_265_) == 0)
{
lean_object* v_a_266_; lean_object* v___x_268_; uint8_t v_isShared_269_; uint8_t v_isSharedCheck_273_; 
lean_dec_ref(v_proof_219_);
v_a_266_ = lean_ctor_get(v___x_265_, 0);
v_isSharedCheck_273_ = !lean_is_exclusive(v___x_265_);
if (v_isSharedCheck_273_ == 0)
{
v___x_268_ = v___x_265_;
v_isShared_269_ = v_isSharedCheck_273_;
goto v_resetjp_267_;
}
else
{
lean_inc(v_a_266_);
lean_dec(v___x_265_);
v___x_268_ = lean_box(0);
v_isShared_269_ = v_isSharedCheck_273_;
goto v_resetjp_267_;
}
v_resetjp_267_:
{
lean_object* v___x_271_; 
if (v_isShared_269_ == 0)
{
v___x_271_ = v___x_268_;
goto v_reusejp_270_;
}
else
{
lean_object* v_reuseFailAlloc_272_; 
v_reuseFailAlloc_272_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v_reuseFailAlloc_272_, 0, v_a_266_);
v___x_271_ = v_reuseFailAlloc_272_;
goto v_reusejp_270_;
}
v_reusejp_270_:
{
return v___x_271_;
}
}
}
else
{
lean_object* v_a_274_; lean_object* v_fst_275_; lean_object* v_snd_276_; lean_object* v_fst_277_; lean_object* v_snd_278_; lean_object* v___x_279_; 
v_a_274_ = lean_ctor_get(v___x_265_, 0);
lean_inc(v_a_274_);
lean_dec_ref_known(v___x_265_, 1);
v_fst_275_ = lean_ctor_get(v_a_274_, 0);
lean_inc(v_fst_275_);
v_snd_276_ = lean_ctor_get(v_a_274_, 1);
lean_inc(v_snd_276_);
lean_dec(v_a_274_);
v_fst_277_ = lean_ctor_get(v_fst_275_, 0);
lean_inc(v_fst_277_);
v_snd_278_ = lean_ctor_get(v_fst_275_, 1);
lean_inc(v_snd_278_);
lean_dec(v_fst_275_);
v___x_279_ = lp_Cpc_Eo_parseProof(v_proof_219_);
if (lean_obj_tag(v___x_279_) == 0)
{
lean_object* v_a_280_; lean_object* v___x_282_; uint8_t v_isShared_283_; uint8_t v_isSharedCheck_287_; 
lean_dec(v_snd_278_);
lean_dec(v_fst_277_);
lean_dec(v_snd_276_);
v_a_280_ = lean_ctor_get(v___x_279_, 0);
v_isSharedCheck_287_ = !lean_is_exclusive(v___x_279_);
if (v_isSharedCheck_287_ == 0)
{
v___x_282_ = v___x_279_;
v_isShared_283_ = v_isSharedCheck_287_;
goto v_resetjp_281_;
}
else
{
lean_inc(v_a_280_);
lean_dec(v___x_279_);
v___x_282_ = lean_box(0);
v_isShared_283_ = v_isSharedCheck_287_;
goto v_resetjp_281_;
}
v_resetjp_281_:
{
lean_object* v___x_285_; 
if (v_isShared_283_ == 0)
{
v___x_285_ = v___x_282_;
goto v_reusejp_284_;
}
else
{
lean_object* v_reuseFailAlloc_286_; 
v_reuseFailAlloc_286_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v_reuseFailAlloc_286_, 0, v_a_280_);
v___x_285_ = v_reuseFailAlloc_286_;
goto v_reusejp_284_;
}
v_reusejp_284_:
{
return v___x_285_;
}
}
}
else
{
lean_object* v_a_288_; lean_object* v___x_290_; uint8_t v_isShared_291_; uint8_t v_isSharedCheck_301_; 
v_a_288_ = lean_ctor_get(v___x_279_, 0);
v_isSharedCheck_301_ = !lean_is_exclusive(v___x_279_);
if (v_isSharedCheck_301_ == 0)
{
v___x_290_ = v___x_279_;
v_isShared_291_ = v_isSharedCheck_301_;
goto v_resetjp_289_;
}
else
{
lean_inc(v_a_288_);
lean_dec(v___x_279_);
v___x_290_ = lean_box(0);
v_isShared_291_ = v_isSharedCheck_301_;
goto v_resetjp_289_;
}
v_resetjp_289_:
{
lean_object* v_fst_292_; lean_object* v_snd_293_; lean_object* v___x_294_; uint8_t v___x_295_; 
v_fst_292_ = lean_ctor_get(v_a_288_, 0);
lean_inc(v_fst_292_);
v_snd_293_ = lean_ctor_get(v_a_288_, 1);
lean_inc(v_snd_293_);
lean_dec(v_a_288_);
v___x_294_ = lean_alloc_closure((void*)(lp_Cpc_Eo_instDecidableEqTerm___boxed), 2, 0);
lean_inc(v_fst_277_);
v___x_295_ = l_instDecidableEqList___redArg(v___x_294_, v_fst_277_, v_fst_292_);
if (v___x_295_ == 0)
{
lean_object* v___x_296_; 
lean_dec(v_snd_293_);
lean_del_object(v___x_290_);
lean_dec(v_snd_278_);
lean_dec(v_fst_277_);
lean_dec(v_snd_276_);
v___x_296_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_LogosBinding_parseProofEvidence___closed__4));
return v___x_296_;
}
else
{
lean_object* v___x_297_; lean_object* v___x_299_; 
v___x_297_ = lean_alloc_ctor(0, 4, 0);
lean_ctor_set(v___x_297_, 0, v_fst_277_);
lean_ctor_set(v___x_297_, 1, v_snd_293_);
lean_ctor_set(v___x_297_, 2, v_snd_278_);
lean_ctor_set(v___x_297_, 3, v_snd_276_);
if (v_isShared_291_ == 0)
{
lean_ctor_set(v___x_290_, 0, v___x_297_);
v___x_299_ = v___x_290_;
goto v_reusejp_298_;
}
else
{
lean_object* v_reuseFailAlloc_300_; 
v_reuseFailAlloc_300_ = lean_alloc_ctor(1, 1, 0);
lean_ctor_set(v_reuseFailAlloc_300_, 0, v___x_297_);
v___x_299_ = v_reuseFailAlloc_300_;
goto v_reusejp_298_;
}
v_reusejp_298_:
{
return v___x_299_;
}
}
}
}
}
}
}
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_parseProofWithState(lean_object* v_proof_310_){
_start:
{
lean_object* v___x_311_; 
v___x_311_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_parseProofEvidence(v_proof_310_);
if (lean_obj_tag(v___x_311_) == 0)
{
lean_object* v_a_312_; lean_object* v___x_314_; uint8_t v_isShared_315_; uint8_t v_isSharedCheck_319_; 
v_a_312_ = lean_ctor_get(v___x_311_, 0);
v_isSharedCheck_319_ = !lean_is_exclusive(v___x_311_);
if (v_isSharedCheck_319_ == 0)
{
v___x_314_ = v___x_311_;
v_isShared_315_ = v_isSharedCheck_319_;
goto v_resetjp_313_;
}
else
{
lean_inc(v_a_312_);
lean_dec(v___x_311_);
v___x_314_ = lean_box(0);
v_isShared_315_ = v_isSharedCheck_319_;
goto v_resetjp_313_;
}
v_resetjp_313_:
{
lean_object* v___x_317_; 
if (v_isShared_315_ == 0)
{
v___x_317_ = v___x_314_;
goto v_reusejp_316_;
}
else
{
lean_object* v_reuseFailAlloc_318_; 
v_reuseFailAlloc_318_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v_reuseFailAlloc_318_, 0, v_a_312_);
v___x_317_ = v_reuseFailAlloc_318_;
goto v_reusejp_316_;
}
v_reusejp_316_:
{
return v___x_317_;
}
}
}
else
{
lean_object* v_a_320_; lean_object* v___x_322_; uint8_t v_isShared_323_; uint8_t v_isSharedCheck_332_; 
v_a_320_ = lean_ctor_get(v___x_311_, 0);
v_isSharedCheck_332_ = !lean_is_exclusive(v___x_311_);
if (v_isSharedCheck_332_ == 0)
{
v___x_322_ = v___x_311_;
v_isShared_323_ = v_isSharedCheck_332_;
goto v_resetjp_321_;
}
else
{
lean_inc(v_a_320_);
lean_dec(v___x_311_);
v___x_322_ = lean_box(0);
v_isShared_323_ = v_isSharedCheck_332_;
goto v_resetjp_321_;
}
v_resetjp_321_:
{
lean_object* v_assumptions_324_; lean_object* v_stateCommands_325_; lean_object* v_state_326_; lean_object* v___x_327_; lean_object* v___x_328_; lean_object* v___x_330_; 
v_assumptions_324_ = lean_ctor_get(v_a_320_, 0);
lean_inc(v_assumptions_324_);
v_stateCommands_325_ = lean_ctor_get(v_a_320_, 2);
lean_inc(v_stateCommands_325_);
v_state_326_ = lean_ctor_get(v_a_320_, 3);
lean_inc_ref(v_state_326_);
lean_dec(v_a_320_);
v___x_327_ = lean_alloc_ctor(0, 2, 0);
lean_ctor_set(v___x_327_, 0, v_stateCommands_325_);
lean_ctor_set(v___x_327_, 1, v_state_326_);
v___x_328_ = lean_alloc_ctor(0, 2, 0);
lean_ctor_set(v___x_328_, 0, v_assumptions_324_);
lean_ctor_set(v___x_328_, 1, v___x_327_);
if (v_isShared_323_ == 0)
{
lean_ctor_set(v___x_322_, 0, v___x_328_);
v___x_330_ = v___x_322_;
goto v_reusejp_329_;
}
else
{
lean_object* v_reuseFailAlloc_331_; 
v_reuseFailAlloc_331_ = lean_alloc_ctor(1, 1, 0);
lean_ctor_set(v_reuseFailAlloc_331_, 0, v___x_328_);
v___x_330_ = v_reuseFailAlloc_331_;
goto v_reusejp_329_;
}
v_reusejp_329_:
{
return v___x_330_;
}
}
}
}
}
LEAN_EXPORT uint8_t lp_llmlangLogosBinding_LLMLang_LogosBinding_hasExpectedSort(lean_object* v_x_333_, uint8_t v_x_334_){
_start:
{
if (lean_obj_tag(v_x_333_) == 24)
{
lean_object* v_a_335_; 
v_a_335_ = lean_ctor_get(v_x_333_, 1);
switch(lean_obj_tag(v_a_335_))
{
case 7:
{
if (v_x_334_ == 1)
{
uint8_t v___x_336_; 
v___x_336_ = 1;
return v___x_336_;
}
else
{
uint8_t v___x_337_; 
v___x_337_ = 0;
return v___x_337_;
}
}
case 0:
{
uint8_t v_a_338_; 
v_a_338_ = lean_ctor_get_uint8(v_a_335_, 0);
if (v_a_338_ == 0)
{
if (v_x_334_ == 0)
{
uint8_t v___x_339_; 
v___x_339_ = 1;
return v___x_339_;
}
else
{
uint8_t v___x_340_; 
v___x_340_ = 0;
return v___x_340_;
}
}
else
{
uint8_t v___x_341_; 
v___x_341_ = 0;
return v___x_341_;
}
}
default: 
{
uint8_t v___x_342_; 
v___x_342_ = 0;
return v___x_342_;
}
}
}
else
{
uint8_t v___x_343_; 
v___x_343_ = 0;
return v___x_343_;
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_hasExpectedSort___boxed(lean_object* v_x_344_, lean_object* v_x_345_){
_start:
{
uint8_t v_x_45__boxed_346_; uint8_t v_res_347_; lean_object* v_r_348_; 
v_x_45__boxed_346_ = lean_unbox(v_x_345_);
v_res_347_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_hasExpectedSort(v_x_344_, v_x_45__boxed_346_);
lean_dec(v_x_344_);
v_r_348_ = lean_box(v_res_347_);
return v_r_348_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_lookupDeclaration(lean_object* v_state_352_, lean_object* v_declaration_353_){
_start:
{
lean_object* v_terms_354_; lean_object* v_name_355_; uint8_t v_sort_356_; lean_object* v___x_361_; lean_object* v___x_362_; 
v_terms_354_ = lean_ctor_get(v_state_352_, 5);
v_name_355_ = lean_ctor_get(v_declaration_353_, 0);
v_sort_356_ = lean_ctor_get_uint8(v_declaration_353_, sizeof(void*)*1);
v___x_361_ = lean_box(0);
v___x_362_ = lp_Cpc_Std_DHashMap_Internal_Raw_u2080_Const_getD___at___00Logos_Parser_State_ofOps_spec__0___redArg(v_terms_354_, v_name_355_, v___x_361_);
if (lean_obj_tag(v___x_362_) == 0)
{
lean_object* v___x_363_; lean_object* v___x_364_; lean_object* v___x_365_; 
v___x_363_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_LogosBinding_lookupDeclaration___closed__1));
v___x_364_ = lean_string_append(v___x_363_, v_name_355_);
v___x_365_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v___x_365_, 0, v___x_364_);
return v___x_365_;
}
else
{
lean_object* v_head_366_; 
v_head_366_ = lean_ctor_get(v___x_362_, 0);
lean_inc(v_head_366_);
if (lean_obj_tag(v_head_366_) == 24)
{
lean_object* v_tail_367_; 
v_tail_367_ = lean_ctor_get(v___x_362_, 1);
lean_inc(v_tail_367_);
lean_dec_ref_known(v___x_362_, 2);
if (lean_obj_tag(v_tail_367_) == 0)
{
uint8_t v___x_368_; 
v___x_368_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_hasExpectedSort(v_head_366_, v_sort_356_);
if (v___x_368_ == 0)
{
lean_object* v___x_369_; lean_object* v___x_370_; lean_object* v___x_371_; 
lean_dec_ref_known(v_head_366_, 2);
v___x_369_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_LogosBinding_lookupDeclaration___closed__2));
v___x_370_ = lean_string_append(v___x_369_, v_name_355_);
v___x_371_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v___x_371_, 0, v___x_370_);
return v___x_371_;
}
else
{
lean_object* v___x_372_; 
v___x_372_ = lean_alloc_ctor(1, 1, 0);
lean_ctor_set(v___x_372_, 0, v_head_366_);
return v___x_372_;
}
}
else
{
lean_dec(v_tail_367_);
lean_dec_ref_known(v_head_366_, 2);
goto v___jp_357_;
}
}
else
{
lean_dec_ref_known(v___x_362_, 2);
lean_dec(v_head_366_);
goto v___jp_357_;
}
}
v___jp_357_:
{
lean_object* v___x_358_; lean_object* v___x_359_; lean_object* v___x_360_; 
v___x_358_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_LogosBinding_lookupDeclaration___closed__0));
v___x_359_ = lean_string_append(v___x_358_, v_name_355_);
v___x_360_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v___x_360_, 0, v___x_359_);
return v___x_360_;
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_lookupDeclaration___boxed(lean_object* v_state_373_, lean_object* v_declaration_374_){
_start:
{
lean_object* v_res_375_; 
v_res_375_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_lookupDeclaration(v_state_373_, v_declaration_374_);
lean_dec_ref(v_declaration_374_);
lean_dec_ref(v_state_373_);
return v_res_375_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_mapM_loop___at___00LLMLang_LogosBinding_bindExpectedDeclarations_spec__0(lean_object* v_state_376_, lean_object* v_x_377_, lean_object* v_x_378_){
_start:
{
if (lean_obj_tag(v_x_377_) == 0)
{
lean_object* v___x_379_; lean_object* v___x_380_; 
v___x_379_ = l_List_reverse___redArg(v_x_378_);
v___x_380_ = lean_alloc_ctor(1, 1, 0);
lean_ctor_set(v___x_380_, 0, v___x_379_);
return v___x_380_;
}
else
{
lean_object* v_head_381_; lean_object* v_tail_382_; lean_object* v___x_384_; uint8_t v_isShared_385_; uint8_t v_isSharedCheck_402_; 
v_head_381_ = lean_ctor_get(v_x_377_, 0);
v_tail_382_ = lean_ctor_get(v_x_377_, 1);
v_isSharedCheck_402_ = !lean_is_exclusive(v_x_377_);
if (v_isSharedCheck_402_ == 0)
{
v___x_384_ = v_x_377_;
v_isShared_385_ = v_isSharedCheck_402_;
goto v_resetjp_383_;
}
else
{
lean_inc(v_tail_382_);
lean_inc(v_head_381_);
lean_dec(v_x_377_);
v___x_384_ = lean_box(0);
v_isShared_385_ = v_isSharedCheck_402_;
goto v_resetjp_383_;
}
v_resetjp_383_:
{
lean_object* v___x_386_; 
v___x_386_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_lookupDeclaration(v_state_376_, v_head_381_);
if (lean_obj_tag(v___x_386_) == 0)
{
lean_object* v_a_387_; lean_object* v___x_389_; uint8_t v_isShared_390_; uint8_t v_isSharedCheck_394_; 
lean_del_object(v___x_384_);
lean_dec(v_tail_382_);
lean_dec(v_head_381_);
lean_dec(v_x_378_);
v_a_387_ = lean_ctor_get(v___x_386_, 0);
v_isSharedCheck_394_ = !lean_is_exclusive(v___x_386_);
if (v_isSharedCheck_394_ == 0)
{
v___x_389_ = v___x_386_;
v_isShared_390_ = v_isSharedCheck_394_;
goto v_resetjp_388_;
}
else
{
lean_inc(v_a_387_);
lean_dec(v___x_386_);
v___x_389_ = lean_box(0);
v_isShared_390_ = v_isSharedCheck_394_;
goto v_resetjp_388_;
}
v_resetjp_388_:
{
lean_object* v___x_392_; 
if (v_isShared_390_ == 0)
{
v___x_392_ = v___x_389_;
goto v_reusejp_391_;
}
else
{
lean_object* v_reuseFailAlloc_393_; 
v_reuseFailAlloc_393_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v_reuseFailAlloc_393_, 0, v_a_387_);
v___x_392_ = v_reuseFailAlloc_393_;
goto v_reusejp_391_;
}
v_reusejp_391_:
{
return v___x_392_;
}
}
}
else
{
lean_object* v_a_395_; lean_object* v_name_396_; lean_object* v___x_397_; lean_object* v___x_399_; 
v_a_395_ = lean_ctor_get(v___x_386_, 0);
lean_inc(v_a_395_);
lean_dec_ref_known(v___x_386_, 1);
v_name_396_ = lean_ctor_get(v_head_381_, 0);
lean_inc_ref(v_name_396_);
lean_dec(v_head_381_);
v___x_397_ = lean_alloc_ctor(0, 2, 0);
lean_ctor_set(v___x_397_, 0, v_name_396_);
lean_ctor_set(v___x_397_, 1, v_a_395_);
if (v_isShared_385_ == 0)
{
lean_ctor_set(v___x_384_, 1, v_x_378_);
lean_ctor_set(v___x_384_, 0, v___x_397_);
v___x_399_ = v___x_384_;
goto v_reusejp_398_;
}
else
{
lean_object* v_reuseFailAlloc_401_; 
v_reuseFailAlloc_401_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v_reuseFailAlloc_401_, 0, v___x_397_);
lean_ctor_set(v_reuseFailAlloc_401_, 1, v_x_378_);
v___x_399_ = v_reuseFailAlloc_401_;
goto v_reusejp_398_;
}
v_reusejp_398_:
{
v_x_377_ = v_tail_382_;
v_x_378_ = v___x_399_;
goto _start;
}
}
}
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_mapM_loop___at___00LLMLang_LogosBinding_bindExpectedDeclarations_spec__0___boxed(lean_object* v_state_403_, lean_object* v_x_404_, lean_object* v_x_405_){
_start:
{
lean_object* v_res_406_; 
v_res_406_ = lp_llmlangLogosBinding_List_mapM_loop___at___00LLMLang_LogosBinding_bindExpectedDeclarations_spec__0(v_state_403_, v_x_404_, v_x_405_);
lean_dec_ref(v_state_403_);
return v_res_406_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_Std_DHashMap_Internal_AssocList_foldrM___at___00LLMLang_LogosBinding_bindExpectedDeclarations_spec__2(lean_object* v_x_407_, lean_object* v_x_408_){
_start:
{
if (lean_obj_tag(v_x_408_) == 0)
{
lean_inc(v_x_407_);
return v_x_407_;
}
else
{
lean_object* v_key_409_; lean_object* v_value_410_; lean_object* v_tail_411_; lean_object* v___x_412_; lean_object* v___x_413_; lean_object* v___x_414_; 
v_key_409_ = lean_ctor_get(v_x_408_, 0);
v_value_410_ = lean_ctor_get(v_x_408_, 1);
v_tail_411_ = lean_ctor_get(v_x_408_, 2);
v___x_412_ = lp_llmlangLogosBinding_Std_DHashMap_Internal_AssocList_foldrM___at___00LLMLang_LogosBinding_bindExpectedDeclarations_spec__2(v_x_407_, v_tail_411_);
lean_inc(v_value_410_);
lean_inc(v_key_409_);
v___x_413_ = lean_alloc_ctor(0, 2, 0);
lean_ctor_set(v___x_413_, 0, v_key_409_);
lean_ctor_set(v___x_413_, 1, v_value_410_);
v___x_414_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v___x_414_, 0, v___x_413_);
lean_ctor_set(v___x_414_, 1, v___x_412_);
return v___x_414_;
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_Std_DHashMap_Internal_AssocList_foldrM___at___00LLMLang_LogosBinding_bindExpectedDeclarations_spec__2___boxed(lean_object* v_x_415_, lean_object* v_x_416_){
_start:
{
lean_object* v_res_417_; 
v_res_417_ = lp_llmlangLogosBinding_Std_DHashMap_Internal_AssocList_foldrM___at___00LLMLang_LogosBinding_bindExpectedDeclarations_spec__2(v_x_415_, v_x_416_);
lean_dec(v_x_416_);
lean_dec(v_x_415_);
return v_res_417_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_Init_Data_Array_Basic_0__Array_foldrMUnsafe_fold___at___00LLMLang_LogosBinding_bindExpectedDeclarations_spec__3(lean_object* v_as_418_, size_t v_i_419_, size_t v_stop_420_, lean_object* v_b_421_){
_start:
{
uint8_t v___x_422_; 
v___x_422_ = lean_usize_dec_eq(v_i_419_, v_stop_420_);
if (v___x_422_ == 0)
{
size_t v___x_423_; size_t v___x_424_; lean_object* v___x_425_; lean_object* v___x_426_; 
v___x_423_ = ((size_t)1ULL);
v___x_424_ = lean_usize_sub(v_i_419_, v___x_423_);
v___x_425_ = lean_array_uget_borrowed(v_as_418_, v___x_424_);
v___x_426_ = lp_llmlangLogosBinding_Std_DHashMap_Internal_AssocList_foldrM___at___00LLMLang_LogosBinding_bindExpectedDeclarations_spec__2(v_b_421_, v___x_425_);
lean_dec(v_b_421_);
v_i_419_ = v___x_424_;
v_b_421_ = v___x_426_;
goto _start;
}
else
{
return v_b_421_;
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_Init_Data_Array_Basic_0__Array_foldrMUnsafe_fold___at___00LLMLang_LogosBinding_bindExpectedDeclarations_spec__3___boxed(lean_object* v_as_428_, lean_object* v_i_429_, lean_object* v_stop_430_, lean_object* v_b_431_){
_start:
{
size_t v_i_boxed_432_; size_t v_stop_boxed_433_; lean_object* v_res_434_; 
v_i_boxed_432_ = lean_unbox_usize(v_i_429_);
lean_dec(v_i_429_);
v_stop_boxed_433_ = lean_unbox_usize(v_stop_430_);
lean_dec(v_stop_430_);
v_res_434_ = lp_llmlangLogosBinding___private_Init_Data_Array_Basic_0__Array_foldrMUnsafe_fold___at___00LLMLang_LogosBinding_bindExpectedDeclarations_spec__3(v_as_428_, v_i_boxed_432_, v_stop_boxed_433_, v_b_431_);
lean_dec_ref(v_as_428_);
return v_res_434_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_mapTR_loop___at___00LLMLang_LogosBinding_bindExpectedDeclarations_spec__1(lean_object* v_a_435_, lean_object* v_a_436_){
_start:
{
if (lean_obj_tag(v_a_435_) == 0)
{
lean_object* v___x_437_; 
v___x_437_ = l_List_reverse___redArg(v_a_436_);
return v___x_437_;
}
else
{
lean_object* v_head_438_; lean_object* v_tail_439_; lean_object* v___x_441_; uint8_t v_isShared_442_; uint8_t v_isSharedCheck_448_; 
v_head_438_ = lean_ctor_get(v_a_435_, 0);
v_tail_439_ = lean_ctor_get(v_a_435_, 1);
v_isSharedCheck_448_ = !lean_is_exclusive(v_a_435_);
if (v_isSharedCheck_448_ == 0)
{
v___x_441_ = v_a_435_;
v_isShared_442_ = v_isSharedCheck_448_;
goto v_resetjp_440_;
}
else
{
lean_inc(v_tail_439_);
lean_inc(v_head_438_);
lean_dec(v_a_435_);
v___x_441_ = lean_box(0);
v_isShared_442_ = v_isSharedCheck_448_;
goto v_resetjp_440_;
}
v_resetjp_440_:
{
lean_object* v_name_443_; lean_object* v___x_445_; 
v_name_443_ = lean_ctor_get(v_head_438_, 0);
lean_inc_ref(v_name_443_);
lean_dec(v_head_438_);
if (v_isShared_442_ == 0)
{
lean_ctor_set(v___x_441_, 1, v_a_436_);
lean_ctor_set(v___x_441_, 0, v_name_443_);
v___x_445_ = v___x_441_;
goto v_reusejp_444_;
}
else
{
lean_object* v_reuseFailAlloc_447_; 
v_reuseFailAlloc_447_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v_reuseFailAlloc_447_, 0, v_name_443_);
lean_ctor_set(v_reuseFailAlloc_447_, 1, v_a_436_);
v___x_445_ = v_reuseFailAlloc_447_;
goto v_reusejp_444_;
}
v_reusejp_444_:
{
v_a_435_ = v_tail_439_;
v_a_436_ = v___x_445_;
goto _start;
}
}
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_bindExpectedDeclarations(lean_object* v_state_458_, lean_object* v_expected_459_){
_start:
{
lean_object* v___y_461_; lean_object* v___x_468_; lean_object* v_names_469_; lean_object* v___x_470_; lean_object* v___x_471_; lean_object* v___x_472_; uint8_t v___x_473_; 
v___x_468_ = lean_box(0);
lean_inc(v_expected_459_);
v_names_469_ = lp_llmlangLogosBinding_List_mapTR_loop___at___00LLMLang_LogosBinding_bindExpectedDeclarations_spec__1(v_expected_459_, v___x_468_);
lean_inc(v_names_469_);
v___x_470_ = lp_Cpc_List_eraseDups___at___00Logos_Parser_parseDatatypeBody_spec__1(v_names_469_);
v___x_471_ = l_List_lengthTR___redArg(v___x_470_);
lean_dec(v___x_470_);
v___x_472_ = l_List_lengthTR___redArg(v_names_469_);
lean_dec(v_names_469_);
v___x_473_ = lean_nat_dec_eq(v___x_471_, v___x_472_);
lean_dec(v___x_472_);
lean_dec(v___x_471_);
if (v___x_473_ == 0)
{
lean_object* v___x_474_; 
lean_dec(v_expected_459_);
v___x_474_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_LogosBinding_bindExpectedDeclarations___closed__3));
return v___x_474_;
}
else
{
lean_object* v_ufCount_475_; lean_object* v_terms_476_; lean_object* v___x_477_; uint8_t v___x_478_; 
v_ufCount_475_ = lean_ctor_get(v_state_458_, 1);
v_terms_476_ = lean_ctor_get(v_state_458_, 5);
v___x_477_ = l_List_lengthTR___redArg(v_expected_459_);
v___x_478_ = lean_nat_dec_eq(v_ufCount_475_, v___x_477_);
lean_dec(v___x_477_);
if (v___x_478_ == 0)
{
lean_object* v___x_479_; 
lean_dec(v_expected_459_);
v___x_479_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_LogosBinding_bindExpectedDeclarations___closed__5));
return v___x_479_;
}
else
{
lean_object* v_buckets_480_; lean_object* v___x_481_; lean_object* v___x_482_; uint8_t v___x_483_; 
v_buckets_480_ = lean_ctor_get(v_terms_476_, 1);
v___x_481_ = lean_array_get_size(v_buckets_480_);
v___x_482_ = lean_unsigned_to_nat(0u);
v___x_483_ = lean_nat_dec_lt(v___x_482_, v___x_481_);
if (v___x_483_ == 0)
{
v___y_461_ = v___x_468_;
goto v___jp_460_;
}
else
{
size_t v___x_484_; size_t v___x_485_; lean_object* v___x_486_; 
v___x_484_ = lean_usize_of_nat(v___x_481_);
v___x_485_ = ((size_t)0ULL);
v___x_486_ = lp_llmlangLogosBinding___private_Init_Data_Array_Basic_0__Array_foldrMUnsafe_fold___at___00LLMLang_LogosBinding_bindExpectedDeclarations_spec__3(v_buckets_480_, v___x_484_, v___x_485_, v___x_468_);
v___y_461_ = v___x_486_;
goto v___jp_460_;
}
}
}
v___jp_460_:
{
lean_object* v___x_462_; lean_object* v___x_463_; uint8_t v___x_464_; 
v___x_462_ = l_List_lengthTR___redArg(v___y_461_);
lean_dec(v___y_461_);
v___x_463_ = l_List_lengthTR___redArg(v_expected_459_);
v___x_464_ = lean_nat_dec_eq(v___x_462_, v___x_463_);
lean_dec(v___x_463_);
lean_dec(v___x_462_);
if (v___x_464_ == 0)
{
lean_object* v___x_465_; 
lean_dec(v_expected_459_);
v___x_465_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_LogosBinding_bindExpectedDeclarations___closed__1));
return v___x_465_;
}
else
{
lean_object* v___x_466_; lean_object* v___x_467_; 
v___x_466_ = lean_box(0);
v___x_467_ = lp_llmlangLogosBinding_List_mapM_loop___at___00LLMLang_LogosBinding_bindExpectedDeclarations_spec__0(v_state_458_, v_expected_459_, v___x_466_);
return v___x_467_;
}
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_bindExpectedDeclarations___boxed(lean_object* v_state_487_, lean_object* v_expected_488_){
_start:
{
lean_object* v_res_489_; 
v_res_489_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_bindExpectedDeclarations(v_state_487_, v_expected_488_);
lean_dec_ref(v_state_487_);
return v_res_489_;
}
}
LEAN_EXPORT uint8_t lp_llmlangLogosBinding_LLMLang_LogosBinding_QuerySort_expected(uint8_t v_x_490_){
_start:
{
if (v_x_490_ == 0)
{
uint8_t v___x_491_; 
v___x_491_ = 0;
return v___x_491_;
}
else
{
uint8_t v___x_492_; 
v___x_492_ = 1;
return v___x_492_;
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QuerySort_expected___boxed(lean_object* v_x_493_){
_start:
{
uint8_t v_x_18__boxed_494_; uint8_t v_res_495_; lean_object* v_r_496_; 
v_x_18__boxed_494_ = lean_unbox(v_x_493_);
v_res_495_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_QuerySort_expected(v_x_18__boxed_494_);
v_r_496_ = lean_box(v_res_495_);
return v_r_496_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_apply1(uint8_t v_op_497_, lean_object* v_a_498_){
_start:
{
lean_object* v___x_499_; lean_object* v___x_500_; 
v___x_499_ = lean_alloc_ctor(0, 0, 1);
lean_ctor_set_uint8(v___x_499_, 0, v_op_497_);
v___x_500_ = lean_alloc_ctor(15, 2, 0);
lean_ctor_set(v___x_500_, 0, v___x_499_);
lean_ctor_set(v___x_500_, 1, v_a_498_);
return v___x_500_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_apply1___boxed(lean_object* v_op_501_, lean_object* v_a_502_){
_start:
{
uint8_t v_op_boxed_503_; lean_object* v_res_504_; 
v_op_boxed_503_ = lean_unbox(v_op_501_);
v_res_504_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_apply1(v_op_boxed_503_, v_a_502_);
return v_res_504_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_apply2(uint8_t v_op_505_, lean_object* v_a_506_, lean_object* v_b_507_){
_start:
{
lean_object* v___x_508_; lean_object* v___x_509_; lean_object* v___x_510_; 
v___x_508_ = lean_alloc_ctor(0, 0, 1);
lean_ctor_set_uint8(v___x_508_, 0, v_op_505_);
v___x_509_ = lean_alloc_ctor(15, 2, 0);
lean_ctor_set(v___x_509_, 0, v___x_508_);
lean_ctor_set(v___x_509_, 1, v_a_506_);
v___x_510_ = lean_alloc_ctor(15, 2, 0);
lean_ctor_set(v___x_510_, 0, v___x_509_);
lean_ctor_set(v___x_510_, 1, v_b_507_);
return v___x_510_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_apply2___boxed(lean_object* v_op_511_, lean_object* v_a_512_, lean_object* v_b_513_){
_start:
{
uint8_t v_op_boxed_514_; lean_object* v_res_515_; 
v_op_boxed_514_ = lean_unbox(v_op_511_);
v_res_515_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_apply2(v_op_boxed_514_, v_a_512_, v_b_513_);
return v_res_515_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_apply3(uint8_t v_op_516_, lean_object* v_a_517_, lean_object* v_b_518_, lean_object* v_c_519_){
_start:
{
lean_object* v___x_520_; lean_object* v___x_521_; lean_object* v___x_522_; lean_object* v___x_523_; 
v___x_520_ = lean_alloc_ctor(0, 0, 1);
lean_ctor_set_uint8(v___x_520_, 0, v_op_516_);
v___x_521_ = lean_alloc_ctor(15, 2, 0);
lean_ctor_set(v___x_521_, 0, v___x_520_);
lean_ctor_set(v___x_521_, 1, v_a_517_);
v___x_522_ = lean_alloc_ctor(15, 2, 0);
lean_ctor_set(v___x_522_, 0, v___x_521_);
lean_ctor_set(v___x_522_, 1, v_b_518_);
v___x_523_ = lean_alloc_ctor(15, 2, 0);
lean_ctor_set(v___x_523_, 0, v___x_522_);
lean_ctor_set(v___x_523_, 1, v_c_519_);
return v___x_523_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_apply3___boxed(lean_object* v_op_524_, lean_object* v_a_525_, lean_object* v_b_526_, lean_object* v_c_527_){
_start:
{
uint8_t v_op_boxed_528_; lean_object* v_res_529_; 
v_op_boxed_528_ = lean_unbox(v_op_524_);
v_res_529_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_apply3(v_op_boxed_528_, v_a_525_, v_b_526_, v_c_527_);
return v_res_529_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_Init_Data_Array_Basic_0__Array_foldrMUnsafe_fold___at___00List_foldrTR___at___00LLMLang_LogosBinding_applyRightAssocNil_spec__0_spec__0(lean_object* v___x_530_, lean_object* v_as_531_, size_t v_i_532_, size_t v_stop_533_, lean_object* v_b_534_){
_start:
{
uint8_t v___x_535_; 
v___x_535_ = lean_usize_dec_eq(v_i_532_, v_stop_533_);
if (v___x_535_ == 0)
{
size_t v___x_536_; size_t v___x_537_; lean_object* v___x_538_; lean_object* v___x_539_; lean_object* v___x_540_; 
v___x_536_ = ((size_t)1ULL);
v___x_537_ = lean_usize_sub(v_i_532_, v___x_536_);
v___x_538_ = lean_array_uget_borrowed(v_as_531_, v___x_537_);
lean_inc(v___x_538_);
lean_inc(v___x_530_);
v___x_539_ = lean_alloc_ctor(15, 2, 0);
lean_ctor_set(v___x_539_, 0, v___x_530_);
lean_ctor_set(v___x_539_, 1, v___x_538_);
v___x_540_ = lean_alloc_ctor(15, 2, 0);
lean_ctor_set(v___x_540_, 0, v___x_539_);
lean_ctor_set(v___x_540_, 1, v_b_534_);
v_i_532_ = v___x_537_;
v_b_534_ = v___x_540_;
goto _start;
}
else
{
lean_dec(v___x_530_);
return v_b_534_;
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_Init_Data_Array_Basic_0__Array_foldrMUnsafe_fold___at___00List_foldrTR___at___00LLMLang_LogosBinding_applyRightAssocNil_spec__0_spec__0___boxed(lean_object* v___x_542_, lean_object* v_as_543_, lean_object* v_i_544_, lean_object* v_stop_545_, lean_object* v_b_546_){
_start:
{
size_t v_i_boxed_547_; size_t v_stop_boxed_548_; lean_object* v_res_549_; 
v_i_boxed_547_ = lean_unbox_usize(v_i_544_);
lean_dec(v_i_544_);
v_stop_boxed_548_ = lean_unbox_usize(v_stop_545_);
lean_dec(v_stop_545_);
v_res_549_ = lp_llmlangLogosBinding___private_Init_Data_Array_Basic_0__Array_foldrMUnsafe_fold___at___00List_foldrTR___at___00LLMLang_LogosBinding_applyRightAssocNil_spec__0_spec__0(v___x_542_, v_as_543_, v_i_boxed_547_, v_stop_boxed_548_, v_b_546_);
lean_dec_ref(v_as_543_);
return v_res_549_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_foldrTR___at___00LLMLang_LogosBinding_applyRightAssocNil_spec__0(lean_object* v___x_550_, lean_object* v_init_551_, lean_object* v_l_552_){
_start:
{
lean_object* v___x_553_; lean_object* v___x_554_; lean_object* v___x_555_; uint8_t v___x_556_; 
v___x_553_ = lean_array_mk(v_l_552_);
v___x_554_ = lean_array_get_size(v___x_553_);
v___x_555_ = lean_unsigned_to_nat(0u);
v___x_556_ = lean_nat_dec_lt(v___x_555_, v___x_554_);
if (v___x_556_ == 0)
{
lean_dec_ref(v___x_553_);
lean_dec(v___x_550_);
return v_init_551_;
}
else
{
size_t v___x_557_; size_t v___x_558_; lean_object* v___x_559_; 
v___x_557_ = lean_usize_of_nat(v___x_554_);
v___x_558_ = ((size_t)0ULL);
v___x_559_ = lp_llmlangLogosBinding___private_Init_Data_Array_Basic_0__Array_foldrMUnsafe_fold___at___00List_foldrTR___at___00LLMLang_LogosBinding_applyRightAssocNil_spec__0_spec__0(v___x_550_, v___x_553_, v___x_557_, v___x_558_, v_init_551_);
lean_dec_ref(v___x_553_);
return v___x_559_;
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_applyRightAssocNil(uint8_t v_op_563_, lean_object* v_terms_564_){
_start:
{
lean_object* v___x_565_; 
v___x_565_ = l_List_head_x3f___redArg(v_terms_564_);
if (lean_obj_tag(v___x_565_) == 0)
{
lean_object* v___x_566_; 
lean_dec(v_terms_564_);
v___x_566_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_LogosBinding_applyRightAssocNil___closed__1));
return v___x_566_;
}
else
{
lean_object* v_val_567_; lean_object* v___x_569_; uint8_t v_isShared_570_; uint8_t v_isSharedCheck_578_; 
v_val_567_ = lean_ctor_get(v___x_565_, 0);
v_isSharedCheck_578_ = !lean_is_exclusive(v___x_565_);
if (v_isSharedCheck_578_ == 0)
{
v___x_569_ = v___x_565_;
v_isShared_570_ = v_isSharedCheck_578_;
goto v_resetjp_568_;
}
else
{
lean_inc(v_val_567_);
lean_dec(v___x_565_);
v___x_569_ = lean_box(0);
v_isShared_570_ = v_isSharedCheck_578_;
goto v_resetjp_568_;
}
v_resetjp_568_:
{
lean_object* v___x_571_; lean_object* v___x_572_; lean_object* v_nil_573_; lean_object* v___x_574_; lean_object* v___x_576_; 
v___x_571_ = lean_alloc_ctor(0, 0, 1);
lean_ctor_set_uint8(v___x_571_, 0, v_op_563_);
v___x_572_ = lp_Cpc_Eo_____eo__typeof(v_val_567_);
v_nil_573_ = lp_Cpc_Eo_____eo__nil(v___x_571_, v___x_572_);
v___x_574_ = lp_llmlangLogosBinding_List_foldrTR___at___00LLMLang_LogosBinding_applyRightAssocNil_spec__0(v___x_571_, v_nil_573_, v_terms_564_);
if (v_isShared_570_ == 0)
{
lean_ctor_set(v___x_569_, 0, v___x_574_);
v___x_576_ = v___x_569_;
goto v_reusejp_575_;
}
else
{
lean_object* v_reuseFailAlloc_577_; 
v_reuseFailAlloc_577_ = lean_alloc_ctor(1, 1, 0);
lean_ctor_set(v_reuseFailAlloc_577_, 0, v___x_574_);
v___x_576_ = v_reuseFailAlloc_577_;
goto v_reusejp_575_;
}
v_reusejp_575_:
{
return v___x_576_;
}
}
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_applyRightAssocNil___boxed(lean_object* v_op_579_, lean_object* v_terms_580_){
_start:
{
uint8_t v_op_boxed_581_; lean_object* v_res_582_; 
v_op_boxed_581_ = lean_unbox(v_op_579_);
v_res_582_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_applyRightAssocNil(v_op_boxed_581_, v_terms_580_);
return v_res_582_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_filterTR_loop___at___00LLMLang_LogosBinding_resolveQuerySymbol_spec__0(lean_object* v_name_583_, lean_object* v_a_584_, lean_object* v_a_585_){
_start:
{
if (lean_obj_tag(v_a_584_) == 0)
{
lean_object* v___x_586_; 
v___x_586_ = l_List_reverse___redArg(v_a_585_);
return v___x_586_;
}
else
{
lean_object* v_head_587_; lean_object* v_tail_588_; lean_object* v___x_590_; uint8_t v_isShared_591_; uint8_t v_isSharedCheck_599_; 
v_head_587_ = lean_ctor_get(v_a_584_, 0);
v_tail_588_ = lean_ctor_get(v_a_584_, 1);
v_isSharedCheck_599_ = !lean_is_exclusive(v_a_584_);
if (v_isSharedCheck_599_ == 0)
{
v___x_590_ = v_a_584_;
v_isShared_591_ = v_isSharedCheck_599_;
goto v_resetjp_589_;
}
else
{
lean_inc(v_tail_588_);
lean_inc(v_head_587_);
lean_dec(v_a_584_);
v___x_590_ = lean_box(0);
v_isShared_591_ = v_isSharedCheck_599_;
goto v_resetjp_589_;
}
v_resetjp_589_:
{
lean_object* v_fst_592_; uint8_t v___x_593_; 
v_fst_592_ = lean_ctor_get(v_head_587_, 0);
v___x_593_ = lean_string_dec_eq(v_fst_592_, v_name_583_);
if (v___x_593_ == 0)
{
lean_del_object(v___x_590_);
lean_dec(v_head_587_);
v_a_584_ = v_tail_588_;
goto _start;
}
else
{
lean_object* v___x_596_; 
if (v_isShared_591_ == 0)
{
lean_ctor_set(v___x_590_, 1, v_a_585_);
v___x_596_ = v___x_590_;
goto v_reusejp_595_;
}
else
{
lean_object* v_reuseFailAlloc_598_; 
v_reuseFailAlloc_598_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v_reuseFailAlloc_598_, 0, v_head_587_);
lean_ctor_set(v_reuseFailAlloc_598_, 1, v_a_585_);
v___x_596_ = v_reuseFailAlloc_598_;
goto v_reusejp_595_;
}
v_reusejp_595_:
{
v_a_584_ = v_tail_588_;
v_a_585_ = v___x_596_;
goto _start;
}
}
}
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_filterTR_loop___at___00LLMLang_LogosBinding_resolveQuerySymbol_spec__0___boxed(lean_object* v_name_600_, lean_object* v_a_601_, lean_object* v_a_602_){
_start:
{
lean_object* v_res_603_; 
v_res_603_ = lp_llmlangLogosBinding_List_filterTR_loop___at___00LLMLang_LogosBinding_resolveQuerySymbol_spec__0(v_name_600_, v_a_601_, v_a_602_);
lean_dec_ref(v_name_600_);
return v_res_603_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_resolveQuerySymbol(lean_object* v_bindings_607_, lean_object* v_name_608_, uint8_t v_sort_609_){
_start:
{
lean_object* v___x_610_; lean_object* v___x_611_; 
v___x_610_ = lean_box(0);
v___x_611_ = lp_llmlangLogosBinding_List_filterTR_loop___at___00LLMLang_LogosBinding_resolveQuerySymbol_spec__0(v_name_608_, v_bindings_607_, v___x_610_);
if (lean_obj_tag(v___x_611_) == 0)
{
lean_object* v___x_612_; lean_object* v___x_613_; lean_object* v___x_614_; 
v___x_612_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_LogosBinding_resolveQuerySymbol___closed__0));
v___x_613_ = lean_string_append(v___x_612_, v_name_608_);
v___x_614_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v___x_614_, 0, v___x_613_);
return v___x_614_;
}
else
{
lean_object* v_head_615_; lean_object* v_tail_616_; 
v_head_615_ = lean_ctor_get(v___x_611_, 0);
lean_inc(v_head_615_);
v_tail_616_ = lean_ctor_get(v___x_611_, 1);
lean_inc(v_tail_616_);
lean_dec_ref_known(v___x_611_, 2);
if (lean_obj_tag(v_tail_616_) == 0)
{
lean_object* v_snd_617_; uint8_t v___x_618_; uint8_t v___x_619_; 
v_snd_617_ = lean_ctor_get(v_head_615_, 1);
lean_inc(v_snd_617_);
lean_dec(v_head_615_);
v___x_618_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_QuerySort_expected(v_sort_609_);
v___x_619_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_hasExpectedSort(v_snd_617_, v___x_618_);
if (v___x_619_ == 0)
{
lean_object* v___x_620_; lean_object* v___x_621_; lean_object* v___x_622_; 
lean_dec(v_snd_617_);
v___x_620_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_LogosBinding_resolveQuerySymbol___closed__1));
v___x_621_ = lean_string_append(v___x_620_, v_name_608_);
v___x_622_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v___x_622_, 0, v___x_621_);
return v___x_622_;
}
else
{
lean_object* v___x_623_; 
v___x_623_ = lean_alloc_ctor(1, 1, 0);
lean_ctor_set(v___x_623_, 0, v_snd_617_);
return v___x_623_;
}
}
else
{
lean_object* v___x_624_; lean_object* v___x_625_; lean_object* v___x_626_; 
lean_dec(v_tail_616_);
lean_dec(v_head_615_);
v___x_624_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_LogosBinding_resolveQuerySymbol___closed__2));
v___x_625_ = lean_string_append(v___x_624_, v_name_608_);
v___x_626_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v___x_626_, 0, v___x_625_);
return v___x_626_;
}
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_resolveQuerySymbol___boxed(lean_object* v_bindings_627_, lean_object* v_name_628_, lean_object* v_sort_629_){
_start:
{
uint8_t v_sort_boxed_630_; lean_object* v_res_631_; 
v_sort_boxed_630_ = lean_unbox(v_sort_629_);
v_res_631_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_resolveQuerySymbol(v_bindings_627_, v_name_628_, v_sort_boxed_630_);
lean_dec_ref(v_name_628_);
return v_res_631_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_renderQueryTerm(uint8_t v_sort_638_, lean_object* v_bindings_639_, lean_object* v_term_640_){
_start:
{
if (v_sort_638_ == 0)
{
switch(lean_obj_tag(v_term_640_))
{
case 0:
{
lean_object* v_a_641_; lean_object* v___x_643_; uint8_t v_isShared_644_; uint8_t v_isSharedCheck_649_; 
lean_dec(v_bindings_639_);
v_a_641_ = lean_ctor_get(v_term_640_, 0);
v_isSharedCheck_649_ = !lean_is_exclusive(v_term_640_);
if (v_isSharedCheck_649_ == 0)
{
v___x_643_ = v_term_640_;
v_isShared_644_ = v_isSharedCheck_649_;
goto v_resetjp_642_;
}
else
{
lean_inc(v_a_641_);
lean_dec(v_term_640_);
v___x_643_ = lean_box(0);
v_isShared_644_ = v_isSharedCheck_649_;
goto v_resetjp_642_;
}
v_resetjp_642_:
{
lean_object* v___x_646_; 
if (v_isShared_644_ == 0)
{
lean_ctor_set_tag(v___x_643_, 9);
v___x_646_ = v___x_643_;
goto v_reusejp_645_;
}
else
{
lean_object* v_reuseFailAlloc_648_; 
v_reuseFailAlloc_648_ = lean_alloc_ctor(9, 1, 0);
lean_ctor_set(v_reuseFailAlloc_648_, 0, v_a_641_);
v___x_646_ = v_reuseFailAlloc_648_;
goto v_reusejp_645_;
}
v_reusejp_645_:
{
lean_object* v___x_647_; 
v___x_647_ = lean_alloc_ctor(1, 1, 0);
lean_ctor_set(v___x_647_, 0, v___x_646_);
return v___x_647_;
}
}
}
case 2:
{
lean_object* v_a_650_; lean_object* v___x_651_; 
v_a_650_ = lean_ctor_get(v_term_640_, 0);
lean_inc_ref(v_a_650_);
lean_dec_ref_known(v_term_640_, 1);
v___x_651_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_resolveQuerySymbol(v_bindings_639_, v_a_650_, v_sort_638_);
lean_dec_ref(v_a_650_);
return v___x_651_;
}
case 5:
{
lean_object* v_a_652_; lean_object* v___x_653_; 
v_a_652_ = lean_ctor_get(v_term_640_, 0);
lean_inc_ref(v_a_652_);
lean_dec_ref_known(v_term_640_, 1);
v___x_653_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_renderQueryTerm(v_sort_638_, v_bindings_639_, v_a_652_);
if (lean_obj_tag(v___x_653_) == 0)
{
return v___x_653_;
}
else
{
lean_object* v_a_654_; lean_object* v___x_656_; uint8_t v_isShared_657_; uint8_t v_isSharedCheck_663_; 
v_a_654_ = lean_ctor_get(v___x_653_, 0);
v_isSharedCheck_663_ = !lean_is_exclusive(v___x_653_);
if (v_isSharedCheck_663_ == 0)
{
v___x_656_ = v___x_653_;
v_isShared_657_ = v_isSharedCheck_663_;
goto v_resetjp_655_;
}
else
{
lean_inc(v_a_654_);
lean_dec(v___x_653_);
v___x_656_ = lean_box(0);
v_isShared_657_ = v_isSharedCheck_663_;
goto v_resetjp_655_;
}
v_resetjp_655_:
{
uint8_t v___x_658_; lean_object* v___x_659_; lean_object* v___x_661_; 
v___x_658_ = 30;
v___x_659_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_apply1(v___x_658_, v_a_654_);
if (v_isShared_657_ == 0)
{
lean_ctor_set(v___x_656_, 0, v___x_659_);
v___x_661_ = v___x_656_;
goto v_reusejp_660_;
}
else
{
lean_object* v_reuseFailAlloc_662_; 
v_reuseFailAlloc_662_ = lean_alloc_ctor(1, 1, 0);
lean_ctor_set(v_reuseFailAlloc_662_, 0, v___x_659_);
v___x_661_ = v_reuseFailAlloc_662_;
goto v_reusejp_660_;
}
v_reusejp_660_:
{
return v___x_661_;
}
}
}
}
case 6:
{
lean_object* v_a_664_; lean_object* v_a_665_; lean_object* v___x_667_; uint8_t v_isShared_668_; uint8_t v_isSharedCheck_680_; 
v_a_664_ = lean_ctor_get(v_term_640_, 0);
v_a_665_ = lean_ctor_get(v_term_640_, 1);
v_isSharedCheck_680_ = !lean_is_exclusive(v_term_640_);
if (v_isSharedCheck_680_ == 0)
{
v___x_667_ = v_term_640_;
v_isShared_668_ = v_isSharedCheck_680_;
goto v_resetjp_666_;
}
else
{
lean_inc(v_a_665_);
lean_inc(v_a_664_);
lean_dec(v_term_640_);
v___x_667_ = lean_box(0);
v_isShared_668_ = v_isSharedCheck_680_;
goto v_resetjp_666_;
}
v_resetjp_666_:
{
lean_object* v___x_669_; 
lean_inc(v_bindings_639_);
v___x_669_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_renderQueryTerm(v_sort_638_, v_bindings_639_, v_a_664_);
if (lean_obj_tag(v___x_669_) == 0)
{
lean_del_object(v___x_667_);
lean_dec_ref(v_a_665_);
lean_dec(v_bindings_639_);
return v___x_669_;
}
else
{
lean_object* v_a_670_; lean_object* v___x_671_; 
v_a_670_ = lean_ctor_get(v___x_669_, 0);
lean_inc(v_a_670_);
lean_dec_ref_known(v___x_669_, 1);
v___x_671_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_renderQueryTerm(v_sort_638_, v_bindings_639_, v_a_665_);
if (lean_obj_tag(v___x_671_) == 0)
{
lean_dec(v_a_670_);
lean_del_object(v___x_667_);
return v___x_671_;
}
else
{
lean_object* v_a_672_; uint8_t v___x_673_; lean_object* v___x_674_; lean_object* v___x_676_; 
v_a_672_ = lean_ctor_get(v___x_671_, 0);
lean_inc(v_a_672_);
lean_dec_ref_known(v___x_671_, 1);
v___x_673_ = 19;
v___x_674_ = lean_box(0);
if (v_isShared_668_ == 0)
{
lean_ctor_set_tag(v___x_667_, 1);
lean_ctor_set(v___x_667_, 1, v___x_674_);
lean_ctor_set(v___x_667_, 0, v_a_672_);
v___x_676_ = v___x_667_;
goto v_reusejp_675_;
}
else
{
lean_object* v_reuseFailAlloc_679_; 
v_reuseFailAlloc_679_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v_reuseFailAlloc_679_, 0, v_a_672_);
lean_ctor_set(v_reuseFailAlloc_679_, 1, v___x_674_);
v___x_676_ = v_reuseFailAlloc_679_;
goto v_reusejp_675_;
}
v_reusejp_675_:
{
lean_object* v___x_677_; lean_object* v___x_678_; 
v___x_677_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v___x_677_, 0, v_a_670_);
lean_ctor_set(v___x_677_, 1, v___x_676_);
v___x_678_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_applyRightAssocNil(v___x_673_, v___x_677_);
return v___x_678_;
}
}
}
}
}
case 7:
{
lean_object* v_a_681_; lean_object* v_a_682_; lean_object* v___x_683_; 
v_a_681_ = lean_ctor_get(v_term_640_, 0);
lean_inc_ref(v_a_681_);
v_a_682_ = lean_ctor_get(v_term_640_, 1);
lean_inc_ref(v_a_682_);
lean_dec_ref_known(v_term_640_, 2);
lean_inc(v_bindings_639_);
v___x_683_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_renderQueryTerm(v_sort_638_, v_bindings_639_, v_a_681_);
if (lean_obj_tag(v___x_683_) == 0)
{
lean_dec_ref(v_a_682_);
lean_dec(v_bindings_639_);
return v___x_683_;
}
else
{
lean_object* v_a_684_; lean_object* v___x_685_; 
v_a_684_ = lean_ctor_get(v___x_683_, 0);
lean_inc(v_a_684_);
lean_dec_ref_known(v___x_683_, 1);
v___x_685_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_renderQueryTerm(v_sort_638_, v_bindings_639_, v_a_682_);
if (lean_obj_tag(v___x_685_) == 0)
{
lean_dec(v_a_684_);
return v___x_685_;
}
else
{
lean_object* v_a_686_; lean_object* v___x_688_; uint8_t v_isShared_689_; uint8_t v_isSharedCheck_695_; 
v_a_686_ = lean_ctor_get(v___x_685_, 0);
v_isSharedCheck_695_ = !lean_is_exclusive(v___x_685_);
if (v_isSharedCheck_695_ == 0)
{
v___x_688_ = v___x_685_;
v_isShared_689_ = v_isSharedCheck_695_;
goto v_resetjp_687_;
}
else
{
lean_inc(v_a_686_);
lean_dec(v___x_685_);
v___x_688_ = lean_box(0);
v_isShared_689_ = v_isSharedCheck_695_;
goto v_resetjp_687_;
}
v_resetjp_687_:
{
uint8_t v___x_690_; lean_object* v___x_691_; lean_object* v___x_693_; 
v___x_690_ = 20;
v___x_691_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_apply2(v___x_690_, v_a_684_, v_a_686_);
if (v_isShared_689_ == 0)
{
lean_ctor_set(v___x_688_, 0, v___x_691_);
v___x_693_ = v___x_688_;
goto v_reusejp_692_;
}
else
{
lean_object* v_reuseFailAlloc_694_; 
v_reuseFailAlloc_694_ = lean_alloc_ctor(1, 1, 0);
lean_ctor_set(v_reuseFailAlloc_694_, 0, v___x_691_);
v___x_693_ = v_reuseFailAlloc_694_;
goto v_reusejp_692_;
}
v_reusejp_692_:
{
return v___x_693_;
}
}
}
}
}
case 8:
{
lean_object* v_a_696_; lean_object* v_a_697_; lean_object* v___x_699_; uint8_t v_isShared_700_; uint8_t v_isSharedCheck_712_; 
v_a_696_ = lean_ctor_get(v_term_640_, 0);
v_a_697_ = lean_ctor_get(v_term_640_, 1);
v_isSharedCheck_712_ = !lean_is_exclusive(v_term_640_);
if (v_isSharedCheck_712_ == 0)
{
v___x_699_ = v_term_640_;
v_isShared_700_ = v_isSharedCheck_712_;
goto v_resetjp_698_;
}
else
{
lean_inc(v_a_697_);
lean_inc(v_a_696_);
lean_dec(v_term_640_);
v___x_699_ = lean_box(0);
v_isShared_700_ = v_isSharedCheck_712_;
goto v_resetjp_698_;
}
v_resetjp_698_:
{
lean_object* v___x_701_; 
lean_inc(v_bindings_639_);
v___x_701_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_renderQueryTerm(v_sort_638_, v_bindings_639_, v_a_696_);
if (lean_obj_tag(v___x_701_) == 0)
{
lean_del_object(v___x_699_);
lean_dec_ref(v_a_697_);
lean_dec(v_bindings_639_);
return v___x_701_;
}
else
{
lean_object* v_a_702_; lean_object* v___x_703_; 
v_a_702_ = lean_ctor_get(v___x_701_, 0);
lean_inc(v_a_702_);
lean_dec_ref_known(v___x_701_, 1);
v___x_703_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_renderQueryTerm(v_sort_638_, v_bindings_639_, v_a_697_);
if (lean_obj_tag(v___x_703_) == 0)
{
lean_dec(v_a_702_);
lean_del_object(v___x_699_);
return v___x_703_;
}
else
{
lean_object* v_a_704_; uint8_t v___x_705_; lean_object* v___x_706_; lean_object* v___x_708_; 
v_a_704_ = lean_ctor_get(v___x_703_, 0);
lean_inc(v_a_704_);
lean_dec_ref_known(v___x_703_, 1);
v___x_705_ = 21;
v___x_706_ = lean_box(0);
if (v_isShared_700_ == 0)
{
lean_ctor_set_tag(v___x_699_, 1);
lean_ctor_set(v___x_699_, 1, v___x_706_);
lean_ctor_set(v___x_699_, 0, v_a_704_);
v___x_708_ = v___x_699_;
goto v_reusejp_707_;
}
else
{
lean_object* v_reuseFailAlloc_711_; 
v_reuseFailAlloc_711_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v_reuseFailAlloc_711_, 0, v_a_704_);
lean_ctor_set(v_reuseFailAlloc_711_, 1, v___x_706_);
v___x_708_ = v_reuseFailAlloc_711_;
goto v_reusejp_707_;
}
v_reusejp_707_:
{
lean_object* v___x_709_; lean_object* v___x_710_; 
v___x_709_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v___x_709_, 0, v_a_702_);
lean_ctor_set(v___x_709_, 1, v___x_708_);
v___x_710_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_applyRightAssocNil(v___x_705_, v___x_709_);
return v___x_710_;
}
}
}
}
}
default: 
{
lean_object* v_a_713_; lean_object* v_a_714_; lean_object* v_a_715_; uint8_t v___x_716_; lean_object* v___x_717_; 
v_a_713_ = lean_ctor_get(v_term_640_, 0);
lean_inc_ref(v_a_713_);
v_a_714_ = lean_ctor_get(v_term_640_, 1);
lean_inc_ref(v_a_714_);
v_a_715_ = lean_ctor_get(v_term_640_, 2);
lean_inc_ref(v_a_715_);
lean_dec_ref_known(v_term_640_, 3);
v___x_716_ = 1;
lean_inc(v_bindings_639_);
v___x_717_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_renderQueryTerm(v___x_716_, v_bindings_639_, v_a_713_);
if (lean_obj_tag(v___x_717_) == 0)
{
lean_dec_ref(v_a_715_);
lean_dec_ref(v_a_714_);
lean_dec(v_bindings_639_);
return v___x_717_;
}
else
{
lean_object* v_a_718_; lean_object* v___x_719_; 
v_a_718_ = lean_ctor_get(v___x_717_, 0);
lean_inc(v_a_718_);
lean_dec_ref_known(v___x_717_, 1);
lean_inc(v_bindings_639_);
v___x_719_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_renderQueryTerm(v_sort_638_, v_bindings_639_, v_a_714_);
if (lean_obj_tag(v___x_719_) == 0)
{
lean_dec(v_a_718_);
lean_dec_ref(v_a_715_);
lean_dec(v_bindings_639_);
return v___x_719_;
}
else
{
lean_object* v_a_720_; lean_object* v___x_721_; 
v_a_720_ = lean_ctor_get(v___x_719_, 0);
lean_inc(v_a_720_);
lean_dec_ref_known(v___x_719_, 1);
v___x_721_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_renderQueryTerm(v_sort_638_, v_bindings_639_, v_a_715_);
if (lean_obj_tag(v___x_721_) == 0)
{
lean_dec(v_a_720_);
lean_dec(v_a_718_);
return v___x_721_;
}
else
{
lean_object* v_a_722_; lean_object* v___x_724_; uint8_t v_isShared_725_; uint8_t v_isSharedCheck_731_; 
v_a_722_ = lean_ctor_get(v___x_721_, 0);
v_isSharedCheck_731_ = !lean_is_exclusive(v___x_721_);
if (v_isSharedCheck_731_ == 0)
{
v___x_724_ = v___x_721_;
v_isShared_725_ = v_isSharedCheck_731_;
goto v_resetjp_723_;
}
else
{
lean_inc(v_a_722_);
lean_dec(v___x_721_);
v___x_724_ = lean_box(0);
v_isShared_725_ = v_isSharedCheck_731_;
goto v_resetjp_723_;
}
v_resetjp_723_:
{
uint8_t v___x_726_; lean_object* v___x_727_; lean_object* v___x_729_; 
v___x_726_ = 10;
v___x_727_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_apply3(v___x_726_, v_a_718_, v_a_720_, v_a_722_);
if (v_isShared_725_ == 0)
{
lean_ctor_set(v___x_724_, 0, v___x_727_);
v___x_729_ = v___x_724_;
goto v_reusejp_728_;
}
else
{
lean_object* v_reuseFailAlloc_730_; 
v_reuseFailAlloc_730_ = lean_alloc_ctor(1, 1, 0);
lean_ctor_set(v_reuseFailAlloc_730_, 0, v___x_727_);
v___x_729_ = v_reuseFailAlloc_730_;
goto v_reusejp_728_;
}
v_reusejp_728_:
{
return v___x_729_;
}
}
}
}
}
}
}
}
else
{
switch(lean_obj_tag(v_term_640_))
{
case 1:
{
uint8_t v_a_732_; lean_object* v___x_734_; uint8_t v_isShared_735_; uint8_t v_isSharedCheck_740_; 
lean_dec(v_bindings_639_);
v_a_732_ = lean_ctor_get_uint8(v_term_640_, 0);
v_isSharedCheck_740_ = !lean_is_exclusive(v_term_640_);
if (v_isSharedCheck_740_ == 0)
{
v___x_734_ = v_term_640_;
v_isShared_735_ = v_isSharedCheck_740_;
goto v_resetjp_733_;
}
else
{
lean_dec(v_term_640_);
v___x_734_ = lean_box(0);
v_isShared_735_ = v_isSharedCheck_740_;
goto v_resetjp_733_;
}
v_resetjp_733_:
{
lean_object* v___x_737_; 
if (v_isShared_735_ == 0)
{
lean_ctor_set_tag(v___x_734_, 8);
v___x_737_ = v___x_734_;
goto v_reusejp_736_;
}
else
{
lean_object* v_reuseFailAlloc_739_; 
v_reuseFailAlloc_739_ = lean_alloc_ctor(8, 0, 1);
lean_ctor_set_uint8(v_reuseFailAlloc_739_, 0, v_a_732_);
v___x_737_ = v_reuseFailAlloc_739_;
goto v_reusejp_736_;
}
v_reusejp_736_:
{
lean_object* v___x_738_; 
v___x_738_ = lean_alloc_ctor(1, 1, 0);
lean_ctor_set(v___x_738_, 0, v___x_737_);
return v___x_738_;
}
}
}
case 3:
{
lean_object* v_a_741_; lean_object* v___x_742_; 
v_a_741_ = lean_ctor_get(v_term_640_, 0);
lean_inc_ref(v_a_741_);
lean_dec_ref_known(v_term_640_, 1);
v___x_742_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_resolveQuerySymbol(v_bindings_639_, v_a_741_, v_sort_638_);
lean_dec_ref(v_a_741_);
return v___x_742_;
}
case 4:
{
lean_object* v_a_743_; lean_object* v___x_744_; 
v_a_743_ = lean_ctor_get(v_term_640_, 0);
lean_inc_ref(v_a_743_);
lean_dec_ref_known(v_term_640_, 1);
v___x_744_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_renderQueryTerm(v_sort_638_, v_bindings_639_, v_a_743_);
if (lean_obj_tag(v___x_744_) == 0)
{
return v___x_744_;
}
else
{
lean_object* v_a_745_; lean_object* v___x_747_; uint8_t v_isShared_748_; uint8_t v_isSharedCheck_754_; 
v_a_745_ = lean_ctor_get(v___x_744_, 0);
v_isSharedCheck_754_ = !lean_is_exclusive(v___x_744_);
if (v_isSharedCheck_754_ == 0)
{
v___x_747_ = v___x_744_;
v_isShared_748_ = v_isSharedCheck_754_;
goto v_resetjp_746_;
}
else
{
lean_inc(v_a_745_);
lean_dec(v___x_744_);
v___x_747_ = lean_box(0);
v_isShared_748_ = v_isSharedCheck_754_;
goto v_resetjp_746_;
}
v_resetjp_746_:
{
uint8_t v___x_749_; lean_object* v___x_750_; lean_object* v___x_752_; 
v___x_749_ = 11;
v___x_750_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_apply1(v___x_749_, v_a_745_);
if (v_isShared_748_ == 0)
{
lean_ctor_set(v___x_747_, 0, v___x_750_);
v___x_752_ = v___x_747_;
goto v_reusejp_751_;
}
else
{
lean_object* v_reuseFailAlloc_753_; 
v_reuseFailAlloc_753_ = lean_alloc_ctor(1, 1, 0);
lean_ctor_set(v_reuseFailAlloc_753_, 0, v___x_750_);
v___x_752_ = v_reuseFailAlloc_753_;
goto v_reusejp_751_;
}
v_reusejp_751_:
{
return v___x_752_;
}
}
}
}
case 9:
{
lean_object* v_a_755_; lean_object* v_a_756_; uint8_t v___x_757_; lean_object* v___x_758_; 
v_a_755_ = lean_ctor_get(v_term_640_, 0);
lean_inc_ref(v_a_755_);
v_a_756_ = lean_ctor_get(v_term_640_, 1);
lean_inc_ref(v_a_756_);
lean_dec_ref_known(v_term_640_, 2);
v___x_757_ = 0;
lean_inc(v_bindings_639_);
v___x_758_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_renderQueryTerm(v___x_757_, v_bindings_639_, v_a_755_);
if (lean_obj_tag(v___x_758_) == 0)
{
lean_dec_ref(v_a_756_);
lean_dec(v_bindings_639_);
return v___x_758_;
}
else
{
lean_object* v_a_759_; lean_object* v___x_760_; 
v_a_759_ = lean_ctor_get(v___x_758_, 0);
lean_inc(v_a_759_);
lean_dec_ref_known(v___x_758_, 1);
v___x_760_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_renderQueryTerm(v___x_757_, v_bindings_639_, v_a_756_);
if (lean_obj_tag(v___x_760_) == 0)
{
lean_dec(v_a_759_);
return v___x_760_;
}
else
{
lean_object* v_a_761_; lean_object* v___x_763_; uint8_t v_isShared_764_; uint8_t v_isSharedCheck_770_; 
v_a_761_ = lean_ctor_get(v___x_760_, 0);
v_isSharedCheck_770_ = !lean_is_exclusive(v___x_760_);
if (v_isSharedCheck_770_ == 0)
{
v___x_763_ = v___x_760_;
v_isShared_764_ = v_isSharedCheck_770_;
goto v_resetjp_762_;
}
else
{
lean_inc(v_a_761_);
lean_dec(v___x_760_);
v___x_763_ = lean_box(0);
v_isShared_764_ = v_isSharedCheck_770_;
goto v_resetjp_762_;
}
v_resetjp_762_:
{
uint8_t v___x_765_; lean_object* v___x_766_; lean_object* v___x_768_; 
v___x_765_ = 16;
v___x_766_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_apply2(v___x_765_, v_a_759_, v_a_761_);
if (v_isShared_764_ == 0)
{
lean_ctor_set(v___x_763_, 0, v___x_766_);
v___x_768_ = v___x_763_;
goto v_reusejp_767_;
}
else
{
lean_object* v_reuseFailAlloc_769_; 
v_reuseFailAlloc_769_ = lean_alloc_ctor(1, 1, 0);
lean_ctor_set(v_reuseFailAlloc_769_, 0, v___x_766_);
v___x_768_ = v_reuseFailAlloc_769_;
goto v_reusejp_767_;
}
v_reusejp_767_:
{
return v___x_768_;
}
}
}
}
}
case 10:
{
lean_object* v_a_771_; lean_object* v_a_772_; lean_object* v___x_773_; 
v_a_771_ = lean_ctor_get(v_term_640_, 0);
lean_inc_ref(v_a_771_);
v_a_772_ = lean_ctor_get(v_term_640_, 1);
lean_inc_ref(v_a_772_);
lean_dec_ref_known(v_term_640_, 2);
lean_inc(v_bindings_639_);
v___x_773_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_renderQueryTerm(v_sort_638_, v_bindings_639_, v_a_771_);
if (lean_obj_tag(v___x_773_) == 0)
{
lean_dec_ref(v_a_772_);
lean_dec(v_bindings_639_);
return v___x_773_;
}
else
{
lean_object* v_a_774_; lean_object* v___x_775_; 
v_a_774_ = lean_ctor_get(v___x_773_, 0);
lean_inc(v_a_774_);
lean_dec_ref_known(v___x_773_, 1);
v___x_775_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_renderQueryTerm(v_sort_638_, v_bindings_639_, v_a_772_);
if (lean_obj_tag(v___x_775_) == 0)
{
lean_dec(v_a_774_);
return v___x_775_;
}
else
{
lean_object* v_a_776_; lean_object* v___x_778_; uint8_t v_isShared_779_; uint8_t v_isSharedCheck_785_; 
v_a_776_ = lean_ctor_get(v___x_775_, 0);
v_isSharedCheck_785_ = !lean_is_exclusive(v___x_775_);
if (v_isSharedCheck_785_ == 0)
{
v___x_778_ = v___x_775_;
v_isShared_779_ = v_isSharedCheck_785_;
goto v_resetjp_777_;
}
else
{
lean_inc(v_a_776_);
lean_dec(v___x_775_);
v___x_778_ = lean_box(0);
v_isShared_779_ = v_isSharedCheck_785_;
goto v_resetjp_777_;
}
v_resetjp_777_:
{
uint8_t v___x_780_; lean_object* v___x_781_; lean_object* v___x_783_; 
v___x_780_ = 16;
v___x_781_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_apply2(v___x_780_, v_a_774_, v_a_776_);
if (v_isShared_779_ == 0)
{
lean_ctor_set(v___x_778_, 0, v___x_781_);
v___x_783_ = v___x_778_;
goto v_reusejp_782_;
}
else
{
lean_object* v_reuseFailAlloc_784_; 
v_reuseFailAlloc_784_ = lean_alloc_ctor(1, 1, 0);
lean_ctor_set(v_reuseFailAlloc_784_, 0, v___x_781_);
v___x_783_ = v_reuseFailAlloc_784_;
goto v_reusejp_782_;
}
v_reusejp_782_:
{
return v___x_783_;
}
}
}
}
}
case 11:
{
lean_object* v_a_786_; lean_object* v_a_787_; uint8_t v___x_788_; lean_object* v___x_789_; 
v_a_786_ = lean_ctor_get(v_term_640_, 0);
lean_inc_ref(v_a_786_);
v_a_787_ = lean_ctor_get(v_term_640_, 1);
lean_inc_ref(v_a_787_);
lean_dec_ref_known(v_term_640_, 2);
v___x_788_ = 0;
lean_inc(v_bindings_639_);
v___x_789_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_renderQueryTerm(v___x_788_, v_bindings_639_, v_a_786_);
if (lean_obj_tag(v___x_789_) == 0)
{
lean_dec_ref(v_a_787_);
lean_dec(v_bindings_639_);
return v___x_789_;
}
else
{
lean_object* v_a_790_; lean_object* v___x_791_; 
v_a_790_ = lean_ctor_get(v___x_789_, 0);
lean_inc(v_a_790_);
lean_dec_ref_known(v___x_789_, 1);
v___x_791_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_renderQueryTerm(v___x_788_, v_bindings_639_, v_a_787_);
if (lean_obj_tag(v___x_791_) == 0)
{
lean_dec(v_a_790_);
return v___x_791_;
}
else
{
lean_object* v_a_792_; lean_object* v___x_794_; uint8_t v_isShared_795_; uint8_t v_isSharedCheck_801_; 
v_a_792_ = lean_ctor_get(v___x_791_, 0);
v_isSharedCheck_801_ = !lean_is_exclusive(v___x_791_);
if (v_isSharedCheck_801_ == 0)
{
v___x_794_ = v___x_791_;
v_isShared_795_ = v_isSharedCheck_801_;
goto v_resetjp_793_;
}
else
{
lean_inc(v_a_792_);
lean_dec(v___x_791_);
v___x_794_ = lean_box(0);
v_isShared_795_ = v_isSharedCheck_801_;
goto v_resetjp_793_;
}
v_resetjp_793_:
{
uint8_t v___x_796_; lean_object* v___x_797_; lean_object* v___x_799_; 
v___x_796_ = 22;
v___x_797_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_apply2(v___x_796_, v_a_790_, v_a_792_);
if (v_isShared_795_ == 0)
{
lean_ctor_set(v___x_794_, 0, v___x_797_);
v___x_799_ = v___x_794_;
goto v_reusejp_798_;
}
else
{
lean_object* v_reuseFailAlloc_800_; 
v_reuseFailAlloc_800_ = lean_alloc_ctor(1, 1, 0);
lean_ctor_set(v_reuseFailAlloc_800_, 0, v___x_797_);
v___x_799_ = v_reuseFailAlloc_800_;
goto v_reusejp_798_;
}
v_reusejp_798_:
{
return v___x_799_;
}
}
}
}
}
case 12:
{
lean_object* v_a_802_; lean_object* v_a_803_; uint8_t v___x_804_; lean_object* v___x_805_; 
v_a_802_ = lean_ctor_get(v_term_640_, 0);
lean_inc_ref(v_a_802_);
v_a_803_ = lean_ctor_get(v_term_640_, 1);
lean_inc_ref(v_a_803_);
lean_dec_ref_known(v_term_640_, 2);
v___x_804_ = 0;
lean_inc(v_bindings_639_);
v___x_805_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_renderQueryTerm(v___x_804_, v_bindings_639_, v_a_802_);
if (lean_obj_tag(v___x_805_) == 0)
{
lean_dec_ref(v_a_803_);
lean_dec(v_bindings_639_);
return v___x_805_;
}
else
{
lean_object* v_a_806_; lean_object* v___x_807_; 
v_a_806_ = lean_ctor_get(v___x_805_, 0);
lean_inc(v_a_806_);
lean_dec_ref_known(v___x_805_, 1);
v___x_807_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_renderQueryTerm(v___x_804_, v_bindings_639_, v_a_803_);
if (lean_obj_tag(v___x_807_) == 0)
{
lean_dec(v_a_806_);
return v___x_807_;
}
else
{
lean_object* v_a_808_; lean_object* v___x_810_; uint8_t v_isShared_811_; uint8_t v_isSharedCheck_817_; 
v_a_808_ = lean_ctor_get(v___x_807_, 0);
v_isSharedCheck_817_ = !lean_is_exclusive(v___x_807_);
if (v_isSharedCheck_817_ == 0)
{
v___x_810_ = v___x_807_;
v_isShared_811_ = v_isSharedCheck_817_;
goto v_resetjp_809_;
}
else
{
lean_inc(v_a_808_);
lean_dec(v___x_807_);
v___x_810_ = lean_box(0);
v_isShared_811_ = v_isSharedCheck_817_;
goto v_resetjp_809_;
}
v_resetjp_809_:
{
uint8_t v___x_812_; lean_object* v___x_813_; lean_object* v___x_815_; 
v___x_812_ = 23;
v___x_813_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_apply2(v___x_812_, v_a_806_, v_a_808_);
if (v_isShared_811_ == 0)
{
lean_ctor_set(v___x_810_, 0, v___x_813_);
v___x_815_ = v___x_810_;
goto v_reusejp_814_;
}
else
{
lean_object* v_reuseFailAlloc_816_; 
v_reuseFailAlloc_816_ = lean_alloc_ctor(1, 1, 0);
lean_ctor_set(v_reuseFailAlloc_816_, 0, v___x_813_);
v___x_815_ = v_reuseFailAlloc_816_;
goto v_reusejp_814_;
}
v_reusejp_814_:
{
return v___x_815_;
}
}
}
}
}
case 13:
{
lean_object* v_a_818_; lean_object* v___x_819_; lean_object* v___x_820_; uint8_t v___x_821_; 
v_a_818_ = lean_ctor_get(v_term_640_, 0);
lean_inc(v_a_818_);
lean_dec_ref_known(v_term_640_, 1);
v___x_819_ = l_List_lengthTR___redArg(v_a_818_);
v___x_820_ = lean_unsigned_to_nat(2u);
v___x_821_ = lean_nat_dec_lt(v___x_819_, v___x_820_);
lean_dec(v___x_819_);
if (v___x_821_ == 0)
{
lean_object* v___x_822_; lean_object* v___x_823_; 
v___x_822_ = lean_box(0);
v___x_823_ = lp_llmlangLogosBinding_List_mapM_loop___at___00LLMLang_LogosBinding_renderQueryTerm_spec__0(v_sort_638_, v_bindings_639_, v_a_818_, v___x_822_);
if (lean_obj_tag(v___x_823_) == 0)
{
lean_object* v_a_824_; lean_object* v___x_826_; uint8_t v_isShared_827_; uint8_t v_isSharedCheck_831_; 
v_a_824_ = lean_ctor_get(v___x_823_, 0);
v_isSharedCheck_831_ = !lean_is_exclusive(v___x_823_);
if (v_isSharedCheck_831_ == 0)
{
v___x_826_ = v___x_823_;
v_isShared_827_ = v_isSharedCheck_831_;
goto v_resetjp_825_;
}
else
{
lean_inc(v_a_824_);
lean_dec(v___x_823_);
v___x_826_ = lean_box(0);
v_isShared_827_ = v_isSharedCheck_831_;
goto v_resetjp_825_;
}
v_resetjp_825_:
{
lean_object* v___x_829_; 
if (v_isShared_827_ == 0)
{
v___x_829_ = v___x_826_;
goto v_reusejp_828_;
}
else
{
lean_object* v_reuseFailAlloc_830_; 
v_reuseFailAlloc_830_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v_reuseFailAlloc_830_, 0, v_a_824_);
v___x_829_ = v_reuseFailAlloc_830_;
goto v_reusejp_828_;
}
v_reusejp_828_:
{
return v___x_829_;
}
}
}
else
{
lean_object* v_a_832_; uint8_t v___x_833_; lean_object* v___x_834_; 
v_a_832_ = lean_ctor_get(v___x_823_, 0);
lean_inc(v_a_832_);
lean_dec_ref_known(v___x_823_, 1);
v___x_833_ = 13;
v___x_834_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_applyRightAssocNil(v___x_833_, v_a_832_);
return v___x_834_;
}
}
else
{
lean_object* v___x_835_; 
lean_dec(v_a_818_);
lean_dec(v_bindings_639_);
v___x_835_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_LogosBinding_renderQueryTerm___closed__1));
return v___x_835_;
}
}
case 14:
{
lean_object* v_a_836_; lean_object* v___x_837_; lean_object* v___x_838_; uint8_t v___x_839_; 
v_a_836_ = lean_ctor_get(v_term_640_, 0);
lean_inc(v_a_836_);
lean_dec_ref_known(v_term_640_, 1);
v___x_837_ = l_List_lengthTR___redArg(v_a_836_);
v___x_838_ = lean_unsigned_to_nat(2u);
v___x_839_ = lean_nat_dec_lt(v___x_837_, v___x_838_);
lean_dec(v___x_837_);
if (v___x_839_ == 0)
{
lean_object* v___x_840_; lean_object* v___x_841_; 
v___x_840_ = lean_box(0);
v___x_841_ = lp_llmlangLogosBinding_List_mapM_loop___at___00LLMLang_LogosBinding_renderQueryTerm_spec__0(v_sort_638_, v_bindings_639_, v_a_836_, v___x_840_);
if (lean_obj_tag(v___x_841_) == 0)
{
lean_object* v_a_842_; lean_object* v___x_844_; uint8_t v_isShared_845_; uint8_t v_isSharedCheck_849_; 
v_a_842_ = lean_ctor_get(v___x_841_, 0);
v_isSharedCheck_849_ = !lean_is_exclusive(v___x_841_);
if (v_isSharedCheck_849_ == 0)
{
v___x_844_ = v___x_841_;
v_isShared_845_ = v_isSharedCheck_849_;
goto v_resetjp_843_;
}
else
{
lean_inc(v_a_842_);
lean_dec(v___x_841_);
v___x_844_ = lean_box(0);
v_isShared_845_ = v_isSharedCheck_849_;
goto v_resetjp_843_;
}
v_resetjp_843_:
{
lean_object* v___x_847_; 
if (v_isShared_845_ == 0)
{
v___x_847_ = v___x_844_;
goto v_reusejp_846_;
}
else
{
lean_object* v_reuseFailAlloc_848_; 
v_reuseFailAlloc_848_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v_reuseFailAlloc_848_, 0, v_a_842_);
v___x_847_ = v_reuseFailAlloc_848_;
goto v_reusejp_846_;
}
v_reusejp_846_:
{
return v___x_847_;
}
}
}
else
{
lean_object* v_a_850_; uint8_t v___x_851_; lean_object* v___x_852_; 
v_a_850_ = lean_ctor_get(v___x_841_, 0);
lean_inc(v_a_850_);
lean_dec_ref_known(v___x_841_, 1);
v___x_851_ = 12;
v___x_852_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_applyRightAssocNil(v___x_851_, v_a_850_);
return v___x_852_;
}
}
else
{
lean_object* v___x_853_; 
lean_dec(v_a_836_);
lean_dec(v_bindings_639_);
v___x_853_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_LogosBinding_renderQueryTerm___closed__3));
return v___x_853_;
}
}
default: 
{
lean_object* v_a_854_; lean_object* v_a_855_; lean_object* v_a_856_; lean_object* v___x_857_; 
v_a_854_ = lean_ctor_get(v_term_640_, 0);
lean_inc_ref(v_a_854_);
v_a_855_ = lean_ctor_get(v_term_640_, 1);
lean_inc_ref(v_a_855_);
v_a_856_ = lean_ctor_get(v_term_640_, 2);
lean_inc_ref(v_a_856_);
lean_dec_ref_known(v_term_640_, 3);
lean_inc(v_bindings_639_);
v___x_857_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_renderQueryTerm(v_sort_638_, v_bindings_639_, v_a_854_);
if (lean_obj_tag(v___x_857_) == 0)
{
lean_dec_ref(v_a_856_);
lean_dec_ref(v_a_855_);
lean_dec(v_bindings_639_);
return v___x_857_;
}
else
{
lean_object* v_a_858_; lean_object* v___x_859_; 
v_a_858_ = lean_ctor_get(v___x_857_, 0);
lean_inc(v_a_858_);
lean_dec_ref_known(v___x_857_, 1);
lean_inc(v_bindings_639_);
v___x_859_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_renderQueryTerm(v_sort_638_, v_bindings_639_, v_a_855_);
if (lean_obj_tag(v___x_859_) == 0)
{
lean_dec(v_a_858_);
lean_dec_ref(v_a_856_);
lean_dec(v_bindings_639_);
return v___x_859_;
}
else
{
lean_object* v_a_860_; lean_object* v___x_861_; 
v_a_860_ = lean_ctor_get(v___x_859_, 0);
lean_inc(v_a_860_);
lean_dec_ref_known(v___x_859_, 1);
v___x_861_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_renderQueryTerm(v_sort_638_, v_bindings_639_, v_a_856_);
if (lean_obj_tag(v___x_861_) == 0)
{
lean_dec(v_a_860_);
lean_dec(v_a_858_);
return v___x_861_;
}
else
{
lean_object* v_a_862_; lean_object* v___x_864_; uint8_t v_isShared_865_; uint8_t v_isSharedCheck_871_; 
v_a_862_ = lean_ctor_get(v___x_861_, 0);
v_isSharedCheck_871_ = !lean_is_exclusive(v___x_861_);
if (v_isSharedCheck_871_ == 0)
{
v___x_864_ = v___x_861_;
v_isShared_865_ = v_isSharedCheck_871_;
goto v_resetjp_863_;
}
else
{
lean_inc(v_a_862_);
lean_dec(v___x_861_);
v___x_864_ = lean_box(0);
v_isShared_865_ = v_isSharedCheck_871_;
goto v_resetjp_863_;
}
v_resetjp_863_:
{
uint8_t v___x_866_; lean_object* v___x_867_; lean_object* v___x_869_; 
v___x_866_ = 10;
v___x_867_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_apply3(v___x_866_, v_a_858_, v_a_860_, v_a_862_);
if (v_isShared_865_ == 0)
{
lean_ctor_set(v___x_864_, 0, v___x_867_);
v___x_869_ = v___x_864_;
goto v_reusejp_868_;
}
else
{
lean_object* v_reuseFailAlloc_870_; 
v_reuseFailAlloc_870_ = lean_alloc_ctor(1, 1, 0);
lean_ctor_set(v_reuseFailAlloc_870_, 0, v___x_867_);
v___x_869_ = v_reuseFailAlloc_870_;
goto v_reusejp_868_;
}
v_reusejp_868_:
{
return v___x_869_;
}
}
}
}
}
}
}
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_mapM_loop___at___00LLMLang_LogosBinding_renderQueryTerm_spec__0(uint8_t v_sort_872_, lean_object* v_bindings_873_, lean_object* v_x_874_, lean_object* v_x_875_){
_start:
{
if (lean_obj_tag(v_x_874_) == 0)
{
lean_object* v___x_876_; lean_object* v___x_877_; 
lean_dec(v_bindings_873_);
v___x_876_ = l_List_reverse___redArg(v_x_875_);
v___x_877_ = lean_alloc_ctor(1, 1, 0);
lean_ctor_set(v___x_877_, 0, v___x_876_);
return v___x_877_;
}
else
{
lean_object* v_head_878_; lean_object* v_tail_879_; lean_object* v___x_881_; uint8_t v_isShared_882_; uint8_t v_isSharedCheck_897_; 
v_head_878_ = lean_ctor_get(v_x_874_, 0);
v_tail_879_ = lean_ctor_get(v_x_874_, 1);
v_isSharedCheck_897_ = !lean_is_exclusive(v_x_874_);
if (v_isSharedCheck_897_ == 0)
{
v___x_881_ = v_x_874_;
v_isShared_882_ = v_isSharedCheck_897_;
goto v_resetjp_880_;
}
else
{
lean_inc(v_tail_879_);
lean_inc(v_head_878_);
lean_dec(v_x_874_);
v___x_881_ = lean_box(0);
v_isShared_882_ = v_isSharedCheck_897_;
goto v_resetjp_880_;
}
v_resetjp_880_:
{
lean_object* v___x_883_; 
lean_inc(v_bindings_873_);
v___x_883_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_renderQueryTerm(v_sort_872_, v_bindings_873_, v_head_878_);
if (lean_obj_tag(v___x_883_) == 0)
{
lean_object* v_a_884_; lean_object* v___x_886_; uint8_t v_isShared_887_; uint8_t v_isSharedCheck_891_; 
lean_del_object(v___x_881_);
lean_dec(v_tail_879_);
lean_dec(v_x_875_);
lean_dec(v_bindings_873_);
v_a_884_ = lean_ctor_get(v___x_883_, 0);
v_isSharedCheck_891_ = !lean_is_exclusive(v___x_883_);
if (v_isSharedCheck_891_ == 0)
{
v___x_886_ = v___x_883_;
v_isShared_887_ = v_isSharedCheck_891_;
goto v_resetjp_885_;
}
else
{
lean_inc(v_a_884_);
lean_dec(v___x_883_);
v___x_886_ = lean_box(0);
v_isShared_887_ = v_isSharedCheck_891_;
goto v_resetjp_885_;
}
v_resetjp_885_:
{
lean_object* v___x_889_; 
if (v_isShared_887_ == 0)
{
v___x_889_ = v___x_886_;
goto v_reusejp_888_;
}
else
{
lean_object* v_reuseFailAlloc_890_; 
v_reuseFailAlloc_890_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v_reuseFailAlloc_890_, 0, v_a_884_);
v___x_889_ = v_reuseFailAlloc_890_;
goto v_reusejp_888_;
}
v_reusejp_888_:
{
return v___x_889_;
}
}
}
else
{
lean_object* v_a_892_; lean_object* v___x_894_; 
v_a_892_ = lean_ctor_get(v___x_883_, 0);
lean_inc(v_a_892_);
lean_dec_ref_known(v___x_883_, 1);
if (v_isShared_882_ == 0)
{
lean_ctor_set(v___x_881_, 1, v_x_875_);
lean_ctor_set(v___x_881_, 0, v_a_892_);
v___x_894_ = v___x_881_;
goto v_reusejp_893_;
}
else
{
lean_object* v_reuseFailAlloc_896_; 
v_reuseFailAlloc_896_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v_reuseFailAlloc_896_, 0, v_a_892_);
lean_ctor_set(v_reuseFailAlloc_896_, 1, v_x_875_);
v___x_894_ = v_reuseFailAlloc_896_;
goto v_reusejp_893_;
}
v_reusejp_893_:
{
v_x_874_ = v_tail_879_;
v_x_875_ = v___x_894_;
goto _start;
}
}
}
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_mapM_loop___at___00LLMLang_LogosBinding_renderQueryTerm_spec__0___boxed(lean_object* v_sort_898_, lean_object* v_bindings_899_, lean_object* v_x_900_, lean_object* v_x_901_){
_start:
{
uint8_t v_sort_boxed_902_; lean_object* v_res_903_; 
v_sort_boxed_902_ = lean_unbox(v_sort_898_);
v_res_903_ = lp_llmlangLogosBinding_List_mapM_loop___at___00LLMLang_LogosBinding_renderQueryTerm_spec__0(v_sort_boxed_902_, v_bindings_899_, v_x_900_, v_x_901_);
return v_res_903_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_renderQueryTerm___boxed(lean_object* v_sort_904_, lean_object* v_bindings_905_, lean_object* v_term_906_){
_start:
{
uint8_t v_sort_boxed_907_; lean_object* v_res_908_; 
v_sort_boxed_907_ = lean_unbox(v_sort_904_);
v_res_908_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_renderQueryTerm(v_sort_boxed_907_, v_bindings_905_, v_term_906_);
return v_res_908_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_renderQueryTerm_match__1_splitter___redArg(uint8_t v_sort_909_, lean_object* v_term_910_, lean_object* v_h__1_911_, lean_object* v_h__2_912_, lean_object* v_h__3_913_, lean_object* v_h__4_914_, lean_object* v_h__5_915_, lean_object* v_h__6_916_, lean_object* v_h__7_917_, lean_object* v_h__8_918_, lean_object* v_h__9_919_, lean_object* v_h__10_920_, lean_object* v_h__11_921_, lean_object* v_h__12_922_, lean_object* v_h__13_923_, lean_object* v_h__14_924_, lean_object* v_h__15_925_, lean_object* v_h__16_926_, lean_object* v_h__17_927_){
_start:
{
if (v_sort_909_ == 0)
{
lean_dec(v_h__17_927_);
lean_dec(v_h__16_926_);
lean_dec(v_h__15_925_);
lean_dec(v_h__14_924_);
lean_dec(v_h__13_923_);
lean_dec(v_h__12_922_);
lean_dec(v_h__11_921_);
lean_dec(v_h__10_920_);
lean_dec(v_h__9_919_);
lean_dec(v_h__8_918_);
switch(lean_obj_tag(v_term_910_))
{
case 0:
{
lean_object* v_a_928_; lean_object* v___x_929_; 
lean_dec(v_h__7_917_);
lean_dec(v_h__6_916_);
lean_dec(v_h__5_915_);
lean_dec(v_h__4_914_);
lean_dec(v_h__3_913_);
lean_dec(v_h__2_912_);
v_a_928_ = lean_ctor_get(v_term_910_, 0);
lean_inc(v_a_928_);
lean_dec_ref_known(v_term_910_, 1);
v___x_929_ = lean_apply_1(v_h__1_911_, v_a_928_);
return v___x_929_;
}
case 2:
{
lean_object* v_a_930_; lean_object* v___x_931_; 
lean_dec(v_h__7_917_);
lean_dec(v_h__6_916_);
lean_dec(v_h__5_915_);
lean_dec(v_h__4_914_);
lean_dec(v_h__3_913_);
lean_dec(v_h__1_911_);
v_a_930_ = lean_ctor_get(v_term_910_, 0);
lean_inc_ref(v_a_930_);
lean_dec_ref_known(v_term_910_, 1);
v___x_931_ = lean_apply_1(v_h__2_912_, v_a_930_);
return v___x_931_;
}
case 5:
{
lean_object* v_a_932_; lean_object* v___x_933_; 
lean_dec(v_h__7_917_);
lean_dec(v_h__6_916_);
lean_dec(v_h__5_915_);
lean_dec(v_h__4_914_);
lean_dec(v_h__2_912_);
lean_dec(v_h__1_911_);
v_a_932_ = lean_ctor_get(v_term_910_, 0);
lean_inc_ref(v_a_932_);
lean_dec_ref_known(v_term_910_, 1);
v___x_933_ = lean_apply_1(v_h__3_913_, v_a_932_);
return v___x_933_;
}
case 6:
{
lean_object* v_a_934_; lean_object* v_a_935_; lean_object* v___x_936_; 
lean_dec(v_h__7_917_);
lean_dec(v_h__6_916_);
lean_dec(v_h__5_915_);
lean_dec(v_h__3_913_);
lean_dec(v_h__2_912_);
lean_dec(v_h__1_911_);
v_a_934_ = lean_ctor_get(v_term_910_, 0);
lean_inc_ref(v_a_934_);
v_a_935_ = lean_ctor_get(v_term_910_, 1);
lean_inc_ref(v_a_935_);
lean_dec_ref_known(v_term_910_, 2);
v___x_936_ = lean_apply_2(v_h__4_914_, v_a_934_, v_a_935_);
return v___x_936_;
}
case 7:
{
lean_object* v_a_937_; lean_object* v_a_938_; lean_object* v___x_939_; 
lean_dec(v_h__7_917_);
lean_dec(v_h__6_916_);
lean_dec(v_h__4_914_);
lean_dec(v_h__3_913_);
lean_dec(v_h__2_912_);
lean_dec(v_h__1_911_);
v_a_937_ = lean_ctor_get(v_term_910_, 0);
lean_inc_ref(v_a_937_);
v_a_938_ = lean_ctor_get(v_term_910_, 1);
lean_inc_ref(v_a_938_);
lean_dec_ref_known(v_term_910_, 2);
v___x_939_ = lean_apply_2(v_h__5_915_, v_a_937_, v_a_938_);
return v___x_939_;
}
case 8:
{
lean_object* v_a_940_; lean_object* v_a_941_; lean_object* v___x_942_; 
lean_dec(v_h__7_917_);
lean_dec(v_h__5_915_);
lean_dec(v_h__4_914_);
lean_dec(v_h__3_913_);
lean_dec(v_h__2_912_);
lean_dec(v_h__1_911_);
v_a_940_ = lean_ctor_get(v_term_910_, 0);
lean_inc_ref(v_a_940_);
v_a_941_ = lean_ctor_get(v_term_910_, 1);
lean_inc_ref(v_a_941_);
lean_dec_ref_known(v_term_910_, 2);
v___x_942_ = lean_apply_2(v_h__6_916_, v_a_940_, v_a_941_);
return v___x_942_;
}
default: 
{
lean_object* v_a_943_; lean_object* v_a_944_; lean_object* v_a_945_; lean_object* v___x_946_; 
lean_dec(v_h__6_916_);
lean_dec(v_h__5_915_);
lean_dec(v_h__4_914_);
lean_dec(v_h__3_913_);
lean_dec(v_h__2_912_);
lean_dec(v_h__1_911_);
v_a_943_ = lean_ctor_get(v_term_910_, 0);
lean_inc_ref(v_a_943_);
v_a_944_ = lean_ctor_get(v_term_910_, 1);
lean_inc_ref(v_a_944_);
v_a_945_ = lean_ctor_get(v_term_910_, 2);
lean_inc_ref(v_a_945_);
lean_dec_ref_known(v_term_910_, 3);
v___x_946_ = lean_apply_3(v_h__7_917_, v_a_943_, v_a_944_, v_a_945_);
return v___x_946_;
}
}
}
else
{
lean_dec(v_h__7_917_);
lean_dec(v_h__6_916_);
lean_dec(v_h__5_915_);
lean_dec(v_h__4_914_);
lean_dec(v_h__3_913_);
lean_dec(v_h__2_912_);
lean_dec(v_h__1_911_);
switch(lean_obj_tag(v_term_910_))
{
case 1:
{
uint8_t v_a_947_; lean_object* v___x_948_; lean_object* v___x_949_; 
lean_dec(v_h__17_927_);
lean_dec(v_h__16_926_);
lean_dec(v_h__15_925_);
lean_dec(v_h__14_924_);
lean_dec(v_h__13_923_);
lean_dec(v_h__12_922_);
lean_dec(v_h__11_921_);
lean_dec(v_h__10_920_);
lean_dec(v_h__9_919_);
v_a_947_ = lean_ctor_get_uint8(v_term_910_, 0);
lean_dec_ref_known(v_term_910_, 0);
v___x_948_ = lean_box(v_a_947_);
v___x_949_ = lean_apply_1(v_h__8_918_, v___x_948_);
return v___x_949_;
}
case 3:
{
lean_object* v_a_950_; lean_object* v___x_951_; 
lean_dec(v_h__17_927_);
lean_dec(v_h__16_926_);
lean_dec(v_h__15_925_);
lean_dec(v_h__14_924_);
lean_dec(v_h__13_923_);
lean_dec(v_h__12_922_);
lean_dec(v_h__11_921_);
lean_dec(v_h__10_920_);
lean_dec(v_h__8_918_);
v_a_950_ = lean_ctor_get(v_term_910_, 0);
lean_inc_ref(v_a_950_);
lean_dec_ref_known(v_term_910_, 1);
v___x_951_ = lean_apply_1(v_h__9_919_, v_a_950_);
return v___x_951_;
}
case 4:
{
lean_object* v_a_952_; lean_object* v___x_953_; 
lean_dec(v_h__17_927_);
lean_dec(v_h__16_926_);
lean_dec(v_h__15_925_);
lean_dec(v_h__14_924_);
lean_dec(v_h__13_923_);
lean_dec(v_h__12_922_);
lean_dec(v_h__11_921_);
lean_dec(v_h__9_919_);
lean_dec(v_h__8_918_);
v_a_952_ = lean_ctor_get(v_term_910_, 0);
lean_inc_ref(v_a_952_);
lean_dec_ref_known(v_term_910_, 1);
v___x_953_ = lean_apply_1(v_h__10_920_, v_a_952_);
return v___x_953_;
}
case 9:
{
lean_object* v_a_954_; lean_object* v_a_955_; lean_object* v___x_956_; 
lean_dec(v_h__17_927_);
lean_dec(v_h__16_926_);
lean_dec(v_h__15_925_);
lean_dec(v_h__14_924_);
lean_dec(v_h__13_923_);
lean_dec(v_h__12_922_);
lean_dec(v_h__10_920_);
lean_dec(v_h__9_919_);
lean_dec(v_h__8_918_);
v_a_954_ = lean_ctor_get(v_term_910_, 0);
lean_inc_ref(v_a_954_);
v_a_955_ = lean_ctor_get(v_term_910_, 1);
lean_inc_ref(v_a_955_);
lean_dec_ref_known(v_term_910_, 2);
v___x_956_ = lean_apply_2(v_h__11_921_, v_a_954_, v_a_955_);
return v___x_956_;
}
case 10:
{
lean_object* v_a_957_; lean_object* v_a_958_; lean_object* v___x_959_; 
lean_dec(v_h__17_927_);
lean_dec(v_h__16_926_);
lean_dec(v_h__15_925_);
lean_dec(v_h__14_924_);
lean_dec(v_h__13_923_);
lean_dec(v_h__11_921_);
lean_dec(v_h__10_920_);
lean_dec(v_h__9_919_);
lean_dec(v_h__8_918_);
v_a_957_ = lean_ctor_get(v_term_910_, 0);
lean_inc_ref(v_a_957_);
v_a_958_ = lean_ctor_get(v_term_910_, 1);
lean_inc_ref(v_a_958_);
lean_dec_ref_known(v_term_910_, 2);
v___x_959_ = lean_apply_2(v_h__12_922_, v_a_957_, v_a_958_);
return v___x_959_;
}
case 11:
{
lean_object* v_a_960_; lean_object* v_a_961_; lean_object* v___x_962_; 
lean_dec(v_h__17_927_);
lean_dec(v_h__16_926_);
lean_dec(v_h__15_925_);
lean_dec(v_h__14_924_);
lean_dec(v_h__12_922_);
lean_dec(v_h__11_921_);
lean_dec(v_h__10_920_);
lean_dec(v_h__9_919_);
lean_dec(v_h__8_918_);
v_a_960_ = lean_ctor_get(v_term_910_, 0);
lean_inc_ref(v_a_960_);
v_a_961_ = lean_ctor_get(v_term_910_, 1);
lean_inc_ref(v_a_961_);
lean_dec_ref_known(v_term_910_, 2);
v___x_962_ = lean_apply_2(v_h__13_923_, v_a_960_, v_a_961_);
return v___x_962_;
}
case 12:
{
lean_object* v_a_963_; lean_object* v_a_964_; lean_object* v___x_965_; 
lean_dec(v_h__17_927_);
lean_dec(v_h__16_926_);
lean_dec(v_h__15_925_);
lean_dec(v_h__13_923_);
lean_dec(v_h__12_922_);
lean_dec(v_h__11_921_);
lean_dec(v_h__10_920_);
lean_dec(v_h__9_919_);
lean_dec(v_h__8_918_);
v_a_963_ = lean_ctor_get(v_term_910_, 0);
lean_inc_ref(v_a_963_);
v_a_964_ = lean_ctor_get(v_term_910_, 1);
lean_inc_ref(v_a_964_);
lean_dec_ref_known(v_term_910_, 2);
v___x_965_ = lean_apply_2(v_h__14_924_, v_a_963_, v_a_964_);
return v___x_965_;
}
case 13:
{
lean_object* v_a_966_; lean_object* v___x_967_; 
lean_dec(v_h__17_927_);
lean_dec(v_h__16_926_);
lean_dec(v_h__14_924_);
lean_dec(v_h__13_923_);
lean_dec(v_h__12_922_);
lean_dec(v_h__11_921_);
lean_dec(v_h__10_920_);
lean_dec(v_h__9_919_);
lean_dec(v_h__8_918_);
v_a_966_ = lean_ctor_get(v_term_910_, 0);
lean_inc(v_a_966_);
lean_dec_ref_known(v_term_910_, 1);
v___x_967_ = lean_apply_1(v_h__15_925_, v_a_966_);
return v___x_967_;
}
case 14:
{
lean_object* v_a_968_; lean_object* v___x_969_; 
lean_dec(v_h__17_927_);
lean_dec(v_h__15_925_);
lean_dec(v_h__14_924_);
lean_dec(v_h__13_923_);
lean_dec(v_h__12_922_);
lean_dec(v_h__11_921_);
lean_dec(v_h__10_920_);
lean_dec(v_h__9_919_);
lean_dec(v_h__8_918_);
v_a_968_ = lean_ctor_get(v_term_910_, 0);
lean_inc(v_a_968_);
lean_dec_ref_known(v_term_910_, 1);
v___x_969_ = lean_apply_1(v_h__16_926_, v_a_968_);
return v___x_969_;
}
default: 
{
lean_object* v_a_970_; lean_object* v_a_971_; lean_object* v_a_972_; lean_object* v___x_973_; 
lean_dec(v_h__16_926_);
lean_dec(v_h__15_925_);
lean_dec(v_h__14_924_);
lean_dec(v_h__13_923_);
lean_dec(v_h__12_922_);
lean_dec(v_h__11_921_);
lean_dec(v_h__10_920_);
lean_dec(v_h__9_919_);
lean_dec(v_h__8_918_);
v_a_970_ = lean_ctor_get(v_term_910_, 0);
lean_inc_ref(v_a_970_);
v_a_971_ = lean_ctor_get(v_term_910_, 1);
lean_inc_ref(v_a_971_);
v_a_972_ = lean_ctor_get(v_term_910_, 2);
lean_inc_ref(v_a_972_);
lean_dec_ref_known(v_term_910_, 3);
v___x_973_ = lean_apply_3(v_h__17_927_, v_a_970_, v_a_971_, v_a_972_);
return v___x_973_;
}
}
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_renderQueryTerm_match__1_splitter___redArg___boxed(lean_object** _args){
lean_object* v_sort_974_ = _args[0];
lean_object* v_term_975_ = _args[1];
lean_object* v_h__1_976_ = _args[2];
lean_object* v_h__2_977_ = _args[3];
lean_object* v_h__3_978_ = _args[4];
lean_object* v_h__4_979_ = _args[5];
lean_object* v_h__5_980_ = _args[6];
lean_object* v_h__6_981_ = _args[7];
lean_object* v_h__7_982_ = _args[8];
lean_object* v_h__8_983_ = _args[9];
lean_object* v_h__9_984_ = _args[10];
lean_object* v_h__10_985_ = _args[11];
lean_object* v_h__11_986_ = _args[12];
lean_object* v_h__12_987_ = _args[13];
lean_object* v_h__13_988_ = _args[14];
lean_object* v_h__14_989_ = _args[15];
lean_object* v_h__15_990_ = _args[16];
lean_object* v_h__16_991_ = _args[17];
lean_object* v_h__17_992_ = _args[18];
_start:
{
uint8_t v_sort_373__boxed_993_; lean_object* v_res_994_; 
v_sort_373__boxed_993_ = lean_unbox(v_sort_974_);
v_res_994_ = lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_renderQueryTerm_match__1_splitter___redArg(v_sort_373__boxed_993_, v_term_975_, v_h__1_976_, v_h__2_977_, v_h__3_978_, v_h__4_979_, v_h__5_980_, v_h__6_981_, v_h__7_982_, v_h__8_983_, v_h__9_984_, v_h__10_985_, v_h__11_986_, v_h__12_987_, v_h__13_988_, v_h__14_989_, v_h__15_990_, v_h__16_991_, v_h__17_992_);
return v_res_994_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_renderQueryTerm_match__1_splitter(lean_object* v_motive_995_, uint8_t v_sort_996_, lean_object* v_term_997_, lean_object* v_h__1_998_, lean_object* v_h__2_999_, lean_object* v_h__3_1000_, lean_object* v_h__4_1001_, lean_object* v_h__5_1002_, lean_object* v_h__6_1003_, lean_object* v_h__7_1004_, lean_object* v_h__8_1005_, lean_object* v_h__9_1006_, lean_object* v_h__10_1007_, lean_object* v_h__11_1008_, lean_object* v_h__12_1009_, lean_object* v_h__13_1010_, lean_object* v_h__14_1011_, lean_object* v_h__15_1012_, lean_object* v_h__16_1013_, lean_object* v_h__17_1014_){
_start:
{
if (v_sort_996_ == 0)
{
lean_dec(v_h__17_1014_);
lean_dec(v_h__16_1013_);
lean_dec(v_h__15_1012_);
lean_dec(v_h__14_1011_);
lean_dec(v_h__13_1010_);
lean_dec(v_h__12_1009_);
lean_dec(v_h__11_1008_);
lean_dec(v_h__10_1007_);
lean_dec(v_h__9_1006_);
lean_dec(v_h__8_1005_);
switch(lean_obj_tag(v_term_997_))
{
case 0:
{
lean_object* v_a_1015_; lean_object* v___x_1016_; 
lean_dec(v_h__7_1004_);
lean_dec(v_h__6_1003_);
lean_dec(v_h__5_1002_);
lean_dec(v_h__4_1001_);
lean_dec(v_h__3_1000_);
lean_dec(v_h__2_999_);
v_a_1015_ = lean_ctor_get(v_term_997_, 0);
lean_inc(v_a_1015_);
lean_dec_ref_known(v_term_997_, 1);
v___x_1016_ = lean_apply_1(v_h__1_998_, v_a_1015_);
return v___x_1016_;
}
case 2:
{
lean_object* v_a_1017_; lean_object* v___x_1018_; 
lean_dec(v_h__7_1004_);
lean_dec(v_h__6_1003_);
lean_dec(v_h__5_1002_);
lean_dec(v_h__4_1001_);
lean_dec(v_h__3_1000_);
lean_dec(v_h__1_998_);
v_a_1017_ = lean_ctor_get(v_term_997_, 0);
lean_inc_ref(v_a_1017_);
lean_dec_ref_known(v_term_997_, 1);
v___x_1018_ = lean_apply_1(v_h__2_999_, v_a_1017_);
return v___x_1018_;
}
case 5:
{
lean_object* v_a_1019_; lean_object* v___x_1020_; 
lean_dec(v_h__7_1004_);
lean_dec(v_h__6_1003_);
lean_dec(v_h__5_1002_);
lean_dec(v_h__4_1001_);
lean_dec(v_h__2_999_);
lean_dec(v_h__1_998_);
v_a_1019_ = lean_ctor_get(v_term_997_, 0);
lean_inc_ref(v_a_1019_);
lean_dec_ref_known(v_term_997_, 1);
v___x_1020_ = lean_apply_1(v_h__3_1000_, v_a_1019_);
return v___x_1020_;
}
case 6:
{
lean_object* v_a_1021_; lean_object* v_a_1022_; lean_object* v___x_1023_; 
lean_dec(v_h__7_1004_);
lean_dec(v_h__6_1003_);
lean_dec(v_h__5_1002_);
lean_dec(v_h__3_1000_);
lean_dec(v_h__2_999_);
lean_dec(v_h__1_998_);
v_a_1021_ = lean_ctor_get(v_term_997_, 0);
lean_inc_ref(v_a_1021_);
v_a_1022_ = lean_ctor_get(v_term_997_, 1);
lean_inc_ref(v_a_1022_);
lean_dec_ref_known(v_term_997_, 2);
v___x_1023_ = lean_apply_2(v_h__4_1001_, v_a_1021_, v_a_1022_);
return v___x_1023_;
}
case 7:
{
lean_object* v_a_1024_; lean_object* v_a_1025_; lean_object* v___x_1026_; 
lean_dec(v_h__7_1004_);
lean_dec(v_h__6_1003_);
lean_dec(v_h__4_1001_);
lean_dec(v_h__3_1000_);
lean_dec(v_h__2_999_);
lean_dec(v_h__1_998_);
v_a_1024_ = lean_ctor_get(v_term_997_, 0);
lean_inc_ref(v_a_1024_);
v_a_1025_ = lean_ctor_get(v_term_997_, 1);
lean_inc_ref(v_a_1025_);
lean_dec_ref_known(v_term_997_, 2);
v___x_1026_ = lean_apply_2(v_h__5_1002_, v_a_1024_, v_a_1025_);
return v___x_1026_;
}
case 8:
{
lean_object* v_a_1027_; lean_object* v_a_1028_; lean_object* v___x_1029_; 
lean_dec(v_h__7_1004_);
lean_dec(v_h__5_1002_);
lean_dec(v_h__4_1001_);
lean_dec(v_h__3_1000_);
lean_dec(v_h__2_999_);
lean_dec(v_h__1_998_);
v_a_1027_ = lean_ctor_get(v_term_997_, 0);
lean_inc_ref(v_a_1027_);
v_a_1028_ = lean_ctor_get(v_term_997_, 1);
lean_inc_ref(v_a_1028_);
lean_dec_ref_known(v_term_997_, 2);
v___x_1029_ = lean_apply_2(v_h__6_1003_, v_a_1027_, v_a_1028_);
return v___x_1029_;
}
default: 
{
lean_object* v_a_1030_; lean_object* v_a_1031_; lean_object* v_a_1032_; lean_object* v___x_1033_; 
lean_dec(v_h__6_1003_);
lean_dec(v_h__5_1002_);
lean_dec(v_h__4_1001_);
lean_dec(v_h__3_1000_);
lean_dec(v_h__2_999_);
lean_dec(v_h__1_998_);
v_a_1030_ = lean_ctor_get(v_term_997_, 0);
lean_inc_ref(v_a_1030_);
v_a_1031_ = lean_ctor_get(v_term_997_, 1);
lean_inc_ref(v_a_1031_);
v_a_1032_ = lean_ctor_get(v_term_997_, 2);
lean_inc_ref(v_a_1032_);
lean_dec_ref_known(v_term_997_, 3);
v___x_1033_ = lean_apply_3(v_h__7_1004_, v_a_1030_, v_a_1031_, v_a_1032_);
return v___x_1033_;
}
}
}
else
{
lean_dec(v_h__7_1004_);
lean_dec(v_h__6_1003_);
lean_dec(v_h__5_1002_);
lean_dec(v_h__4_1001_);
lean_dec(v_h__3_1000_);
lean_dec(v_h__2_999_);
lean_dec(v_h__1_998_);
switch(lean_obj_tag(v_term_997_))
{
case 1:
{
uint8_t v_a_1034_; lean_object* v___x_1035_; lean_object* v___x_1036_; 
lean_dec(v_h__17_1014_);
lean_dec(v_h__16_1013_);
lean_dec(v_h__15_1012_);
lean_dec(v_h__14_1011_);
lean_dec(v_h__13_1010_);
lean_dec(v_h__12_1009_);
lean_dec(v_h__11_1008_);
lean_dec(v_h__10_1007_);
lean_dec(v_h__9_1006_);
v_a_1034_ = lean_ctor_get_uint8(v_term_997_, 0);
lean_dec_ref_known(v_term_997_, 0);
v___x_1035_ = lean_box(v_a_1034_);
v___x_1036_ = lean_apply_1(v_h__8_1005_, v___x_1035_);
return v___x_1036_;
}
case 3:
{
lean_object* v_a_1037_; lean_object* v___x_1038_; 
lean_dec(v_h__17_1014_);
lean_dec(v_h__16_1013_);
lean_dec(v_h__15_1012_);
lean_dec(v_h__14_1011_);
lean_dec(v_h__13_1010_);
lean_dec(v_h__12_1009_);
lean_dec(v_h__11_1008_);
lean_dec(v_h__10_1007_);
lean_dec(v_h__8_1005_);
v_a_1037_ = lean_ctor_get(v_term_997_, 0);
lean_inc_ref(v_a_1037_);
lean_dec_ref_known(v_term_997_, 1);
v___x_1038_ = lean_apply_1(v_h__9_1006_, v_a_1037_);
return v___x_1038_;
}
case 4:
{
lean_object* v_a_1039_; lean_object* v___x_1040_; 
lean_dec(v_h__17_1014_);
lean_dec(v_h__16_1013_);
lean_dec(v_h__15_1012_);
lean_dec(v_h__14_1011_);
lean_dec(v_h__13_1010_);
lean_dec(v_h__12_1009_);
lean_dec(v_h__11_1008_);
lean_dec(v_h__9_1006_);
lean_dec(v_h__8_1005_);
v_a_1039_ = lean_ctor_get(v_term_997_, 0);
lean_inc_ref(v_a_1039_);
lean_dec_ref_known(v_term_997_, 1);
v___x_1040_ = lean_apply_1(v_h__10_1007_, v_a_1039_);
return v___x_1040_;
}
case 9:
{
lean_object* v_a_1041_; lean_object* v_a_1042_; lean_object* v___x_1043_; 
lean_dec(v_h__17_1014_);
lean_dec(v_h__16_1013_);
lean_dec(v_h__15_1012_);
lean_dec(v_h__14_1011_);
lean_dec(v_h__13_1010_);
lean_dec(v_h__12_1009_);
lean_dec(v_h__10_1007_);
lean_dec(v_h__9_1006_);
lean_dec(v_h__8_1005_);
v_a_1041_ = lean_ctor_get(v_term_997_, 0);
lean_inc_ref(v_a_1041_);
v_a_1042_ = lean_ctor_get(v_term_997_, 1);
lean_inc_ref(v_a_1042_);
lean_dec_ref_known(v_term_997_, 2);
v___x_1043_ = lean_apply_2(v_h__11_1008_, v_a_1041_, v_a_1042_);
return v___x_1043_;
}
case 10:
{
lean_object* v_a_1044_; lean_object* v_a_1045_; lean_object* v___x_1046_; 
lean_dec(v_h__17_1014_);
lean_dec(v_h__16_1013_);
lean_dec(v_h__15_1012_);
lean_dec(v_h__14_1011_);
lean_dec(v_h__13_1010_);
lean_dec(v_h__11_1008_);
lean_dec(v_h__10_1007_);
lean_dec(v_h__9_1006_);
lean_dec(v_h__8_1005_);
v_a_1044_ = lean_ctor_get(v_term_997_, 0);
lean_inc_ref(v_a_1044_);
v_a_1045_ = lean_ctor_get(v_term_997_, 1);
lean_inc_ref(v_a_1045_);
lean_dec_ref_known(v_term_997_, 2);
v___x_1046_ = lean_apply_2(v_h__12_1009_, v_a_1044_, v_a_1045_);
return v___x_1046_;
}
case 11:
{
lean_object* v_a_1047_; lean_object* v_a_1048_; lean_object* v___x_1049_; 
lean_dec(v_h__17_1014_);
lean_dec(v_h__16_1013_);
lean_dec(v_h__15_1012_);
lean_dec(v_h__14_1011_);
lean_dec(v_h__12_1009_);
lean_dec(v_h__11_1008_);
lean_dec(v_h__10_1007_);
lean_dec(v_h__9_1006_);
lean_dec(v_h__8_1005_);
v_a_1047_ = lean_ctor_get(v_term_997_, 0);
lean_inc_ref(v_a_1047_);
v_a_1048_ = lean_ctor_get(v_term_997_, 1);
lean_inc_ref(v_a_1048_);
lean_dec_ref_known(v_term_997_, 2);
v___x_1049_ = lean_apply_2(v_h__13_1010_, v_a_1047_, v_a_1048_);
return v___x_1049_;
}
case 12:
{
lean_object* v_a_1050_; lean_object* v_a_1051_; lean_object* v___x_1052_; 
lean_dec(v_h__17_1014_);
lean_dec(v_h__16_1013_);
lean_dec(v_h__15_1012_);
lean_dec(v_h__13_1010_);
lean_dec(v_h__12_1009_);
lean_dec(v_h__11_1008_);
lean_dec(v_h__10_1007_);
lean_dec(v_h__9_1006_);
lean_dec(v_h__8_1005_);
v_a_1050_ = lean_ctor_get(v_term_997_, 0);
lean_inc_ref(v_a_1050_);
v_a_1051_ = lean_ctor_get(v_term_997_, 1);
lean_inc_ref(v_a_1051_);
lean_dec_ref_known(v_term_997_, 2);
v___x_1052_ = lean_apply_2(v_h__14_1011_, v_a_1050_, v_a_1051_);
return v___x_1052_;
}
case 13:
{
lean_object* v_a_1053_; lean_object* v___x_1054_; 
lean_dec(v_h__17_1014_);
lean_dec(v_h__16_1013_);
lean_dec(v_h__14_1011_);
lean_dec(v_h__13_1010_);
lean_dec(v_h__12_1009_);
lean_dec(v_h__11_1008_);
lean_dec(v_h__10_1007_);
lean_dec(v_h__9_1006_);
lean_dec(v_h__8_1005_);
v_a_1053_ = lean_ctor_get(v_term_997_, 0);
lean_inc(v_a_1053_);
lean_dec_ref_known(v_term_997_, 1);
v___x_1054_ = lean_apply_1(v_h__15_1012_, v_a_1053_);
return v___x_1054_;
}
case 14:
{
lean_object* v_a_1055_; lean_object* v___x_1056_; 
lean_dec(v_h__17_1014_);
lean_dec(v_h__15_1012_);
lean_dec(v_h__14_1011_);
lean_dec(v_h__13_1010_);
lean_dec(v_h__12_1009_);
lean_dec(v_h__11_1008_);
lean_dec(v_h__10_1007_);
lean_dec(v_h__9_1006_);
lean_dec(v_h__8_1005_);
v_a_1055_ = lean_ctor_get(v_term_997_, 0);
lean_inc(v_a_1055_);
lean_dec_ref_known(v_term_997_, 1);
v___x_1056_ = lean_apply_1(v_h__16_1013_, v_a_1055_);
return v___x_1056_;
}
default: 
{
lean_object* v_a_1057_; lean_object* v_a_1058_; lean_object* v_a_1059_; lean_object* v___x_1060_; 
lean_dec(v_h__16_1013_);
lean_dec(v_h__15_1012_);
lean_dec(v_h__14_1011_);
lean_dec(v_h__13_1010_);
lean_dec(v_h__12_1009_);
lean_dec(v_h__11_1008_);
lean_dec(v_h__10_1007_);
lean_dec(v_h__9_1006_);
lean_dec(v_h__8_1005_);
v_a_1057_ = lean_ctor_get(v_term_997_, 0);
lean_inc_ref(v_a_1057_);
v_a_1058_ = lean_ctor_get(v_term_997_, 1);
lean_inc_ref(v_a_1058_);
v_a_1059_ = lean_ctor_get(v_term_997_, 2);
lean_inc_ref(v_a_1059_);
lean_dec_ref_known(v_term_997_, 3);
v___x_1060_ = lean_apply_3(v_h__17_1014_, v_a_1057_, v_a_1058_, v_a_1059_);
return v___x_1060_;
}
}
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_renderQueryTerm_match__1_splitter___boxed(lean_object** _args){
lean_object* v_motive_1061_ = _args[0];
lean_object* v_sort_1062_ = _args[1];
lean_object* v_term_1063_ = _args[2];
lean_object* v_h__1_1064_ = _args[3];
lean_object* v_h__2_1065_ = _args[4];
lean_object* v_h__3_1066_ = _args[5];
lean_object* v_h__4_1067_ = _args[6];
lean_object* v_h__5_1068_ = _args[7];
lean_object* v_h__6_1069_ = _args[8];
lean_object* v_h__7_1070_ = _args[9];
lean_object* v_h__8_1071_ = _args[10];
lean_object* v_h__9_1072_ = _args[11];
lean_object* v_h__10_1073_ = _args[12];
lean_object* v_h__11_1074_ = _args[13];
lean_object* v_h__12_1075_ = _args[14];
lean_object* v_h__13_1076_ = _args[15];
lean_object* v_h__14_1077_ = _args[16];
lean_object* v_h__15_1078_ = _args[17];
lean_object* v_h__16_1079_ = _args[18];
lean_object* v_h__17_1080_ = _args[19];
_start:
{
uint8_t v_sort_471__boxed_1081_; lean_object* v_res_1082_; 
v_sort_471__boxed_1081_ = lean_unbox(v_sort_1062_);
v_res_1082_ = lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_renderQueryTerm_match__1_splitter(v_motive_1061_, v_sort_471__boxed_1081_, v_term_1063_, v_h__1_1064_, v_h__2_1065_, v_h__3_1066_, v_h__4_1067_, v_h__5_1068_, v_h__6_1069_, v_h__7_1070_, v_h__8_1071_, v_h__9_1072_, v_h__10_1073_, v_h__11_1074_, v_h__12_1075_, v_h__13_1076_, v_h__14_1077_, v_h__15_1078_, v_h__16_1079_, v_h__17_1080_);
return v_res_1082_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__List_foldlM__unattach_match__1_splitter___redArg(lean_object* v_x_1083_, lean_object* v_h__1_1084_){
_start:
{
lean_object* v___x_1085_; 
v___x_1085_ = lean_apply_2(v_h__1_1084_, v_x_1083_, lean_box(0));
return v___x_1085_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__List_foldlM__unattach_match__1_splitter(lean_object* v_00_u03b1_1086_, lean_object* v_P_1087_, lean_object* v_motive_1088_, lean_object* v_x_1089_, lean_object* v_h__1_1090_){
_start:
{
lean_object* v___x_1091_; 
v___x_1091_ = lean_apply_2(v_h__1_1090_, v_x_1089_, lean_box(0));
return v___x_1091_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_renderRelationalAssumptions(lean_object* v_bindings_1095_, uint8_t v_factorSort_1096_, lean_object* v_factorLeft_1097_, lean_object* v_factorRight_1098_, lean_object* v_factorDifference_1099_, lean_object* v_observationsDiffer_1100_){
_start:
{
lean_object* v___x_1101_; 
lean_inc(v_bindings_1095_);
v___x_1101_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_resolveQuerySymbol(v_bindings_1095_, v_factorLeft_1097_, v_factorSort_1096_);
if (lean_obj_tag(v___x_1101_) == 0)
{
lean_object* v_a_1102_; lean_object* v___x_1104_; uint8_t v_isShared_1105_; uint8_t v_isSharedCheck_1109_; 
lean_dec_ref(v_observationsDiffer_1100_);
lean_dec_ref(v_factorDifference_1099_);
lean_dec(v_bindings_1095_);
v_a_1102_ = lean_ctor_get(v___x_1101_, 0);
v_isSharedCheck_1109_ = !lean_is_exclusive(v___x_1101_);
if (v_isSharedCheck_1109_ == 0)
{
v___x_1104_ = v___x_1101_;
v_isShared_1105_ = v_isSharedCheck_1109_;
goto v_resetjp_1103_;
}
else
{
lean_inc(v_a_1102_);
lean_dec(v___x_1101_);
v___x_1104_ = lean_box(0);
v_isShared_1105_ = v_isSharedCheck_1109_;
goto v_resetjp_1103_;
}
v_resetjp_1103_:
{
lean_object* v___x_1107_; 
if (v_isShared_1105_ == 0)
{
v___x_1107_ = v___x_1104_;
goto v_reusejp_1106_;
}
else
{
lean_object* v_reuseFailAlloc_1108_; 
v_reuseFailAlloc_1108_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v_reuseFailAlloc_1108_, 0, v_a_1102_);
v___x_1107_ = v_reuseFailAlloc_1108_;
goto v_reusejp_1106_;
}
v_reusejp_1106_:
{
return v___x_1107_;
}
}
}
else
{
lean_object* v_a_1110_; lean_object* v___x_1111_; 
v_a_1110_ = lean_ctor_get(v___x_1101_, 0);
lean_inc(v_a_1110_);
lean_dec_ref_known(v___x_1101_, 1);
lean_inc(v_bindings_1095_);
v___x_1111_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_resolveQuerySymbol(v_bindings_1095_, v_factorRight_1098_, v_factorSort_1096_);
if (lean_obj_tag(v___x_1111_) == 0)
{
lean_object* v_a_1112_; lean_object* v___x_1114_; uint8_t v_isShared_1115_; uint8_t v_isSharedCheck_1119_; 
lean_dec(v_a_1110_);
lean_dec_ref(v_observationsDiffer_1100_);
lean_dec_ref(v_factorDifference_1099_);
lean_dec(v_bindings_1095_);
v_a_1112_ = lean_ctor_get(v___x_1111_, 0);
v_isSharedCheck_1119_ = !lean_is_exclusive(v___x_1111_);
if (v_isSharedCheck_1119_ == 0)
{
v___x_1114_ = v___x_1111_;
v_isShared_1115_ = v_isSharedCheck_1119_;
goto v_resetjp_1113_;
}
else
{
lean_inc(v_a_1112_);
lean_dec(v___x_1111_);
v___x_1114_ = lean_box(0);
v_isShared_1115_ = v_isSharedCheck_1119_;
goto v_resetjp_1113_;
}
v_resetjp_1113_:
{
lean_object* v___x_1117_; 
if (v_isShared_1115_ == 0)
{
v___x_1117_ = v___x_1114_;
goto v_reusejp_1116_;
}
else
{
lean_object* v_reuseFailAlloc_1118_; 
v_reuseFailAlloc_1118_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v_reuseFailAlloc_1118_, 0, v_a_1112_);
v___x_1117_ = v_reuseFailAlloc_1118_;
goto v_reusejp_1116_;
}
v_reusejp_1116_:
{
return v___x_1117_;
}
}
}
else
{
lean_object* v_a_1120_; uint8_t v___x_1121_; lean_object* v___x_1122_; 
v_a_1120_ = lean_ctor_get(v___x_1111_, 0);
lean_inc(v_a_1120_);
lean_dec_ref_known(v___x_1111_, 1);
v___x_1121_ = 1;
lean_inc(v_bindings_1095_);
v___x_1122_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_renderQueryTerm(v___x_1121_, v_bindings_1095_, v_observationsDiffer_1100_);
if (lean_obj_tag(v___x_1122_) == 0)
{
lean_object* v_a_1123_; lean_object* v___x_1125_; uint8_t v_isShared_1126_; uint8_t v_isSharedCheck_1130_; 
lean_dec(v_a_1120_);
lean_dec(v_a_1110_);
lean_dec_ref(v_factorDifference_1099_);
lean_dec(v_bindings_1095_);
v_a_1123_ = lean_ctor_get(v___x_1122_, 0);
v_isSharedCheck_1130_ = !lean_is_exclusive(v___x_1122_);
if (v_isSharedCheck_1130_ == 0)
{
v___x_1125_ = v___x_1122_;
v_isShared_1126_ = v_isSharedCheck_1130_;
goto v_resetjp_1124_;
}
else
{
lean_inc(v_a_1123_);
lean_dec(v___x_1122_);
v___x_1125_ = lean_box(0);
v_isShared_1126_ = v_isSharedCheck_1130_;
goto v_resetjp_1124_;
}
v_resetjp_1124_:
{
lean_object* v___x_1128_; 
if (v_isShared_1126_ == 0)
{
v___x_1128_ = v___x_1125_;
goto v_reusejp_1127_;
}
else
{
lean_object* v_reuseFailAlloc_1129_; 
v_reuseFailAlloc_1129_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v_reuseFailAlloc_1129_, 0, v_a_1123_);
v___x_1128_ = v_reuseFailAlloc_1129_;
goto v_reusejp_1127_;
}
v_reusejp_1127_:
{
return v___x_1128_;
}
}
}
else
{
lean_object* v_a_1131_; lean_object* v___x_1132_; 
v_a_1131_ = lean_ctor_get(v___x_1122_, 0);
lean_inc(v_a_1131_);
lean_dec_ref_known(v___x_1122_, 1);
v___x_1132_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_renderQueryTerm(v___x_1121_, v_bindings_1095_, v_factorDifference_1099_);
if (lean_obj_tag(v___x_1132_) == 0)
{
lean_object* v_a_1133_; lean_object* v___x_1135_; uint8_t v_isShared_1136_; uint8_t v_isSharedCheck_1140_; 
lean_dec(v_a_1131_);
lean_dec(v_a_1120_);
lean_dec(v_a_1110_);
v_a_1133_ = lean_ctor_get(v___x_1132_, 0);
v_isSharedCheck_1140_ = !lean_is_exclusive(v___x_1132_);
if (v_isSharedCheck_1140_ == 0)
{
v___x_1135_ = v___x_1132_;
v_isShared_1136_ = v_isSharedCheck_1140_;
goto v_resetjp_1134_;
}
else
{
lean_inc(v_a_1133_);
lean_dec(v___x_1132_);
v___x_1135_ = lean_box(0);
v_isShared_1136_ = v_isSharedCheck_1140_;
goto v_resetjp_1134_;
}
v_resetjp_1134_:
{
lean_object* v___x_1138_; 
if (v_isShared_1136_ == 0)
{
v___x_1138_ = v___x_1135_;
goto v_reusejp_1137_;
}
else
{
lean_object* v_reuseFailAlloc_1139_; 
v_reuseFailAlloc_1139_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v_reuseFailAlloc_1139_, 0, v_a_1133_);
v___x_1138_ = v_reuseFailAlloc_1139_;
goto v_reusejp_1137_;
}
v_reusejp_1137_:
{
return v___x_1138_;
}
}
}
else
{
lean_object* v_a_1141_; lean_object* v___x_1143_; uint8_t v_isShared_1144_; uint8_t v_isSharedCheck_1157_; 
v_a_1141_ = lean_ctor_get(v___x_1132_, 0);
v_isSharedCheck_1157_ = !lean_is_exclusive(v___x_1132_);
if (v_isSharedCheck_1157_ == 0)
{
v___x_1143_ = v___x_1132_;
v_isShared_1144_ = v_isSharedCheck_1157_;
goto v_resetjp_1142_;
}
else
{
lean_inc(v_a_1141_);
lean_dec(v___x_1132_);
v___x_1143_ = lean_box(0);
v_isShared_1144_ = v_isSharedCheck_1157_;
goto v_resetjp_1142_;
}
v_resetjp_1142_:
{
uint8_t v___x_1145_; uint8_t v___x_1146_; lean_object* v___x_1147_; lean_object* v___x_1148_; uint8_t v___x_1149_; 
v___x_1145_ = 11;
v___x_1146_ = 16;
v___x_1147_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_apply2(v___x_1146_, v_a_1110_, v_a_1120_);
v___x_1148_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_apply1(v___x_1145_, v___x_1147_);
lean_inc(v___x_1148_);
v___x_1149_ = lp_Cpc_Eo_instDecidableEqTerm_decEq__1(v___x_1148_, v_a_1141_);
if (v___x_1149_ == 0)
{
lean_object* v___x_1150_; 
lean_dec(v___x_1148_);
lean_del_object(v___x_1143_);
lean_dec(v_a_1131_);
v___x_1150_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_LogosBinding_renderRelationalAssumptions___closed__1));
return v___x_1150_;
}
else
{
lean_object* v___x_1151_; lean_object* v___x_1152_; lean_object* v___x_1153_; lean_object* v___x_1155_; 
v___x_1151_ = lean_box(0);
v___x_1152_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v___x_1152_, 0, v_a_1131_);
lean_ctor_set(v___x_1152_, 1, v___x_1151_);
v___x_1153_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v___x_1153_, 0, v___x_1148_);
lean_ctor_set(v___x_1153_, 1, v___x_1152_);
if (v_isShared_1144_ == 0)
{
lean_ctor_set(v___x_1143_, 0, v___x_1153_);
v___x_1155_ = v___x_1143_;
goto v_reusejp_1154_;
}
else
{
lean_object* v_reuseFailAlloc_1156_; 
v_reuseFailAlloc_1156_ = lean_alloc_ctor(1, 1, 0);
lean_ctor_set(v_reuseFailAlloc_1156_, 0, v___x_1153_);
v___x_1155_ = v_reuseFailAlloc_1156_;
goto v_reusejp_1154_;
}
v_reusejp_1154_:
{
return v___x_1155_;
}
}
}
}
}
}
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_renderRelationalAssumptions___boxed(lean_object* v_bindings_1158_, lean_object* v_factorSort_1159_, lean_object* v_factorLeft_1160_, lean_object* v_factorRight_1161_, lean_object* v_factorDifference_1162_, lean_object* v_observationsDiffer_1163_){
_start:
{
uint8_t v_factorSort_boxed_1164_; lean_object* v_res_1165_; 
v_factorSort_boxed_1164_ = lean_unbox(v_factorSort_1159_);
v_res_1165_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_renderRelationalAssumptions(v_bindings_1158_, v_factorSort_boxed_1164_, v_factorLeft_1160_, v_factorRight_1161_, v_factorDifference_1162_, v_observationsDiffer_1163_);
lean_dec_ref(v_factorRight_1161_);
lean_dec_ref(v_factorLeft_1160_);
return v_res_1165_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_jsonField(lean_object* v_value_1166_, lean_object* v_key_1167_){
_start:
{
lean_object* v___x_1168_; 
v___x_1168_ = l_Lean_Json_getObjVal_x3f(v_value_1166_, v_key_1167_);
return v___x_1168_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_jsonField___boxed(lean_object* v_value_1169_, lean_object* v_key_1170_){
_start:
{
lean_object* v_res_1171_; 
v_res_1171_ = lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_jsonField(v_value_1169_, v_key_1170_);
lean_dec_ref(v_key_1170_);
return v_res_1171_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_jsonStringField(lean_object* v_value_1172_, lean_object* v_key_1173_){
_start:
{
lean_object* v___x_1174_; 
v___x_1174_ = l_Lean_Json_getObjVal_x3f(v_value_1172_, v_key_1173_);
if (lean_obj_tag(v___x_1174_) == 0)
{
lean_object* v_a_1175_; lean_object* v___x_1177_; uint8_t v_isShared_1178_; uint8_t v_isSharedCheck_1182_; 
v_a_1175_ = lean_ctor_get(v___x_1174_, 0);
v_isSharedCheck_1182_ = !lean_is_exclusive(v___x_1174_);
if (v_isSharedCheck_1182_ == 0)
{
v___x_1177_ = v___x_1174_;
v_isShared_1178_ = v_isSharedCheck_1182_;
goto v_resetjp_1176_;
}
else
{
lean_inc(v_a_1175_);
lean_dec(v___x_1174_);
v___x_1177_ = lean_box(0);
v_isShared_1178_ = v_isSharedCheck_1182_;
goto v_resetjp_1176_;
}
v_resetjp_1176_:
{
lean_object* v___x_1180_; 
if (v_isShared_1178_ == 0)
{
v___x_1180_ = v___x_1177_;
goto v_reusejp_1179_;
}
else
{
lean_object* v_reuseFailAlloc_1181_; 
v_reuseFailAlloc_1181_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v_reuseFailAlloc_1181_, 0, v_a_1175_);
v___x_1180_ = v_reuseFailAlloc_1181_;
goto v_reusejp_1179_;
}
v_reusejp_1179_:
{
return v___x_1180_;
}
}
}
else
{
lean_object* v_a_1183_; lean_object* v___x_1184_; 
v_a_1183_ = lean_ctor_get(v___x_1174_, 0);
lean_inc(v_a_1183_);
lean_dec_ref_known(v___x_1174_, 1);
v___x_1184_ = l_Lean_Json_getStr_x3f(v_a_1183_);
return v___x_1184_;
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_jsonStringField___boxed(lean_object* v_value_1185_, lean_object* v_key_1186_){
_start:
{
lean_object* v_res_1187_; 
v_res_1187_ = lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_jsonStringField(v_value_1185_, v_key_1186_);
lean_dec_ref(v_key_1186_);
return v_res_1187_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_jsonArrayField(lean_object* v_value_1188_, lean_object* v_key_1189_){
_start:
{
lean_object* v___x_1190_; 
v___x_1190_ = l_Lean_Json_getObjVal_x3f(v_value_1188_, v_key_1189_);
if (lean_obj_tag(v___x_1190_) == 0)
{
lean_object* v_a_1191_; lean_object* v___x_1193_; uint8_t v_isShared_1194_; uint8_t v_isSharedCheck_1198_; 
v_a_1191_ = lean_ctor_get(v___x_1190_, 0);
v_isSharedCheck_1198_ = !lean_is_exclusive(v___x_1190_);
if (v_isSharedCheck_1198_ == 0)
{
v___x_1193_ = v___x_1190_;
v_isShared_1194_ = v_isSharedCheck_1198_;
goto v_resetjp_1192_;
}
else
{
lean_inc(v_a_1191_);
lean_dec(v___x_1190_);
v___x_1193_ = lean_box(0);
v_isShared_1194_ = v_isSharedCheck_1198_;
goto v_resetjp_1192_;
}
v_resetjp_1192_:
{
lean_object* v___x_1196_; 
if (v_isShared_1194_ == 0)
{
v___x_1196_ = v___x_1193_;
goto v_reusejp_1195_;
}
else
{
lean_object* v_reuseFailAlloc_1197_; 
v_reuseFailAlloc_1197_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v_reuseFailAlloc_1197_, 0, v_a_1191_);
v___x_1196_ = v_reuseFailAlloc_1197_;
goto v_reusejp_1195_;
}
v_reusejp_1195_:
{
return v___x_1196_;
}
}
}
else
{
lean_object* v_a_1199_; lean_object* v___x_1200_; 
v_a_1199_ = lean_ctor_get(v___x_1190_, 0);
lean_inc(v_a_1199_);
lean_dec_ref_known(v___x_1190_, 1);
v___x_1200_ = l_Lean_Json_getArr_x3f(v_a_1199_);
return v___x_1200_;
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_jsonArrayField___boxed(lean_object* v_value_1201_, lean_object* v_key_1202_){
_start:
{
lean_object* v_res_1203_; 
v_res_1203_ = lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_jsonArrayField(v_value_1201_, v_key_1202_);
lean_dec_ref(v_key_1202_);
return v_res_1203_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_jsonInt(lean_object* v_value_1204_){
_start:
{
lean_object* v___x_1205_; 
v___x_1205_ = l_Lean_Json_getInt_x3f(v_value_1204_);
return v___x_1205_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_jsonBool(lean_object* v_value_1206_){
_start:
{
lean_object* v___x_1207_; 
v___x_1207_ = l_Lean_Json_getBool_x3f(v_value_1206_);
return v___x_1207_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_jsonBool___boxed(lean_object* v_value_1208_){
_start:
{
lean_object* v_res_1209_; 
v_res_1209_ = lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_jsonBool(v_value_1208_);
lean_dec(v_value_1208_);
return v_res_1209_;
}
}
LEAN_EXPORT uint8_t lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_asciiLetter(uint32_t v_c_1210_){
_start:
{
uint32_t v___x_1216_; uint8_t v___x_1217_; 
v___x_1216_ = 65;
v___x_1217_ = lean_uint32_dec_le(v___x_1216_, v_c_1210_);
if (v___x_1217_ == 0)
{
goto v___jp_1211_;
}
else
{
uint32_t v___x_1218_; uint8_t v___x_1219_; 
v___x_1218_ = 90;
v___x_1219_ = lean_uint32_dec_le(v_c_1210_, v___x_1218_);
if (v___x_1219_ == 0)
{
goto v___jp_1211_;
}
else
{
return v___x_1219_;
}
}
v___jp_1211_:
{
uint32_t v___x_1212_; uint8_t v___x_1213_; 
v___x_1212_ = 97;
v___x_1213_ = lean_uint32_dec_le(v___x_1212_, v_c_1210_);
if (v___x_1213_ == 0)
{
return v___x_1213_;
}
else
{
uint32_t v___x_1214_; uint8_t v___x_1215_; 
v___x_1214_ = 122;
v___x_1215_ = lean_uint32_dec_le(v_c_1210_, v___x_1214_);
return v___x_1215_;
}
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_asciiLetter___boxed(lean_object* v_c_1220_){
_start:
{
uint32_t v_c_boxed_1221_; uint8_t v_res_1222_; lean_object* v_r_1223_; 
v_c_boxed_1221_ = lean_unbox_uint32(v_c_1220_);
lean_dec(v_c_1220_);
v_res_1222_ = lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_asciiLetter(v_c_boxed_1221_);
v_r_1223_ = lean_box(v_res_1222_);
return v_r_1223_;
}
}
LEAN_EXPORT uint8_t lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_asciiDigit(uint32_t v_c_1224_){
_start:
{
uint32_t v___x_1225_; uint8_t v___x_1226_; 
v___x_1225_ = 48;
v___x_1226_ = lean_uint32_dec_le(v___x_1225_, v_c_1224_);
if (v___x_1226_ == 0)
{
return v___x_1226_;
}
else
{
uint32_t v___x_1227_; uint8_t v___x_1228_; 
v___x_1227_ = 57;
v___x_1228_ = lean_uint32_dec_le(v_c_1224_, v___x_1227_);
return v___x_1228_;
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_asciiDigit___boxed(lean_object* v_c_1229_){
_start:
{
uint32_t v_c_boxed_1230_; uint8_t v_res_1231_; lean_object* v_r_1232_; 
v_c_boxed_1230_ = lean_unbox_uint32(v_c_1229_);
lean_dec(v_c_1229_);
v_res_1231_ = lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_asciiDigit(v_c_boxed_1230_);
v_r_1232_ = lean_box(v_res_1231_);
return v_r_1232_;
}
}
LEAN_EXPORT uint8_t lp_llmlangLogosBinding_List_all___at___00__private_LLMLangLogosBinding_0__LLMLang_LogosBinding_validIdentifier_spec__0(lean_object* v_x_1233_){
_start:
{
if (lean_obj_tag(v_x_1233_) == 0)
{
uint8_t v___x_1234_; 
v___x_1234_ = 1;
return v___x_1234_;
}
else
{
lean_object* v_head_1235_; lean_object* v_tail_1236_; uint32_t v___x_1237_; uint8_t v___x_1238_; 
v_head_1235_ = lean_ctor_get(v_x_1233_, 0);
v_tail_1236_ = lean_ctor_get(v_x_1233_, 1);
v___x_1237_ = lean_unbox_uint32(v_head_1235_);
v___x_1238_ = lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_asciiLetter(v___x_1237_);
if (v___x_1238_ == 0)
{
uint32_t v___x_1239_; uint8_t v___x_1240_; 
v___x_1239_ = lean_unbox_uint32(v_head_1235_);
v___x_1240_ = lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_asciiDigit(v___x_1239_);
if (v___x_1240_ == 0)
{
uint32_t v___x_1241_; uint32_t v___x_1242_; uint8_t v___x_1243_; 
v___x_1241_ = 95;
v___x_1242_ = lean_unbox_uint32(v_head_1235_);
v___x_1243_ = lean_uint32_dec_eq(v___x_1242_, v___x_1241_);
if (v___x_1243_ == 0)
{
return v___x_1243_;
}
else
{
v_x_1233_ = v_tail_1236_;
goto _start;
}
}
else
{
v_x_1233_ = v_tail_1236_;
goto _start;
}
}
else
{
v_x_1233_ = v_tail_1236_;
goto _start;
}
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_all___at___00__private_LLMLangLogosBinding_0__LLMLang_LogosBinding_validIdentifier_spec__0___boxed(lean_object* v_x_1247_){
_start:
{
uint8_t v_res_1248_; lean_object* v_r_1249_; 
v_res_1248_ = lp_llmlangLogosBinding_List_all___at___00__private_LLMLangLogosBinding_0__LLMLang_LogosBinding_validIdentifier_spec__0(v_x_1247_);
lean_dec(v_x_1247_);
v_r_1249_ = lean_box(v_res_1248_);
return v_r_1249_;
}
}
LEAN_EXPORT uint8_t lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_validIdentifier(lean_object* v_name_1250_){
_start:
{
lean_object* v___x_1251_; 
v___x_1251_ = l_String_toListImpl(v_name_1250_);
if (lean_obj_tag(v___x_1251_) == 0)
{
uint8_t v___x_1252_; 
v___x_1252_ = 0;
return v___x_1252_;
}
else
{
lean_object* v_head_1253_; lean_object* v_tail_1254_; uint32_t v___x_1255_; uint8_t v___x_1256_; 
v_head_1253_ = lean_ctor_get(v___x_1251_, 0);
lean_inc(v_head_1253_);
v_tail_1254_ = lean_ctor_get(v___x_1251_, 1);
lean_inc(v_tail_1254_);
lean_dec_ref_known(v___x_1251_, 2);
v___x_1255_ = lean_unbox_uint32(v_head_1253_);
v___x_1256_ = lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_asciiLetter(v___x_1255_);
if (v___x_1256_ == 0)
{
uint32_t v___x_1257_; uint32_t v___x_1258_; uint8_t v___x_1259_; 
v___x_1257_ = 95;
v___x_1258_ = lean_unbox_uint32(v_head_1253_);
lean_dec(v_head_1253_);
v___x_1259_ = lean_uint32_dec_eq(v___x_1258_, v___x_1257_);
if (v___x_1259_ == 0)
{
lean_dec(v_tail_1254_);
return v___x_1259_;
}
else
{
uint8_t v___x_1260_; 
v___x_1260_ = lp_llmlangLogosBinding_List_all___at___00__private_LLMLangLogosBinding_0__LLMLang_LogosBinding_validIdentifier_spec__0(v_tail_1254_);
lean_dec(v_tail_1254_);
return v___x_1260_;
}
}
else
{
uint8_t v___x_1261_; 
lean_dec(v_head_1253_);
v___x_1261_ = lp_llmlangLogosBinding_List_all___at___00__private_LLMLangLogosBinding_0__LLMLang_LogosBinding_validIdentifier_spec__0(v_tail_1254_);
lean_dec(v_tail_1254_);
return v___x_1261_;
}
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_validIdentifier___boxed(lean_object* v_name_1262_){
_start:
{
uint8_t v_res_1263_; lean_object* v_r_1264_; 
v_res_1263_ = lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_validIdentifier(v_name_1262_);
v_r_1264_ = lean_box(v_res_1263_);
return v_r_1264_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_mapTR_loop___at___00__private_LLMLangLogosBinding_0__LLMLang_LogosBinding_requireExactFields_spec__1(lean_object* v_a_1265_, lean_object* v_a_1266_){
_start:
{
if (lean_obj_tag(v_a_1265_) == 0)
{
lean_object* v___x_1267_; 
v___x_1267_ = l_List_reverse___redArg(v_a_1266_);
return v___x_1267_;
}
else
{
lean_object* v_head_1268_; lean_object* v_tail_1269_; lean_object* v___x_1271_; uint8_t v_isShared_1272_; uint8_t v_isSharedCheck_1278_; 
v_head_1268_ = lean_ctor_get(v_a_1265_, 0);
v_tail_1269_ = lean_ctor_get(v_a_1265_, 1);
v_isSharedCheck_1278_ = !lean_is_exclusive(v_a_1265_);
if (v_isSharedCheck_1278_ == 0)
{
v___x_1271_ = v_a_1265_;
v_isShared_1272_ = v_isSharedCheck_1278_;
goto v_resetjp_1270_;
}
else
{
lean_inc(v_tail_1269_);
lean_inc(v_head_1268_);
lean_dec(v_a_1265_);
v___x_1271_ = lean_box(0);
v_isShared_1272_ = v_isSharedCheck_1278_;
goto v_resetjp_1270_;
}
v_resetjp_1270_:
{
lean_object* v_fst_1273_; lean_object* v___x_1275_; 
v_fst_1273_ = lean_ctor_get(v_head_1268_, 0);
lean_inc(v_fst_1273_);
lean_dec(v_head_1268_);
if (v_isShared_1272_ == 0)
{
lean_ctor_set(v___x_1271_, 1, v_a_1266_);
lean_ctor_set(v___x_1271_, 0, v_fst_1273_);
v___x_1275_ = v___x_1271_;
goto v_reusejp_1274_;
}
else
{
lean_object* v_reuseFailAlloc_1277_; 
v_reuseFailAlloc_1277_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v_reuseFailAlloc_1277_, 0, v_fst_1273_);
lean_ctor_set(v_reuseFailAlloc_1277_, 1, v_a_1266_);
v___x_1275_ = v_reuseFailAlloc_1277_;
goto v_reusejp_1274_;
}
v_reusejp_1274_:
{
v_a_1265_ = v_tail_1269_;
v_a_1266_ = v___x_1275_;
goto _start;
}
}
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_Std_DTreeMap_Internal_Impl_foldrM___at___00__private_LLMLangLogosBinding_0__LLMLang_LogosBinding_requireExactFields_spec__0(lean_object* v_init_1279_, lean_object* v_x_1280_){
_start:
{
if (lean_obj_tag(v_x_1280_) == 0)
{
lean_object* v_k_1281_; lean_object* v_v_1282_; lean_object* v_l_1283_; lean_object* v_r_1284_; lean_object* v___x_1285_; lean_object* v___x_1286_; lean_object* v___x_1287_; 
v_k_1281_ = lean_ctor_get(v_x_1280_, 1);
v_v_1282_ = lean_ctor_get(v_x_1280_, 2);
v_l_1283_ = lean_ctor_get(v_x_1280_, 3);
v_r_1284_ = lean_ctor_get(v_x_1280_, 4);
v___x_1285_ = lp_llmlangLogosBinding_Std_DTreeMap_Internal_Impl_foldrM___at___00__private_LLMLangLogosBinding_0__LLMLang_LogosBinding_requireExactFields_spec__0(v_init_1279_, v_r_1284_);
lean_inc(v_v_1282_);
lean_inc(v_k_1281_);
v___x_1286_ = lean_alloc_ctor(0, 2, 0);
lean_ctor_set(v___x_1286_, 0, v_k_1281_);
lean_ctor_set(v___x_1286_, 1, v_v_1282_);
v___x_1287_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v___x_1287_, 0, v___x_1286_);
lean_ctor_set(v___x_1287_, 1, v___x_1285_);
v_init_1279_ = v___x_1287_;
v_x_1280_ = v_l_1283_;
goto _start;
}
else
{
return v_init_1279_;
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_Std_DTreeMap_Internal_Impl_foldrM___at___00__private_LLMLangLogosBinding_0__LLMLang_LogosBinding_requireExactFields_spec__0___boxed(lean_object* v_init_1289_, lean_object* v_x_1290_){
_start:
{
lean_object* v_res_1291_; 
v_res_1291_ = lp_llmlangLogosBinding_Std_DTreeMap_Internal_Impl_foldrM___at___00__private_LLMLangLogosBinding_0__LLMLang_LogosBinding_requireExactFields_spec__0(v_init_1289_, v_x_1290_);
lean_dec(v_x_1290_);
return v_res_1291_;
}
}
LEAN_EXPORT uint8_t lp_llmlangLogosBinding_List_any___at___00__private_LLMLangLogosBinding_0__LLMLang_LogosBinding_requireExactFields_spec__2(lean_object* v___x_1292_, uint8_t v___y_1293_, lean_object* v_x_1294_){
_start:
{
if (lean_obj_tag(v_x_1294_) == 0)
{
uint8_t v___x_1295_; 
v___x_1295_ = 0;
return v___x_1295_;
}
else
{
lean_object* v_head_1296_; lean_object* v_tail_1297_; uint8_t v___x_1298_; 
v_head_1296_ = lean_ctor_get(v_x_1294_, 0);
v_tail_1297_ = lean_ctor_get(v_x_1294_, 1);
v___x_1298_ = lp_Cpc_List_elem___at___00Logos_Parser_expandMacro_spec__10(v_head_1296_, v___x_1292_);
if (v___x_1298_ == 0)
{
uint8_t v___x_1299_; 
v___x_1299_ = 1;
return v___x_1299_;
}
else
{
if (v___y_1293_ == 0)
{
v_x_1294_ = v_tail_1297_;
goto _start;
}
else
{
return v___y_1293_;
}
}
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_any___at___00__private_LLMLangLogosBinding_0__LLMLang_LogosBinding_requireExactFields_spec__2___boxed(lean_object* v___x_1301_, lean_object* v___y_1302_, lean_object* v_x_1303_){
_start:
{
uint8_t v___y_528__boxed_1304_; uint8_t v_res_1305_; lean_object* v_r_1306_; 
v___y_528__boxed_1304_ = lean_unbox(v___y_1302_);
v_res_1305_ = lp_llmlangLogosBinding_List_any___at___00__private_LLMLangLogosBinding_0__LLMLang_LogosBinding_requireExactFields_spec__2(v___x_1301_, v___y_528__boxed_1304_, v_x_1303_);
lean_dec(v_x_1303_);
lean_dec(v___x_1301_);
v_r_1306_ = lean_box(v_res_1305_);
return v_r_1306_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_requireExactFields(lean_object* v_value_1312_, lean_object* v_expected_1313_){
_start:
{
lean_object* v___x_1316_; 
v___x_1316_ = l_Lean_Json_getObj_x3f(v_value_1312_);
if (lean_obj_tag(v___x_1316_) == 0)
{
lean_object* v_a_1317_; lean_object* v___x_1319_; uint8_t v_isShared_1320_; uint8_t v_isSharedCheck_1324_; 
v_a_1317_ = lean_ctor_get(v___x_1316_, 0);
v_isSharedCheck_1324_ = !lean_is_exclusive(v___x_1316_);
if (v_isSharedCheck_1324_ == 0)
{
v___x_1319_ = v___x_1316_;
v_isShared_1320_ = v_isSharedCheck_1324_;
goto v_resetjp_1318_;
}
else
{
lean_inc(v_a_1317_);
lean_dec(v___x_1316_);
v___x_1319_ = lean_box(0);
v_isShared_1320_ = v_isSharedCheck_1324_;
goto v_resetjp_1318_;
}
v_resetjp_1318_:
{
lean_object* v___x_1322_; 
if (v_isShared_1320_ == 0)
{
v___x_1322_ = v___x_1319_;
goto v_reusejp_1321_;
}
else
{
lean_object* v_reuseFailAlloc_1323_; 
v_reuseFailAlloc_1323_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v_reuseFailAlloc_1323_, 0, v_a_1317_);
v___x_1322_ = v_reuseFailAlloc_1323_;
goto v_reusejp_1321_;
}
v_reusejp_1321_:
{
return v___x_1322_;
}
}
}
else
{
lean_object* v_a_1325_; lean_object* v___x_1326_; lean_object* v___x_1327_; lean_object* v___x_1328_; lean_object* v___x_1329_; lean_object* v___x_1330_; uint8_t v___x_1331_; 
v_a_1325_ = lean_ctor_get(v___x_1316_, 0);
lean_inc(v_a_1325_);
lean_dec_ref_known(v___x_1316_, 1);
v___x_1326_ = lean_box(0);
v___x_1327_ = lp_llmlangLogosBinding_Std_DTreeMap_Internal_Impl_foldrM___at___00__private_LLMLangLogosBinding_0__LLMLang_LogosBinding_requireExactFields_spec__0(v___x_1326_, v_a_1325_);
lean_dec(v_a_1325_);
v___x_1328_ = lp_llmlangLogosBinding_List_mapTR_loop___at___00__private_LLMLangLogosBinding_0__LLMLang_LogosBinding_requireExactFields_spec__1(v___x_1327_, v___x_1326_);
v___x_1329_ = l_List_lengthTR___redArg(v___x_1328_);
v___x_1330_ = l_List_lengthTR___redArg(v_expected_1313_);
v___x_1331_ = lean_nat_dec_eq(v___x_1329_, v___x_1330_);
lean_dec(v___x_1330_);
lean_dec(v___x_1329_);
if (v___x_1331_ == 0)
{
lean_dec(v___x_1328_);
goto v___jp_1314_;
}
else
{
uint8_t v___x_1332_; uint8_t v___x_1333_; 
v___x_1332_ = 0;
v___x_1333_ = lp_llmlangLogosBinding_List_any___at___00__private_LLMLangLogosBinding_0__LLMLang_LogosBinding_requireExactFields_spec__2(v___x_1328_, v___x_1332_, v_expected_1313_);
lean_dec(v___x_1328_);
if (v___x_1333_ == 0)
{
lean_object* v___x_1334_; 
v___x_1334_ = ((lean_object*)(lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_requireExactFields___closed__2));
return v___x_1334_;
}
else
{
goto v___jp_1314_;
}
}
}
v___jp_1314_:
{
lean_object* v___x_1315_; 
v___x_1315_ = ((lean_object*)(lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_requireExactFields___closed__1));
return v___x_1315_;
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_requireExactFields___boxed(lean_object* v_value_1335_, lean_object* v_expected_1336_){
_start:
{
lean_object* v_res_1337_; 
v_res_1337_ = lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_requireExactFields(v_value_1335_, v_expected_1336_);
lean_dec(v_expected_1336_);
return v_res_1337_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_requireNullField(lean_object* v_value_1339_, lean_object* v_key_1340_){
_start:
{
lean_object* v___x_1341_; 
v___x_1341_ = l_Lean_Json_getObjVal_x3f(v_value_1339_, v_key_1340_);
if (lean_obj_tag(v___x_1341_) == 0)
{
lean_object* v_a_1342_; lean_object* v___x_1344_; uint8_t v_isShared_1345_; uint8_t v_isSharedCheck_1349_; 
v_a_1342_ = lean_ctor_get(v___x_1341_, 0);
v_isSharedCheck_1349_ = !lean_is_exclusive(v___x_1341_);
if (v_isSharedCheck_1349_ == 0)
{
v___x_1344_ = v___x_1341_;
v_isShared_1345_ = v_isSharedCheck_1349_;
goto v_resetjp_1343_;
}
else
{
lean_inc(v_a_1342_);
lean_dec(v___x_1341_);
v___x_1344_ = lean_box(0);
v_isShared_1345_ = v_isSharedCheck_1349_;
goto v_resetjp_1343_;
}
v_resetjp_1343_:
{
lean_object* v___x_1347_; 
if (v_isShared_1345_ == 0)
{
v___x_1347_ = v___x_1344_;
goto v_reusejp_1346_;
}
else
{
lean_object* v_reuseFailAlloc_1348_; 
v_reuseFailAlloc_1348_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v_reuseFailAlloc_1348_, 0, v_a_1342_);
v___x_1347_ = v_reuseFailAlloc_1348_;
goto v_reusejp_1346_;
}
v_reusejp_1346_:
{
return v___x_1347_;
}
}
}
else
{
lean_object* v_a_1350_; lean_object* v___x_1352_; uint8_t v_isShared_1353_; uint8_t v_isSharedCheck_1362_; 
v_a_1350_ = lean_ctor_get(v___x_1341_, 0);
v_isSharedCheck_1362_ = !lean_is_exclusive(v___x_1341_);
if (v_isSharedCheck_1362_ == 0)
{
v___x_1352_ = v___x_1341_;
v_isShared_1353_ = v_isSharedCheck_1362_;
goto v_resetjp_1351_;
}
else
{
lean_inc(v_a_1350_);
lean_dec(v___x_1341_);
v___x_1352_ = lean_box(0);
v_isShared_1353_ = v_isSharedCheck_1362_;
goto v_resetjp_1351_;
}
v_resetjp_1351_:
{
lean_object* v___x_1354_; uint8_t v___x_1355_; 
v___x_1354_ = lean_box(0);
v___x_1355_ = l___private_Lean_Data_Json_Basic_0__Lean_Json_beq_x27(v_a_1350_, v___x_1354_);
lean_dec(v_a_1350_);
if (v___x_1355_ == 0)
{
lean_object* v___x_1356_; lean_object* v___x_1357_; lean_object* v___x_1359_; 
v___x_1356_ = ((lean_object*)(lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_requireNullField___closed__0));
v___x_1357_ = lean_string_append(v___x_1356_, v_key_1340_);
if (v_isShared_1353_ == 0)
{
lean_ctor_set_tag(v___x_1352_, 0);
lean_ctor_set(v___x_1352_, 0, v___x_1357_);
v___x_1359_ = v___x_1352_;
goto v_reusejp_1358_;
}
else
{
lean_object* v_reuseFailAlloc_1360_; 
v_reuseFailAlloc_1360_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v_reuseFailAlloc_1360_, 0, v___x_1357_);
v___x_1359_ = v_reuseFailAlloc_1360_;
goto v_reusejp_1358_;
}
v_reusejp_1358_:
{
return v___x_1359_;
}
}
else
{
lean_object* v___x_1361_; 
lean_del_object(v___x_1352_);
v___x_1361_ = ((lean_object*)(lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_requireExactFields___closed__2));
return v___x_1361_;
}
}
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_requireNullField___boxed(lean_object* v_value_1363_, lean_object* v_key_1364_){
_start:
{
lean_object* v_res_1365_; 
v_res_1365_ = lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_requireNullField(v_value_1363_, v_key_1364_);
lean_dec_ref(v_key_1364_);
return v_res_1365_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm(uint8_t v_x_1462_, lean_object* v_x_1463_){
_start:
{
lean_object* v___x_1464_; 
v___x_1464_ = lean_box(0);
if (v_x_1462_ == 0)
{
lean_object* v___x_1465_; lean_object* v___x_1466_; lean_object* v___x_1467_; lean_object* v___x_1468_; lean_object* v___x_1469_; lean_object* v___x_1470_; 
v___x_1465_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__0));
v___x_1466_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedDeclaration_repr___redArg___closed__10));
v___x_1467_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__1));
v___x_1468_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__2));
v___x_1469_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__6));
lean_inc(v_x_1463_);
v___x_1470_ = lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_requireExactFields(v_x_1463_, v___x_1469_);
if (lean_obj_tag(v___x_1470_) == 0)
{
lean_object* v_a_1471_; lean_object* v___x_1473_; uint8_t v_isShared_1474_; uint8_t v_isSharedCheck_1478_; 
lean_dec(v_x_1463_);
v_a_1471_ = lean_ctor_get(v___x_1470_, 0);
v_isSharedCheck_1478_ = !lean_is_exclusive(v___x_1470_);
if (v_isSharedCheck_1478_ == 0)
{
v___x_1473_ = v___x_1470_;
v_isShared_1474_ = v_isSharedCheck_1478_;
goto v_resetjp_1472_;
}
else
{
lean_inc(v_a_1471_);
lean_dec(v___x_1470_);
v___x_1473_ = lean_box(0);
v_isShared_1474_ = v_isSharedCheck_1478_;
goto v_resetjp_1472_;
}
v_resetjp_1472_:
{
lean_object* v___x_1476_; 
if (v_isShared_1474_ == 0)
{
v___x_1476_ = v___x_1473_;
goto v_reusejp_1475_;
}
else
{
lean_object* v_reuseFailAlloc_1477_; 
v_reuseFailAlloc_1477_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v_reuseFailAlloc_1477_, 0, v_a_1471_);
v___x_1476_ = v_reuseFailAlloc_1477_;
goto v_reusejp_1475_;
}
v_reusejp_1475_:
{
return v___x_1476_;
}
}
}
else
{
lean_object* v___x_1479_; 
lean_dec_ref_known(v___x_1470_, 1);
lean_inc(v_x_1463_);
v___x_1479_ = lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_jsonStringField(v_x_1463_, v___x_1465_);
if (lean_obj_tag(v___x_1479_) == 0)
{
lean_object* v_a_1480_; lean_object* v___x_1482_; uint8_t v_isShared_1483_; uint8_t v_isSharedCheck_1487_; 
lean_dec(v_x_1463_);
v_a_1480_ = lean_ctor_get(v___x_1479_, 0);
v_isSharedCheck_1487_ = !lean_is_exclusive(v___x_1479_);
if (v_isSharedCheck_1487_ == 0)
{
v___x_1482_ = v___x_1479_;
v_isShared_1483_ = v_isSharedCheck_1487_;
goto v_resetjp_1481_;
}
else
{
lean_inc(v_a_1480_);
lean_dec(v___x_1479_);
v___x_1482_ = lean_box(0);
v_isShared_1483_ = v_isSharedCheck_1487_;
goto v_resetjp_1481_;
}
v_resetjp_1481_:
{
lean_object* v___x_1485_; 
if (v_isShared_1483_ == 0)
{
v___x_1485_ = v___x_1482_;
goto v_reusejp_1484_;
}
else
{
lean_object* v_reuseFailAlloc_1486_; 
v_reuseFailAlloc_1486_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v_reuseFailAlloc_1486_, 0, v_a_1480_);
v___x_1485_ = v_reuseFailAlloc_1486_;
goto v_reusejp_1484_;
}
v_reusejp_1484_:
{
return v___x_1485_;
}
}
}
else
{
lean_object* v_a_1488_; lean_object* v___x_1489_; 
v_a_1488_ = lean_ctor_get(v___x_1479_, 0);
lean_inc(v_a_1488_);
lean_dec_ref_known(v___x_1479_, 1);
lean_inc(v_x_1463_);
v___x_1489_ = lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_jsonStringField(v_x_1463_, v___x_1466_);
if (lean_obj_tag(v___x_1489_) == 0)
{
lean_object* v_a_1490_; lean_object* v___x_1492_; uint8_t v_isShared_1493_; uint8_t v_isSharedCheck_1497_; 
lean_dec(v_a_1488_);
lean_dec(v_x_1463_);
v_a_1490_ = lean_ctor_get(v___x_1489_, 0);
v_isSharedCheck_1497_ = !lean_is_exclusive(v___x_1489_);
if (v_isSharedCheck_1497_ == 0)
{
v___x_1492_ = v___x_1489_;
v_isShared_1493_ = v_isSharedCheck_1497_;
goto v_resetjp_1491_;
}
else
{
lean_inc(v_a_1490_);
lean_dec(v___x_1489_);
v___x_1492_ = lean_box(0);
v_isShared_1493_ = v_isSharedCheck_1497_;
goto v_resetjp_1491_;
}
v_resetjp_1491_:
{
lean_object* v___x_1495_; 
if (v_isShared_1493_ == 0)
{
v___x_1495_ = v___x_1492_;
goto v_reusejp_1494_;
}
else
{
lean_object* v_reuseFailAlloc_1496_; 
v_reuseFailAlloc_1496_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v_reuseFailAlloc_1496_, 0, v_a_1490_);
v___x_1495_ = v_reuseFailAlloc_1496_;
goto v_reusejp_1494_;
}
v_reusejp_1494_:
{
return v___x_1495_;
}
}
}
else
{
lean_object* v_a_1498_; lean_object* v___x_1499_; 
v_a_1498_ = lean_ctor_get(v___x_1489_, 0);
lean_inc(v_a_1498_);
lean_dec_ref_known(v___x_1489_, 1);
lean_inc(v_x_1463_);
v___x_1499_ = lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_jsonArrayField(v_x_1463_, v___x_1467_);
if (lean_obj_tag(v___x_1499_) == 0)
{
lean_object* v_a_1500_; lean_object* v___x_1502_; uint8_t v_isShared_1503_; uint8_t v_isSharedCheck_1507_; 
lean_dec(v_a_1498_);
lean_dec(v_a_1488_);
lean_dec(v_x_1463_);
v_a_1500_ = lean_ctor_get(v___x_1499_, 0);
v_isSharedCheck_1507_ = !lean_is_exclusive(v___x_1499_);
if (v_isSharedCheck_1507_ == 0)
{
v___x_1502_ = v___x_1499_;
v_isShared_1503_ = v_isSharedCheck_1507_;
goto v_resetjp_1501_;
}
else
{
lean_inc(v_a_1500_);
lean_dec(v___x_1499_);
v___x_1502_ = lean_box(0);
v_isShared_1503_ = v_isSharedCheck_1507_;
goto v_resetjp_1501_;
}
v_resetjp_1501_:
{
lean_object* v___x_1505_; 
if (v_isShared_1503_ == 0)
{
v___x_1505_ = v___x_1502_;
goto v_reusejp_1504_;
}
else
{
lean_object* v_reuseFailAlloc_1506_; 
v_reuseFailAlloc_1506_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v_reuseFailAlloc_1506_, 0, v_a_1500_);
v___x_1505_ = v_reuseFailAlloc_1506_;
goto v_reusejp_1504_;
}
v_reusejp_1504_:
{
return v___x_1505_;
}
}
}
else
{
lean_object* v_a_1508_; lean_object* v___x_1509_; 
v_a_1508_ = lean_ctor_get(v___x_1499_, 0);
lean_inc(v_a_1508_);
lean_dec_ref_known(v___x_1499_, 1);
lean_inc(v_x_1463_);
v___x_1509_ = l_Lean_Json_getObjVal_x3f(v_x_1463_, v___x_1468_);
if (lean_obj_tag(v___x_1509_) == 0)
{
lean_object* v_a_1510_; lean_object* v___x_1512_; uint8_t v_isShared_1513_; uint8_t v_isSharedCheck_1517_; 
lean_dec(v_a_1508_);
lean_dec(v_a_1498_);
lean_dec(v_a_1488_);
lean_dec(v_x_1463_);
v_a_1510_ = lean_ctor_get(v___x_1509_, 0);
v_isSharedCheck_1517_ = !lean_is_exclusive(v___x_1509_);
if (v_isSharedCheck_1517_ == 0)
{
v___x_1512_ = v___x_1509_;
v_isShared_1513_ = v_isSharedCheck_1517_;
goto v_resetjp_1511_;
}
else
{
lean_inc(v_a_1510_);
lean_dec(v___x_1509_);
v___x_1512_ = lean_box(0);
v_isShared_1513_ = v_isSharedCheck_1517_;
goto v_resetjp_1511_;
}
v_resetjp_1511_:
{
lean_object* v___x_1515_; 
if (v_isShared_1513_ == 0)
{
v___x_1515_ = v___x_1512_;
goto v_reusejp_1514_;
}
else
{
lean_object* v_reuseFailAlloc_1516_; 
v_reuseFailAlloc_1516_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v_reuseFailAlloc_1516_, 0, v_a_1510_);
v___x_1515_ = v_reuseFailAlloc_1516_;
goto v_reusejp_1514_;
}
v_reusejp_1514_:
{
return v___x_1515_;
}
}
}
else
{
lean_object* v_a_1518_; lean_object* v___x_1520_; uint8_t v_isShared_1521_; uint8_t v_isSharedCheck_1740_; 
v_a_1518_ = lean_ctor_get(v___x_1509_, 0);
v_isSharedCheck_1740_ = !lean_is_exclusive(v___x_1509_);
if (v_isSharedCheck_1740_ == 0)
{
v___x_1520_ = v___x_1509_;
v_isShared_1521_ = v_isSharedCheck_1740_;
goto v_resetjp_1519_;
}
else
{
lean_inc(v_a_1518_);
lean_dec(v___x_1509_);
v___x_1520_ = lean_box(0);
v_isShared_1521_ = v_isSharedCheck_1740_;
goto v_resetjp_1519_;
}
v_resetjp_1519_:
{
lean_object* v___x_1522_; uint8_t v___x_1523_; 
v___x_1522_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__7));
v___x_1523_ = lean_string_dec_eq(v_a_1498_, v___x_1522_);
lean_dec(v_a_1498_);
if (v___x_1523_ == 0)
{
lean_object* v___x_1524_; 
lean_del_object(v___x_1520_);
lean_dec(v_a_1518_);
lean_dec(v_a_1508_);
lean_dec(v_a_1488_);
lean_dec(v_x_1463_);
v___x_1524_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__9));
return v___x_1524_;
}
else
{
lean_object* v___x_1525_; uint8_t v___x_1526_; 
v___x_1525_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__10));
v___x_1526_ = lean_string_dec_eq(v_a_1488_, v___x_1525_);
if (v___x_1526_ == 0)
{
lean_object* v___x_1527_; uint8_t v___x_1528_; 
v___x_1527_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__11));
v___x_1528_ = lean_string_dec_eq(v_a_1488_, v___x_1527_);
if (v___x_1528_ == 0)
{
lean_object* v___x_1529_; uint8_t v___x_1530_; 
lean_dec(v_a_1518_);
v___x_1529_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__12));
v___x_1530_ = lean_string_dec_eq(v_a_1488_, v___x_1529_);
if (v___x_1530_ == 0)
{
lean_object* v___x_1531_; uint8_t v___x_1532_; 
v___x_1531_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__13));
v___x_1532_ = lean_string_dec_eq(v_a_1488_, v___x_1531_);
if (v___x_1532_ == 0)
{
lean_object* v___x_1533_; uint8_t v___x_1534_; 
v___x_1533_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__14));
v___x_1534_ = lean_string_dec_eq(v_a_1488_, v___x_1533_);
if (v___x_1534_ == 0)
{
lean_object* v___x_1535_; uint8_t v___x_1536_; 
v___x_1535_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__15));
v___x_1536_ = lean_string_dec_eq(v_a_1488_, v___x_1535_);
if (v___x_1536_ == 0)
{
lean_object* v___x_1537_; uint8_t v___x_1538_; 
v___x_1537_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__16));
v___x_1538_ = lean_string_dec_eq(v_a_1488_, v___x_1537_);
if (v___x_1538_ == 0)
{
lean_object* v___x_1539_; lean_object* v___x_1540_; lean_object* v___x_1542_; 
lean_dec(v_a_1508_);
lean_dec(v_x_1463_);
v___x_1539_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__17));
v___x_1540_ = lean_string_append(v___x_1539_, v_a_1488_);
lean_dec(v_a_1488_);
if (v_isShared_1521_ == 0)
{
lean_ctor_set_tag(v___x_1520_, 0);
lean_ctor_set(v___x_1520_, 0, v___x_1540_);
v___x_1542_ = v___x_1520_;
goto v_reusejp_1541_;
}
else
{
lean_object* v_reuseFailAlloc_1543_; 
v_reuseFailAlloc_1543_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v_reuseFailAlloc_1543_, 0, v___x_1540_);
v___x_1542_ = v_reuseFailAlloc_1543_;
goto v_reusejp_1541_;
}
v_reusejp_1541_:
{
return v___x_1542_;
}
}
else
{
lean_object* v___x_1544_; 
lean_del_object(v___x_1520_);
lean_dec(v_a_1488_);
v___x_1544_ = lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_requireNullField(v_x_1463_, v___x_1468_);
if (lean_obj_tag(v___x_1544_) == 0)
{
lean_object* v_a_1545_; lean_object* v___x_1547_; uint8_t v_isShared_1548_; uint8_t v_isSharedCheck_1552_; 
lean_dec(v_a_1508_);
v_a_1545_ = lean_ctor_get(v___x_1544_, 0);
v_isSharedCheck_1552_ = !lean_is_exclusive(v___x_1544_);
if (v_isSharedCheck_1552_ == 0)
{
v___x_1547_ = v___x_1544_;
v_isShared_1548_ = v_isSharedCheck_1552_;
goto v_resetjp_1546_;
}
else
{
lean_inc(v_a_1545_);
lean_dec(v___x_1544_);
v___x_1547_ = lean_box(0);
v_isShared_1548_ = v_isSharedCheck_1552_;
goto v_resetjp_1546_;
}
v_resetjp_1546_:
{
lean_object* v___x_1550_; 
if (v_isShared_1548_ == 0)
{
v___x_1550_ = v___x_1547_;
goto v_reusejp_1549_;
}
else
{
lean_object* v_reuseFailAlloc_1551_; 
v_reuseFailAlloc_1551_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v_reuseFailAlloc_1551_, 0, v_a_1545_);
v___x_1550_ = v_reuseFailAlloc_1551_;
goto v_reusejp_1549_;
}
v_reusejp_1549_:
{
return v___x_1550_;
}
}
}
else
{
lean_object* v___x_1553_; lean_object* v___x_1554_; uint8_t v___x_1555_; 
lean_dec_ref_known(v___x_1544_, 1);
v___x_1553_ = lean_array_get_size(v_a_1508_);
v___x_1554_ = lean_unsigned_to_nat(3u);
v___x_1555_ = lean_nat_dec_eq(v___x_1553_, v___x_1554_);
if (v___x_1555_ == 0)
{
lean_object* v___x_1556_; 
lean_dec(v_a_1508_);
v___x_1556_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__19));
return v___x_1556_;
}
else
{
uint8_t v___x_1557_; lean_object* v___x_1558_; lean_object* v___x_1559_; lean_object* v___x_1560_; 
v___x_1557_ = 1;
v___x_1558_ = lean_unsigned_to_nat(0u);
v___x_1559_ = lean_array_get_borrowed(v___x_1464_, v_a_1508_, v___x_1558_);
lean_inc(v___x_1559_);
v___x_1560_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm(v___x_1557_, v___x_1559_);
if (lean_obj_tag(v___x_1560_) == 0)
{
lean_dec(v_a_1508_);
return v___x_1560_;
}
else
{
lean_object* v_a_1561_; lean_object* v___x_1562_; lean_object* v___x_1563_; lean_object* v___x_1564_; 
v_a_1561_ = lean_ctor_get(v___x_1560_, 0);
lean_inc(v_a_1561_);
lean_dec_ref_known(v___x_1560_, 1);
v___x_1562_ = lean_unsigned_to_nat(1u);
v___x_1563_ = lean_array_get_borrowed(v___x_1464_, v_a_1508_, v___x_1562_);
lean_inc(v___x_1563_);
v___x_1564_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm(v_x_1462_, v___x_1563_);
if (lean_obj_tag(v___x_1564_) == 0)
{
lean_dec(v_a_1561_);
lean_dec(v_a_1508_);
return v___x_1564_;
}
else
{
lean_object* v_a_1565_; lean_object* v___x_1566_; lean_object* v___x_1567_; lean_object* v___x_1568_; 
v_a_1565_ = lean_ctor_get(v___x_1564_, 0);
lean_inc(v_a_1565_);
lean_dec_ref_known(v___x_1564_, 1);
v___x_1566_ = lean_unsigned_to_nat(2u);
v___x_1567_ = lean_array_get(v___x_1464_, v_a_1508_, v___x_1566_);
lean_dec(v_a_1508_);
v___x_1568_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm(v_x_1462_, v___x_1567_);
if (lean_obj_tag(v___x_1568_) == 0)
{
lean_dec(v_a_1565_);
lean_dec(v_a_1561_);
return v___x_1568_;
}
else
{
lean_object* v_a_1569_; lean_object* v___x_1571_; uint8_t v_isShared_1572_; uint8_t v_isSharedCheck_1577_; 
v_a_1569_ = lean_ctor_get(v___x_1568_, 0);
v_isSharedCheck_1577_ = !lean_is_exclusive(v___x_1568_);
if (v_isSharedCheck_1577_ == 0)
{
v___x_1571_ = v___x_1568_;
v_isShared_1572_ = v_isSharedCheck_1577_;
goto v_resetjp_1570_;
}
else
{
lean_inc(v_a_1569_);
lean_dec(v___x_1568_);
v___x_1571_ = lean_box(0);
v_isShared_1572_ = v_isSharedCheck_1577_;
goto v_resetjp_1570_;
}
v_resetjp_1570_:
{
lean_object* v___x_1573_; lean_object* v___x_1575_; 
v___x_1573_ = lean_alloc_ctor(15, 3, 0);
lean_ctor_set(v___x_1573_, 0, v_a_1561_);
lean_ctor_set(v___x_1573_, 1, v_a_1565_);
lean_ctor_set(v___x_1573_, 2, v_a_1569_);
if (v_isShared_1572_ == 0)
{
lean_ctor_set(v___x_1571_, 0, v___x_1573_);
v___x_1575_ = v___x_1571_;
goto v_reusejp_1574_;
}
else
{
lean_object* v_reuseFailAlloc_1576_; 
v_reuseFailAlloc_1576_ = lean_alloc_ctor(1, 1, 0);
lean_ctor_set(v_reuseFailAlloc_1576_, 0, v___x_1573_);
v___x_1575_ = v_reuseFailAlloc_1576_;
goto v_reusejp_1574_;
}
v_reusejp_1574_:
{
return v___x_1575_;
}
}
}
}
}
}
}
}
}
else
{
lean_object* v___x_1578_; 
lean_del_object(v___x_1520_);
lean_dec(v_a_1488_);
v___x_1578_ = lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_requireNullField(v_x_1463_, v___x_1468_);
if (lean_obj_tag(v___x_1578_) == 0)
{
lean_object* v_a_1579_; lean_object* v___x_1581_; uint8_t v_isShared_1582_; uint8_t v_isSharedCheck_1586_; 
lean_dec(v_a_1508_);
v_a_1579_ = lean_ctor_get(v___x_1578_, 0);
v_isSharedCheck_1586_ = !lean_is_exclusive(v___x_1578_);
if (v_isSharedCheck_1586_ == 0)
{
v___x_1581_ = v___x_1578_;
v_isShared_1582_ = v_isSharedCheck_1586_;
goto v_resetjp_1580_;
}
else
{
lean_inc(v_a_1579_);
lean_dec(v___x_1578_);
v___x_1581_ = lean_box(0);
v_isShared_1582_ = v_isSharedCheck_1586_;
goto v_resetjp_1580_;
}
v_resetjp_1580_:
{
lean_object* v___x_1584_; 
if (v_isShared_1582_ == 0)
{
v___x_1584_ = v___x_1581_;
goto v_reusejp_1583_;
}
else
{
lean_object* v_reuseFailAlloc_1585_; 
v_reuseFailAlloc_1585_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v_reuseFailAlloc_1585_, 0, v_a_1579_);
v___x_1584_ = v_reuseFailAlloc_1585_;
goto v_reusejp_1583_;
}
v_reusejp_1583_:
{
return v___x_1584_;
}
}
}
else
{
lean_object* v___x_1587_; lean_object* v___x_1588_; uint8_t v___x_1589_; 
lean_dec_ref_known(v___x_1578_, 1);
v___x_1587_ = lean_array_get_size(v_a_1508_);
v___x_1588_ = lean_unsigned_to_nat(2u);
v___x_1589_ = lean_nat_dec_eq(v___x_1587_, v___x_1588_);
if (v___x_1589_ == 0)
{
lean_object* v___x_1590_; 
lean_dec(v_a_1508_);
v___x_1590_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__21));
return v___x_1590_;
}
else
{
lean_object* v___x_1591_; lean_object* v___x_1592_; lean_object* v___x_1593_; 
v___x_1591_ = lean_unsigned_to_nat(0u);
v___x_1592_ = lean_array_get_borrowed(v___x_1464_, v_a_1508_, v___x_1591_);
lean_inc(v___x_1592_);
v___x_1593_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm(v_x_1462_, v___x_1592_);
if (lean_obj_tag(v___x_1593_) == 0)
{
lean_dec(v_a_1508_);
return v___x_1593_;
}
else
{
lean_object* v_a_1594_; lean_object* v___x_1595_; lean_object* v___x_1596_; lean_object* v___x_1597_; 
v_a_1594_ = lean_ctor_get(v___x_1593_, 0);
lean_inc(v_a_1594_);
lean_dec_ref_known(v___x_1593_, 1);
v___x_1595_ = lean_unsigned_to_nat(1u);
v___x_1596_ = lean_array_get(v___x_1464_, v_a_1508_, v___x_1595_);
lean_dec(v_a_1508_);
v___x_1597_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm(v_x_1462_, v___x_1596_);
if (lean_obj_tag(v___x_1597_) == 0)
{
lean_dec(v_a_1594_);
return v___x_1597_;
}
else
{
lean_object* v_a_1598_; lean_object* v___x_1600_; uint8_t v_isShared_1601_; uint8_t v_isSharedCheck_1610_; 
v_a_1598_ = lean_ctor_get(v___x_1597_, 0);
v_isSharedCheck_1610_ = !lean_is_exclusive(v___x_1597_);
if (v_isSharedCheck_1610_ == 0)
{
v___x_1600_ = v___x_1597_;
v_isShared_1601_ = v_isSharedCheck_1610_;
goto v_resetjp_1599_;
}
else
{
lean_inc(v_a_1598_);
lean_dec(v___x_1597_);
v___x_1600_ = lean_box(0);
v_isShared_1601_ = v_isSharedCheck_1610_;
goto v_resetjp_1599_;
}
v_resetjp_1599_:
{
uint8_t v___x_1607_; 
v___x_1607_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_isIntLiteral(v_a_1594_);
if (v___x_1607_ == 0)
{
uint8_t v___x_1608_; 
v___x_1608_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_isIntLiteral(v_a_1598_);
if (v___x_1608_ == 0)
{
lean_object* v___x_1609_; 
lean_del_object(v___x_1600_);
lean_dec(v_a_1598_);
lean_dec(v_a_1594_);
v___x_1609_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__23));
return v___x_1609_;
}
else
{
goto v___jp_1602_;
}
}
else
{
goto v___jp_1602_;
}
v___jp_1602_:
{
lean_object* v___x_1603_; lean_object* v___x_1605_; 
v___x_1603_ = lean_alloc_ctor(8, 2, 0);
lean_ctor_set(v___x_1603_, 0, v_a_1594_);
lean_ctor_set(v___x_1603_, 1, v_a_1598_);
if (v_isShared_1601_ == 0)
{
lean_ctor_set(v___x_1600_, 0, v___x_1603_);
v___x_1605_ = v___x_1600_;
goto v_reusejp_1604_;
}
else
{
lean_object* v_reuseFailAlloc_1606_; 
v_reuseFailAlloc_1606_ = lean_alloc_ctor(1, 1, 0);
lean_ctor_set(v_reuseFailAlloc_1606_, 0, v___x_1603_);
v___x_1605_ = v_reuseFailAlloc_1606_;
goto v_reusejp_1604_;
}
v_reusejp_1604_:
{
return v___x_1605_;
}
}
}
}
}
}
}
}
}
else
{
lean_object* v___x_1611_; 
lean_del_object(v___x_1520_);
lean_dec(v_a_1488_);
v___x_1611_ = lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_requireNullField(v_x_1463_, v___x_1468_);
if (lean_obj_tag(v___x_1611_) == 0)
{
lean_object* v_a_1612_; lean_object* v___x_1614_; uint8_t v_isShared_1615_; uint8_t v_isSharedCheck_1619_; 
lean_dec(v_a_1508_);
v_a_1612_ = lean_ctor_get(v___x_1611_, 0);
v_isSharedCheck_1619_ = !lean_is_exclusive(v___x_1611_);
if (v_isSharedCheck_1619_ == 0)
{
v___x_1614_ = v___x_1611_;
v_isShared_1615_ = v_isSharedCheck_1619_;
goto v_resetjp_1613_;
}
else
{
lean_inc(v_a_1612_);
lean_dec(v___x_1611_);
v___x_1614_ = lean_box(0);
v_isShared_1615_ = v_isSharedCheck_1619_;
goto v_resetjp_1613_;
}
v_resetjp_1613_:
{
lean_object* v___x_1617_; 
if (v_isShared_1615_ == 0)
{
v___x_1617_ = v___x_1614_;
goto v_reusejp_1616_;
}
else
{
lean_object* v_reuseFailAlloc_1618_; 
v_reuseFailAlloc_1618_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v_reuseFailAlloc_1618_, 0, v_a_1612_);
v___x_1617_ = v_reuseFailAlloc_1618_;
goto v_reusejp_1616_;
}
v_reusejp_1616_:
{
return v___x_1617_;
}
}
}
else
{
lean_object* v___x_1620_; lean_object* v___x_1621_; uint8_t v___x_1622_; 
lean_dec_ref_known(v___x_1611_, 1);
v___x_1620_ = lean_array_get_size(v_a_1508_);
v___x_1621_ = lean_unsigned_to_nat(2u);
v___x_1622_ = lean_nat_dec_eq(v___x_1620_, v___x_1621_);
if (v___x_1622_ == 0)
{
lean_object* v___x_1623_; 
lean_dec(v_a_1508_);
v___x_1623_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__25));
return v___x_1623_;
}
else
{
lean_object* v___x_1624_; lean_object* v___x_1625_; lean_object* v___x_1626_; 
v___x_1624_ = lean_unsigned_to_nat(0u);
v___x_1625_ = lean_array_get_borrowed(v___x_1464_, v_a_1508_, v___x_1624_);
lean_inc(v___x_1625_);
v___x_1626_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm(v_x_1462_, v___x_1625_);
if (lean_obj_tag(v___x_1626_) == 0)
{
lean_dec(v_a_1508_);
return v___x_1626_;
}
else
{
lean_object* v_a_1627_; lean_object* v___x_1628_; lean_object* v___x_1629_; lean_object* v___x_1630_; 
v_a_1627_ = lean_ctor_get(v___x_1626_, 0);
lean_inc(v_a_1627_);
lean_dec_ref_known(v___x_1626_, 1);
v___x_1628_ = lean_unsigned_to_nat(1u);
v___x_1629_ = lean_array_get(v___x_1464_, v_a_1508_, v___x_1628_);
lean_dec(v_a_1508_);
v___x_1630_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm(v_x_1462_, v___x_1629_);
if (lean_obj_tag(v___x_1630_) == 0)
{
lean_dec(v_a_1627_);
return v___x_1630_;
}
else
{
lean_object* v_a_1631_; lean_object* v___x_1633_; uint8_t v_isShared_1634_; uint8_t v_isSharedCheck_1639_; 
v_a_1631_ = lean_ctor_get(v___x_1630_, 0);
v_isSharedCheck_1639_ = !lean_is_exclusive(v___x_1630_);
if (v_isSharedCheck_1639_ == 0)
{
v___x_1633_ = v___x_1630_;
v_isShared_1634_ = v_isSharedCheck_1639_;
goto v_resetjp_1632_;
}
else
{
lean_inc(v_a_1631_);
lean_dec(v___x_1630_);
v___x_1633_ = lean_box(0);
v_isShared_1634_ = v_isSharedCheck_1639_;
goto v_resetjp_1632_;
}
v_resetjp_1632_:
{
lean_object* v___x_1635_; lean_object* v___x_1637_; 
v___x_1635_ = lean_alloc_ctor(7, 2, 0);
lean_ctor_set(v___x_1635_, 0, v_a_1627_);
lean_ctor_set(v___x_1635_, 1, v_a_1631_);
if (v_isShared_1634_ == 0)
{
lean_ctor_set(v___x_1633_, 0, v___x_1635_);
v___x_1637_ = v___x_1633_;
goto v_reusejp_1636_;
}
else
{
lean_object* v_reuseFailAlloc_1638_; 
v_reuseFailAlloc_1638_ = lean_alloc_ctor(1, 1, 0);
lean_ctor_set(v_reuseFailAlloc_1638_, 0, v___x_1635_);
v___x_1637_ = v_reuseFailAlloc_1638_;
goto v_reusejp_1636_;
}
v_reusejp_1636_:
{
return v___x_1637_;
}
}
}
}
}
}
}
}
else
{
lean_object* v___x_1640_; 
lean_del_object(v___x_1520_);
lean_dec(v_a_1488_);
v___x_1640_ = lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_requireNullField(v_x_1463_, v___x_1468_);
if (lean_obj_tag(v___x_1640_) == 0)
{
lean_object* v_a_1641_; lean_object* v___x_1643_; uint8_t v_isShared_1644_; uint8_t v_isSharedCheck_1648_; 
lean_dec(v_a_1508_);
v_a_1641_ = lean_ctor_get(v___x_1640_, 0);
v_isSharedCheck_1648_ = !lean_is_exclusive(v___x_1640_);
if (v_isSharedCheck_1648_ == 0)
{
v___x_1643_ = v___x_1640_;
v_isShared_1644_ = v_isSharedCheck_1648_;
goto v_resetjp_1642_;
}
else
{
lean_inc(v_a_1641_);
lean_dec(v___x_1640_);
v___x_1643_ = lean_box(0);
v_isShared_1644_ = v_isSharedCheck_1648_;
goto v_resetjp_1642_;
}
v_resetjp_1642_:
{
lean_object* v___x_1646_; 
if (v_isShared_1644_ == 0)
{
v___x_1646_ = v___x_1643_;
goto v_reusejp_1645_;
}
else
{
lean_object* v_reuseFailAlloc_1647_; 
v_reuseFailAlloc_1647_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v_reuseFailAlloc_1647_, 0, v_a_1641_);
v___x_1646_ = v_reuseFailAlloc_1647_;
goto v_reusejp_1645_;
}
v_reusejp_1645_:
{
return v___x_1646_;
}
}
}
else
{
lean_object* v___x_1649_; lean_object* v___x_1650_; uint8_t v___x_1651_; 
lean_dec_ref_known(v___x_1640_, 1);
v___x_1649_ = lean_array_get_size(v_a_1508_);
v___x_1650_ = lean_unsigned_to_nat(2u);
v___x_1651_ = lean_nat_dec_eq(v___x_1649_, v___x_1650_);
if (v___x_1651_ == 0)
{
lean_object* v___x_1652_; 
lean_dec(v_a_1508_);
v___x_1652_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__27));
return v___x_1652_;
}
else
{
lean_object* v___x_1653_; lean_object* v___x_1654_; lean_object* v___x_1655_; 
v___x_1653_ = lean_unsigned_to_nat(0u);
v___x_1654_ = lean_array_get_borrowed(v___x_1464_, v_a_1508_, v___x_1653_);
lean_inc(v___x_1654_);
v___x_1655_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm(v_x_1462_, v___x_1654_);
if (lean_obj_tag(v___x_1655_) == 0)
{
lean_dec(v_a_1508_);
return v___x_1655_;
}
else
{
lean_object* v_a_1656_; lean_object* v___x_1657_; lean_object* v___x_1658_; lean_object* v___x_1659_; 
v_a_1656_ = lean_ctor_get(v___x_1655_, 0);
lean_inc(v_a_1656_);
lean_dec_ref_known(v___x_1655_, 1);
v___x_1657_ = lean_unsigned_to_nat(1u);
v___x_1658_ = lean_array_get(v___x_1464_, v_a_1508_, v___x_1657_);
lean_dec(v_a_1508_);
v___x_1659_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm(v_x_1462_, v___x_1658_);
if (lean_obj_tag(v___x_1659_) == 0)
{
lean_dec(v_a_1656_);
return v___x_1659_;
}
else
{
lean_object* v_a_1660_; lean_object* v___x_1662_; uint8_t v_isShared_1663_; uint8_t v_isSharedCheck_1668_; 
v_a_1660_ = lean_ctor_get(v___x_1659_, 0);
v_isSharedCheck_1668_ = !lean_is_exclusive(v___x_1659_);
if (v_isSharedCheck_1668_ == 0)
{
v___x_1662_ = v___x_1659_;
v_isShared_1663_ = v_isSharedCheck_1668_;
goto v_resetjp_1661_;
}
else
{
lean_inc(v_a_1660_);
lean_dec(v___x_1659_);
v___x_1662_ = lean_box(0);
v_isShared_1663_ = v_isSharedCheck_1668_;
goto v_resetjp_1661_;
}
v_resetjp_1661_:
{
lean_object* v___x_1664_; lean_object* v___x_1666_; 
v___x_1664_ = lean_alloc_ctor(6, 2, 0);
lean_ctor_set(v___x_1664_, 0, v_a_1656_);
lean_ctor_set(v___x_1664_, 1, v_a_1660_);
if (v_isShared_1663_ == 0)
{
lean_ctor_set(v___x_1662_, 0, v___x_1664_);
v___x_1666_ = v___x_1662_;
goto v_reusejp_1665_;
}
else
{
lean_object* v_reuseFailAlloc_1667_; 
v_reuseFailAlloc_1667_ = lean_alloc_ctor(1, 1, 0);
lean_ctor_set(v_reuseFailAlloc_1667_, 0, v___x_1664_);
v___x_1666_ = v_reuseFailAlloc_1667_;
goto v_reusejp_1665_;
}
v_reusejp_1665_:
{
return v___x_1666_;
}
}
}
}
}
}
}
}
else
{
lean_object* v___x_1669_; 
lean_del_object(v___x_1520_);
lean_dec(v_a_1488_);
v___x_1669_ = lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_requireNullField(v_x_1463_, v___x_1468_);
if (lean_obj_tag(v___x_1669_) == 0)
{
lean_object* v_a_1670_; lean_object* v___x_1672_; uint8_t v_isShared_1673_; uint8_t v_isSharedCheck_1677_; 
lean_dec(v_a_1508_);
v_a_1670_ = lean_ctor_get(v___x_1669_, 0);
v_isSharedCheck_1677_ = !lean_is_exclusive(v___x_1669_);
if (v_isSharedCheck_1677_ == 0)
{
v___x_1672_ = v___x_1669_;
v_isShared_1673_ = v_isSharedCheck_1677_;
goto v_resetjp_1671_;
}
else
{
lean_inc(v_a_1670_);
lean_dec(v___x_1669_);
v___x_1672_ = lean_box(0);
v_isShared_1673_ = v_isSharedCheck_1677_;
goto v_resetjp_1671_;
}
v_resetjp_1671_:
{
lean_object* v___x_1675_; 
if (v_isShared_1673_ == 0)
{
v___x_1675_ = v___x_1672_;
goto v_reusejp_1674_;
}
else
{
lean_object* v_reuseFailAlloc_1676_; 
v_reuseFailAlloc_1676_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v_reuseFailAlloc_1676_, 0, v_a_1670_);
v___x_1675_ = v_reuseFailAlloc_1676_;
goto v_reusejp_1674_;
}
v_reusejp_1674_:
{
return v___x_1675_;
}
}
}
else
{
lean_object* v___x_1678_; lean_object* v___x_1679_; uint8_t v___x_1680_; 
lean_dec_ref_known(v___x_1669_, 1);
v___x_1678_ = lean_array_get_size(v_a_1508_);
v___x_1679_ = lean_unsigned_to_nat(1u);
v___x_1680_ = lean_nat_dec_eq(v___x_1678_, v___x_1679_);
if (v___x_1680_ == 0)
{
lean_object* v___x_1681_; 
lean_dec(v_a_1508_);
v___x_1681_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__29));
return v___x_1681_;
}
else
{
lean_object* v___x_1682_; lean_object* v___x_1683_; lean_object* v___x_1684_; 
v___x_1682_ = lean_unsigned_to_nat(0u);
v___x_1683_ = lean_array_get(v___x_1464_, v_a_1508_, v___x_1682_);
lean_dec(v_a_1508_);
v___x_1684_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm(v_x_1462_, v___x_1683_);
if (lean_obj_tag(v___x_1684_) == 0)
{
return v___x_1684_;
}
else
{
lean_object* v_a_1685_; lean_object* v___x_1687_; uint8_t v_isShared_1688_; uint8_t v_isSharedCheck_1693_; 
v_a_1685_ = lean_ctor_get(v___x_1684_, 0);
v_isSharedCheck_1693_ = !lean_is_exclusive(v___x_1684_);
if (v_isSharedCheck_1693_ == 0)
{
v___x_1687_ = v___x_1684_;
v_isShared_1688_ = v_isSharedCheck_1693_;
goto v_resetjp_1686_;
}
else
{
lean_inc(v_a_1685_);
lean_dec(v___x_1684_);
v___x_1687_ = lean_box(0);
v_isShared_1688_ = v_isSharedCheck_1693_;
goto v_resetjp_1686_;
}
v_resetjp_1686_:
{
lean_object* v___x_1689_; lean_object* v___x_1691_; 
v___x_1689_ = lean_alloc_ctor(5, 1, 0);
lean_ctor_set(v___x_1689_, 0, v_a_1685_);
if (v_isShared_1688_ == 0)
{
lean_ctor_set(v___x_1687_, 0, v___x_1689_);
v___x_1691_ = v___x_1687_;
goto v_reusejp_1690_;
}
else
{
lean_object* v_reuseFailAlloc_1692_; 
v_reuseFailAlloc_1692_ = lean_alloc_ctor(1, 1, 0);
lean_ctor_set(v_reuseFailAlloc_1692_, 0, v___x_1689_);
v___x_1691_ = v_reuseFailAlloc_1692_;
goto v_reusejp_1690_;
}
v_reusejp_1690_:
{
return v___x_1691_;
}
}
}
}
}
}
}
else
{
lean_object* v___x_1694_; lean_object* v___x_1695_; uint8_t v___x_1696_; 
lean_del_object(v___x_1520_);
lean_dec(v_a_1488_);
lean_dec(v_x_1463_);
v___x_1694_ = lean_array_get_size(v_a_1508_);
lean_dec(v_a_1508_);
v___x_1695_ = lean_unsigned_to_nat(0u);
v___x_1696_ = lean_nat_dec_eq(v___x_1694_, v___x_1695_);
if (v___x_1696_ == 0)
{
lean_object* v___x_1697_; 
lean_dec(v_a_1518_);
v___x_1697_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__31));
return v___x_1697_;
}
else
{
lean_object* v___x_1698_; 
v___x_1698_ = l_Lean_Json_getStr_x3f(v_a_1518_);
if (lean_obj_tag(v___x_1698_) == 0)
{
lean_object* v_a_1699_; lean_object* v___x_1701_; uint8_t v_isShared_1702_; uint8_t v_isSharedCheck_1706_; 
v_a_1699_ = lean_ctor_get(v___x_1698_, 0);
v_isSharedCheck_1706_ = !lean_is_exclusive(v___x_1698_);
if (v_isSharedCheck_1706_ == 0)
{
v___x_1701_ = v___x_1698_;
v_isShared_1702_ = v_isSharedCheck_1706_;
goto v_resetjp_1700_;
}
else
{
lean_inc(v_a_1699_);
lean_dec(v___x_1698_);
v___x_1701_ = lean_box(0);
v_isShared_1702_ = v_isSharedCheck_1706_;
goto v_resetjp_1700_;
}
v_resetjp_1700_:
{
lean_object* v___x_1704_; 
if (v_isShared_1702_ == 0)
{
v___x_1704_ = v___x_1701_;
goto v_reusejp_1703_;
}
else
{
lean_object* v_reuseFailAlloc_1705_; 
v_reuseFailAlloc_1705_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v_reuseFailAlloc_1705_, 0, v_a_1699_);
v___x_1704_ = v_reuseFailAlloc_1705_;
goto v_reusejp_1703_;
}
v_reusejp_1703_:
{
return v___x_1704_;
}
}
}
else
{
lean_object* v_a_1707_; lean_object* v___x_1709_; uint8_t v_isShared_1710_; uint8_t v_isSharedCheck_1717_; 
v_a_1707_ = lean_ctor_get(v___x_1698_, 0);
v_isSharedCheck_1717_ = !lean_is_exclusive(v___x_1698_);
if (v_isSharedCheck_1717_ == 0)
{
v___x_1709_ = v___x_1698_;
v_isShared_1710_ = v_isSharedCheck_1717_;
goto v_resetjp_1708_;
}
else
{
lean_inc(v_a_1707_);
lean_dec(v___x_1698_);
v___x_1709_ = lean_box(0);
v_isShared_1710_ = v_isSharedCheck_1717_;
goto v_resetjp_1708_;
}
v_resetjp_1708_:
{
uint8_t v___x_1711_; 
lean_inc(v_a_1707_);
v___x_1711_ = lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_validIdentifier(v_a_1707_);
if (v___x_1711_ == 0)
{
lean_object* v___x_1712_; 
lean_del_object(v___x_1709_);
lean_dec(v_a_1707_);
v___x_1712_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__33));
return v___x_1712_;
}
else
{
lean_object* v___x_1713_; lean_object* v___x_1715_; 
v___x_1713_ = lean_alloc_ctor(2, 1, 0);
lean_ctor_set(v___x_1713_, 0, v_a_1707_);
if (v_isShared_1710_ == 0)
{
lean_ctor_set(v___x_1709_, 0, v___x_1713_);
v___x_1715_ = v___x_1709_;
goto v_reusejp_1714_;
}
else
{
lean_object* v_reuseFailAlloc_1716_; 
v_reuseFailAlloc_1716_ = lean_alloc_ctor(1, 1, 0);
lean_ctor_set(v_reuseFailAlloc_1716_, 0, v___x_1713_);
v___x_1715_ = v_reuseFailAlloc_1716_;
goto v_reusejp_1714_;
}
v_reusejp_1714_:
{
return v___x_1715_;
}
}
}
}
}
}
}
else
{
lean_object* v___x_1718_; lean_object* v___x_1719_; uint8_t v___x_1720_; 
lean_del_object(v___x_1520_);
lean_dec(v_a_1488_);
lean_dec(v_x_1463_);
v___x_1718_ = lean_array_get_size(v_a_1508_);
lean_dec(v_a_1508_);
v___x_1719_ = lean_unsigned_to_nat(0u);
v___x_1720_ = lean_nat_dec_eq(v___x_1718_, v___x_1719_);
if (v___x_1720_ == 0)
{
lean_object* v___x_1721_; 
lean_dec(v_a_1518_);
v___x_1721_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__35));
return v___x_1721_;
}
else
{
lean_object* v___x_1722_; 
v___x_1722_ = l_Lean_Json_getInt_x3f(v_a_1518_);
if (lean_obj_tag(v___x_1722_) == 0)
{
lean_object* v_a_1723_; lean_object* v___x_1725_; uint8_t v_isShared_1726_; uint8_t v_isSharedCheck_1730_; 
v_a_1723_ = lean_ctor_get(v___x_1722_, 0);
v_isSharedCheck_1730_ = !lean_is_exclusive(v___x_1722_);
if (v_isSharedCheck_1730_ == 0)
{
v___x_1725_ = v___x_1722_;
v_isShared_1726_ = v_isSharedCheck_1730_;
goto v_resetjp_1724_;
}
else
{
lean_inc(v_a_1723_);
lean_dec(v___x_1722_);
v___x_1725_ = lean_box(0);
v_isShared_1726_ = v_isSharedCheck_1730_;
goto v_resetjp_1724_;
}
v_resetjp_1724_:
{
lean_object* v___x_1728_; 
if (v_isShared_1726_ == 0)
{
v___x_1728_ = v___x_1725_;
goto v_reusejp_1727_;
}
else
{
lean_object* v_reuseFailAlloc_1729_; 
v_reuseFailAlloc_1729_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v_reuseFailAlloc_1729_, 0, v_a_1723_);
v___x_1728_ = v_reuseFailAlloc_1729_;
goto v_reusejp_1727_;
}
v_reusejp_1727_:
{
return v___x_1728_;
}
}
}
else
{
lean_object* v_a_1731_; lean_object* v___x_1733_; uint8_t v_isShared_1734_; uint8_t v_isSharedCheck_1739_; 
v_a_1731_ = lean_ctor_get(v___x_1722_, 0);
v_isSharedCheck_1739_ = !lean_is_exclusive(v___x_1722_);
if (v_isSharedCheck_1739_ == 0)
{
v___x_1733_ = v___x_1722_;
v_isShared_1734_ = v_isSharedCheck_1739_;
goto v_resetjp_1732_;
}
else
{
lean_inc(v_a_1731_);
lean_dec(v___x_1722_);
v___x_1733_ = lean_box(0);
v_isShared_1734_ = v_isSharedCheck_1739_;
goto v_resetjp_1732_;
}
v_resetjp_1732_:
{
lean_object* v___x_1735_; lean_object* v___x_1737_; 
v___x_1735_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v___x_1735_, 0, v_a_1731_);
if (v_isShared_1734_ == 0)
{
lean_ctor_set(v___x_1733_, 0, v___x_1735_);
v___x_1737_ = v___x_1733_;
goto v_reusejp_1736_;
}
else
{
lean_object* v_reuseFailAlloc_1738_; 
v_reuseFailAlloc_1738_ = lean_alloc_ctor(1, 1, 0);
lean_ctor_set(v_reuseFailAlloc_1738_, 0, v___x_1735_);
v___x_1737_ = v_reuseFailAlloc_1738_;
goto v_reusejp_1736_;
}
v_reusejp_1736_:
{
return v___x_1737_;
}
}
}
}
}
}
}
}
}
}
}
}
}
else
{
lean_object* v___x_1741_; lean_object* v___x_1742_; lean_object* v___x_1743_; lean_object* v___x_1744_; lean_object* v___x_1745_; lean_object* v___x_1746_; lean_object* v___x_1747_; 
v___x_1741_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__0));
v___x_1742_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedDeclaration_repr___redArg___closed__10));
v___x_1743_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__1));
v___x_1744_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__2));
v___x_1745_ = lean_box(0);
v___x_1746_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__6));
lean_inc(v_x_1463_);
v___x_1747_ = lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_requireExactFields(v_x_1463_, v___x_1746_);
if (lean_obj_tag(v___x_1747_) == 0)
{
lean_object* v_a_1748_; lean_object* v___x_1750_; uint8_t v_isShared_1751_; uint8_t v_isSharedCheck_1755_; 
lean_dec(v_x_1463_);
v_a_1748_ = lean_ctor_get(v___x_1747_, 0);
v_isSharedCheck_1755_ = !lean_is_exclusive(v___x_1747_);
if (v_isSharedCheck_1755_ == 0)
{
v___x_1750_ = v___x_1747_;
v_isShared_1751_ = v_isSharedCheck_1755_;
goto v_resetjp_1749_;
}
else
{
lean_inc(v_a_1748_);
lean_dec(v___x_1747_);
v___x_1750_ = lean_box(0);
v_isShared_1751_ = v_isSharedCheck_1755_;
goto v_resetjp_1749_;
}
v_resetjp_1749_:
{
lean_object* v___x_1753_; 
if (v_isShared_1751_ == 0)
{
v___x_1753_ = v___x_1750_;
goto v_reusejp_1752_;
}
else
{
lean_object* v_reuseFailAlloc_1754_; 
v_reuseFailAlloc_1754_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v_reuseFailAlloc_1754_, 0, v_a_1748_);
v___x_1753_ = v_reuseFailAlloc_1754_;
goto v_reusejp_1752_;
}
v_reusejp_1752_:
{
return v___x_1753_;
}
}
}
else
{
lean_object* v___x_1756_; 
lean_dec_ref_known(v___x_1747_, 1);
lean_inc(v_x_1463_);
v___x_1756_ = lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_jsonStringField(v_x_1463_, v___x_1741_);
if (lean_obj_tag(v___x_1756_) == 0)
{
lean_object* v_a_1757_; lean_object* v___x_1759_; uint8_t v_isShared_1760_; uint8_t v_isSharedCheck_1764_; 
lean_dec(v_x_1463_);
v_a_1757_ = lean_ctor_get(v___x_1756_, 0);
v_isSharedCheck_1764_ = !lean_is_exclusive(v___x_1756_);
if (v_isSharedCheck_1764_ == 0)
{
v___x_1759_ = v___x_1756_;
v_isShared_1760_ = v_isSharedCheck_1764_;
goto v_resetjp_1758_;
}
else
{
lean_inc(v_a_1757_);
lean_dec(v___x_1756_);
v___x_1759_ = lean_box(0);
v_isShared_1760_ = v_isSharedCheck_1764_;
goto v_resetjp_1758_;
}
v_resetjp_1758_:
{
lean_object* v___x_1762_; 
if (v_isShared_1760_ == 0)
{
v___x_1762_ = v___x_1759_;
goto v_reusejp_1761_;
}
else
{
lean_object* v_reuseFailAlloc_1763_; 
v_reuseFailAlloc_1763_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v_reuseFailAlloc_1763_, 0, v_a_1757_);
v___x_1762_ = v_reuseFailAlloc_1763_;
goto v_reusejp_1761_;
}
v_reusejp_1761_:
{
return v___x_1762_;
}
}
}
else
{
lean_object* v_a_1765_; lean_object* v___x_1766_; 
v_a_1765_ = lean_ctor_get(v___x_1756_, 0);
lean_inc(v_a_1765_);
lean_dec_ref_known(v___x_1756_, 1);
lean_inc(v_x_1463_);
v___x_1766_ = lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_jsonStringField(v_x_1463_, v___x_1742_);
if (lean_obj_tag(v___x_1766_) == 0)
{
lean_object* v_a_1767_; lean_object* v___x_1769_; uint8_t v_isShared_1770_; uint8_t v_isSharedCheck_1774_; 
lean_dec(v_a_1765_);
lean_dec(v_x_1463_);
v_a_1767_ = lean_ctor_get(v___x_1766_, 0);
v_isSharedCheck_1774_ = !lean_is_exclusive(v___x_1766_);
if (v_isSharedCheck_1774_ == 0)
{
v___x_1769_ = v___x_1766_;
v_isShared_1770_ = v_isSharedCheck_1774_;
goto v_resetjp_1768_;
}
else
{
lean_inc(v_a_1767_);
lean_dec(v___x_1766_);
v___x_1769_ = lean_box(0);
v_isShared_1770_ = v_isSharedCheck_1774_;
goto v_resetjp_1768_;
}
v_resetjp_1768_:
{
lean_object* v___x_1772_; 
if (v_isShared_1770_ == 0)
{
v___x_1772_ = v___x_1769_;
goto v_reusejp_1771_;
}
else
{
lean_object* v_reuseFailAlloc_1773_; 
v_reuseFailAlloc_1773_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v_reuseFailAlloc_1773_, 0, v_a_1767_);
v___x_1772_ = v_reuseFailAlloc_1773_;
goto v_reusejp_1771_;
}
v_reusejp_1771_:
{
return v___x_1772_;
}
}
}
else
{
lean_object* v_a_1775_; lean_object* v___x_1776_; 
v_a_1775_ = lean_ctor_get(v___x_1766_, 0);
lean_inc(v_a_1775_);
lean_dec_ref_known(v___x_1766_, 1);
lean_inc(v_x_1463_);
v___x_1776_ = lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_jsonArrayField(v_x_1463_, v___x_1743_);
if (lean_obj_tag(v___x_1776_) == 0)
{
lean_object* v_a_1777_; lean_object* v___x_1779_; uint8_t v_isShared_1780_; uint8_t v_isSharedCheck_1784_; 
lean_dec(v_a_1775_);
lean_dec(v_a_1765_);
lean_dec(v_x_1463_);
v_a_1777_ = lean_ctor_get(v___x_1776_, 0);
v_isSharedCheck_1784_ = !lean_is_exclusive(v___x_1776_);
if (v_isSharedCheck_1784_ == 0)
{
v___x_1779_ = v___x_1776_;
v_isShared_1780_ = v_isSharedCheck_1784_;
goto v_resetjp_1778_;
}
else
{
lean_inc(v_a_1777_);
lean_dec(v___x_1776_);
v___x_1779_ = lean_box(0);
v_isShared_1780_ = v_isSharedCheck_1784_;
goto v_resetjp_1778_;
}
v_resetjp_1778_:
{
lean_object* v___x_1782_; 
if (v_isShared_1780_ == 0)
{
v___x_1782_ = v___x_1779_;
goto v_reusejp_1781_;
}
else
{
lean_object* v_reuseFailAlloc_1783_; 
v_reuseFailAlloc_1783_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v_reuseFailAlloc_1783_, 0, v_a_1777_);
v___x_1782_ = v_reuseFailAlloc_1783_;
goto v_reusejp_1781_;
}
v_reusejp_1781_:
{
return v___x_1782_;
}
}
}
else
{
lean_object* v_a_1785_; lean_object* v___x_1786_; 
v_a_1785_ = lean_ctor_get(v___x_1776_, 0);
lean_inc(v_a_1785_);
lean_dec_ref_known(v___x_1776_, 1);
lean_inc(v_x_1463_);
v___x_1786_ = l_Lean_Json_getObjVal_x3f(v_x_1463_, v___x_1744_);
if (lean_obj_tag(v___x_1786_) == 0)
{
lean_object* v_a_1787_; lean_object* v___x_1789_; uint8_t v_isShared_1790_; uint8_t v_isSharedCheck_1794_; 
lean_dec(v_a_1785_);
lean_dec(v_a_1775_);
lean_dec(v_a_1765_);
lean_dec(v_x_1463_);
v_a_1787_ = lean_ctor_get(v___x_1786_, 0);
v_isSharedCheck_1794_ = !lean_is_exclusive(v___x_1786_);
if (v_isSharedCheck_1794_ == 0)
{
v___x_1789_ = v___x_1786_;
v_isShared_1790_ = v_isSharedCheck_1794_;
goto v_resetjp_1788_;
}
else
{
lean_inc(v_a_1787_);
lean_dec(v___x_1786_);
v___x_1789_ = lean_box(0);
v_isShared_1790_ = v_isSharedCheck_1794_;
goto v_resetjp_1788_;
}
v_resetjp_1788_:
{
lean_object* v___x_1792_; 
if (v_isShared_1790_ == 0)
{
v___x_1792_ = v___x_1789_;
goto v_reusejp_1791_;
}
else
{
lean_object* v_reuseFailAlloc_1793_; 
v_reuseFailAlloc_1793_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v_reuseFailAlloc_1793_, 0, v_a_1787_);
v___x_1792_ = v_reuseFailAlloc_1793_;
goto v_reusejp_1791_;
}
v_reusejp_1791_:
{
return v___x_1792_;
}
}
}
else
{
lean_object* v_a_1795_; lean_object* v___x_1797_; uint8_t v_isShared_1798_; uint8_t v_isSharedCheck_2122_; 
v_a_1795_ = lean_ctor_get(v___x_1786_, 0);
v_isSharedCheck_2122_ = !lean_is_exclusive(v___x_1786_);
if (v_isSharedCheck_2122_ == 0)
{
v___x_1797_ = v___x_1786_;
v_isShared_1798_ = v_isSharedCheck_2122_;
goto v_resetjp_1796_;
}
else
{
lean_inc(v_a_1795_);
lean_dec(v___x_1786_);
v___x_1797_ = lean_box(0);
v_isShared_1798_ = v_isSharedCheck_2122_;
goto v_resetjp_1796_;
}
v_resetjp_1796_:
{
lean_object* v___x_1799_; uint8_t v___x_1800_; 
v___x_1799_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__36));
v___x_1800_ = lean_string_dec_eq(v_a_1775_, v___x_1799_);
lean_dec(v_a_1775_);
if (v___x_1800_ == 0)
{
lean_object* v___x_1801_; 
lean_del_object(v___x_1797_);
lean_dec(v_a_1795_);
lean_dec(v_a_1785_);
lean_dec(v_a_1765_);
lean_dec(v_x_1463_);
v___x_1801_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__38));
return v___x_1801_;
}
else
{
lean_object* v___x_1802_; uint8_t v___x_1803_; 
v___x_1802_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__39));
v___x_1803_ = lean_string_dec_eq(v_a_1765_, v___x_1802_);
if (v___x_1803_ == 0)
{
lean_object* v___x_1804_; uint8_t v___x_1805_; 
v___x_1804_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__11));
v___x_1805_ = lean_string_dec_eq(v_a_1765_, v___x_1804_);
if (v___x_1805_ == 0)
{
lean_object* v___x_1806_; uint8_t v___x_1807_; 
lean_dec(v_a_1795_);
v___x_1806_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__40));
v___x_1807_ = lean_string_dec_eq(v_a_1765_, v___x_1806_);
if (v___x_1807_ == 0)
{
lean_object* v___x_1808_; uint8_t v___x_1809_; 
v___x_1808_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__41));
v___x_1809_ = lean_string_dec_eq(v_a_1765_, v___x_1808_);
if (v___x_1809_ == 0)
{
lean_object* v___x_1810_; uint8_t v___x_1811_; 
v___x_1810_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__42));
v___x_1811_ = lean_string_dec_eq(v_a_1765_, v___x_1810_);
if (v___x_1811_ == 0)
{
lean_object* v___x_1812_; uint8_t v___x_1813_; 
v___x_1812_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__43));
v___x_1813_ = lean_string_dec_eq(v_a_1765_, v___x_1812_);
if (v___x_1813_ == 0)
{
lean_object* v___x_1814_; uint8_t v___x_1815_; 
v___x_1814_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__44));
v___x_1815_ = lean_string_dec_eq(v_a_1765_, v___x_1814_);
if (v___x_1815_ == 0)
{
lean_object* v___x_1816_; uint8_t v___x_1817_; 
v___x_1816_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__45));
v___x_1817_ = lean_string_dec_eq(v_a_1765_, v___x_1816_);
if (v___x_1817_ == 0)
{
lean_object* v___x_1818_; uint8_t v___x_1819_; 
v___x_1818_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__16));
v___x_1819_ = lean_string_dec_eq(v_a_1765_, v___x_1818_);
if (v___x_1819_ == 0)
{
lean_object* v___x_1820_; lean_object* v___x_1821_; lean_object* v___x_1823_; 
lean_dec(v_a_1785_);
lean_dec(v_x_1463_);
v___x_1820_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__46));
v___x_1821_ = lean_string_append(v___x_1820_, v_a_1765_);
lean_dec(v_a_1765_);
if (v_isShared_1798_ == 0)
{
lean_ctor_set_tag(v___x_1797_, 0);
lean_ctor_set(v___x_1797_, 0, v___x_1821_);
v___x_1823_ = v___x_1797_;
goto v_reusejp_1822_;
}
else
{
lean_object* v_reuseFailAlloc_1824_; 
v_reuseFailAlloc_1824_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v_reuseFailAlloc_1824_, 0, v___x_1821_);
v___x_1823_ = v_reuseFailAlloc_1824_;
goto v_reusejp_1822_;
}
v_reusejp_1822_:
{
return v___x_1823_;
}
}
else
{
lean_object* v___x_1825_; 
lean_del_object(v___x_1797_);
lean_dec(v_a_1765_);
v___x_1825_ = lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_requireNullField(v_x_1463_, v___x_1744_);
if (lean_obj_tag(v___x_1825_) == 0)
{
lean_object* v_a_1826_; lean_object* v___x_1828_; uint8_t v_isShared_1829_; uint8_t v_isSharedCheck_1833_; 
lean_dec(v_a_1785_);
v_a_1826_ = lean_ctor_get(v___x_1825_, 0);
v_isSharedCheck_1833_ = !lean_is_exclusive(v___x_1825_);
if (v_isSharedCheck_1833_ == 0)
{
v___x_1828_ = v___x_1825_;
v_isShared_1829_ = v_isSharedCheck_1833_;
goto v_resetjp_1827_;
}
else
{
lean_inc(v_a_1826_);
lean_dec(v___x_1825_);
v___x_1828_ = lean_box(0);
v_isShared_1829_ = v_isSharedCheck_1833_;
goto v_resetjp_1827_;
}
v_resetjp_1827_:
{
lean_object* v___x_1831_; 
if (v_isShared_1829_ == 0)
{
v___x_1831_ = v___x_1828_;
goto v_reusejp_1830_;
}
else
{
lean_object* v_reuseFailAlloc_1832_; 
v_reuseFailAlloc_1832_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v_reuseFailAlloc_1832_, 0, v_a_1826_);
v___x_1831_ = v_reuseFailAlloc_1832_;
goto v_reusejp_1830_;
}
v_reusejp_1830_:
{
return v___x_1831_;
}
}
}
else
{
lean_object* v___x_1834_; lean_object* v___x_1835_; uint8_t v___x_1836_; 
lean_dec_ref_known(v___x_1825_, 1);
v___x_1834_ = lean_array_get_size(v_a_1785_);
v___x_1835_ = lean_unsigned_to_nat(3u);
v___x_1836_ = lean_nat_dec_eq(v___x_1834_, v___x_1835_);
if (v___x_1836_ == 0)
{
lean_object* v___x_1837_; 
lean_dec(v_a_1785_);
v___x_1837_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__19));
return v___x_1837_;
}
else
{
lean_object* v___x_1838_; lean_object* v___x_1839_; lean_object* v___x_1840_; 
v___x_1838_ = lean_unsigned_to_nat(0u);
v___x_1839_ = lean_array_get_borrowed(v___x_1464_, v_a_1785_, v___x_1838_);
lean_inc(v___x_1839_);
v___x_1840_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm(v_x_1462_, v___x_1839_);
if (lean_obj_tag(v___x_1840_) == 0)
{
lean_dec(v_a_1785_);
return v___x_1840_;
}
else
{
lean_object* v_a_1841_; lean_object* v___x_1842_; lean_object* v___x_1843_; lean_object* v___x_1844_; 
v_a_1841_ = lean_ctor_get(v___x_1840_, 0);
lean_inc(v_a_1841_);
lean_dec_ref_known(v___x_1840_, 1);
v___x_1842_ = lean_unsigned_to_nat(1u);
v___x_1843_ = lean_array_get_borrowed(v___x_1464_, v_a_1785_, v___x_1842_);
lean_inc(v___x_1843_);
v___x_1844_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm(v_x_1462_, v___x_1843_);
if (lean_obj_tag(v___x_1844_) == 0)
{
lean_dec(v_a_1841_);
lean_dec(v_a_1785_);
return v___x_1844_;
}
else
{
lean_object* v_a_1845_; lean_object* v___x_1846_; lean_object* v___x_1847_; lean_object* v___x_1848_; 
v_a_1845_ = lean_ctor_get(v___x_1844_, 0);
lean_inc(v_a_1845_);
lean_dec_ref_known(v___x_1844_, 1);
v___x_1846_ = lean_unsigned_to_nat(2u);
v___x_1847_ = lean_array_get(v___x_1464_, v_a_1785_, v___x_1846_);
lean_dec(v_a_1785_);
v___x_1848_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm(v_x_1462_, v___x_1847_);
if (lean_obj_tag(v___x_1848_) == 0)
{
lean_dec(v_a_1845_);
lean_dec(v_a_1841_);
return v___x_1848_;
}
else
{
lean_object* v_a_1849_; lean_object* v___x_1851_; uint8_t v_isShared_1852_; uint8_t v_isSharedCheck_1857_; 
v_a_1849_ = lean_ctor_get(v___x_1848_, 0);
v_isSharedCheck_1857_ = !lean_is_exclusive(v___x_1848_);
if (v_isSharedCheck_1857_ == 0)
{
v___x_1851_ = v___x_1848_;
v_isShared_1852_ = v_isSharedCheck_1857_;
goto v_resetjp_1850_;
}
else
{
lean_inc(v_a_1849_);
lean_dec(v___x_1848_);
v___x_1851_ = lean_box(0);
v_isShared_1852_ = v_isSharedCheck_1857_;
goto v_resetjp_1850_;
}
v_resetjp_1850_:
{
lean_object* v___x_1853_; lean_object* v___x_1855_; 
v___x_1853_ = lean_alloc_ctor(16, 3, 0);
lean_ctor_set(v___x_1853_, 0, v_a_1841_);
lean_ctor_set(v___x_1853_, 1, v_a_1845_);
lean_ctor_set(v___x_1853_, 2, v_a_1849_);
if (v_isShared_1852_ == 0)
{
lean_ctor_set(v___x_1851_, 0, v___x_1853_);
v___x_1855_ = v___x_1851_;
goto v_reusejp_1854_;
}
else
{
lean_object* v_reuseFailAlloc_1856_; 
v_reuseFailAlloc_1856_ = lean_alloc_ctor(1, 1, 0);
lean_ctor_set(v_reuseFailAlloc_1856_, 0, v___x_1853_);
v___x_1855_ = v_reuseFailAlloc_1856_;
goto v_reusejp_1854_;
}
v_reusejp_1854_:
{
return v___x_1855_;
}
}
}
}
}
}
}
}
}
else
{
lean_object* v___x_1858_; 
lean_del_object(v___x_1797_);
lean_dec(v_a_1765_);
v___x_1858_ = lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_requireNullField(v_x_1463_, v___x_1744_);
if (lean_obj_tag(v___x_1858_) == 0)
{
lean_object* v_a_1859_; lean_object* v___x_1861_; uint8_t v_isShared_1862_; uint8_t v_isSharedCheck_1866_; 
lean_dec(v_a_1785_);
v_a_1859_ = lean_ctor_get(v___x_1858_, 0);
v_isSharedCheck_1866_ = !lean_is_exclusive(v___x_1858_);
if (v_isSharedCheck_1866_ == 0)
{
v___x_1861_ = v___x_1858_;
v_isShared_1862_ = v_isSharedCheck_1866_;
goto v_resetjp_1860_;
}
else
{
lean_inc(v_a_1859_);
lean_dec(v___x_1858_);
v___x_1861_ = lean_box(0);
v_isShared_1862_ = v_isSharedCheck_1866_;
goto v_resetjp_1860_;
}
v_resetjp_1860_:
{
lean_object* v___x_1864_; 
if (v_isShared_1862_ == 0)
{
v___x_1864_ = v___x_1861_;
goto v_reusejp_1863_;
}
else
{
lean_object* v_reuseFailAlloc_1865_; 
v_reuseFailAlloc_1865_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v_reuseFailAlloc_1865_, 0, v_a_1859_);
v___x_1864_ = v_reuseFailAlloc_1865_;
goto v_reusejp_1863_;
}
v_reusejp_1863_:
{
return v___x_1864_;
}
}
}
else
{
lean_object* v___x_1867_; lean_object* v___x_1868_; uint8_t v___x_1869_; 
lean_dec_ref_known(v___x_1858_, 1);
v___x_1867_ = lean_array_get_size(v_a_1785_);
v___x_1868_ = lean_unsigned_to_nat(2u);
v___x_1869_ = lean_nat_dec_lt(v___x_1867_, v___x_1868_);
if (v___x_1869_ == 0)
{
lean_object* v___x_1870_; lean_object* v___x_1871_; 
v___x_1870_ = lean_array_to_list(v_a_1785_);
v___x_1871_ = lp_llmlangLogosBinding_List_mapM_loop___at___00LLMLang_LogosBinding_decodeQueryTerm_spec__0(v_x_1462_, v___x_1870_, v___x_1745_);
if (lean_obj_tag(v___x_1871_) == 0)
{
lean_object* v_a_1872_; lean_object* v___x_1874_; uint8_t v_isShared_1875_; uint8_t v_isSharedCheck_1879_; 
v_a_1872_ = lean_ctor_get(v___x_1871_, 0);
v_isSharedCheck_1879_ = !lean_is_exclusive(v___x_1871_);
if (v_isSharedCheck_1879_ == 0)
{
v___x_1874_ = v___x_1871_;
v_isShared_1875_ = v_isSharedCheck_1879_;
goto v_resetjp_1873_;
}
else
{
lean_inc(v_a_1872_);
lean_dec(v___x_1871_);
v___x_1874_ = lean_box(0);
v_isShared_1875_ = v_isSharedCheck_1879_;
goto v_resetjp_1873_;
}
v_resetjp_1873_:
{
lean_object* v___x_1877_; 
if (v_isShared_1875_ == 0)
{
v___x_1877_ = v___x_1874_;
goto v_reusejp_1876_;
}
else
{
lean_object* v_reuseFailAlloc_1878_; 
v_reuseFailAlloc_1878_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v_reuseFailAlloc_1878_, 0, v_a_1872_);
v___x_1877_ = v_reuseFailAlloc_1878_;
goto v_reusejp_1876_;
}
v_reusejp_1876_:
{
return v___x_1877_;
}
}
}
else
{
lean_object* v_a_1880_; lean_object* v___x_1882_; uint8_t v_isShared_1883_; uint8_t v_isSharedCheck_1888_; 
v_a_1880_ = lean_ctor_get(v___x_1871_, 0);
v_isSharedCheck_1888_ = !lean_is_exclusive(v___x_1871_);
if (v_isSharedCheck_1888_ == 0)
{
v___x_1882_ = v___x_1871_;
v_isShared_1883_ = v_isSharedCheck_1888_;
goto v_resetjp_1881_;
}
else
{
lean_inc(v_a_1880_);
lean_dec(v___x_1871_);
v___x_1882_ = lean_box(0);
v_isShared_1883_ = v_isSharedCheck_1888_;
goto v_resetjp_1881_;
}
v_resetjp_1881_:
{
lean_object* v___x_1884_; lean_object* v___x_1886_; 
v___x_1884_ = lean_alloc_ctor(14, 1, 0);
lean_ctor_set(v___x_1884_, 0, v_a_1880_);
if (v_isShared_1883_ == 0)
{
lean_ctor_set(v___x_1882_, 0, v___x_1884_);
v___x_1886_ = v___x_1882_;
goto v_reusejp_1885_;
}
else
{
lean_object* v_reuseFailAlloc_1887_; 
v_reuseFailAlloc_1887_ = lean_alloc_ctor(1, 1, 0);
lean_ctor_set(v_reuseFailAlloc_1887_, 0, v___x_1884_);
v___x_1886_ = v_reuseFailAlloc_1887_;
goto v_reusejp_1885_;
}
v_reusejp_1885_:
{
return v___x_1886_;
}
}
}
}
else
{
lean_object* v___x_1889_; 
lean_dec(v_a_1785_);
v___x_1889_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__48));
return v___x_1889_;
}
}
}
}
else
{
lean_object* v___x_1890_; 
lean_del_object(v___x_1797_);
lean_dec(v_a_1765_);
v___x_1890_ = lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_requireNullField(v_x_1463_, v___x_1744_);
if (lean_obj_tag(v___x_1890_) == 0)
{
lean_object* v_a_1891_; lean_object* v___x_1893_; uint8_t v_isShared_1894_; uint8_t v_isSharedCheck_1898_; 
lean_dec(v_a_1785_);
v_a_1891_ = lean_ctor_get(v___x_1890_, 0);
v_isSharedCheck_1898_ = !lean_is_exclusive(v___x_1890_);
if (v_isSharedCheck_1898_ == 0)
{
v___x_1893_ = v___x_1890_;
v_isShared_1894_ = v_isSharedCheck_1898_;
goto v_resetjp_1892_;
}
else
{
lean_inc(v_a_1891_);
lean_dec(v___x_1890_);
v___x_1893_ = lean_box(0);
v_isShared_1894_ = v_isSharedCheck_1898_;
goto v_resetjp_1892_;
}
v_resetjp_1892_:
{
lean_object* v___x_1896_; 
if (v_isShared_1894_ == 0)
{
v___x_1896_ = v___x_1893_;
goto v_reusejp_1895_;
}
else
{
lean_object* v_reuseFailAlloc_1897_; 
v_reuseFailAlloc_1897_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v_reuseFailAlloc_1897_, 0, v_a_1891_);
v___x_1896_ = v_reuseFailAlloc_1897_;
goto v_reusejp_1895_;
}
v_reusejp_1895_:
{
return v___x_1896_;
}
}
}
else
{
lean_object* v___x_1899_; lean_object* v___x_1900_; uint8_t v___x_1901_; 
lean_dec_ref_known(v___x_1890_, 1);
v___x_1899_ = lean_array_get_size(v_a_1785_);
v___x_1900_ = lean_unsigned_to_nat(2u);
v___x_1901_ = lean_nat_dec_lt(v___x_1899_, v___x_1900_);
if (v___x_1901_ == 0)
{
lean_object* v___x_1902_; lean_object* v___x_1903_; 
v___x_1902_ = lean_array_to_list(v_a_1785_);
v___x_1903_ = lp_llmlangLogosBinding_List_mapM_loop___at___00LLMLang_LogosBinding_decodeQueryTerm_spec__0(v_x_1462_, v___x_1902_, v___x_1745_);
if (lean_obj_tag(v___x_1903_) == 0)
{
lean_object* v_a_1904_; lean_object* v___x_1906_; uint8_t v_isShared_1907_; uint8_t v_isSharedCheck_1911_; 
v_a_1904_ = lean_ctor_get(v___x_1903_, 0);
v_isSharedCheck_1911_ = !lean_is_exclusive(v___x_1903_);
if (v_isSharedCheck_1911_ == 0)
{
v___x_1906_ = v___x_1903_;
v_isShared_1907_ = v_isSharedCheck_1911_;
goto v_resetjp_1905_;
}
else
{
lean_inc(v_a_1904_);
lean_dec(v___x_1903_);
v___x_1906_ = lean_box(0);
v_isShared_1907_ = v_isSharedCheck_1911_;
goto v_resetjp_1905_;
}
v_resetjp_1905_:
{
lean_object* v___x_1909_; 
if (v_isShared_1907_ == 0)
{
v___x_1909_ = v___x_1906_;
goto v_reusejp_1908_;
}
else
{
lean_object* v_reuseFailAlloc_1910_; 
v_reuseFailAlloc_1910_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v_reuseFailAlloc_1910_, 0, v_a_1904_);
v___x_1909_ = v_reuseFailAlloc_1910_;
goto v_reusejp_1908_;
}
v_reusejp_1908_:
{
return v___x_1909_;
}
}
}
else
{
lean_object* v_a_1912_; lean_object* v___x_1914_; uint8_t v_isShared_1915_; uint8_t v_isSharedCheck_1920_; 
v_a_1912_ = lean_ctor_get(v___x_1903_, 0);
v_isSharedCheck_1920_ = !lean_is_exclusive(v___x_1903_);
if (v_isSharedCheck_1920_ == 0)
{
v___x_1914_ = v___x_1903_;
v_isShared_1915_ = v_isSharedCheck_1920_;
goto v_resetjp_1913_;
}
else
{
lean_inc(v_a_1912_);
lean_dec(v___x_1903_);
v___x_1914_ = lean_box(0);
v_isShared_1915_ = v_isSharedCheck_1920_;
goto v_resetjp_1913_;
}
v_resetjp_1913_:
{
lean_object* v___x_1916_; lean_object* v___x_1918_; 
v___x_1916_ = lean_alloc_ctor(13, 1, 0);
lean_ctor_set(v___x_1916_, 0, v_a_1912_);
if (v_isShared_1915_ == 0)
{
lean_ctor_set(v___x_1914_, 0, v___x_1916_);
v___x_1918_ = v___x_1914_;
goto v_reusejp_1917_;
}
else
{
lean_object* v_reuseFailAlloc_1919_; 
v_reuseFailAlloc_1919_ = lean_alloc_ctor(1, 1, 0);
lean_ctor_set(v_reuseFailAlloc_1919_, 0, v___x_1916_);
v___x_1918_ = v_reuseFailAlloc_1919_;
goto v_reusejp_1917_;
}
v_reusejp_1917_:
{
return v___x_1918_;
}
}
}
}
else
{
lean_object* v___x_1921_; 
lean_dec(v_a_1785_);
v___x_1921_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__50));
return v___x_1921_;
}
}
}
}
else
{
lean_object* v___x_1922_; 
lean_del_object(v___x_1797_);
lean_dec(v_a_1765_);
v___x_1922_ = lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_requireNullField(v_x_1463_, v___x_1744_);
if (lean_obj_tag(v___x_1922_) == 0)
{
lean_object* v_a_1923_; lean_object* v___x_1925_; uint8_t v_isShared_1926_; uint8_t v_isSharedCheck_1930_; 
lean_dec(v_a_1785_);
v_a_1923_ = lean_ctor_get(v___x_1922_, 0);
v_isSharedCheck_1930_ = !lean_is_exclusive(v___x_1922_);
if (v_isSharedCheck_1930_ == 0)
{
v___x_1925_ = v___x_1922_;
v_isShared_1926_ = v_isSharedCheck_1930_;
goto v_resetjp_1924_;
}
else
{
lean_inc(v_a_1923_);
lean_dec(v___x_1922_);
v___x_1925_ = lean_box(0);
v_isShared_1926_ = v_isSharedCheck_1930_;
goto v_resetjp_1924_;
}
v_resetjp_1924_:
{
lean_object* v___x_1928_; 
if (v_isShared_1926_ == 0)
{
v___x_1928_ = v___x_1925_;
goto v_reusejp_1927_;
}
else
{
lean_object* v_reuseFailAlloc_1929_; 
v_reuseFailAlloc_1929_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v_reuseFailAlloc_1929_, 0, v_a_1923_);
v___x_1928_ = v_reuseFailAlloc_1929_;
goto v_reusejp_1927_;
}
v_reusejp_1927_:
{
return v___x_1928_;
}
}
}
else
{
lean_object* v___x_1931_; lean_object* v___x_1932_; uint8_t v___x_1933_; 
lean_dec_ref_known(v___x_1922_, 1);
v___x_1931_ = lean_array_get_size(v_a_1785_);
v___x_1932_ = lean_unsigned_to_nat(2u);
v___x_1933_ = lean_nat_dec_eq(v___x_1931_, v___x_1932_);
if (v___x_1933_ == 0)
{
lean_object* v___x_1934_; 
lean_dec(v_a_1785_);
v___x_1934_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__52));
return v___x_1934_;
}
else
{
uint8_t v___x_1935_; lean_object* v___x_1936_; lean_object* v___x_1937_; lean_object* v___x_1938_; 
v___x_1935_ = 0;
v___x_1936_ = lean_unsigned_to_nat(0u);
v___x_1937_ = lean_array_get_borrowed(v___x_1464_, v_a_1785_, v___x_1936_);
lean_inc(v___x_1937_);
v___x_1938_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm(v___x_1935_, v___x_1937_);
if (lean_obj_tag(v___x_1938_) == 0)
{
lean_dec(v_a_1785_);
return v___x_1938_;
}
else
{
lean_object* v_a_1939_; lean_object* v___x_1940_; lean_object* v___x_1941_; lean_object* v___x_1942_; 
v_a_1939_ = lean_ctor_get(v___x_1938_, 0);
lean_inc(v_a_1939_);
lean_dec_ref_known(v___x_1938_, 1);
v___x_1940_ = lean_unsigned_to_nat(1u);
v___x_1941_ = lean_array_get(v___x_1464_, v_a_1785_, v___x_1940_);
lean_dec(v_a_1785_);
v___x_1942_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm(v___x_1935_, v___x_1941_);
if (lean_obj_tag(v___x_1942_) == 0)
{
lean_dec(v_a_1939_);
return v___x_1942_;
}
else
{
lean_object* v_a_1943_; lean_object* v___x_1945_; uint8_t v_isShared_1946_; uint8_t v_isSharedCheck_1951_; 
v_a_1943_ = lean_ctor_get(v___x_1942_, 0);
v_isSharedCheck_1951_ = !lean_is_exclusive(v___x_1942_);
if (v_isSharedCheck_1951_ == 0)
{
v___x_1945_ = v___x_1942_;
v_isShared_1946_ = v_isSharedCheck_1951_;
goto v_resetjp_1944_;
}
else
{
lean_inc(v_a_1943_);
lean_dec(v___x_1942_);
v___x_1945_ = lean_box(0);
v_isShared_1946_ = v_isSharedCheck_1951_;
goto v_resetjp_1944_;
}
v_resetjp_1944_:
{
lean_object* v___x_1947_; lean_object* v___x_1949_; 
v___x_1947_ = lean_alloc_ctor(12, 2, 0);
lean_ctor_set(v___x_1947_, 0, v_a_1939_);
lean_ctor_set(v___x_1947_, 1, v_a_1943_);
if (v_isShared_1946_ == 0)
{
lean_ctor_set(v___x_1945_, 0, v___x_1947_);
v___x_1949_ = v___x_1945_;
goto v_reusejp_1948_;
}
else
{
lean_object* v_reuseFailAlloc_1950_; 
v_reuseFailAlloc_1950_ = lean_alloc_ctor(1, 1, 0);
lean_ctor_set(v_reuseFailAlloc_1950_, 0, v___x_1947_);
v___x_1949_ = v_reuseFailAlloc_1950_;
goto v_reusejp_1948_;
}
v_reusejp_1948_:
{
return v___x_1949_;
}
}
}
}
}
}
}
}
else
{
lean_object* v___x_1952_; 
lean_del_object(v___x_1797_);
lean_dec(v_a_1765_);
v___x_1952_ = lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_requireNullField(v_x_1463_, v___x_1744_);
if (lean_obj_tag(v___x_1952_) == 0)
{
lean_object* v_a_1953_; lean_object* v___x_1955_; uint8_t v_isShared_1956_; uint8_t v_isSharedCheck_1960_; 
lean_dec(v_a_1785_);
v_a_1953_ = lean_ctor_get(v___x_1952_, 0);
v_isSharedCheck_1960_ = !lean_is_exclusive(v___x_1952_);
if (v_isSharedCheck_1960_ == 0)
{
v___x_1955_ = v___x_1952_;
v_isShared_1956_ = v_isSharedCheck_1960_;
goto v_resetjp_1954_;
}
else
{
lean_inc(v_a_1953_);
lean_dec(v___x_1952_);
v___x_1955_ = lean_box(0);
v_isShared_1956_ = v_isSharedCheck_1960_;
goto v_resetjp_1954_;
}
v_resetjp_1954_:
{
lean_object* v___x_1958_; 
if (v_isShared_1956_ == 0)
{
v___x_1958_ = v___x_1955_;
goto v_reusejp_1957_;
}
else
{
lean_object* v_reuseFailAlloc_1959_; 
v_reuseFailAlloc_1959_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v_reuseFailAlloc_1959_, 0, v_a_1953_);
v___x_1958_ = v_reuseFailAlloc_1959_;
goto v_reusejp_1957_;
}
v_reusejp_1957_:
{
return v___x_1958_;
}
}
}
else
{
lean_object* v___x_1961_; lean_object* v___x_1962_; uint8_t v___x_1963_; 
lean_dec_ref_known(v___x_1952_, 1);
v___x_1961_ = lean_array_get_size(v_a_1785_);
v___x_1962_ = lean_unsigned_to_nat(2u);
v___x_1963_ = lean_nat_dec_eq(v___x_1961_, v___x_1962_);
if (v___x_1963_ == 0)
{
lean_object* v___x_1964_; 
lean_dec(v_a_1785_);
v___x_1964_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__54));
return v___x_1964_;
}
else
{
uint8_t v___x_1965_; lean_object* v___x_1966_; lean_object* v___x_1967_; lean_object* v___x_1968_; 
v___x_1965_ = 0;
v___x_1966_ = lean_unsigned_to_nat(0u);
v___x_1967_ = lean_array_get_borrowed(v___x_1464_, v_a_1785_, v___x_1966_);
lean_inc(v___x_1967_);
v___x_1968_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm(v___x_1965_, v___x_1967_);
if (lean_obj_tag(v___x_1968_) == 0)
{
lean_dec(v_a_1785_);
return v___x_1968_;
}
else
{
lean_object* v_a_1969_; lean_object* v___x_1970_; lean_object* v___x_1971_; lean_object* v___x_1972_; 
v_a_1969_ = lean_ctor_get(v___x_1968_, 0);
lean_inc(v_a_1969_);
lean_dec_ref_known(v___x_1968_, 1);
v___x_1970_ = lean_unsigned_to_nat(1u);
v___x_1971_ = lean_array_get(v___x_1464_, v_a_1785_, v___x_1970_);
lean_dec(v_a_1785_);
v___x_1972_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm(v___x_1965_, v___x_1971_);
if (lean_obj_tag(v___x_1972_) == 0)
{
lean_dec(v_a_1969_);
return v___x_1972_;
}
else
{
lean_object* v_a_1973_; lean_object* v___x_1975_; uint8_t v_isShared_1976_; uint8_t v_isSharedCheck_1981_; 
v_a_1973_ = lean_ctor_get(v___x_1972_, 0);
v_isSharedCheck_1981_ = !lean_is_exclusive(v___x_1972_);
if (v_isSharedCheck_1981_ == 0)
{
v___x_1975_ = v___x_1972_;
v_isShared_1976_ = v_isSharedCheck_1981_;
goto v_resetjp_1974_;
}
else
{
lean_inc(v_a_1973_);
lean_dec(v___x_1972_);
v___x_1975_ = lean_box(0);
v_isShared_1976_ = v_isSharedCheck_1981_;
goto v_resetjp_1974_;
}
v_resetjp_1974_:
{
lean_object* v___x_1977_; lean_object* v___x_1979_; 
v___x_1977_ = lean_alloc_ctor(11, 2, 0);
lean_ctor_set(v___x_1977_, 0, v_a_1969_);
lean_ctor_set(v___x_1977_, 1, v_a_1973_);
if (v_isShared_1976_ == 0)
{
lean_ctor_set(v___x_1975_, 0, v___x_1977_);
v___x_1979_ = v___x_1975_;
goto v_reusejp_1978_;
}
else
{
lean_object* v_reuseFailAlloc_1980_; 
v_reuseFailAlloc_1980_ = lean_alloc_ctor(1, 1, 0);
lean_ctor_set(v_reuseFailAlloc_1980_, 0, v___x_1977_);
v___x_1979_ = v_reuseFailAlloc_1980_;
goto v_reusejp_1978_;
}
v_reusejp_1978_:
{
return v___x_1979_;
}
}
}
}
}
}
}
}
else
{
lean_object* v___x_1982_; 
lean_del_object(v___x_1797_);
lean_dec(v_a_1765_);
v___x_1982_ = lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_requireNullField(v_x_1463_, v___x_1744_);
if (lean_obj_tag(v___x_1982_) == 0)
{
lean_object* v_a_1983_; lean_object* v___x_1985_; uint8_t v_isShared_1986_; uint8_t v_isSharedCheck_1990_; 
lean_dec(v_a_1785_);
v_a_1983_ = lean_ctor_get(v___x_1982_, 0);
v_isSharedCheck_1990_ = !lean_is_exclusive(v___x_1982_);
if (v_isSharedCheck_1990_ == 0)
{
v___x_1985_ = v___x_1982_;
v_isShared_1986_ = v_isSharedCheck_1990_;
goto v_resetjp_1984_;
}
else
{
lean_inc(v_a_1983_);
lean_dec(v___x_1982_);
v___x_1985_ = lean_box(0);
v_isShared_1986_ = v_isSharedCheck_1990_;
goto v_resetjp_1984_;
}
v_resetjp_1984_:
{
lean_object* v___x_1988_; 
if (v_isShared_1986_ == 0)
{
v___x_1988_ = v___x_1985_;
goto v_reusejp_1987_;
}
else
{
lean_object* v_reuseFailAlloc_1989_; 
v_reuseFailAlloc_1989_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v_reuseFailAlloc_1989_, 0, v_a_1983_);
v___x_1988_ = v_reuseFailAlloc_1989_;
goto v_reusejp_1987_;
}
v_reusejp_1987_:
{
return v___x_1988_;
}
}
}
else
{
lean_object* v___x_1991_; lean_object* v___x_1992_; uint8_t v___x_1993_; 
lean_dec_ref_known(v___x_1982_, 1);
v___x_1991_ = lean_array_get_size(v_a_1785_);
v___x_1992_ = lean_unsigned_to_nat(2u);
v___x_1993_ = lean_nat_dec_eq(v___x_1991_, v___x_1992_);
if (v___x_1993_ == 0)
{
lean_object* v___x_1994_; 
lean_dec(v_a_1785_);
v___x_1994_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__56));
return v___x_1994_;
}
else
{
lean_object* v___x_1995_; lean_object* v___x_1996_; lean_object* v___x_1997_; 
v___x_1995_ = lean_unsigned_to_nat(0u);
v___x_1996_ = lean_array_get(v___x_1464_, v_a_1785_, v___x_1995_);
lean_inc(v___x_1996_);
v___x_1997_ = lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_jsonStringField(v___x_1996_, v___x_1742_);
if (lean_obj_tag(v___x_1997_) == 0)
{
lean_object* v_a_1998_; lean_object* v___x_2000_; uint8_t v_isShared_2001_; uint8_t v_isSharedCheck_2005_; 
lean_dec(v___x_1996_);
lean_dec(v_a_1785_);
v_a_1998_ = lean_ctor_get(v___x_1997_, 0);
v_isSharedCheck_2005_ = !lean_is_exclusive(v___x_1997_);
if (v_isSharedCheck_2005_ == 0)
{
v___x_2000_ = v___x_1997_;
v_isShared_2001_ = v_isSharedCheck_2005_;
goto v_resetjp_1999_;
}
else
{
lean_inc(v_a_1998_);
lean_dec(v___x_1997_);
v___x_2000_ = lean_box(0);
v_isShared_2001_ = v_isSharedCheck_2005_;
goto v_resetjp_1999_;
}
v_resetjp_1999_:
{
lean_object* v___x_2003_; 
if (v_isShared_2001_ == 0)
{
v___x_2003_ = v___x_2000_;
goto v_reusejp_2002_;
}
else
{
lean_object* v_reuseFailAlloc_2004_; 
v_reuseFailAlloc_2004_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v_reuseFailAlloc_2004_, 0, v_a_1998_);
v___x_2003_ = v_reuseFailAlloc_2004_;
goto v_reusejp_2002_;
}
v_reusejp_2002_:
{
return v___x_2003_;
}
}
}
else
{
lean_object* v_a_2006_; lean_object* v___x_2007_; lean_object* v___x_2008_; lean_object* v___x_2009_; 
v_a_2006_ = lean_ctor_get(v___x_1997_, 0);
lean_inc(v_a_2006_);
lean_dec_ref_known(v___x_1997_, 1);
v___x_2007_ = lean_unsigned_to_nat(1u);
v___x_2008_ = lean_array_get(v___x_1464_, v_a_1785_, v___x_2007_);
lean_dec(v_a_1785_);
lean_inc(v___x_2008_);
v___x_2009_ = lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_jsonStringField(v___x_2008_, v___x_1742_);
if (lean_obj_tag(v___x_2009_) == 0)
{
lean_object* v_a_2010_; lean_object* v___x_2012_; uint8_t v_isShared_2013_; uint8_t v_isSharedCheck_2017_; 
lean_dec(v___x_2008_);
lean_dec(v_a_2006_);
lean_dec(v___x_1996_);
v_a_2010_ = lean_ctor_get(v___x_2009_, 0);
v_isSharedCheck_2017_ = !lean_is_exclusive(v___x_2009_);
if (v_isSharedCheck_2017_ == 0)
{
v___x_2012_ = v___x_2009_;
v_isShared_2013_ = v_isSharedCheck_2017_;
goto v_resetjp_2011_;
}
else
{
lean_inc(v_a_2010_);
lean_dec(v___x_2009_);
v___x_2012_ = lean_box(0);
v_isShared_2013_ = v_isSharedCheck_2017_;
goto v_resetjp_2011_;
}
v_resetjp_2011_:
{
lean_object* v___x_2015_; 
if (v_isShared_2013_ == 0)
{
v___x_2015_ = v___x_2012_;
goto v_reusejp_2014_;
}
else
{
lean_object* v_reuseFailAlloc_2016_; 
v_reuseFailAlloc_2016_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v_reuseFailAlloc_2016_, 0, v_a_2010_);
v___x_2015_ = v_reuseFailAlloc_2016_;
goto v_reusejp_2014_;
}
v_reusejp_2014_:
{
return v___x_2015_;
}
}
}
else
{
lean_object* v_a_2018_; uint8_t v___x_2019_; 
v_a_2018_ = lean_ctor_get(v___x_2009_, 0);
lean_inc(v_a_2018_);
lean_dec_ref_known(v___x_2009_, 1);
v___x_2019_ = lean_string_dec_eq(v_a_2006_, v_a_2018_);
lean_dec(v_a_2018_);
if (v___x_2019_ == 0)
{
lean_object* v___x_2020_; 
lean_dec(v___x_2008_);
lean_dec(v_a_2006_);
lean_dec(v___x_1996_);
v___x_2020_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__58));
return v___x_2020_;
}
else
{
lean_object* v___x_2021_; uint8_t v___x_2022_; 
v___x_2021_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__7));
v___x_2022_ = lean_string_dec_eq(v_a_2006_, v___x_2021_);
if (v___x_2022_ == 0)
{
uint8_t v___x_2023_; 
v___x_2023_ = lean_string_dec_eq(v_a_2006_, v___x_1799_);
lean_dec(v_a_2006_);
if (v___x_2023_ == 0)
{
lean_object* v___x_2024_; 
lean_dec(v___x_2008_);
lean_dec(v___x_1996_);
v___x_2024_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__60));
return v___x_2024_;
}
else
{
lean_object* v___x_2025_; 
v___x_2025_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm(v_x_1462_, v___x_1996_);
if (lean_obj_tag(v___x_2025_) == 0)
{
lean_dec(v___x_2008_);
return v___x_2025_;
}
else
{
lean_object* v_a_2026_; lean_object* v___x_2027_; 
v_a_2026_ = lean_ctor_get(v___x_2025_, 0);
lean_inc(v_a_2026_);
lean_dec_ref_known(v___x_2025_, 1);
v___x_2027_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm(v_x_1462_, v___x_2008_);
if (lean_obj_tag(v___x_2027_) == 0)
{
lean_dec(v_a_2026_);
return v___x_2027_;
}
else
{
lean_object* v_a_2028_; lean_object* v___x_2030_; uint8_t v_isShared_2031_; uint8_t v_isSharedCheck_2036_; 
v_a_2028_ = lean_ctor_get(v___x_2027_, 0);
v_isSharedCheck_2036_ = !lean_is_exclusive(v___x_2027_);
if (v_isSharedCheck_2036_ == 0)
{
v___x_2030_ = v___x_2027_;
v_isShared_2031_ = v_isSharedCheck_2036_;
goto v_resetjp_2029_;
}
else
{
lean_inc(v_a_2028_);
lean_dec(v___x_2027_);
v___x_2030_ = lean_box(0);
v_isShared_2031_ = v_isSharedCheck_2036_;
goto v_resetjp_2029_;
}
v_resetjp_2029_:
{
lean_object* v___x_2032_; lean_object* v___x_2034_; 
v___x_2032_ = lean_alloc_ctor(10, 2, 0);
lean_ctor_set(v___x_2032_, 0, v_a_2026_);
lean_ctor_set(v___x_2032_, 1, v_a_2028_);
if (v_isShared_2031_ == 0)
{
lean_ctor_set(v___x_2030_, 0, v___x_2032_);
v___x_2034_ = v___x_2030_;
goto v_reusejp_2033_;
}
else
{
lean_object* v_reuseFailAlloc_2035_; 
v_reuseFailAlloc_2035_ = lean_alloc_ctor(1, 1, 0);
lean_ctor_set(v_reuseFailAlloc_2035_, 0, v___x_2032_);
v___x_2034_ = v_reuseFailAlloc_2035_;
goto v_reusejp_2033_;
}
v_reusejp_2033_:
{
return v___x_2034_;
}
}
}
}
}
}
else
{
uint8_t v___x_2037_; lean_object* v___x_2038_; 
lean_dec(v_a_2006_);
v___x_2037_ = 0;
v___x_2038_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm(v___x_2037_, v___x_1996_);
if (lean_obj_tag(v___x_2038_) == 0)
{
lean_dec(v___x_2008_);
return v___x_2038_;
}
else
{
lean_object* v_a_2039_; lean_object* v___x_2040_; 
v_a_2039_ = lean_ctor_get(v___x_2038_, 0);
lean_inc(v_a_2039_);
lean_dec_ref_known(v___x_2038_, 1);
v___x_2040_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm(v___x_2037_, v___x_2008_);
if (lean_obj_tag(v___x_2040_) == 0)
{
lean_dec(v_a_2039_);
return v___x_2040_;
}
else
{
lean_object* v_a_2041_; lean_object* v___x_2043_; uint8_t v_isShared_2044_; uint8_t v_isSharedCheck_2049_; 
v_a_2041_ = lean_ctor_get(v___x_2040_, 0);
v_isSharedCheck_2049_ = !lean_is_exclusive(v___x_2040_);
if (v_isSharedCheck_2049_ == 0)
{
v___x_2043_ = v___x_2040_;
v_isShared_2044_ = v_isSharedCheck_2049_;
goto v_resetjp_2042_;
}
else
{
lean_inc(v_a_2041_);
lean_dec(v___x_2040_);
v___x_2043_ = lean_box(0);
v_isShared_2044_ = v_isSharedCheck_2049_;
goto v_resetjp_2042_;
}
v_resetjp_2042_:
{
lean_object* v___x_2045_; lean_object* v___x_2047_; 
v___x_2045_ = lean_alloc_ctor(9, 2, 0);
lean_ctor_set(v___x_2045_, 0, v_a_2039_);
lean_ctor_set(v___x_2045_, 1, v_a_2041_);
if (v_isShared_2044_ == 0)
{
lean_ctor_set(v___x_2043_, 0, v___x_2045_);
v___x_2047_ = v___x_2043_;
goto v_reusejp_2046_;
}
else
{
lean_object* v_reuseFailAlloc_2048_; 
v_reuseFailAlloc_2048_ = lean_alloc_ctor(1, 1, 0);
lean_ctor_set(v_reuseFailAlloc_2048_, 0, v___x_2045_);
v___x_2047_ = v_reuseFailAlloc_2048_;
goto v_reusejp_2046_;
}
v_reusejp_2046_:
{
return v___x_2047_;
}
}
}
}
}
}
}
}
}
}
}
}
else
{
lean_object* v___x_2050_; 
lean_del_object(v___x_1797_);
lean_dec(v_a_1765_);
v___x_2050_ = lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_requireNullField(v_x_1463_, v___x_1744_);
if (lean_obj_tag(v___x_2050_) == 0)
{
lean_object* v_a_2051_; lean_object* v___x_2053_; uint8_t v_isShared_2054_; uint8_t v_isSharedCheck_2058_; 
lean_dec(v_a_1785_);
v_a_2051_ = lean_ctor_get(v___x_2050_, 0);
v_isSharedCheck_2058_ = !lean_is_exclusive(v___x_2050_);
if (v_isSharedCheck_2058_ == 0)
{
v___x_2053_ = v___x_2050_;
v_isShared_2054_ = v_isSharedCheck_2058_;
goto v_resetjp_2052_;
}
else
{
lean_inc(v_a_2051_);
lean_dec(v___x_2050_);
v___x_2053_ = lean_box(0);
v_isShared_2054_ = v_isSharedCheck_2058_;
goto v_resetjp_2052_;
}
v_resetjp_2052_:
{
lean_object* v___x_2056_; 
if (v_isShared_2054_ == 0)
{
v___x_2056_ = v___x_2053_;
goto v_reusejp_2055_;
}
else
{
lean_object* v_reuseFailAlloc_2057_; 
v_reuseFailAlloc_2057_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v_reuseFailAlloc_2057_, 0, v_a_2051_);
v___x_2056_ = v_reuseFailAlloc_2057_;
goto v_reusejp_2055_;
}
v_reusejp_2055_:
{
return v___x_2056_;
}
}
}
else
{
lean_object* v___x_2059_; lean_object* v___x_2060_; uint8_t v___x_2061_; 
lean_dec_ref_known(v___x_2050_, 1);
v___x_2059_ = lean_array_get_size(v_a_1785_);
v___x_2060_ = lean_unsigned_to_nat(1u);
v___x_2061_ = lean_nat_dec_eq(v___x_2059_, v___x_2060_);
if (v___x_2061_ == 0)
{
lean_object* v___x_2062_; 
lean_dec(v_a_1785_);
v___x_2062_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__62));
return v___x_2062_;
}
else
{
lean_object* v___x_2063_; lean_object* v___x_2064_; lean_object* v___x_2065_; 
v___x_2063_ = lean_unsigned_to_nat(0u);
v___x_2064_ = lean_array_get(v___x_1464_, v_a_1785_, v___x_2063_);
lean_dec(v_a_1785_);
v___x_2065_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm(v_x_1462_, v___x_2064_);
if (lean_obj_tag(v___x_2065_) == 0)
{
return v___x_2065_;
}
else
{
lean_object* v_a_2066_; lean_object* v___x_2068_; uint8_t v_isShared_2069_; uint8_t v_isSharedCheck_2074_; 
v_a_2066_ = lean_ctor_get(v___x_2065_, 0);
v_isSharedCheck_2074_ = !lean_is_exclusive(v___x_2065_);
if (v_isSharedCheck_2074_ == 0)
{
v___x_2068_ = v___x_2065_;
v_isShared_2069_ = v_isSharedCheck_2074_;
goto v_resetjp_2067_;
}
else
{
lean_inc(v_a_2066_);
lean_dec(v___x_2065_);
v___x_2068_ = lean_box(0);
v_isShared_2069_ = v_isSharedCheck_2074_;
goto v_resetjp_2067_;
}
v_resetjp_2067_:
{
lean_object* v___x_2070_; lean_object* v___x_2072_; 
v___x_2070_ = lean_alloc_ctor(4, 1, 0);
lean_ctor_set(v___x_2070_, 0, v_a_2066_);
if (v_isShared_2069_ == 0)
{
lean_ctor_set(v___x_2068_, 0, v___x_2070_);
v___x_2072_ = v___x_2068_;
goto v_reusejp_2071_;
}
else
{
lean_object* v_reuseFailAlloc_2073_; 
v_reuseFailAlloc_2073_ = lean_alloc_ctor(1, 1, 0);
lean_ctor_set(v_reuseFailAlloc_2073_, 0, v___x_2070_);
v___x_2072_ = v_reuseFailAlloc_2073_;
goto v_reusejp_2071_;
}
v_reusejp_2071_:
{
return v___x_2072_;
}
}
}
}
}
}
}
else
{
lean_object* v___x_2075_; lean_object* v___x_2076_; uint8_t v___x_2077_; 
lean_del_object(v___x_1797_);
lean_dec(v_a_1765_);
lean_dec(v_x_1463_);
v___x_2075_ = lean_array_get_size(v_a_1785_);
lean_dec(v_a_1785_);
v___x_2076_ = lean_unsigned_to_nat(0u);
v___x_2077_ = lean_nat_dec_eq(v___x_2075_, v___x_2076_);
if (v___x_2077_ == 0)
{
lean_object* v___x_2078_; 
lean_dec(v_a_1795_);
v___x_2078_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__31));
return v___x_2078_;
}
else
{
lean_object* v___x_2079_; 
v___x_2079_ = l_Lean_Json_getStr_x3f(v_a_1795_);
if (lean_obj_tag(v___x_2079_) == 0)
{
lean_object* v_a_2080_; lean_object* v___x_2082_; uint8_t v_isShared_2083_; uint8_t v_isSharedCheck_2087_; 
v_a_2080_ = lean_ctor_get(v___x_2079_, 0);
v_isSharedCheck_2087_ = !lean_is_exclusive(v___x_2079_);
if (v_isSharedCheck_2087_ == 0)
{
v___x_2082_ = v___x_2079_;
v_isShared_2083_ = v_isSharedCheck_2087_;
goto v_resetjp_2081_;
}
else
{
lean_inc(v_a_2080_);
lean_dec(v___x_2079_);
v___x_2082_ = lean_box(0);
v_isShared_2083_ = v_isSharedCheck_2087_;
goto v_resetjp_2081_;
}
v_resetjp_2081_:
{
lean_object* v___x_2085_; 
if (v_isShared_2083_ == 0)
{
v___x_2085_ = v___x_2082_;
goto v_reusejp_2084_;
}
else
{
lean_object* v_reuseFailAlloc_2086_; 
v_reuseFailAlloc_2086_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v_reuseFailAlloc_2086_, 0, v_a_2080_);
v___x_2085_ = v_reuseFailAlloc_2086_;
goto v_reusejp_2084_;
}
v_reusejp_2084_:
{
return v___x_2085_;
}
}
}
else
{
lean_object* v_a_2088_; lean_object* v___x_2090_; uint8_t v_isShared_2091_; uint8_t v_isSharedCheck_2098_; 
v_a_2088_ = lean_ctor_get(v___x_2079_, 0);
v_isSharedCheck_2098_ = !lean_is_exclusive(v___x_2079_);
if (v_isSharedCheck_2098_ == 0)
{
v___x_2090_ = v___x_2079_;
v_isShared_2091_ = v_isSharedCheck_2098_;
goto v_resetjp_2089_;
}
else
{
lean_inc(v_a_2088_);
lean_dec(v___x_2079_);
v___x_2090_ = lean_box(0);
v_isShared_2091_ = v_isSharedCheck_2098_;
goto v_resetjp_2089_;
}
v_resetjp_2089_:
{
uint8_t v___x_2092_; 
lean_inc(v_a_2088_);
v___x_2092_ = lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_validIdentifier(v_a_2088_);
if (v___x_2092_ == 0)
{
lean_object* v___x_2093_; 
lean_del_object(v___x_2090_);
lean_dec(v_a_2088_);
v___x_2093_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__64));
return v___x_2093_;
}
else
{
lean_object* v___x_2094_; lean_object* v___x_2096_; 
v___x_2094_ = lean_alloc_ctor(3, 1, 0);
lean_ctor_set(v___x_2094_, 0, v_a_2088_);
if (v_isShared_2091_ == 0)
{
lean_ctor_set(v___x_2090_, 0, v___x_2094_);
v___x_2096_ = v___x_2090_;
goto v_reusejp_2095_;
}
else
{
lean_object* v_reuseFailAlloc_2097_; 
v_reuseFailAlloc_2097_ = lean_alloc_ctor(1, 1, 0);
lean_ctor_set(v_reuseFailAlloc_2097_, 0, v___x_2094_);
v___x_2096_ = v_reuseFailAlloc_2097_;
goto v_reusejp_2095_;
}
v_reusejp_2095_:
{
return v___x_2096_;
}
}
}
}
}
}
}
else
{
lean_object* v___x_2099_; lean_object* v___x_2100_; uint8_t v___x_2101_; 
lean_del_object(v___x_1797_);
lean_dec(v_a_1765_);
lean_dec(v_x_1463_);
v___x_2099_ = lean_array_get_size(v_a_1785_);
lean_dec(v_a_1785_);
v___x_2100_ = lean_unsigned_to_nat(0u);
v___x_2101_ = lean_nat_dec_eq(v___x_2099_, v___x_2100_);
if (v___x_2101_ == 0)
{
lean_object* v___x_2102_; 
lean_dec(v_a_1795_);
v___x_2102_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__66));
return v___x_2102_;
}
else
{
lean_object* v___x_2103_; 
v___x_2103_ = l_Lean_Json_getBool_x3f(v_a_1795_);
lean_dec(v_a_1795_);
if (lean_obj_tag(v___x_2103_) == 0)
{
lean_object* v_a_2104_; lean_object* v___x_2106_; uint8_t v_isShared_2107_; uint8_t v_isSharedCheck_2111_; 
v_a_2104_ = lean_ctor_get(v___x_2103_, 0);
v_isSharedCheck_2111_ = !lean_is_exclusive(v___x_2103_);
if (v_isSharedCheck_2111_ == 0)
{
v___x_2106_ = v___x_2103_;
v_isShared_2107_ = v_isSharedCheck_2111_;
goto v_resetjp_2105_;
}
else
{
lean_inc(v_a_2104_);
lean_dec(v___x_2103_);
v___x_2106_ = lean_box(0);
v_isShared_2107_ = v_isSharedCheck_2111_;
goto v_resetjp_2105_;
}
v_resetjp_2105_:
{
lean_object* v___x_2109_; 
if (v_isShared_2107_ == 0)
{
v___x_2109_ = v___x_2106_;
goto v_reusejp_2108_;
}
else
{
lean_object* v_reuseFailAlloc_2110_; 
v_reuseFailAlloc_2110_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v_reuseFailAlloc_2110_, 0, v_a_2104_);
v___x_2109_ = v_reuseFailAlloc_2110_;
goto v_reusejp_2108_;
}
v_reusejp_2108_:
{
return v___x_2109_;
}
}
}
else
{
lean_object* v_a_2112_; lean_object* v___x_2114_; uint8_t v_isShared_2115_; uint8_t v_isSharedCheck_2121_; 
v_a_2112_ = lean_ctor_get(v___x_2103_, 0);
v_isSharedCheck_2121_ = !lean_is_exclusive(v___x_2103_);
if (v_isSharedCheck_2121_ == 0)
{
v___x_2114_ = v___x_2103_;
v_isShared_2115_ = v_isSharedCheck_2121_;
goto v_resetjp_2113_;
}
else
{
lean_inc(v_a_2112_);
lean_dec(v___x_2103_);
v___x_2114_ = lean_box(0);
v_isShared_2115_ = v_isSharedCheck_2121_;
goto v_resetjp_2113_;
}
v_resetjp_2113_:
{
lean_object* v___x_2116_; uint8_t v___x_2117_; lean_object* v___x_2119_; 
v___x_2116_ = lean_alloc_ctor(1, 0, 1);
v___x_2117_ = lean_unbox(v_a_2112_);
lean_dec(v_a_2112_);
lean_ctor_set_uint8(v___x_2116_, 0, v___x_2117_);
if (v_isShared_2115_ == 0)
{
lean_ctor_set(v___x_2114_, 0, v___x_2116_);
v___x_2119_ = v___x_2114_;
goto v_reusejp_2118_;
}
else
{
lean_object* v_reuseFailAlloc_2120_; 
v_reuseFailAlloc_2120_ = lean_alloc_ctor(1, 1, 0);
lean_ctor_set(v_reuseFailAlloc_2120_, 0, v___x_2116_);
v___x_2119_ = v_reuseFailAlloc_2120_;
goto v_reusejp_2118_;
}
v_reusejp_2118_:
{
return v___x_2119_;
}
}
}
}
}
}
}
}
}
}
}
}
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_mapM_loop___at___00LLMLang_LogosBinding_decodeQueryTerm_spec__0(uint8_t v_x_2123_, lean_object* v_x_2124_, lean_object* v_x_2125_){
_start:
{
if (lean_obj_tag(v_x_2124_) == 0)
{
lean_object* v___x_2126_; lean_object* v___x_2127_; 
v___x_2126_ = l_List_reverse___redArg(v_x_2125_);
v___x_2127_ = lean_alloc_ctor(1, 1, 0);
lean_ctor_set(v___x_2127_, 0, v___x_2126_);
return v___x_2127_;
}
else
{
lean_object* v_head_2128_; lean_object* v_tail_2129_; lean_object* v___x_2131_; uint8_t v_isShared_2132_; uint8_t v_isSharedCheck_2147_; 
v_head_2128_ = lean_ctor_get(v_x_2124_, 0);
v_tail_2129_ = lean_ctor_get(v_x_2124_, 1);
v_isSharedCheck_2147_ = !lean_is_exclusive(v_x_2124_);
if (v_isSharedCheck_2147_ == 0)
{
v___x_2131_ = v_x_2124_;
v_isShared_2132_ = v_isSharedCheck_2147_;
goto v_resetjp_2130_;
}
else
{
lean_inc(v_tail_2129_);
lean_inc(v_head_2128_);
lean_dec(v_x_2124_);
v___x_2131_ = lean_box(0);
v_isShared_2132_ = v_isSharedCheck_2147_;
goto v_resetjp_2130_;
}
v_resetjp_2130_:
{
lean_object* v___x_2133_; 
v___x_2133_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm(v_x_2123_, v_head_2128_);
if (lean_obj_tag(v___x_2133_) == 0)
{
lean_object* v_a_2134_; lean_object* v___x_2136_; uint8_t v_isShared_2137_; uint8_t v_isSharedCheck_2141_; 
lean_del_object(v___x_2131_);
lean_dec(v_tail_2129_);
lean_dec(v_x_2125_);
v_a_2134_ = lean_ctor_get(v___x_2133_, 0);
v_isSharedCheck_2141_ = !lean_is_exclusive(v___x_2133_);
if (v_isSharedCheck_2141_ == 0)
{
v___x_2136_ = v___x_2133_;
v_isShared_2137_ = v_isSharedCheck_2141_;
goto v_resetjp_2135_;
}
else
{
lean_inc(v_a_2134_);
lean_dec(v___x_2133_);
v___x_2136_ = lean_box(0);
v_isShared_2137_ = v_isSharedCheck_2141_;
goto v_resetjp_2135_;
}
v_resetjp_2135_:
{
lean_object* v___x_2139_; 
if (v_isShared_2137_ == 0)
{
v___x_2139_ = v___x_2136_;
goto v_reusejp_2138_;
}
else
{
lean_object* v_reuseFailAlloc_2140_; 
v_reuseFailAlloc_2140_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v_reuseFailAlloc_2140_, 0, v_a_2134_);
v___x_2139_ = v_reuseFailAlloc_2140_;
goto v_reusejp_2138_;
}
v_reusejp_2138_:
{
return v___x_2139_;
}
}
}
else
{
lean_object* v_a_2142_; lean_object* v___x_2144_; 
v_a_2142_ = lean_ctor_get(v___x_2133_, 0);
lean_inc(v_a_2142_);
lean_dec_ref_known(v___x_2133_, 1);
if (v_isShared_2132_ == 0)
{
lean_ctor_set(v___x_2131_, 1, v_x_2125_);
lean_ctor_set(v___x_2131_, 0, v_a_2142_);
v___x_2144_ = v___x_2131_;
goto v_reusejp_2143_;
}
else
{
lean_object* v_reuseFailAlloc_2146_; 
v_reuseFailAlloc_2146_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v_reuseFailAlloc_2146_, 0, v_a_2142_);
lean_ctor_set(v_reuseFailAlloc_2146_, 1, v_x_2125_);
v___x_2144_ = v_reuseFailAlloc_2146_;
goto v_reusejp_2143_;
}
v_reusejp_2143_:
{
v_x_2124_ = v_tail_2129_;
v_x_2125_ = v___x_2144_;
goto _start;
}
}
}
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_mapM_loop___at___00LLMLang_LogosBinding_decodeQueryTerm_spec__0___boxed(lean_object* v_x_2148_, lean_object* v_x_2149_, lean_object* v_x_2150_){
_start:
{
uint8_t v_x_10816__boxed_2151_; lean_object* v_res_2152_; 
v_x_10816__boxed_2151_ = lean_unbox(v_x_2148_);
v_res_2152_ = lp_llmlangLogosBinding_List_mapM_loop___at___00LLMLang_LogosBinding_decodeQueryTerm_spec__0(v_x_10816__boxed_2151_, v_x_2149_, v_x_2150_);
return v_res_2152_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___boxed(lean_object* v_x_2153_, lean_object* v_x_2154_){
_start:
{
uint8_t v_x_10925__boxed_2155_; lean_object* v_res_2156_; 
v_x_10925__boxed_2155_ = lean_unbox(v_x_2153_);
v_res_2156_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm(v_x_10925__boxed_2155_, v_x_2154_);
return v_res_2156_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_decodeWireDeclaration(lean_object* v_value_2169_){
_start:
{
lean_object* v___x_2170_; lean_object* v___x_2171_; lean_object* v___x_2172_; lean_object* v___x_2173_; 
v___x_2170_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedDeclaration_repr___redArg___closed__1));
v___x_2171_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_LogosBinding_instReprExpectedDeclaration_repr___redArg___closed__10));
v___x_2172_ = ((lean_object*)(lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_decodeWireDeclaration___closed__1));
lean_inc(v_value_2169_);
v___x_2173_ = lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_requireExactFields(v_value_2169_, v___x_2172_);
if (lean_obj_tag(v___x_2173_) == 0)
{
lean_object* v_a_2174_; lean_object* v___x_2176_; uint8_t v_isShared_2177_; uint8_t v_isSharedCheck_2181_; 
lean_dec(v_value_2169_);
v_a_2174_ = lean_ctor_get(v___x_2173_, 0);
v_isSharedCheck_2181_ = !lean_is_exclusive(v___x_2173_);
if (v_isSharedCheck_2181_ == 0)
{
v___x_2176_ = v___x_2173_;
v_isShared_2177_ = v_isSharedCheck_2181_;
goto v_resetjp_2175_;
}
else
{
lean_inc(v_a_2174_);
lean_dec(v___x_2173_);
v___x_2176_ = lean_box(0);
v_isShared_2177_ = v_isSharedCheck_2181_;
goto v_resetjp_2175_;
}
v_resetjp_2175_:
{
lean_object* v___x_2179_; 
if (v_isShared_2177_ == 0)
{
v___x_2179_ = v___x_2176_;
goto v_reusejp_2178_;
}
else
{
lean_object* v_reuseFailAlloc_2180_; 
v_reuseFailAlloc_2180_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v_reuseFailAlloc_2180_, 0, v_a_2174_);
v___x_2179_ = v_reuseFailAlloc_2180_;
goto v_reusejp_2178_;
}
v_reusejp_2178_:
{
return v___x_2179_;
}
}
}
else
{
lean_object* v___x_2182_; 
lean_dec_ref_known(v___x_2173_, 1);
lean_inc(v_value_2169_);
v___x_2182_ = lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_jsonStringField(v_value_2169_, v___x_2170_);
if (lean_obj_tag(v___x_2182_) == 0)
{
lean_object* v_a_2183_; lean_object* v___x_2185_; uint8_t v_isShared_2186_; uint8_t v_isSharedCheck_2190_; 
lean_dec(v_value_2169_);
v_a_2183_ = lean_ctor_get(v___x_2182_, 0);
v_isSharedCheck_2190_ = !lean_is_exclusive(v___x_2182_);
if (v_isSharedCheck_2190_ == 0)
{
v___x_2185_ = v___x_2182_;
v_isShared_2186_ = v_isSharedCheck_2190_;
goto v_resetjp_2184_;
}
else
{
lean_inc(v_a_2183_);
lean_dec(v___x_2182_);
v___x_2185_ = lean_box(0);
v_isShared_2186_ = v_isSharedCheck_2190_;
goto v_resetjp_2184_;
}
v_resetjp_2184_:
{
lean_object* v___x_2188_; 
if (v_isShared_2186_ == 0)
{
v___x_2188_ = v___x_2185_;
goto v_reusejp_2187_;
}
else
{
lean_object* v_reuseFailAlloc_2189_; 
v_reuseFailAlloc_2189_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v_reuseFailAlloc_2189_, 0, v_a_2183_);
v___x_2188_ = v_reuseFailAlloc_2189_;
goto v_reusejp_2187_;
}
v_reusejp_2187_:
{
return v___x_2188_;
}
}
}
else
{
lean_object* v_a_2191_; lean_object* v___x_2192_; 
v_a_2191_ = lean_ctor_get(v___x_2182_, 0);
lean_inc(v_a_2191_);
lean_dec_ref_known(v___x_2182_, 1);
v___x_2192_ = lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_jsonStringField(v_value_2169_, v___x_2171_);
if (lean_obj_tag(v___x_2192_) == 0)
{
lean_object* v_a_2193_; lean_object* v___x_2195_; uint8_t v_isShared_2196_; uint8_t v_isSharedCheck_2200_; 
lean_dec(v_a_2191_);
v_a_2193_ = lean_ctor_get(v___x_2192_, 0);
v_isSharedCheck_2200_ = !lean_is_exclusive(v___x_2192_);
if (v_isSharedCheck_2200_ == 0)
{
v___x_2195_ = v___x_2192_;
v_isShared_2196_ = v_isSharedCheck_2200_;
goto v_resetjp_2194_;
}
else
{
lean_inc(v_a_2193_);
lean_dec(v___x_2192_);
v___x_2195_ = lean_box(0);
v_isShared_2196_ = v_isSharedCheck_2200_;
goto v_resetjp_2194_;
}
v_resetjp_2194_:
{
lean_object* v___x_2198_; 
if (v_isShared_2196_ == 0)
{
v___x_2198_ = v___x_2195_;
goto v_reusejp_2197_;
}
else
{
lean_object* v_reuseFailAlloc_2199_; 
v_reuseFailAlloc_2199_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v_reuseFailAlloc_2199_, 0, v_a_2193_);
v___x_2198_ = v_reuseFailAlloc_2199_;
goto v_reusejp_2197_;
}
v_reusejp_2197_:
{
return v___x_2198_;
}
}
}
else
{
lean_object* v_a_2201_; lean_object* v___x_2203_; uint8_t v_isShared_2204_; uint8_t v_isSharedCheck_2222_; 
v_a_2201_ = lean_ctor_get(v___x_2192_, 0);
v_isSharedCheck_2222_ = !lean_is_exclusive(v___x_2192_);
if (v_isSharedCheck_2222_ == 0)
{
v___x_2203_ = v___x_2192_;
v_isShared_2204_ = v_isSharedCheck_2222_;
goto v_resetjp_2202_;
}
else
{
lean_inc(v_a_2201_);
lean_dec(v___x_2192_);
v___x_2203_ = lean_box(0);
v_isShared_2204_ = v_isSharedCheck_2222_;
goto v_resetjp_2202_;
}
v_resetjp_2202_:
{
uint8_t v___x_2205_; 
lean_inc(v_a_2191_);
v___x_2205_ = lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_validIdentifier(v_a_2191_);
if (v___x_2205_ == 0)
{
lean_object* v___x_2206_; 
lean_del_object(v___x_2203_);
lean_dec(v_a_2201_);
lean_dec(v_a_2191_);
v___x_2206_ = ((lean_object*)(lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_decodeWireDeclaration___closed__3));
return v___x_2206_;
}
else
{
lean_object* v___x_2207_; uint8_t v___x_2208_; 
v___x_2207_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__7));
v___x_2208_ = lean_string_dec_eq(v_a_2201_, v___x_2207_);
if (v___x_2208_ == 0)
{
lean_object* v___x_2209_; uint8_t v___x_2210_; 
v___x_2209_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm___closed__36));
v___x_2210_ = lean_string_dec_eq(v_a_2201_, v___x_2209_);
lean_dec(v_a_2201_);
if (v___x_2210_ == 0)
{
lean_object* v___x_2211_; 
lean_del_object(v___x_2203_);
lean_dec(v_a_2191_);
v___x_2211_ = ((lean_object*)(lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_decodeWireDeclaration___closed__5));
return v___x_2211_;
}
else
{
uint8_t v___x_2212_; lean_object* v___x_2213_; lean_object* v___x_2215_; 
v___x_2212_ = 1;
v___x_2213_ = lean_alloc_ctor(0, 1, 1);
lean_ctor_set(v___x_2213_, 0, v_a_2191_);
lean_ctor_set_uint8(v___x_2213_, sizeof(void*)*1, v___x_2212_);
if (v_isShared_2204_ == 0)
{
lean_ctor_set(v___x_2203_, 0, v___x_2213_);
v___x_2215_ = v___x_2203_;
goto v_reusejp_2214_;
}
else
{
lean_object* v_reuseFailAlloc_2216_; 
v_reuseFailAlloc_2216_ = lean_alloc_ctor(1, 1, 0);
lean_ctor_set(v_reuseFailAlloc_2216_, 0, v___x_2213_);
v___x_2215_ = v_reuseFailAlloc_2216_;
goto v_reusejp_2214_;
}
v_reusejp_2214_:
{
return v___x_2215_;
}
}
}
else
{
uint8_t v___x_2217_; lean_object* v___x_2218_; lean_object* v___x_2220_; 
lean_dec(v_a_2201_);
v___x_2217_ = 0;
v___x_2218_ = lean_alloc_ctor(0, 1, 1);
lean_ctor_set(v___x_2218_, 0, v_a_2191_);
lean_ctor_set_uint8(v___x_2218_, sizeof(void*)*1, v___x_2217_);
if (v_isShared_2204_ == 0)
{
lean_ctor_set(v___x_2203_, 0, v___x_2218_);
v___x_2220_ = v___x_2203_;
goto v_reusejp_2219_;
}
else
{
lean_object* v_reuseFailAlloc_2221_; 
v_reuseFailAlloc_2221_ = lean_alloc_ctor(1, 1, 0);
lean_ctor_set(v_reuseFailAlloc_2221_, 0, v___x_2218_);
v___x_2220_ = v_reuseFailAlloc_2221_;
goto v_reusejp_2219_;
}
v_reusejp_2219_:
{
return v___x_2220_;
}
}
}
}
}
}
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_mapTR_loop___at___00LLMLang_LogosBinding_decodeCanonicalRelationalQuery_spec__1(lean_object* v_a_2223_, lean_object* v_a_2224_){
_start:
{
if (lean_obj_tag(v_a_2223_) == 0)
{
lean_object* v___x_2225_; 
v___x_2225_ = l_List_reverse___redArg(v_a_2224_);
return v___x_2225_;
}
else
{
lean_object* v_head_2226_; lean_object* v_tail_2227_; lean_object* v___x_2229_; uint8_t v_isShared_2230_; uint8_t v_isSharedCheck_2236_; 
v_head_2226_ = lean_ctor_get(v_a_2223_, 0);
v_tail_2227_ = lean_ctor_get(v_a_2223_, 1);
v_isSharedCheck_2236_ = !lean_is_exclusive(v_a_2223_);
if (v_isSharedCheck_2236_ == 0)
{
v___x_2229_ = v_a_2223_;
v_isShared_2230_ = v_isSharedCheck_2236_;
goto v_resetjp_2228_;
}
else
{
lean_inc(v_tail_2227_);
lean_inc(v_head_2226_);
lean_dec(v_a_2223_);
v___x_2229_ = lean_box(0);
v_isShared_2230_ = v_isSharedCheck_2236_;
goto v_resetjp_2228_;
}
v_resetjp_2228_:
{
lean_object* v_name_2231_; lean_object* v___x_2233_; 
v_name_2231_ = lean_ctor_get(v_head_2226_, 0);
lean_inc_ref(v_name_2231_);
lean_dec(v_head_2226_);
if (v_isShared_2230_ == 0)
{
lean_ctor_set(v___x_2229_, 1, v_a_2224_);
lean_ctor_set(v___x_2229_, 0, v_name_2231_);
v___x_2233_ = v___x_2229_;
goto v_reusejp_2232_;
}
else
{
lean_object* v_reuseFailAlloc_2235_; 
v_reuseFailAlloc_2235_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v_reuseFailAlloc_2235_, 0, v_name_2231_);
lean_ctor_set(v_reuseFailAlloc_2235_, 1, v_a_2224_);
v___x_2233_ = v_reuseFailAlloc_2235_;
goto v_reusejp_2232_;
}
v_reusejp_2232_:
{
v_a_2223_ = v_tail_2227_;
v_a_2224_ = v___x_2233_;
goto _start;
}
}
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_mapM_loop___at___00LLMLang_LogosBinding_decodeCanonicalRelationalQuery_spec__0(lean_object* v_x_2237_, lean_object* v_x_2238_){
_start:
{
if (lean_obj_tag(v_x_2237_) == 0)
{
lean_object* v___x_2239_; lean_object* v___x_2240_; 
v___x_2239_ = l_List_reverse___redArg(v_x_2238_);
v___x_2240_ = lean_alloc_ctor(1, 1, 0);
lean_ctor_set(v___x_2240_, 0, v___x_2239_);
return v___x_2240_;
}
else
{
lean_object* v_head_2241_; lean_object* v_tail_2242_; lean_object* v___x_2244_; uint8_t v_isShared_2245_; uint8_t v_isSharedCheck_2260_; 
v_head_2241_ = lean_ctor_get(v_x_2237_, 0);
v_tail_2242_ = lean_ctor_get(v_x_2237_, 1);
v_isSharedCheck_2260_ = !lean_is_exclusive(v_x_2237_);
if (v_isSharedCheck_2260_ == 0)
{
v___x_2244_ = v_x_2237_;
v_isShared_2245_ = v_isSharedCheck_2260_;
goto v_resetjp_2243_;
}
else
{
lean_inc(v_tail_2242_);
lean_inc(v_head_2241_);
lean_dec(v_x_2237_);
v___x_2244_ = lean_box(0);
v_isShared_2245_ = v_isSharedCheck_2260_;
goto v_resetjp_2243_;
}
v_resetjp_2243_:
{
lean_object* v___x_2246_; 
v___x_2246_ = lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_decodeWireDeclaration(v_head_2241_);
if (lean_obj_tag(v___x_2246_) == 0)
{
lean_object* v_a_2247_; lean_object* v___x_2249_; uint8_t v_isShared_2250_; uint8_t v_isSharedCheck_2254_; 
lean_del_object(v___x_2244_);
lean_dec(v_tail_2242_);
lean_dec(v_x_2238_);
v_a_2247_ = lean_ctor_get(v___x_2246_, 0);
v_isSharedCheck_2254_ = !lean_is_exclusive(v___x_2246_);
if (v_isSharedCheck_2254_ == 0)
{
v___x_2249_ = v___x_2246_;
v_isShared_2250_ = v_isSharedCheck_2254_;
goto v_resetjp_2248_;
}
else
{
lean_inc(v_a_2247_);
lean_dec(v___x_2246_);
v___x_2249_ = lean_box(0);
v_isShared_2250_ = v_isSharedCheck_2254_;
goto v_resetjp_2248_;
}
v_resetjp_2248_:
{
lean_object* v___x_2252_; 
if (v_isShared_2250_ == 0)
{
v___x_2252_ = v___x_2249_;
goto v_reusejp_2251_;
}
else
{
lean_object* v_reuseFailAlloc_2253_; 
v_reuseFailAlloc_2253_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v_reuseFailAlloc_2253_, 0, v_a_2247_);
v___x_2252_ = v_reuseFailAlloc_2253_;
goto v_reusejp_2251_;
}
v_reusejp_2251_:
{
return v___x_2252_;
}
}
}
else
{
lean_object* v_a_2255_; lean_object* v___x_2257_; 
v_a_2255_ = lean_ctor_get(v___x_2246_, 0);
lean_inc(v_a_2255_);
lean_dec_ref_known(v___x_2246_, 1);
if (v_isShared_2245_ == 0)
{
lean_ctor_set(v___x_2244_, 1, v_x_2238_);
lean_ctor_set(v___x_2244_, 0, v_a_2255_);
v___x_2257_ = v___x_2244_;
goto v_reusejp_2256_;
}
else
{
lean_object* v_reuseFailAlloc_2259_; 
v_reuseFailAlloc_2259_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v_reuseFailAlloc_2259_, 0, v_a_2255_);
lean_ctor_set(v_reuseFailAlloc_2259_, 1, v_x_2238_);
v___x_2257_ = v_reuseFailAlloc_2259_;
goto v_reusejp_2256_;
}
v_reusejp_2256_:
{
v_x_2237_ = v_tail_2242_;
v_x_2238_ = v___x_2257_;
goto _start;
}
}
}
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeCanonicalRelationalQuery(lean_object* v_source_2309_){
_start:
{
lean_object* v___x_2312_; 
v___x_2312_ = l_Lean_Json_parse(v_source_2309_);
if (lean_obj_tag(v___x_2312_) == 0)
{
lean_object* v_a_2313_; lean_object* v___x_2315_; uint8_t v_isShared_2316_; uint8_t v_isSharedCheck_2320_; 
v_a_2313_ = lean_ctor_get(v___x_2312_, 0);
v_isSharedCheck_2320_ = !lean_is_exclusive(v___x_2312_);
if (v_isSharedCheck_2320_ == 0)
{
v___x_2315_ = v___x_2312_;
v_isShared_2316_ = v_isSharedCheck_2320_;
goto v_resetjp_2314_;
}
else
{
lean_inc(v_a_2313_);
lean_dec(v___x_2312_);
v___x_2315_ = lean_box(0);
v_isShared_2316_ = v_isSharedCheck_2320_;
goto v_resetjp_2314_;
}
v_resetjp_2314_:
{
lean_object* v___x_2318_; 
if (v_isShared_2316_ == 0)
{
v___x_2318_ = v___x_2315_;
goto v_reusejp_2317_;
}
else
{
lean_object* v_reuseFailAlloc_2319_; 
v_reuseFailAlloc_2319_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v_reuseFailAlloc_2319_, 0, v_a_2313_);
v___x_2318_ = v_reuseFailAlloc_2319_;
goto v_reusejp_2317_;
}
v_reusejp_2317_:
{
return v___x_2318_;
}
}
}
else
{
lean_object* v_a_2321_; lean_object* v___x_2322_; lean_object* v___x_2323_; lean_object* v___x_2324_; lean_object* v___x_2325_; lean_object* v___x_2326_; lean_object* v___x_2327_; lean_object* v___x_2328_; lean_object* v___x_2329_; lean_object* v___x_2330_; lean_object* v___x_2331_; lean_object* v___x_2332_; 
v_a_2321_ = lean_ctor_get(v___x_2312_, 0);
lean_inc_n(v_a_2321_, 2);
lean_dec_ref_known(v___x_2312_, 1);
v___x_2322_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeCanonicalRelationalQuery___closed__2));
v___x_2323_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeCanonicalRelationalQuery___closed__3));
v___x_2324_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeCanonicalRelationalQuery___closed__4));
v___x_2325_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeCanonicalRelationalQuery___closed__5));
v___x_2326_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeCanonicalRelationalQuery___closed__6));
v___x_2327_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeCanonicalRelationalQuery___closed__7));
v___x_2328_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeCanonicalRelationalQuery___closed__8));
v___x_2329_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeCanonicalRelationalQuery___closed__9));
v___x_2330_ = lean_box(0);
v___x_2331_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeCanonicalRelationalQuery___closed__17));
v___x_2332_ = lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_requireExactFields(v_a_2321_, v___x_2331_);
if (lean_obj_tag(v___x_2332_) == 0)
{
lean_object* v_a_2333_; lean_object* v___x_2335_; uint8_t v_isShared_2336_; uint8_t v_isSharedCheck_2340_; 
lean_dec(v_a_2321_);
v_a_2333_ = lean_ctor_get(v___x_2332_, 0);
v_isSharedCheck_2340_ = !lean_is_exclusive(v___x_2332_);
if (v_isSharedCheck_2340_ == 0)
{
v___x_2335_ = v___x_2332_;
v_isShared_2336_ = v_isSharedCheck_2340_;
goto v_resetjp_2334_;
}
else
{
lean_inc(v_a_2333_);
lean_dec(v___x_2332_);
v___x_2335_ = lean_box(0);
v_isShared_2336_ = v_isSharedCheck_2340_;
goto v_resetjp_2334_;
}
v_resetjp_2334_:
{
lean_object* v___x_2338_; 
if (v_isShared_2336_ == 0)
{
v___x_2338_ = v___x_2335_;
goto v_reusejp_2337_;
}
else
{
lean_object* v_reuseFailAlloc_2339_; 
v_reuseFailAlloc_2339_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v_reuseFailAlloc_2339_, 0, v_a_2333_);
v___x_2338_ = v_reuseFailAlloc_2339_;
goto v_reusejp_2337_;
}
v_reusejp_2337_:
{
return v___x_2338_;
}
}
}
else
{
lean_object* v___x_2341_; 
lean_dec_ref_known(v___x_2332_, 1);
lean_inc(v_a_2321_);
v___x_2341_ = lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_jsonStringField(v_a_2321_, v___x_2322_);
if (lean_obj_tag(v___x_2341_) == 0)
{
lean_object* v_a_2342_; lean_object* v___x_2344_; uint8_t v_isShared_2345_; uint8_t v_isSharedCheck_2349_; 
lean_dec(v_a_2321_);
v_a_2342_ = lean_ctor_get(v___x_2341_, 0);
v_isSharedCheck_2349_ = !lean_is_exclusive(v___x_2341_);
if (v_isSharedCheck_2349_ == 0)
{
v___x_2344_ = v___x_2341_;
v_isShared_2345_ = v_isSharedCheck_2349_;
goto v_resetjp_2343_;
}
else
{
lean_inc(v_a_2342_);
lean_dec(v___x_2341_);
v___x_2344_ = lean_box(0);
v_isShared_2345_ = v_isSharedCheck_2349_;
goto v_resetjp_2343_;
}
v_resetjp_2343_:
{
lean_object* v___x_2347_; 
if (v_isShared_2345_ == 0)
{
v___x_2347_ = v___x_2344_;
goto v_reusejp_2346_;
}
else
{
lean_object* v_reuseFailAlloc_2348_; 
v_reuseFailAlloc_2348_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v_reuseFailAlloc_2348_, 0, v_a_2342_);
v___x_2347_ = v_reuseFailAlloc_2348_;
goto v_reusejp_2346_;
}
v_reusejp_2346_:
{
return v___x_2347_;
}
}
}
else
{
lean_object* v_a_2350_; lean_object* v___x_2351_; uint8_t v___x_2352_; 
v_a_2350_ = lean_ctor_get(v___x_2341_, 0);
lean_inc(v_a_2350_);
lean_dec_ref_known(v___x_2341_, 1);
v___x_2351_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeCanonicalRelationalQuery___closed__18));
v___x_2352_ = lean_string_dec_eq(v_a_2350_, v___x_2351_);
lean_dec(v_a_2350_);
if (v___x_2352_ == 0)
{
lean_object* v___x_2353_; 
lean_dec(v_a_2321_);
v___x_2353_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeCanonicalRelationalQuery___closed__20));
return v___x_2353_;
}
else
{
lean_object* v___x_2354_; 
lean_inc(v_a_2321_);
v___x_2354_ = lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_jsonStringField(v_a_2321_, v___x_2323_);
if (lean_obj_tag(v___x_2354_) == 0)
{
lean_object* v_a_2355_; lean_object* v___x_2357_; uint8_t v_isShared_2358_; uint8_t v_isSharedCheck_2362_; 
lean_dec(v_a_2321_);
v_a_2355_ = lean_ctor_get(v___x_2354_, 0);
v_isSharedCheck_2362_ = !lean_is_exclusive(v___x_2354_);
if (v_isSharedCheck_2362_ == 0)
{
v___x_2357_ = v___x_2354_;
v_isShared_2358_ = v_isSharedCheck_2362_;
goto v_resetjp_2356_;
}
else
{
lean_inc(v_a_2355_);
lean_dec(v___x_2354_);
v___x_2357_ = lean_box(0);
v_isShared_2358_ = v_isSharedCheck_2362_;
goto v_resetjp_2356_;
}
v_resetjp_2356_:
{
lean_object* v___x_2360_; 
if (v_isShared_2358_ == 0)
{
v___x_2360_ = v___x_2357_;
goto v_reusejp_2359_;
}
else
{
lean_object* v_reuseFailAlloc_2361_; 
v_reuseFailAlloc_2361_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v_reuseFailAlloc_2361_, 0, v_a_2355_);
v___x_2360_ = v_reuseFailAlloc_2361_;
goto v_reusejp_2359_;
}
v_reusejp_2359_:
{
return v___x_2360_;
}
}
}
else
{
lean_object* v_a_2363_; lean_object* v___x_2364_; 
v_a_2363_ = lean_ctor_get(v___x_2354_, 0);
lean_inc(v_a_2363_);
lean_dec_ref_known(v___x_2354_, 1);
lean_inc(v_a_2321_);
v___x_2364_ = lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_jsonStringField(v_a_2321_, v___x_2324_);
if (lean_obj_tag(v___x_2364_) == 0)
{
lean_object* v_a_2365_; lean_object* v___x_2367_; uint8_t v_isShared_2368_; uint8_t v_isSharedCheck_2372_; 
lean_dec(v_a_2363_);
lean_dec(v_a_2321_);
v_a_2365_ = lean_ctor_get(v___x_2364_, 0);
v_isSharedCheck_2372_ = !lean_is_exclusive(v___x_2364_);
if (v_isSharedCheck_2372_ == 0)
{
v___x_2367_ = v___x_2364_;
v_isShared_2368_ = v_isSharedCheck_2372_;
goto v_resetjp_2366_;
}
else
{
lean_inc(v_a_2365_);
lean_dec(v___x_2364_);
v___x_2367_ = lean_box(0);
v_isShared_2368_ = v_isSharedCheck_2372_;
goto v_resetjp_2366_;
}
v_resetjp_2366_:
{
lean_object* v___x_2370_; 
if (v_isShared_2368_ == 0)
{
v___x_2370_ = v___x_2367_;
goto v_reusejp_2369_;
}
else
{
lean_object* v_reuseFailAlloc_2371_; 
v_reuseFailAlloc_2371_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v_reuseFailAlloc_2371_, 0, v_a_2365_);
v___x_2370_ = v_reuseFailAlloc_2371_;
goto v_reusejp_2369_;
}
v_reusejp_2369_:
{
return v___x_2370_;
}
}
}
else
{
lean_object* v_a_2373_; lean_object* v___x_2374_; 
v_a_2373_ = lean_ctor_get(v___x_2364_, 0);
lean_inc(v_a_2373_);
lean_dec_ref_known(v___x_2364_, 1);
lean_inc(v_a_2321_);
v___x_2374_ = lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_jsonStringField(v_a_2321_, v___x_2325_);
if (lean_obj_tag(v___x_2374_) == 0)
{
lean_object* v_a_2375_; lean_object* v___x_2377_; uint8_t v_isShared_2378_; uint8_t v_isSharedCheck_2382_; 
lean_dec(v_a_2373_);
lean_dec(v_a_2363_);
lean_dec(v_a_2321_);
v_a_2375_ = lean_ctor_get(v___x_2374_, 0);
v_isSharedCheck_2382_ = !lean_is_exclusive(v___x_2374_);
if (v_isSharedCheck_2382_ == 0)
{
v___x_2377_ = v___x_2374_;
v_isShared_2378_ = v_isSharedCheck_2382_;
goto v_resetjp_2376_;
}
else
{
lean_inc(v_a_2375_);
lean_dec(v___x_2374_);
v___x_2377_ = lean_box(0);
v_isShared_2378_ = v_isSharedCheck_2382_;
goto v_resetjp_2376_;
}
v_resetjp_2376_:
{
lean_object* v___x_2380_; 
if (v_isShared_2378_ == 0)
{
v___x_2380_ = v___x_2377_;
goto v_reusejp_2379_;
}
else
{
lean_object* v_reuseFailAlloc_2381_; 
v_reuseFailAlloc_2381_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v_reuseFailAlloc_2381_, 0, v_a_2375_);
v___x_2380_ = v_reuseFailAlloc_2381_;
goto v_reusejp_2379_;
}
v_reusejp_2379_:
{
return v___x_2380_;
}
}
}
else
{
lean_object* v_a_2383_; lean_object* v___x_2384_; 
v_a_2383_ = lean_ctor_get(v___x_2374_, 0);
lean_inc(v_a_2383_);
lean_dec_ref_known(v___x_2374_, 1);
lean_inc(v_a_2321_);
v___x_2384_ = lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_jsonStringField(v_a_2321_, v___x_2329_);
if (lean_obj_tag(v___x_2384_) == 0)
{
lean_object* v_a_2385_; lean_object* v___x_2387_; uint8_t v_isShared_2388_; uint8_t v_isSharedCheck_2392_; 
lean_dec(v_a_2383_);
lean_dec(v_a_2373_);
lean_dec(v_a_2363_);
lean_dec(v_a_2321_);
v_a_2385_ = lean_ctor_get(v___x_2384_, 0);
v_isSharedCheck_2392_ = !lean_is_exclusive(v___x_2384_);
if (v_isSharedCheck_2392_ == 0)
{
v___x_2387_ = v___x_2384_;
v_isShared_2388_ = v_isSharedCheck_2392_;
goto v_resetjp_2386_;
}
else
{
lean_inc(v_a_2385_);
lean_dec(v___x_2384_);
v___x_2387_ = lean_box(0);
v_isShared_2388_ = v_isSharedCheck_2392_;
goto v_resetjp_2386_;
}
v_resetjp_2386_:
{
lean_object* v___x_2390_; 
if (v_isShared_2388_ == 0)
{
v___x_2390_ = v___x_2387_;
goto v_reusejp_2389_;
}
else
{
lean_object* v_reuseFailAlloc_2391_; 
v_reuseFailAlloc_2391_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v_reuseFailAlloc_2391_, 0, v_a_2385_);
v___x_2390_ = v_reuseFailAlloc_2391_;
goto v_reusejp_2389_;
}
v_reusejp_2389_:
{
return v___x_2390_;
}
}
}
else
{
lean_object* v_a_2393_; uint8_t v___x_2394_; 
v_a_2393_ = lean_ctor_get(v___x_2384_, 0);
lean_inc(v_a_2393_);
lean_dec_ref_known(v___x_2384_, 1);
lean_inc(v_a_2363_);
v___x_2394_ = lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_validIdentifier(v_a_2363_);
if (v___x_2394_ == 0)
{
lean_object* v___x_2395_; 
lean_dec(v_a_2393_);
lean_dec(v_a_2383_);
lean_dec(v_a_2373_);
lean_dec(v_a_2363_);
lean_dec(v_a_2321_);
v___x_2395_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeCanonicalRelationalQuery___closed__22));
return v___x_2395_;
}
else
{
uint8_t v___x_2396_; 
lean_inc(v_a_2373_);
v___x_2396_ = lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_validIdentifier(v_a_2373_);
if (v___x_2396_ == 0)
{
lean_dec(v_a_2393_);
lean_dec(v_a_2383_);
lean_dec(v_a_2373_);
lean_dec(v_a_2363_);
lean_dec(v_a_2321_);
goto v___jp_2310_;
}
else
{
uint8_t v___x_2397_; 
lean_inc(v_a_2383_);
v___x_2397_ = lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_validIdentifier(v_a_2383_);
if (v___x_2397_ == 0)
{
lean_dec(v_a_2393_);
lean_dec(v_a_2383_);
lean_dec(v_a_2373_);
lean_dec(v_a_2363_);
lean_dec(v_a_2321_);
goto v___jp_2310_;
}
else
{
uint8_t v___x_2398_; 
v___x_2398_ = lean_string_dec_eq(v_a_2373_, v_a_2383_);
if (v___x_2398_ == 0)
{
lean_object* v___x_2399_; lean_object* v___x_2400_; uint8_t v___x_2401_; 
v___x_2399_ = lean_string_utf8_byte_size(v_a_2393_);
v___x_2400_ = lean_unsigned_to_nat(0u);
v___x_2401_ = lean_nat_dec_eq(v___x_2399_, v___x_2400_);
if (v___x_2401_ == 0)
{
lean_object* v___x_2402_; 
lean_inc(v_a_2321_);
v___x_2402_ = lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_jsonArrayField(v_a_2321_, v___x_2326_);
if (lean_obj_tag(v___x_2402_) == 0)
{
lean_object* v_a_2403_; lean_object* v___x_2405_; uint8_t v_isShared_2406_; uint8_t v_isSharedCheck_2410_; 
lean_dec(v_a_2393_);
lean_dec(v_a_2383_);
lean_dec(v_a_2373_);
lean_dec(v_a_2363_);
lean_dec(v_a_2321_);
v_a_2403_ = lean_ctor_get(v___x_2402_, 0);
v_isSharedCheck_2410_ = !lean_is_exclusive(v___x_2402_);
if (v_isSharedCheck_2410_ == 0)
{
v___x_2405_ = v___x_2402_;
v_isShared_2406_ = v_isSharedCheck_2410_;
goto v_resetjp_2404_;
}
else
{
lean_inc(v_a_2403_);
lean_dec(v___x_2402_);
v___x_2405_ = lean_box(0);
v_isShared_2406_ = v_isSharedCheck_2410_;
goto v_resetjp_2404_;
}
v_resetjp_2404_:
{
lean_object* v___x_2408_; 
if (v_isShared_2406_ == 0)
{
v___x_2408_ = v___x_2405_;
goto v_reusejp_2407_;
}
else
{
lean_object* v_reuseFailAlloc_2409_; 
v_reuseFailAlloc_2409_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v_reuseFailAlloc_2409_, 0, v_a_2403_);
v___x_2408_ = v_reuseFailAlloc_2409_;
goto v_reusejp_2407_;
}
v_reusejp_2407_:
{
return v___x_2408_;
}
}
}
else
{
lean_object* v_a_2411_; lean_object* v___x_2412_; lean_object* v___x_2413_; 
v_a_2411_ = lean_ctor_get(v___x_2402_, 0);
lean_inc(v_a_2411_);
lean_dec_ref_known(v___x_2402_, 1);
v___x_2412_ = lean_array_to_list(v_a_2411_);
v___x_2413_ = lp_llmlangLogosBinding_List_mapM_loop___at___00LLMLang_LogosBinding_decodeCanonicalRelationalQuery_spec__0(v___x_2412_, v___x_2330_);
if (lean_obj_tag(v___x_2413_) == 0)
{
lean_object* v_a_2414_; lean_object* v___x_2416_; uint8_t v_isShared_2417_; uint8_t v_isSharedCheck_2421_; 
lean_dec(v_a_2393_);
lean_dec(v_a_2383_);
lean_dec(v_a_2373_);
lean_dec(v_a_2363_);
lean_dec(v_a_2321_);
v_a_2414_ = lean_ctor_get(v___x_2413_, 0);
v_isSharedCheck_2421_ = !lean_is_exclusive(v___x_2413_);
if (v_isSharedCheck_2421_ == 0)
{
v___x_2416_ = v___x_2413_;
v_isShared_2417_ = v_isSharedCheck_2421_;
goto v_resetjp_2415_;
}
else
{
lean_inc(v_a_2414_);
lean_dec(v___x_2413_);
v___x_2416_ = lean_box(0);
v_isShared_2417_ = v_isSharedCheck_2421_;
goto v_resetjp_2415_;
}
v_resetjp_2415_:
{
lean_object* v___x_2419_; 
if (v_isShared_2417_ == 0)
{
v___x_2419_ = v___x_2416_;
goto v_reusejp_2418_;
}
else
{
lean_object* v_reuseFailAlloc_2420_; 
v_reuseFailAlloc_2420_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v_reuseFailAlloc_2420_, 0, v_a_2414_);
v___x_2419_ = v_reuseFailAlloc_2420_;
goto v_reusejp_2418_;
}
v_reusejp_2418_:
{
return v___x_2419_;
}
}
}
else
{
lean_object* v_a_2422_; lean_object* v___x_2423_; lean_object* v___x_2424_; lean_object* v___x_2425_; lean_object* v___x_2426_; uint8_t v___x_2427_; 
v_a_2422_ = lean_ctor_get(v___x_2413_, 0);
lean_inc_n(v_a_2422_, 2);
lean_dec_ref_known(v___x_2413_, 1);
v___x_2423_ = lp_llmlangLogosBinding_List_mapTR_loop___at___00LLMLang_LogosBinding_decodeCanonicalRelationalQuery_spec__1(v_a_2422_, v___x_2330_);
lean_inc(v___x_2423_);
v___x_2424_ = lp_Cpc_List_eraseDups___at___00Logos_Parser_parseDatatypeBody_spec__1(v___x_2423_);
v___x_2425_ = l_List_lengthTR___redArg(v___x_2424_);
lean_dec(v___x_2424_);
v___x_2426_ = l_List_lengthTR___redArg(v___x_2423_);
lean_dec(v___x_2423_);
v___x_2427_ = lean_nat_dec_eq(v___x_2425_, v___x_2426_);
lean_dec(v___x_2426_);
lean_dec(v___x_2425_);
if (v___x_2427_ == 0)
{
lean_object* v___x_2428_; 
lean_dec(v_a_2422_);
lean_dec(v_a_2393_);
lean_dec(v_a_2383_);
lean_dec(v_a_2373_);
lean_dec(v_a_2363_);
lean_dec(v_a_2321_);
v___x_2428_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeCanonicalRelationalQuery___closed__24));
return v___x_2428_;
}
else
{
lean_object* v___x_2429_; 
lean_inc(v_a_2321_);
v___x_2429_ = l_Lean_Json_getObjVal_x3f(v_a_2321_, v___x_2327_);
if (lean_obj_tag(v___x_2429_) == 0)
{
lean_object* v_a_2430_; lean_object* v___x_2432_; uint8_t v_isShared_2433_; uint8_t v_isSharedCheck_2437_; 
lean_dec(v_a_2422_);
lean_dec(v_a_2393_);
lean_dec(v_a_2383_);
lean_dec(v_a_2373_);
lean_dec(v_a_2363_);
lean_dec(v_a_2321_);
v_a_2430_ = lean_ctor_get(v___x_2429_, 0);
v_isSharedCheck_2437_ = !lean_is_exclusive(v___x_2429_);
if (v_isSharedCheck_2437_ == 0)
{
v___x_2432_ = v___x_2429_;
v_isShared_2433_ = v_isSharedCheck_2437_;
goto v_resetjp_2431_;
}
else
{
lean_inc(v_a_2430_);
lean_dec(v___x_2429_);
v___x_2432_ = lean_box(0);
v_isShared_2433_ = v_isSharedCheck_2437_;
goto v_resetjp_2431_;
}
v_resetjp_2431_:
{
lean_object* v___x_2435_; 
if (v_isShared_2433_ == 0)
{
v___x_2435_ = v___x_2432_;
goto v_reusejp_2434_;
}
else
{
lean_object* v_reuseFailAlloc_2436_; 
v_reuseFailAlloc_2436_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v_reuseFailAlloc_2436_, 0, v_a_2430_);
v___x_2435_ = v_reuseFailAlloc_2436_;
goto v_reusejp_2434_;
}
v_reusejp_2434_:
{
return v___x_2435_;
}
}
}
else
{
lean_object* v_a_2438_; uint8_t v___x_2439_; lean_object* v___x_2440_; 
v_a_2438_ = lean_ctor_get(v___x_2429_, 0);
lean_inc(v_a_2438_);
lean_dec_ref_known(v___x_2429_, 1);
v___x_2439_ = 1;
v___x_2440_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm(v___x_2439_, v_a_2438_);
if (lean_obj_tag(v___x_2440_) == 0)
{
lean_object* v_a_2441_; lean_object* v___x_2443_; uint8_t v_isShared_2444_; uint8_t v_isSharedCheck_2448_; 
lean_dec(v_a_2422_);
lean_dec(v_a_2393_);
lean_dec(v_a_2383_);
lean_dec(v_a_2373_);
lean_dec(v_a_2363_);
lean_dec(v_a_2321_);
v_a_2441_ = lean_ctor_get(v___x_2440_, 0);
v_isSharedCheck_2448_ = !lean_is_exclusive(v___x_2440_);
if (v_isSharedCheck_2448_ == 0)
{
v___x_2443_ = v___x_2440_;
v_isShared_2444_ = v_isSharedCheck_2448_;
goto v_resetjp_2442_;
}
else
{
lean_inc(v_a_2441_);
lean_dec(v___x_2440_);
v___x_2443_ = lean_box(0);
v_isShared_2444_ = v_isSharedCheck_2448_;
goto v_resetjp_2442_;
}
v_resetjp_2442_:
{
lean_object* v___x_2446_; 
if (v_isShared_2444_ == 0)
{
v___x_2446_ = v___x_2443_;
goto v_reusejp_2445_;
}
else
{
lean_object* v_reuseFailAlloc_2447_; 
v_reuseFailAlloc_2447_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v_reuseFailAlloc_2447_, 0, v_a_2441_);
v___x_2446_ = v_reuseFailAlloc_2447_;
goto v_reusejp_2445_;
}
v_reusejp_2445_:
{
return v___x_2446_;
}
}
}
else
{
lean_object* v_a_2449_; lean_object* v___x_2450_; 
v_a_2449_ = lean_ctor_get(v___x_2440_, 0);
lean_inc(v_a_2449_);
lean_dec_ref_known(v___x_2440_, 1);
v___x_2450_ = l_Lean_Json_getObjVal_x3f(v_a_2321_, v___x_2328_);
if (lean_obj_tag(v___x_2450_) == 0)
{
lean_object* v_a_2451_; lean_object* v___x_2453_; uint8_t v_isShared_2454_; uint8_t v_isSharedCheck_2458_; 
lean_dec(v_a_2449_);
lean_dec(v_a_2422_);
lean_dec(v_a_2393_);
lean_dec(v_a_2383_);
lean_dec(v_a_2373_);
lean_dec(v_a_2363_);
v_a_2451_ = lean_ctor_get(v___x_2450_, 0);
v_isSharedCheck_2458_ = !lean_is_exclusive(v___x_2450_);
if (v_isSharedCheck_2458_ == 0)
{
v___x_2453_ = v___x_2450_;
v_isShared_2454_ = v_isSharedCheck_2458_;
goto v_resetjp_2452_;
}
else
{
lean_inc(v_a_2451_);
lean_dec(v___x_2450_);
v___x_2453_ = lean_box(0);
v_isShared_2454_ = v_isSharedCheck_2458_;
goto v_resetjp_2452_;
}
v_resetjp_2452_:
{
lean_object* v___x_2456_; 
if (v_isShared_2454_ == 0)
{
v___x_2456_ = v___x_2453_;
goto v_reusejp_2455_;
}
else
{
lean_object* v_reuseFailAlloc_2457_; 
v_reuseFailAlloc_2457_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v_reuseFailAlloc_2457_, 0, v_a_2451_);
v___x_2456_ = v_reuseFailAlloc_2457_;
goto v_reusejp_2455_;
}
v_reusejp_2455_:
{
return v___x_2456_;
}
}
}
else
{
lean_object* v_a_2459_; lean_object* v___x_2460_; 
v_a_2459_ = lean_ctor_get(v___x_2450_, 0);
lean_inc(v_a_2459_);
lean_dec_ref_known(v___x_2450_, 1);
v___x_2460_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeQueryTerm(v___x_2439_, v_a_2459_);
if (lean_obj_tag(v___x_2460_) == 0)
{
lean_object* v_a_2461_; lean_object* v___x_2463_; uint8_t v_isShared_2464_; uint8_t v_isSharedCheck_2468_; 
lean_dec(v_a_2449_);
lean_dec(v_a_2422_);
lean_dec(v_a_2393_);
lean_dec(v_a_2383_);
lean_dec(v_a_2373_);
lean_dec(v_a_2363_);
v_a_2461_ = lean_ctor_get(v___x_2460_, 0);
v_isSharedCheck_2468_ = !lean_is_exclusive(v___x_2460_);
if (v_isSharedCheck_2468_ == 0)
{
v___x_2463_ = v___x_2460_;
v_isShared_2464_ = v_isSharedCheck_2468_;
goto v_resetjp_2462_;
}
else
{
lean_inc(v_a_2461_);
lean_dec(v___x_2460_);
v___x_2463_ = lean_box(0);
v_isShared_2464_ = v_isSharedCheck_2468_;
goto v_resetjp_2462_;
}
v_resetjp_2462_:
{
lean_object* v___x_2466_; 
if (v_isShared_2464_ == 0)
{
v___x_2466_ = v___x_2463_;
goto v_reusejp_2465_;
}
else
{
lean_object* v_reuseFailAlloc_2467_; 
v_reuseFailAlloc_2467_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v_reuseFailAlloc_2467_, 0, v_a_2461_);
v___x_2466_ = v_reuseFailAlloc_2467_;
goto v_reusejp_2465_;
}
v_reusejp_2465_:
{
return v___x_2466_;
}
}
}
else
{
lean_object* v_a_2469_; lean_object* v___x_2471_; uint8_t v_isShared_2472_; uint8_t v_isSharedCheck_2477_; 
v_a_2469_ = lean_ctor_get(v___x_2460_, 0);
v_isSharedCheck_2477_ = !lean_is_exclusive(v___x_2460_);
if (v_isSharedCheck_2477_ == 0)
{
v___x_2471_ = v___x_2460_;
v_isShared_2472_ = v_isSharedCheck_2477_;
goto v_resetjp_2470_;
}
else
{
lean_inc(v_a_2469_);
lean_dec(v___x_2460_);
v___x_2471_ = lean_box(0);
v_isShared_2472_ = v_isSharedCheck_2477_;
goto v_resetjp_2470_;
}
v_resetjp_2470_:
{
lean_object* v___x_2473_; lean_object* v___x_2475_; 
v___x_2473_ = lean_alloc_ctor(0, 7, 0);
lean_ctor_set(v___x_2473_, 0, v_a_2363_);
lean_ctor_set(v___x_2473_, 1, v_a_2373_);
lean_ctor_set(v___x_2473_, 2, v_a_2383_);
lean_ctor_set(v___x_2473_, 3, v_a_2422_);
lean_ctor_set(v___x_2473_, 4, v_a_2449_);
lean_ctor_set(v___x_2473_, 5, v_a_2469_);
lean_ctor_set(v___x_2473_, 6, v_a_2393_);
if (v_isShared_2472_ == 0)
{
lean_ctor_set(v___x_2471_, 0, v___x_2473_);
v___x_2475_ = v___x_2471_;
goto v_reusejp_2474_;
}
else
{
lean_object* v_reuseFailAlloc_2476_; 
v_reuseFailAlloc_2476_ = lean_alloc_ctor(1, 1, 0);
lean_ctor_set(v_reuseFailAlloc_2476_, 0, v___x_2473_);
v___x_2475_ = v_reuseFailAlloc_2476_;
goto v_reusejp_2474_;
}
v_reusejp_2474_:
{
return v___x_2475_;
}
}
}
}
}
}
}
}
}
}
else
{
lean_object* v___x_2478_; 
lean_dec(v_a_2393_);
lean_dec(v_a_2383_);
lean_dec(v_a_2373_);
lean_dec(v_a_2363_);
lean_dec(v_a_2321_);
v___x_2478_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeCanonicalRelationalQuery___closed__26));
return v___x_2478_;
}
}
else
{
lean_dec(v_a_2393_);
lean_dec(v_a_2383_);
lean_dec(v_a_2373_);
lean_dec(v_a_2363_);
lean_dec(v_a_2321_);
goto v___jp_2310_;
}
}
}
}
}
}
}
}
}
}
}
}
v___jp_2310_:
{
lean_object* v___x_2311_; 
v___x_2311_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeCanonicalRelationalQuery___closed__1));
return v___x_2311_;
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_mapTR_loop___at___00LLMLang_LogosBinding_bindDecodedQueryDeclarations_spec__0(lean_object* v_a_2479_, lean_object* v_a_2480_){
_start:
{
if (lean_obj_tag(v_a_2479_) == 0)
{
lean_object* v___x_2481_; 
v___x_2481_ = l_List_reverse___redArg(v_a_2480_);
return v___x_2481_;
}
else
{
lean_object* v_head_2482_; lean_object* v_tail_2483_; lean_object* v___x_2485_; uint8_t v_isShared_2486_; uint8_t v_isSharedCheck_2501_; 
v_head_2482_ = lean_ctor_get(v_a_2479_, 0);
v_tail_2483_ = lean_ctor_get(v_a_2479_, 1);
v_isSharedCheck_2501_ = !lean_is_exclusive(v_a_2479_);
if (v_isSharedCheck_2501_ == 0)
{
v___x_2485_ = v_a_2479_;
v_isShared_2486_ = v_isSharedCheck_2501_;
goto v_resetjp_2484_;
}
else
{
lean_inc(v_tail_2483_);
lean_inc(v_head_2482_);
lean_dec(v_a_2479_);
v___x_2485_ = lean_box(0);
v_isShared_2486_ = v_isSharedCheck_2501_;
goto v_resetjp_2484_;
}
v_resetjp_2484_:
{
lean_object* v_name_2487_; uint8_t v_sort_2488_; lean_object* v___x_2490_; uint8_t v_isShared_2491_; uint8_t v_isSharedCheck_2500_; 
v_name_2487_ = lean_ctor_get(v_head_2482_, 0);
v_sort_2488_ = lean_ctor_get_uint8(v_head_2482_, sizeof(void*)*1);
v_isSharedCheck_2500_ = !lean_is_exclusive(v_head_2482_);
if (v_isSharedCheck_2500_ == 0)
{
v___x_2490_ = v_head_2482_;
v_isShared_2491_ = v_isSharedCheck_2500_;
goto v_resetjp_2489_;
}
else
{
lean_inc(v_name_2487_);
lean_dec(v_head_2482_);
v___x_2490_ = lean_box(0);
v_isShared_2491_ = v_isSharedCheck_2500_;
goto v_resetjp_2489_;
}
v_resetjp_2489_:
{
uint8_t v___x_2492_; lean_object* v___x_2494_; 
v___x_2492_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_QuerySort_expected(v_sort_2488_);
if (v_isShared_2491_ == 0)
{
v___x_2494_ = v___x_2490_;
goto v_reusejp_2493_;
}
else
{
lean_object* v_reuseFailAlloc_2499_; 
v_reuseFailAlloc_2499_ = lean_alloc_ctor(0, 1, 1);
lean_ctor_set(v_reuseFailAlloc_2499_, 0, v_name_2487_);
v___x_2494_ = v_reuseFailAlloc_2499_;
goto v_reusejp_2493_;
}
v_reusejp_2493_:
{
lean_object* v___x_2496_; 
lean_ctor_set_uint8(v___x_2494_, sizeof(void*)*1, v___x_2492_);
if (v_isShared_2486_ == 0)
{
lean_ctor_set(v___x_2485_, 1, v_a_2480_);
lean_ctor_set(v___x_2485_, 0, v___x_2494_);
v___x_2496_ = v___x_2485_;
goto v_reusejp_2495_;
}
else
{
lean_object* v_reuseFailAlloc_2498_; 
v_reuseFailAlloc_2498_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v_reuseFailAlloc_2498_, 0, v___x_2494_);
lean_ctor_set(v_reuseFailAlloc_2498_, 1, v_a_2480_);
v___x_2496_ = v_reuseFailAlloc_2498_;
goto v_reusejp_2495_;
}
v_reusejp_2495_:
{
v_a_2479_ = v_tail_2483_;
v_a_2480_ = v___x_2496_;
goto _start;
}
}
}
}
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_bindDecodedQueryDeclarations(lean_object* v_state_2502_, lean_object* v_query_2503_){
_start:
{
lean_object* v_declarations_2504_; lean_object* v___x_2505_; lean_object* v_expected_2506_; lean_object* v___x_2507_; 
v_declarations_2504_ = lean_ctor_get(v_query_2503_, 3);
lean_inc(v_declarations_2504_);
lean_dec_ref(v_query_2503_);
v___x_2505_ = lean_box(0);
v_expected_2506_ = lp_llmlangLogosBinding_List_mapTR_loop___at___00LLMLang_LogosBinding_bindDecodedQueryDeclarations_spec__0(v_declarations_2504_, v___x_2505_);
v___x_2507_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_bindExpectedDeclarations(v_state_2502_, v_expected_2506_);
return v___x_2507_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_bindDecodedQueryDeclarations___boxed(lean_object* v_state_2508_, lean_object* v_query_2509_){
_start:
{
lean_object* v_res_2510_; 
v_res_2510_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_bindDecodedQueryDeclarations(v_state_2508_, v_query_2509_);
lean_dec_ref(v_state_2508_);
return v_res_2510_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_filterTR_loop___at___00__private_LLMLangLogosBinding_0__LLMLang_LogosBinding_queryFactorSort_spec__1(lean_object* v_a_2513_, lean_object* v_a_2514_){
_start:
{
if (lean_obj_tag(v_a_2513_) == 0)
{
lean_object* v___x_2515_; 
v___x_2515_ = l_List_reverse___redArg(v_a_2514_);
return v___x_2515_;
}
else
{
lean_object* v_head_2516_; lean_object* v_tail_2517_; lean_object* v___x_2519_; uint8_t v_isShared_2520_; uint8_t v_isSharedCheck_2544_; 
v_head_2516_ = lean_ctor_get(v_a_2513_, 0);
v_tail_2517_ = lean_ctor_get(v_a_2513_, 1);
v_isSharedCheck_2544_ = !lean_is_exclusive(v_a_2513_);
if (v_isSharedCheck_2544_ == 0)
{
v___x_2519_ = v_a_2513_;
v_isShared_2520_ = v_isSharedCheck_2544_;
goto v_resetjp_2518_;
}
else
{
lean_inc(v_tail_2517_);
lean_inc(v_head_2516_);
lean_dec(v_a_2513_);
v___x_2519_ = lean_box(0);
v_isShared_2520_ = v_isSharedCheck_2544_;
goto v_resetjp_2518_;
}
v_resetjp_2518_:
{
lean_object* v_name_2526_; lean_object* v___x_2537_; lean_object* v___x_2538_; uint8_t v___x_2539_; 
v_name_2526_ = lean_ctor_get(v_head_2516_, 0);
v___x_2537_ = lean_string_utf8_byte_size(v_name_2526_);
v___x_2538_ = lean_unsigned_to_nat(2u);
v___x_2539_ = lean_nat_dec_le(v___x_2538_, v___x_2537_);
if (v___x_2539_ == 0)
{
goto v___jp_2527_;
}
else
{
lean_object* v___x_2540_; lean_object* v___x_2541_; lean_object* v___x_2542_; uint8_t v___x_2543_; 
v___x_2540_ = ((lean_object*)(lp_llmlangLogosBinding_List_filterTR_loop___at___00__private_LLMLangLogosBinding_0__LLMLang_LogosBinding_queryFactorSort_spec__1___closed__1));
v___x_2541_ = lean_unsigned_to_nat(0u);
v___x_2542_ = lean_nat_sub(v___x_2537_, v___x_2538_);
v___x_2543_ = lean_string_memcmp(v_name_2526_, v___x_2540_, v___x_2542_, v___x_2541_, v___x_2538_);
lean_dec(v___x_2542_);
if (v___x_2543_ == 0)
{
goto v___jp_2527_;
}
else
{
goto v___jp_2521_;
}
}
v___jp_2521_:
{
lean_object* v___x_2523_; 
if (v_isShared_2520_ == 0)
{
lean_ctor_set(v___x_2519_, 1, v_a_2514_);
v___x_2523_ = v___x_2519_;
goto v_reusejp_2522_;
}
else
{
lean_object* v_reuseFailAlloc_2525_; 
v_reuseFailAlloc_2525_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v_reuseFailAlloc_2525_, 0, v_head_2516_);
lean_ctor_set(v_reuseFailAlloc_2525_, 1, v_a_2514_);
v___x_2523_ = v_reuseFailAlloc_2525_;
goto v_reusejp_2522_;
}
v_reusejp_2522_:
{
v_a_2513_ = v_tail_2517_;
v_a_2514_ = v___x_2523_;
goto _start;
}
}
v___jp_2527_:
{
lean_object* v___x_2528_; lean_object* v___x_2529_; uint8_t v___x_2530_; 
v___x_2528_ = lean_string_utf8_byte_size(v_name_2526_);
v___x_2529_ = lean_unsigned_to_nat(2u);
v___x_2530_ = lean_nat_dec_le(v___x_2529_, v___x_2528_);
if (v___x_2530_ == 0)
{
lean_del_object(v___x_2519_);
lean_dec(v_head_2516_);
v_a_2513_ = v_tail_2517_;
goto _start;
}
else
{
lean_object* v___x_2532_; lean_object* v___x_2533_; lean_object* v___x_2534_; uint8_t v___x_2535_; 
v___x_2532_ = ((lean_object*)(lp_llmlangLogosBinding_List_filterTR_loop___at___00__private_LLMLangLogosBinding_0__LLMLang_LogosBinding_queryFactorSort_spec__1___closed__0));
v___x_2533_ = lean_unsigned_to_nat(0u);
v___x_2534_ = lean_nat_sub(v___x_2528_, v___x_2529_);
v___x_2535_ = lean_string_memcmp(v_name_2526_, v___x_2532_, v___x_2534_, v___x_2533_, v___x_2529_);
lean_dec(v___x_2534_);
if (v___x_2535_ == 0)
{
lean_del_object(v___x_2519_);
lean_dec(v_head_2516_);
v_a_2513_ = v_tail_2517_;
goto _start;
}
else
{
goto v___jp_2521_;
}
}
}
}
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_find_x3f___at___00__private_LLMLangLogosBinding_0__LLMLang_LogosBinding_queryFactorSort_spec__2(lean_object* v_query_2545_, lean_object* v_x_2546_){
_start:
{
if (lean_obj_tag(v_x_2546_) == 0)
{
lean_object* v___x_2547_; 
v___x_2547_ = lean_box(0);
return v___x_2547_;
}
else
{
lean_object* v_head_2548_; lean_object* v_tail_2549_; lean_object* v_name_2550_; lean_object* v_factorRight_2551_; uint8_t v___x_2552_; 
v_head_2548_ = lean_ctor_get(v_x_2546_, 0);
v_tail_2549_ = lean_ctor_get(v_x_2546_, 1);
v_name_2550_ = lean_ctor_get(v_head_2548_, 0);
v_factorRight_2551_ = lean_ctor_get(v_query_2545_, 2);
v___x_2552_ = lean_string_dec_eq(v_name_2550_, v_factorRight_2551_);
if (v___x_2552_ == 0)
{
v_x_2546_ = v_tail_2549_;
goto _start;
}
else
{
lean_object* v___x_2554_; 
lean_inc(v_head_2548_);
v___x_2554_ = lean_alloc_ctor(1, 1, 0);
lean_ctor_set(v___x_2554_, 0, v_head_2548_);
return v___x_2554_;
}
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_find_x3f___at___00__private_LLMLangLogosBinding_0__LLMLang_LogosBinding_queryFactorSort_spec__2___boxed(lean_object* v_query_2555_, lean_object* v_x_2556_){
_start:
{
lean_object* v_res_2557_; 
v_res_2557_ = lp_llmlangLogosBinding_List_find_x3f___at___00__private_LLMLangLogosBinding_0__LLMLang_LogosBinding_queryFactorSort_spec__2(v_query_2555_, v_x_2556_);
lean_dec(v_x_2556_);
lean_dec_ref(v_query_2555_);
return v_res_2557_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_find_x3f___at___00__private_LLMLangLogosBinding_0__LLMLang_LogosBinding_queryFactorSort_spec__0(lean_object* v_query_2558_, lean_object* v_x_2559_){
_start:
{
if (lean_obj_tag(v_x_2559_) == 0)
{
lean_object* v___x_2560_; 
v___x_2560_ = lean_box(0);
return v___x_2560_;
}
else
{
lean_object* v_head_2561_; lean_object* v_tail_2562_; lean_object* v_name_2563_; lean_object* v_factorLeft_2564_; uint8_t v___x_2565_; 
v_head_2561_ = lean_ctor_get(v_x_2559_, 0);
v_tail_2562_ = lean_ctor_get(v_x_2559_, 1);
v_name_2563_ = lean_ctor_get(v_head_2561_, 0);
v_factorLeft_2564_ = lean_ctor_get(v_query_2558_, 1);
v___x_2565_ = lean_string_dec_eq(v_name_2563_, v_factorLeft_2564_);
if (v___x_2565_ == 0)
{
v_x_2559_ = v_tail_2562_;
goto _start;
}
else
{
lean_object* v___x_2567_; 
lean_inc(v_head_2561_);
v___x_2567_ = lean_alloc_ctor(1, 1, 0);
lean_ctor_set(v___x_2567_, 0, v_head_2561_);
return v___x_2567_;
}
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_find_x3f___at___00__private_LLMLangLogosBinding_0__LLMLang_LogosBinding_queryFactorSort_spec__0___boxed(lean_object* v_query_2568_, lean_object* v_x_2569_){
_start:
{
lean_object* v_res_2570_; 
v_res_2570_ = lp_llmlangLogosBinding_List_find_x3f___at___00__private_LLMLangLogosBinding_0__LLMLang_LogosBinding_queryFactorSort_spec__0(v_query_2568_, v_x_2569_);
lean_dec(v_x_2569_);
lean_dec_ref(v_query_2568_);
return v_res_2570_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_queryFactorSort(lean_object* v_query_2586_){
_start:
{
lean_object* v_factorLeft_2589_; lean_object* v_factorRight_2590_; lean_object* v_declarations_2591_; lean_object* v___x_2592_; 
v_factorLeft_2589_ = lean_ctor_get(v_query_2586_, 1);
lean_inc_ref(v_factorLeft_2589_);
v_factorRight_2590_ = lean_ctor_get(v_query_2586_, 2);
lean_inc_ref(v_factorRight_2590_);
v_declarations_2591_ = lean_ctor_get(v_query_2586_, 3);
lean_inc(v_declarations_2591_);
v___x_2592_ = lp_llmlangLogosBinding_List_find_x3f___at___00__private_LLMLangLogosBinding_0__LLMLang_LogosBinding_queryFactorSort_spec__0(v_query_2586_, v_declarations_2591_);
if (lean_obj_tag(v___x_2592_) == 1)
{
lean_object* v_val_2593_; lean_object* v___x_2594_; 
v_val_2593_ = lean_ctor_get(v___x_2592_, 0);
lean_inc(v_val_2593_);
lean_dec_ref_known(v___x_2592_, 1);
v___x_2594_ = lp_llmlangLogosBinding_List_find_x3f___at___00__private_LLMLangLogosBinding_0__LLMLang_LogosBinding_queryFactorSort_spec__2(v_query_2586_, v_declarations_2591_);
lean_dec_ref(v_query_2586_);
if (lean_obj_tag(v___x_2594_) == 1)
{
lean_object* v_val_2595_; lean_object* v___x_2597_; uint8_t v_isShared_2598_; uint8_t v_isSharedCheck_2628_; 
v_val_2595_ = lean_ctor_get(v___x_2594_, 0);
v_isSharedCheck_2628_ = !lean_is_exclusive(v___x_2594_);
if (v_isSharedCheck_2628_ == 0)
{
v___x_2597_ = v___x_2594_;
v_isShared_2598_ = v_isSharedCheck_2628_;
goto v_resetjp_2596_;
}
else
{
lean_inc(v_val_2595_);
lean_dec(v___x_2594_);
v___x_2597_ = lean_box(0);
v_isShared_2598_ = v_isSharedCheck_2628_;
goto v_resetjp_2596_;
}
v_resetjp_2596_:
{
uint8_t v_sort_2599_; uint8_t v_sort_2600_; lean_object* v___x_2601_; lean_object* v___x_2602_; lean_object* v___x_2603_; lean_object* v___x_2604_; uint8_t v___x_2605_; 
v_sort_2599_ = lean_ctor_get_uint8(v_val_2593_, sizeof(void*)*1);
lean_dec(v_val_2593_);
v_sort_2600_ = lean_ctor_get_uint8(v_val_2595_, sizeof(void*)*1);
lean_dec(v_val_2595_);
v___x_2601_ = lean_box(v_sort_2599_);
v___x_2602_ = lean_obj_tag_nat(v___x_2601_);
lean_dec(v___x_2601_);
v___x_2603_ = lean_box(v_sort_2600_);
v___x_2604_ = lean_obj_tag_nat(v___x_2603_);
lean_dec(v___x_2603_);
v___x_2605_ = lean_nat_dec_eq(v___x_2602_, v___x_2604_);
if (v___x_2605_ == 0)
{
lean_object* v___x_2606_; 
lean_del_object(v___x_2597_);
lean_dec(v_declarations_2591_);
lean_dec_ref(v_factorRight_2590_);
lean_dec_ref(v_factorLeft_2589_);
v___x_2606_ = ((lean_object*)(lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_queryFactorSort___closed__3));
return v___x_2606_;
}
else
{
lean_object* v___x_2607_; lean_object* v___x_2608_; uint8_t v___x_2609_; 
v___x_2607_ = lean_string_utf8_byte_size(v_factorLeft_2589_);
v___x_2608_ = lean_unsigned_to_nat(2u);
v___x_2609_ = lean_nat_dec_le(v___x_2608_, v___x_2607_);
if (v___x_2609_ == 0)
{
lean_del_object(v___x_2597_);
lean_dec(v_declarations_2591_);
lean_dec_ref(v_factorRight_2590_);
lean_dec_ref(v_factorLeft_2589_);
goto v___jp_2587_;
}
else
{
lean_object* v___x_2610_; lean_object* v___x_2611_; lean_object* v___x_2612_; uint8_t v___x_2613_; 
v___x_2610_ = ((lean_object*)(lp_llmlangLogosBinding_List_filterTR_loop___at___00__private_LLMLangLogosBinding_0__LLMLang_LogosBinding_queryFactorSort_spec__1___closed__1));
v___x_2611_ = lean_unsigned_to_nat(0u);
v___x_2612_ = lean_nat_sub(v___x_2607_, v___x_2608_);
v___x_2613_ = lean_string_memcmp(v_factorLeft_2589_, v___x_2610_, v___x_2612_, v___x_2611_, v___x_2608_);
lean_dec(v___x_2612_);
lean_dec_ref(v_factorLeft_2589_);
if (v___x_2613_ == 0)
{
lean_del_object(v___x_2597_);
lean_dec(v_declarations_2591_);
lean_dec_ref(v_factorRight_2590_);
goto v___jp_2587_;
}
else
{
lean_object* v___x_2614_; uint8_t v___x_2615_; 
v___x_2614_ = lean_string_utf8_byte_size(v_factorRight_2590_);
v___x_2615_ = lean_nat_dec_le(v___x_2608_, v___x_2614_);
if (v___x_2615_ == 0)
{
lean_del_object(v___x_2597_);
lean_dec(v_declarations_2591_);
lean_dec_ref(v_factorRight_2590_);
goto v___jp_2587_;
}
else
{
lean_object* v___x_2616_; lean_object* v___x_2617_; uint8_t v___x_2618_; 
v___x_2616_ = ((lean_object*)(lp_llmlangLogosBinding_List_filterTR_loop___at___00__private_LLMLangLogosBinding_0__LLMLang_LogosBinding_queryFactorSort_spec__1___closed__0));
v___x_2617_ = lean_nat_sub(v___x_2614_, v___x_2608_);
v___x_2618_ = lean_string_memcmp(v_factorRight_2590_, v___x_2616_, v___x_2617_, v___x_2611_, v___x_2608_);
lean_dec(v___x_2617_);
lean_dec_ref(v_factorRight_2590_);
if (v___x_2618_ == 0)
{
lean_del_object(v___x_2597_);
lean_dec(v_declarations_2591_);
goto v___jp_2587_;
}
else
{
lean_object* v___x_2619_; lean_object* v_pairedDeclarations_2620_; lean_object* v___x_2621_; uint8_t v___x_2622_; 
v___x_2619_ = lean_box(0);
v_pairedDeclarations_2620_ = lp_llmlangLogosBinding_List_filterTR_loop___at___00__private_LLMLangLogosBinding_0__LLMLang_LogosBinding_queryFactorSort_spec__1(v_declarations_2591_, v___x_2619_);
v___x_2621_ = l_List_lengthTR___redArg(v_pairedDeclarations_2620_);
lean_dec(v_pairedDeclarations_2620_);
v___x_2622_ = lean_nat_dec_eq(v___x_2621_, v___x_2608_);
lean_dec(v___x_2621_);
if (v___x_2622_ == 0)
{
lean_object* v___x_2623_; 
lean_del_object(v___x_2597_);
v___x_2623_ = ((lean_object*)(lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_queryFactorSort___closed__5));
return v___x_2623_;
}
else
{
lean_object* v___x_2624_; lean_object* v___x_2626_; 
v___x_2624_ = lean_box(v_sort_2599_);
if (v_isShared_2598_ == 0)
{
lean_ctor_set(v___x_2597_, 0, v___x_2624_);
v___x_2626_ = v___x_2597_;
goto v_reusejp_2625_;
}
else
{
lean_object* v_reuseFailAlloc_2627_; 
v_reuseFailAlloc_2627_ = lean_alloc_ctor(1, 1, 0);
lean_ctor_set(v_reuseFailAlloc_2627_, 0, v___x_2624_);
v___x_2626_ = v_reuseFailAlloc_2627_;
goto v_reusejp_2625_;
}
v_reusejp_2625_:
{
return v___x_2626_;
}
}
}
}
}
}
}
}
}
else
{
lean_object* v___x_2629_; 
lean_dec(v___x_2594_);
lean_dec(v_val_2593_);
lean_dec(v_declarations_2591_);
lean_dec_ref(v_factorRight_2590_);
lean_dec_ref(v_factorLeft_2589_);
v___x_2629_ = ((lean_object*)(lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_queryFactorSort___closed__7));
return v___x_2629_;
}
}
else
{
lean_object* v___x_2630_; 
lean_dec(v___x_2592_);
lean_dec(v_declarations_2591_);
lean_dec_ref(v_factorRight_2590_);
lean_dec_ref(v_factorLeft_2589_);
lean_dec_ref(v_query_2586_);
v___x_2630_ = ((lean_object*)(lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_queryFactorSort___closed__9));
return v___x_2630_;
}
v___jp_2587_:
{
lean_object* v___x_2588_; 
v___x_2588_ = ((lean_object*)(lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_queryFactorSort___closed__1));
return v___x_2588_;
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_checkQueryAssumptions(lean_object* v_proof_2634_, lean_object* v_query_2635_){
_start:
{
lean_object* v___x_2636_; 
v___x_2636_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_parseProofEvidence(v_proof_2634_);
if (lean_obj_tag(v___x_2636_) == 0)
{
lean_object* v_a_2637_; lean_object* v___x_2639_; uint8_t v_isShared_2640_; uint8_t v_isSharedCheck_2644_; 
lean_dec_ref(v_query_2635_);
v_a_2637_ = lean_ctor_get(v___x_2636_, 0);
v_isSharedCheck_2644_ = !lean_is_exclusive(v___x_2636_);
if (v_isSharedCheck_2644_ == 0)
{
v___x_2639_ = v___x_2636_;
v_isShared_2640_ = v_isSharedCheck_2644_;
goto v_resetjp_2638_;
}
else
{
lean_inc(v_a_2637_);
lean_dec(v___x_2636_);
v___x_2639_ = lean_box(0);
v_isShared_2640_ = v_isSharedCheck_2644_;
goto v_resetjp_2638_;
}
v_resetjp_2638_:
{
lean_object* v___x_2642_; 
if (v_isShared_2640_ == 0)
{
v___x_2642_ = v___x_2639_;
goto v_reusejp_2641_;
}
else
{
lean_object* v_reuseFailAlloc_2643_; 
v_reuseFailAlloc_2643_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v_reuseFailAlloc_2643_, 0, v_a_2637_);
v___x_2642_ = v_reuseFailAlloc_2643_;
goto v_reusejp_2641_;
}
v_reusejp_2641_:
{
return v___x_2642_;
}
}
}
else
{
lean_object* v_a_2645_; lean_object* v_assumptions_2646_; lean_object* v_state_2647_; lean_object* v___x_2648_; 
v_a_2645_ = lean_ctor_get(v___x_2636_, 0);
lean_inc(v_a_2645_);
lean_dec_ref_known(v___x_2636_, 1);
v_assumptions_2646_ = lean_ctor_get(v_a_2645_, 0);
v_state_2647_ = lean_ctor_get(v_a_2645_, 3);
lean_inc_ref(v_query_2635_);
v___x_2648_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_bindDecodedQueryDeclarations(v_state_2647_, v_query_2635_);
if (lean_obj_tag(v___x_2648_) == 0)
{
lean_object* v_a_2649_; lean_object* v___x_2651_; uint8_t v_isShared_2652_; uint8_t v_isSharedCheck_2656_; 
lean_dec(v_a_2645_);
lean_dec_ref(v_query_2635_);
v_a_2649_ = lean_ctor_get(v___x_2648_, 0);
v_isSharedCheck_2656_ = !lean_is_exclusive(v___x_2648_);
if (v_isSharedCheck_2656_ == 0)
{
v___x_2651_ = v___x_2648_;
v_isShared_2652_ = v_isSharedCheck_2656_;
goto v_resetjp_2650_;
}
else
{
lean_inc(v_a_2649_);
lean_dec(v___x_2648_);
v___x_2651_ = lean_box(0);
v_isShared_2652_ = v_isSharedCheck_2656_;
goto v_resetjp_2650_;
}
v_resetjp_2650_:
{
lean_object* v___x_2654_; 
if (v_isShared_2652_ == 0)
{
v___x_2654_ = v___x_2651_;
goto v_reusejp_2653_;
}
else
{
lean_object* v_reuseFailAlloc_2655_; 
v_reuseFailAlloc_2655_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v_reuseFailAlloc_2655_, 0, v_a_2649_);
v___x_2654_ = v_reuseFailAlloc_2655_;
goto v_reusejp_2653_;
}
v_reusejp_2653_:
{
return v___x_2654_;
}
}
}
else
{
lean_object* v_a_2657_; lean_object* v___x_2658_; 
v_a_2657_ = lean_ctor_get(v___x_2648_, 0);
lean_inc(v_a_2657_);
lean_dec_ref_known(v___x_2648_, 1);
lean_inc_ref(v_query_2635_);
v___x_2658_ = lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_queryFactorSort(v_query_2635_);
if (lean_obj_tag(v___x_2658_) == 0)
{
lean_object* v_a_2659_; lean_object* v___x_2661_; uint8_t v_isShared_2662_; uint8_t v_isSharedCheck_2666_; 
lean_dec(v_a_2657_);
lean_dec(v_a_2645_);
lean_dec_ref(v_query_2635_);
v_a_2659_ = lean_ctor_get(v___x_2658_, 0);
v_isSharedCheck_2666_ = !lean_is_exclusive(v___x_2658_);
if (v_isSharedCheck_2666_ == 0)
{
v___x_2661_ = v___x_2658_;
v_isShared_2662_ = v_isSharedCheck_2666_;
goto v_resetjp_2660_;
}
else
{
lean_inc(v_a_2659_);
lean_dec(v___x_2658_);
v___x_2661_ = lean_box(0);
v_isShared_2662_ = v_isSharedCheck_2666_;
goto v_resetjp_2660_;
}
v_resetjp_2660_:
{
lean_object* v___x_2664_; 
if (v_isShared_2662_ == 0)
{
v___x_2664_ = v___x_2661_;
goto v_reusejp_2663_;
}
else
{
lean_object* v_reuseFailAlloc_2665_; 
v_reuseFailAlloc_2665_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v_reuseFailAlloc_2665_, 0, v_a_2659_);
v___x_2664_ = v_reuseFailAlloc_2665_;
goto v_reusejp_2663_;
}
v_reusejp_2663_:
{
return v___x_2664_;
}
}
}
else
{
lean_object* v_a_2667_; lean_object* v_factorLeft_2668_; lean_object* v_factorRight_2669_; lean_object* v_factorDifference_2670_; lean_object* v_observationsDiffer_2671_; uint8_t v___x_2672_; lean_object* v___x_2673_; 
v_a_2667_ = lean_ctor_get(v___x_2658_, 0);
lean_inc(v_a_2667_);
lean_dec_ref_known(v___x_2658_, 1);
v_factorLeft_2668_ = lean_ctor_get(v_query_2635_, 1);
lean_inc_ref(v_factorLeft_2668_);
v_factorRight_2669_ = lean_ctor_get(v_query_2635_, 2);
lean_inc_ref(v_factorRight_2669_);
v_factorDifference_2670_ = lean_ctor_get(v_query_2635_, 4);
lean_inc_ref(v_factorDifference_2670_);
v_observationsDiffer_2671_ = lean_ctor_get(v_query_2635_, 5);
lean_inc_ref(v_observationsDiffer_2671_);
lean_dec_ref(v_query_2635_);
v___x_2672_ = lean_unbox(v_a_2667_);
lean_inc(v_a_2657_);
v___x_2673_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_renderRelationalAssumptions(v_a_2657_, v___x_2672_, v_factorLeft_2668_, v_factorRight_2669_, v_factorDifference_2670_, v_observationsDiffer_2671_);
lean_dec_ref(v_factorRight_2669_);
lean_dec_ref(v_factorLeft_2668_);
if (lean_obj_tag(v___x_2673_) == 0)
{
lean_object* v_a_2674_; lean_object* v___x_2676_; uint8_t v_isShared_2677_; uint8_t v_isSharedCheck_2681_; 
lean_dec(v_a_2667_);
lean_dec(v_a_2657_);
lean_dec(v_a_2645_);
v_a_2674_ = lean_ctor_get(v___x_2673_, 0);
v_isSharedCheck_2681_ = !lean_is_exclusive(v___x_2673_);
if (v_isSharedCheck_2681_ == 0)
{
v___x_2676_ = v___x_2673_;
v_isShared_2677_ = v_isSharedCheck_2681_;
goto v_resetjp_2675_;
}
else
{
lean_inc(v_a_2674_);
lean_dec(v___x_2673_);
v___x_2676_ = lean_box(0);
v_isShared_2677_ = v_isSharedCheck_2681_;
goto v_resetjp_2675_;
}
v_resetjp_2675_:
{
lean_object* v___x_2679_; 
if (v_isShared_2677_ == 0)
{
v___x_2679_ = v___x_2676_;
goto v_reusejp_2678_;
}
else
{
lean_object* v_reuseFailAlloc_2680_; 
v_reuseFailAlloc_2680_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v_reuseFailAlloc_2680_, 0, v_a_2674_);
v___x_2679_ = v_reuseFailAlloc_2680_;
goto v_reusejp_2678_;
}
v_reusejp_2678_:
{
return v___x_2679_;
}
}
}
else
{
lean_object* v_a_2682_; lean_object* v___x_2684_; uint8_t v_isShared_2685_; uint8_t v_isSharedCheck_2694_; 
v_a_2682_ = lean_ctor_get(v___x_2673_, 0);
v_isSharedCheck_2694_ = !lean_is_exclusive(v___x_2673_);
if (v_isSharedCheck_2694_ == 0)
{
v___x_2684_ = v___x_2673_;
v_isShared_2685_ = v_isSharedCheck_2694_;
goto v_resetjp_2683_;
}
else
{
lean_inc(v_a_2682_);
lean_dec(v___x_2673_);
v___x_2684_ = lean_box(0);
v_isShared_2685_ = v_isSharedCheck_2694_;
goto v_resetjp_2683_;
}
v_resetjp_2683_:
{
lean_object* v___x_2686_; uint8_t v___x_2687_; 
v___x_2686_ = lean_alloc_closure((void*)(lp_Cpc_Eo_instDecidableEqTerm___boxed), 2, 0);
lean_inc(v_assumptions_2646_);
v___x_2687_ = l_instDecidableEqList___redArg(v___x_2686_, v_assumptions_2646_, v_a_2682_);
if (v___x_2687_ == 0)
{
lean_object* v___x_2688_; 
lean_del_object(v___x_2684_);
lean_dec(v_a_2667_);
lean_dec(v_a_2657_);
lean_dec(v_a_2645_);
v___x_2688_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_LogosBinding_checkQueryAssumptions___closed__1));
return v___x_2688_;
}
else
{
lean_object* v___x_2689_; uint8_t v___x_2690_; lean_object* v___x_2692_; 
v___x_2689_ = lean_alloc_ctor(0, 2, 1);
lean_ctor_set(v___x_2689_, 0, v_a_2645_);
lean_ctor_set(v___x_2689_, 1, v_a_2657_);
v___x_2690_ = lean_unbox(v_a_2667_);
lean_dec(v_a_2667_);
lean_ctor_set_uint8(v___x_2689_, sizeof(void*)*2, v___x_2690_);
if (v_isShared_2685_ == 0)
{
lean_ctor_set(v___x_2684_, 0, v___x_2689_);
v___x_2692_ = v___x_2684_;
goto v_reusejp_2691_;
}
else
{
lean_object* v_reuseFailAlloc_2693_; 
v_reuseFailAlloc_2693_ = lean_alloc_ctor(1, 1, 0);
lean_ctor_set(v_reuseFailAlloc_2693_, 0, v___x_2689_);
v___x_2692_ = v_reuseFailAlloc_2693_;
goto v_reusejp_2691_;
}
v_reusejp_2691_:
{
return v___x_2692_;
}
}
}
}
}
}
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_checkCanonicalQueryAssumptions(lean_object* v_proof_2695_, lean_object* v_queryJson_2696_){
_start:
{
lean_object* v___x_2697_; 
v___x_2697_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeCanonicalRelationalQuery(v_queryJson_2696_);
if (lean_obj_tag(v___x_2697_) == 0)
{
lean_object* v_a_2698_; lean_object* v___x_2700_; uint8_t v_isShared_2701_; uint8_t v_isSharedCheck_2705_; 
lean_dec_ref(v_proof_2695_);
v_a_2698_ = lean_ctor_get(v___x_2697_, 0);
v_isSharedCheck_2705_ = !lean_is_exclusive(v___x_2697_);
if (v_isSharedCheck_2705_ == 0)
{
v___x_2700_ = v___x_2697_;
v_isShared_2701_ = v_isSharedCheck_2705_;
goto v_resetjp_2699_;
}
else
{
lean_inc(v_a_2698_);
lean_dec(v___x_2697_);
v___x_2700_ = lean_box(0);
v_isShared_2701_ = v_isSharedCheck_2705_;
goto v_resetjp_2699_;
}
v_resetjp_2699_:
{
lean_object* v___x_2703_; 
if (v_isShared_2701_ == 0)
{
v___x_2703_ = v___x_2700_;
goto v_reusejp_2702_;
}
else
{
lean_object* v_reuseFailAlloc_2704_; 
v_reuseFailAlloc_2704_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v_reuseFailAlloc_2704_, 0, v_a_2698_);
v___x_2703_ = v_reuseFailAlloc_2704_;
goto v_reusejp_2702_;
}
v_reusejp_2702_:
{
return v___x_2703_;
}
}
}
else
{
lean_object* v_a_2706_; lean_object* v___x_2707_; 
v_a_2706_ = lean_ctor_get(v___x_2697_, 0);
lean_inc(v_a_2706_);
lean_dec_ref_known(v___x_2697_, 1);
v___x_2707_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_checkQueryAssumptions(v_proof_2695_, v_a_2706_);
if (lean_obj_tag(v___x_2707_) == 0)
{
lean_object* v_a_2708_; lean_object* v___x_2710_; uint8_t v_isShared_2711_; uint8_t v_isSharedCheck_2715_; 
v_a_2708_ = lean_ctor_get(v___x_2707_, 0);
v_isSharedCheck_2715_ = !lean_is_exclusive(v___x_2707_);
if (v_isSharedCheck_2715_ == 0)
{
v___x_2710_ = v___x_2707_;
v_isShared_2711_ = v_isSharedCheck_2715_;
goto v_resetjp_2709_;
}
else
{
lean_inc(v_a_2708_);
lean_dec(v___x_2707_);
v___x_2710_ = lean_box(0);
v_isShared_2711_ = v_isSharedCheck_2715_;
goto v_resetjp_2709_;
}
v_resetjp_2709_:
{
lean_object* v___x_2713_; 
if (v_isShared_2711_ == 0)
{
v___x_2713_ = v___x_2710_;
goto v_reusejp_2712_;
}
else
{
lean_object* v_reuseFailAlloc_2714_; 
v_reuseFailAlloc_2714_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v_reuseFailAlloc_2714_, 0, v_a_2708_);
v___x_2713_ = v_reuseFailAlloc_2714_;
goto v_reusejp_2712_;
}
v_reusejp_2712_:
{
return v___x_2713_;
}
}
}
else
{
lean_object* v___x_2716_; 
lean_dec_ref_known(v___x_2707_, 1);
v___x_2716_ = ((lean_object*)(lp_llmlangLogosBinding___private_LLMLangLogosBinding_0__LLMLang_LogosBinding_requireExactFields___closed__2));
return v___x_2716_;
}
}
}
}
lean_object* initialize_Init(uint8_t builtin);
lean_object* initialize_Init(uint8_t builtin);
lean_object* initialize_llmlangLogosBinding_QfLiaQuery(uint8_t builtin);
lean_object* initialize_Lean(uint8_t builtin);
lean_object* initialize_Cpc_Cpc_Parser(uint8_t builtin);
void lean_initialize();
static bool _G_initialized = false;
LEAN_EXPORT lean_object* initialize_llmlangLogosBinding_LLMLangLogosBinding(uint8_t builtin) {
lean_object * res;
if (_G_initialized) return lean_io_result_mk_ok(lean_box(0));
_G_initialized = true;
lean_initialize();
res = initialize_Init(builtin);
if (lean_io_result_is_error(res)) return res;
lean_dec_ref(res);
res = initialize_Init(builtin);
if (lean_io_result_is_error(res)) return res;
lean_dec_ref(res);
res = initialize_llmlangLogosBinding_QfLiaQuery(builtin);
if (lean_io_result_is_error(res)) return res;
lean_dec_ref(res);
res = initialize_Lean(builtin);
if (lean_io_result_is_error(res)) return res;
lean_dec_ref(res);
res = initialize_Cpc_Cpc_Parser(builtin);
if (lean_io_result_is_error(res)) return res;
lean_dec_ref(res);
return lean_io_result_mk_ok(lean_box(0));
}
#ifdef __cplusplus
}
#endif
