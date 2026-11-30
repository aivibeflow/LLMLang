// Lean compiler output
// Module: SourceSyntax
// Imports: public import Init public meta import Init public import SourceQuerySemantics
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
uint8_t lean_nat_dec_eq(lean_object*, lean_object*);
uint8_t lean_nat_dec_le(lean_object*, lean_object*);
lean_object* lean_nat_to_int(lean_object*);
lean_object* l_Nat_reprFast(lean_object*);
lean_object* lean_string_length(lean_object*);
lean_object* l_String_quote(lean_object*);
lean_object* l_Repr_addAppParen(lean_object*, lean_object*);
uint8_t lean_nat_dec_le(lean_object*, lean_object*);
lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_instReprExprSort_repr(uint8_t, lean_object*);
lean_object* l_List_mapTR_loop___redArg(lean_object*, lean_object*, lean_object*);
uint8_t l_List_nodupDecidable___redArg(lean_object*, lean_object*);
lean_object* l_instDecidableEqString___boxed(lean_object*, lean_object*);
uint8_t l_List_elem___redArg(lean_object*, lean_object*, lean_object*);
uint8_t l_List_decidableBAll___redArg(lean_object*, lean_object*);
uint8_t lean_string_dec_eq(lean_object*, lean_object*);
uint8_t l_instDecidableEqList___redArg(lean_object*, lean_object*, lean_object*);
LEAN_EXPORT uint8_t lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableEqVariableId_decEq(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableEqVariableId_decEq___boxed(lean_object*, lean_object*);
LEAN_EXPORT uint8_t lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableEqVariableId(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableEqVariableId___boxed(lean_object*, lean_object*);
LEAN_EXPORT uint8_t lp_llmlangLogosBinding_LLMLang_SourceSyntax_instBEqVariableId_beq(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_instBEqVariableId_beq___boxed(lean_object*, lean_object*);
static const lean_closure_object lp_llmlangLogosBinding_LLMLang_SourceSyntax_instBEqVariableId___closed__0_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_closure_object) + sizeof(void*)*0, .m_other = 0, .m_tag = 245}, .m_fun = (void*)lp_llmlangLogosBinding_LLMLang_SourceSyntax_instBEqVariableId_beq___boxed, .m_arity = 2, .m_num_fixed = 0, .m_objs = {} };
static const lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_instBEqVariableId___closed__0 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceSyntax_instBEqVariableId___closed__0_value;
LEAN_EXPORT const lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_instBEqVariableId = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceSyntax_instBEqVariableId___closed__0_value;
static const lean_string_object lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprVariableId_repr___redArg___closed__0_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 3, .m_capacity = 3, .m_length = 2, .m_data = "{ "};
static const lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprVariableId_repr___redArg___closed__0 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprVariableId_repr___redArg___closed__0_value;
static const lean_string_object lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprVariableId_repr___redArg___closed__1_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 6, .m_capacity = 6, .m_length = 5, .m_data = "value"};
static const lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprVariableId_repr___redArg___closed__1 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprVariableId_repr___redArg___closed__1_value;
static const lean_ctor_object lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprVariableId_repr___redArg___closed__2_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 3}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprVariableId_repr___redArg___closed__1_value)}};
static const lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprVariableId_repr___redArg___closed__2 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprVariableId_repr___redArg___closed__2_value;
static const lean_ctor_object lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprVariableId_repr___redArg___closed__3_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*2 + 0, .m_other = 2, .m_tag = 5}, .m_objs = {((lean_object*)(((size_t)(0) << 1) | 1)),((lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprVariableId_repr___redArg___closed__2_value)}};
static const lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprVariableId_repr___redArg___closed__3 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprVariableId_repr___redArg___closed__3_value;
static const lean_string_object lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprVariableId_repr___redArg___closed__4_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 5, .m_capacity = 5, .m_length = 4, .m_data = " := "};
static const lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprVariableId_repr___redArg___closed__4 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprVariableId_repr___redArg___closed__4_value;
static const lean_ctor_object lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprVariableId_repr___redArg___closed__5_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 3}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprVariableId_repr___redArg___closed__4_value)}};
static const lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprVariableId_repr___redArg___closed__5 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprVariableId_repr___redArg___closed__5_value;
static const lean_ctor_object lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprVariableId_repr___redArg___closed__6_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*2 + 0, .m_other = 2, .m_tag = 5}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprVariableId_repr___redArg___closed__3_value),((lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprVariableId_repr___redArg___closed__5_value)}};
static const lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprVariableId_repr___redArg___closed__6 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprVariableId_repr___redArg___closed__6_value;
static lean_once_cell_t lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprVariableId_repr___redArg___closed__7_once = LEAN_ONCE_CELL_INITIALIZER;
static lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprVariableId_repr___redArg___closed__7;
static const lean_string_object lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprVariableId_repr___redArg___closed__8_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 3, .m_capacity = 3, .m_length = 2, .m_data = " }"};
static const lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprVariableId_repr___redArg___closed__8 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprVariableId_repr___redArg___closed__8_value;
static lean_once_cell_t lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprVariableId_repr___redArg___closed__9_once = LEAN_ONCE_CELL_INITIALIZER;
static lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprVariableId_repr___redArg___closed__9;
static lean_once_cell_t lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprVariableId_repr___redArg___closed__10_once = LEAN_ONCE_CELL_INITIALIZER;
static lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprVariableId_repr___redArg___closed__10;
static const lean_ctor_object lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprVariableId_repr___redArg___closed__11_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 3}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprVariableId_repr___redArg___closed__0_value)}};
static const lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprVariableId_repr___redArg___closed__11 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprVariableId_repr___redArg___closed__11_value;
static const lean_ctor_object lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprVariableId_repr___redArg___closed__12_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 3}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprVariableId_repr___redArg___closed__8_value)}};
static const lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprVariableId_repr___redArg___closed__12 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprVariableId_repr___redArg___closed__12_value;
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprVariableId_repr___redArg(lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprVariableId_repr(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprVariableId_repr___boxed(lean_object*, lean_object*);
static const lean_closure_object lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprVariableId___closed__0_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_closure_object) + sizeof(void*)*0, .m_other = 0, .m_tag = 245}, .m_fun = (void*)lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprVariableId_repr___boxed, .m_arity = 2, .m_num_fixed = 0, .m_objs = {} };
static const lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprVariableId___closed__0 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprVariableId___closed__0_value;
LEAN_EXPORT const lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprVariableId = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprVariableId___closed__0_value;
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_DeclarationRole_ctorIdx___impl(uint8_t);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_DeclarationRole_ctorIdx___impl___boxed(lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_DeclarationRole_ctorElim___redArg(lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_DeclarationRole_ctorElim___redArg___boxed(lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_DeclarationRole_ctorElim(lean_object*, lean_object*, uint8_t, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_DeclarationRole_ctorElim___boxed(lean_object*, lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_DeclarationRole_input_elim___redArg(lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_DeclarationRole_input_elim___redArg___boxed(lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_DeclarationRole_input_elim(lean_object*, uint8_t, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_DeclarationRole_input_elim___boxed(lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_DeclarationRole_local_elim___redArg(lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_DeclarationRole_local_elim___redArg___boxed(lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_DeclarationRole_local_elim(lean_object*, uint8_t, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_DeclarationRole_local_elim___boxed(lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_DeclarationRole_state_elim___redArg(lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_DeclarationRole_state_elim___redArg___boxed(lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_DeclarationRole_state_elim(lean_object*, uint8_t, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_DeclarationRole_state_elim___boxed(lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT uint8_t lp_llmlangLogosBinding_LLMLang_SourceSyntax_DeclarationRole_ofNat(lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_DeclarationRole_ofNat___boxed(lean_object*);
LEAN_EXPORT uint8_t lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableEqDeclarationRole(uint8_t, uint8_t);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableEqDeclarationRole___boxed(lean_object*, lean_object*);
LEAN_EXPORT uint8_t lp_llmlangLogosBinding_LLMLang_SourceSyntax_instBEqDeclarationRole_beq(uint8_t, uint8_t);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_instBEqDeclarationRole_beq___boxed(lean_object*, lean_object*);
static const lean_closure_object lp_llmlangLogosBinding_LLMLang_SourceSyntax_instBEqDeclarationRole___closed__0_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_closure_object) + sizeof(void*)*0, .m_other = 0, .m_tag = 245}, .m_fun = (void*)lp_llmlangLogosBinding_LLMLang_SourceSyntax_instBEqDeclarationRole_beq___boxed, .m_arity = 2, .m_num_fixed = 0, .m_objs = {} };
static const lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_instBEqDeclarationRole___closed__0 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceSyntax_instBEqDeclarationRole___closed__0_value;
LEAN_EXPORT const lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_instBEqDeclarationRole = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceSyntax_instBEqDeclarationRole___closed__0_value;
static const lean_string_object lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclarationRole_repr___closed__0_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 43, .m_capacity = 43, .m_length = 42, .m_data = "LLMLang.SourceSyntax.DeclarationRole.input"};
static const lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclarationRole_repr___closed__0 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclarationRole_repr___closed__0_value;
static const lean_ctor_object lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclarationRole_repr___closed__1_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 3}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclarationRole_repr___closed__0_value)}};
static const lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclarationRole_repr___closed__1 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclarationRole_repr___closed__1_value;
static const lean_string_object lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclarationRole_repr___closed__2_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 43, .m_capacity = 43, .m_length = 42, .m_data = "LLMLang.SourceSyntax.DeclarationRole.local"};
static const lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclarationRole_repr___closed__2 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclarationRole_repr___closed__2_value;
static const lean_ctor_object lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclarationRole_repr___closed__3_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 3}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclarationRole_repr___closed__2_value)}};
static const lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclarationRole_repr___closed__3 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclarationRole_repr___closed__3_value;
static const lean_string_object lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclarationRole_repr___closed__4_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 43, .m_capacity = 43, .m_length = 42, .m_data = "LLMLang.SourceSyntax.DeclarationRole.state"};
static const lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclarationRole_repr___closed__4 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclarationRole_repr___closed__4_value;
static const lean_ctor_object lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclarationRole_repr___closed__5_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 3}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclarationRole_repr___closed__4_value)}};
static const lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclarationRole_repr___closed__5 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclarationRole_repr___closed__5_value;
static lean_once_cell_t lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclarationRole_repr___closed__6_once = LEAN_ONCE_CELL_INITIALIZER;
static lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclarationRole_repr___closed__6;
static lean_once_cell_t lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclarationRole_repr___closed__7_once = LEAN_ONCE_CELL_INITIALIZER;
static lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclarationRole_repr___closed__7;
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclarationRole_repr(uint8_t, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclarationRole_repr___boxed(lean_object*, lean_object*);
static const lean_closure_object lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclarationRole___closed__0_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_closure_object) + sizeof(void*)*0, .m_other = 0, .m_tag = 245}, .m_fun = (void*)lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclarationRole_repr___boxed, .m_arity = 2, .m_num_fixed = 0, .m_objs = {} };
static const lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclarationRole___closed__0 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclarationRole___closed__0_value;
LEAN_EXPORT const lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclarationRole = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclarationRole___closed__0_value;
LEAN_EXPORT uint8_t lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableEqDeclaration_decEq(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableEqDeclaration_decEq___boxed(lean_object*, lean_object*);
LEAN_EXPORT uint8_t lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableEqDeclaration(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableEqDeclaration___boxed(lean_object*, lean_object*);
LEAN_EXPORT uint8_t lp_llmlangLogosBinding_LLMLang_SourceSyntax_instBEqDeclaration_beq(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_instBEqDeclaration_beq___boxed(lean_object*, lean_object*);
static const lean_closure_object lp_llmlangLogosBinding_LLMLang_SourceSyntax_instBEqDeclaration___closed__0_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_closure_object) + sizeof(void*)*0, .m_other = 0, .m_tag = 245}, .m_fun = (void*)lp_llmlangLogosBinding_LLMLang_SourceSyntax_instBEqDeclaration_beq___boxed, .m_arity = 2, .m_num_fixed = 0, .m_objs = {} };
static const lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_instBEqDeclaration___closed__0 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceSyntax_instBEqDeclaration___closed__0_value;
LEAN_EXPORT const lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_instBEqDeclaration = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceSyntax_instBEqDeclaration___closed__0_value;
static const lean_string_object lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclaration_repr___redArg___closed__0_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 3, .m_capacity = 3, .m_length = 2, .m_data = "id"};
static const lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclaration_repr___redArg___closed__0 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclaration_repr___redArg___closed__0_value;
static const lean_ctor_object lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclaration_repr___redArg___closed__1_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 3}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclaration_repr___redArg___closed__0_value)}};
static const lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclaration_repr___redArg___closed__1 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclaration_repr___redArg___closed__1_value;
static const lean_ctor_object lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclaration_repr___redArg___closed__2_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*2 + 0, .m_other = 2, .m_tag = 5}, .m_objs = {((lean_object*)(((size_t)(0) << 1) | 1)),((lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclaration_repr___redArg___closed__1_value)}};
static const lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclaration_repr___redArg___closed__2 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclaration_repr___redArg___closed__2_value;
static const lean_ctor_object lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclaration_repr___redArg___closed__3_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*2 + 0, .m_other = 2, .m_tag = 5}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclaration_repr___redArg___closed__2_value),((lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprVariableId_repr___redArg___closed__5_value)}};
static const lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclaration_repr___redArg___closed__3 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclaration_repr___redArg___closed__3_value;
static lean_once_cell_t lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclaration_repr___redArg___closed__4_once = LEAN_ONCE_CELL_INITIALIZER;
static lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclaration_repr___redArg___closed__4;
static const lean_string_object lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclaration_repr___redArg___closed__5_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 2, .m_capacity = 2, .m_length = 1, .m_data = ","};
static const lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclaration_repr___redArg___closed__5 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclaration_repr___redArg___closed__5_value;
static const lean_ctor_object lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclaration_repr___redArg___closed__6_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 3}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclaration_repr___redArg___closed__5_value)}};
static const lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclaration_repr___redArg___closed__6 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclaration_repr___redArg___closed__6_value;
static const lean_string_object lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclaration_repr___redArg___closed__7_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 11, .m_capacity = 11, .m_length = 10, .m_data = "sourceName"};
static const lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclaration_repr___redArg___closed__7 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclaration_repr___redArg___closed__7_value;
static const lean_ctor_object lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclaration_repr___redArg___closed__8_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 3}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclaration_repr___redArg___closed__7_value)}};
static const lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclaration_repr___redArg___closed__8 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclaration_repr___redArg___closed__8_value;
static lean_once_cell_t lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclaration_repr___redArg___closed__9_once = LEAN_ONCE_CELL_INITIALIZER;
static lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclaration_repr___redArg___closed__9;
static const lean_string_object lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclaration_repr___redArg___closed__10_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 5, .m_capacity = 5, .m_length = 4, .m_data = "role"};
static const lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclaration_repr___redArg___closed__10 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclaration_repr___redArg___closed__10_value;
static const lean_ctor_object lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclaration_repr___redArg___closed__11_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 3}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclaration_repr___redArg___closed__10_value)}};
static const lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclaration_repr___redArg___closed__11 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclaration_repr___redArg___closed__11_value;
static lean_once_cell_t lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclaration_repr___redArg___closed__12_once = LEAN_ONCE_CELL_INITIALIZER;
static lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclaration_repr___redArg___closed__12;
static const lean_string_object lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclaration_repr___redArg___closed__13_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 5, .m_capacity = 5, .m_length = 4, .m_data = "sort"};
static const lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclaration_repr___redArg___closed__13 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclaration_repr___redArg___closed__13_value;
static const lean_ctor_object lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclaration_repr___redArg___closed__14_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 3}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclaration_repr___redArg___closed__13_value)}};
static const lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclaration_repr___redArg___closed__14 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclaration_repr___redArg___closed__14_value;
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclaration_repr___redArg(lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclaration_repr(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclaration_repr___boxed(lean_object*, lean_object*);
static const lean_closure_object lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclaration___closed__0_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_closure_object) + sizeof(void*)*0, .m_other = 0, .m_tag = 245}, .m_fun = (void*)lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclaration_repr___boxed, .m_arity = 2, .m_num_fixed = 0, .m_objs = {} };
static const lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclaration___closed__0 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclaration___closed__0_value;
LEAN_EXPORT const lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclaration = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclaration___closed__0_value;
LEAN_EXPORT uint8_t lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableEqDeclarationContext_decEq(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableEqDeclarationContext_decEq___boxed(lean_object*, lean_object*);
LEAN_EXPORT uint8_t lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableEqDeclarationContext(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableEqDeclarationContext___boxed(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_foldl___at___00List_foldl___at___00Std_Format_joinSep___at___00List_repr___at___00LLMLang_SourceSyntax_instReprDeclarationContext_repr_spec__0_spec__0_spec__1_spec__2(lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_foldl___at___00Std_Format_joinSep___at___00List_repr___at___00LLMLang_SourceSyntax_instReprDeclarationContext_repr_spec__0_spec__0_spec__1(lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_Std_Format_joinSep___at___00List_repr___at___00LLMLang_SourceSyntax_instReprDeclarationContext_repr_spec__0_spec__0(lean_object*, lean_object*);
static const lean_string_object lp_llmlangLogosBinding_List_repr___at___00LLMLang_SourceSyntax_instReprDeclarationContext_repr_spec__0___redArg___closed__0_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 3, .m_capacity = 3, .m_length = 2, .m_data = "[]"};
static const lean_object* lp_llmlangLogosBinding_List_repr___at___00LLMLang_SourceSyntax_instReprDeclarationContext_repr_spec__0___redArg___closed__0 = (const lean_object*)&lp_llmlangLogosBinding_List_repr___at___00LLMLang_SourceSyntax_instReprDeclarationContext_repr_spec__0___redArg___closed__0_value;
static const lean_ctor_object lp_llmlangLogosBinding_List_repr___at___00LLMLang_SourceSyntax_instReprDeclarationContext_repr_spec__0___redArg___closed__1_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 3}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding_List_repr___at___00LLMLang_SourceSyntax_instReprDeclarationContext_repr_spec__0___redArg___closed__0_value)}};
static const lean_object* lp_llmlangLogosBinding_List_repr___at___00LLMLang_SourceSyntax_instReprDeclarationContext_repr_spec__0___redArg___closed__1 = (const lean_object*)&lp_llmlangLogosBinding_List_repr___at___00LLMLang_SourceSyntax_instReprDeclarationContext_repr_spec__0___redArg___closed__1_value;
static const lean_string_object lp_llmlangLogosBinding_List_repr___at___00LLMLang_SourceSyntax_instReprDeclarationContext_repr_spec__0___redArg___closed__2_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 2, .m_capacity = 2, .m_length = 1, .m_data = "["};
static const lean_object* lp_llmlangLogosBinding_List_repr___at___00LLMLang_SourceSyntax_instReprDeclarationContext_repr_spec__0___redArg___closed__2 = (const lean_object*)&lp_llmlangLogosBinding_List_repr___at___00LLMLang_SourceSyntax_instReprDeclarationContext_repr_spec__0___redArg___closed__2_value;
static const lean_ctor_object lp_llmlangLogosBinding_List_repr___at___00LLMLang_SourceSyntax_instReprDeclarationContext_repr_spec__0___redArg___closed__3_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*2 + 0, .m_other = 2, .m_tag = 5}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclaration_repr___redArg___closed__6_value),((lean_object*)(((size_t)(1) << 1) | 1))}};
static const lean_object* lp_llmlangLogosBinding_List_repr___at___00LLMLang_SourceSyntax_instReprDeclarationContext_repr_spec__0___redArg___closed__3 = (const lean_object*)&lp_llmlangLogosBinding_List_repr___at___00LLMLang_SourceSyntax_instReprDeclarationContext_repr_spec__0___redArg___closed__3_value;
static const lean_string_object lp_llmlangLogosBinding_List_repr___at___00LLMLang_SourceSyntax_instReprDeclarationContext_repr_spec__0___redArg___closed__4_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 2, .m_capacity = 2, .m_length = 1, .m_data = "]"};
static const lean_object* lp_llmlangLogosBinding_List_repr___at___00LLMLang_SourceSyntax_instReprDeclarationContext_repr_spec__0___redArg___closed__4 = (const lean_object*)&lp_llmlangLogosBinding_List_repr___at___00LLMLang_SourceSyntax_instReprDeclarationContext_repr_spec__0___redArg___closed__4_value;
static lean_once_cell_t lp_llmlangLogosBinding_List_repr___at___00LLMLang_SourceSyntax_instReprDeclarationContext_repr_spec__0___redArg___closed__5_once = LEAN_ONCE_CELL_INITIALIZER;
static lean_object* lp_llmlangLogosBinding_List_repr___at___00LLMLang_SourceSyntax_instReprDeclarationContext_repr_spec__0___redArg___closed__5;
static lean_once_cell_t lp_llmlangLogosBinding_List_repr___at___00LLMLang_SourceSyntax_instReprDeclarationContext_repr_spec__0___redArg___closed__6_once = LEAN_ONCE_CELL_INITIALIZER;
static lean_object* lp_llmlangLogosBinding_List_repr___at___00LLMLang_SourceSyntax_instReprDeclarationContext_repr_spec__0___redArg___closed__6;
static const lean_ctor_object lp_llmlangLogosBinding_List_repr___at___00LLMLang_SourceSyntax_instReprDeclarationContext_repr_spec__0___redArg___closed__7_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 3}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding_List_repr___at___00LLMLang_SourceSyntax_instReprDeclarationContext_repr_spec__0___redArg___closed__2_value)}};
static const lean_object* lp_llmlangLogosBinding_List_repr___at___00LLMLang_SourceSyntax_instReprDeclarationContext_repr_spec__0___redArg___closed__7 = (const lean_object*)&lp_llmlangLogosBinding_List_repr___at___00LLMLang_SourceSyntax_instReprDeclarationContext_repr_spec__0___redArg___closed__7_value;
static const lean_ctor_object lp_llmlangLogosBinding_List_repr___at___00LLMLang_SourceSyntax_instReprDeclarationContext_repr_spec__0___redArg___closed__8_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 3}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding_List_repr___at___00LLMLang_SourceSyntax_instReprDeclarationContext_repr_spec__0___redArg___closed__4_value)}};
static const lean_object* lp_llmlangLogosBinding_List_repr___at___00LLMLang_SourceSyntax_instReprDeclarationContext_repr_spec__0___redArg___closed__8 = (const lean_object*)&lp_llmlangLogosBinding_List_repr___at___00LLMLang_SourceSyntax_instReprDeclarationContext_repr_spec__0___redArg___closed__8_value;
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_repr___at___00LLMLang_SourceSyntax_instReprDeclarationContext_repr_spec__0___redArg(lean_object*);
static const lean_string_object lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclarationContext_repr___redArg___closed__0_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 8, .m_capacity = 8, .m_length = 7, .m_data = "entries"};
static const lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclarationContext_repr___redArg___closed__0 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclarationContext_repr___redArg___closed__0_value;
static const lean_ctor_object lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclarationContext_repr___redArg___closed__1_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 3}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclarationContext_repr___redArg___closed__0_value)}};
static const lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclarationContext_repr___redArg___closed__1 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclarationContext_repr___redArg___closed__1_value;
static const lean_ctor_object lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclarationContext_repr___redArg___closed__2_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*2 + 0, .m_other = 2, .m_tag = 5}, .m_objs = {((lean_object*)(((size_t)(0) << 1) | 1)),((lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclarationContext_repr___redArg___closed__1_value)}};
static const lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclarationContext_repr___redArg___closed__2 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclarationContext_repr___redArg___closed__2_value;
static const lean_ctor_object lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclarationContext_repr___redArg___closed__3_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*2 + 0, .m_other = 2, .m_tag = 5}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclarationContext_repr___redArg___closed__2_value),((lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprVariableId_repr___redArg___closed__5_value)}};
static const lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclarationContext_repr___redArg___closed__3 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclarationContext_repr___redArg___closed__3_value;
static lean_once_cell_t lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclarationContext_repr___redArg___closed__4_once = LEAN_ONCE_CELL_INITIALIZER;
static lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclarationContext_repr___redArg___closed__4;
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclarationContext_repr___redArg(lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclarationContext_repr(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclarationContext_repr___boxed(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_repr___at___00LLMLang_SourceSyntax_instReprDeclarationContext_repr_spec__0(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_repr___at___00LLMLang_SourceSyntax_instReprDeclarationContext_repr_spec__0___boxed(lean_object*, lean_object*);
static const lean_closure_object lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclarationContext___closed__0_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_closure_object) + sizeof(void*)*0, .m_other = 0, .m_tag = 245}, .m_fun = (void*)lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclarationContext_repr___boxed, .m_arity = 2, .m_num_fixed = 0, .m_objs = {} };
static const lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclarationContext___closed__0 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclarationContext___closed__0_value;
LEAN_EXPORT const lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclarationContext = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclarationContext___closed__0_value;
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_find_x3f___at___00LLMLang_SourceSyntax_lookupDeclaration_spec__0(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_find_x3f___at___00LLMLang_SourceSyntax_lookupDeclaration_spec__0___boxed(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_lookupDeclaration(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_lookupDeclaration___boxed(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableWellFormed___lam__0(lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableWellFormed___lam__0___boxed(lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableWellFormed___lam__1(lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableWellFormed___lam__1___boxed(lean_object*);
static const lean_closure_object lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableWellFormed___closed__0_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_closure_object) + sizeof(void*)*0, .m_other = 0, .m_tag = 245}, .m_fun = (void*)lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableWellFormed___lam__0___boxed, .m_arity = 1, .m_num_fixed = 0, .m_objs = {} };
static const lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableWellFormed___closed__0 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableWellFormed___closed__0_value;
static const lean_closure_object lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableWellFormed___closed__1_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_closure_object) + sizeof(void*)*0, .m_other = 0, .m_tag = 245}, .m_fun = (void*)lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableWellFormed___lam__1___boxed, .m_arity = 1, .m_num_fixed = 0, .m_objs = {} };
static const lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableWellFormed___closed__1 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableWellFormed___closed__1_value;
LEAN_EXPORT uint8_t lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableWellFormed(lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableWellFormed___boxed(lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_find_x3f___at___00LLMLang_SourceSyntax_DeclarationContext_lookupName_spec__0(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_find_x3f___at___00LLMLang_SourceSyntax_DeclarationContext_lookupName_spec__0___boxed(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_DeclarationContext_lookupName(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_DeclarationContext_lookupName___boxed(lean_object*, lean_object*);
LEAN_EXPORT uint8_t lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableWellFormed__1___lam__1(lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableWellFormed__1___lam__1___boxed(lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT uint8_t lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableWellFormed__1___lam__0(lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableWellFormed__1___lam__0___boxed(lean_object*, lean_object*, lean_object*);
LEAN_EXPORT uint8_t lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableWellFormed__1___lam__2(lean_object*, lean_object*, uint8_t, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableWellFormed__1___lam__2___boxed(lean_object*, lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT uint8_t lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableWellFormed__1(lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableWellFormed__1___boxed(lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_SourceAccess_ctorIdx___impl(uint8_t);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_SourceAccess_ctorIdx___impl___boxed(lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_SourceAccess_ctorElim___redArg(lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_SourceAccess_ctorElim___redArg___boxed(lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_SourceAccess_ctorElim(lean_object*, lean_object*, uint8_t, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_SourceAccess_ctorElim___boxed(lean_object*, lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_SourceAccess_read_elim___redArg(lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_SourceAccess_read_elim___redArg___boxed(lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_SourceAccess_read_elim(lean_object*, uint8_t, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_SourceAccess_read_elim___boxed(lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_SourceAccess_write_elim___redArg(lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_SourceAccess_write_elim___redArg___boxed(lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_SourceAccess_write_elim(lean_object*, uint8_t, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_SourceAccess_write_elim___boxed(lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_SourceAccess_observe_elim___redArg(lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_SourceAccess_observe_elim___redArg___boxed(lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_SourceAccess_observe_elim(lean_object*, uint8_t, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_SourceAccess_observe_elim___boxed(lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT uint8_t lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableAllows(lean_object*, uint8_t, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableAllows___boxed(lean_object*, lean_object*, lean_object*);
LEAN_EXPORT uint8_t lp_llmlangLogosBinding_LLMLang_SourceSyntax_SourceScope_permits(lean_object*, uint8_t, lean_object*, uint8_t);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_SourceScope_permits___boxed(lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT uint8_t lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableEqReference_decEq(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableEqReference_decEq___boxed(lean_object*, lean_object*);
LEAN_EXPORT uint8_t lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableEqReference(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableEqReference___boxed(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_SourceScope_resolveRead(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_SourceScope_resolveRead___boxed(lean_object*, lean_object*);
LEAN_EXPORT uint8_t lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableEqVariableId_decEq(lean_object* v_x_1_, lean_object* v_x_2_){
_start:
{
uint8_t v___x_3_; 
v___x_3_ = lean_nat_dec_eq(v_x_1_, v_x_2_);
return v___x_3_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableEqVariableId_decEq___boxed(lean_object* v_x_4_, lean_object* v_x_5_){
_start:
{
uint8_t v_res_6_; lean_object* v_r_7_; 
v_res_6_ = lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableEqVariableId_decEq(v_x_4_, v_x_5_);
lean_dec(v_x_5_);
lean_dec(v_x_4_);
v_r_7_ = lean_box(v_res_6_);
return v_r_7_;
}
}
LEAN_EXPORT uint8_t lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableEqVariableId(lean_object* v_x_8_, lean_object* v_x_9_){
_start:
{
uint8_t v___x_10_; 
v___x_10_ = lean_nat_dec_eq(v_x_8_, v_x_9_);
return v___x_10_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableEqVariableId___boxed(lean_object* v_x_11_, lean_object* v_x_12_){
_start:
{
uint8_t v_res_13_; lean_object* v_r_14_; 
v_res_13_ = lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableEqVariableId(v_x_11_, v_x_12_);
lean_dec(v_x_12_);
lean_dec(v_x_11_);
v_r_14_ = lean_box(v_res_13_);
return v_r_14_;
}
}
LEAN_EXPORT uint8_t lp_llmlangLogosBinding_LLMLang_SourceSyntax_instBEqVariableId_beq(lean_object* v_x_15_, lean_object* v_x_16_){
_start:
{
uint8_t v___x_17_; 
v___x_17_ = lean_nat_dec_eq(v_x_15_, v_x_16_);
return v___x_17_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_instBEqVariableId_beq___boxed(lean_object* v_x_18_, lean_object* v_x_19_){
_start:
{
uint8_t v_res_20_; lean_object* v_r_21_; 
v_res_20_ = lp_llmlangLogosBinding_LLMLang_SourceSyntax_instBEqVariableId_beq(v_x_18_, v_x_19_);
lean_dec(v_x_19_);
lean_dec(v_x_18_);
v_r_21_ = lean_box(v_res_20_);
return v_r_21_;
}
}
static lean_object* _init_lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprVariableId_repr___redArg___closed__7(void){
_start:
{
lean_object* v___x_37_; lean_object* v___x_38_; 
v___x_37_ = lean_unsigned_to_nat(9u);
v___x_38_ = lean_nat_to_int(v___x_37_);
return v___x_38_;
}
}
static lean_object* _init_lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprVariableId_repr___redArg___closed__9(void){
_start:
{
lean_object* v___x_40_; lean_object* v___x_41_; 
v___x_40_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprVariableId_repr___redArg___closed__0));
v___x_41_ = lean_string_length(v___x_40_);
return v___x_41_;
}
}
static lean_object* _init_lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprVariableId_repr___redArg___closed__10(void){
_start:
{
lean_object* v___x_42_; lean_object* v___x_43_; 
v___x_42_ = lean_obj_once(&lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprVariableId_repr___redArg___closed__9, &lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprVariableId_repr___redArg___closed__9_once, _init_lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprVariableId_repr___redArg___closed__9);
v___x_43_ = lean_nat_to_int(v___x_42_);
return v___x_43_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprVariableId_repr___redArg(lean_object* v_x_48_){
_start:
{
lean_object* v___x_49_; lean_object* v___x_50_; lean_object* v___x_51_; lean_object* v___x_52_; lean_object* v___x_53_; uint8_t v___x_54_; lean_object* v___x_55_; lean_object* v___x_56_; lean_object* v___x_57_; lean_object* v___x_58_; lean_object* v___x_59_; lean_object* v___x_60_; lean_object* v___x_61_; lean_object* v___x_62_; lean_object* v___x_63_; 
v___x_49_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprVariableId_repr___redArg___closed__6));
v___x_50_ = lean_obj_once(&lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprVariableId_repr___redArg___closed__7, &lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprVariableId_repr___redArg___closed__7_once, _init_lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprVariableId_repr___redArg___closed__7);
v___x_51_ = l_Nat_reprFast(v_x_48_);
v___x_52_ = lean_alloc_ctor(3, 1, 0);
lean_ctor_set(v___x_52_, 0, v___x_51_);
v___x_53_ = lean_alloc_ctor(4, 2, 0);
lean_ctor_set(v___x_53_, 0, v___x_50_);
lean_ctor_set(v___x_53_, 1, v___x_52_);
v___x_54_ = 0;
v___x_55_ = lean_alloc_ctor(6, 1, 1);
lean_ctor_set(v___x_55_, 0, v___x_53_);
lean_ctor_set_uint8(v___x_55_, sizeof(void*)*1, v___x_54_);
v___x_56_ = lean_alloc_ctor(5, 2, 0);
lean_ctor_set(v___x_56_, 0, v___x_49_);
lean_ctor_set(v___x_56_, 1, v___x_55_);
v___x_57_ = lean_obj_once(&lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprVariableId_repr___redArg___closed__10, &lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprVariableId_repr___redArg___closed__10_once, _init_lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprVariableId_repr___redArg___closed__10);
v___x_58_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprVariableId_repr___redArg___closed__11));
v___x_59_ = lean_alloc_ctor(5, 2, 0);
lean_ctor_set(v___x_59_, 0, v___x_58_);
lean_ctor_set(v___x_59_, 1, v___x_56_);
v___x_60_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprVariableId_repr___redArg___closed__12));
v___x_61_ = lean_alloc_ctor(5, 2, 0);
lean_ctor_set(v___x_61_, 0, v___x_59_);
lean_ctor_set(v___x_61_, 1, v___x_60_);
v___x_62_ = lean_alloc_ctor(4, 2, 0);
lean_ctor_set(v___x_62_, 0, v___x_57_);
lean_ctor_set(v___x_62_, 1, v___x_61_);
v___x_63_ = lean_alloc_ctor(6, 1, 1);
lean_ctor_set(v___x_63_, 0, v___x_62_);
lean_ctor_set_uint8(v___x_63_, sizeof(void*)*1, v___x_54_);
return v___x_63_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprVariableId_repr(lean_object* v_x_64_, lean_object* v_prec_65_){
_start:
{
lean_object* v___x_66_; 
v___x_66_ = lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprVariableId_repr___redArg(v_x_64_);
return v___x_66_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprVariableId_repr___boxed(lean_object* v_x_67_, lean_object* v_prec_68_){
_start:
{
lean_object* v_res_69_; 
v_res_69_ = lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprVariableId_repr(v_x_67_, v_prec_68_);
lean_dec(v_prec_68_);
return v_res_69_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_DeclarationRole_ctorIdx___impl(uint8_t v_x_72_){
_start:
{
lean_object* v___x_73_; lean_object* v___x_74_; 
v___x_73_ = lean_box(v_x_72_);
v___x_74_ = lean_obj_tag_nat(v___x_73_);
lean_dec(v___x_73_);
return v___x_74_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_DeclarationRole_ctorIdx___impl___boxed(lean_object* v_x_75_){
_start:
{
uint8_t v_x_4__boxed_76_; lean_object* v_res_77_; 
v_x_4__boxed_76_ = lean_unbox(v_x_75_);
v_res_77_ = lp_llmlangLogosBinding_LLMLang_SourceSyntax_DeclarationRole_ctorIdx___impl(v_x_4__boxed_76_);
return v_res_77_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_DeclarationRole_ctorElim___redArg(lean_object* v_k_78_){
_start:
{
lean_inc(v_k_78_);
return v_k_78_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_DeclarationRole_ctorElim___redArg___boxed(lean_object* v_k_79_){
_start:
{
lean_object* v_res_80_; 
v_res_80_ = lp_llmlangLogosBinding_LLMLang_SourceSyntax_DeclarationRole_ctorElim___redArg(v_k_79_);
lean_dec(v_k_79_);
return v_res_80_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_DeclarationRole_ctorElim(lean_object* v_motive_81_, lean_object* v_ctorIdx_82_, uint8_t v_t_83_, lean_object* v_h_84_, lean_object* v_k_85_){
_start:
{
lean_inc(v_k_85_);
return v_k_85_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_DeclarationRole_ctorElim___boxed(lean_object* v_motive_86_, lean_object* v_ctorIdx_87_, lean_object* v_t_88_, lean_object* v_h_89_, lean_object* v_k_90_){
_start:
{
uint8_t v_t_boxed_91_; lean_object* v_res_92_; 
v_t_boxed_91_ = lean_unbox(v_t_88_);
v_res_92_ = lp_llmlangLogosBinding_LLMLang_SourceSyntax_DeclarationRole_ctorElim(v_motive_86_, v_ctorIdx_87_, v_t_boxed_91_, v_h_89_, v_k_90_);
lean_dec(v_k_90_);
lean_dec(v_ctorIdx_87_);
return v_res_92_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_DeclarationRole_input_elim___redArg(lean_object* v_input_93_){
_start:
{
lean_inc(v_input_93_);
return v_input_93_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_DeclarationRole_input_elim___redArg___boxed(lean_object* v_input_94_){
_start:
{
lean_object* v_res_95_; 
v_res_95_ = lp_llmlangLogosBinding_LLMLang_SourceSyntax_DeclarationRole_input_elim___redArg(v_input_94_);
lean_dec(v_input_94_);
return v_res_95_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_DeclarationRole_input_elim(lean_object* v_motive_96_, uint8_t v_t_97_, lean_object* v_h_98_, lean_object* v_input_99_){
_start:
{
lean_inc(v_input_99_);
return v_input_99_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_DeclarationRole_input_elim___boxed(lean_object* v_motive_100_, lean_object* v_t_101_, lean_object* v_h_102_, lean_object* v_input_103_){
_start:
{
uint8_t v_t_boxed_104_; lean_object* v_res_105_; 
v_t_boxed_104_ = lean_unbox(v_t_101_);
v_res_105_ = lp_llmlangLogosBinding_LLMLang_SourceSyntax_DeclarationRole_input_elim(v_motive_100_, v_t_boxed_104_, v_h_102_, v_input_103_);
lean_dec(v_input_103_);
return v_res_105_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_DeclarationRole_local_elim___redArg(lean_object* v_local_106_){
_start:
{
lean_inc(v_local_106_);
return v_local_106_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_DeclarationRole_local_elim___redArg___boxed(lean_object* v_local_107_){
_start:
{
lean_object* v_res_108_; 
v_res_108_ = lp_llmlangLogosBinding_LLMLang_SourceSyntax_DeclarationRole_local_elim___redArg(v_local_107_);
lean_dec(v_local_107_);
return v_res_108_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_DeclarationRole_local_elim(lean_object* v_motive_109_, uint8_t v_t_110_, lean_object* v_h_111_, lean_object* v_local_112_){
_start:
{
lean_inc(v_local_112_);
return v_local_112_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_DeclarationRole_local_elim___boxed(lean_object* v_motive_113_, lean_object* v_t_114_, lean_object* v_h_115_, lean_object* v_local_116_){
_start:
{
uint8_t v_t_boxed_117_; lean_object* v_res_118_; 
v_t_boxed_117_ = lean_unbox(v_t_114_);
v_res_118_ = lp_llmlangLogosBinding_LLMLang_SourceSyntax_DeclarationRole_local_elim(v_motive_113_, v_t_boxed_117_, v_h_115_, v_local_116_);
lean_dec(v_local_116_);
return v_res_118_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_DeclarationRole_state_elim___redArg(lean_object* v_state_119_){
_start:
{
lean_inc(v_state_119_);
return v_state_119_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_DeclarationRole_state_elim___redArg___boxed(lean_object* v_state_120_){
_start:
{
lean_object* v_res_121_; 
v_res_121_ = lp_llmlangLogosBinding_LLMLang_SourceSyntax_DeclarationRole_state_elim___redArg(v_state_120_);
lean_dec(v_state_120_);
return v_res_121_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_DeclarationRole_state_elim(lean_object* v_motive_122_, uint8_t v_t_123_, lean_object* v_h_124_, lean_object* v_state_125_){
_start:
{
lean_inc(v_state_125_);
return v_state_125_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_DeclarationRole_state_elim___boxed(lean_object* v_motive_126_, lean_object* v_t_127_, lean_object* v_h_128_, lean_object* v_state_129_){
_start:
{
uint8_t v_t_boxed_130_; lean_object* v_res_131_; 
v_t_boxed_130_ = lean_unbox(v_t_127_);
v_res_131_ = lp_llmlangLogosBinding_LLMLang_SourceSyntax_DeclarationRole_state_elim(v_motive_126_, v_t_boxed_130_, v_h_128_, v_state_129_);
lean_dec(v_state_129_);
return v_res_131_;
}
}
LEAN_EXPORT uint8_t lp_llmlangLogosBinding_LLMLang_SourceSyntax_DeclarationRole_ofNat(lean_object* v_n_132_){
_start:
{
lean_object* v___x_133_; uint8_t v___x_134_; 
v___x_133_ = lean_unsigned_to_nat(0u);
v___x_134_ = lean_nat_dec_le(v_n_132_, v___x_133_);
if (v___x_134_ == 0)
{
lean_object* v___x_135_; uint8_t v___x_136_; 
v___x_135_ = lean_unsigned_to_nat(1u);
v___x_136_ = lean_nat_dec_le(v_n_132_, v___x_135_);
if (v___x_136_ == 0)
{
uint8_t v___x_137_; 
v___x_137_ = 2;
return v___x_137_;
}
else
{
uint8_t v___x_138_; 
v___x_138_ = 1;
return v___x_138_;
}
}
else
{
uint8_t v___x_139_; 
v___x_139_ = 0;
return v___x_139_;
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_DeclarationRole_ofNat___boxed(lean_object* v_n_140_){
_start:
{
uint8_t v_res_141_; lean_object* v_r_142_; 
v_res_141_ = lp_llmlangLogosBinding_LLMLang_SourceSyntax_DeclarationRole_ofNat(v_n_140_);
lean_dec(v_n_140_);
v_r_142_ = lean_box(v_res_141_);
return v_r_142_;
}
}
LEAN_EXPORT uint8_t lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableEqDeclarationRole(uint8_t v_x_143_, uint8_t v_y_144_){
_start:
{
lean_object* v___x_145_; lean_object* v___x_146_; lean_object* v___x_147_; lean_object* v___x_148_; uint8_t v___x_149_; 
v___x_145_ = lean_box(v_x_143_);
v___x_146_ = lean_obj_tag_nat(v___x_145_);
lean_dec(v___x_145_);
v___x_147_ = lean_box(v_y_144_);
v___x_148_ = lean_obj_tag_nat(v___x_147_);
lean_dec(v___x_147_);
v___x_149_ = lean_nat_dec_eq(v___x_146_, v___x_148_);
return v___x_149_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableEqDeclarationRole___boxed(lean_object* v_x_150_, lean_object* v_y_151_){
_start:
{
uint8_t v_x_23__boxed_152_; uint8_t v_y_24__boxed_153_; uint8_t v_res_154_; lean_object* v_r_155_; 
v_x_23__boxed_152_ = lean_unbox(v_x_150_);
v_y_24__boxed_153_ = lean_unbox(v_y_151_);
v_res_154_ = lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableEqDeclarationRole(v_x_23__boxed_152_, v_y_24__boxed_153_);
v_r_155_ = lean_box(v_res_154_);
return v_r_155_;
}
}
LEAN_EXPORT uint8_t lp_llmlangLogosBinding_LLMLang_SourceSyntax_instBEqDeclarationRole_beq(uint8_t v_x_156_, uint8_t v_y_157_){
_start:
{
lean_object* v___x_158_; lean_object* v___x_159_; lean_object* v___x_160_; lean_object* v___x_161_; uint8_t v___x_162_; 
v___x_158_ = lean_box(v_x_156_);
v___x_159_ = lean_obj_tag_nat(v___x_158_);
lean_dec(v___x_158_);
v___x_160_ = lean_box(v_y_157_);
v___x_161_ = lean_obj_tag_nat(v___x_160_);
lean_dec(v___x_160_);
v___x_162_ = lean_nat_dec_eq(v___x_159_, v___x_161_);
return v___x_162_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_instBEqDeclarationRole_beq___boxed(lean_object* v_x_163_, lean_object* v_y_164_){
_start:
{
uint8_t v_x_24__boxed_165_; uint8_t v_y_25__boxed_166_; uint8_t v_res_167_; lean_object* v_r_168_; 
v_x_24__boxed_165_ = lean_unbox(v_x_163_);
v_y_25__boxed_166_ = lean_unbox(v_y_164_);
v_res_167_ = lp_llmlangLogosBinding_LLMLang_SourceSyntax_instBEqDeclarationRole_beq(v_x_24__boxed_165_, v_y_25__boxed_166_);
v_r_168_ = lean_box(v_res_167_);
return v_r_168_;
}
}
static lean_object* _init_lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclarationRole_repr___closed__6(void){
_start:
{
lean_object* v___x_180_; lean_object* v___x_181_; 
v___x_180_ = lean_unsigned_to_nat(2u);
v___x_181_ = lean_nat_to_int(v___x_180_);
return v___x_181_;
}
}
static lean_object* _init_lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclarationRole_repr___closed__7(void){
_start:
{
lean_object* v___x_182_; lean_object* v___x_183_; 
v___x_182_ = lean_unsigned_to_nat(1u);
v___x_183_ = lean_nat_to_int(v___x_182_);
return v___x_183_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclarationRole_repr(uint8_t v_x_184_, lean_object* v_prec_185_){
_start:
{
lean_object* v___y_187_; lean_object* v___y_194_; lean_object* v___y_201_; 
switch(v_x_184_)
{
case 0:
{
lean_object* v___x_207_; uint8_t v___x_208_; 
v___x_207_ = lean_unsigned_to_nat(1024u);
v___x_208_ = lean_nat_dec_le(v___x_207_, v_prec_185_);
if (v___x_208_ == 0)
{
lean_object* v___x_209_; 
v___x_209_ = lean_obj_once(&lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclarationRole_repr___closed__6, &lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclarationRole_repr___closed__6_once, _init_lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclarationRole_repr___closed__6);
v___y_187_ = v___x_209_;
goto v___jp_186_;
}
else
{
lean_object* v___x_210_; 
v___x_210_ = lean_obj_once(&lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclarationRole_repr___closed__7, &lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclarationRole_repr___closed__7_once, _init_lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclarationRole_repr___closed__7);
v___y_187_ = v___x_210_;
goto v___jp_186_;
}
}
case 1:
{
lean_object* v___x_211_; uint8_t v___x_212_; 
v___x_211_ = lean_unsigned_to_nat(1024u);
v___x_212_ = lean_nat_dec_le(v___x_211_, v_prec_185_);
if (v___x_212_ == 0)
{
lean_object* v___x_213_; 
v___x_213_ = lean_obj_once(&lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclarationRole_repr___closed__6, &lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclarationRole_repr___closed__6_once, _init_lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclarationRole_repr___closed__6);
v___y_194_ = v___x_213_;
goto v___jp_193_;
}
else
{
lean_object* v___x_214_; 
v___x_214_ = lean_obj_once(&lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclarationRole_repr___closed__7, &lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclarationRole_repr___closed__7_once, _init_lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclarationRole_repr___closed__7);
v___y_194_ = v___x_214_;
goto v___jp_193_;
}
}
default: 
{
lean_object* v___x_215_; uint8_t v___x_216_; 
v___x_215_ = lean_unsigned_to_nat(1024u);
v___x_216_ = lean_nat_dec_le(v___x_215_, v_prec_185_);
if (v___x_216_ == 0)
{
lean_object* v___x_217_; 
v___x_217_ = lean_obj_once(&lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclarationRole_repr___closed__6, &lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclarationRole_repr___closed__6_once, _init_lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclarationRole_repr___closed__6);
v___y_201_ = v___x_217_;
goto v___jp_200_;
}
else
{
lean_object* v___x_218_; 
v___x_218_ = lean_obj_once(&lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclarationRole_repr___closed__7, &lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclarationRole_repr___closed__7_once, _init_lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclarationRole_repr___closed__7);
v___y_201_ = v___x_218_;
goto v___jp_200_;
}
}
}
v___jp_186_:
{
lean_object* v___x_188_; lean_object* v___x_189_; uint8_t v___x_190_; lean_object* v___x_191_; lean_object* v___x_192_; 
v___x_188_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclarationRole_repr___closed__1));
lean_inc(v___y_187_);
v___x_189_ = lean_alloc_ctor(4, 2, 0);
lean_ctor_set(v___x_189_, 0, v___y_187_);
lean_ctor_set(v___x_189_, 1, v___x_188_);
v___x_190_ = 0;
v___x_191_ = lean_alloc_ctor(6, 1, 1);
lean_ctor_set(v___x_191_, 0, v___x_189_);
lean_ctor_set_uint8(v___x_191_, sizeof(void*)*1, v___x_190_);
v___x_192_ = l_Repr_addAppParen(v___x_191_, v_prec_185_);
return v___x_192_;
}
v___jp_193_:
{
lean_object* v___x_195_; lean_object* v___x_196_; uint8_t v___x_197_; lean_object* v___x_198_; lean_object* v___x_199_; 
v___x_195_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclarationRole_repr___closed__3));
lean_inc(v___y_194_);
v___x_196_ = lean_alloc_ctor(4, 2, 0);
lean_ctor_set(v___x_196_, 0, v___y_194_);
lean_ctor_set(v___x_196_, 1, v___x_195_);
v___x_197_ = 0;
v___x_198_ = lean_alloc_ctor(6, 1, 1);
lean_ctor_set(v___x_198_, 0, v___x_196_);
lean_ctor_set_uint8(v___x_198_, sizeof(void*)*1, v___x_197_);
v___x_199_ = l_Repr_addAppParen(v___x_198_, v_prec_185_);
return v___x_199_;
}
v___jp_200_:
{
lean_object* v___x_202_; lean_object* v___x_203_; uint8_t v___x_204_; lean_object* v___x_205_; lean_object* v___x_206_; 
v___x_202_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclarationRole_repr___closed__5));
lean_inc(v___y_201_);
v___x_203_ = lean_alloc_ctor(4, 2, 0);
lean_ctor_set(v___x_203_, 0, v___y_201_);
lean_ctor_set(v___x_203_, 1, v___x_202_);
v___x_204_ = 0;
v___x_205_ = lean_alloc_ctor(6, 1, 1);
lean_ctor_set(v___x_205_, 0, v___x_203_);
lean_ctor_set_uint8(v___x_205_, sizeof(void*)*1, v___x_204_);
v___x_206_ = l_Repr_addAppParen(v___x_205_, v_prec_185_);
return v___x_206_;
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclarationRole_repr___boxed(lean_object* v_x_219_, lean_object* v_prec_220_){
_start:
{
uint8_t v_x_171__boxed_221_; lean_object* v_res_222_; 
v_x_171__boxed_221_ = lean_unbox(v_x_219_);
v_res_222_ = lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclarationRole_repr(v_x_171__boxed_221_, v_prec_220_);
lean_dec(v_prec_220_);
return v_res_222_;
}
}
LEAN_EXPORT uint8_t lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableEqDeclaration_decEq(lean_object* v_x_225_, lean_object* v_x_226_){
_start:
{
lean_object* v_id_227_; lean_object* v_sourceName_228_; uint8_t v_role_229_; uint8_t v_sort_230_; lean_object* v_id_231_; lean_object* v_sourceName_232_; uint8_t v_role_233_; uint8_t v_sort_234_; uint8_t v___x_235_; 
v_id_227_ = lean_ctor_get(v_x_225_, 0);
v_sourceName_228_ = lean_ctor_get(v_x_225_, 1);
v_role_229_ = lean_ctor_get_uint8(v_x_225_, sizeof(void*)*2);
v_sort_230_ = lean_ctor_get_uint8(v_x_225_, sizeof(void*)*2 + 1);
v_id_231_ = lean_ctor_get(v_x_226_, 0);
v_sourceName_232_ = lean_ctor_get(v_x_226_, 1);
v_role_233_ = lean_ctor_get_uint8(v_x_226_, sizeof(void*)*2);
v_sort_234_ = lean_ctor_get_uint8(v_x_226_, sizeof(void*)*2 + 1);
v___x_235_ = lean_nat_dec_eq(v_id_227_, v_id_231_);
if (v___x_235_ == 0)
{
return v___x_235_;
}
else
{
uint8_t v___x_236_; 
v___x_236_ = lean_string_dec_eq(v_sourceName_228_, v_sourceName_232_);
if (v___x_236_ == 0)
{
return v___x_236_;
}
else
{
lean_object* v___x_237_; lean_object* v___x_238_; lean_object* v___x_239_; lean_object* v___x_240_; uint8_t v___x_241_; 
v___x_237_ = lean_box(v_role_229_);
v___x_238_ = lean_obj_tag_nat(v___x_237_);
lean_dec(v___x_237_);
v___x_239_ = lean_box(v_role_233_);
v___x_240_ = lean_obj_tag_nat(v___x_239_);
lean_dec(v___x_239_);
v___x_241_ = lean_nat_dec_eq(v___x_238_, v___x_240_);
if (v___x_241_ == 0)
{
return v___x_241_;
}
else
{
lean_object* v___x_242_; lean_object* v___x_243_; lean_object* v___x_244_; lean_object* v___x_245_; uint8_t v___x_246_; 
v___x_242_ = lean_box(v_sort_230_);
v___x_243_ = lean_obj_tag_nat(v___x_242_);
lean_dec(v___x_242_);
v___x_244_ = lean_box(v_sort_234_);
v___x_245_ = lean_obj_tag_nat(v___x_244_);
lean_dec(v___x_244_);
v___x_246_ = lean_nat_dec_eq(v___x_243_, v___x_245_);
return v___x_246_;
}
}
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableEqDeclaration_decEq___boxed(lean_object* v_x_247_, lean_object* v_x_248_){
_start:
{
uint8_t v_res_249_; lean_object* v_r_250_; 
v_res_249_ = lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableEqDeclaration_decEq(v_x_247_, v_x_248_);
lean_dec_ref(v_x_248_);
lean_dec_ref(v_x_247_);
v_r_250_ = lean_box(v_res_249_);
return v_r_250_;
}
}
LEAN_EXPORT uint8_t lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableEqDeclaration(lean_object* v_x_251_, lean_object* v_x_252_){
_start:
{
uint8_t v___x_253_; 
v___x_253_ = lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableEqDeclaration_decEq(v_x_251_, v_x_252_);
return v___x_253_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableEqDeclaration___boxed(lean_object* v_x_254_, lean_object* v_x_255_){
_start:
{
uint8_t v_res_256_; lean_object* v_r_257_; 
v_res_256_ = lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableEqDeclaration(v_x_254_, v_x_255_);
lean_dec_ref(v_x_255_);
lean_dec_ref(v_x_254_);
v_r_257_ = lean_box(v_res_256_);
return v_r_257_;
}
}
LEAN_EXPORT uint8_t lp_llmlangLogosBinding_LLMLang_SourceSyntax_instBEqDeclaration_beq(lean_object* v_x_258_, lean_object* v_x_259_){
_start:
{
lean_object* v_id_260_; lean_object* v_sourceName_261_; uint8_t v_role_262_; uint8_t v_sort_263_; lean_object* v_id_264_; lean_object* v_sourceName_265_; uint8_t v_role_266_; uint8_t v_sort_267_; uint8_t v___x_268_; 
v_id_260_ = lean_ctor_get(v_x_258_, 0);
v_sourceName_261_ = lean_ctor_get(v_x_258_, 1);
v_role_262_ = lean_ctor_get_uint8(v_x_258_, sizeof(void*)*2);
v_sort_263_ = lean_ctor_get_uint8(v_x_258_, sizeof(void*)*2 + 1);
v_id_264_ = lean_ctor_get(v_x_259_, 0);
v_sourceName_265_ = lean_ctor_get(v_x_259_, 1);
v_role_266_ = lean_ctor_get_uint8(v_x_259_, sizeof(void*)*2);
v_sort_267_ = lean_ctor_get_uint8(v_x_259_, sizeof(void*)*2 + 1);
v___x_268_ = lean_nat_dec_eq(v_id_260_, v_id_264_);
if (v___x_268_ == 0)
{
return v___x_268_;
}
else
{
uint8_t v___x_269_; 
v___x_269_ = lean_string_dec_eq(v_sourceName_261_, v_sourceName_265_);
if (v___x_269_ == 0)
{
return v___x_269_;
}
else
{
uint8_t v___x_270_; 
v___x_270_ = lp_llmlangLogosBinding_LLMLang_SourceSyntax_instBEqDeclarationRole_beq(v_role_262_, v_role_266_);
if (v___x_270_ == 0)
{
return v___x_270_;
}
else
{
lean_object* v___x_271_; lean_object* v___x_272_; lean_object* v___x_273_; lean_object* v___x_274_; uint8_t v___x_275_; 
v___x_271_ = lean_box(v_sort_263_);
v___x_272_ = lean_obj_tag_nat(v___x_271_);
lean_dec(v___x_271_);
v___x_273_ = lean_box(v_sort_267_);
v___x_274_ = lean_obj_tag_nat(v___x_273_);
lean_dec(v___x_273_);
v___x_275_ = lean_nat_dec_eq(v___x_272_, v___x_274_);
return v___x_275_;
}
}
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_instBEqDeclaration_beq___boxed(lean_object* v_x_276_, lean_object* v_x_277_){
_start:
{
uint8_t v_res_278_; lean_object* v_r_279_; 
v_res_278_ = lp_llmlangLogosBinding_LLMLang_SourceSyntax_instBEqDeclaration_beq(v_x_276_, v_x_277_);
lean_dec_ref(v_x_277_);
lean_dec_ref(v_x_276_);
v_r_279_ = lean_box(v_res_278_);
return v_r_279_;
}
}
static lean_object* _init_lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclaration_repr___redArg___closed__4(void){
_start:
{
lean_object* v___x_291_; lean_object* v___x_292_; 
v___x_291_ = lean_unsigned_to_nat(6u);
v___x_292_ = lean_nat_to_int(v___x_291_);
return v___x_292_;
}
}
static lean_object* _init_lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclaration_repr___redArg___closed__9(void){
_start:
{
lean_object* v___x_299_; lean_object* v___x_300_; 
v___x_299_ = lean_unsigned_to_nat(14u);
v___x_300_ = lean_nat_to_int(v___x_299_);
return v___x_300_;
}
}
static lean_object* _init_lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclaration_repr___redArg___closed__12(void){
_start:
{
lean_object* v___x_304_; lean_object* v___x_305_; 
v___x_304_ = lean_unsigned_to_nat(8u);
v___x_305_ = lean_nat_to_int(v___x_304_);
return v___x_305_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclaration_repr___redArg(lean_object* v_x_309_){
_start:
{
lean_object* v_id_310_; lean_object* v_sourceName_311_; uint8_t v_role_312_; uint8_t v_sort_313_; lean_object* v___x_314_; lean_object* v___x_315_; lean_object* v___x_316_; lean_object* v___x_317_; lean_object* v___x_318_; lean_object* v___x_319_; uint8_t v___x_320_; lean_object* v___x_321_; lean_object* v___x_322_; lean_object* v___x_323_; lean_object* v___x_324_; lean_object* v___x_325_; lean_object* v___x_326_; lean_object* v___x_327_; lean_object* v___x_328_; lean_object* v___x_329_; lean_object* v___x_330_; lean_object* v___x_331_; lean_object* v___x_332_; lean_object* v___x_333_; lean_object* v___x_334_; lean_object* v___x_335_; lean_object* v___x_336_; lean_object* v___x_337_; lean_object* v___x_338_; lean_object* v___x_339_; lean_object* v___x_340_; lean_object* v___x_341_; lean_object* v___x_342_; lean_object* v___x_343_; lean_object* v___x_344_; lean_object* v___x_345_; lean_object* v___x_346_; lean_object* v___x_347_; lean_object* v___x_348_; lean_object* v___x_349_; lean_object* v___x_350_; lean_object* v___x_351_; lean_object* v___x_352_; lean_object* v___x_353_; lean_object* v___x_354_; lean_object* v___x_355_; lean_object* v___x_356_; lean_object* v___x_357_; lean_object* v___x_358_; lean_object* v___x_359_; lean_object* v___x_360_; lean_object* v___x_361_; 
v_id_310_ = lean_ctor_get(v_x_309_, 0);
lean_inc(v_id_310_);
v_sourceName_311_ = lean_ctor_get(v_x_309_, 1);
lean_inc_ref(v_sourceName_311_);
v_role_312_ = lean_ctor_get_uint8(v_x_309_, sizeof(void*)*2);
v_sort_313_ = lean_ctor_get_uint8(v_x_309_, sizeof(void*)*2 + 1);
lean_dec_ref(v_x_309_);
v___x_314_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprVariableId_repr___redArg___closed__5));
v___x_315_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclaration_repr___redArg___closed__3));
v___x_316_ = lean_obj_once(&lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclaration_repr___redArg___closed__4, &lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclaration_repr___redArg___closed__4_once, _init_lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclaration_repr___redArg___closed__4);
v___x_317_ = lean_unsigned_to_nat(0u);
v___x_318_ = lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprVariableId_repr___redArg(v_id_310_);
v___x_319_ = lean_alloc_ctor(4, 2, 0);
lean_ctor_set(v___x_319_, 0, v___x_316_);
lean_ctor_set(v___x_319_, 1, v___x_318_);
v___x_320_ = 0;
v___x_321_ = lean_alloc_ctor(6, 1, 1);
lean_ctor_set(v___x_321_, 0, v___x_319_);
lean_ctor_set_uint8(v___x_321_, sizeof(void*)*1, v___x_320_);
v___x_322_ = lean_alloc_ctor(5, 2, 0);
lean_ctor_set(v___x_322_, 0, v___x_315_);
lean_ctor_set(v___x_322_, 1, v___x_321_);
v___x_323_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclaration_repr___redArg___closed__6));
v___x_324_ = lean_alloc_ctor(5, 2, 0);
lean_ctor_set(v___x_324_, 0, v___x_322_);
lean_ctor_set(v___x_324_, 1, v___x_323_);
v___x_325_ = lean_box(1);
v___x_326_ = lean_alloc_ctor(5, 2, 0);
lean_ctor_set(v___x_326_, 0, v___x_324_);
lean_ctor_set(v___x_326_, 1, v___x_325_);
v___x_327_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclaration_repr___redArg___closed__8));
v___x_328_ = lean_alloc_ctor(5, 2, 0);
lean_ctor_set(v___x_328_, 0, v___x_326_);
lean_ctor_set(v___x_328_, 1, v___x_327_);
v___x_329_ = lean_alloc_ctor(5, 2, 0);
lean_ctor_set(v___x_329_, 0, v___x_328_);
lean_ctor_set(v___x_329_, 1, v___x_314_);
v___x_330_ = lean_obj_once(&lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclaration_repr___redArg___closed__9, &lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclaration_repr___redArg___closed__9_once, _init_lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclaration_repr___redArg___closed__9);
v___x_331_ = l_String_quote(v_sourceName_311_);
v___x_332_ = lean_alloc_ctor(3, 1, 0);
lean_ctor_set(v___x_332_, 0, v___x_331_);
v___x_333_ = lean_alloc_ctor(4, 2, 0);
lean_ctor_set(v___x_333_, 0, v___x_330_);
lean_ctor_set(v___x_333_, 1, v___x_332_);
v___x_334_ = lean_alloc_ctor(6, 1, 1);
lean_ctor_set(v___x_334_, 0, v___x_333_);
lean_ctor_set_uint8(v___x_334_, sizeof(void*)*1, v___x_320_);
v___x_335_ = lean_alloc_ctor(5, 2, 0);
lean_ctor_set(v___x_335_, 0, v___x_329_);
lean_ctor_set(v___x_335_, 1, v___x_334_);
v___x_336_ = lean_alloc_ctor(5, 2, 0);
lean_ctor_set(v___x_336_, 0, v___x_335_);
lean_ctor_set(v___x_336_, 1, v___x_323_);
v___x_337_ = lean_alloc_ctor(5, 2, 0);
lean_ctor_set(v___x_337_, 0, v___x_336_);
lean_ctor_set(v___x_337_, 1, v___x_325_);
v___x_338_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclaration_repr___redArg___closed__11));
v___x_339_ = lean_alloc_ctor(5, 2, 0);
lean_ctor_set(v___x_339_, 0, v___x_337_);
lean_ctor_set(v___x_339_, 1, v___x_338_);
v___x_340_ = lean_alloc_ctor(5, 2, 0);
lean_ctor_set(v___x_340_, 0, v___x_339_);
lean_ctor_set(v___x_340_, 1, v___x_314_);
v___x_341_ = lean_obj_once(&lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclaration_repr___redArg___closed__12, &lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclaration_repr___redArg___closed__12_once, _init_lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclaration_repr___redArg___closed__12);
v___x_342_ = lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclarationRole_repr(v_role_312_, v___x_317_);
v___x_343_ = lean_alloc_ctor(4, 2, 0);
lean_ctor_set(v___x_343_, 0, v___x_341_);
lean_ctor_set(v___x_343_, 1, v___x_342_);
v___x_344_ = lean_alloc_ctor(6, 1, 1);
lean_ctor_set(v___x_344_, 0, v___x_343_);
lean_ctor_set_uint8(v___x_344_, sizeof(void*)*1, v___x_320_);
v___x_345_ = lean_alloc_ctor(5, 2, 0);
lean_ctor_set(v___x_345_, 0, v___x_340_);
lean_ctor_set(v___x_345_, 1, v___x_344_);
v___x_346_ = lean_alloc_ctor(5, 2, 0);
lean_ctor_set(v___x_346_, 0, v___x_345_);
lean_ctor_set(v___x_346_, 1, v___x_323_);
v___x_347_ = lean_alloc_ctor(5, 2, 0);
lean_ctor_set(v___x_347_, 0, v___x_346_);
lean_ctor_set(v___x_347_, 1, v___x_325_);
v___x_348_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclaration_repr___redArg___closed__14));
v___x_349_ = lean_alloc_ctor(5, 2, 0);
lean_ctor_set(v___x_349_, 0, v___x_347_);
lean_ctor_set(v___x_349_, 1, v___x_348_);
v___x_350_ = lean_alloc_ctor(5, 2, 0);
lean_ctor_set(v___x_350_, 0, v___x_349_);
lean_ctor_set(v___x_350_, 1, v___x_314_);
v___x_351_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_instReprExprSort_repr(v_sort_313_, v___x_317_);
v___x_352_ = lean_alloc_ctor(4, 2, 0);
lean_ctor_set(v___x_352_, 0, v___x_341_);
lean_ctor_set(v___x_352_, 1, v___x_351_);
v___x_353_ = lean_alloc_ctor(6, 1, 1);
lean_ctor_set(v___x_353_, 0, v___x_352_);
lean_ctor_set_uint8(v___x_353_, sizeof(void*)*1, v___x_320_);
v___x_354_ = lean_alloc_ctor(5, 2, 0);
lean_ctor_set(v___x_354_, 0, v___x_350_);
lean_ctor_set(v___x_354_, 1, v___x_353_);
v___x_355_ = lean_obj_once(&lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprVariableId_repr___redArg___closed__10, &lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprVariableId_repr___redArg___closed__10_once, _init_lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprVariableId_repr___redArg___closed__10);
v___x_356_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprVariableId_repr___redArg___closed__11));
v___x_357_ = lean_alloc_ctor(5, 2, 0);
lean_ctor_set(v___x_357_, 0, v___x_356_);
lean_ctor_set(v___x_357_, 1, v___x_354_);
v___x_358_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprVariableId_repr___redArg___closed__12));
v___x_359_ = lean_alloc_ctor(5, 2, 0);
lean_ctor_set(v___x_359_, 0, v___x_357_);
lean_ctor_set(v___x_359_, 1, v___x_358_);
v___x_360_ = lean_alloc_ctor(4, 2, 0);
lean_ctor_set(v___x_360_, 0, v___x_355_);
lean_ctor_set(v___x_360_, 1, v___x_359_);
v___x_361_ = lean_alloc_ctor(6, 1, 1);
lean_ctor_set(v___x_361_, 0, v___x_360_);
lean_ctor_set_uint8(v___x_361_, sizeof(void*)*1, v___x_320_);
return v___x_361_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclaration_repr(lean_object* v_x_362_, lean_object* v_prec_363_){
_start:
{
lean_object* v___x_364_; 
v___x_364_ = lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclaration_repr___redArg(v_x_362_);
return v___x_364_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclaration_repr___boxed(lean_object* v_x_365_, lean_object* v_prec_366_){
_start:
{
lean_object* v_res_367_; 
v_res_367_ = lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclaration_repr(v_x_365_, v_prec_366_);
lean_dec(v_prec_366_);
return v_res_367_;
}
}
LEAN_EXPORT uint8_t lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableEqDeclarationContext_decEq(lean_object* v_x_370_, lean_object* v_x_371_){
_start:
{
lean_object* v___x_372_; uint8_t v___x_373_; 
v___x_372_ = lean_alloc_closure((void*)(lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableEqDeclaration___boxed), 2, 0);
v___x_373_ = l_instDecidableEqList___redArg(v___x_372_, v_x_370_, v_x_371_);
return v___x_373_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableEqDeclarationContext_decEq___boxed(lean_object* v_x_374_, lean_object* v_x_375_){
_start:
{
uint8_t v_res_376_; lean_object* v_r_377_; 
v_res_376_ = lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableEqDeclarationContext_decEq(v_x_374_, v_x_375_);
v_r_377_ = lean_box(v_res_376_);
return v_r_377_;
}
}
LEAN_EXPORT uint8_t lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableEqDeclarationContext(lean_object* v_x_378_, lean_object* v_x_379_){
_start:
{
uint8_t v___x_380_; 
v___x_380_ = lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableEqDeclarationContext_decEq(v_x_378_, v_x_379_);
return v___x_380_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableEqDeclarationContext___boxed(lean_object* v_x_381_, lean_object* v_x_382_){
_start:
{
uint8_t v_res_383_; lean_object* v_r_384_; 
v_res_383_ = lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableEqDeclarationContext(v_x_381_, v_x_382_);
v_r_384_ = lean_box(v_res_383_);
return v_r_384_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_foldl___at___00List_foldl___at___00Std_Format_joinSep___at___00List_repr___at___00LLMLang_SourceSyntax_instReprDeclarationContext_repr_spec__0_spec__0_spec__1_spec__2(lean_object* v_x_385_, lean_object* v_x_386_, lean_object* v_x_387_){
_start:
{
if (lean_obj_tag(v_x_387_) == 0)
{
lean_dec(v_x_385_);
return v_x_386_;
}
else
{
lean_object* v_head_388_; lean_object* v_tail_389_; lean_object* v___x_391_; uint8_t v_isShared_392_; uint8_t v_isSharedCheck_399_; 
v_head_388_ = lean_ctor_get(v_x_387_, 0);
v_tail_389_ = lean_ctor_get(v_x_387_, 1);
v_isSharedCheck_399_ = !lean_is_exclusive(v_x_387_);
if (v_isSharedCheck_399_ == 0)
{
v___x_391_ = v_x_387_;
v_isShared_392_ = v_isSharedCheck_399_;
goto v_resetjp_390_;
}
else
{
lean_inc(v_tail_389_);
lean_inc(v_head_388_);
lean_dec(v_x_387_);
v___x_391_ = lean_box(0);
v_isShared_392_ = v_isSharedCheck_399_;
goto v_resetjp_390_;
}
v_resetjp_390_:
{
lean_object* v___x_394_; 
lean_inc(v_x_385_);
if (v_isShared_392_ == 0)
{
lean_ctor_set_tag(v___x_391_, 5);
lean_ctor_set(v___x_391_, 1, v_x_385_);
lean_ctor_set(v___x_391_, 0, v_x_386_);
v___x_394_ = v___x_391_;
goto v_reusejp_393_;
}
else
{
lean_object* v_reuseFailAlloc_398_; 
v_reuseFailAlloc_398_ = lean_alloc_ctor(5, 2, 0);
lean_ctor_set(v_reuseFailAlloc_398_, 0, v_x_386_);
lean_ctor_set(v_reuseFailAlloc_398_, 1, v_x_385_);
v___x_394_ = v_reuseFailAlloc_398_;
goto v_reusejp_393_;
}
v_reusejp_393_:
{
lean_object* v___x_395_; lean_object* v___x_396_; 
v___x_395_ = lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclaration_repr___redArg(v_head_388_);
v___x_396_ = lean_alloc_ctor(5, 2, 0);
lean_ctor_set(v___x_396_, 0, v___x_394_);
lean_ctor_set(v___x_396_, 1, v___x_395_);
v_x_386_ = v___x_396_;
v_x_387_ = v_tail_389_;
goto _start;
}
}
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_foldl___at___00Std_Format_joinSep___at___00List_repr___at___00LLMLang_SourceSyntax_instReprDeclarationContext_repr_spec__0_spec__0_spec__1(lean_object* v_x_400_, lean_object* v_x_401_, lean_object* v_x_402_){
_start:
{
if (lean_obj_tag(v_x_402_) == 0)
{
lean_dec(v_x_400_);
return v_x_401_;
}
else
{
lean_object* v_head_403_; lean_object* v_tail_404_; lean_object* v___x_406_; uint8_t v_isShared_407_; uint8_t v_isSharedCheck_414_; 
v_head_403_ = lean_ctor_get(v_x_402_, 0);
v_tail_404_ = lean_ctor_get(v_x_402_, 1);
v_isSharedCheck_414_ = !lean_is_exclusive(v_x_402_);
if (v_isSharedCheck_414_ == 0)
{
v___x_406_ = v_x_402_;
v_isShared_407_ = v_isSharedCheck_414_;
goto v_resetjp_405_;
}
else
{
lean_inc(v_tail_404_);
lean_inc(v_head_403_);
lean_dec(v_x_402_);
v___x_406_ = lean_box(0);
v_isShared_407_ = v_isSharedCheck_414_;
goto v_resetjp_405_;
}
v_resetjp_405_:
{
lean_object* v___x_409_; 
lean_inc(v_x_400_);
if (v_isShared_407_ == 0)
{
lean_ctor_set_tag(v___x_406_, 5);
lean_ctor_set(v___x_406_, 1, v_x_400_);
lean_ctor_set(v___x_406_, 0, v_x_401_);
v___x_409_ = v___x_406_;
goto v_reusejp_408_;
}
else
{
lean_object* v_reuseFailAlloc_413_; 
v_reuseFailAlloc_413_ = lean_alloc_ctor(5, 2, 0);
lean_ctor_set(v_reuseFailAlloc_413_, 0, v_x_401_);
lean_ctor_set(v_reuseFailAlloc_413_, 1, v_x_400_);
v___x_409_ = v_reuseFailAlloc_413_;
goto v_reusejp_408_;
}
v_reusejp_408_:
{
lean_object* v___x_410_; lean_object* v___x_411_; lean_object* v___x_412_; 
v___x_410_ = lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclaration_repr___redArg(v_head_403_);
v___x_411_ = lean_alloc_ctor(5, 2, 0);
lean_ctor_set(v___x_411_, 0, v___x_409_);
lean_ctor_set(v___x_411_, 1, v___x_410_);
v___x_412_ = lp_llmlangLogosBinding_List_foldl___at___00List_foldl___at___00Std_Format_joinSep___at___00List_repr___at___00LLMLang_SourceSyntax_instReprDeclarationContext_repr_spec__0_spec__0_spec__1_spec__2(v_x_400_, v___x_411_, v_tail_404_);
return v___x_412_;
}
}
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_Std_Format_joinSep___at___00List_repr___at___00LLMLang_SourceSyntax_instReprDeclarationContext_repr_spec__0_spec__0(lean_object* v_x_415_, lean_object* v_x_416_){
_start:
{
if (lean_obj_tag(v_x_415_) == 0)
{
lean_object* v___x_417_; 
lean_dec(v_x_416_);
v___x_417_ = lean_box(0);
return v___x_417_;
}
else
{
lean_object* v_tail_418_; 
v_tail_418_ = lean_ctor_get(v_x_415_, 1);
if (lean_obj_tag(v_tail_418_) == 0)
{
lean_object* v_head_419_; lean_object* v___x_420_; 
lean_dec(v_x_416_);
v_head_419_ = lean_ctor_get(v_x_415_, 0);
lean_inc(v_head_419_);
lean_dec_ref_known(v_x_415_, 2);
v___x_420_ = lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclaration_repr___redArg(v_head_419_);
return v___x_420_;
}
else
{
lean_object* v_head_421_; lean_object* v___x_422_; lean_object* v___x_423_; 
lean_inc(v_tail_418_);
v_head_421_ = lean_ctor_get(v_x_415_, 0);
lean_inc(v_head_421_);
lean_dec_ref_known(v_x_415_, 2);
v___x_422_ = lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclaration_repr___redArg(v_head_421_);
v___x_423_ = lp_llmlangLogosBinding_List_foldl___at___00Std_Format_joinSep___at___00List_repr___at___00LLMLang_SourceSyntax_instReprDeclarationContext_repr_spec__0_spec__0_spec__1(v_x_416_, v___x_422_, v_tail_418_);
return v___x_423_;
}
}
}
}
static lean_object* _init_lp_llmlangLogosBinding_List_repr___at___00LLMLang_SourceSyntax_instReprDeclarationContext_repr_spec__0___redArg___closed__5(void){
_start:
{
lean_object* v___x_432_; lean_object* v___x_433_; 
v___x_432_ = ((lean_object*)(lp_llmlangLogosBinding_List_repr___at___00LLMLang_SourceSyntax_instReprDeclarationContext_repr_spec__0___redArg___closed__2));
v___x_433_ = lean_string_length(v___x_432_);
return v___x_433_;
}
}
static lean_object* _init_lp_llmlangLogosBinding_List_repr___at___00LLMLang_SourceSyntax_instReprDeclarationContext_repr_spec__0___redArg___closed__6(void){
_start:
{
lean_object* v___x_434_; lean_object* v___x_435_; 
v___x_434_ = lean_obj_once(&lp_llmlangLogosBinding_List_repr___at___00LLMLang_SourceSyntax_instReprDeclarationContext_repr_spec__0___redArg___closed__5, &lp_llmlangLogosBinding_List_repr___at___00LLMLang_SourceSyntax_instReprDeclarationContext_repr_spec__0___redArg___closed__5_once, _init_lp_llmlangLogosBinding_List_repr___at___00LLMLang_SourceSyntax_instReprDeclarationContext_repr_spec__0___redArg___closed__5);
v___x_435_ = lean_nat_to_int(v___x_434_);
return v___x_435_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_repr___at___00LLMLang_SourceSyntax_instReprDeclarationContext_repr_spec__0___redArg(lean_object* v_a_440_){
_start:
{
if (lean_obj_tag(v_a_440_) == 0)
{
lean_object* v___x_441_; 
v___x_441_ = ((lean_object*)(lp_llmlangLogosBinding_List_repr___at___00LLMLang_SourceSyntax_instReprDeclarationContext_repr_spec__0___redArg___closed__1));
return v___x_441_;
}
else
{
lean_object* v___x_442_; lean_object* v___x_443_; lean_object* v___x_444_; lean_object* v___x_445_; lean_object* v___x_446_; lean_object* v___x_447_; lean_object* v___x_448_; lean_object* v___x_449_; uint8_t v___x_450_; lean_object* v___x_451_; 
v___x_442_ = ((lean_object*)(lp_llmlangLogosBinding_List_repr___at___00LLMLang_SourceSyntax_instReprDeclarationContext_repr_spec__0___redArg___closed__3));
v___x_443_ = lp_llmlangLogosBinding_Std_Format_joinSep___at___00List_repr___at___00LLMLang_SourceSyntax_instReprDeclarationContext_repr_spec__0_spec__0(v_a_440_, v___x_442_);
v___x_444_ = lean_obj_once(&lp_llmlangLogosBinding_List_repr___at___00LLMLang_SourceSyntax_instReprDeclarationContext_repr_spec__0___redArg___closed__6, &lp_llmlangLogosBinding_List_repr___at___00LLMLang_SourceSyntax_instReprDeclarationContext_repr_spec__0___redArg___closed__6_once, _init_lp_llmlangLogosBinding_List_repr___at___00LLMLang_SourceSyntax_instReprDeclarationContext_repr_spec__0___redArg___closed__6);
v___x_445_ = ((lean_object*)(lp_llmlangLogosBinding_List_repr___at___00LLMLang_SourceSyntax_instReprDeclarationContext_repr_spec__0___redArg___closed__7));
v___x_446_ = lean_alloc_ctor(5, 2, 0);
lean_ctor_set(v___x_446_, 0, v___x_445_);
lean_ctor_set(v___x_446_, 1, v___x_443_);
v___x_447_ = ((lean_object*)(lp_llmlangLogosBinding_List_repr___at___00LLMLang_SourceSyntax_instReprDeclarationContext_repr_spec__0___redArg___closed__8));
v___x_448_ = lean_alloc_ctor(5, 2, 0);
lean_ctor_set(v___x_448_, 0, v___x_446_);
lean_ctor_set(v___x_448_, 1, v___x_447_);
v___x_449_ = lean_alloc_ctor(4, 2, 0);
lean_ctor_set(v___x_449_, 0, v___x_444_);
lean_ctor_set(v___x_449_, 1, v___x_448_);
v___x_450_ = 0;
v___x_451_ = lean_alloc_ctor(6, 1, 1);
lean_ctor_set(v___x_451_, 0, v___x_449_);
lean_ctor_set_uint8(v___x_451_, sizeof(void*)*1, v___x_450_);
return v___x_451_;
}
}
}
static lean_object* _init_lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclarationContext_repr___redArg___closed__4(void){
_start:
{
lean_object* v___x_461_; lean_object* v___x_462_; 
v___x_461_ = lean_unsigned_to_nat(11u);
v___x_462_ = lean_nat_to_int(v___x_461_);
return v___x_462_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclarationContext_repr___redArg(lean_object* v_x_463_){
_start:
{
lean_object* v___x_464_; lean_object* v___x_465_; lean_object* v___x_466_; lean_object* v___x_467_; uint8_t v___x_468_; lean_object* v___x_469_; lean_object* v___x_470_; lean_object* v___x_471_; lean_object* v___x_472_; lean_object* v___x_473_; lean_object* v___x_474_; lean_object* v___x_475_; lean_object* v___x_476_; lean_object* v___x_477_; 
v___x_464_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclarationContext_repr___redArg___closed__3));
v___x_465_ = lean_obj_once(&lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclarationContext_repr___redArg___closed__4, &lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclarationContext_repr___redArg___closed__4_once, _init_lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclarationContext_repr___redArg___closed__4);
v___x_466_ = lp_llmlangLogosBinding_List_repr___at___00LLMLang_SourceSyntax_instReprDeclarationContext_repr_spec__0___redArg(v_x_463_);
v___x_467_ = lean_alloc_ctor(4, 2, 0);
lean_ctor_set(v___x_467_, 0, v___x_465_);
lean_ctor_set(v___x_467_, 1, v___x_466_);
v___x_468_ = 0;
v___x_469_ = lean_alloc_ctor(6, 1, 1);
lean_ctor_set(v___x_469_, 0, v___x_467_);
lean_ctor_set_uint8(v___x_469_, sizeof(void*)*1, v___x_468_);
v___x_470_ = lean_alloc_ctor(5, 2, 0);
lean_ctor_set(v___x_470_, 0, v___x_464_);
lean_ctor_set(v___x_470_, 1, v___x_469_);
v___x_471_ = lean_obj_once(&lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprVariableId_repr___redArg___closed__10, &lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprVariableId_repr___redArg___closed__10_once, _init_lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprVariableId_repr___redArg___closed__10);
v___x_472_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprVariableId_repr___redArg___closed__11));
v___x_473_ = lean_alloc_ctor(5, 2, 0);
lean_ctor_set(v___x_473_, 0, v___x_472_);
lean_ctor_set(v___x_473_, 1, v___x_470_);
v___x_474_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprVariableId_repr___redArg___closed__12));
v___x_475_ = lean_alloc_ctor(5, 2, 0);
lean_ctor_set(v___x_475_, 0, v___x_473_);
lean_ctor_set(v___x_475_, 1, v___x_474_);
v___x_476_ = lean_alloc_ctor(4, 2, 0);
lean_ctor_set(v___x_476_, 0, v___x_471_);
lean_ctor_set(v___x_476_, 1, v___x_475_);
v___x_477_ = lean_alloc_ctor(6, 1, 1);
lean_ctor_set(v___x_477_, 0, v___x_476_);
lean_ctor_set_uint8(v___x_477_, sizeof(void*)*1, v___x_468_);
return v___x_477_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclarationContext_repr(lean_object* v_x_478_, lean_object* v_prec_479_){
_start:
{
lean_object* v___x_480_; 
v___x_480_ = lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclarationContext_repr___redArg(v_x_478_);
return v___x_480_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclarationContext_repr___boxed(lean_object* v_x_481_, lean_object* v_prec_482_){
_start:
{
lean_object* v_res_483_; 
v_res_483_ = lp_llmlangLogosBinding_LLMLang_SourceSyntax_instReprDeclarationContext_repr(v_x_481_, v_prec_482_);
lean_dec(v_prec_482_);
return v_res_483_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_repr___at___00LLMLang_SourceSyntax_instReprDeclarationContext_repr_spec__0(lean_object* v_a_484_, lean_object* v_n_485_){
_start:
{
lean_object* v___x_486_; 
v___x_486_ = lp_llmlangLogosBinding_List_repr___at___00LLMLang_SourceSyntax_instReprDeclarationContext_repr_spec__0___redArg(v_a_484_);
return v___x_486_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_repr___at___00LLMLang_SourceSyntax_instReprDeclarationContext_repr_spec__0___boxed(lean_object* v_a_487_, lean_object* v_n_488_){
_start:
{
lean_object* v_res_489_; 
v_res_489_ = lp_llmlangLogosBinding_List_repr___at___00LLMLang_SourceSyntax_instReprDeclarationContext_repr_spec__0(v_a_487_, v_n_488_);
lean_dec(v_n_488_);
return v_res_489_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_find_x3f___at___00LLMLang_SourceSyntax_lookupDeclaration_spec__0(lean_object* v_id_492_, lean_object* v_x_493_){
_start:
{
if (lean_obj_tag(v_x_493_) == 0)
{
lean_object* v___x_494_; 
v___x_494_ = lean_box(0);
return v___x_494_;
}
else
{
lean_object* v_head_495_; lean_object* v_tail_496_; lean_object* v_id_497_; uint8_t v___x_498_; 
v_head_495_ = lean_ctor_get(v_x_493_, 0);
v_tail_496_ = lean_ctor_get(v_x_493_, 1);
v_id_497_ = lean_ctor_get(v_head_495_, 0);
v___x_498_ = lean_nat_dec_eq(v_id_497_, v_id_492_);
if (v___x_498_ == 0)
{
v_x_493_ = v_tail_496_;
goto _start;
}
else
{
lean_object* v___x_500_; 
lean_inc(v_head_495_);
v___x_500_ = lean_alloc_ctor(1, 1, 0);
lean_ctor_set(v___x_500_, 0, v_head_495_);
return v___x_500_;
}
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_find_x3f___at___00LLMLang_SourceSyntax_lookupDeclaration_spec__0___boxed(lean_object* v_id_501_, lean_object* v_x_502_){
_start:
{
lean_object* v_res_503_; 
v_res_503_ = lp_llmlangLogosBinding_List_find_x3f___at___00LLMLang_SourceSyntax_lookupDeclaration_spec__0(v_id_501_, v_x_502_);
lean_dec(v_x_502_);
lean_dec(v_id_501_);
return v_res_503_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_lookupDeclaration(lean_object* v_context_504_, lean_object* v_id_505_){
_start:
{
lean_object* v___x_506_; 
v___x_506_ = lp_llmlangLogosBinding_List_find_x3f___at___00LLMLang_SourceSyntax_lookupDeclaration_spec__0(v_id_505_, v_context_504_);
return v___x_506_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_lookupDeclaration___boxed(lean_object* v_context_507_, lean_object* v_id_508_){
_start:
{
lean_object* v_res_509_; 
v_res_509_ = lp_llmlangLogosBinding_LLMLang_SourceSyntax_lookupDeclaration(v_context_507_, v_id_508_);
lean_dec(v_id_508_);
lean_dec(v_context_507_);
return v_res_509_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableWellFormed___lam__0(lean_object* v_self_510_){
_start:
{
lean_object* v_id_511_; 
v_id_511_ = lean_ctor_get(v_self_510_, 0);
lean_inc(v_id_511_);
return v_id_511_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableWellFormed___lam__0___boxed(lean_object* v_self_512_){
_start:
{
lean_object* v_res_513_; 
v_res_513_ = lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableWellFormed___lam__0(v_self_512_);
lean_dec_ref(v_self_512_);
return v_res_513_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableWellFormed___lam__1(lean_object* v_self_514_){
_start:
{
lean_object* v_sourceName_515_; 
v_sourceName_515_ = lean_ctor_get(v_self_514_, 1);
lean_inc_ref(v_sourceName_515_);
return v_sourceName_515_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableWellFormed___lam__1___boxed(lean_object* v_self_516_){
_start:
{
lean_object* v_res_517_; 
v_res_517_ = lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableWellFormed___lam__1(v_self_516_);
lean_dec_ref(v_self_516_);
return v_res_517_;
}
}
LEAN_EXPORT uint8_t lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableWellFormed(lean_object* v_context_520_){
_start:
{
lean_object* v___f_521_; lean_object* v___x_522_; lean_object* v___x_523_; lean_object* v___x_524_; uint8_t v___x_525_; 
v___f_521_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableWellFormed___closed__0));
v___x_522_ = lean_alloc_closure((void*)(lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableEqVariableId___boxed), 2, 0);
v___x_523_ = lean_box(0);
lean_inc(v_context_520_);
v___x_524_ = l_List_mapTR_loop___redArg(v___f_521_, v_context_520_, v___x_523_);
v___x_525_ = l_List_nodupDecidable___redArg(v___x_522_, v___x_524_);
if (v___x_525_ == 0)
{
lean_dec(v_context_520_);
return v___x_525_;
}
else
{
lean_object* v___f_526_; lean_object* v___x_527_; lean_object* v___x_528_; uint8_t v___x_529_; 
v___f_526_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableWellFormed___closed__1));
v___x_527_ = lean_alloc_closure((void*)(l_instDecidableEqString___boxed), 2, 0);
v___x_528_ = l_List_mapTR_loop___redArg(v___f_526_, v_context_520_, v___x_523_);
v___x_529_ = l_List_nodupDecidable___redArg(v___x_527_, v___x_528_);
return v___x_529_;
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableWellFormed___boxed(lean_object* v_context_530_){
_start:
{
uint8_t v_res_531_; lean_object* v_r_532_; 
v_res_531_ = lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableWellFormed(v_context_530_);
v_r_532_ = lean_box(v_res_531_);
return v_r_532_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_find_x3f___at___00LLMLang_SourceSyntax_DeclarationContext_lookupName_spec__0(lean_object* v_name_533_, lean_object* v_x_534_){
_start:
{
if (lean_obj_tag(v_x_534_) == 0)
{
lean_object* v___x_535_; 
v___x_535_ = lean_box(0);
return v___x_535_;
}
else
{
lean_object* v_head_536_; lean_object* v_tail_537_; lean_object* v_sourceName_538_; uint8_t v___x_539_; 
v_head_536_ = lean_ctor_get(v_x_534_, 0);
v_tail_537_ = lean_ctor_get(v_x_534_, 1);
v_sourceName_538_ = lean_ctor_get(v_head_536_, 1);
v___x_539_ = lean_string_dec_eq(v_sourceName_538_, v_name_533_);
if (v___x_539_ == 0)
{
v_x_534_ = v_tail_537_;
goto _start;
}
else
{
lean_object* v___x_541_; 
lean_inc(v_head_536_);
v___x_541_ = lean_alloc_ctor(1, 1, 0);
lean_ctor_set(v___x_541_, 0, v_head_536_);
return v___x_541_;
}
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_find_x3f___at___00LLMLang_SourceSyntax_DeclarationContext_lookupName_spec__0___boxed(lean_object* v_name_542_, lean_object* v_x_543_){
_start:
{
lean_object* v_res_544_; 
v_res_544_ = lp_llmlangLogosBinding_List_find_x3f___at___00LLMLang_SourceSyntax_DeclarationContext_lookupName_spec__0(v_name_542_, v_x_543_);
lean_dec(v_x_543_);
lean_dec_ref(v_name_542_);
return v_res_544_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_DeclarationContext_lookupName(lean_object* v_context_545_, lean_object* v_name_546_){
_start:
{
lean_object* v___x_547_; 
v___x_547_ = lp_llmlangLogosBinding_List_find_x3f___at___00LLMLang_SourceSyntax_DeclarationContext_lookupName_spec__0(v_name_546_, v_context_545_);
return v___x_547_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_DeclarationContext_lookupName___boxed(lean_object* v_context_548_, lean_object* v_name_549_){
_start:
{
lean_object* v_res_550_; 
v_res_550_ = lp_llmlangLogosBinding_LLMLang_SourceSyntax_DeclarationContext_lookupName(v_context_548_, v_name_549_);
lean_dec_ref(v_name_549_);
lean_dec(v_context_548_);
return v_res_550_;
}
}
LEAN_EXPORT uint8_t lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableWellFormed__1___lam__1(lean_object* v___f_551_, lean_object* v_context_552_, lean_object* v___x_553_, lean_object* v_a_554_){
_start:
{
lean_object* v___x_555_; lean_object* v___x_556_; uint8_t v___x_557_; 
v___x_555_ = lean_box(0);
v___x_556_ = l_List_mapTR_loop___redArg(v___f_551_, v_context_552_, v___x_555_);
v___x_557_ = l_List_elem___redArg(v___x_553_, v_a_554_, v___x_556_);
return v___x_557_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableWellFormed__1___lam__1___boxed(lean_object* v___f_558_, lean_object* v_context_559_, lean_object* v___x_560_, lean_object* v_a_561_){
_start:
{
uint8_t v_res_562_; lean_object* v_r_563_; 
v_res_562_ = lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableWellFormed__1___lam__1(v___f_558_, v_context_559_, v___x_560_, v_a_561_);
v_r_563_ = lean_box(v_res_562_);
return v_r_563_;
}
}
LEAN_EXPORT uint8_t lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableWellFormed__1___lam__0(lean_object* v___x_564_, lean_object* v_visible_565_, lean_object* v_a_566_){
_start:
{
uint8_t v___x_567_; 
v___x_567_ = l_List_elem___redArg(v___x_564_, v_a_566_, v_visible_565_);
return v___x_567_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableWellFormed__1___lam__0___boxed(lean_object* v___x_568_, lean_object* v_visible_569_, lean_object* v_a_570_){
_start:
{
uint8_t v_res_571_; lean_object* v_r_572_; 
v_res_571_ = lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableWellFormed__1___lam__0(v___x_568_, v_visible_569_, v_a_570_);
v_r_572_ = lean_box(v_res_571_);
return v_r_572_;
}
}
LEAN_EXPORT uint8_t lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableWellFormed__1___lam__2(lean_object* v___x_573_, lean_object* v_visible_574_, uint8_t v___x_575_, lean_object* v_initialized_576_, lean_object* v_a_577_){
_start:
{
lean_object* v_id_578_; uint8_t v_role_579_; uint8_t v___x_580_; 
v_id_578_ = lean_ctor_get(v_a_577_, 0);
lean_inc_n(v_id_578_, 2);
v_role_579_ = lean_ctor_get_uint8(v_a_577_, sizeof(void*)*2);
lean_dec_ref(v_a_577_);
lean_inc_ref(v___x_573_);
v___x_580_ = l_List_elem___redArg(v___x_573_, v_id_578_, v_visible_574_);
if (v___x_580_ == 0)
{
lean_dec(v_id_578_);
lean_dec(v_initialized_576_);
lean_dec_ref(v___x_573_);
return v___x_575_;
}
else
{
uint8_t v___x_581_; uint8_t v___x_582_; 
v___x_581_ = 1;
v___x_582_ = lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableEqDeclarationRole(v_role_579_, v___x_581_);
if (v___x_582_ == 0)
{
uint8_t v___x_583_; 
v___x_583_ = l_List_elem___redArg(v___x_573_, v_id_578_, v_initialized_576_);
return v___x_583_;
}
else
{
lean_dec(v_id_578_);
lean_dec(v_initialized_576_);
lean_dec_ref(v___x_573_);
return v___x_580_;
}
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableWellFormed__1___lam__2___boxed(lean_object* v___x_584_, lean_object* v_visible_585_, lean_object* v___x_586_, lean_object* v_initialized_587_, lean_object* v_a_588_){
_start:
{
uint8_t v___x_401__boxed_589_; uint8_t v_res_590_; lean_object* v_r_591_; 
v___x_401__boxed_589_ = lean_unbox(v___x_586_);
v_res_590_ = lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableWellFormed__1___lam__2(v___x_584_, v_visible_585_, v___x_401__boxed_589_, v_initialized_587_, v_a_588_);
v_r_591_ = lean_box(v_res_590_);
return v_r_591_;
}
}
LEAN_EXPORT uint8_t lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableWellFormed__1(lean_object* v_scope_592_){
_start:
{
lean_object* v_context_593_; lean_object* v_visible_594_; lean_object* v_initialized_595_; uint8_t v___x_596_; 
v_context_593_ = lean_ctor_get(v_scope_592_, 0);
lean_inc_n(v_context_593_, 2);
v_visible_594_ = lean_ctor_get(v_scope_592_, 1);
lean_inc(v_visible_594_);
v_initialized_595_ = lean_ctor_get(v_scope_592_, 2);
lean_inc(v_initialized_595_);
lean_dec_ref(v_scope_592_);
v___x_596_ = lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableWellFormed(v_context_593_);
if (v___x_596_ == 0)
{
lean_dec(v_initialized_595_);
lean_dec(v_visible_594_);
lean_dec(v_context_593_);
return v___x_596_;
}
else
{
lean_object* v___f_597_; lean_object* v___x_598_; lean_object* v___f_599_; uint8_t v___x_600_; 
v___f_597_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableWellFormed___closed__0));
v___x_598_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_SourceSyntax_instBEqVariableId___closed__0));
lean_inc(v_context_593_);
v___f_599_ = lean_alloc_closure((void*)(lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableWellFormed__1___lam__1___boxed), 4, 3);
lean_closure_set(v___f_599_, 0, v___f_597_);
lean_closure_set(v___f_599_, 1, v_context_593_);
lean_closure_set(v___f_599_, 2, v___x_598_);
lean_inc(v_visible_594_);
v___x_600_ = l_List_decidableBAll___redArg(v___f_599_, v_visible_594_);
if (v___x_600_ == 0)
{
lean_dec(v_initialized_595_);
lean_dec(v_visible_594_);
lean_dec(v_context_593_);
return v___x_600_;
}
else
{
lean_object* v___f_601_; uint8_t v___x_602_; 
lean_inc(v_visible_594_);
v___f_601_ = lean_alloc_closure((void*)(lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableWellFormed__1___lam__0___boxed), 3, 2);
lean_closure_set(v___f_601_, 0, v___x_598_);
lean_closure_set(v___f_601_, 1, v_visible_594_);
lean_inc(v_initialized_595_);
v___x_602_ = l_List_decidableBAll___redArg(v___f_601_, v_initialized_595_);
if (v___x_602_ == 0)
{
lean_dec(v_initialized_595_);
lean_dec(v_visible_594_);
lean_dec(v_context_593_);
return v___x_602_;
}
else
{
lean_object* v___x_603_; lean_object* v___f_604_; uint8_t v___x_605_; 
v___x_603_ = lean_box(v___x_602_);
v___f_604_ = lean_alloc_closure((void*)(lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableWellFormed__1___lam__2___boxed), 5, 4);
lean_closure_set(v___f_604_, 0, v___x_598_);
lean_closure_set(v___f_604_, 1, v_visible_594_);
lean_closure_set(v___f_604_, 2, v___x_603_);
lean_closure_set(v___f_604_, 3, v_initialized_595_);
v___x_605_ = l_List_decidableBAll___redArg(v___f_604_, v_context_593_);
return v___x_605_;
}
}
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableWellFormed__1___boxed(lean_object* v_scope_606_){
_start:
{
uint8_t v_res_607_; lean_object* v_r_608_; 
v_res_607_ = lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableWellFormed__1(v_scope_606_);
v_r_608_ = lean_box(v_res_607_);
return v_r_608_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_SourceAccess_ctorIdx___impl(uint8_t v_x_609_){
_start:
{
lean_object* v___x_610_; lean_object* v___x_611_; 
v___x_610_ = lean_box(v_x_609_);
v___x_611_ = lean_obj_tag_nat(v___x_610_);
lean_dec(v___x_610_);
return v___x_611_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_SourceAccess_ctorIdx___impl___boxed(lean_object* v_x_612_){
_start:
{
uint8_t v_x_4__boxed_613_; lean_object* v_res_614_; 
v_x_4__boxed_613_ = lean_unbox(v_x_612_);
v_res_614_ = lp_llmlangLogosBinding_LLMLang_SourceSyntax_SourceAccess_ctorIdx___impl(v_x_4__boxed_613_);
return v_res_614_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_SourceAccess_ctorElim___redArg(lean_object* v_k_615_){
_start:
{
lean_inc(v_k_615_);
return v_k_615_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_SourceAccess_ctorElim___redArg___boxed(lean_object* v_k_616_){
_start:
{
lean_object* v_res_617_; 
v_res_617_ = lp_llmlangLogosBinding_LLMLang_SourceSyntax_SourceAccess_ctorElim___redArg(v_k_616_);
lean_dec(v_k_616_);
return v_res_617_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_SourceAccess_ctorElim(lean_object* v_motive_618_, lean_object* v_ctorIdx_619_, uint8_t v_t_620_, lean_object* v_h_621_, lean_object* v_k_622_){
_start:
{
lean_inc(v_k_622_);
return v_k_622_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_SourceAccess_ctorElim___boxed(lean_object* v_motive_623_, lean_object* v_ctorIdx_624_, lean_object* v_t_625_, lean_object* v_h_626_, lean_object* v_k_627_){
_start:
{
uint8_t v_t_boxed_628_; lean_object* v_res_629_; 
v_t_boxed_628_ = lean_unbox(v_t_625_);
v_res_629_ = lp_llmlangLogosBinding_LLMLang_SourceSyntax_SourceAccess_ctorElim(v_motive_623_, v_ctorIdx_624_, v_t_boxed_628_, v_h_626_, v_k_627_);
lean_dec(v_k_627_);
lean_dec(v_ctorIdx_624_);
return v_res_629_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_SourceAccess_read_elim___redArg(lean_object* v_read_630_){
_start:
{
lean_inc(v_read_630_);
return v_read_630_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_SourceAccess_read_elim___redArg___boxed(lean_object* v_read_631_){
_start:
{
lean_object* v_res_632_; 
v_res_632_ = lp_llmlangLogosBinding_LLMLang_SourceSyntax_SourceAccess_read_elim___redArg(v_read_631_);
lean_dec(v_read_631_);
return v_res_632_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_SourceAccess_read_elim(lean_object* v_motive_633_, uint8_t v_t_634_, lean_object* v_h_635_, lean_object* v_read_636_){
_start:
{
lean_inc(v_read_636_);
return v_read_636_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_SourceAccess_read_elim___boxed(lean_object* v_motive_637_, lean_object* v_t_638_, lean_object* v_h_639_, lean_object* v_read_640_){
_start:
{
uint8_t v_t_boxed_641_; lean_object* v_res_642_; 
v_t_boxed_641_ = lean_unbox(v_t_638_);
v_res_642_ = lp_llmlangLogosBinding_LLMLang_SourceSyntax_SourceAccess_read_elim(v_motive_637_, v_t_boxed_641_, v_h_639_, v_read_640_);
lean_dec(v_read_640_);
return v_res_642_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_SourceAccess_write_elim___redArg(lean_object* v_write_643_){
_start:
{
lean_inc(v_write_643_);
return v_write_643_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_SourceAccess_write_elim___redArg___boxed(lean_object* v_write_644_){
_start:
{
lean_object* v_res_645_; 
v_res_645_ = lp_llmlangLogosBinding_LLMLang_SourceSyntax_SourceAccess_write_elim___redArg(v_write_644_);
lean_dec(v_write_644_);
return v_res_645_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_SourceAccess_write_elim(lean_object* v_motive_646_, uint8_t v_t_647_, lean_object* v_h_648_, lean_object* v_write_649_){
_start:
{
lean_inc(v_write_649_);
return v_write_649_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_SourceAccess_write_elim___boxed(lean_object* v_motive_650_, lean_object* v_t_651_, lean_object* v_h_652_, lean_object* v_write_653_){
_start:
{
uint8_t v_t_boxed_654_; lean_object* v_res_655_; 
v_t_boxed_654_ = lean_unbox(v_t_651_);
v_res_655_ = lp_llmlangLogosBinding_LLMLang_SourceSyntax_SourceAccess_write_elim(v_motive_650_, v_t_boxed_654_, v_h_652_, v_write_653_);
lean_dec(v_write_653_);
return v_res_655_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_SourceAccess_observe_elim___redArg(lean_object* v_observe_656_){
_start:
{
lean_inc(v_observe_656_);
return v_observe_656_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_SourceAccess_observe_elim___redArg___boxed(lean_object* v_observe_657_){
_start:
{
lean_object* v_res_658_; 
v_res_658_ = lp_llmlangLogosBinding_LLMLang_SourceSyntax_SourceAccess_observe_elim___redArg(v_observe_657_);
lean_dec(v_observe_657_);
return v_res_658_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_SourceAccess_observe_elim(lean_object* v_motive_659_, uint8_t v_t_660_, lean_object* v_h_661_, lean_object* v_observe_662_){
_start:
{
lean_inc(v_observe_662_);
return v_observe_662_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_SourceAccess_observe_elim___boxed(lean_object* v_motive_663_, lean_object* v_t_664_, lean_object* v_h_665_, lean_object* v_observe_666_){
_start:
{
uint8_t v_t_boxed_667_; lean_object* v_res_668_; 
v_t_boxed_667_ = lean_unbox(v_t_664_);
v_res_668_ = lp_llmlangLogosBinding_LLMLang_SourceSyntax_SourceAccess_observe_elim(v_motive_663_, v_t_boxed_667_, v_h_665_, v_observe_666_);
lean_dec(v_observe_666_);
return v_res_668_;
}
}
LEAN_EXPORT uint8_t lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableAllows(lean_object* v_scope_669_, uint8_t v_access_670_, lean_object* v_declaration_671_){
_start:
{
lean_object* v___x_672_; 
v___x_672_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_SourceSyntax_instBEqVariableId___closed__0));
switch(v_access_670_)
{
case 0:
{
lean_object* v_id_673_; lean_object* v_visible_674_; lean_object* v_initialized_675_; uint8_t v___x_676_; 
v_id_673_ = lean_ctor_get(v_declaration_671_, 0);
lean_inc_n(v_id_673_, 2);
lean_dec_ref(v_declaration_671_);
v_visible_674_ = lean_ctor_get(v_scope_669_, 1);
lean_inc(v_visible_674_);
v_initialized_675_ = lean_ctor_get(v_scope_669_, 2);
lean_inc(v_initialized_675_);
lean_dec_ref(v_scope_669_);
v___x_676_ = l_List_elem___redArg(v___x_672_, v_id_673_, v_visible_674_);
if (v___x_676_ == 0)
{
lean_dec(v_initialized_675_);
lean_dec(v_id_673_);
return v___x_676_;
}
else
{
uint8_t v___x_677_; 
v___x_677_ = l_List_elem___redArg(v___x_672_, v_id_673_, v_initialized_675_);
return v___x_677_;
}
}
case 1:
{
lean_object* v_id_678_; uint8_t v_role_679_; lean_object* v_visible_680_; uint8_t v___x_681_; 
v_id_678_ = lean_ctor_get(v_declaration_671_, 0);
lean_inc(v_id_678_);
v_role_679_ = lean_ctor_get_uint8(v_declaration_671_, sizeof(void*)*2);
lean_dec_ref(v_declaration_671_);
v_visible_680_ = lean_ctor_get(v_scope_669_, 1);
lean_inc(v_visible_680_);
lean_dec_ref(v_scope_669_);
v___x_681_ = l_List_elem___redArg(v___x_672_, v_id_678_, v_visible_680_);
if (v___x_681_ == 0)
{
return v___x_681_;
}
else
{
uint8_t v___x_682_; uint8_t v___x_683_; 
v___x_682_ = 0;
v___x_683_ = lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableEqDeclarationRole(v_role_679_, v___x_682_);
if (v___x_683_ == 0)
{
return v___x_681_;
}
else
{
uint8_t v___x_684_; 
v___x_684_ = 0;
return v___x_684_;
}
}
}
default: 
{
lean_object* v_id_685_; uint8_t v_role_686_; lean_object* v_visible_687_; lean_object* v_initialized_688_; uint8_t v___x_689_; 
v_id_685_ = lean_ctor_get(v_declaration_671_, 0);
lean_inc_n(v_id_685_, 2);
v_role_686_ = lean_ctor_get_uint8(v_declaration_671_, sizeof(void*)*2);
lean_dec_ref(v_declaration_671_);
v_visible_687_ = lean_ctor_get(v_scope_669_, 1);
lean_inc(v_visible_687_);
v_initialized_688_ = lean_ctor_get(v_scope_669_, 2);
lean_inc(v_initialized_688_);
lean_dec_ref(v_scope_669_);
v___x_689_ = l_List_elem___redArg(v___x_672_, v_id_685_, v_visible_687_);
if (v___x_689_ == 0)
{
lean_dec(v_initialized_688_);
lean_dec(v_id_685_);
return v___x_689_;
}
else
{
lean_object* v___x_690_; lean_object* v___x_691_; lean_object* v___x_692_; uint8_t v___x_693_; 
v___x_690_ = lean_box(v_role_686_);
v___x_691_ = lean_obj_tag_nat(v___x_690_);
lean_dec(v___x_690_);
v___x_692_ = lean_unsigned_to_nat(2u);
v___x_693_ = lean_nat_dec_eq(v___x_691_, v___x_692_);
if (v___x_693_ == 0)
{
lean_dec(v_initialized_688_);
lean_dec(v_id_685_);
return v___x_693_;
}
else
{
uint8_t v___x_694_; 
v___x_694_ = l_List_elem___redArg(v___x_672_, v_id_685_, v_initialized_688_);
return v___x_694_;
}
}
}
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableAllows___boxed(lean_object* v_scope_695_, lean_object* v_access_696_, lean_object* v_declaration_697_){
_start:
{
uint8_t v_access_boxed_698_; uint8_t v_res_699_; lean_object* v_r_700_; 
v_access_boxed_698_ = lean_unbox(v_access_696_);
v_res_699_ = lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableAllows(v_scope_695_, v_access_boxed_698_, v_declaration_697_);
v_r_700_ = lean_box(v_res_699_);
return v_r_700_;
}
}
LEAN_EXPORT uint8_t lp_llmlangLogosBinding_LLMLang_SourceSyntax_SourceScope_permits(lean_object* v_scope_701_, uint8_t v_access_702_, lean_object* v_id_703_, uint8_t v_sort_704_){
_start:
{
uint8_t v___x_705_; 
lean_inc_ref(v_scope_701_);
v___x_705_ = lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableWellFormed__1(v_scope_701_);
if (v___x_705_ == 0)
{
lean_dec_ref(v_scope_701_);
return v___x_705_;
}
else
{
lean_object* v_context_706_; lean_object* v___x_707_; 
v_context_706_ = lean_ctor_get(v_scope_701_, 0);
v___x_707_ = lp_llmlangLogosBinding_List_find_x3f___at___00LLMLang_SourceSyntax_lookupDeclaration_spec__0(v_id_703_, v_context_706_);
if (lean_obj_tag(v___x_707_) == 0)
{
uint8_t v___x_708_; 
lean_dec_ref(v_scope_701_);
v___x_708_ = 0;
return v___x_708_;
}
else
{
lean_object* v_val_709_; uint8_t v_sort_710_; lean_object* v___x_711_; lean_object* v___x_712_; lean_object* v___x_713_; lean_object* v___x_714_; uint8_t v___x_715_; 
v_val_709_ = lean_ctor_get(v___x_707_, 0);
lean_inc(v_val_709_);
lean_dec_ref_known(v___x_707_, 1);
v_sort_710_ = lean_ctor_get_uint8(v_val_709_, sizeof(void*)*2 + 1);
v___x_711_ = lean_box(v_sort_710_);
v___x_712_ = lean_obj_tag_nat(v___x_711_);
lean_dec(v___x_711_);
v___x_713_ = lean_box(v_sort_704_);
v___x_714_ = lean_obj_tag_nat(v___x_713_);
lean_dec(v___x_713_);
v___x_715_ = lean_nat_dec_eq(v___x_712_, v___x_714_);
if (v___x_715_ == 0)
{
lean_dec(v_val_709_);
lean_dec_ref(v_scope_701_);
return v___x_715_;
}
else
{
uint8_t v___x_716_; 
v___x_716_ = lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableAllows(v_scope_701_, v_access_702_, v_val_709_);
if (v___x_716_ == 0)
{
return v___x_716_;
}
else
{
return v___x_705_;
}
}
}
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_SourceScope_permits___boxed(lean_object* v_scope_717_, lean_object* v_access_718_, lean_object* v_id_719_, lean_object* v_sort_720_){
_start:
{
uint8_t v_access_boxed_721_; uint8_t v_sort_boxed_722_; uint8_t v_res_723_; lean_object* v_r_724_; 
v_access_boxed_721_ = lean_unbox(v_access_718_);
v_sort_boxed_722_ = lean_unbox(v_sort_720_);
v_res_723_ = lp_llmlangLogosBinding_LLMLang_SourceSyntax_SourceScope_permits(v_scope_717_, v_access_boxed_721_, v_id_719_, v_sort_boxed_722_);
lean_dec(v_id_719_);
v_r_724_ = lean_box(v_res_723_);
return v_r_724_;
}
}
LEAN_EXPORT uint8_t lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableEqReference_decEq(lean_object* v_x_725_, lean_object* v_x_726_){
_start:
{
lean_object* v_name_727_; uint8_t v_sort_728_; lean_object* v_name_729_; uint8_t v_sort_730_; uint8_t v___x_731_; 
v_name_727_ = lean_ctor_get(v_x_725_, 0);
v_sort_728_ = lean_ctor_get_uint8(v_x_725_, sizeof(void*)*1);
v_name_729_ = lean_ctor_get(v_x_726_, 0);
v_sort_730_ = lean_ctor_get_uint8(v_x_726_, sizeof(void*)*1);
v___x_731_ = lean_string_dec_eq(v_name_727_, v_name_729_);
if (v___x_731_ == 0)
{
return v___x_731_;
}
else
{
lean_object* v___x_732_; lean_object* v___x_733_; lean_object* v___x_734_; lean_object* v___x_735_; uint8_t v___x_736_; 
v___x_732_ = lean_box(v_sort_728_);
v___x_733_ = lean_obj_tag_nat(v___x_732_);
lean_dec(v___x_732_);
v___x_734_ = lean_box(v_sort_730_);
v___x_735_ = lean_obj_tag_nat(v___x_734_);
lean_dec(v___x_734_);
v___x_736_ = lean_nat_dec_eq(v___x_733_, v___x_735_);
return v___x_736_;
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableEqReference_decEq___boxed(lean_object* v_x_737_, lean_object* v_x_738_){
_start:
{
uint8_t v_res_739_; lean_object* v_r_740_; 
v_res_739_ = lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableEqReference_decEq(v_x_737_, v_x_738_);
lean_dec_ref(v_x_738_);
lean_dec_ref(v_x_737_);
v_r_740_ = lean_box(v_res_739_);
return v_r_740_;
}
}
LEAN_EXPORT uint8_t lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableEqReference(lean_object* v_x_741_, lean_object* v_x_742_){
_start:
{
uint8_t v___x_743_; 
v___x_743_ = lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableEqReference_decEq(v_x_741_, v_x_742_);
return v___x_743_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableEqReference___boxed(lean_object* v_x_744_, lean_object* v_x_745_){
_start:
{
uint8_t v_res_746_; lean_object* v_r_747_; 
v_res_746_ = lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableEqReference(v_x_744_, v_x_745_);
lean_dec_ref(v_x_745_);
lean_dec_ref(v_x_744_);
v_r_747_ = lean_box(v_res_746_);
return v_r_747_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_SourceScope_resolveRead(lean_object* v_scope_748_, lean_object* v_ref_749_){
_start:
{
lean_object* v_context_750_; lean_object* v_name_751_; uint8_t v_sort_752_; lean_object* v___x_753_; 
v_context_750_ = lean_ctor_get(v_scope_748_, 0);
v_name_751_ = lean_ctor_get(v_ref_749_, 0);
v_sort_752_ = lean_ctor_get_uint8(v_ref_749_, sizeof(void*)*1);
v___x_753_ = lp_llmlangLogosBinding_List_find_x3f___at___00LLMLang_SourceSyntax_DeclarationContext_lookupName_spec__0(v_name_751_, v_context_750_);
if (lean_obj_tag(v___x_753_) == 0)
{
lean_dec_ref(v_scope_748_);
return v___x_753_;
}
else
{
lean_object* v_val_754_; uint8_t v_sort_755_; lean_object* v___x_756_; lean_object* v___x_757_; lean_object* v___x_758_; lean_object* v___x_759_; uint8_t v___x_760_; 
v_val_754_ = lean_ctor_get(v___x_753_, 0);
v_sort_755_ = lean_ctor_get_uint8(v_val_754_, sizeof(void*)*2 + 1);
v___x_756_ = lean_box(v_sort_755_);
v___x_757_ = lean_obj_tag_nat(v___x_756_);
lean_dec(v___x_756_);
v___x_758_ = lean_box(v_sort_752_);
v___x_759_ = lean_obj_tag_nat(v___x_758_);
lean_dec(v___x_758_);
v___x_760_ = lean_nat_dec_eq(v___x_757_, v___x_759_);
if (v___x_760_ == 0)
{
lean_object* v___x_761_; 
lean_dec_ref_known(v___x_753_, 1);
lean_dec_ref(v_scope_748_);
v___x_761_ = lean_box(0);
return v___x_761_;
}
else
{
uint8_t v___x_762_; uint8_t v___x_763_; 
v___x_762_ = 0;
lean_inc(v_val_754_);
v___x_763_ = lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableAllows(v_scope_748_, v___x_762_, v_val_754_);
if (v___x_763_ == 0)
{
lean_object* v___x_764_; 
lean_dec_ref_known(v___x_753_, 1);
v___x_764_ = lean_box(0);
return v___x_764_;
}
else
{
return v___x_753_;
}
}
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_SourceScope_resolveRead___boxed(lean_object* v_scope_765_, lean_object* v_ref_766_){
_start:
{
lean_object* v_res_767_; 
v_res_767_ = lp_llmlangLogosBinding_LLMLang_SourceSyntax_SourceScope_resolveRead(v_scope_765_, v_ref_766_);
lean_dec_ref(v_ref_766_);
return v_res_767_;
}
}
lean_object* initialize_Init(uint8_t builtin);
lean_object* initialize_Init(uint8_t builtin);
lean_object* initialize_llmlangLogosBinding_SourceQuerySemantics(uint8_t builtin);
void lean_initialize_runtime_module();
static bool _G_initialized = false;
LEAN_EXPORT lean_object* initialize_llmlangLogosBinding_SourceSyntax(uint8_t builtin) {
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
res = initialize_llmlangLogosBinding_SourceQuerySemantics(builtin);
if (lean_io_result_is_error(res)) return res;
lean_dec_ref(res);
return lean_io_result_mk_ok(lean_box(0));
}
#ifdef __cplusplus
}
#endif
