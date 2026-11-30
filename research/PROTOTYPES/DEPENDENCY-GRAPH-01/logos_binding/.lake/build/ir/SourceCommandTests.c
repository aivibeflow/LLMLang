// Lean compiler output
// Module: SourceCommandTests
// Imports: public import Init public meta import Init public import SourceCommandSemantics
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
uint8_t lean_nat_dec_eq(lean_object*, lean_object*);
static const lean_string_object lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_factor___closed__0_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 7, .m_capacity = 7, .m_length = 6, .m_data = "factor"};
static const lean_object* lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_factor___closed__0 = (const lean_object*)&lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_factor___closed__0_value;
static const lean_ctor_object lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_factor___closed__1_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*2 + 8, .m_other = 2, .m_tag = 0}, .m_objs = {((lean_object*)(((size_t)(1) << 1) | 1)),((lean_object*)&lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_factor___closed__0_value),LEAN_SCALAR_PTR_LITERAL(0, 0, 0, 0, 0, 0, 0, 0)}};
static const lean_object* lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_factor___closed__1 = (const lean_object*)&lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_factor___closed__1_value;
LEAN_EXPORT const lean_object* lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_factor = (const lean_object*)&lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_factor___closed__1_value;
static const lean_string_object lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_choice___closed__0_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 7, .m_capacity = 7, .m_length = 6, .m_data = "choice"};
static const lean_object* lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_choice___closed__0 = (const lean_object*)&lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_choice___closed__0_value;
static const lean_ctor_object lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_choice___closed__1_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*2 + 8, .m_other = 2, .m_tag = 0}, .m_objs = {((lean_object*)(((size_t)(2) << 1) | 1)),((lean_object*)&lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_choice___closed__0_value),LEAN_SCALAR_PTR_LITERAL(0, 1, 0, 0, 0, 0, 0, 0)}};
static const lean_object* lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_choice___closed__1 = (const lean_object*)&lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_choice___closed__1_value;
LEAN_EXPORT const lean_object* lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_choice = (const lean_object*)&lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_choice___closed__1_value;
static const lean_string_object lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_count___closed__0_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 6, .m_capacity = 6, .m_length = 5, .m_data = "count"};
static const lean_object* lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_count___closed__0 = (const lean_object*)&lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_count___closed__0_value;
static const lean_ctor_object lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_count___closed__1_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*2 + 8, .m_other = 2, .m_tag = 0}, .m_objs = {((lean_object*)(((size_t)(3) << 1) | 1)),((lean_object*)&lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_count___closed__0_value),LEAN_SCALAR_PTR_LITERAL(1, 0, 0, 0, 0, 0, 0, 0)}};
static const lean_object* lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_count___closed__1 = (const lean_object*)&lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_count___closed__1_value;
LEAN_EXPORT const lean_object* lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_count = (const lean_object*)&lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_count___closed__1_value;
static const lean_string_object lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_total___closed__0_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 6, .m_capacity = 6, .m_length = 5, .m_data = "total"};
static const lean_object* lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_total___closed__0 = (const lean_object*)&lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_total___closed__0_value;
static const lean_ctor_object lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_total___closed__1_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*2 + 8, .m_other = 2, .m_tag = 0}, .m_objs = {((lean_object*)(((size_t)(4) << 1) | 1)),((lean_object*)&lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_total___closed__0_value),LEAN_SCALAR_PTR_LITERAL(2, 0, 0, 0, 0, 0, 0, 0)}};
static const lean_object* lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_total___closed__1 = (const lean_object*)&lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_total___closed__1_value;
LEAN_EXPORT const lean_object* lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_total = (const lean_object*)&lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_total___closed__1_value;
static const lean_string_object lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_flag___closed__0_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 5, .m_capacity = 5, .m_length = 4, .m_data = "flag"};
static const lean_object* lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_flag___closed__0 = (const lean_object*)&lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_flag___closed__0_value;
static const lean_ctor_object lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_flag___closed__1_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*2 + 8, .m_other = 2, .m_tag = 0}, .m_objs = {((lean_object*)(((size_t)(5) << 1) | 1)),((lean_object*)&lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_flag___closed__0_value),LEAN_SCALAR_PTR_LITERAL(2, 1, 0, 0, 0, 0, 0, 0)}};
static const lean_object* lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_flag___closed__1 = (const lean_object*)&lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_flag___closed__1_value;
LEAN_EXPORT const lean_object* lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_flag = (const lean_object*)&lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_flag___closed__1_value;
static const lean_string_object lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_hidden___closed__0_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 7, .m_capacity = 7, .m_length = 6, .m_data = "hidden"};
static const lean_object* lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_hidden___closed__0 = (const lean_object*)&lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_hidden___closed__0_value;
static const lean_ctor_object lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_hidden___closed__1_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*2 + 8, .m_other = 2, .m_tag = 0}, .m_objs = {((lean_object*)(((size_t)(6) << 1) | 1)),((lean_object*)&lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_hidden___closed__0_value),LEAN_SCALAR_PTR_LITERAL(1, 0, 0, 0, 0, 0, 0, 0)}};
static const lean_object* lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_hidden___closed__1 = (const lean_object*)&lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_hidden___closed__1_value;
LEAN_EXPORT const lean_object* lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_hidden = (const lean_object*)&lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_hidden___closed__1_value;
static const lean_ctor_object lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_entry___closed__0_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*2 + 0, .m_other = 2, .m_tag = 1}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_hidden___closed__1_value),((lean_object*)(((size_t)(0) << 1) | 1))}};
static const lean_object* lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_entry___closed__0 = (const lean_object*)&lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_entry___closed__0_value;
static const lean_ctor_object lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_entry___closed__1_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*2 + 0, .m_other = 2, .m_tag = 1}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_flag___closed__1_value),((lean_object*)&lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_entry___closed__0_value)}};
static const lean_object* lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_entry___closed__1 = (const lean_object*)&lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_entry___closed__1_value;
static const lean_ctor_object lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_entry___closed__2_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*2 + 0, .m_other = 2, .m_tag = 1}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_total___closed__1_value),((lean_object*)&lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_entry___closed__1_value)}};
static const lean_object* lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_entry___closed__2 = (const lean_object*)&lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_entry___closed__2_value;
static const lean_ctor_object lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_entry___closed__3_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*2 + 0, .m_other = 2, .m_tag = 1}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_count___closed__1_value),((lean_object*)&lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_entry___closed__2_value)}};
static const lean_object* lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_entry___closed__3 = (const lean_object*)&lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_entry___closed__3_value;
static const lean_ctor_object lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_entry___closed__4_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*2 + 0, .m_other = 2, .m_tag = 1}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_choice___closed__1_value),((lean_object*)&lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_entry___closed__3_value)}};
static const lean_object* lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_entry___closed__4 = (const lean_object*)&lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_entry___closed__4_value;
static const lean_ctor_object lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_entry___closed__5_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*2 + 0, .m_other = 2, .m_tag = 1}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_factor___closed__1_value),((lean_object*)&lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_entry___closed__4_value)}};
static const lean_object* lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_entry___closed__5 = (const lean_object*)&lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_entry___closed__5_value;
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_entry;
static lean_once_cell_t lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_initial___lam__0___closed__0_once = LEAN_ONCE_CELL_INITIALIZER;
static lean_object* lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_initial___lam__0___closed__0;
static lean_once_cell_t lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_initial___lam__0___closed__1_once = LEAN_ONCE_CELL_INITIALIZER;
static lean_object* lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_initial___lam__0___closed__1;
static lean_once_cell_t lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_initial___lam__0___closed__2_once = LEAN_ONCE_CELL_INITIALIZER;
static lean_object* lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_initial___lam__0___closed__2;
static lean_once_cell_t lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_initial___lam__0___closed__3_once = LEAN_ONCE_CELL_INITIALIZER;
static lean_object* lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_initial___lam__0___closed__3;
static lean_once_cell_t lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_initial___lam__0___closed__4_once = LEAN_ONCE_CELL_INITIALIZER;
static lean_object* lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_initial___lam__0___closed__4;
static lean_once_cell_t lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_initial___lam__0___closed__5_once = LEAN_ONCE_CELL_INITIALIZER;
static lean_object* lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_initial___lam__0___closed__5;
static lean_once_cell_t lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_initial___lam__0___closed__6_once = LEAN_ONCE_CELL_INITIALIZER;
static lean_object* lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_initial___lam__0___closed__6;
static lean_once_cell_t lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_initial___lam__0___closed__7_once = LEAN_ONCE_CELL_INITIALIZER;
static lean_object* lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_initial___lam__0___closed__7;
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_initial___lam__0(uint8_t, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_initial___lam__0___boxed(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_initial(uint8_t);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_initial___boxed(lean_object*);
static const lean_ctor_object lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_accumulate___closed__0_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 2}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_factor___closed__0_value)}};
static const lean_object* lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_accumulate___closed__0 = (const lean_object*)&lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_accumulate___closed__0_value;
static lean_once_cell_t lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_accumulate___closed__1_once = LEAN_ONCE_CELL_INITIALIZER;
static lean_object* lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_accumulate___closed__1;
static lean_once_cell_t lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_accumulate___closed__2_once = LEAN_ONCE_CELL_INITIALIZER;
static lean_object* lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_accumulate___closed__2;
static lean_once_cell_t lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_accumulate___closed__3_once = LEAN_ONCE_CELL_INITIALIZER;
static lean_object* lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_accumulate___closed__3;
static const lean_ctor_object lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_accumulate___closed__4_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 3}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_choice___closed__0_value)}};
static const lean_object* lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_accumulate___closed__4 = (const lean_object*)&lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_accumulate___closed__4_value;
static lean_once_cell_t lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_accumulate___closed__5_once = LEAN_ONCE_CELL_INITIALIZER;
static lean_object* lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_accumulate___closed__5;
static const lean_ctor_object lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_accumulate___closed__6_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 2}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_total___closed__0_value)}};
static const lean_object* lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_accumulate___closed__6 = (const lean_object*)&lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_accumulate___closed__6_value;
static const lean_ctor_object lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_accumulate___closed__7_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 2}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_count___closed__0_value)}};
static const lean_object* lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_accumulate___closed__7 = (const lean_object*)&lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_accumulate___closed__7_value;
static const lean_ctor_object lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_accumulate___closed__8_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*2 + 0, .m_other = 2, .m_tag = 5}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_accumulate___closed__6_value),((lean_object*)&lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_accumulate___closed__7_value)}};
static const lean_object* lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_accumulate___closed__8 = (const lean_object*)&lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_accumulate___closed__8_value;
static lean_once_cell_t lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_accumulate___closed__9_once = LEAN_ONCE_CELL_INITIALIZER;
static lean_object* lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_accumulate___closed__9;
static const lean_ctor_object lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_accumulate___closed__10_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*2 + 0, .m_other = 2, .m_tag = 5}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_accumulate___closed__7_value),((lean_object*)&lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_accumulate___closed__6_value)}};
static const lean_object* lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_accumulate___closed__10 = (const lean_object*)&lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_accumulate___closed__10_value;
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_accumulate;
static lean_once_cell_t lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_conditional___closed__0_once = LEAN_ONCE_CELL_INITIALIZER;
static lean_object* lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_conditional___closed__0;
static lean_once_cell_t lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_conditional___closed__1_once = LEAN_ONCE_CELL_INITIALIZER;
static lean_object* lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_conditional___closed__1;
static lean_once_cell_t lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_conditional___closed__2_once = LEAN_ONCE_CELL_INITIALIZER;
static lean_object* lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_conditional___closed__2;
static const lean_ctor_object lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_conditional___closed__3_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*0 + 8, .m_other = 0, .m_tag = 1}, .m_objs = {LEAN_SCALAR_PTR_LITERAL(1, 0, 0, 0, 0, 0, 0, 0)}};
static const lean_object* lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_conditional___closed__3 = (const lean_object*)&lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_conditional___closed__3_value;
static lean_once_cell_t lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_conditional___closed__4_once = LEAN_ONCE_CELL_INITIALIZER;
static lean_object* lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_conditional___closed__4;
static lean_once_cell_t lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_conditional___closed__5_once = LEAN_ONCE_CELL_INITIALIZER;
static lean_object* lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_conditional___closed__5;
static const lean_ctor_object lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_conditional___closed__6_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 3}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_flag___closed__0_value)}};
static const lean_object* lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_conditional___closed__6 = (const lean_object*)&lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_conditional___closed__6_value;
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_conditional;
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_assignAfterJoin;
static lean_object* _init_lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_entry(void){
_start:
{
lean_object* v___x_61_; lean_object* v_id_62_; lean_object* v___x_63_; lean_object* v_id_64_; lean_object* v___x_65_; lean_object* v_id_66_; lean_object* v___x_67_; lean_object* v_id_68_; lean_object* v___x_69_; lean_object* v_id_70_; lean_object* v___x_71_; lean_object* v___x_72_; lean_object* v___x_73_; lean_object* v___x_74_; lean_object* v___x_75_; lean_object* v___x_76_; lean_object* v___x_77_; lean_object* v___x_78_; lean_object* v___x_79_; lean_object* v___x_80_; 
v___x_61_ = ((lean_object*)(lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_factor));
v_id_62_ = lean_ctor_get(v___x_61_, 0);
v___x_63_ = ((lean_object*)(lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_choice));
v_id_64_ = lean_ctor_get(v___x_63_, 0);
v___x_65_ = ((lean_object*)(lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_count));
v_id_66_ = lean_ctor_get(v___x_65_, 0);
v___x_67_ = ((lean_object*)(lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_total));
v_id_68_ = lean_ctor_get(v___x_67_, 0);
v___x_69_ = ((lean_object*)(lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_flag));
v_id_70_ = lean_ctor_get(v___x_69_, 0);
v___x_71_ = lean_box(0);
v___x_72_ = ((lean_object*)(lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_entry___closed__5));
lean_inc(v_id_70_);
v___x_73_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v___x_73_, 0, v_id_70_);
lean_ctor_set(v___x_73_, 1, v___x_71_);
lean_inc(v_id_68_);
v___x_74_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v___x_74_, 0, v_id_68_);
lean_ctor_set(v___x_74_, 1, v___x_73_);
lean_inc_ref(v___x_74_);
lean_inc(v_id_66_);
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
lean_ctor_set(v___x_78_, 0, v_id_64_);
lean_ctor_set(v___x_78_, 1, v___x_74_);
v___x_79_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v___x_79_, 0, v_id_62_);
lean_ctor_set(v___x_79_, 1, v___x_78_);
v___x_80_ = lean_alloc_ctor(0, 3, 0);
lean_ctor_set(v___x_80_, 0, v___x_72_);
lean_ctor_set(v___x_80_, 1, v___x_77_);
lean_ctor_set(v___x_80_, 2, v___x_79_);
return v___x_80_;
}
}
static lean_object* _init_lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_initial___lam__0___closed__0(void){
_start:
{
lean_object* v___x_81_; lean_object* v___x_82_; 
v___x_81_ = lean_unsigned_to_nat(10u);
v___x_82_ = lean_nat_to_int(v___x_81_);
return v___x_82_;
}
}
static lean_object* _init_lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_initial___lam__0___closed__1(void){
_start:
{
lean_object* v___x_83_; lean_object* v___x_84_; 
v___x_83_ = lean_obj_once(&lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_initial___lam__0___closed__0, &lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_initial___lam__0___closed__0_once, _init_lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_initial___lam__0___closed__0);
v___x_84_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v___x_84_, 0, v___x_83_);
return v___x_84_;
}
}
static lean_object* _init_lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_initial___lam__0___closed__2(void){
_start:
{
lean_object* v___x_85_; uint8_t v___x_86_; lean_object* v___x_87_; lean_object* v___x_88_; 
v___x_85_ = lean_obj_once(&lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_initial___lam__0___closed__1, &lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_initial___lam__0___closed__1_once, _init_lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_initial___lam__0___closed__1);
v___x_86_ = 0;
v___x_87_ = lean_box(v___x_86_);
v___x_88_ = lean_alloc_ctor(0, 2, 0);
lean_ctor_set(v___x_88_, 0, v___x_87_);
lean_ctor_set(v___x_88_, 1, v___x_85_);
return v___x_88_;
}
}
static lean_object* _init_lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_initial___lam__0___closed__3(void){
_start:
{
lean_object* v___x_89_; lean_object* v___x_90_; 
v___x_89_ = lean_obj_once(&lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_initial___lam__0___closed__2, &lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_initial___lam__0___closed__2_once, _init_lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_initial___lam__0___closed__2);
v___x_90_ = lean_alloc_ctor(1, 1, 0);
lean_ctor_set(v___x_90_, 0, v___x_89_);
return v___x_90_;
}
}
static lean_object* _init_lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_initial___lam__0___closed__4(void){
_start:
{
lean_object* v___x_91_; lean_object* v___x_92_; 
v___x_91_ = lean_unsigned_to_nat(4u);
v___x_92_ = lean_nat_to_int(v___x_91_);
return v___x_92_;
}
}
static lean_object* _init_lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_initial___lam__0___closed__5(void){
_start:
{
lean_object* v___x_93_; lean_object* v___x_94_; 
v___x_93_ = lean_obj_once(&lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_initial___lam__0___closed__4, &lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_initial___lam__0___closed__4_once, _init_lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_initial___lam__0___closed__4);
v___x_94_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v___x_94_, 0, v___x_93_);
return v___x_94_;
}
}
static lean_object* _init_lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_initial___lam__0___closed__6(void){
_start:
{
lean_object* v___x_95_; uint8_t v___x_96_; lean_object* v___x_97_; lean_object* v___x_98_; 
v___x_95_ = lean_obj_once(&lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_initial___lam__0___closed__5, &lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_initial___lam__0___closed__5_once, _init_lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_initial___lam__0___closed__5);
v___x_96_ = 0;
v___x_97_ = lean_box(v___x_96_);
v___x_98_ = lean_alloc_ctor(0, 2, 0);
lean_ctor_set(v___x_98_, 0, v___x_97_);
lean_ctor_set(v___x_98_, 1, v___x_95_);
return v___x_98_;
}
}
static lean_object* _init_lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_initial___lam__0___closed__7(void){
_start:
{
lean_object* v___x_99_; lean_object* v___x_100_; 
v___x_99_ = lean_obj_once(&lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_initial___lam__0___closed__6, &lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_initial___lam__0___closed__6_once, _init_lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_initial___lam__0___closed__6);
v___x_100_ = lean_alloc_ctor(1, 1, 0);
lean_ctor_set(v___x_100_, 0, v___x_99_);
return v___x_100_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_initial___lam__0(uint8_t v_branch_101_, lean_object* v_x_102_){
_start:
{
lean_object* v___x_103_; uint8_t v___x_104_; 
v___x_103_ = lean_unsigned_to_nat(1u);
v___x_104_ = lean_nat_dec_eq(v_x_102_, v___x_103_);
if (v___x_104_ == 0)
{
lean_object* v___x_105_; uint8_t v___x_106_; 
v___x_105_ = lean_unsigned_to_nat(2u);
v___x_106_ = lean_nat_dec_eq(v_x_102_, v___x_105_);
if (v___x_106_ == 0)
{
lean_object* v___x_107_; uint8_t v___x_108_; 
v___x_107_ = lean_unsigned_to_nat(4u);
v___x_108_ = lean_nat_dec_eq(v_x_102_, v___x_107_);
if (v___x_108_ == 0)
{
lean_object* v___x_109_; uint8_t v___x_110_; 
v___x_109_ = lean_unsigned_to_nat(5u);
v___x_110_ = lean_nat_dec_eq(v_x_102_, v___x_109_);
if (v___x_110_ == 0)
{
lean_object* v___x_111_; 
v___x_111_ = lean_box(0);
return v___x_111_;
}
else
{
uint8_t v___x_112_; lean_object* v___x_113_; lean_object* v___x_114_; lean_object* v___x_115_; lean_object* v___x_116_; 
v___x_112_ = 1;
v___x_113_ = lean_alloc_ctor(1, 0, 1);
lean_ctor_set_uint8(v___x_113_, 0, v___x_108_);
v___x_114_ = lean_box(v___x_112_);
v___x_115_ = lean_alloc_ctor(0, 2, 0);
lean_ctor_set(v___x_115_, 0, v___x_114_);
lean_ctor_set(v___x_115_, 1, v___x_113_);
v___x_116_ = lean_alloc_ctor(1, 1, 0);
lean_ctor_set(v___x_116_, 0, v___x_115_);
return v___x_116_;
}
}
else
{
lean_object* v___x_117_; 
v___x_117_ = lean_obj_once(&lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_initial___lam__0___closed__3, &lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_initial___lam__0___closed__3_once, _init_lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_initial___lam__0___closed__3);
return v___x_117_;
}
}
else
{
uint8_t v___x_118_; lean_object* v___x_119_; lean_object* v___x_120_; lean_object* v___x_121_; lean_object* v___x_122_; 
v___x_118_ = 1;
v___x_119_ = lean_alloc_ctor(1, 0, 1);
lean_ctor_set_uint8(v___x_119_, 0, v_branch_101_);
v___x_120_ = lean_box(v___x_118_);
v___x_121_ = lean_alloc_ctor(0, 2, 0);
lean_ctor_set(v___x_121_, 0, v___x_120_);
lean_ctor_set(v___x_121_, 1, v___x_119_);
v___x_122_ = lean_alloc_ctor(1, 1, 0);
lean_ctor_set(v___x_122_, 0, v___x_121_);
return v___x_122_;
}
}
else
{
lean_object* v___x_123_; 
v___x_123_ = lean_obj_once(&lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_initial___lam__0___closed__7, &lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_initial___lam__0___closed__7_once, _init_lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_initial___lam__0___closed__7);
return v___x_123_;
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_initial___lam__0___boxed(lean_object* v_branch_124_, lean_object* v_x_125_){
_start:
{
uint8_t v_branch_boxed_126_; lean_object* v_res_127_; 
v_branch_boxed_126_ = lean_unbox(v_branch_124_);
v_res_127_ = lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_initial___lam__0(v_branch_boxed_126_, v_x_125_);
lean_dec(v_x_125_);
return v_res_127_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_initial(uint8_t v_branch_128_){
_start:
{
lean_object* v___x_129_; lean_object* v___f_130_; lean_object* v___x_131_; lean_object* v___x_132_; 
v___x_129_ = lean_box(v_branch_128_);
v___f_130_ = lean_alloc_closure((void*)(lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_initial___lam__0___boxed), 2, 1);
lean_closure_set(v___f_130_, 0, v___x_129_);
v___x_131_ = lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_entry;
v___x_132_ = lean_alloc_ctor(0, 2, 0);
lean_ctor_set(v___x_132_, 0, v___x_131_);
lean_ctor_set(v___x_132_, 1, v___f_130_);
return v___x_132_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_initial___boxed(lean_object* v_branch_133_){
_start:
{
uint8_t v_branch_boxed_134_; lean_object* v_res_135_; 
v_branch_boxed_134_ = lean_unbox(v_branch_133_);
v_res_135_ = lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_initial(v_branch_boxed_134_);
return v_res_135_;
}
}
static lean_object* _init_lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_accumulate___closed__1(void){
_start:
{
lean_object* v___x_138_; lean_object* v___x_139_; 
v___x_138_ = lean_unsigned_to_nat(1u);
v___x_139_ = lean_nat_to_int(v___x_138_);
return v___x_139_;
}
}
static lean_object* _init_lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_accumulate___closed__2(void){
_start:
{
lean_object* v___x_140_; lean_object* v___x_141_; 
v___x_140_ = lean_obj_once(&lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_accumulate___closed__1, &lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_accumulate___closed__1_once, _init_lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_accumulate___closed__1);
v___x_141_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v___x_141_, 0, v___x_140_);
return v___x_141_;
}
}
static lean_object* _init_lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_accumulate___closed__3(void){
_start:
{
lean_object* v___x_142_; lean_object* v___x_143_; lean_object* v___x_144_; 
v___x_142_ = lean_obj_once(&lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_accumulate___closed__2, &lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_accumulate___closed__2_once, _init_lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_accumulate___closed__2);
v___x_143_ = ((lean_object*)(lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_accumulate___closed__0));
v___x_144_ = lean_alloc_ctor(5, 2, 0);
lean_ctor_set(v___x_144_, 0, v___x_143_);
lean_ctor_set(v___x_144_, 1, v___x_142_);
return v___x_144_;
}
}
static lean_object* _init_lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_accumulate___closed__5(void){
_start:
{
lean_object* v___x_147_; lean_object* v___x_148_; lean_object* v___x_149_; 
v___x_147_ = lean_obj_once(&lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_accumulate___closed__2, &lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_accumulate___closed__2_once, _init_lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_accumulate___closed__2);
v___x_148_ = ((lean_object*)(lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_accumulate___closed__0));
v___x_149_ = lean_alloc_ctor(6, 2, 0);
lean_ctor_set(v___x_149_, 0, v___x_148_);
lean_ctor_set(v___x_149_, 1, v___x_147_);
return v___x_149_;
}
}
static lean_object* _init_lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_accumulate___closed__9(void){
_start:
{
lean_object* v___x_157_; lean_object* v___x_158_; lean_object* v___x_159_; 
v___x_157_ = lean_obj_once(&lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_accumulate___closed__2, &lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_accumulate___closed__2_once, _init_lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_accumulate___closed__2);
v___x_158_ = ((lean_object*)(lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_accumulate___closed__6));
v___x_159_ = lean_alloc_ctor(5, 2, 0);
lean_ctor_set(v___x_159_, 0, v___x_158_);
lean_ctor_set(v___x_159_, 1, v___x_157_);
return v___x_159_;
}
}
static lean_object* _init_lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_accumulate(void){
_start:
{
lean_object* v___x_163_; lean_object* v_id_164_; uint8_t v___x_165_; lean_object* v___x_166_; lean_object* v_id_167_; lean_object* v___x_168_; lean_object* v___x_169_; lean_object* v___x_170_; lean_object* v___x_171_; lean_object* v___x_172_; lean_object* v___x_173_; lean_object* v___x_174_; lean_object* v___x_175_; lean_object* v___x_176_; lean_object* v___x_177_; lean_object* v___x_178_; lean_object* v___x_179_; lean_object* v___x_180_; lean_object* v___x_181_; lean_object* v___x_182_; lean_object* v___x_183_; 
v___x_163_ = ((lean_object*)(lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_count));
v_id_164_ = lean_ctor_get(v___x_163_, 0);
v___x_165_ = 0;
v___x_166_ = ((lean_object*)(lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_total));
v_id_167_ = lean_ctor_get(v___x_166_, 0);
lean_inc(v_id_164_);
v___x_168_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v___x_168_, 0, v_id_164_);
v___x_169_ = lean_obj_once(&lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_accumulate___closed__3, &lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_accumulate___closed__3_once, _init_lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_accumulate___closed__3);
lean_inc_ref_n(v___x_168_, 2);
v___x_170_ = lean_alloc_ctor(1, 2, 1);
lean_ctor_set(v___x_170_, 0, v___x_168_);
lean_ctor_set(v___x_170_, 1, v___x_169_);
lean_ctor_set_uint8(v___x_170_, sizeof(void*)*2, v___x_165_);
v___x_171_ = ((lean_object*)(lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_accumulate___closed__4));
v___x_172_ = lean_obj_once(&lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_accumulate___closed__5, &lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_accumulate___closed__5_once, _init_lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_accumulate___closed__5);
v___x_173_ = lean_alloc_ctor(1, 2, 1);
lean_ctor_set(v___x_173_, 0, v___x_168_);
lean_ctor_set(v___x_173_, 1, v___x_172_);
lean_ctor_set_uint8(v___x_173_, sizeof(void*)*2, v___x_165_);
v___x_174_ = lean_alloc_ctor(3, 3, 0);
lean_ctor_set(v___x_174_, 0, v___x_171_);
lean_ctor_set(v___x_174_, 1, v___x_170_);
lean_ctor_set(v___x_174_, 2, v___x_173_);
lean_inc(v_id_167_);
v___x_175_ = lean_alloc_ctor(1, 1, 0);
lean_ctor_set(v___x_175_, 0, v_id_167_);
v___x_176_ = ((lean_object*)(lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_accumulate___closed__8));
v___x_177_ = lean_alloc_ctor(1, 2, 1);
lean_ctor_set(v___x_177_, 0, v___x_175_);
lean_ctor_set(v___x_177_, 1, v___x_176_);
lean_ctor_set_uint8(v___x_177_, sizeof(void*)*2, v___x_165_);
v___x_178_ = lean_obj_once(&lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_accumulate___closed__9, &lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_accumulate___closed__9_once, _init_lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_accumulate___closed__9);
v___x_179_ = lean_alloc_ctor(1, 2, 1);
lean_ctor_set(v___x_179_, 0, v___x_168_);
lean_ctor_set(v___x_179_, 1, v___x_178_);
lean_ctor_set_uint8(v___x_179_, sizeof(void*)*2, v___x_165_);
v___x_180_ = lean_alloc_ctor(2, 2, 0);
lean_ctor_set(v___x_180_, 0, v___x_177_);
lean_ctor_set(v___x_180_, 1, v___x_179_);
v___x_181_ = lean_alloc_ctor(2, 2, 0);
lean_ctor_set(v___x_181_, 0, v___x_174_);
lean_ctor_set(v___x_181_, 1, v___x_180_);
v___x_182_ = ((lean_object*)(lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_accumulate___closed__10));
v___x_183_ = lean_alloc_ctor(0, 2, 0);
lean_ctor_set(v___x_183_, 0, v___x_181_);
lean_ctor_set(v___x_183_, 1, v___x_182_);
return v___x_183_;
}
}
static lean_object* _init_lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_conditional___closed__0(void){
_start:
{
lean_object* v___x_184_; lean_object* v___x_185_; 
v___x_184_ = lean_unsigned_to_nat(0u);
v___x_185_ = lean_nat_to_int(v___x_184_);
return v___x_185_;
}
}
static lean_object* _init_lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_conditional___closed__1(void){
_start:
{
lean_object* v___x_186_; lean_object* v___x_187_; 
v___x_186_ = lean_obj_once(&lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_conditional___closed__0, &lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_conditional___closed__0_once, _init_lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_conditional___closed__0);
v___x_187_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v___x_187_, 0, v___x_186_);
return v___x_187_;
}
}
static lean_object* _init_lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_conditional___closed__2(void){
_start:
{
lean_object* v___x_188_; lean_object* v___x_189_; lean_object* v___x_190_; 
v___x_188_ = ((lean_object*)(lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_accumulate___closed__0));
v___x_189_ = lean_obj_once(&lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_conditional___closed__1, &lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_conditional___closed__1_once, _init_lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_conditional___closed__1);
v___x_190_ = lean_alloc_ctor(11, 2, 0);
lean_ctor_set(v___x_190_, 0, v___x_189_);
lean_ctor_set(v___x_190_, 1, v___x_188_);
return v___x_190_;
}
}
static lean_object* _init_lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_conditional___closed__4(void){
_start:
{
lean_object* v___x_193_; lean_object* v___x_194_; 
v___x_193_ = lean_unsigned_to_nat(8u);
v___x_194_ = lean_nat_to_int(v___x_193_);
return v___x_194_;
}
}
static lean_object* _init_lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_conditional___closed__5(void){
_start:
{
lean_object* v___x_195_; lean_object* v___x_196_; 
v___x_195_ = lean_obj_once(&lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_conditional___closed__4, &lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_conditional___closed__4_once, _init_lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_conditional___closed__4);
v___x_196_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v___x_196_, 0, v___x_195_);
return v___x_196_;
}
}
static lean_object* _init_lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_conditional(void){
_start:
{
lean_object* v___x_199_; lean_object* v_id_200_; uint8_t v___x_201_; lean_object* v___x_202_; lean_object* v_id_203_; uint8_t v___x_204_; lean_object* v___x_205_; lean_object* v___x_206_; lean_object* v___x_207_; lean_object* v___x_208_; lean_object* v___x_209_; lean_object* v___x_210_; lean_object* v___x_211_; lean_object* v___x_212_; lean_object* v___x_213_; lean_object* v___x_214_; lean_object* v___x_215_; lean_object* v___x_216_; lean_object* v___x_217_; 
v___x_199_ = ((lean_object*)(lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_flag));
v_id_200_ = lean_ctor_get(v___x_199_, 0);
v___x_201_ = 1;
v___x_202_ = ((lean_object*)(lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_count));
v_id_203_ = lean_ctor_get(v___x_202_, 0);
v___x_204_ = 0;
v___x_205_ = ((lean_object*)(lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_accumulate___closed__4));
v___x_206_ = lean_obj_once(&lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_conditional___closed__2, &lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_conditional___closed__2_once, _init_lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_conditional___closed__2);
lean_inc(v_id_200_);
v___x_207_ = lean_alloc_ctor(1, 1, 0);
lean_ctor_set(v___x_207_, 0, v_id_200_);
v___x_208_ = ((lean_object*)(lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_conditional___closed__3));
v___x_209_ = lean_alloc_ctor(1, 2, 1);
lean_ctor_set(v___x_209_, 0, v___x_207_);
lean_ctor_set(v___x_209_, 1, v___x_208_);
lean_ctor_set_uint8(v___x_209_, sizeof(void*)*2, v___x_201_);
v___x_210_ = lean_box(0);
v___x_211_ = lean_alloc_ctor(3, 3, 0);
lean_ctor_set(v___x_211_, 0, v___x_206_);
lean_ctor_set(v___x_211_, 1, v___x_209_);
lean_ctor_set(v___x_211_, 2, v___x_210_);
lean_inc(v_id_203_);
v___x_212_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v___x_212_, 0, v_id_203_);
v___x_213_ = lean_obj_once(&lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_conditional___closed__5, &lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_conditional___closed__5_once, _init_lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_conditional___closed__5);
v___x_214_ = lean_alloc_ctor(1, 2, 1);
lean_ctor_set(v___x_214_, 0, v___x_212_);
lean_ctor_set(v___x_214_, 1, v___x_213_);
lean_ctor_set_uint8(v___x_214_, sizeof(void*)*2, v___x_204_);
v___x_215_ = lean_alloc_ctor(3, 3, 0);
lean_ctor_set(v___x_215_, 0, v___x_205_);
lean_ctor_set(v___x_215_, 1, v___x_211_);
lean_ctor_set(v___x_215_, 2, v___x_214_);
v___x_216_ = ((lean_object*)(lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_conditional___closed__6));
v___x_217_ = lean_alloc_ctor(0, 2, 0);
lean_ctor_set(v___x_217_, 0, v___x_215_);
lean_ctor_set(v___x_217_, 1, v___x_216_);
return v___x_217_;
}
}
static lean_object* _init_lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_assignAfterJoin(void){
_start:
{
lean_object* v___x_218_; lean_object* v_body_219_; lean_object* v___x_220_; lean_object* v_id_221_; uint8_t v___x_222_; lean_object* v___x_223_; lean_object* v___x_224_; lean_object* v___x_225_; lean_object* v___x_226_; lean_object* v___x_227_; lean_object* v___x_228_; 
v___x_218_ = lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_conditional;
v_body_219_ = lean_ctor_get(v___x_218_, 0);
v___x_220_ = ((lean_object*)(lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_count));
v_id_221_ = lean_ctor_get(v___x_220_, 0);
v___x_222_ = 0;
lean_inc(v_id_221_);
v___x_223_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v___x_223_, 0, v_id_221_);
v___x_224_ = ((lean_object*)(lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_accumulate___closed__6));
v___x_225_ = lean_alloc_ctor(1, 2, 1);
lean_ctor_set(v___x_225_, 0, v___x_223_);
lean_ctor_set(v___x_225_, 1, v___x_224_);
lean_ctor_set_uint8(v___x_225_, sizeof(void*)*2, v___x_222_);
lean_inc(v_body_219_);
v___x_226_ = lean_alloc_ctor(2, 2, 0);
lean_ctor_set(v___x_226_, 0, v_body_219_);
lean_ctor_set(v___x_226_, 1, v___x_225_);
v___x_227_ = ((lean_object*)(lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_accumulate___closed__7));
v___x_228_ = lean_alloc_ctor(0, 2, 0);
lean_ctor_set(v___x_228_, 0, v___x_226_);
lean_ctor_set(v___x_228_, 1, v___x_227_);
return v___x_228_;
}
}
lean_object* initialize_Init(uint8_t builtin);
lean_object* initialize_Init(uint8_t builtin);
lean_object* initialize_llmlangLogosBinding_SourceCommandSemantics(uint8_t builtin);
void lean_initialize_runtime_module();
static bool _G_initialized = false;
LEAN_EXPORT lean_object* initialize_llmlangLogosBinding_SourceCommandTests(uint8_t builtin) {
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
res = initialize_llmlangLogosBinding_SourceCommandSemantics(builtin);
if (lean_io_result_is_error(res)) return res;
lean_dec_ref(res);
lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_entry = _init_lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_entry();
lean_mark_persistent(lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_entry);
lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_accumulate = _init_lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_accumulate();
lean_mark_persistent(lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_accumulate);
lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_conditional = _init_lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_conditional();
lean_mark_persistent(lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_conditional);
lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_assignAfterJoin = _init_lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_assignAfterJoin();
lean_mark_persistent(lp_llmlangLogosBinding___private_SourceCommandTests_0__LLMLang_SourceCommandTests_assignAfterJoin);
return lean_io_result_mk_ok(lean_box(0));
}
#ifdef __cplusplus
}
#endif
