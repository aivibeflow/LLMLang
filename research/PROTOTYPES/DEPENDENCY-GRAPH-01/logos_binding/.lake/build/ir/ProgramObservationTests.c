// Lean compiler output
// Module: ProgramObservationTests
// Imports: public import Init public meta import Init public import ProgramObservationSemantics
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
lean_object* lp_llmlangLogosBinding_LLMLang_SymbolicCommandSemantics_SymbolicState_initial(lean_object*);
uint8_t lean_string_dec_eq(lean_object*, lean_object*);
lean_object* lp_llmlangLogosBinding_LLMLang_SymbolicCommandSemantics_SymbolicState_denote(lean_object*, lean_object*);
lean_object* l_List_reverse___redArg(lean_object*);
uint8_t lp_llmlangLogosBinding_LLMLang_ProgramObservationSemantics_ObservationPath_active___redArg(lean_object*, lean_object*);
lean_object* lp_llmlangLogosBinding_LLMLang_ProgramObservationSemantics_Observation_denote___redArg(uint8_t, lean_object*, lean_object*);
lean_object* lp_llmlangLogosBinding_LLMLang_ProgramObservationSemantics_translateProgramObservations(uint8_t, lean_object*, lean_object*, lean_object*);
static const lean_string_object lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_input___closed__0_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 2, .m_capacity = 2, .m_length = 1, .m_data = "n"};
static const lean_object* lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_input___closed__0 = (const lean_object*)&lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_input___closed__0_value;
static const lean_ctor_object lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_input___closed__1_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*2 + 8, .m_other = 2, .m_tag = 0}, .m_objs = {((lean_object*)(((size_t)(1) << 1) | 1)),((lean_object*)&lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_input___closed__0_value),LEAN_SCALAR_PTR_LITERAL(0, 0, 0, 0, 0, 0, 0, 0)}};
static const lean_object* lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_input___closed__1 = (const lean_object*)&lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_input___closed__1_value;
LEAN_EXPORT const lean_object* lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_input = (const lean_object*)&lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_input___closed__1_value;
static const lean_string_object lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_internal___closed__0_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 9, .m_capacity = 9, .m_length = 8, .m_data = "internal"};
static const lean_object* lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_internal___closed__0 = (const lean_object*)&lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_internal___closed__0_value;
static const lean_ctor_object lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_internal___closed__1_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*2 + 8, .m_other = 2, .m_tag = 0}, .m_objs = {((lean_object*)(((size_t)(2) << 1) | 1)),((lean_object*)&lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_internal___closed__0_value),LEAN_SCALAR_PTR_LITERAL(2, 0, 0, 0, 0, 0, 0, 0)}};
static const lean_object* lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_internal___closed__1 = (const lean_object*)&lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_internal___closed__1_value;
LEAN_EXPORT const lean_object* lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_internal = (const lean_object*)&lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_internal___closed__1_value;
static const lean_string_object lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_score___closed__0_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 6, .m_capacity = 6, .m_length = 5, .m_data = "score"};
static const lean_object* lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_score___closed__0 = (const lean_object*)&lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_score___closed__0_value;
static const lean_ctor_object lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_score___closed__1_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*2 + 8, .m_other = 2, .m_tag = 0}, .m_objs = {((lean_object*)(((size_t)(3) << 1) | 1)),((lean_object*)&lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_score___closed__0_value),LEAN_SCALAR_PTR_LITERAL(2, 0, 0, 0, 0, 0, 0, 0)}};
static const lean_object* lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_score___closed__1 = (const lean_object*)&lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_score___closed__1_value;
LEAN_EXPORT const lean_object* lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_score = (const lean_object*)&lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_score___closed__1_value;
static const lean_string_object lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_flag___closed__0_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 5, .m_capacity = 5, .m_length = 4, .m_data = "flag"};
static const lean_object* lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_flag___closed__0 = (const lean_object*)&lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_flag___closed__0_value;
static const lean_ctor_object lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_flag___closed__1_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*2 + 8, .m_other = 2, .m_tag = 0}, .m_objs = {((lean_object*)(((size_t)(4) << 1) | 1)),((lean_object*)&lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_flag___closed__0_value),LEAN_SCALAR_PTR_LITERAL(2, 1, 0, 0, 0, 0, 0, 0)}};
static const lean_object* lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_flag___closed__1 = (const lean_object*)&lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_flag___closed__1_value;
LEAN_EXPORT const lean_object* lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_flag = (const lean_object*)&lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_flag___closed__1_value;
static const lean_string_object lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_hidden___closed__0_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 7, .m_capacity = 7, .m_length = 6, .m_data = "hidden"};
static const lean_object* lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_hidden___closed__0 = (const lean_object*)&lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_hidden___closed__0_value;
static const lean_ctor_object lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_hidden___closed__1_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*2 + 8, .m_other = 2, .m_tag = 0}, .m_objs = {((lean_object*)(((size_t)(5) << 1) | 1)),((lean_object*)&lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_hidden___closed__0_value),LEAN_SCALAR_PTR_LITERAL(2, 0, 0, 0, 0, 0, 0, 0)}};
static const lean_object* lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_hidden___closed__1 = (const lean_object*)&lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_hidden___closed__1_value;
LEAN_EXPORT const lean_object* lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_hidden = (const lean_object*)&lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_hidden___closed__1_value;
static const lean_string_object lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_scratch___closed__0_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 8, .m_capacity = 8, .m_length = 7, .m_data = "scratch"};
static const lean_object* lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_scratch___closed__0 = (const lean_object*)&lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_scratch___closed__0_value;
static const lean_ctor_object lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_scratch___closed__1_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*2 + 8, .m_other = 2, .m_tag = 0}, .m_objs = {((lean_object*)(((size_t)(6) << 1) | 1)),((lean_object*)&lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_scratch___closed__0_value),LEAN_SCALAR_PTR_LITERAL(1, 0, 0, 0, 0, 0, 0, 0)}};
static const lean_object* lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_scratch___closed__1 = (const lean_object*)&lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_scratch___closed__1_value;
LEAN_EXPORT const lean_object* lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_scratch = (const lean_object*)&lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_scratch___closed__1_value;
static const lean_ctor_object lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_entry___closed__0_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*2 + 0, .m_other = 2, .m_tag = 1}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_scratch___closed__1_value),((lean_object*)(((size_t)(0) << 1) | 1))}};
static const lean_object* lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_entry___closed__0 = (const lean_object*)&lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_entry___closed__0_value;
static const lean_ctor_object lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_entry___closed__1_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*2 + 0, .m_other = 2, .m_tag = 1}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_hidden___closed__1_value),((lean_object*)&lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_entry___closed__0_value)}};
static const lean_object* lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_entry___closed__1 = (const lean_object*)&lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_entry___closed__1_value;
static const lean_ctor_object lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_entry___closed__2_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*2 + 0, .m_other = 2, .m_tag = 1}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_flag___closed__1_value),((lean_object*)&lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_entry___closed__1_value)}};
static const lean_object* lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_entry___closed__2 = (const lean_object*)&lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_entry___closed__2_value;
static const lean_ctor_object lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_entry___closed__3_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*2 + 0, .m_other = 2, .m_tag = 1}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_score___closed__1_value),((lean_object*)&lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_entry___closed__2_value)}};
static const lean_object* lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_entry___closed__3 = (const lean_object*)&lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_entry___closed__3_value;
static const lean_ctor_object lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_entry___closed__4_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*2 + 0, .m_other = 2, .m_tag = 1}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_internal___closed__1_value),((lean_object*)&lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_entry___closed__3_value)}};
static const lean_object* lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_entry___closed__4 = (const lean_object*)&lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_entry___closed__4_value;
static const lean_ctor_object lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_entry___closed__5_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*2 + 0, .m_other = 2, .m_tag = 1}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_input___closed__1_value),((lean_object*)&lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_entry___closed__4_value)}};
static const lean_object* lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_entry___closed__5 = (const lean_object*)&lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_entry___closed__5_value;
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_entry;
static lean_once_cell_t lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_valuation___closed__0_once = LEAN_ONCE_CELL_INITIALIZER;
static lean_object* lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_valuation___closed__0;
static lean_once_cell_t lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_valuation___closed__1_once = LEAN_ONCE_CELL_INITIALIZER;
static lean_object* lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_valuation___closed__1;
static lean_once_cell_t lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_valuation___closed__2_once = LEAN_ONCE_CELL_INITIALIZER;
static lean_object* lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_valuation___closed__2;
static lean_once_cell_t lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_valuation___closed__3_once = LEAN_ONCE_CELL_INITIALIZER;
static lean_object* lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_valuation___closed__3;
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_valuation(uint8_t, lean_object*, uint8_t);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_valuation___boxed(lean_object*, lean_object*, lean_object*);
static lean_once_cell_t lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_initial___closed__0_once = LEAN_ONCE_CELL_INITIALIZER;
static lean_object* lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_initial___closed__0;
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_initial(uint8_t);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_initial___boxed(lean_object*);
static const lean_ctor_object lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_program___closed__0_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 2}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_score___closed__0_value)}};
static const lean_object* lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_program___closed__0 = (const lean_object*)&lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_program___closed__0_value;
static const lean_ctor_object lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_program___closed__1_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 2}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_input___closed__0_value)}};
static const lean_object* lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_program___closed__1 = (const lean_object*)&lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_program___closed__1_value;
static const lean_ctor_object lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_program___closed__2_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*2 + 0, .m_other = 2, .m_tag = 5}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_program___closed__0_value),((lean_object*)&lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_program___closed__1_value)}};
static const lean_object* lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_program___closed__2 = (const lean_object*)&lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_program___closed__2_value;
static const lean_ctor_object lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_program___closed__3_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*0 + 8, .m_other = 0, .m_tag = 1}, .m_objs = {LEAN_SCALAR_PTR_LITERAL(0, 0, 0, 0, 0, 0, 0, 0)}};
static const lean_object* lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_program___closed__3 = (const lean_object*)&lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_program___closed__3_value;
static const lean_ctor_object lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_program___closed__4_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*2 + 0, .m_other = 2, .m_tag = 6}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_program___closed__0_value),((lean_object*)&lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_program___closed__1_value)}};
static const lean_object* lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_program___closed__4 = (const lean_object*)&lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_program___closed__4_value;
static const lean_ctor_object lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_program___closed__5_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 3}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_flag___closed__0_value)}};
static const lean_object* lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_program___closed__5 = (const lean_object*)&lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_program___closed__5_value;
static const lean_ctor_object lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_program___closed__6_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*0 + 8, .m_other = 0, .m_tag = 1}, .m_objs = {LEAN_SCALAR_PTR_LITERAL(1, 0, 0, 0, 0, 0, 0, 0)}};
static const lean_object* lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_program___closed__6 = (const lean_object*)&lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_program___closed__6_value;
static lean_once_cell_t lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_program___closed__7_once = LEAN_ONCE_CELL_INITIALIZER;
static lean_object* lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_program___closed__7;
static lean_once_cell_t lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_program___closed__8_once = LEAN_ONCE_CELL_INITIALIZER;
static lean_object* lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_program___closed__8;
static lean_once_cell_t lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_program___closed__9_once = LEAN_ONCE_CELL_INITIALIZER;
static lean_object* lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_program___closed__9;
static const lean_ctor_object lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_program___closed__10_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 2}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_scratch___closed__0_value)}};
static const lean_object* lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_program___closed__10 = (const lean_object*)&lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_program___closed__10_value;
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_program(lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_selected;
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_reversed;
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_returnOnly;
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_filterTR_loop___at___00__private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_symbolicValues_spec__0___redArg(lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_mapTR_loop___at___00__private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_symbolicValues_spec__1___redArg(lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_symbolicValues(lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_filterTR_loop___at___00__private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_symbolicValues_spec__0(lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_filterTR_loop___at___00__private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_symbolicValues_spec__0___boxed(lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_mapTR_loop___at___00__private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_symbolicValues_spec__1(lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_mapTR_loop___at___00__private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_symbolicValues_spec__1___boxed(lean_object*, lean_object*, lean_object*, lean_object*);
static lean_object* _init_lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_entry(void){
_start:
{
lean_object* v___x_61_; lean_object* v_id_62_; lean_object* v___x_63_; lean_object* v_id_64_; lean_object* v___x_65_; lean_object* v_id_66_; lean_object* v___x_67_; lean_object* v_id_68_; lean_object* v___x_69_; lean_object* v_id_70_; lean_object* v___x_71_; lean_object* v___x_72_; lean_object* v___x_73_; lean_object* v___x_74_; lean_object* v___x_75_; lean_object* v___x_76_; lean_object* v___x_77_; lean_object* v___x_78_; lean_object* v___x_79_; lean_object* v___x_80_; lean_object* v___x_81_; lean_object* v___x_82_; 
v___x_61_ = ((lean_object*)(lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_input));
v_id_62_ = lean_ctor_get(v___x_61_, 0);
v___x_63_ = ((lean_object*)(lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_internal));
v_id_64_ = lean_ctor_get(v___x_63_, 0);
v___x_65_ = ((lean_object*)(lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_score));
v_id_66_ = lean_ctor_get(v___x_65_, 0);
v___x_67_ = ((lean_object*)(lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_flag));
v_id_68_ = lean_ctor_get(v___x_67_, 0);
v___x_69_ = ((lean_object*)(lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_scratch));
v_id_70_ = lean_ctor_get(v___x_69_, 0);
v___x_71_ = lean_box(0);
v___x_72_ = ((lean_object*)(lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_entry___closed__5));
lean_inc(v_id_70_);
v___x_73_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v___x_73_, 0, v_id_70_);
lean_ctor_set(v___x_73_, 1, v___x_71_);
lean_inc_n(v_id_68_, 2);
v___x_74_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v___x_74_, 0, v_id_68_);
lean_ctor_set(v___x_74_, 1, v___x_73_);
lean_inc_n(v_id_66_, 2);
v___x_75_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v___x_75_, 0, v_id_66_);
lean_ctor_set(v___x_75_, 1, v___x_74_);
lean_inc_n(v_id_64_, 2);
v___x_76_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v___x_76_, 0, v_id_64_);
lean_ctor_set(v___x_76_, 1, v___x_75_);
lean_inc_n(v_id_62_, 2);
v___x_77_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v___x_77_, 0, v_id_62_);
lean_ctor_set(v___x_77_, 1, v___x_76_);
v___x_78_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v___x_78_, 0, v_id_68_);
lean_ctor_set(v___x_78_, 1, v___x_71_);
v___x_79_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v___x_79_, 0, v_id_66_);
lean_ctor_set(v___x_79_, 1, v___x_78_);
v___x_80_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v___x_80_, 0, v_id_64_);
lean_ctor_set(v___x_80_, 1, v___x_79_);
v___x_81_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v___x_81_, 0, v_id_62_);
lean_ctor_set(v___x_81_, 1, v___x_80_);
v___x_82_ = lean_alloc_ctor(0, 3, 0);
lean_ctor_set(v___x_82_, 0, v___x_72_);
lean_ctor_set(v___x_82_, 1, v___x_77_);
lean_ctor_set(v___x_82_, 2, v___x_81_);
return v___x_82_;
}
}
static lean_object* _init_lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_valuation___closed__0(void){
_start:
{
lean_object* v___x_83_; lean_object* v___x_84_; 
v___x_83_ = lean_unsigned_to_nat(10u);
v___x_84_ = lean_nat_to_int(v___x_83_);
return v___x_84_;
}
}
static lean_object* _init_lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_valuation___closed__1(void){
_start:
{
lean_object* v___x_85_; lean_object* v___x_86_; 
v___x_85_ = lean_obj_once(&lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_valuation___closed__0, &lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_valuation___closed__0_once, _init_lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_valuation___closed__0);
v___x_86_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v___x_86_, 0, v___x_85_);
return v___x_86_;
}
}
static lean_object* _init_lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_valuation___closed__2(void){
_start:
{
lean_object* v___x_87_; lean_object* v___x_88_; 
v___x_87_ = lean_unsigned_to_nat(4u);
v___x_88_ = lean_nat_to_int(v___x_87_);
return v___x_88_;
}
}
static lean_object* _init_lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_valuation___closed__3(void){
_start:
{
lean_object* v___x_89_; lean_object* v___x_90_; 
v___x_89_ = lean_obj_once(&lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_valuation___closed__2, &lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_valuation___closed__2_once, _init_lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_valuation___closed__2);
v___x_90_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v___x_90_, 0, v___x_89_);
return v___x_90_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_valuation(uint8_t v_enabled_91_, lean_object* v_x_92_, uint8_t v_x_93_){
_start:
{
if (v_x_93_ == 0)
{
lean_object* v___x_94_; uint8_t v___x_95_; 
v___x_94_ = ((lean_object*)(lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_input___closed__0));
v___x_95_ = lean_string_dec_eq(v_x_92_, v___x_94_);
if (v___x_95_ == 0)
{
lean_object* v___x_96_; 
v___x_96_ = lean_obj_once(&lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_valuation___closed__1, &lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_valuation___closed__1_once, _init_lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_valuation___closed__1);
return v___x_96_;
}
else
{
lean_object* v___x_97_; 
v___x_97_ = lean_obj_once(&lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_valuation___closed__3, &lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_valuation___closed__3_once, _init_lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_valuation___closed__3);
return v___x_97_;
}
}
else
{
lean_object* v___x_98_; 
v___x_98_ = lean_alloc_ctor(1, 0, 1);
lean_ctor_set_uint8(v___x_98_, 0, v_enabled_91_);
return v___x_98_;
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_valuation___boxed(lean_object* v_enabled_99_, lean_object* v_x_100_, lean_object* v_x_101_){
_start:
{
uint8_t v_enabled_boxed_102_; uint8_t v_x_65__boxed_103_; lean_object* v_res_104_; 
v_enabled_boxed_102_ = lean_unbox(v_enabled_99_);
v_x_65__boxed_103_ = lean_unbox(v_x_101_);
v_res_104_ = lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_valuation(v_enabled_boxed_102_, v_x_100_, v_x_65__boxed_103_);
lean_dec_ref(v_x_100_);
return v_res_104_;
}
}
static lean_object* _init_lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_initial___closed__0(void){
_start:
{
lean_object* v___x_105_; lean_object* v___x_106_; 
v___x_105_ = lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_entry;
v___x_106_ = lp_llmlangLogosBinding_LLMLang_SymbolicCommandSemantics_SymbolicState_initial(v___x_105_);
return v___x_106_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_initial(uint8_t v_enabled_107_){
_start:
{
lean_object* v___x_108_; lean_object* v___x_109_; lean_object* v___x_110_; lean_object* v___x_111_; 
v___x_108_ = lean_obj_once(&lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_initial___closed__0, &lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_initial___closed__0_once, _init_lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_initial___closed__0);
v___x_109_ = lean_box(v_enabled_107_);
v___x_110_ = lean_alloc_closure((void*)(lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_valuation___boxed), 3, 1);
lean_closure_set(v___x_110_, 0, v___x_109_);
v___x_111_ = lp_llmlangLogosBinding_LLMLang_SymbolicCommandSemantics_SymbolicState_denote(v___x_108_, v___x_110_);
return v___x_111_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_initial___boxed(lean_object* v_enabled_112_){
_start:
{
uint8_t v_enabled_boxed_113_; lean_object* v_res_114_; 
v_enabled_boxed_113_ = lean_unbox(v_enabled_112_);
v_res_114_ = lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_initial(v_enabled_boxed_113_);
return v_res_114_;
}
}
static lean_object* _init_lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_program___closed__7(void){
_start:
{
lean_object* v___x_131_; lean_object* v___x_132_; 
v___x_131_ = lean_unsigned_to_nat(1u);
v___x_132_ = lean_nat_to_int(v___x_131_);
return v___x_132_;
}
}
static lean_object* _init_lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_program___closed__8(void){
_start:
{
lean_object* v___x_133_; lean_object* v___x_134_; 
v___x_133_ = lean_obj_once(&lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_program___closed__7, &lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_program___closed__7_once, _init_lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_program___closed__7);
v___x_134_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v___x_134_, 0, v___x_133_);
return v___x_134_;
}
}
static lean_object* _init_lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_program___closed__9(void){
_start:
{
lean_object* v___x_135_; lean_object* v___x_136_; lean_object* v___x_137_; 
v___x_135_ = lean_obj_once(&lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_program___closed__8, &lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_program___closed__8_once, _init_lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_program___closed__8);
v___x_136_ = ((lean_object*)(lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_program___closed__0));
v___x_137_ = lean_alloc_ctor(5, 2, 0);
lean_ctor_set(v___x_137_, 0, v___x_136_);
lean_ctor_set(v___x_137_, 1, v___x_135_);
return v___x_137_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_program(lean_object* v_internalValue_140_){
_start:
{
lean_object* v___x_141_; lean_object* v_id_142_; uint8_t v___x_143_; lean_object* v___x_144_; lean_object* v_id_145_; uint8_t v___x_146_; lean_object* v___x_147_; lean_object* v_id_148_; lean_object* v___x_149_; lean_object* v___x_150_; lean_object* v___x_151_; lean_object* v___x_152_; lean_object* v_id_153_; lean_object* v___x_154_; lean_object* v___x_155_; lean_object* v___x_156_; lean_object* v___x_157_; lean_object* v___x_158_; lean_object* v___x_159_; lean_object* v___x_160_; lean_object* v___x_161_; lean_object* v___x_162_; lean_object* v___x_163_; lean_object* v___x_164_; lean_object* v___x_165_; lean_object* v___x_166_; lean_object* v___x_167_; lean_object* v___x_168_; lean_object* v___x_169_; lean_object* v___x_170_; lean_object* v___x_171_; lean_object* v___x_172_; lean_object* v___x_173_; lean_object* v___x_174_; 
v___x_141_ = ((lean_object*)(lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_score));
v_id_142_ = lean_ctor_get(v___x_141_, 0);
v___x_143_ = 0;
v___x_144_ = ((lean_object*)(lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_flag));
v_id_145_ = lean_ctor_get(v___x_144_, 0);
v___x_146_ = 1;
v___x_147_ = ((lean_object*)(lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_internal));
v_id_148_ = lean_ctor_get(v___x_147_, 0);
lean_inc(v_id_142_);
v___x_149_ = lean_alloc_ctor(1, 1, 0);
lean_ctor_set(v___x_149_, 0, v_id_142_);
v___x_150_ = ((lean_object*)(lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_program___closed__2));
lean_inc_ref(v___x_149_);
v___x_151_ = lean_alloc_ctor(1, 2, 1);
lean_ctor_set(v___x_151_, 0, v___x_149_);
lean_ctor_set(v___x_151_, 1, v___x_150_);
lean_ctor_set_uint8(v___x_151_, sizeof(void*)*2, v___x_143_);
v___x_152_ = ((lean_object*)(lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_scratch));
v_id_153_ = lean_ctor_get(v___x_152_, 0);
lean_inc(v_id_145_);
v___x_154_ = lean_alloc_ctor(1, 1, 0);
lean_ctor_set(v___x_154_, 0, v_id_145_);
v___x_155_ = ((lean_object*)(lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_program___closed__3));
lean_inc_ref(v___x_154_);
v___x_156_ = lean_alloc_ctor(1, 2, 1);
lean_ctor_set(v___x_156_, 0, v___x_154_);
lean_ctor_set(v___x_156_, 1, v___x_155_);
lean_ctor_set_uint8(v___x_156_, sizeof(void*)*2, v___x_146_);
v___x_157_ = ((lean_object*)(lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_program___closed__4));
v___x_158_ = lean_alloc_ctor(1, 2, 1);
lean_ctor_set(v___x_158_, 0, v___x_149_);
lean_ctor_set(v___x_158_, 1, v___x_157_);
lean_ctor_set_uint8(v___x_158_, sizeof(void*)*2, v___x_143_);
v___x_159_ = ((lean_object*)(lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_program___closed__5));
v___x_160_ = lean_alloc_ctor(2, 2, 0);
lean_ctor_set(v___x_160_, 0, v___x_151_);
lean_ctor_set(v___x_160_, 1, v___x_156_);
v___x_161_ = ((lean_object*)(lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_program___closed__6));
v___x_162_ = lean_alloc_ctor(1, 2, 1);
lean_ctor_set(v___x_162_, 0, v___x_154_);
lean_ctor_set(v___x_162_, 1, v___x_161_);
lean_ctor_set_uint8(v___x_162_, sizeof(void*)*2, v___x_146_);
v___x_163_ = lean_alloc_ctor(2, 2, 0);
lean_ctor_set(v___x_163_, 0, v___x_158_);
lean_ctor_set(v___x_163_, 1, v___x_162_);
v___x_164_ = lean_alloc_ctor(3, 3, 0);
lean_ctor_set(v___x_164_, 0, v___x_159_);
lean_ctor_set(v___x_164_, 1, v___x_160_);
lean_ctor_set(v___x_164_, 2, v___x_163_);
lean_inc(v_id_148_);
v___x_165_ = lean_alloc_ctor(1, 1, 0);
lean_ctor_set(v___x_165_, 0, v_id_148_);
v___x_166_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v___x_166_, 0, v_internalValue_140_);
v___x_167_ = lean_alloc_ctor(1, 2, 1);
lean_ctor_set(v___x_167_, 0, v___x_165_);
lean_ctor_set(v___x_167_, 1, v___x_166_);
lean_ctor_set_uint8(v___x_167_, sizeof(void*)*2, v___x_143_);
lean_inc(v_id_153_);
v___x_168_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v___x_168_, 0, v_id_153_);
v___x_169_ = lean_obj_once(&lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_program___closed__9, &lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_program___closed__9_once, _init_lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_program___closed__9);
v___x_170_ = lean_alloc_ctor(1, 2, 1);
lean_ctor_set(v___x_170_, 0, v___x_168_);
lean_ctor_set(v___x_170_, 1, v___x_169_);
lean_ctor_set_uint8(v___x_170_, sizeof(void*)*2, v___x_143_);
v___x_171_ = lean_alloc_ctor(2, 2, 0);
lean_ctor_set(v___x_171_, 0, v___x_167_);
lean_ctor_set(v___x_171_, 1, v___x_170_);
v___x_172_ = lean_alloc_ctor(2, 2, 0);
lean_ctor_set(v___x_172_, 0, v___x_164_);
lean_ctor_set(v___x_172_, 1, v___x_171_);
v___x_173_ = ((lean_object*)(lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_program___closed__10));
v___x_174_ = lean_alloc_ctor(0, 2, 0);
lean_ctor_set(v___x_174_, 0, v___x_172_);
lean_ctor_set(v___x_174_, 1, v___x_173_);
return v___x_174_;
}
}
static lean_object* _init_lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_selected(void){
_start:
{
lean_object* v___x_175_; lean_object* v_id_176_; uint8_t v___x_177_; lean_object* v___x_178_; lean_object* v_id_179_; uint8_t v___x_180_; lean_object* v___x_181_; lean_object* v___x_182_; lean_object* v___x_183_; lean_object* v___x_184_; lean_object* v___x_185_; 
v___x_175_ = ((lean_object*)(lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_flag));
v_id_176_ = lean_ctor_get(v___x_175_, 0);
v___x_177_ = 1;
v___x_178_ = ((lean_object*)(lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_score));
v_id_179_ = lean_ctor_get(v___x_178_, 0);
v___x_180_ = 0;
lean_inc(v_id_176_);
v___x_181_ = lean_alloc_ctor(0, 1, 1);
lean_ctor_set(v___x_181_, 0, v_id_176_);
lean_ctor_set_uint8(v___x_181_, sizeof(void*)*1, v___x_177_);
lean_inc(v_id_179_);
v___x_182_ = lean_alloc_ctor(0, 1, 1);
lean_ctor_set(v___x_182_, 0, v_id_179_);
lean_ctor_set_uint8(v___x_182_, sizeof(void*)*1, v___x_180_);
v___x_183_ = lean_box(0);
v___x_184_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v___x_184_, 0, v___x_182_);
lean_ctor_set(v___x_184_, 1, v___x_183_);
v___x_185_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v___x_185_, 0, v___x_181_);
lean_ctor_set(v___x_185_, 1, v___x_184_);
return v___x_185_;
}
}
static lean_object* _init_lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_reversed(void){
_start:
{
lean_object* v___x_186_; lean_object* v_id_187_; uint8_t v___x_188_; lean_object* v___x_189_; lean_object* v_id_190_; uint8_t v___x_191_; lean_object* v___x_192_; lean_object* v___x_193_; lean_object* v___x_194_; lean_object* v___x_195_; lean_object* v___x_196_; 
v___x_186_ = ((lean_object*)(lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_score));
v_id_187_ = lean_ctor_get(v___x_186_, 0);
v___x_188_ = 0;
v___x_189_ = ((lean_object*)(lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_flag));
v_id_190_ = lean_ctor_get(v___x_189_, 0);
v___x_191_ = 1;
lean_inc(v_id_187_);
v___x_192_ = lean_alloc_ctor(0, 1, 1);
lean_ctor_set(v___x_192_, 0, v_id_187_);
lean_ctor_set_uint8(v___x_192_, sizeof(void*)*1, v___x_188_);
lean_inc(v_id_190_);
v___x_193_ = lean_alloc_ctor(0, 1, 1);
lean_ctor_set(v___x_193_, 0, v_id_190_);
lean_ctor_set_uint8(v___x_193_, sizeof(void*)*1, v___x_191_);
v___x_194_ = lean_box(0);
v___x_195_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v___x_195_, 0, v___x_193_);
lean_ctor_set(v___x_195_, 1, v___x_194_);
v___x_196_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v___x_196_, 0, v___x_192_);
lean_ctor_set(v___x_196_, 1, v___x_195_);
return v___x_196_;
}
}
static lean_object* _init_lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_returnOnly(void){
_start:
{
lean_object* v___x_197_; 
v___x_197_ = lean_box(0);
return v___x_197_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_filterTR_loop___at___00__private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_symbolicValues_spec__0___redArg(lean_object* v_values_198_, lean_object* v_a_199_, lean_object* v_a_200_){
_start:
{
if (lean_obj_tag(v_a_199_) == 0)
{
lean_object* v___x_201_; 
lean_dec_ref(v_values_198_);
v___x_201_ = l_List_reverse___redArg(v_a_200_);
return v___x_201_;
}
else
{
lean_object* v_head_202_; lean_object* v_tail_203_; lean_object* v___x_205_; uint8_t v_isShared_206_; uint8_t v_isSharedCheck_213_; 
v_head_202_ = lean_ctor_get(v_a_199_, 0);
v_tail_203_ = lean_ctor_get(v_a_199_, 1);
v_isSharedCheck_213_ = !lean_is_exclusive(v_a_199_);
if (v_isSharedCheck_213_ == 0)
{
v___x_205_ = v_a_199_;
v_isShared_206_ = v_isSharedCheck_213_;
goto v_resetjp_204_;
}
else
{
lean_inc(v_tail_203_);
lean_inc(v_head_202_);
lean_dec(v_a_199_);
v___x_205_ = lean_box(0);
v_isShared_206_ = v_isSharedCheck_213_;
goto v_resetjp_204_;
}
v_resetjp_204_:
{
uint8_t v___x_207_; 
lean_inc_ref(v_values_198_);
lean_inc(v_head_202_);
v___x_207_ = lp_llmlangLogosBinding_LLMLang_ProgramObservationSemantics_ObservationPath_active___redArg(v_head_202_, v_values_198_);
if (v___x_207_ == 0)
{
lean_del_object(v___x_205_);
lean_dec(v_head_202_);
v_a_199_ = v_tail_203_;
goto _start;
}
else
{
lean_object* v___x_210_; 
if (v_isShared_206_ == 0)
{
lean_ctor_set(v___x_205_, 1, v_a_200_);
v___x_210_ = v___x_205_;
goto v_reusejp_209_;
}
else
{
lean_object* v_reuseFailAlloc_212_; 
v_reuseFailAlloc_212_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v_reuseFailAlloc_212_, 0, v_head_202_);
lean_ctor_set(v_reuseFailAlloc_212_, 1, v_a_200_);
v___x_210_ = v_reuseFailAlloc_212_;
goto v_reusejp_209_;
}
v_reusejp_209_:
{
v_a_199_ = v_tail_203_;
v_a_200_ = v___x_210_;
goto _start;
}
}
}
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_mapTR_loop___at___00__private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_symbolicValues_spec__1___redArg(lean_object* v_values_214_, lean_object* v_a_215_, lean_object* v_a_216_){
_start:
{
if (lean_obj_tag(v_a_215_) == 0)
{
lean_object* v___x_217_; 
lean_dec_ref(v_values_214_);
v___x_217_ = l_List_reverse___redArg(v_a_216_);
return v___x_217_;
}
else
{
lean_object* v_head_218_; lean_object* v_tail_219_; lean_object* v___x_221_; uint8_t v_isShared_222_; uint8_t v_isSharedCheck_230_; 
v_head_218_ = lean_ctor_get(v_a_215_, 0);
v_tail_219_ = lean_ctor_get(v_a_215_, 1);
v_isSharedCheck_230_ = !lean_is_exclusive(v_a_215_);
if (v_isSharedCheck_230_ == 0)
{
v___x_221_ = v_a_215_;
v_isShared_222_ = v_isSharedCheck_230_;
goto v_resetjp_220_;
}
else
{
lean_inc(v_tail_219_);
lean_inc(v_head_218_);
lean_dec(v_a_215_);
v___x_221_ = lean_box(0);
v_isShared_222_ = v_isSharedCheck_230_;
goto v_resetjp_220_;
}
v_resetjp_220_:
{
lean_object* v_terms_223_; uint8_t v___x_224_; lean_object* v___x_225_; lean_object* v___x_227_; 
v_terms_223_ = lean_ctor_get(v_head_218_, 1);
lean_inc_ref(v_terms_223_);
lean_dec(v_head_218_);
v___x_224_ = 0;
lean_inc_ref(v_values_214_);
v___x_225_ = lp_llmlangLogosBinding_LLMLang_ProgramObservationSemantics_Observation_denote___redArg(v___x_224_, v_terms_223_, v_values_214_);
if (v_isShared_222_ == 0)
{
lean_ctor_set(v___x_221_, 1, v_a_216_);
lean_ctor_set(v___x_221_, 0, v___x_225_);
v___x_227_ = v___x_221_;
goto v_reusejp_226_;
}
else
{
lean_object* v_reuseFailAlloc_229_; 
v_reuseFailAlloc_229_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v_reuseFailAlloc_229_, 0, v___x_225_);
lean_ctor_set(v_reuseFailAlloc_229_, 1, v_a_216_);
v___x_227_ = v_reuseFailAlloc_229_;
goto v_reusejp_226_;
}
v_reusejp_226_:
{
v_a_215_ = v_tail_219_;
v_a_216_ = v___x_227_;
goto _start;
}
}
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_symbolicValues(lean_object* v_program_231_, lean_object* v_contract_232_, lean_object* v_values_233_){
_start:
{
lean_object* v___y_235_; uint8_t v___x_239_; lean_object* v___x_240_; lean_object* v___x_241_; 
v___x_239_ = 0;
v___x_240_ = lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_entry;
v___x_241_ = lp_llmlangLogosBinding_LLMLang_ProgramObservationSemantics_translateProgramObservations(v___x_239_, v_program_231_, v_contract_232_, v___x_240_);
if (lean_obj_tag(v___x_241_) == 0)
{
lean_object* v___x_242_; 
v___x_242_ = lean_box(0);
v___y_235_ = v___x_242_;
goto v___jp_234_;
}
else
{
lean_object* v_val_243_; 
v_val_243_ = lean_ctor_get(v___x_241_, 0);
lean_inc(v_val_243_);
lean_dec_ref_known(v___x_241_, 1);
v___y_235_ = v_val_243_;
goto v___jp_234_;
}
v___jp_234_:
{
lean_object* v___x_236_; lean_object* v___x_237_; lean_object* v___x_238_; 
v___x_236_ = lean_box(0);
lean_inc_ref(v_values_233_);
v___x_237_ = lp_llmlangLogosBinding_List_filterTR_loop___at___00__private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_symbolicValues_spec__0___redArg(v_values_233_, v___y_235_, v___x_236_);
v___x_238_ = lp_llmlangLogosBinding_List_mapTR_loop___at___00__private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_symbolicValues_spec__1___redArg(v_values_233_, v___x_237_, v___x_236_);
return v___x_238_;
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_filterTR_loop___at___00__private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_symbolicValues_spec__0(lean_object* v_contract_244_, lean_object* v_values_245_, lean_object* v_a_246_, lean_object* v_a_247_){
_start:
{
lean_object* v___x_248_; 
v___x_248_ = lp_llmlangLogosBinding_List_filterTR_loop___at___00__private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_symbolicValues_spec__0___redArg(v_values_245_, v_a_246_, v_a_247_);
return v___x_248_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_filterTR_loop___at___00__private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_symbolicValues_spec__0___boxed(lean_object* v_contract_249_, lean_object* v_values_250_, lean_object* v_a_251_, lean_object* v_a_252_){
_start:
{
lean_object* v_res_253_; 
v_res_253_ = lp_llmlangLogosBinding_List_filterTR_loop___at___00__private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_symbolicValues_spec__0(v_contract_249_, v_values_250_, v_a_251_, v_a_252_);
lean_dec(v_contract_249_);
return v_res_253_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_mapTR_loop___at___00__private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_symbolicValues_spec__1(lean_object* v_contract_254_, lean_object* v_values_255_, lean_object* v_a_256_, lean_object* v_a_257_){
_start:
{
lean_object* v___x_258_; 
v___x_258_ = lp_llmlangLogosBinding_List_mapTR_loop___at___00__private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_symbolicValues_spec__1___redArg(v_values_255_, v_a_256_, v_a_257_);
return v___x_258_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_mapTR_loop___at___00__private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_symbolicValues_spec__1___boxed(lean_object* v_contract_259_, lean_object* v_values_260_, lean_object* v_a_261_, lean_object* v_a_262_){
_start:
{
lean_object* v_res_263_; 
v_res_263_ = lp_llmlangLogosBinding_List_mapTR_loop___at___00__private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_symbolicValues_spec__1(v_contract_259_, v_values_260_, v_a_261_, v_a_262_);
lean_dec(v_contract_259_);
return v_res_263_;
}
}
lean_object* initialize_Init(uint8_t builtin);
lean_object* initialize_Init(uint8_t builtin);
lean_object* initialize_llmlangLogosBinding_ProgramObservationSemantics(uint8_t builtin);
void lean_initialize_runtime_module();
static bool _G_initialized = false;
LEAN_EXPORT lean_object* initialize_llmlangLogosBinding_ProgramObservationTests(uint8_t builtin) {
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
res = initialize_llmlangLogosBinding_ProgramObservationSemantics(builtin);
if (lean_io_result_is_error(res)) return res;
lean_dec_ref(res);
lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_entry = _init_lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_entry();
lean_mark_persistent(lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_entry);
lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_selected = _init_lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_selected();
lean_mark_persistent(lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_selected);
lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_reversed = _init_lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_reversed();
lean_mark_persistent(lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_reversed);
lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_returnOnly = _init_lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_returnOnly();
lean_mark_persistent(lp_llmlangLogosBinding___private_ProgramObservationTests_0__LLMLang_ProgramObservationTests_returnOnly);
return lean_io_result_mk_ok(lean_box(0));
}
#ifdef __cplusplus
}
#endif
