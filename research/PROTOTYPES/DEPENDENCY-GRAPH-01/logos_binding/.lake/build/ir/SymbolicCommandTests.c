// Lean compiler output
// Module: SymbolicCommandTests
// Imports: public import Init public meta import Init public import SymbolicCommandSemantics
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
lean_object* l_List_reverse___redArg(lean_object*);
lean_object* lp_llmlangLogosBinding_LLMLang_SymbolicCommandSemantics_SymbolicState_denote(lean_object*, lean_object*);
lean_object* lp_llmlangLogosBinding_LLMLang_CheckedSourceSemantics_RuntimeEnv_lookup(lean_object*, lean_object*, uint8_t);
uint8_t lean_nat_dec_eq(lean_object*, lean_object*);
uint8_t lp_llmlangLogosBinding_LLMLang_SymbolicCommandSemantics_SymbolicState_active(lean_object*, lean_object*);
lean_object* lp_llmlangLogosBinding_LLMLang_SymbolicCommandSemantics_translateCommands(lean_object*, lean_object*);
static const lean_string_object lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_input___closed__0_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 2, .m_capacity = 2, .m_length = 1, .m_data = "n"};
static const lean_object* lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_input___closed__0 = (const lean_object*)&lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_input___closed__0_value;
static const lean_ctor_object lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_input___closed__1_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*2 + 8, .m_other = 2, .m_tag = 0}, .m_objs = {((lean_object*)(((size_t)(1) << 1) | 1)),((lean_object*)&lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_input___closed__0_value),LEAN_SCALAR_PTR_LITERAL(0, 0, 0, 0, 0, 0, 0, 0)}};
static const lean_object* lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_input___closed__1 = (const lean_object*)&lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_input___closed__1_value;
LEAN_EXPORT const lean_object* lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_input = (const lean_object*)&lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_input___closed__1_value;
static const lean_string_object lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_flag___closed__0_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 5, .m_capacity = 5, .m_length = 4, .m_data = "flag"};
static const lean_object* lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_flag___closed__0 = (const lean_object*)&lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_flag___closed__0_value;
static const lean_ctor_object lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_flag___closed__1_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*2 + 8, .m_other = 2, .m_tag = 0}, .m_objs = {((lean_object*)(((size_t)(2) << 1) | 1)),((lean_object*)&lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_flag___closed__0_value),LEAN_SCALAR_PTR_LITERAL(2, 1, 0, 0, 0, 0, 0, 0)}};
static const lean_object* lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_flag___closed__1 = (const lean_object*)&lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_flag___closed__1_value;
LEAN_EXPORT const lean_object* lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_flag = (const lean_object*)&lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_flag___closed__1_value;
static const lean_string_object lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_counter___closed__0_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 8, .m_capacity = 8, .m_length = 7, .m_data = "counter"};
static const lean_object* lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_counter___closed__0 = (const lean_object*)&lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_counter___closed__0_value;
static const lean_ctor_object lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_counter___closed__1_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*2 + 8, .m_other = 2, .m_tag = 0}, .m_objs = {((lean_object*)(((size_t)(3) << 1) | 1)),((lean_object*)&lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_counter___closed__0_value),LEAN_SCALAR_PTR_LITERAL(2, 0, 0, 0, 0, 0, 0, 0)}};
static const lean_object* lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_counter___closed__1 = (const lean_object*)&lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_counter___closed__1_value;
LEAN_EXPORT const lean_object* lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_counter = (const lean_object*)&lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_counter___closed__1_value;
static const lean_string_object lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_scratch___closed__0_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 8, .m_capacity = 8, .m_length = 7, .m_data = "scratch"};
static const lean_object* lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_scratch___closed__0 = (const lean_object*)&lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_scratch___closed__0_value;
static const lean_ctor_object lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_scratch___closed__1_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*2 + 8, .m_other = 2, .m_tag = 0}, .m_objs = {((lean_object*)(((size_t)(4) << 1) | 1)),((lean_object*)&lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_scratch___closed__0_value),LEAN_SCALAR_PTR_LITERAL(1, 0, 0, 0, 0, 0, 0, 0)}};
static const lean_object* lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_scratch___closed__1 = (const lean_object*)&lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_scratch___closed__1_value;
LEAN_EXPORT const lean_object* lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_scratch = (const lean_object*)&lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_scratch___closed__1_value;
static const lean_ctor_object lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_entry___closed__0_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*2 + 0, .m_other = 2, .m_tag = 1}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_scratch___closed__1_value),((lean_object*)(((size_t)(0) << 1) | 1))}};
static const lean_object* lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_entry___closed__0 = (const lean_object*)&lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_entry___closed__0_value;
static const lean_ctor_object lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_entry___closed__1_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*2 + 0, .m_other = 2, .m_tag = 1}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_counter___closed__1_value),((lean_object*)&lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_entry___closed__0_value)}};
static const lean_object* lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_entry___closed__1 = (const lean_object*)&lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_entry___closed__1_value;
static const lean_ctor_object lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_entry___closed__2_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*2 + 0, .m_other = 2, .m_tag = 1}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_flag___closed__1_value),((lean_object*)&lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_entry___closed__1_value)}};
static const lean_object* lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_entry___closed__2 = (const lean_object*)&lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_entry___closed__2_value;
static const lean_ctor_object lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_entry___closed__3_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*2 + 0, .m_other = 2, .m_tag = 1}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_input___closed__1_value),((lean_object*)&lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_entry___closed__2_value)}};
static const lean_object* lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_entry___closed__3 = (const lean_object*)&lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_entry___closed__3_value;
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_entry;
static lean_once_cell_t lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_valuation___closed__0_once = LEAN_ONCE_CELL_INITIALIZER;
static lean_object* lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_valuation___closed__0;
static lean_once_cell_t lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_valuation___closed__1_once = LEAN_ONCE_CELL_INITIALIZER;
static lean_object* lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_valuation___closed__1;
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_valuation(uint8_t, lean_object*, lean_object*, uint8_t);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_valuation___boxed(lean_object*, lean_object*, lean_object*, lean_object*);
static lean_once_cell_t lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_rawBindings___closed__0_once = LEAN_ONCE_CELL_INITIALIZER;
static lean_object* lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_rawBindings___closed__0;
static lean_once_cell_t lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_rawBindings___closed__1_once = LEAN_ONCE_CELL_INITIALIZER;
static lean_object* lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_rawBindings___closed__1;
static lean_once_cell_t lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_rawBindings___closed__2_once = LEAN_ONCE_CELL_INITIALIZER;
static lean_object* lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_rawBindings___closed__2;
static lean_once_cell_t lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_rawBindings___closed__3_once = LEAN_ONCE_CELL_INITIALIZER;
static lean_object* lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_rawBindings___closed__3;
static lean_once_cell_t lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_rawBindings___closed__4_once = LEAN_ONCE_CELL_INITIALIZER;
static lean_object* lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_rawBindings___closed__4;
static lean_once_cell_t lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_rawBindings___closed__5_once = LEAN_ONCE_CELL_INITIALIZER;
static lean_object* lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_rawBindings___closed__5;
static lean_once_cell_t lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_rawBindings___closed__6_once = LEAN_ONCE_CELL_INITIALIZER;
static lean_object* lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_rawBindings___closed__6;
static lean_once_cell_t lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_rawBindings___closed__7_once = LEAN_ONCE_CELL_INITIALIZER;
static lean_object* lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_rawBindings___closed__7;
static lean_once_cell_t lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_rawBindings___closed__8_once = LEAN_ONCE_CELL_INITIALIZER;
static lean_object* lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_rawBindings___closed__8;
static lean_once_cell_t lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_rawBindings___closed__9_once = LEAN_ONCE_CELL_INITIALIZER;
static lean_object* lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_rawBindings___closed__9;
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_rawBindings(lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_rawBindings___boxed(lean_object*);
static const lean_ctor_object lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_nested___closed__0_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 2}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_counter___closed__0_value)}};
static const lean_object* lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_nested___closed__0 = (const lean_object*)&lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_nested___closed__0_value;
static const lean_ctor_object lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_nested___closed__1_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 2}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_input___closed__0_value)}};
static const lean_object* lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_nested___closed__1 = (const lean_object*)&lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_nested___closed__1_value;
static const lean_ctor_object lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_nested___closed__2_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*2 + 0, .m_other = 2, .m_tag = 5}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_nested___closed__0_value),((lean_object*)&lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_nested___closed__1_value)}};
static const lean_object* lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_nested___closed__2 = (const lean_object*)&lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_nested___closed__2_value;
static const lean_ctor_object lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_nested___closed__3_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 3}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_flag___closed__0_value)}};
static const lean_object* lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_nested___closed__3 = (const lean_object*)&lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_nested___closed__3_value;
static const lean_ctor_object lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_nested___closed__4_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*0 + 8, .m_other = 0, .m_tag = 1}, .m_objs = {LEAN_SCALAR_PTR_LITERAL(0, 0, 0, 0, 0, 0, 0, 0)}};
static const lean_object* lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_nested___closed__4 = (const lean_object*)&lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_nested___closed__4_value;
static lean_once_cell_t lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_nested___closed__5_once = LEAN_ONCE_CELL_INITIALIZER;
static lean_object* lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_nested___closed__5;
static lean_once_cell_t lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_nested___closed__6_once = LEAN_ONCE_CELL_INITIALIZER;
static lean_object* lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_nested___closed__6;
static lean_once_cell_t lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_nested___closed__7_once = LEAN_ONCE_CELL_INITIALIZER;
static lean_object* lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_nested___closed__7;
static lean_once_cell_t lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_nested___closed__8_once = LEAN_ONCE_CELL_INITIALIZER;
static lean_object* lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_nested___closed__8;
static lean_once_cell_t lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_nested___closed__9_once = LEAN_ONCE_CELL_INITIALIZER;
static lean_object* lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_nested___closed__9;
static lean_once_cell_t lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_nested___closed__10_once = LEAN_ONCE_CELL_INITIALIZER;
static lean_object* lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_nested___closed__10;
static lean_once_cell_t lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_nested___closed__11_once = LEAN_ONCE_CELL_INITIALIZER;
static lean_object* lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_nested___closed__11;
static lean_once_cell_t lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_nested___closed__12_once = LEAN_ONCE_CELL_INITIALIZER;
static lean_object* lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_nested___closed__12;
static lean_once_cell_t lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_nested___closed__13_once = LEAN_ONCE_CELL_INITIALIZER;
static lean_object* lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_nested___closed__13;
static lean_once_cell_t lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_nested___closed__14_once = LEAN_ONCE_CELL_INITIALIZER;
static lean_object* lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_nested___closed__14;
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_nested;
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_paths(lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_filterTR_loop___at___00__private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_activePaths_spec__0(lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_activePaths(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_mapTR_loop___at___00__private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_activeSlot_spec__0(lean_object*, lean_object*, uint8_t, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_mapTR_loop___at___00__private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_activeSlot_spec__0___boxed(lean_object*, lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_activeSlot(uint8_t, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_activeSlot___boxed(lean_object*, lean_object*, lean_object*, lean_object*);
static lean_once_cell_t lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_joinBeforeRead___closed__0_once = LEAN_ONCE_CELL_INITIALIZER;
static lean_object* lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_joinBeforeRead___closed__0;
static lean_once_cell_t lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_joinBeforeRead___closed__1_once = LEAN_ONCE_CELL_INITIALIZER;
static lean_object* lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_joinBeforeRead___closed__1;
static const lean_ctor_object lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_joinBeforeRead___closed__2_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 2}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_scratch___closed__0_value)}};
static const lean_object* lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_joinBeforeRead___closed__2 = (const lean_object*)&lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_joinBeforeRead___closed__2_value;
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_joinBeforeRead;
static lean_object* _init_lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_entry(void){
_start:
{
lean_object* v___x_41_; lean_object* v_id_42_; lean_object* v___x_43_; lean_object* v_id_44_; lean_object* v___x_45_; lean_object* v_id_46_; lean_object* v___x_47_; lean_object* v_id_48_; lean_object* v___x_49_; lean_object* v___x_50_; lean_object* v___x_51_; lean_object* v___x_52_; lean_object* v___x_53_; lean_object* v___x_54_; lean_object* v___x_55_; lean_object* v___x_56_; lean_object* v___x_57_; lean_object* v___x_58_; 
v___x_41_ = ((lean_object*)(lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_input));
v_id_42_ = lean_ctor_get(v___x_41_, 0);
v___x_43_ = ((lean_object*)(lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_flag));
v_id_44_ = lean_ctor_get(v___x_43_, 0);
v___x_45_ = ((lean_object*)(lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_counter));
v_id_46_ = lean_ctor_get(v___x_45_, 0);
v___x_47_ = ((lean_object*)(lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_scratch));
v_id_48_ = lean_ctor_get(v___x_47_, 0);
v___x_49_ = lean_box(0);
v___x_50_ = ((lean_object*)(lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_entry___closed__3));
lean_inc(v_id_48_);
v___x_51_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v___x_51_, 0, v_id_48_);
lean_ctor_set(v___x_51_, 1, v___x_49_);
lean_inc_n(v_id_46_, 2);
v___x_52_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v___x_52_, 0, v_id_46_);
lean_ctor_set(v___x_52_, 1, v___x_51_);
lean_inc_n(v_id_44_, 2);
v___x_53_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v___x_53_, 0, v_id_44_);
lean_ctor_set(v___x_53_, 1, v___x_52_);
lean_inc_n(v_id_42_, 2);
v___x_54_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v___x_54_, 0, v_id_42_);
lean_ctor_set(v___x_54_, 1, v___x_53_);
v___x_55_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v___x_55_, 0, v_id_46_);
lean_ctor_set(v___x_55_, 1, v___x_49_);
v___x_56_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v___x_56_, 0, v_id_44_);
lean_ctor_set(v___x_56_, 1, v___x_55_);
v___x_57_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v___x_57_, 0, v_id_42_);
lean_ctor_set(v___x_57_, 1, v___x_56_);
v___x_58_ = lean_alloc_ctor(0, 3, 0);
lean_ctor_set(v___x_58_, 0, v___x_50_);
lean_ctor_set(v___x_58_, 1, v___x_54_);
lean_ctor_set(v___x_58_, 2, v___x_57_);
return v___x_58_;
}
}
static lean_object* _init_lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_valuation___closed__0(void){
_start:
{
lean_object* v___x_59_; lean_object* v___x_60_; 
v___x_59_ = lean_unsigned_to_nat(10u);
v___x_60_ = lean_nat_to_int(v___x_59_);
return v___x_60_;
}
}
static lean_object* _init_lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_valuation___closed__1(void){
_start:
{
lean_object* v___x_61_; lean_object* v___x_62_; 
v___x_61_ = lean_obj_once(&lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_valuation___closed__0, &lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_valuation___closed__0_once, _init_lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_valuation___closed__0);
v___x_62_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v___x_62_, 0, v___x_61_);
return v___x_62_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_valuation(uint8_t v_enabled_63_, lean_object* v_n_64_, lean_object* v_x_65_, uint8_t v_x_66_){
_start:
{
if (v_x_66_ == 0)
{
lean_object* v___x_67_; uint8_t v___x_68_; 
v___x_67_ = ((lean_object*)(lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_input___closed__0));
v___x_68_ = lean_string_dec_eq(v_x_65_, v___x_67_);
if (v___x_68_ == 0)
{
lean_object* v___x_69_; 
lean_dec(v_n_64_);
v___x_69_ = lean_obj_once(&lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_valuation___closed__1, &lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_valuation___closed__1_once, _init_lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_valuation___closed__1);
return v___x_69_;
}
else
{
lean_object* v___x_70_; 
v___x_70_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v___x_70_, 0, v_n_64_);
return v___x_70_;
}
}
else
{
lean_object* v___x_71_; 
lean_dec(v_n_64_);
v___x_71_ = lean_alloc_ctor(1, 0, 1);
lean_ctor_set_uint8(v___x_71_, 0, v_enabled_63_);
return v___x_71_;
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_valuation___boxed(lean_object* v_enabled_72_, lean_object* v_n_73_, lean_object* v_x_74_, lean_object* v_x_75_){
_start:
{
uint8_t v_enabled_boxed_76_; uint8_t v_x_50__boxed_77_; lean_object* v_res_78_; 
v_enabled_boxed_76_ = lean_unbox(v_enabled_72_);
v_x_50__boxed_77_ = lean_unbox(v_x_75_);
v_res_78_ = lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_valuation(v_enabled_boxed_76_, v_n_73_, v_x_74_, v_x_50__boxed_77_);
lean_dec_ref(v_x_74_);
return v_res_78_;
}
}
static lean_object* _init_lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_rawBindings___closed__0(void){
_start:
{
lean_object* v___x_79_; lean_object* v___x_80_; 
v___x_79_ = lean_unsigned_to_nat(99u);
v___x_80_ = lean_nat_to_int(v___x_79_);
return v___x_80_;
}
}
static lean_object* _init_lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_rawBindings___closed__1(void){
_start:
{
lean_object* v___x_81_; lean_object* v___x_82_; 
v___x_81_ = lean_obj_once(&lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_rawBindings___closed__0, &lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_rawBindings___closed__0_once, _init_lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_rawBindings___closed__0);
v___x_82_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v___x_82_, 0, v___x_81_);
return v___x_82_;
}
}
static lean_object* _init_lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_rawBindings___closed__2(void){
_start:
{
lean_object* v___x_83_; uint8_t v___x_84_; lean_object* v___x_85_; lean_object* v___x_86_; 
v___x_83_ = lean_obj_once(&lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_rawBindings___closed__1, &lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_rawBindings___closed__1_once, _init_lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_rawBindings___closed__1);
v___x_84_ = 0;
v___x_85_ = lean_box(v___x_84_);
v___x_86_ = lean_alloc_ctor(0, 2, 0);
lean_ctor_set(v___x_86_, 0, v___x_85_);
lean_ctor_set(v___x_86_, 1, v___x_83_);
return v___x_86_;
}
}
static lean_object* _init_lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_rawBindings___closed__3(void){
_start:
{
lean_object* v___x_87_; lean_object* v___x_88_; 
v___x_87_ = lean_obj_once(&lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_rawBindings___closed__2, &lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_rawBindings___closed__2_once, _init_lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_rawBindings___closed__2);
v___x_88_ = lean_alloc_ctor(1, 1, 0);
lean_ctor_set(v___x_88_, 0, v___x_87_);
return v___x_88_;
}
}
static lean_object* _init_lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_rawBindings___closed__4(void){
_start:
{
lean_object* v___x_89_; uint8_t v___x_90_; lean_object* v___x_91_; lean_object* v___x_92_; 
v___x_89_ = lean_obj_once(&lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_valuation___closed__1, &lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_valuation___closed__1_once, _init_lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_valuation___closed__1);
v___x_90_ = 0;
v___x_91_ = lean_box(v___x_90_);
v___x_92_ = lean_alloc_ctor(0, 2, 0);
lean_ctor_set(v___x_92_, 0, v___x_91_);
lean_ctor_set(v___x_92_, 1, v___x_89_);
return v___x_92_;
}
}
static lean_object* _init_lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_rawBindings___closed__5(void){
_start:
{
lean_object* v___x_93_; lean_object* v___x_94_; 
v___x_93_ = lean_obj_once(&lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_rawBindings___closed__4, &lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_rawBindings___closed__4_once, _init_lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_rawBindings___closed__4);
v___x_94_ = lean_alloc_ctor(1, 1, 0);
lean_ctor_set(v___x_94_, 0, v___x_93_);
return v___x_94_;
}
}
static lean_object* _init_lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_rawBindings___closed__6(void){
_start:
{
lean_object* v___x_95_; lean_object* v___x_96_; 
v___x_95_ = lean_unsigned_to_nat(4u);
v___x_96_ = lean_nat_to_int(v___x_95_);
return v___x_96_;
}
}
static lean_object* _init_lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_rawBindings___closed__7(void){
_start:
{
lean_object* v___x_97_; lean_object* v___x_98_; 
v___x_97_ = lean_obj_once(&lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_rawBindings___closed__6, &lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_rawBindings___closed__6_once, _init_lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_rawBindings___closed__6);
v___x_98_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v___x_98_, 0, v___x_97_);
return v___x_98_;
}
}
static lean_object* _init_lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_rawBindings___closed__8(void){
_start:
{
lean_object* v___x_99_; uint8_t v___x_100_; lean_object* v___x_101_; lean_object* v___x_102_; 
v___x_99_ = lean_obj_once(&lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_rawBindings___closed__7, &lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_rawBindings___closed__7_once, _init_lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_rawBindings___closed__7);
v___x_100_ = 0;
v___x_101_ = lean_box(v___x_100_);
v___x_102_ = lean_alloc_ctor(0, 2, 0);
lean_ctor_set(v___x_102_, 0, v___x_101_);
lean_ctor_set(v___x_102_, 1, v___x_99_);
return v___x_102_;
}
}
static lean_object* _init_lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_rawBindings___closed__9(void){
_start:
{
lean_object* v___x_103_; lean_object* v___x_104_; 
v___x_103_ = lean_obj_once(&lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_rawBindings___closed__8, &lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_rawBindings___closed__8_once, _init_lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_rawBindings___closed__8);
v___x_104_ = lean_alloc_ctor(1, 1, 0);
lean_ctor_set(v___x_104_, 0, v___x_103_);
return v___x_104_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_rawBindings(lean_object* v_x_105_){
_start:
{
lean_object* v___x_106_; uint8_t v___x_107_; 
v___x_106_ = lean_unsigned_to_nat(1u);
v___x_107_ = lean_nat_dec_eq(v_x_105_, v___x_106_);
if (v___x_107_ == 0)
{
lean_object* v___x_108_; uint8_t v___x_109_; 
v___x_108_ = lean_unsigned_to_nat(2u);
v___x_109_ = lean_nat_dec_eq(v_x_105_, v___x_108_);
if (v___x_109_ == 0)
{
lean_object* v___x_110_; uint8_t v___x_111_; 
v___x_110_ = lean_unsigned_to_nat(3u);
v___x_111_ = lean_nat_dec_eq(v_x_105_, v___x_110_);
if (v___x_111_ == 0)
{
lean_object* v___x_112_; uint8_t v___x_113_; 
v___x_112_ = lean_unsigned_to_nat(99u);
v___x_113_ = lean_nat_dec_eq(v_x_105_, v___x_112_);
if (v___x_113_ == 0)
{
lean_object* v___x_114_; 
v___x_114_ = lean_box(0);
return v___x_114_;
}
else
{
lean_object* v___x_115_; 
v___x_115_ = lean_obj_once(&lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_rawBindings___closed__3, &lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_rawBindings___closed__3_once, _init_lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_rawBindings___closed__3);
return v___x_115_;
}
}
else
{
lean_object* v___x_116_; 
v___x_116_ = lean_obj_once(&lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_rawBindings___closed__5, &lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_rawBindings___closed__5_once, _init_lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_rawBindings___closed__5);
return v___x_116_;
}
}
else
{
uint8_t v___x_117_; lean_object* v___x_118_; lean_object* v___x_119_; lean_object* v___x_120_; lean_object* v___x_121_; 
v___x_117_ = 1;
v___x_118_ = lean_alloc_ctor(1, 0, 1);
lean_ctor_set_uint8(v___x_118_, 0, v___x_109_);
v___x_119_ = lean_box(v___x_117_);
v___x_120_ = lean_alloc_ctor(0, 2, 0);
lean_ctor_set(v___x_120_, 0, v___x_119_);
lean_ctor_set(v___x_120_, 1, v___x_118_);
v___x_121_ = lean_alloc_ctor(1, 1, 0);
lean_ctor_set(v___x_121_, 0, v___x_120_);
return v___x_121_;
}
}
else
{
lean_object* v___x_122_; 
v___x_122_ = lean_obj_once(&lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_rawBindings___closed__9, &lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_rawBindings___closed__9_once, _init_lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_rawBindings___closed__9);
return v___x_122_;
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_rawBindings___boxed(lean_object* v_x_123_){
_start:
{
lean_object* v_res_124_; 
v_res_124_ = lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_rawBindings(v_x_123_);
lean_dec(v_x_123_);
return v_res_124_;
}
}
static lean_object* _init_lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_nested___closed__5(void){
_start:
{
lean_object* v___x_136_; lean_object* v___x_137_; 
v___x_136_ = lean_obj_once(&lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_rawBindings___closed__0, &lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_rawBindings___closed__0_once, _init_lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_rawBindings___closed__0);
v___x_137_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v___x_137_, 0, v___x_136_);
return v___x_137_;
}
}
static lean_object* _init_lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_nested___closed__6(void){
_start:
{
lean_object* v___x_138_; lean_object* v___x_139_; 
v___x_138_ = lean_unsigned_to_nat(0u);
v___x_139_ = lean_nat_to_int(v___x_138_);
return v___x_139_;
}
}
static lean_object* _init_lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_nested___closed__7(void){
_start:
{
lean_object* v___x_140_; lean_object* v___x_141_; 
v___x_140_ = lean_obj_once(&lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_nested___closed__6, &lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_nested___closed__6_once, _init_lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_nested___closed__6);
v___x_141_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v___x_141_, 0, v___x_140_);
return v___x_141_;
}
}
static lean_object* _init_lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_nested___closed__8(void){
_start:
{
lean_object* v___x_142_; lean_object* v___x_143_; lean_object* v___x_144_; 
v___x_142_ = lean_obj_once(&lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_nested___closed__7, &lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_nested___closed__7_once, _init_lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_nested___closed__7);
v___x_143_ = ((lean_object*)(lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_nested___closed__1));
v___x_144_ = lean_alloc_ctor(11, 2, 0);
lean_ctor_set(v___x_144_, 0, v___x_143_);
lean_ctor_set(v___x_144_, 1, v___x_142_);
return v___x_144_;
}
}
static lean_object* _init_lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_nested___closed__9(void){
_start:
{
lean_object* v___x_145_; lean_object* v___x_146_; 
v___x_145_ = lean_unsigned_to_nat(6u);
v___x_146_ = lean_nat_to_int(v___x_145_);
return v___x_146_;
}
}
static lean_object* _init_lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_nested___closed__10(void){
_start:
{
lean_object* v___x_147_; lean_object* v___x_148_; 
v___x_147_ = lean_obj_once(&lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_nested___closed__9, &lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_nested___closed__9_once, _init_lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_nested___closed__9);
v___x_148_ = lean_int_neg(v___x_147_);
return v___x_148_;
}
}
static lean_object* _init_lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_nested___closed__11(void){
_start:
{
lean_object* v___x_149_; lean_object* v___x_150_; 
v___x_149_ = lean_obj_once(&lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_nested___closed__10, &lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_nested___closed__10_once, _init_lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_nested___closed__10);
v___x_150_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v___x_150_, 0, v___x_149_);
return v___x_150_;
}
}
static lean_object* _init_lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_nested___closed__12(void){
_start:
{
lean_object* v___x_151_; lean_object* v___x_152_; 
v___x_151_ = lean_unsigned_to_nat(1u);
v___x_152_ = lean_nat_to_int(v___x_151_);
return v___x_152_;
}
}
static lean_object* _init_lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_nested___closed__13(void){
_start:
{
lean_object* v___x_153_; lean_object* v___x_154_; 
v___x_153_ = lean_obj_once(&lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_nested___closed__12, &lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_nested___closed__12_once, _init_lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_nested___closed__12);
v___x_154_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v___x_154_, 0, v___x_153_);
return v___x_154_;
}
}
static lean_object* _init_lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_nested___closed__14(void){
_start:
{
lean_object* v___x_155_; lean_object* v___x_156_; lean_object* v___x_157_; 
v___x_155_ = lean_obj_once(&lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_nested___closed__13, &lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_nested___closed__13_once, _init_lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_nested___closed__13);
v___x_156_ = ((lean_object*)(lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_nested___closed__0));
v___x_157_ = lean_alloc_ctor(5, 2, 0);
lean_ctor_set(v___x_157_, 0, v___x_156_);
lean_ctor_set(v___x_157_, 1, v___x_155_);
return v___x_157_;
}
}
static lean_object* _init_lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_nested(void){
_start:
{
lean_object* v___x_158_; lean_object* v_id_159_; uint8_t v___x_160_; lean_object* v___x_161_; lean_object* v_id_162_; uint8_t v___x_163_; lean_object* v___x_164_; lean_object* v_id_165_; lean_object* v___x_166_; lean_object* v___x_167_; lean_object* v___x_168_; lean_object* v___x_169_; lean_object* v___x_170_; lean_object* v___x_171_; lean_object* v___x_172_; lean_object* v___x_173_; lean_object* v___x_174_; lean_object* v___x_175_; lean_object* v___x_176_; lean_object* v___x_177_; lean_object* v___x_178_; lean_object* v___x_179_; lean_object* v___x_180_; lean_object* v___x_181_; lean_object* v___x_182_; lean_object* v___x_183_; lean_object* v___x_184_; lean_object* v___x_185_; lean_object* v___x_186_; 
v___x_158_ = ((lean_object*)(lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_counter));
v_id_159_ = lean_ctor_get(v___x_158_, 0);
v___x_160_ = 0;
v___x_161_ = ((lean_object*)(lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_flag));
v_id_162_ = lean_ctor_get(v___x_161_, 0);
v___x_163_ = 1;
v___x_164_ = ((lean_object*)(lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_scratch));
v_id_165_ = lean_ctor_get(v___x_164_, 0);
lean_inc(v_id_159_);
v___x_166_ = lean_alloc_ctor(1, 1, 0);
lean_ctor_set(v___x_166_, 0, v_id_159_);
v___x_167_ = ((lean_object*)(lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_nested___closed__2));
lean_inc_ref_n(v___x_166_, 2);
v___x_168_ = lean_alloc_ctor(1, 2, 1);
lean_ctor_set(v___x_168_, 0, v___x_166_);
lean_ctor_set(v___x_168_, 1, v___x_167_);
lean_ctor_set_uint8(v___x_168_, sizeof(void*)*2, v___x_160_);
v___x_169_ = ((lean_object*)(lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_nested___closed__3));
lean_inc(v_id_162_);
v___x_170_ = lean_alloc_ctor(1, 1, 0);
lean_ctor_set(v___x_170_, 0, v_id_162_);
v___x_171_ = ((lean_object*)(lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_nested___closed__4));
v___x_172_ = lean_alloc_ctor(1, 2, 1);
lean_ctor_set(v___x_172_, 0, v___x_170_);
lean_ctor_set(v___x_172_, 1, v___x_171_);
lean_ctor_set_uint8(v___x_172_, sizeof(void*)*2, v___x_163_);
v___x_173_ = lean_alloc_ctor(2, 2, 0);
lean_ctor_set(v___x_173_, 0, v___x_168_);
lean_ctor_set(v___x_173_, 1, v___x_172_);
v___x_174_ = lean_box(0);
v___x_175_ = lean_alloc_ctor(3, 3, 0);
lean_ctor_set(v___x_175_, 0, v___x_169_);
lean_ctor_set(v___x_175_, 1, v___x_173_);
lean_ctor_set(v___x_175_, 2, v___x_174_);
v___x_176_ = lean_obj_once(&lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_nested___closed__5, &lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_nested___closed__5_once, _init_lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_nested___closed__5);
v___x_177_ = lean_alloc_ctor(1, 2, 1);
lean_ctor_set(v___x_177_, 0, v___x_166_);
lean_ctor_set(v___x_177_, 1, v___x_176_);
lean_ctor_set_uint8(v___x_177_, sizeof(void*)*2, v___x_160_);
v___x_178_ = lean_obj_once(&lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_nested___closed__8, &lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_nested___closed__8_once, _init_lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_nested___closed__8);
lean_inc(v_id_165_);
v___x_179_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v___x_179_, 0, v_id_165_);
v___x_180_ = lean_obj_once(&lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_nested___closed__11, &lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_nested___closed__11_once, _init_lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_nested___closed__11);
v___x_181_ = lean_alloc_ctor(1, 2, 1);
lean_ctor_set(v___x_181_, 0, v___x_179_);
lean_ctor_set(v___x_181_, 1, v___x_180_);
lean_ctor_set_uint8(v___x_181_, sizeof(void*)*2, v___x_160_);
v___x_182_ = lean_obj_once(&lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_nested___closed__14, &lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_nested___closed__14_once, _init_lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_nested___closed__14);
v___x_183_ = lean_alloc_ctor(1, 2, 1);
lean_ctor_set(v___x_183_, 0, v___x_166_);
lean_ctor_set(v___x_183_, 1, v___x_182_);
lean_ctor_set_uint8(v___x_183_, sizeof(void*)*2, v___x_160_);
v___x_184_ = lean_alloc_ctor(3, 3, 0);
lean_ctor_set(v___x_184_, 0, v___x_178_);
lean_ctor_set(v___x_184_, 1, v___x_181_);
lean_ctor_set(v___x_184_, 2, v___x_183_);
v___x_185_ = lean_alloc_ctor(3, 3, 0);
lean_ctor_set(v___x_185_, 0, v___x_169_);
lean_ctor_set(v___x_185_, 1, v___x_177_);
lean_ctor_set(v___x_185_, 2, v___x_184_);
v___x_186_ = lean_alloc_ctor(2, 2, 0);
lean_ctor_set(v___x_186_, 0, v___x_175_);
lean_ctor_set(v___x_186_, 1, v___x_185_);
return v___x_186_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_paths(lean_object* v_command_187_){
_start:
{
lean_object* v___x_188_; lean_object* v___x_189_; 
v___x_188_ = lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_entry;
v___x_189_ = lp_llmlangLogosBinding_LLMLang_SymbolicCommandSemantics_translateCommands(v_command_187_, v___x_188_);
if (lean_obj_tag(v___x_189_) == 0)
{
lean_object* v___x_190_; 
v___x_190_ = lean_box(0);
return v___x_190_;
}
else
{
lean_object* v_val_191_; 
v_val_191_ = lean_ctor_get(v___x_189_, 0);
lean_inc(v_val_191_);
lean_dec_ref_known(v___x_189_, 1);
return v_val_191_;
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_filterTR_loop___at___00__private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_activePaths_spec__0(lean_object* v_values_192_, lean_object* v_a_193_, lean_object* v_a_194_){
_start:
{
if (lean_obj_tag(v_a_193_) == 0)
{
lean_object* v___x_195_; 
lean_dec_ref(v_values_192_);
v___x_195_ = l_List_reverse___redArg(v_a_194_);
return v___x_195_;
}
else
{
lean_object* v_head_196_; lean_object* v_tail_197_; lean_object* v___x_199_; uint8_t v_isShared_200_; uint8_t v_isSharedCheck_207_; 
v_head_196_ = lean_ctor_get(v_a_193_, 0);
v_tail_197_ = lean_ctor_get(v_a_193_, 1);
v_isSharedCheck_207_ = !lean_is_exclusive(v_a_193_);
if (v_isSharedCheck_207_ == 0)
{
v___x_199_ = v_a_193_;
v_isShared_200_ = v_isSharedCheck_207_;
goto v_resetjp_198_;
}
else
{
lean_inc(v_tail_197_);
lean_inc(v_head_196_);
lean_dec(v_a_193_);
v___x_199_ = lean_box(0);
v_isShared_200_ = v_isSharedCheck_207_;
goto v_resetjp_198_;
}
v_resetjp_198_:
{
uint8_t v___x_201_; 
lean_inc_ref(v_values_192_);
lean_inc(v_head_196_);
v___x_201_ = lp_llmlangLogosBinding_LLMLang_SymbolicCommandSemantics_SymbolicState_active(v_head_196_, v_values_192_);
if (v___x_201_ == 0)
{
lean_del_object(v___x_199_);
lean_dec(v_head_196_);
v_a_193_ = v_tail_197_;
goto _start;
}
else
{
lean_object* v___x_204_; 
if (v_isShared_200_ == 0)
{
lean_ctor_set(v___x_199_, 1, v_a_194_);
v___x_204_ = v___x_199_;
goto v_reusejp_203_;
}
else
{
lean_object* v_reuseFailAlloc_206_; 
v_reuseFailAlloc_206_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v_reuseFailAlloc_206_, 0, v_head_196_);
lean_ctor_set(v_reuseFailAlloc_206_, 1, v_a_194_);
v___x_204_ = v_reuseFailAlloc_206_;
goto v_reusejp_203_;
}
v_reusejp_203_:
{
v_a_193_ = v_tail_197_;
v_a_194_ = v___x_204_;
goto _start;
}
}
}
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_activePaths(lean_object* v_command_208_, lean_object* v_values_209_){
_start:
{
lean_object* v___x_210_; lean_object* v___x_211_; lean_object* v___x_212_; 
v___x_210_ = lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_paths(v_command_208_);
v___x_211_ = lean_box(0);
v___x_212_ = lp_llmlangLogosBinding_List_filterTR_loop___at___00__private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_activePaths_spec__0(v_values_209_, v___x_210_, v___x_211_);
return v___x_212_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_mapTR_loop___at___00__private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_activeSlot_spec__0(lean_object* v_values_213_, lean_object* v_id_214_, uint8_t v_s_215_, lean_object* v_a_216_, lean_object* v_a_217_){
_start:
{
if (lean_obj_tag(v_a_216_) == 0)
{
lean_object* v___x_218_; 
lean_dec(v_id_214_);
lean_dec_ref(v_values_213_);
v___x_218_ = l_List_reverse___redArg(v_a_217_);
return v___x_218_;
}
else
{
lean_object* v_head_219_; lean_object* v_tail_220_; lean_object* v___x_222_; uint8_t v_isShared_223_; uint8_t v_isSharedCheck_231_; 
v_head_219_ = lean_ctor_get(v_a_216_, 0);
v_tail_220_ = lean_ctor_get(v_a_216_, 1);
v_isSharedCheck_231_ = !lean_is_exclusive(v_a_216_);
if (v_isSharedCheck_231_ == 0)
{
v___x_222_ = v_a_216_;
v_isShared_223_ = v_isSharedCheck_231_;
goto v_resetjp_221_;
}
else
{
lean_inc(v_tail_220_);
lean_inc(v_head_219_);
lean_dec(v_a_216_);
v___x_222_ = lean_box(0);
v_isShared_223_ = v_isSharedCheck_231_;
goto v_resetjp_221_;
}
v_resetjp_221_:
{
lean_object* v___x_224_; lean_object* v_env_225_; lean_object* v___x_226_; lean_object* v___x_228_; 
lean_inc_ref(v_values_213_);
v___x_224_ = lp_llmlangLogosBinding_LLMLang_SymbolicCommandSemantics_SymbolicState_denote(v_head_219_, v_values_213_);
v_env_225_ = lean_ctor_get(v___x_224_, 1);
lean_inc_ref(v_env_225_);
lean_dec_ref(v___x_224_);
lean_inc(v_id_214_);
v___x_226_ = lp_llmlangLogosBinding_LLMLang_CheckedSourceSemantics_RuntimeEnv_lookup(v_env_225_, v_id_214_, v_s_215_);
if (v_isShared_223_ == 0)
{
lean_ctor_set(v___x_222_, 1, v_a_217_);
lean_ctor_set(v___x_222_, 0, v___x_226_);
v___x_228_ = v___x_222_;
goto v_reusejp_227_;
}
else
{
lean_object* v_reuseFailAlloc_230_; 
v_reuseFailAlloc_230_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v_reuseFailAlloc_230_, 0, v___x_226_);
lean_ctor_set(v_reuseFailAlloc_230_, 1, v_a_217_);
v___x_228_ = v_reuseFailAlloc_230_;
goto v_reusejp_227_;
}
v_reusejp_227_:
{
v_a_216_ = v_tail_220_;
v_a_217_ = v___x_228_;
goto _start;
}
}
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_mapTR_loop___at___00__private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_activeSlot_spec__0___boxed(lean_object* v_values_232_, lean_object* v_id_233_, lean_object* v_s_234_, lean_object* v_a_235_, lean_object* v_a_236_){
_start:
{
uint8_t v_s_boxed_237_; lean_object* v_res_238_; 
v_s_boxed_237_ = lean_unbox(v_s_234_);
v_res_238_ = lp_llmlangLogosBinding_List_mapTR_loop___at___00__private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_activeSlot_spec__0(v_values_232_, v_id_233_, v_s_boxed_237_, v_a_235_, v_a_236_);
return v_res_238_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_activeSlot(uint8_t v_s_239_, lean_object* v_command_240_, lean_object* v_values_241_, lean_object* v_id_242_){
_start:
{
lean_object* v___x_243_; lean_object* v___x_244_; lean_object* v___x_245_; 
lean_inc_ref(v_values_241_);
v___x_243_ = lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_activePaths(v_command_240_, v_values_241_);
v___x_244_ = lean_box(0);
v___x_245_ = lp_llmlangLogosBinding_List_mapTR_loop___at___00__private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_activeSlot_spec__0(v_values_241_, v_id_242_, v_s_239_, v___x_243_, v___x_244_);
return v___x_245_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_activeSlot___boxed(lean_object* v_s_246_, lean_object* v_command_247_, lean_object* v_values_248_, lean_object* v_id_249_){
_start:
{
uint8_t v_s_boxed_250_; lean_object* v_res_251_; 
v_s_boxed_250_ = lean_unbox(v_s_246_);
v_res_251_ = lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_activeSlot(v_s_boxed_250_, v_command_247_, v_values_248_, v_id_249_);
return v_res_251_;
}
}
static lean_object* _init_lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_joinBeforeRead___closed__0(void){
_start:
{
lean_object* v___x_252_; lean_object* v___x_253_; lean_object* v___x_254_; 
v___x_252_ = lean_obj_once(&lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_nested___closed__13, &lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_nested___closed__13_once, _init_lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_nested___closed__13);
v___x_253_ = ((lean_object*)(lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_nested___closed__1));
v___x_254_ = lean_alloc_ctor(5, 2, 0);
lean_ctor_set(v___x_254_, 0, v___x_253_);
lean_ctor_set(v___x_254_, 1, v___x_252_);
return v___x_254_;
}
}
static lean_object* _init_lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_joinBeforeRead___closed__1(void){
_start:
{
lean_object* v___x_255_; lean_object* v___x_256_; lean_object* v___x_257_; 
v___x_255_ = lean_obj_once(&lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_nested___closed__13, &lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_nested___closed__13_once, _init_lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_nested___closed__13);
v___x_256_ = ((lean_object*)(lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_nested___closed__1));
v___x_257_ = lean_alloc_ctor(6, 2, 0);
lean_ctor_set(v___x_257_, 0, v___x_256_);
lean_ctor_set(v___x_257_, 1, v___x_255_);
return v___x_257_;
}
}
static lean_object* _init_lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_joinBeforeRead(void){
_start:
{
lean_object* v___x_260_; lean_object* v_id_261_; uint8_t v___x_262_; lean_object* v___x_263_; lean_object* v_id_264_; lean_object* v___x_265_; lean_object* v___x_266_; lean_object* v___x_267_; lean_object* v___x_268_; lean_object* v___x_269_; lean_object* v___x_270_; lean_object* v___x_271_; lean_object* v___x_272_; lean_object* v___x_273_; lean_object* v___x_274_; lean_object* v___x_275_; 
v___x_260_ = ((lean_object*)(lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_scratch));
v_id_261_ = lean_ctor_get(v___x_260_, 0);
v___x_262_ = 0;
v___x_263_ = ((lean_object*)(lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_counter));
v_id_264_ = lean_ctor_get(v___x_263_, 0);
lean_inc(v_id_261_);
v___x_265_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v___x_265_, 0, v_id_261_);
v___x_266_ = lean_obj_once(&lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_joinBeforeRead___closed__0, &lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_joinBeforeRead___closed__0_once, _init_lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_joinBeforeRead___closed__0);
lean_inc_ref(v___x_265_);
v___x_267_ = lean_alloc_ctor(1, 2, 1);
lean_ctor_set(v___x_267_, 0, v___x_265_);
lean_ctor_set(v___x_267_, 1, v___x_266_);
lean_ctor_set_uint8(v___x_267_, sizeof(void*)*2, v___x_262_);
v___x_268_ = ((lean_object*)(lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_nested___closed__3));
v___x_269_ = lean_obj_once(&lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_joinBeforeRead___closed__1, &lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_joinBeforeRead___closed__1_once, _init_lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_joinBeforeRead___closed__1);
v___x_270_ = lean_alloc_ctor(1, 2, 1);
lean_ctor_set(v___x_270_, 0, v___x_265_);
lean_ctor_set(v___x_270_, 1, v___x_269_);
lean_ctor_set_uint8(v___x_270_, sizeof(void*)*2, v___x_262_);
v___x_271_ = lean_alloc_ctor(3, 3, 0);
lean_ctor_set(v___x_271_, 0, v___x_268_);
lean_ctor_set(v___x_271_, 1, v___x_267_);
lean_ctor_set(v___x_271_, 2, v___x_270_);
lean_inc(v_id_264_);
v___x_272_ = lean_alloc_ctor(1, 1, 0);
lean_ctor_set(v___x_272_, 0, v_id_264_);
v___x_273_ = ((lean_object*)(lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_joinBeforeRead___closed__2));
v___x_274_ = lean_alloc_ctor(1, 2, 1);
lean_ctor_set(v___x_274_, 0, v___x_272_);
lean_ctor_set(v___x_274_, 1, v___x_273_);
lean_ctor_set_uint8(v___x_274_, sizeof(void*)*2, v___x_262_);
v___x_275_ = lean_alloc_ctor(2, 2, 0);
lean_ctor_set(v___x_275_, 0, v___x_271_);
lean_ctor_set(v___x_275_, 1, v___x_274_);
return v___x_275_;
}
}
lean_object* initialize_Init(uint8_t builtin);
lean_object* initialize_Init(uint8_t builtin);
lean_object* initialize_llmlangLogosBinding_SymbolicCommandSemantics(uint8_t builtin);
void lean_initialize_runtime_module();
static bool _G_initialized = false;
LEAN_EXPORT lean_object* initialize_llmlangLogosBinding_SymbolicCommandTests(uint8_t builtin) {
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
res = initialize_llmlangLogosBinding_SymbolicCommandSemantics(builtin);
if (lean_io_result_is_error(res)) return res;
lean_dec_ref(res);
lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_entry = _init_lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_entry();
lean_mark_persistent(lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_entry);
lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_nested = _init_lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_nested();
lean_mark_persistent(lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_nested);
lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_joinBeforeRead = _init_lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_joinBeforeRead();
lean_mark_persistent(lp_llmlangLogosBinding___private_SymbolicCommandTests_0__LLMLang_SymbolicCommandTests_joinBeforeRead);
return lean_io_result_mk_ok(lean_box(0));
}
#ifdef __cplusplus
}
#endif
