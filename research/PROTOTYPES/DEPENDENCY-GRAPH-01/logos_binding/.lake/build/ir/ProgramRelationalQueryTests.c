// Lean compiler output
// Module: ProgramRelationalQueryTests
// Imports: public import Init public meta import Init public import SolverRelationalQuery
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
lean_object* lean_nat_to_int(lean_object*);
lean_object* lean_int_neg(lean_object*);
uint8_t lean_string_dec_eq(lean_object*, lean_object*);
lean_object* lp_llmlangLogosBinding_LLMLang_ProgramRelationalQuery_compileRelationalQuery(uint8_t, lean_object*, lean_object*, lean_object*, lean_object*);
lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_evalQuery(uint8_t, lean_object*, lean_object*);
lean_object* lp_llmlangLogosBinding_LLMLang_CanonicalQuerySymbols_pairedValuations___redArg(lean_object*, lean_object*, lean_object*);
lean_object* lp_llmlangLogosBinding_LLMLang_PairedObservationSemantics_observeConcretePair___redArg(uint8_t, lean_object*, lean_object*, lean_object*, lean_object*);
lean_object* lp_llmlangLogosBinding_LLMLang_PairedObservationSemantics_PairedValuations_check(lean_object*, lean_object*, lean_object*, lean_object*);
lean_object* lp_llmlangLogosBinding_LLMLang_CanonicalQuerySymbols_valuationForPair___boxed(lean_object*, lean_object*, lean_object*, lean_object*, lean_object*);
static const lean_string_object lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_x___closed__0_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 4, .m_capacity = 4, .m_length = 3, .m_data = "i_6"};
static const lean_object* lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_x___closed__0 = (const lean_object*)&lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_x___closed__0_value;
static const lean_ctor_object lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_x___closed__1_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*2 + 8, .m_other = 2, .m_tag = 0}, .m_objs = {((lean_object*)(((size_t)(1) << 1) | 1)),((lean_object*)&lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_x___closed__0_value),LEAN_SCALAR_PTR_LITERAL(0, 0, 0, 0, 0, 0, 0, 0)}};
static const lean_object* lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_x___closed__1 = (const lean_object*)&lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_x___closed__1_value;
LEAN_EXPORT const lean_object* lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_x = (const lean_object*)&lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_x___closed__1_value;
static const lean_string_object lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_y___closed__0_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 2, .m_capacity = 2, .m_length = 1, .m_data = "y"};
static const lean_object* lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_y___closed__0 = (const lean_object*)&lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_y___closed__0_value;
static const lean_ctor_object lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_y___closed__1_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*2 + 8, .m_other = 2, .m_tag = 0}, .m_objs = {((lean_object*)(((size_t)(2) << 1) | 1)),((lean_object*)&lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_y___closed__0_value),LEAN_SCALAR_PTR_LITERAL(0, 0, 0, 0, 0, 0, 0, 0)}};
static const lean_object* lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_y___closed__1 = (const lean_object*)&lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_y___closed__1_value;
LEAN_EXPORT const lean_object* lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_y = (const lean_object*)&lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_y___closed__1_value;
static const lean_string_object lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_counter___closed__0_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 8, .m_capacity = 8, .m_length = 7, .m_data = "counter"};
static const lean_object* lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_counter___closed__0 = (const lean_object*)&lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_counter___closed__0_value;
static const lean_ctor_object lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_counter___closed__1_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*2 + 8, .m_other = 2, .m_tag = 0}, .m_objs = {((lean_object*)(((size_t)(3) << 1) | 1)),((lean_object*)&lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_counter___closed__0_value),LEAN_SCALAR_PTR_LITERAL(2, 0, 0, 0, 0, 0, 0, 0)}};
static const lean_object* lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_counter___closed__1 = (const lean_object*)&lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_counter___closed__1_value;
LEAN_EXPORT const lean_object* lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_counter = (const lean_object*)&lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_counter___closed__1_value;
static const lean_string_object lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_bias___closed__0_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 5, .m_capacity = 5, .m_length = 4, .m_data = "bias"};
static const lean_object* lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_bias___closed__0 = (const lean_object*)&lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_bias___closed__0_value;
static const lean_ctor_object lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_bias___closed__1_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*2 + 8, .m_other = 2, .m_tag = 0}, .m_objs = {((lean_object*)(((size_t)(4) << 1) | 1)),((lean_object*)&lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_bias___closed__0_value),LEAN_SCALAR_PTR_LITERAL(1, 0, 0, 0, 0, 0, 0, 0)}};
static const lean_object* lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_bias___closed__1 = (const lean_object*)&lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_bias___closed__1_value;
LEAN_EXPORT const lean_object* lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_bias = (const lean_object*)&lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_bias___closed__1_value;
static const lean_string_object lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_flag___closed__0_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 5, .m_capacity = 5, .m_length = 4, .m_data = "flag"};
static const lean_object* lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_flag___closed__0 = (const lean_object*)&lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_flag___closed__0_value;
static const lean_ctor_object lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_flag___closed__1_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*2 + 8, .m_other = 2, .m_tag = 0}, .m_objs = {((lean_object*)(((size_t)(5) << 1) | 1)),((lean_object*)&lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_flag___closed__0_value),LEAN_SCALAR_PTR_LITERAL(2, 1, 0, 0, 0, 0, 0, 0)}};
static const lean_object* lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_flag___closed__1 = (const lean_object*)&lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_flag___closed__1_value;
LEAN_EXPORT const lean_object* lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_flag = (const lean_object*)&lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_flag___closed__1_value;
static const lean_string_object lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_gate___closed__0_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 5, .m_capacity = 5, .m_length = 4, .m_data = "gate"};
static const lean_object* lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_gate___closed__0 = (const lean_object*)&lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_gate___closed__0_value;
static const lean_ctor_object lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_gate___closed__1_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*2 + 8, .m_other = 2, .m_tag = 0}, .m_objs = {((lean_object*)(((size_t)(6) << 1) | 1)),((lean_object*)&lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_gate___closed__0_value),LEAN_SCALAR_PTR_LITERAL(0, 1, 0, 0, 0, 0, 0, 0)}};
static const lean_object* lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_gate___closed__1 = (const lean_object*)&lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_gate___closed__1_value;
LEAN_EXPORT const lean_object* lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_gate = (const lean_object*)&lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_gate___closed__1_value;
static const lean_string_object lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_scratch___closed__0_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 8, .m_capacity = 8, .m_length = 7, .m_data = "scratch"};
static const lean_object* lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_scratch___closed__0 = (const lean_object*)&lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_scratch___closed__0_value;
static const lean_ctor_object lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_scratch___closed__1_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*2 + 8, .m_other = 2, .m_tag = 0}, .m_objs = {((lean_object*)(((size_t)(7) << 1) | 1)),((lean_object*)&lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_scratch___closed__0_value),LEAN_SCALAR_PTR_LITERAL(1, 0, 0, 0, 0, 0, 0, 0)}};
static const lean_object* lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_scratch___closed__1 = (const lean_object*)&lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_scratch___closed__1_value;
LEAN_EXPORT const lean_object* lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_scratch = (const lean_object*)&lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_scratch___closed__1_value;
static const lean_ctor_object lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_entry___closed__0_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*2 + 0, .m_other = 2, .m_tag = 1}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_scratch___closed__1_value),((lean_object*)(((size_t)(0) << 1) | 1))}};
static const lean_object* lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_entry___closed__0 = (const lean_object*)&lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_entry___closed__0_value;
static const lean_ctor_object lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_entry___closed__1_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*2 + 0, .m_other = 2, .m_tag = 1}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_gate___closed__1_value),((lean_object*)&lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_entry___closed__0_value)}};
static const lean_object* lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_entry___closed__1 = (const lean_object*)&lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_entry___closed__1_value;
static const lean_ctor_object lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_entry___closed__2_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*2 + 0, .m_other = 2, .m_tag = 1}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_flag___closed__1_value),((lean_object*)&lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_entry___closed__1_value)}};
static const lean_object* lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_entry___closed__2 = (const lean_object*)&lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_entry___closed__2_value;
static const lean_ctor_object lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_entry___closed__3_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*2 + 0, .m_other = 2, .m_tag = 1}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_bias___closed__1_value),((lean_object*)&lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_entry___closed__2_value)}};
static const lean_object* lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_entry___closed__3 = (const lean_object*)&lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_entry___closed__3_value;
static const lean_ctor_object lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_entry___closed__4_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*2 + 0, .m_other = 2, .m_tag = 1}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_counter___closed__1_value),((lean_object*)&lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_entry___closed__3_value)}};
static const lean_object* lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_entry___closed__4 = (const lean_object*)&lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_entry___closed__4_value;
static const lean_ctor_object lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_entry___closed__5_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*2 + 0, .m_other = 2, .m_tag = 1}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_y___closed__1_value),((lean_object*)&lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_entry___closed__4_value)}};
static const lean_object* lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_entry___closed__5 = (const lean_object*)&lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_entry___closed__5_value;
static const lean_ctor_object lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_entry___closed__6_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*2 + 0, .m_other = 2, .m_tag = 1}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_x___closed__1_value),((lean_object*)&lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_entry___closed__5_value)}};
static const lean_object* lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_entry___closed__6 = (const lean_object*)&lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_entry___closed__6_value;
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_entry;
static const lean_ctor_object lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_queryEnv___closed__0_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*0 + 8, .m_other = 0, .m_tag = 1}, .m_objs = {LEAN_SCALAR_PTR_LITERAL(0, 0, 0, 0, 0, 0, 0, 0)}};
static const lean_object* lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_queryEnv___closed__0 = (const lean_object*)&lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_queryEnv___closed__0_value;
static lean_once_cell_t lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_queryEnv___closed__1_once = LEAN_ONCE_CELL_INITIALIZER;
static lean_object* lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_queryEnv___closed__1;
static lean_once_cell_t lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_queryEnv___closed__2_once = LEAN_ONCE_CELL_INITIALIZER;
static lean_object* lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_queryEnv___closed__2;
static const lean_string_object lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_queryEnv___closed__3_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 4, .m_capacity = 4, .m_length = 3, .m_data = "i_4"};
static const lean_object* lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_queryEnv___closed__3 = (const lean_object*)&lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_queryEnv___closed__3_value;
static const lean_string_object lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_queryEnv___closed__4_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 4, .m_capacity = 4, .m_length = 3, .m_data = "i_5"};
static const lean_object* lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_queryEnv___closed__4 = (const lean_object*)&lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_queryEnv___closed__4_value;
static const lean_string_object lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_queryEnv___closed__5_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 4, .m_capacity = 4, .m_length = 3, .m_data = "i_9"};
static const lean_object* lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_queryEnv___closed__5 = (const lean_object*)&lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_queryEnv___closed__5_value;
static const lean_string_object lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_queryEnv___closed__6_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 5, .m_capacity = 5, .m_length = 4, .m_data = "i_12"};
static const lean_object* lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_queryEnv___closed__6 = (const lean_object*)&lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_queryEnv___closed__6_value;
static const lean_string_object lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_queryEnv___closed__7_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 5, .m_capacity = 5, .m_length = 4, .m_data = "i_19"};
static const lean_object* lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_queryEnv___closed__7 = (const lean_object*)&lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_queryEnv___closed__7_value;
static lean_once_cell_t lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_queryEnv___closed__8_once = LEAN_ONCE_CELL_INITIALIZER;
static lean_object* lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_queryEnv___closed__8;
static lean_once_cell_t lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_queryEnv___closed__9_once = LEAN_ONCE_CELL_INITIALIZER;
static lean_object* lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_queryEnv___closed__9;
static lean_once_cell_t lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_queryEnv___closed__10_once = LEAN_ONCE_CELL_INITIALIZER;
static lean_object* lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_queryEnv___closed__10;
static lean_once_cell_t lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_queryEnv___closed__11_once = LEAN_ONCE_CELL_INITIALIZER;
static lean_object* lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_queryEnv___closed__11;
static lean_once_cell_t lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_queryEnv___closed__12_once = LEAN_ONCE_CELL_INITIALIZER;
static lean_object* lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_queryEnv___closed__12;
static lean_once_cell_t lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_queryEnv___closed__13_once = LEAN_ONCE_CELL_INITIALIZER;
static lean_object* lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_queryEnv___closed__13;
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_queryEnv(lean_object*, lean_object*, lean_object*, uint8_t);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_queryEnv___boxed(lean_object*, lean_object*, lean_object*, lean_object*);
static const lean_ctor_object lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_program___closed__0_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 2}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_x___closed__0_value)}};
static const lean_object* lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_program___closed__0 = (const lean_object*)&lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_program___closed__0_value;
static lean_once_cell_t lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_program___closed__1_once = LEAN_ONCE_CELL_INITIALIZER;
static lean_object* lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_program___closed__1;
static lean_once_cell_t lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_program___closed__2_once = LEAN_ONCE_CELL_INITIALIZER;
static lean_object* lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_program___closed__2;
static const lean_ctor_object lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_program___closed__3_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 2}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_counter___closed__0_value)}};
static const lean_object* lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_program___closed__3 = (const lean_object*)&lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_program___closed__3_value;
static const lean_ctor_object lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_program___closed__4_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*2 + 0, .m_other = 2, .m_tag = 5}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_program___closed__3_value),((lean_object*)&lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_program___closed__0_value)}};
static const lean_object* lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_program___closed__4 = (const lean_object*)&lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_program___closed__4_value;
static const lean_ctor_object lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_program___closed__5_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 2}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_y___closed__0_value)}};
static const lean_object* lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_program___closed__5 = (const lean_object*)&lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_program___closed__5_value;
static const lean_ctor_object lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_program___closed__6_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*2 + 0, .m_other = 2, .m_tag = 5}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_program___closed__3_value),((lean_object*)&lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_program___closed__5_value)}};
static const lean_object* lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_program___closed__6 = (const lean_object*)&lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_program___closed__6_value;
static const lean_ctor_object lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_program___closed__7_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 2}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_bias___closed__0_value)}};
static const lean_object* lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_program___closed__7 = (const lean_object*)&lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_program___closed__7_value;
static const lean_ctor_object lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_program___closed__8_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*2 + 0, .m_other = 2, .m_tag = 5}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_program___closed__3_value),((lean_object*)&lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_program___closed__7_value)}};
static const lean_object* lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_program___closed__8 = (const lean_object*)&lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_program___closed__8_value;
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_program;
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_stateOnly;
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_returnsOnly;
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_observesCounter;
static const lean_ctor_object lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_boolProgram___closed__0_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 3}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_gate___closed__0_value)}};
static const lean_object* lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_boolProgram___closed__0 = (const lean_object*)&lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_boolProgram___closed__0_value;
static const lean_ctor_object lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_boolProgram___closed__1_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*0 + 8, .m_other = 0, .m_tag = 1}, .m_objs = {LEAN_SCALAR_PTR_LITERAL(1, 0, 0, 0, 0, 0, 0, 0)}};
static const lean_object* lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_boolProgram___closed__1 = (const lean_object*)&lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_boolProgram___closed__1_value;
static const lean_ctor_object lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_boolProgram___closed__2_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*0 + 8, .m_other = 0, .m_tag = 1}, .m_objs = {LEAN_SCALAR_PTR_LITERAL(0, 0, 0, 0, 0, 0, 0, 0)}};
static const lean_object* lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_boolProgram___closed__2 = (const lean_object*)&lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_boolProgram___closed__2_value;
static const lean_ctor_object lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_boolProgram___closed__3_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 3}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_flag___closed__0_value)}};
static const lean_object* lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_boolProgram___closed__3 = (const lean_object*)&lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_boolProgram___closed__3_value;
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_boolProgram;
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_evaluate(uint8_t, lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_evaluate___boxed(lean_object*, lean_object*, lean_object*, lean_object*, lean_object*);
static lean_once_cell_t lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_concretePair___closed__0_once = LEAN_ONCE_CELL_INITIALIZER;
static lean_object* lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_concretePair___closed__0;
static lean_once_cell_t lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_concretePair___closed__1_once = LEAN_ONCE_CELL_INITIALIZER;
static lean_object* lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_concretePair___closed__1;
static lean_once_cell_t lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_concretePair___closed__2_once = LEAN_ONCE_CELL_INITIALIZER;
static lean_object* lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_concretePair___closed__2;
static lean_once_cell_t lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_concretePair___closed__3_once = LEAN_ONCE_CELL_INITIALIZER;
static lean_object* lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_concretePair___closed__3;
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_concretePair;
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_sourceEnv(lean_object*, lean_object*, uint8_t);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_sourceEnv___boxed(lean_object*, lean_object*, lean_object*);
static lean_once_cell_t lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_replay___closed__0_once = LEAN_ONCE_CELL_INITIALIZER;
static lean_object* lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_replay___closed__0;
static lean_once_cell_t lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_replay___closed__1_once = LEAN_ONCE_CELL_INITIALIZER;
static lean_object* lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_replay___closed__1;
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_replay;
static lean_once_cell_t lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_scaledProgram___closed__0_once = LEAN_ONCE_CELL_INITIALIZER;
static lean_object* lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_scaledProgram___closed__0;
static lean_once_cell_t lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_scaledProgram___closed__1_once = LEAN_ONCE_CELL_INITIALIZER;
static lean_object* lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_scaledProgram___closed__1;
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_scaledProgram;
static const lean_string_object lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_variableProduct___closed__0_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 2, .m_capacity = 2, .m_length = 1, .m_data = "x"};
static const lean_object* lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_variableProduct___closed__0 = (const lean_object*)&lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_variableProduct___closed__0_value;
static const lean_ctor_object lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_variableProduct___closed__1_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 2}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_variableProduct___closed__0_value)}};
static const lean_object* lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_variableProduct___closed__1 = (const lean_object*)&lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_variableProduct___closed__1_value;
static const lean_ctor_object lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_variableProduct___closed__2_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 2}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_y___closed__0_value)}};
static const lean_object* lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_variableProduct___closed__2 = (const lean_object*)&lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_variableProduct___closed__2_value;
static const lean_ctor_object lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_variableProduct___closed__3_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*2 + 0, .m_other = 2, .m_tag = 8}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_variableProduct___closed__1_value),((lean_object*)&lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_variableProduct___closed__2_value)}};
static const lean_object* lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_variableProduct___closed__3 = (const lean_object*)&lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_variableProduct___closed__3_value;
LEAN_EXPORT const lean_object* lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_variableProduct = (const lean_object*)&lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_variableProduct___closed__3_value;
static lean_object* _init_lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_entry(void){
_start:
{
lean_object* v___x_71_; lean_object* v_id_72_; lean_object* v___x_73_; lean_object* v_id_74_; lean_object* v___x_75_; lean_object* v_id_76_; lean_object* v___x_77_; lean_object* v_id_78_; lean_object* v___x_79_; lean_object* v_id_80_; lean_object* v___x_81_; lean_object* v_id_82_; lean_object* v___x_83_; lean_object* v_id_84_; lean_object* v___x_85_; lean_object* v___x_86_; lean_object* v___x_87_; lean_object* v___x_88_; lean_object* v___x_89_; lean_object* v___x_90_; lean_object* v___x_91_; lean_object* v___x_92_; lean_object* v___x_93_; lean_object* v___x_94_; lean_object* v___x_95_; lean_object* v___x_96_; lean_object* v___x_97_; lean_object* v___x_98_; lean_object* v___x_99_; lean_object* v___x_100_; 
v___x_71_ = ((lean_object*)(lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_x));
v_id_72_ = lean_ctor_get(v___x_71_, 0);
v___x_73_ = ((lean_object*)(lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_y));
v_id_74_ = lean_ctor_get(v___x_73_, 0);
v___x_75_ = ((lean_object*)(lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_counter));
v_id_76_ = lean_ctor_get(v___x_75_, 0);
v___x_77_ = ((lean_object*)(lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_bias));
v_id_78_ = lean_ctor_get(v___x_77_, 0);
v___x_79_ = ((lean_object*)(lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_flag));
v_id_80_ = lean_ctor_get(v___x_79_, 0);
v___x_81_ = ((lean_object*)(lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_gate));
v_id_82_ = lean_ctor_get(v___x_81_, 0);
v___x_83_ = ((lean_object*)(lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_scratch));
v_id_84_ = lean_ctor_get(v___x_83_, 0);
v___x_85_ = lean_box(0);
v___x_86_ = ((lean_object*)(lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_entry___closed__6));
lean_inc(v_id_84_);
v___x_87_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v___x_87_, 0, v_id_84_);
lean_ctor_set(v___x_87_, 1, v___x_85_);
lean_inc_n(v_id_82_, 2);
v___x_88_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v___x_88_, 0, v_id_82_);
lean_ctor_set(v___x_88_, 1, v___x_87_);
lean_inc_n(v_id_80_, 2);
v___x_89_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v___x_89_, 0, v_id_80_);
lean_ctor_set(v___x_89_, 1, v___x_88_);
lean_inc_n(v_id_78_, 2);
v___x_90_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v___x_90_, 0, v_id_78_);
lean_ctor_set(v___x_90_, 1, v___x_89_);
lean_inc_n(v_id_76_, 2);
v___x_91_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v___x_91_, 0, v_id_76_);
lean_ctor_set(v___x_91_, 1, v___x_90_);
lean_inc_n(v_id_74_, 2);
v___x_92_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v___x_92_, 0, v_id_74_);
lean_ctor_set(v___x_92_, 1, v___x_91_);
lean_inc_n(v_id_72_, 2);
v___x_93_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v___x_93_, 0, v_id_72_);
lean_ctor_set(v___x_93_, 1, v___x_92_);
v___x_94_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v___x_94_, 0, v_id_82_);
lean_ctor_set(v___x_94_, 1, v___x_85_);
v___x_95_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v___x_95_, 0, v_id_80_);
lean_ctor_set(v___x_95_, 1, v___x_94_);
v___x_96_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v___x_96_, 0, v_id_78_);
lean_ctor_set(v___x_96_, 1, v___x_95_);
v___x_97_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v___x_97_, 0, v_id_76_);
lean_ctor_set(v___x_97_, 1, v___x_96_);
v___x_98_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v___x_98_, 0, v_id_74_);
lean_ctor_set(v___x_98_, 1, v___x_97_);
v___x_99_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v___x_99_, 0, v_id_72_);
lean_ctor_set(v___x_99_, 1, v___x_98_);
v___x_100_ = lean_alloc_ctor(0, 3, 0);
lean_ctor_set(v___x_100_, 0, v___x_86_);
lean_ctor_set(v___x_100_, 1, v___x_93_);
lean_ctor_set(v___x_100_, 2, v___x_99_);
return v___x_100_;
}
}
static lean_object* _init_lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_queryEnv___closed__1(void){
_start:
{
lean_object* v___x_103_; lean_object* v___x_104_; 
v___x_103_ = lean_unsigned_to_nat(0u);
v___x_104_ = lean_nat_to_int(v___x_103_);
return v___x_104_;
}
}
static lean_object* _init_lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_queryEnv___closed__2(void){
_start:
{
lean_object* v___x_105_; lean_object* v___x_106_; 
v___x_105_ = lean_obj_once(&lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_queryEnv___closed__1, &lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_queryEnv___closed__1_once, _init_lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_queryEnv___closed__1);
v___x_106_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v___x_106_, 0, v___x_105_);
return v___x_106_;
}
}
static lean_object* _init_lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_queryEnv___closed__8(void){
_start:
{
lean_object* v___x_112_; lean_object* v___x_113_; 
v___x_112_ = lean_unsigned_to_nat(2u);
v___x_113_ = lean_nat_to_int(v___x_112_);
return v___x_113_;
}
}
static lean_object* _init_lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_queryEnv___closed__9(void){
_start:
{
lean_object* v___x_114_; lean_object* v___x_115_; 
v___x_114_ = lean_obj_once(&lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_queryEnv___closed__8, &lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_queryEnv___closed__8_once, _init_lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_queryEnv___closed__8);
v___x_115_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v___x_115_, 0, v___x_114_);
return v___x_115_;
}
}
static lean_object* _init_lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_queryEnv___closed__10(void){
_start:
{
lean_object* v___x_116_; lean_object* v___x_117_; 
v___x_116_ = lean_unsigned_to_nat(10u);
v___x_117_ = lean_nat_to_int(v___x_116_);
return v___x_117_;
}
}
static lean_object* _init_lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_queryEnv___closed__11(void){
_start:
{
lean_object* v___x_118_; lean_object* v___x_119_; 
v___x_118_ = lean_obj_once(&lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_queryEnv___closed__10, &lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_queryEnv___closed__10_once, _init_lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_queryEnv___closed__10);
v___x_119_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v___x_119_, 0, v___x_118_);
return v___x_119_;
}
}
static lean_object* _init_lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_queryEnv___closed__12(void){
_start:
{
lean_object* v___x_120_; lean_object* v___x_121_; 
v___x_120_ = lean_unsigned_to_nat(3u);
v___x_121_ = lean_nat_to_int(v___x_120_);
return v___x_121_;
}
}
static lean_object* _init_lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_queryEnv___closed__13(void){
_start:
{
lean_object* v___x_122_; lean_object* v___x_123_; 
v___x_122_ = lean_obj_once(&lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_queryEnv___closed__12, &lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_queryEnv___closed__12_once, _init_lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_queryEnv___closed__12);
v___x_123_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v___x_123_, 0, v___x_122_);
return v___x_123_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_queryEnv(lean_object* v_left_124_, lean_object* v_right_125_, lean_object* v_x_126_, uint8_t v_x_127_){
_start:
{
lean_object* v___x_132_; uint8_t v___x_133_; 
v___x_132_ = ((lean_object*)(lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_queryEnv___closed__3));
v___x_133_ = lean_string_dec_eq(v_x_126_, v___x_132_);
if (v___x_133_ == 0)
{
lean_object* v___x_134_; uint8_t v___x_135_; 
lean_dec(v_left_124_);
v___x_134_ = ((lean_object*)(lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_queryEnv___closed__4));
v___x_135_ = lean_string_dec_eq(v_x_126_, v___x_134_);
if (v___x_135_ == 0)
{
lean_object* v___x_136_; uint8_t v___x_137_; 
lean_dec(v_right_125_);
v___x_136_ = ((lean_object*)(lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_x___closed__0));
v___x_137_ = lean_string_dec_eq(v_x_126_, v___x_136_);
if (v___x_137_ == 0)
{
lean_object* v___x_138_; uint8_t v___x_139_; 
v___x_138_ = ((lean_object*)(lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_queryEnv___closed__5));
v___x_139_ = lean_string_dec_eq(v_x_126_, v___x_138_);
if (v___x_139_ == 0)
{
lean_object* v___x_140_; uint8_t v___x_141_; 
v___x_140_ = ((lean_object*)(lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_queryEnv___closed__6));
v___x_141_ = lean_string_dec_eq(v_x_126_, v___x_140_);
if (v___x_141_ == 0)
{
lean_object* v___x_142_; uint8_t v___x_143_; 
v___x_142_ = ((lean_object*)(lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_queryEnv___closed__7));
v___x_143_ = lean_string_dec_eq(v_x_126_, v___x_142_);
if (v___x_143_ == 0)
{
if (v_x_127_ == 0)
{
goto v___jp_130_;
}
else
{
goto v___jp_128_;
}
}
else
{
if (v_x_127_ == 0)
{
goto v___jp_130_;
}
else
{
lean_object* v___x_144_; 
v___x_144_ = lean_alloc_ctor(1, 0, 1);
lean_ctor_set_uint8(v___x_144_, 0, v___x_143_);
return v___x_144_;
}
}
}
else
{
if (v_x_127_ == 0)
{
lean_object* v___x_145_; 
v___x_145_ = lean_obj_once(&lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_queryEnv___closed__9, &lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_queryEnv___closed__9_once, _init_lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_queryEnv___closed__9);
return v___x_145_;
}
else
{
goto v___jp_128_;
}
}
}
else
{
if (v_x_127_ == 0)
{
lean_object* v___x_146_; 
v___x_146_ = lean_obj_once(&lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_queryEnv___closed__11, &lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_queryEnv___closed__11_once, _init_lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_queryEnv___closed__11);
return v___x_146_;
}
else
{
goto v___jp_128_;
}
}
}
else
{
if (v_x_127_ == 0)
{
lean_object* v___x_147_; 
v___x_147_ = lean_obj_once(&lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_queryEnv___closed__13, &lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_queryEnv___closed__13_once, _init_lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_queryEnv___closed__13);
return v___x_147_;
}
else
{
goto v___jp_128_;
}
}
}
else
{
if (v_x_127_ == 0)
{
lean_object* v___x_148_; 
v___x_148_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v___x_148_, 0, v_right_125_);
return v___x_148_;
}
else
{
lean_dec(v_right_125_);
goto v___jp_128_;
}
}
}
else
{
lean_dec(v_right_125_);
if (v_x_127_ == 0)
{
lean_object* v___x_149_; 
v___x_149_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v___x_149_, 0, v_left_124_);
return v___x_149_;
}
else
{
lean_dec(v_left_124_);
goto v___jp_128_;
}
}
v___jp_128_:
{
lean_object* v___x_129_; 
v___x_129_ = ((lean_object*)(lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_queryEnv___closed__0));
return v___x_129_;
}
v___jp_130_:
{
lean_object* v___x_131_; 
v___x_131_ = lean_obj_once(&lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_queryEnv___closed__2, &lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_queryEnv___closed__2_once, _init_lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_queryEnv___closed__2);
return v___x_131_;
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_queryEnv___boxed(lean_object* v_left_150_, lean_object* v_right_151_, lean_object* v_x_152_, lean_object* v_x_153_){
_start:
{
uint8_t v_x_268__boxed_154_; lean_object* v_res_155_; 
v_x_268__boxed_154_ = lean_unbox(v_x_153_);
v_res_155_ = lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_queryEnv(v_left_150_, v_right_151_, v_x_152_, v_x_268__boxed_154_);
lean_dec_ref(v_x_152_);
return v_res_155_;
}
}
static lean_object* _init_lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_program___closed__1(void){
_start:
{
lean_object* v___x_158_; lean_object* v___x_159_; 
v___x_158_ = lean_obj_once(&lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_queryEnv___closed__1, &lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_queryEnv___closed__1_once, _init_lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_queryEnv___closed__1);
v___x_159_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v___x_159_, 0, v___x_158_);
return v___x_159_;
}
}
static lean_object* _init_lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_program___closed__2(void){
_start:
{
lean_object* v___x_160_; lean_object* v___x_161_; lean_object* v___x_162_; 
v___x_160_ = lean_obj_once(&lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_program___closed__1, &lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_program___closed__1_once, _init_lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_program___closed__1);
v___x_161_ = ((lean_object*)(lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_program___closed__0));
v___x_162_ = lean_alloc_ctor(11, 2, 0);
lean_ctor_set(v___x_162_, 0, v___x_161_);
lean_ctor_set(v___x_162_, 1, v___x_160_);
return v___x_162_;
}
}
static lean_object* _init_lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_program(void){
_start:
{
lean_object* v___x_178_; lean_object* v_id_179_; uint8_t v___x_180_; lean_object* v___x_181_; lean_object* v___x_182_; lean_object* v___x_183_; lean_object* v___x_184_; lean_object* v___x_185_; lean_object* v___x_186_; lean_object* v___x_187_; lean_object* v___x_188_; lean_object* v___x_189_; 
v___x_178_ = ((lean_object*)(lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_counter));
v_id_179_ = lean_ctor_get(v___x_178_, 0);
v___x_180_ = 0;
v___x_181_ = lean_obj_once(&lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_program___closed__2, &lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_program___closed__2_once, _init_lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_program___closed__2);
lean_inc(v_id_179_);
v___x_182_ = lean_alloc_ctor(1, 1, 0);
lean_ctor_set(v___x_182_, 0, v_id_179_);
v___x_183_ = ((lean_object*)(lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_program___closed__4));
lean_inc_ref(v___x_182_);
v___x_184_ = lean_alloc_ctor(1, 2, 1);
lean_ctor_set(v___x_184_, 0, v___x_182_);
lean_ctor_set(v___x_184_, 1, v___x_183_);
lean_ctor_set_uint8(v___x_184_, sizeof(void*)*2, v___x_180_);
v___x_185_ = ((lean_object*)(lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_program___closed__6));
v___x_186_ = lean_alloc_ctor(1, 2, 1);
lean_ctor_set(v___x_186_, 0, v___x_182_);
lean_ctor_set(v___x_186_, 1, v___x_185_);
lean_ctor_set_uint8(v___x_186_, sizeof(void*)*2, v___x_180_);
v___x_187_ = lean_alloc_ctor(3, 3, 0);
lean_ctor_set(v___x_187_, 0, v___x_181_);
lean_ctor_set(v___x_187_, 1, v___x_184_);
lean_ctor_set(v___x_187_, 2, v___x_186_);
v___x_188_ = ((lean_object*)(lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_program___closed__8));
v___x_189_ = lean_alloc_ctor(0, 2, 0);
lean_ctor_set(v___x_189_, 0, v___x_187_);
lean_ctor_set(v___x_189_, 1, v___x_188_);
return v___x_189_;
}
}
static lean_object* _init_lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_stateOnly(void){
_start:
{
lean_object* v___x_190_; lean_object* v_body_191_; lean_object* v___x_192_; lean_object* v___x_193_; 
v___x_190_ = lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_program;
v_body_191_ = lean_ctor_get(v___x_190_, 0);
v___x_192_ = lean_obj_once(&lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_program___closed__1, &lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_program___closed__1_once, _init_lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_program___closed__1);
lean_inc(v_body_191_);
v___x_193_ = lean_alloc_ctor(0, 2, 0);
lean_ctor_set(v___x_193_, 0, v_body_191_);
lean_ctor_set(v___x_193_, 1, v___x_192_);
return v___x_193_;
}
}
static lean_object* _init_lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_returnsOnly(void){
_start:
{
lean_object* v___x_194_; 
v___x_194_ = lean_box(0);
return v___x_194_;
}
}
static lean_object* _init_lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_observesCounter(void){
_start:
{
lean_object* v___x_195_; lean_object* v_id_196_; uint8_t v___x_197_; lean_object* v___x_198_; lean_object* v___x_199_; lean_object* v___x_200_; 
v___x_195_ = ((lean_object*)(lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_counter));
v_id_196_ = lean_ctor_get(v___x_195_, 0);
v___x_197_ = 0;
lean_inc(v_id_196_);
v___x_198_ = lean_alloc_ctor(0, 1, 1);
lean_ctor_set(v___x_198_, 0, v_id_196_);
lean_ctor_set_uint8(v___x_198_, sizeof(void*)*1, v___x_197_);
v___x_199_ = lean_box(0);
v___x_200_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v___x_200_, 0, v___x_198_);
lean_ctor_set(v___x_200_, 1, v___x_199_);
return v___x_200_;
}
}
static lean_object* _init_lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_boolProgram(void){
_start:
{
lean_object* v___x_209_; lean_object* v_id_210_; uint8_t v___x_211_; lean_object* v___x_212_; lean_object* v___x_213_; lean_object* v___x_214_; lean_object* v___x_215_; lean_object* v___x_216_; lean_object* v___x_217_; lean_object* v___x_218_; lean_object* v___x_219_; lean_object* v___x_220_; 
v___x_209_ = ((lean_object*)(lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_flag));
v_id_210_ = lean_ctor_get(v___x_209_, 0);
v___x_211_ = 1;
v___x_212_ = ((lean_object*)(lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_boolProgram___closed__0));
lean_inc(v_id_210_);
v___x_213_ = lean_alloc_ctor(1, 1, 0);
lean_ctor_set(v___x_213_, 0, v_id_210_);
v___x_214_ = ((lean_object*)(lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_boolProgram___closed__1));
lean_inc_ref(v___x_213_);
v___x_215_ = lean_alloc_ctor(1, 2, 1);
lean_ctor_set(v___x_215_, 0, v___x_213_);
lean_ctor_set(v___x_215_, 1, v___x_214_);
lean_ctor_set_uint8(v___x_215_, sizeof(void*)*2, v___x_211_);
v___x_216_ = ((lean_object*)(lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_boolProgram___closed__2));
v___x_217_ = lean_alloc_ctor(1, 2, 1);
lean_ctor_set(v___x_217_, 0, v___x_213_);
lean_ctor_set(v___x_217_, 1, v___x_216_);
lean_ctor_set_uint8(v___x_217_, sizeof(void*)*2, v___x_211_);
v___x_218_ = lean_alloc_ctor(3, 3, 0);
lean_ctor_set(v___x_218_, 0, v___x_212_);
lean_ctor_set(v___x_218_, 1, v___x_215_);
lean_ctor_set(v___x_218_, 2, v___x_217_);
v___x_219_ = ((lean_object*)(lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_boolProgram___closed__3));
v___x_220_ = lean_alloc_ctor(0, 2, 0);
lean_ctor_set(v___x_220_, 0, v___x_218_);
lean_ctor_set(v___x_220_, 1, v___x_219_);
return v___x_220_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_evaluate(uint8_t v_sort_221_, lean_object* v_program_222_, lean_object* v_contract_223_, lean_object* v_factor_224_, lean_object* v_valuation_225_){
_start:
{
lean_object* v___x_226_; lean_object* v___x_227_; 
v___x_226_ = lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_entry;
v___x_227_ = lp_llmlangLogosBinding_LLMLang_ProgramRelationalQuery_compileRelationalQuery(v_sort_221_, v_program_222_, v_contract_223_, v___x_226_, v_factor_224_);
if (lean_obj_tag(v___x_227_) == 0)
{
lean_object* v___x_228_; 
lean_dec_ref(v_valuation_225_);
v___x_228_ = lean_box(0);
return v___x_228_;
}
else
{
lean_object* v_val_229_; lean_object* v___x_231_; uint8_t v_isShared_232_; uint8_t v_isSharedCheck_241_; 
v_val_229_ = lean_ctor_get(v___x_227_, 0);
v_isSharedCheck_241_ = !lean_is_exclusive(v___x_227_);
if (v_isSharedCheck_241_ == 0)
{
v___x_231_ = v___x_227_;
v_isShared_232_ = v_isSharedCheck_241_;
goto v_resetjp_230_;
}
else
{
lean_inc(v_val_229_);
lean_dec(v___x_227_);
v___x_231_ = lean_box(0);
v_isShared_232_ = v_isSharedCheck_241_;
goto v_resetjp_230_;
}
v_resetjp_230_:
{
lean_object* v_formula_233_; uint8_t v___x_234_; lean_object* v___x_235_; uint8_t v_a_236_; lean_object* v___x_237_; lean_object* v___x_239_; 
v_formula_233_ = lean_ctor_get(v_val_229_, 1);
lean_inc_ref(v_formula_233_);
lean_dec(v_val_229_);
v___x_234_ = 1;
v___x_235_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_evalQuery(v___x_234_, v_formula_233_, v_valuation_225_);
v_a_236_ = lean_ctor_get_uint8(v___x_235_, 0);
lean_dec_ref(v___x_235_);
v___x_237_ = lean_box(v_a_236_);
if (v_isShared_232_ == 0)
{
lean_ctor_set(v___x_231_, 0, v___x_237_);
v___x_239_ = v___x_231_;
goto v_reusejp_238_;
}
else
{
lean_object* v_reuseFailAlloc_240_; 
v_reuseFailAlloc_240_ = lean_alloc_ctor(1, 1, 0);
lean_ctor_set(v_reuseFailAlloc_240_, 0, v___x_237_);
v___x_239_ = v_reuseFailAlloc_240_;
goto v_reusejp_238_;
}
v_reusejp_238_:
{
return v___x_239_;
}
}
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_evaluate___boxed(lean_object* v_sort_242_, lean_object* v_program_243_, lean_object* v_contract_244_, lean_object* v_factor_245_, lean_object* v_valuation_246_){
_start:
{
uint8_t v_sort_boxed_247_; lean_object* v_res_248_; 
v_sort_boxed_247_ = lean_unbox(v_sort_242_);
v_res_248_ = lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_evaluate(v_sort_boxed_247_, v_program_243_, v_contract_244_, v_factor_245_, v_valuation_246_);
return v_res_248_;
}
}
static lean_object* _init_lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_concretePair___closed__0(void){
_start:
{
lean_object* v___x_249_; lean_object* v___x_250_; 
v___x_249_ = lean_unsigned_to_nat(4u);
v___x_250_ = lean_nat_to_int(v___x_249_);
return v___x_250_;
}
}
static lean_object* _init_lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_concretePair___closed__1(void){
_start:
{
lean_object* v___x_251_; lean_object* v___x_252_; 
v___x_251_ = lean_obj_once(&lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_concretePair___closed__0, &lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_concretePair___closed__0_once, _init_lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_concretePair___closed__0);
v___x_252_ = lean_int_neg(v___x_251_);
return v___x_252_;
}
}
static lean_object* _init_lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_concretePair___closed__2(void){
_start:
{
lean_object* v___x_253_; lean_object* v___x_254_; 
v___x_253_ = lean_unsigned_to_nat(9u);
v___x_254_ = lean_nat_to_int(v___x_253_);
return v___x_254_;
}
}
static lean_object* _init_lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_concretePair___closed__3(void){
_start:
{
lean_object* v___x_255_; lean_object* v___x_256_; lean_object* v___x_257_; 
v___x_255_ = lean_obj_once(&lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_concretePair___closed__2, &lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_concretePair___closed__2_once, _init_lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_concretePair___closed__2);
v___x_256_ = lean_obj_once(&lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_concretePair___closed__1, &lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_concretePair___closed__1_once, _init_lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_concretePair___closed__1);
v___x_257_ = lean_alloc_closure((void*)(lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_queryEnv___boxed), 4, 2);
lean_closure_set(v___x_257_, 0, v___x_256_);
lean_closure_set(v___x_257_, 1, v___x_255_);
return v___x_257_;
}
}
static lean_object* _init_lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_concretePair(void){
_start:
{
lean_object* v___x_258_; lean_object* v_id_259_; uint8_t v___x_260_; lean_object* v___x_261_; lean_object* v___x_262_; lean_object* v___x_263_; lean_object* v___x_264_; 
v___x_258_ = ((lean_object*)(lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_x));
v_id_259_ = lean_ctor_get(v___x_258_, 0);
v___x_260_ = 0;
v___x_261_ = lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_program;
v___x_262_ = lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_observesCounter;
v___x_263_ = lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_entry;
lean_inc(v_id_259_);
v___x_264_ = lp_llmlangLogosBinding_LLMLang_ProgramRelationalQuery_compileRelationalQuery(v___x_260_, v___x_261_, v___x_262_, v___x_263_, v_id_259_);
if (lean_obj_tag(v___x_264_) == 0)
{
lean_object* v___x_265_; 
v___x_265_ = lean_box(0);
return v___x_265_;
}
else
{
lean_object* v___x_266_; lean_object* v___x_267_; lean_object* v___x_268_; 
lean_dec_ref_known(v___x_264_, 1);
v___x_266_ = lean_obj_once(&lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_concretePair___closed__3, &lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_concretePair___closed__3_once, _init_lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_concretePair___closed__3);
lean_inc(v_id_259_);
v___x_267_ = lp_llmlangLogosBinding_LLMLang_CanonicalQuerySymbols_pairedValuations___redArg(v___x_263_, v_id_259_, v___x_266_);
v___x_268_ = lp_llmlangLogosBinding_LLMLang_PairedObservationSemantics_observeConcretePair___redArg(v___x_260_, v___x_261_, v___x_262_, v___x_263_, v___x_267_);
return v___x_268_;
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_sourceEnv(lean_object* v_factorValue_269_, lean_object* v_x_270_, uint8_t v_x_271_){
_start:
{
lean_object* v___x_274_; uint8_t v___x_275_; 
v___x_274_ = ((lean_object*)(lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_x___closed__0));
v___x_275_ = lean_string_dec_eq(v_x_270_, v___x_274_);
if (v___x_275_ == 0)
{
lean_object* v___x_276_; uint8_t v___x_277_; 
lean_dec(v_factorValue_269_);
v___x_276_ = ((lean_object*)(lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_y___closed__0));
v___x_277_ = lean_string_dec_eq(v_x_270_, v___x_276_);
if (v___x_277_ == 0)
{
lean_object* v___x_278_; uint8_t v___x_279_; 
v___x_278_ = ((lean_object*)(lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_counter___closed__0));
v___x_279_ = lean_string_dec_eq(v_x_270_, v___x_278_);
if (v___x_279_ == 0)
{
lean_object* v___x_280_; uint8_t v___x_281_; 
v___x_280_ = ((lean_object*)(lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_bias___closed__0));
v___x_281_ = lean_string_dec_eq(v_x_270_, v___x_280_);
if (v___x_281_ == 0)
{
if (v_x_271_ == 0)
{
lean_object* v___x_282_; 
v___x_282_ = lean_obj_once(&lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_queryEnv___closed__2, &lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_queryEnv___closed__2_once, _init_lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_queryEnv___closed__2);
return v___x_282_;
}
else
{
goto v___jp_272_;
}
}
else
{
if (v_x_271_ == 0)
{
lean_object* v___x_283_; 
v___x_283_ = lean_obj_once(&lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_queryEnv___closed__9, &lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_queryEnv___closed__9_once, _init_lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_queryEnv___closed__9);
return v___x_283_;
}
else
{
goto v___jp_272_;
}
}
}
else
{
if (v_x_271_ == 0)
{
lean_object* v___x_284_; 
v___x_284_ = lean_obj_once(&lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_queryEnv___closed__11, &lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_queryEnv___closed__11_once, _init_lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_queryEnv___closed__11);
return v___x_284_;
}
else
{
goto v___jp_272_;
}
}
}
else
{
if (v_x_271_ == 0)
{
lean_object* v___x_285_; 
v___x_285_ = lean_obj_once(&lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_queryEnv___closed__13, &lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_queryEnv___closed__13_once, _init_lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_queryEnv___closed__13);
return v___x_285_;
}
else
{
goto v___jp_272_;
}
}
}
else
{
if (v_x_271_ == 0)
{
lean_object* v___x_286_; 
v___x_286_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v___x_286_, 0, v_factorValue_269_);
return v___x_286_;
}
else
{
lean_dec(v_factorValue_269_);
goto v___jp_272_;
}
}
v___jp_272_:
{
lean_object* v___x_273_; 
v___x_273_ = ((lean_object*)(lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_queryEnv___closed__0));
return v___x_273_;
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_sourceEnv___boxed(lean_object* v_factorValue_287_, lean_object* v_x_288_, lean_object* v_x_289_){
_start:
{
uint8_t v_x_185__boxed_290_; lean_object* v_res_291_; 
v_x_185__boxed_290_ = lean_unbox(v_x_289_);
v_res_291_ = lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_sourceEnv(v_factorValue_287_, v_x_288_, v_x_185__boxed_290_);
lean_dec_ref(v_x_288_);
return v_res_291_;
}
}
static lean_object* _init_lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_replay___closed__0(void){
_start:
{
lean_object* v___x_292_; lean_object* v___x_293_; 
v___x_292_ = lean_obj_once(&lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_concretePair___closed__1, &lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_concretePair___closed__1_once, _init_lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_concretePair___closed__1);
v___x_293_ = lean_alloc_closure((void*)(lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_sourceEnv___boxed), 3, 1);
lean_closure_set(v___x_293_, 0, v___x_292_);
return v___x_293_;
}
}
static lean_object* _init_lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_replay___closed__1(void){
_start:
{
lean_object* v___x_294_; lean_object* v___x_295_; 
v___x_294_ = lean_obj_once(&lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_concretePair___closed__2, &lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_concretePair___closed__2_once, _init_lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_concretePair___closed__2);
v___x_295_ = lean_alloc_closure((void*)(lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_sourceEnv___boxed), 3, 1);
lean_closure_set(v___x_295_, 0, v___x_294_);
return v___x_295_;
}
}
static lean_object* _init_lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_replay(void){
_start:
{
lean_object* v___x_296_; lean_object* v_id_297_; uint8_t v___x_298_; lean_object* v___x_299_; lean_object* v___x_300_; lean_object* v___x_301_; lean_object* v___x_302_; 
v___x_296_ = ((lean_object*)(lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_x));
v_id_297_ = lean_ctor_get(v___x_296_, 0);
v___x_298_ = 0;
v___x_299_ = lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_entry;
v___x_300_ = lean_obj_once(&lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_replay___closed__0, &lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_replay___closed__0_once, _init_lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_replay___closed__0);
v___x_301_ = lean_obj_once(&lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_replay___closed__1, &lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_replay___closed__1_once, _init_lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_replay___closed__1);
lean_inc(v_id_297_);
v___x_302_ = lp_llmlangLogosBinding_LLMLang_PairedObservationSemantics_PairedValuations_check(v___x_299_, v_id_297_, v___x_300_, v___x_301_);
if (lean_obj_tag(v___x_302_) == 0)
{
lean_object* v___x_303_; 
v___x_303_ = lean_box(0);
return v___x_303_;
}
else
{
lean_object* v_val_304_; lean_object* v___x_305_; lean_object* v___x_306_; lean_object* v___x_307_; 
v_val_304_ = lean_ctor_get(v___x_302_, 0);
lean_inc(v_val_304_);
lean_dec_ref_known(v___x_302_, 1);
v___x_305_ = lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_program;
v___x_306_ = lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_observesCounter;
lean_inc(v_id_297_);
v___x_307_ = lp_llmlangLogosBinding_LLMLang_ProgramRelationalQuery_compileRelationalQuery(v___x_298_, v___x_305_, v___x_306_, v___x_299_, v_id_297_);
if (lean_obj_tag(v___x_307_) == 0)
{
lean_object* v___x_308_; 
lean_dec(v_val_304_);
v___x_308_ = lean_box(0);
return v___x_308_;
}
else
{
lean_object* v_val_309_; lean_object* v___x_311_; uint8_t v_isShared_312_; uint8_t v_isSharedCheck_322_; 
v_val_309_ = lean_ctor_get(v___x_307_, 0);
v_isSharedCheck_322_ = !lean_is_exclusive(v___x_307_);
if (v_isSharedCheck_322_ == 0)
{
v___x_311_ = v___x_307_;
v_isShared_312_ = v_isSharedCheck_322_;
goto v_resetjp_310_;
}
else
{
lean_inc(v_val_309_);
lean_dec(v___x_307_);
v___x_311_ = lean_box(0);
v_isShared_312_ = v_isSharedCheck_322_;
goto v_resetjp_310_;
}
v_resetjp_310_:
{
lean_object* v_formula_313_; uint8_t v___x_314_; lean_object* v___x_315_; lean_object* v___x_316_; uint8_t v_a_317_; lean_object* v___x_318_; lean_object* v___x_320_; 
v_formula_313_ = lean_ctor_get(v_val_309_, 1);
lean_inc_ref(v_formula_313_);
lean_dec(v_val_309_);
v___x_314_ = 1;
lean_inc(v_id_297_);
v___x_315_ = lean_alloc_closure((void*)(lp_llmlangLogosBinding_LLMLang_CanonicalQuerySymbols_valuationForPair___boxed), 5, 3);
lean_closure_set(v___x_315_, 0, v___x_299_);
lean_closure_set(v___x_315_, 1, v_id_297_);
lean_closure_set(v___x_315_, 2, v_val_304_);
v___x_316_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_evalQuery(v___x_314_, v_formula_313_, v___x_315_);
v_a_317_ = lean_ctor_get_uint8(v___x_316_, 0);
lean_dec_ref(v___x_316_);
v___x_318_ = lean_box(v_a_317_);
if (v_isShared_312_ == 0)
{
lean_ctor_set(v___x_311_, 0, v___x_318_);
v___x_320_ = v___x_311_;
goto v_reusejp_319_;
}
else
{
lean_object* v_reuseFailAlloc_321_; 
v_reuseFailAlloc_321_ = lean_alloc_ctor(1, 1, 0);
lean_ctor_set(v_reuseFailAlloc_321_, 0, v___x_318_);
v___x_320_ = v_reuseFailAlloc_321_;
goto v_reusejp_319_;
}
v_reusejp_319_:
{
return v___x_320_;
}
}
}
}
}
}
static lean_object* _init_lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_scaledProgram___closed__0(void){
_start:
{
lean_object* v___x_323_; lean_object* v___x_324_; 
v___x_323_ = lean_obj_once(&lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_queryEnv___closed__12, &lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_queryEnv___closed__12_once, _init_lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_queryEnv___closed__12);
v___x_324_ = lean_int_neg(v___x_323_);
return v___x_324_;
}
}
static lean_object* _init_lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_scaledProgram___closed__1(void){
_start:
{
lean_object* v___x_325_; lean_object* v___x_326_; lean_object* v___x_327_; 
v___x_325_ = ((lean_object*)(lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_program___closed__3));
v___x_326_ = lean_obj_once(&lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_scaledProgram___closed__0, &lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_scaledProgram___closed__0_once, _init_lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_scaledProgram___closed__0);
v___x_327_ = lean_alloc_ctor(7, 2, 0);
lean_ctor_set(v___x_327_, 0, v___x_326_);
lean_ctor_set(v___x_327_, 1, v___x_325_);
return v___x_327_;
}
}
static lean_object* _init_lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_scaledProgram(void){
_start:
{
lean_object* v___x_328_; lean_object* v_body_329_; lean_object* v___x_330_; lean_object* v___x_331_; 
v___x_328_ = lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_program;
v_body_329_ = lean_ctor_get(v___x_328_, 0);
v___x_330_ = lean_obj_once(&lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_scaledProgram___closed__1, &lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_scaledProgram___closed__1_once, _init_lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_scaledProgram___closed__1);
lean_inc(v_body_329_);
v___x_331_ = lean_alloc_ctor(0, 2, 0);
lean_ctor_set(v___x_331_, 0, v_body_329_);
lean_ctor_set(v___x_331_, 1, v___x_330_);
return v___x_331_;
}
}
lean_object* initialize_Init(uint8_t builtin);
lean_object* initialize_Init(uint8_t builtin);
lean_object* initialize_llmlangLogosBinding_SolverRelationalQuery(uint8_t builtin);
void lean_initialize_runtime_module();
static bool _G_initialized = false;
LEAN_EXPORT lean_object* initialize_llmlangLogosBinding_ProgramRelationalQueryTests(uint8_t builtin) {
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
res = initialize_llmlangLogosBinding_SolverRelationalQuery(builtin);
if (lean_io_result_is_error(res)) return res;
lean_dec_ref(res);
lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_entry = _init_lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_entry();
lean_mark_persistent(lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_entry);
lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_program = _init_lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_program();
lean_mark_persistent(lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_program);
lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_stateOnly = _init_lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_stateOnly();
lean_mark_persistent(lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_stateOnly);
lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_returnsOnly = _init_lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_returnsOnly();
lean_mark_persistent(lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_returnsOnly);
lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_observesCounter = _init_lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_observesCounter();
lean_mark_persistent(lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_observesCounter);
lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_boolProgram = _init_lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_boolProgram();
lean_mark_persistent(lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_boolProgram);
lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_concretePair = _init_lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_concretePair();
lean_mark_persistent(lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_concretePair);
lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_replay = _init_lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_replay();
lean_mark_persistent(lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_replay);
lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_scaledProgram = _init_lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_scaledProgram();
lean_mark_persistent(lp_llmlangLogosBinding___private_ProgramRelationalQueryTests_0__LLMLang_ProgramRelationalQueryTests_scaledProgram);
return lean_io_result_mk_ok(lean_box(0));
}
#ifdef __cplusplus
}
#endif
