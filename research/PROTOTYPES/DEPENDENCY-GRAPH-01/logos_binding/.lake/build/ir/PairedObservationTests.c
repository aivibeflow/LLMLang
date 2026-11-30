// Lean compiler output
// Module: PairedObservationTests
// Imports: public import Init public meta import Init public import PairedObservationSemantics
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
lean_object* lp_llmlangLogosBinding_LLMLang_ProgramObservationSemantics_translateProgramObservations(uint8_t, lean_object*, lean_object*, lean_object*);
lean_object* lp_llmlangLogosBinding_LLMLang_PairedObservationSemantics_observeSymbolicPair___redArg(uint8_t, lean_object*, lean_object*, lean_object*);
uint8_t lean_string_dec_eq(lean_object*, lean_object*);
lean_object* lean_int_neg(lean_object*);
lean_object* lp_llmlangLogosBinding_LLMLang_PairedObservationSemantics_PairedValuations_check(lean_object*, lean_object*, lean_object*, lean_object*);
static const lean_string_object lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_x___closed__0_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 2, .m_capacity = 2, .m_length = 1, .m_data = "x"};
static const lean_object* lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_x___closed__0 = (const lean_object*)&lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_x___closed__0_value;
static const lean_ctor_object lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_x___closed__1_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*2 + 8, .m_other = 2, .m_tag = 0}, .m_objs = {((lean_object*)(((size_t)(1) << 1) | 1)),((lean_object*)&lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_x___closed__0_value),LEAN_SCALAR_PTR_LITERAL(0, 0, 0, 0, 0, 0, 0, 0)}};
static const lean_object* lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_x___closed__1 = (const lean_object*)&lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_x___closed__1_value;
LEAN_EXPORT const lean_object* lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_x = (const lean_object*)&lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_x___closed__1_value;
static const lean_string_object lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_y___closed__0_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 2, .m_capacity = 2, .m_length = 1, .m_data = "y"};
static const lean_object* lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_y___closed__0 = (const lean_object*)&lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_y___closed__0_value;
static const lean_ctor_object lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_y___closed__1_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*2 + 8, .m_other = 2, .m_tag = 0}, .m_objs = {((lean_object*)(((size_t)(2) << 1) | 1)),((lean_object*)&lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_y___closed__0_value),LEAN_SCALAR_PTR_LITERAL(0, 0, 0, 0, 0, 0, 0, 0)}};
static const lean_object* lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_y___closed__1 = (const lean_object*)&lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_y___closed__1_value;
LEAN_EXPORT const lean_object* lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_y = (const lean_object*)&lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_y___closed__1_value;
static const lean_string_object lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_gate___closed__0_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 5, .m_capacity = 5, .m_length = 4, .m_data = "gate"};
static const lean_object* lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_gate___closed__0 = (const lean_object*)&lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_gate___closed__0_value;
static const lean_ctor_object lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_gate___closed__1_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*2 + 8, .m_other = 2, .m_tag = 0}, .m_objs = {((lean_object*)(((size_t)(3) << 1) | 1)),((lean_object*)&lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_gate___closed__0_value),LEAN_SCALAR_PTR_LITERAL(0, 1, 0, 0, 0, 0, 0, 0)}};
static const lean_object* lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_gate___closed__1 = (const lean_object*)&lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_gate___closed__1_value;
LEAN_EXPORT const lean_object* lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_gate = (const lean_object*)&lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_gate___closed__1_value;
static const lean_string_object lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_counter___closed__0_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 8, .m_capacity = 8, .m_length = 7, .m_data = "counter"};
static const lean_object* lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_counter___closed__0 = (const lean_object*)&lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_counter___closed__0_value;
static const lean_ctor_object lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_counter___closed__1_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*2 + 8, .m_other = 2, .m_tag = 0}, .m_objs = {((lean_object*)(((size_t)(4) << 1) | 1)),((lean_object*)&lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_counter___closed__0_value),LEAN_SCALAR_PTR_LITERAL(2, 0, 0, 0, 0, 0, 0, 0)}};
static const lean_object* lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_counter___closed__1 = (const lean_object*)&lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_counter___closed__1_value;
LEAN_EXPORT const lean_object* lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_counter = (const lean_object*)&lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_counter___closed__1_value;
static const lean_string_object lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_bias___closed__0_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 5, .m_capacity = 5, .m_length = 4, .m_data = "bias"};
static const lean_object* lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_bias___closed__0 = (const lean_object*)&lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_bias___closed__0_value;
static const lean_ctor_object lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_bias___closed__1_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*2 + 8, .m_other = 2, .m_tag = 0}, .m_objs = {((lean_object*)(((size_t)(5) << 1) | 1)),((lean_object*)&lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_bias___closed__0_value),LEAN_SCALAR_PTR_LITERAL(1, 0, 0, 0, 0, 0, 0, 0)}};
static const lean_object* lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_bias___closed__1 = (const lean_object*)&lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_bias___closed__1_value;
LEAN_EXPORT const lean_object* lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_bias = (const lean_object*)&lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_bias___closed__1_value;
static const lean_string_object lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_hidden___closed__0_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 7, .m_capacity = 7, .m_length = 6, .m_data = "hidden"};
static const lean_object* lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_hidden___closed__0 = (const lean_object*)&lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_hidden___closed__0_value;
static const lean_ctor_object lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_hidden___closed__1_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*2 + 8, .m_other = 2, .m_tag = 0}, .m_objs = {((lean_object*)(((size_t)(6) << 1) | 1)),((lean_object*)&lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_hidden___closed__0_value),LEAN_SCALAR_PTR_LITERAL(0, 0, 0, 0, 0, 0, 0, 0)}};
static const lean_object* lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_hidden___closed__1 = (const lean_object*)&lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_hidden___closed__1_value;
LEAN_EXPORT const lean_object* lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_hidden = (const lean_object*)&lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_hidden___closed__1_value;
static const lean_ctor_object lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_entry___closed__0_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*2 + 0, .m_other = 2, .m_tag = 1}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_hidden___closed__1_value),((lean_object*)(((size_t)(0) << 1) | 1))}};
static const lean_object* lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_entry___closed__0 = (const lean_object*)&lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_entry___closed__0_value;
static const lean_ctor_object lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_entry___closed__1_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*2 + 0, .m_other = 2, .m_tag = 1}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_bias___closed__1_value),((lean_object*)&lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_entry___closed__0_value)}};
static const lean_object* lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_entry___closed__1 = (const lean_object*)&lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_entry___closed__1_value;
static const lean_ctor_object lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_entry___closed__2_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*2 + 0, .m_other = 2, .m_tag = 1}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_counter___closed__1_value),((lean_object*)&lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_entry___closed__1_value)}};
static const lean_object* lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_entry___closed__2 = (const lean_object*)&lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_entry___closed__2_value;
static const lean_ctor_object lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_entry___closed__3_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*2 + 0, .m_other = 2, .m_tag = 1}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_gate___closed__1_value),((lean_object*)&lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_entry___closed__2_value)}};
static const lean_object* lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_entry___closed__3 = (const lean_object*)&lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_entry___closed__3_value;
static const lean_ctor_object lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_entry___closed__4_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*2 + 0, .m_other = 2, .m_tag = 1}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_y___closed__1_value),((lean_object*)&lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_entry___closed__3_value)}};
static const lean_object* lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_entry___closed__4 = (const lean_object*)&lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_entry___closed__4_value;
static const lean_ctor_object lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_entry___closed__5_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*2 + 0, .m_other = 2, .m_tag = 1}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_x___closed__1_value),((lean_object*)&lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_entry___closed__4_value)}};
static const lean_object* lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_entry___closed__5 = (const lean_object*)&lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_entry___closed__5_value;
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_entry;
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_values(lean_object*, lean_object*, lean_object*, lean_object*, uint8_t, lean_object*, uint8_t);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_values___boxed(lean_object*, lean_object*, lean_object*, lean_object*, lean_object*, lean_object*, lean_object*);
static lean_once_cell_t lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_baseline___closed__0_once = LEAN_ONCE_CELL_INITIALIZER;
static lean_object* lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_baseline___closed__0;
static lean_once_cell_t lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_baseline___closed__1_once = LEAN_ONCE_CELL_INITIALIZER;
static lean_object* lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_baseline___closed__1;
static lean_once_cell_t lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_baseline___closed__2_once = LEAN_ONCE_CELL_INITIALIZER;
static lean_object* lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_baseline___closed__2;
static lean_once_cell_t lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_baseline___closed__3_once = LEAN_ONCE_CELL_INITIALIZER;
static lean_object* lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_baseline___closed__3;
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_baseline(lean_object*, uint8_t);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_baseline___boxed(lean_object*, lean_object*);
static lean_once_cell_t lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_intPair___closed__0_once = LEAN_ONCE_CELL_INITIALIZER;
static lean_object* lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_intPair___closed__0;
static lean_once_cell_t lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_intPair___closed__1_once = LEAN_ONCE_CELL_INITIALIZER;
static lean_object* lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_intPair___closed__1;
static lean_once_cell_t lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_intPair___closed__2_once = LEAN_ONCE_CELL_INITIALIZER;
static lean_object* lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_intPair___closed__2;
static lean_once_cell_t lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_intPair___closed__3_once = LEAN_ONCE_CELL_INITIALIZER;
static lean_object* lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_intPair___closed__3;
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_intPair;
static lean_once_cell_t lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_boolPair___closed__0_once = LEAN_ONCE_CELL_INITIALIZER;
static lean_object* lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_boolPair___closed__0;
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_boolPair;
static const lean_ctor_object lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_program___closed__0_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 2}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_x___closed__0_value)}};
static const lean_object* lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_program___closed__0 = (const lean_object*)&lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_program___closed__0_value;
static lean_once_cell_t lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_program___closed__1_once = LEAN_ONCE_CELL_INITIALIZER;
static lean_object* lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_program___closed__1;
static lean_once_cell_t lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_program___closed__2_once = LEAN_ONCE_CELL_INITIALIZER;
static lean_object* lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_program___closed__2;
static lean_once_cell_t lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_program___closed__3_once = LEAN_ONCE_CELL_INITIALIZER;
static lean_object* lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_program___closed__3;
static const lean_ctor_object lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_program___closed__4_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 3}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_gate___closed__0_value)}};
static const lean_object* lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_program___closed__4 = (const lean_object*)&lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_program___closed__4_value;
static lean_once_cell_t lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_program___closed__5_once = LEAN_ONCE_CELL_INITIALIZER;
static lean_object* lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_program___closed__5;
static const lean_ctor_object lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_program___closed__6_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 2}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_counter___closed__0_value)}};
static const lean_object* lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_program___closed__6 = (const lean_object*)&lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_program___closed__6_value;
static const lean_ctor_object lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_program___closed__7_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*2 + 0, .m_other = 2, .m_tag = 5}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_program___closed__6_value),((lean_object*)&lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_program___closed__0_value)}};
static const lean_object* lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_program___closed__7 = (const lean_object*)&lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_program___closed__7_value;
static const lean_ctor_object lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_program___closed__8_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 2}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_y___closed__0_value)}};
static const lean_object* lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_program___closed__8 = (const lean_object*)&lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_program___closed__8_value;
static const lean_ctor_object lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_program___closed__9_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*2 + 0, .m_other = 2, .m_tag = 5}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_program___closed__6_value),((lean_object*)&lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_program___closed__8_value)}};
static const lean_object* lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_program___closed__9 = (const lean_object*)&lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_program___closed__9_value;
static const lean_ctor_object lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_program___closed__10_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 2}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_bias___closed__0_value)}};
static const lean_object* lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_program___closed__10 = (const lean_object*)&lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_program___closed__10_value;
static const lean_ctor_object lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_program___closed__11_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*2 + 0, .m_other = 2, .m_tag = 5}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_program___closed__6_value),((lean_object*)&lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_program___closed__10_value)}};
static const lean_object* lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_program___closed__11 = (const lean_object*)&lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_program___closed__11_value;
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_program;
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_contract;
static lean_once_cell_t lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_symbolic___redArg___closed__0_once = LEAN_ONCE_CELL_INITIALIZER;
static lean_object* lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_symbolic___redArg___closed__0;
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_symbolic___redArg(lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_symbolic(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_symbolic___boxed(lean_object*, lean_object*);
static lean_object* _init_lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_entry(void){
_start:
{
lean_object* v___x_61_; lean_object* v_id_62_; lean_object* v___x_63_; lean_object* v_id_64_; lean_object* v___x_65_; lean_object* v_id_66_; lean_object* v___x_67_; lean_object* v_id_68_; lean_object* v___x_69_; lean_object* v_id_70_; lean_object* v___x_71_; lean_object* v___x_72_; lean_object* v___x_73_; lean_object* v___x_74_; lean_object* v___x_75_; lean_object* v___x_76_; lean_object* v___x_77_; lean_object* v___x_78_; 
v___x_61_ = ((lean_object*)(lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_x));
v_id_62_ = lean_ctor_get(v___x_61_, 0);
v___x_63_ = ((lean_object*)(lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_y));
v_id_64_ = lean_ctor_get(v___x_63_, 0);
v___x_65_ = ((lean_object*)(lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_gate));
v_id_66_ = lean_ctor_get(v___x_65_, 0);
v___x_67_ = ((lean_object*)(lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_counter));
v_id_68_ = lean_ctor_get(v___x_67_, 0);
v___x_69_ = ((lean_object*)(lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_bias));
v_id_70_ = lean_ctor_get(v___x_69_, 0);
v___x_71_ = lean_box(0);
v___x_72_ = ((lean_object*)(lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_entry___closed__5));
lean_inc(v_id_70_);
v___x_73_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v___x_73_, 0, v_id_70_);
lean_ctor_set(v___x_73_, 1, v___x_71_);
lean_inc(v_id_68_);
v___x_74_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v___x_74_, 0, v_id_68_);
lean_ctor_set(v___x_74_, 1, v___x_73_);
lean_inc(v_id_66_);
v___x_75_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v___x_75_, 0, v_id_66_);
lean_ctor_set(v___x_75_, 1, v___x_74_);
lean_inc(v_id_64_);
v___x_76_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v___x_76_, 0, v_id_64_);
lean_ctor_set(v___x_76_, 1, v___x_75_);
lean_inc(v_id_62_);
v___x_77_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v___x_77_, 0, v_id_62_);
lean_ctor_set(v___x_77_, 1, v___x_76_);
lean_inc_ref(v___x_77_);
v___x_78_ = lean_alloc_ctor(0, 3, 0);
lean_ctor_set(v___x_78_, 0, v___x_72_);
lean_ctor_set(v___x_78_, 1, v___x_77_);
lean_ctor_set(v___x_78_, 2, v___x_77_);
return v___x_78_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_values(lean_object* v_xValue_79_, lean_object* v_yValue_80_, lean_object* v_counterValue_81_, lean_object* v_biasValue_82_, uint8_t v_gateValue_83_, lean_object* v_x_84_, uint8_t v_x_85_){
_start:
{
if (v_x_85_ == 0)
{
lean_object* v___x_86_; uint8_t v___x_87_; 
v___x_86_ = ((lean_object*)(lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_x___closed__0));
v___x_87_ = lean_string_dec_eq(v_x_84_, v___x_86_);
if (v___x_87_ == 0)
{
lean_object* v___x_88_; uint8_t v___x_89_; 
lean_dec(v_xValue_79_);
v___x_88_ = ((lean_object*)(lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_y___closed__0));
v___x_89_ = lean_string_dec_eq(v_x_84_, v___x_88_);
if (v___x_89_ == 0)
{
lean_object* v___x_90_; uint8_t v___x_91_; 
lean_dec(v_yValue_80_);
v___x_90_ = ((lean_object*)(lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_counter___closed__0));
v___x_91_ = lean_string_dec_eq(v_x_84_, v___x_90_);
if (v___x_91_ == 0)
{
lean_object* v___x_92_; 
lean_dec(v_counterValue_81_);
v___x_92_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v___x_92_, 0, v_biasValue_82_);
return v___x_92_;
}
else
{
lean_object* v___x_93_; 
lean_dec(v_biasValue_82_);
v___x_93_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v___x_93_, 0, v_counterValue_81_);
return v___x_93_;
}
}
else
{
lean_object* v___x_94_; 
lean_dec(v_biasValue_82_);
lean_dec(v_counterValue_81_);
v___x_94_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v___x_94_, 0, v_yValue_80_);
return v___x_94_;
}
}
else
{
lean_object* v___x_95_; 
lean_dec(v_biasValue_82_);
lean_dec(v_counterValue_81_);
lean_dec(v_yValue_80_);
v___x_95_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v___x_95_, 0, v_xValue_79_);
return v___x_95_;
}
}
else
{
lean_object* v___x_96_; 
lean_dec(v_biasValue_82_);
lean_dec(v_counterValue_81_);
lean_dec(v_yValue_80_);
lean_dec(v_xValue_79_);
v___x_96_ = lean_alloc_ctor(1, 0, 1);
lean_ctor_set_uint8(v___x_96_, 0, v_gateValue_83_);
return v___x_96_;
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_values___boxed(lean_object* v_xValue_97_, lean_object* v_yValue_98_, lean_object* v_counterValue_99_, lean_object* v_biasValue_100_, lean_object* v_gateValue_101_, lean_object* v_x_102_, lean_object* v_x_103_){
_start:
{
uint8_t v_gateValue_boxed_104_; uint8_t v_x_67__boxed_105_; lean_object* v_res_106_; 
v_gateValue_boxed_104_ = lean_unbox(v_gateValue_101_);
v_x_67__boxed_105_ = lean_unbox(v_x_103_);
v_res_106_ = lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_values(v_xValue_97_, v_yValue_98_, v_counterValue_99_, v_biasValue_100_, v_gateValue_boxed_104_, v_x_102_, v_x_67__boxed_105_);
lean_dec_ref(v_x_102_);
return v_res_106_;
}
}
static lean_object* _init_lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_baseline___closed__0(void){
_start:
{
lean_object* v___x_107_; lean_object* v___x_108_; 
v___x_107_ = lean_unsigned_to_nat(4u);
v___x_108_ = lean_nat_to_int(v___x_107_);
return v___x_108_;
}
}
static lean_object* _init_lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_baseline___closed__1(void){
_start:
{
lean_object* v___x_109_; lean_object* v___x_110_; 
v___x_109_ = lean_unsigned_to_nat(3u);
v___x_110_ = lean_nat_to_int(v___x_109_);
return v___x_110_;
}
}
static lean_object* _init_lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_baseline___closed__2(void){
_start:
{
lean_object* v___x_111_; lean_object* v___x_112_; 
v___x_111_ = lean_unsigned_to_nat(10u);
v___x_112_ = lean_nat_to_int(v___x_111_);
return v___x_112_;
}
}
static lean_object* _init_lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_baseline___closed__3(void){
_start:
{
lean_object* v___x_113_; lean_object* v___x_114_; 
v___x_113_ = lean_unsigned_to_nat(2u);
v___x_114_ = lean_nat_to_int(v___x_113_);
return v___x_114_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_baseline(lean_object* v_name_115_, uint8_t v_sort_116_){
_start:
{
lean_object* v___x_117_; lean_object* v___x_118_; lean_object* v___x_119_; lean_object* v___x_120_; uint8_t v___x_121_; lean_object* v___x_122_; 
v___x_117_ = lean_obj_once(&lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_baseline___closed__0, &lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_baseline___closed__0_once, _init_lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_baseline___closed__0);
v___x_118_ = lean_obj_once(&lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_baseline___closed__1, &lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_baseline___closed__1_once, _init_lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_baseline___closed__1);
v___x_119_ = lean_obj_once(&lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_baseline___closed__2, &lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_baseline___closed__2_once, _init_lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_baseline___closed__2);
v___x_120_ = lean_obj_once(&lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_baseline___closed__3, &lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_baseline___closed__3_once, _init_lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_baseline___closed__3);
v___x_121_ = 0;
v___x_122_ = lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_values(v___x_117_, v___x_118_, v___x_119_, v___x_120_, v___x_121_, v_name_115_, v_sort_116_);
return v___x_122_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_baseline___boxed(lean_object* v_name_123_, lean_object* v_sort_124_){
_start:
{
uint8_t v_sort_boxed_125_; lean_object* v_res_126_; 
v_sort_boxed_125_ = lean_unbox(v_sort_124_);
v_res_126_ = lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_baseline(v_name_123_, v_sort_boxed_125_);
lean_dec_ref(v_name_123_);
return v_res_126_;
}
}
static lean_object* _init_lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_intPair___closed__0(void){
_start:
{
lean_object* v___x_127_; lean_object* v___x_128_; 
v___x_127_ = lean_obj_once(&lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_baseline___closed__0, &lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_baseline___closed__0_once, _init_lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_baseline___closed__0);
v___x_128_ = lean_int_neg(v___x_127_);
return v___x_128_;
}
}
static lean_object* _init_lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_intPair___closed__1(void){
_start:
{
uint8_t v___x_129_; lean_object* v___x_130_; lean_object* v___x_131_; lean_object* v___x_132_; lean_object* v___x_133_; lean_object* v___x_134_; lean_object* v___x_135_; 
v___x_129_ = 0;
v___x_130_ = lean_obj_once(&lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_baseline___closed__3, &lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_baseline___closed__3_once, _init_lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_baseline___closed__3);
v___x_131_ = lean_obj_once(&lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_baseline___closed__2, &lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_baseline___closed__2_once, _init_lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_baseline___closed__2);
v___x_132_ = lean_obj_once(&lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_baseline___closed__1, &lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_baseline___closed__1_once, _init_lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_baseline___closed__1);
v___x_133_ = lean_obj_once(&lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_intPair___closed__0, &lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_intPair___closed__0_once, _init_lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_intPair___closed__0);
v___x_134_ = lean_box(v___x_129_);
v___x_135_ = lean_alloc_closure((void*)(lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_values___boxed), 7, 5);
lean_closure_set(v___x_135_, 0, v___x_133_);
lean_closure_set(v___x_135_, 1, v___x_132_);
lean_closure_set(v___x_135_, 2, v___x_131_);
lean_closure_set(v___x_135_, 3, v___x_130_);
lean_closure_set(v___x_135_, 4, v___x_134_);
return v___x_135_;
}
}
static lean_object* _init_lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_intPair___closed__2(void){
_start:
{
lean_object* v___x_136_; lean_object* v___x_137_; 
v___x_136_ = lean_unsigned_to_nat(9u);
v___x_137_ = lean_nat_to_int(v___x_136_);
return v___x_137_;
}
}
static lean_object* _init_lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_intPair___closed__3(void){
_start:
{
uint8_t v___x_138_; lean_object* v___x_139_; lean_object* v___x_140_; lean_object* v___x_141_; lean_object* v___x_142_; lean_object* v___x_143_; lean_object* v___x_144_; 
v___x_138_ = 0;
v___x_139_ = lean_obj_once(&lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_baseline___closed__3, &lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_baseline___closed__3_once, _init_lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_baseline___closed__3);
v___x_140_ = lean_obj_once(&lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_baseline___closed__2, &lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_baseline___closed__2_once, _init_lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_baseline___closed__2);
v___x_141_ = lean_obj_once(&lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_baseline___closed__1, &lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_baseline___closed__1_once, _init_lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_baseline___closed__1);
v___x_142_ = lean_obj_once(&lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_intPair___closed__2, &lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_intPair___closed__2_once, _init_lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_intPair___closed__2);
v___x_143_ = lean_box(v___x_138_);
v___x_144_ = lean_alloc_closure((void*)(lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_values___boxed), 7, 5);
lean_closure_set(v___x_144_, 0, v___x_142_);
lean_closure_set(v___x_144_, 1, v___x_141_);
lean_closure_set(v___x_144_, 2, v___x_140_);
lean_closure_set(v___x_144_, 3, v___x_139_);
lean_closure_set(v___x_144_, 4, v___x_143_);
return v___x_144_;
}
}
static lean_object* _init_lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_intPair(void){
_start:
{
lean_object* v___x_145_; lean_object* v_id_146_; lean_object* v___x_147_; lean_object* v___x_148_; lean_object* v___x_149_; lean_object* v___x_150_; 
v___x_145_ = ((lean_object*)(lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_x));
v_id_146_ = lean_ctor_get(v___x_145_, 0);
v___x_147_ = lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_entry;
v___x_148_ = lean_obj_once(&lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_intPair___closed__1, &lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_intPair___closed__1_once, _init_lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_intPair___closed__1);
v___x_149_ = lean_obj_once(&lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_intPair___closed__3, &lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_intPair___closed__3_once, _init_lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_intPair___closed__3);
lean_inc(v_id_146_);
v___x_150_ = lp_llmlangLogosBinding_LLMLang_PairedObservationSemantics_PairedValuations_check(v___x_147_, v_id_146_, v___x_148_, v___x_149_);
return v___x_150_;
}
}
static lean_object* _init_lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_boolPair___closed__0(void){
_start:
{
uint8_t v___x_151_; lean_object* v___x_152_; lean_object* v___x_153_; lean_object* v___x_154_; lean_object* v___x_155_; lean_object* v___x_156_; lean_object* v___x_157_; 
v___x_151_ = 1;
v___x_152_ = lean_obj_once(&lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_baseline___closed__3, &lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_baseline___closed__3_once, _init_lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_baseline___closed__3);
v___x_153_ = lean_obj_once(&lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_baseline___closed__2, &lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_baseline___closed__2_once, _init_lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_baseline___closed__2);
v___x_154_ = lean_obj_once(&lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_baseline___closed__1, &lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_baseline___closed__1_once, _init_lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_baseline___closed__1);
v___x_155_ = lean_obj_once(&lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_baseline___closed__0, &lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_baseline___closed__0_once, _init_lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_baseline___closed__0);
v___x_156_ = lean_box(v___x_151_);
v___x_157_ = lean_alloc_closure((void*)(lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_values___boxed), 7, 5);
lean_closure_set(v___x_157_, 0, v___x_155_);
lean_closure_set(v___x_157_, 1, v___x_154_);
lean_closure_set(v___x_157_, 2, v___x_153_);
lean_closure_set(v___x_157_, 3, v___x_152_);
lean_closure_set(v___x_157_, 4, v___x_156_);
return v___x_157_;
}
}
static lean_object* _init_lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_boolPair(void){
_start:
{
lean_object* v___x_158_; lean_object* v_id_159_; lean_object* v___x_160_; lean_object* v___x_161_; lean_object* v___x_162_; lean_object* v___x_163_; 
v___x_158_ = ((lean_object*)(lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_gate));
v_id_159_ = lean_ctor_get(v___x_158_, 0);
v___x_160_ = lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_entry;
v___x_161_ = lean_obj_once(&lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_boolPair___closed__0, &lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_boolPair___closed__0_once, _init_lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_boolPair___closed__0);
v___x_162_ = lean_alloc_closure((void*)(lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_baseline___boxed), 2, 0);
lean_inc(v_id_159_);
v___x_163_ = lp_llmlangLogosBinding_LLMLang_PairedObservationSemantics_PairedValuations_check(v___x_160_, v_id_159_, v___x_161_, v___x_162_);
return v___x_163_;
}
}
static lean_object* _init_lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_program___closed__1(void){
_start:
{
lean_object* v___x_166_; lean_object* v___x_167_; 
v___x_166_ = lean_unsigned_to_nat(0u);
v___x_167_ = lean_nat_to_int(v___x_166_);
return v___x_167_;
}
}
static lean_object* _init_lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_program___closed__2(void){
_start:
{
lean_object* v___x_168_; lean_object* v___x_169_; 
v___x_168_ = lean_obj_once(&lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_program___closed__1, &lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_program___closed__1_once, _init_lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_program___closed__1);
v___x_169_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v___x_169_, 0, v___x_168_);
return v___x_169_;
}
}
static lean_object* _init_lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_program___closed__3(void){
_start:
{
lean_object* v___x_170_; lean_object* v___x_171_; lean_object* v___x_172_; 
v___x_170_ = lean_obj_once(&lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_program___closed__2, &lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_program___closed__2_once, _init_lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_program___closed__2);
v___x_171_ = ((lean_object*)(lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_program___closed__0));
v___x_172_ = lean_alloc_ctor(11, 2, 0);
lean_ctor_set(v___x_172_, 0, v___x_171_);
lean_ctor_set(v___x_172_, 1, v___x_170_);
return v___x_172_;
}
}
static lean_object* _init_lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_program___closed__5(void){
_start:
{
lean_object* v___x_175_; lean_object* v___x_176_; lean_object* v___x_177_; 
v___x_175_ = ((lean_object*)(lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_program___closed__4));
v___x_176_ = lean_obj_once(&lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_program___closed__3, &lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_program___closed__3_once, _init_lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_program___closed__3);
v___x_177_ = lean_alloc_ctor(14, 2, 0);
lean_ctor_set(v___x_177_, 0, v___x_176_);
lean_ctor_set(v___x_177_, 1, v___x_175_);
return v___x_177_;
}
}
static lean_object* _init_lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_program(void){
_start:
{
lean_object* v___x_193_; lean_object* v_id_194_; uint8_t v___x_195_; lean_object* v___x_196_; lean_object* v___x_197_; lean_object* v___x_198_; lean_object* v___x_199_; lean_object* v___x_200_; lean_object* v___x_201_; lean_object* v___x_202_; lean_object* v___x_203_; lean_object* v___x_204_; 
v___x_193_ = ((lean_object*)(lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_counter));
v_id_194_ = lean_ctor_get(v___x_193_, 0);
v___x_195_ = 0;
v___x_196_ = lean_obj_once(&lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_program___closed__5, &lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_program___closed__5_once, _init_lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_program___closed__5);
lean_inc(v_id_194_);
v___x_197_ = lean_alloc_ctor(1, 1, 0);
lean_ctor_set(v___x_197_, 0, v_id_194_);
v___x_198_ = ((lean_object*)(lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_program___closed__7));
lean_inc_ref(v___x_197_);
v___x_199_ = lean_alloc_ctor(1, 2, 1);
lean_ctor_set(v___x_199_, 0, v___x_197_);
lean_ctor_set(v___x_199_, 1, v___x_198_);
lean_ctor_set_uint8(v___x_199_, sizeof(void*)*2, v___x_195_);
v___x_200_ = ((lean_object*)(lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_program___closed__9));
v___x_201_ = lean_alloc_ctor(1, 2, 1);
lean_ctor_set(v___x_201_, 0, v___x_197_);
lean_ctor_set(v___x_201_, 1, v___x_200_);
lean_ctor_set_uint8(v___x_201_, sizeof(void*)*2, v___x_195_);
v___x_202_ = lean_alloc_ctor(3, 3, 0);
lean_ctor_set(v___x_202_, 0, v___x_196_);
lean_ctor_set(v___x_202_, 1, v___x_199_);
lean_ctor_set(v___x_202_, 2, v___x_201_);
v___x_203_ = ((lean_object*)(lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_program___closed__11));
v___x_204_ = lean_alloc_ctor(0, 2, 0);
lean_ctor_set(v___x_204_, 0, v___x_202_);
lean_ctor_set(v___x_204_, 1, v___x_203_);
return v___x_204_;
}
}
static lean_object* _init_lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_contract(void){
_start:
{
lean_object* v___x_205_; lean_object* v_id_206_; uint8_t v___x_207_; lean_object* v___x_208_; lean_object* v___x_209_; lean_object* v___x_210_; 
v___x_205_ = ((lean_object*)(lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_counter));
v_id_206_ = lean_ctor_get(v___x_205_, 0);
v___x_207_ = 0;
lean_inc(v_id_206_);
v___x_208_ = lean_alloc_ctor(0, 1, 1);
lean_ctor_set(v___x_208_, 0, v_id_206_);
lean_ctor_set_uint8(v___x_208_, sizeof(void*)*1, v___x_207_);
v___x_209_ = lean_box(0);
v___x_210_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v___x_210_, 0, v___x_208_);
lean_ctor_set(v___x_210_, 1, v___x_209_);
return v___x_210_;
}
}
static lean_object* _init_lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_symbolic___redArg___closed__0(void){
_start:
{
lean_object* v___x_211_; lean_object* v___x_212_; lean_object* v___x_213_; uint8_t v___x_214_; lean_object* v___x_215_; 
v___x_211_ = lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_entry;
v___x_212_ = lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_contract;
v___x_213_ = lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_program;
v___x_214_ = 0;
v___x_215_ = lp_llmlangLogosBinding_LLMLang_ProgramObservationSemantics_translateProgramObservations(v___x_214_, v___x_213_, v___x_212_, v___x_211_);
return v___x_215_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_symbolic___redArg(lean_object* v_entryPair_216_){
_start:
{
if (lean_obj_tag(v_entryPair_216_) == 0)
{
lean_object* v___x_217_; 
v___x_217_ = lean_box(0);
return v___x_217_;
}
else
{
lean_object* v_val_218_; uint8_t v___x_219_; lean_object* v___x_220_; lean_object* v___x_221_; 
v_val_218_ = lean_ctor_get(v_entryPair_216_, 0);
lean_inc(v_val_218_);
lean_dec_ref_known(v_entryPair_216_, 1);
v___x_219_ = 0;
v___x_220_ = lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_contract;
v___x_221_ = lean_obj_once(&lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_symbolic___redArg___closed__0, &lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_symbolic___redArg___closed__0_once, _init_lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_symbolic___redArg___closed__0);
if (lean_obj_tag(v___x_221_) == 0)
{
lean_object* v___x_222_; 
lean_dec(v_val_218_);
v___x_222_ = lean_box(0);
return v___x_222_;
}
else
{
lean_object* v_val_223_; lean_object* v___x_224_; 
v_val_223_ = lean_ctor_get(v___x_221_, 0);
lean_inc(v_val_223_);
v___x_224_ = lp_llmlangLogosBinding_LLMLang_PairedObservationSemantics_observeSymbolicPair___redArg(v___x_219_, v___x_220_, v_val_223_, v_val_218_);
return v___x_224_;
}
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_symbolic(lean_object* v_factor_225_, lean_object* v_entryPair_226_){
_start:
{
lean_object* v___x_227_; 
v___x_227_ = lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_symbolic___redArg(v_entryPair_226_);
return v___x_227_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_symbolic___boxed(lean_object* v_factor_228_, lean_object* v_entryPair_229_){
_start:
{
lean_object* v_res_230_; 
v_res_230_ = lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_symbolic(v_factor_228_, v_entryPair_229_);
lean_dec(v_factor_228_);
return v_res_230_;
}
}
lean_object* initialize_Init(uint8_t builtin);
lean_object* initialize_Init(uint8_t builtin);
lean_object* initialize_llmlangLogosBinding_PairedObservationSemantics(uint8_t builtin);
void lean_initialize_runtime_module();
static bool _G_initialized = false;
LEAN_EXPORT lean_object* initialize_llmlangLogosBinding_PairedObservationTests(uint8_t builtin) {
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
res = initialize_llmlangLogosBinding_PairedObservationSemantics(builtin);
if (lean_io_result_is_error(res)) return res;
lean_dec_ref(res);
lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_entry = _init_lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_entry();
lean_mark_persistent(lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_entry);
lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_intPair = _init_lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_intPair();
lean_mark_persistent(lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_intPair);
lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_boolPair = _init_lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_boolPair();
lean_mark_persistent(lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_boolPair);
lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_program = _init_lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_program();
lean_mark_persistent(lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_program);
lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_contract = _init_lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_contract();
lean_mark_persistent(lp_llmlangLogosBinding___private_PairedObservationTests_0__LLMLang_PairedObservationTests_contract);
return lean_io_result_mk_ok(lean_box(0));
}
#ifdef __cplusplus
}
#endif
