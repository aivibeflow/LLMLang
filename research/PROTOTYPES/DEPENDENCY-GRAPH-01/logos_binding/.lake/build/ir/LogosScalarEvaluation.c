// Lean compiler output
// Module: LogosScalarEvaluation
// Imports: public import Init public meta import Init public import Cpc.SmtSyntax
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
uint8_t lean_nat_dec_eq(lean_object*, lean_object*);
uint8_t lp_Cpc_Smtm_instDecidableEqSmtType_decEq__1(lean_object*, lean_object*);
lean_object* lean_int_add(lean_object*, lean_object*);
lean_object* lean_int_sub(lean_object*, lean_object*);
lean_object* lean_int_neg(lean_object*);
lean_object* lean_int_mul(lean_object*, lean_object*);
uint8_t lean_int_dec_lt(lean_object*, lean_object*);
uint8_t lean_int_dec_le(lean_object*, lean_object*);
uint8_t lean_int_dec_eq(lean_object*, lean_object*);
lean_object* lean_nat_to_int(lean_object*);
lean_object* l_Repr_addAppParen(lean_object*, lean_object*);
lean_object* l_Int_repr(lean_object*);
uint8_t lean_nat_dec_le(lean_object*, lean_object*);
lean_object* l_Bool_repr___redArg(uint8_t);
lean_object* lean_obj_tag_nat(lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_Scalar_ctorIdx___impl(lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_Scalar_ctorIdx___impl___boxed(lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_Scalar_ctorElim___redArg(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_Scalar_ctorElim(lean_object*, lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_Scalar_ctorElim___boxed(lean_object*, lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_Scalar_int_elim___redArg(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_Scalar_int_elim(lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_Scalar_bool_elim___redArg(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_Scalar_bool_elim(lean_object*, lean_object*, lean_object*, lean_object*);
static const lean_string_object lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_instReprScalar_repr___closed__0_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 41, .m_capacity = 41, .m_length = 40, .m_data = "LLMLang.LogosScalarDenotation.Scalar.int"};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_instReprScalar_repr___closed__0 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_instReprScalar_repr___closed__0_value;
static const lean_ctor_object lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_instReprScalar_repr___closed__1_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 3}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_instReprScalar_repr___closed__0_value)}};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_instReprScalar_repr___closed__1 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_instReprScalar_repr___closed__1_value;
static const lean_ctor_object lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_instReprScalar_repr___closed__2_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*2 + 0, .m_other = 2, .m_tag = 5}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_instReprScalar_repr___closed__1_value),((lean_object*)(((size_t)(1) << 1) | 1))}};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_instReprScalar_repr___closed__2 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_instReprScalar_repr___closed__2_value;
static lean_once_cell_t lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_instReprScalar_repr___closed__3_once = LEAN_ONCE_CELL_INITIALIZER;
static lean_object* lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_instReprScalar_repr___closed__3;
static lean_once_cell_t lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_instReprScalar_repr___closed__4_once = LEAN_ONCE_CELL_INITIALIZER;
static lean_object* lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_instReprScalar_repr___closed__4;
static lean_once_cell_t lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_instReprScalar_repr___closed__5_once = LEAN_ONCE_CELL_INITIALIZER;
static lean_object* lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_instReprScalar_repr___closed__5;
static const lean_string_object lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_instReprScalar_repr___closed__6_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 42, .m_capacity = 42, .m_length = 41, .m_data = "LLMLang.LogosScalarDenotation.Scalar.bool"};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_instReprScalar_repr___closed__6 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_instReprScalar_repr___closed__6_value;
static const lean_ctor_object lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_instReprScalar_repr___closed__7_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 3}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_instReprScalar_repr___closed__6_value)}};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_instReprScalar_repr___closed__7 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_instReprScalar_repr___closed__7_value;
static const lean_ctor_object lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_instReprScalar_repr___closed__8_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*2 + 0, .m_other = 2, .m_tag = 5}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_instReprScalar_repr___closed__7_value),((lean_object*)(((size_t)(1) << 1) | 1))}};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_instReprScalar_repr___closed__8 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_instReprScalar_repr___closed__8_value;
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_instReprScalar_repr(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_instReprScalar_repr___boxed(lean_object*, lean_object*);
static const lean_closure_object lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_instReprScalar___closed__0_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_closure_object) + sizeof(void*)*0, .m_other = 0, .m_tag = 245}, .m_fun = (void*)lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_instReprScalar_repr___boxed, .m_arity = 2, .m_num_fixed = 0, .m_objs = {} };
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_instReprScalar___closed__0 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_instReprScalar___closed__0_value;
LEAN_EXPORT const lean_object* lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_instReprScalar = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_instReprScalar___closed__0_value;
LEAN_EXPORT uint8_t lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_instBEqScalar_beq(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_instBEqScalar_beq___boxed(lean_object*, lean_object*);
static const lean_closure_object lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_instBEqScalar___closed__0_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_closure_object) + sizeof(void*)*0, .m_other = 0, .m_tag = 245}, .m_fun = (void*)lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_instBEqScalar_beq___boxed, .m_arity = 2, .m_num_fixed = 0, .m_objs = {} };
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_instBEqScalar___closed__0 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_instBEqScalar___closed__0_value;
LEAN_EXPORT const lean_object* lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_instBEqScalar = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_instBEqScalar___closed__0_value;
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_Scalar_sort(lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_Scalar_sort___boxed(lean_object*);
static const lean_string_object lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_needInt___closed__0_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 17, .m_capacity = 17, .m_length = 16, .m_data = "integer expected"};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_needInt___closed__0 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_needInt___closed__0_value;
static const lean_ctor_object lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_needInt___closed__1_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 0}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_needInt___closed__0_value)}};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_needInt___closed__1 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_needInt___closed__1_value;
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_needInt(lean_object*);
static const lean_string_object lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_needBool___closed__0_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 17, .m_capacity = 17, .m_length = 16, .m_data = "Boolean expected"};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_needBool___closed__0 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_needBool___closed__0_value;
static const lean_ctor_object lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_needBool___closed__1_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 0}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_needBool___closed__0_value)}};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_needBool___closed__1 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_needBool___closed__1_value;
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_needBool(lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_needBool___boxed(lean_object*);
LEAN_EXPORT uint8_t lp_llmlangLogosBinding_List_beq___at___00LLMLang_LogosScalarDenotation_evalSmt_spec__0(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_beq___at___00LLMLang_LogosScalarDenotation_evalSmt_spec__0___boxed(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_find_x3f___at___00LLMLang_LogosScalarDenotation_evalSmt_spec__1(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_find_x3f___at___00LLMLang_LogosScalarDenotation_evalSmt_spec__1___boxed(lean_object*, lean_object*);
static const lean_string_object lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_evalSmt___closed__0_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 24, .m_capacity = 24, .m_length = 23, .m_data = "wrong SMT constant sort"};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_evalSmt___closed__0 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_evalSmt___closed__0_value;
static const lean_ctor_object lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_evalSmt___closed__1_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 0}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_evalSmt___closed__0_value)}};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_evalSmt___closed__1 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_evalSmt___closed__1_value;
static const lean_string_object lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_evalSmt___closed__2_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 21, .m_capacity = 21, .m_length = 20, .m_data = "unbound SMT constant"};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_evalSmt___closed__2 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_evalSmt___closed__2_value;
static const lean_ctor_object lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_evalSmt___closed__3_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 0}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_evalSmt___closed__2_value)}};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_evalSmt___closed__3 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_evalSmt___closed__3_value;
static const lean_string_object lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_evalSmt___closed__4_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 15, .m_capacity = 15, .m_length = 14, .m_data = "mixed equality"};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_evalSmt___closed__4 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_evalSmt___closed__4_value;
static const lean_ctor_object lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_evalSmt___closed__5_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 0}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_evalSmt___closed__4_value)}};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_evalSmt___closed__5 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_evalSmt___closed__5_value;
static const lean_string_object lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_evalSmt___closed__6_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 23, .m_capacity = 23, .m_length = 22, .m_data = "mixed conditional arms"};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_evalSmt___closed__6 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_evalSmt___closed__6_value;
static const lean_ctor_object lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_evalSmt___closed__7_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 0}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_evalSmt___closed__6_value)}};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_evalSmt___closed__7 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_evalSmt___closed__7_value;
static const lean_string_object lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_evalSmt___closed__8_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 39, .m_capacity = 39, .m_length = 38, .m_data = "unsupported translated SMT constructor"};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_evalSmt___closed__8 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_evalSmt___closed__8_value;
static const lean_ctor_object lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_evalSmt___closed__9_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 0}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_evalSmt___closed__8_value)}};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_evalSmt___closed__9 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_evalSmt___closed__9_value;
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_evalSmt(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_evalSmt___boxed(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_Scalar_ctorIdx___impl(lean_object* v_x_1_){
_start:
{
lean_object* v___x_2_; 
v___x_2_ = lean_obj_tag_nat(v_x_1_);
return v___x_2_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_Scalar_ctorIdx___impl___boxed(lean_object* v_x_3_){
_start:
{
lean_object* v_res_4_; 
v_res_4_ = lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_Scalar_ctorIdx___impl(v_x_3_);
lean_dec_ref(v_x_3_);
return v_res_4_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_Scalar_ctorElim___redArg(lean_object* v_t_5_, lean_object* v_k_6_){
_start:
{
if (lean_obj_tag(v_t_5_) == 0)
{
lean_object* v_value_7_; lean_object* v___x_8_; 
v_value_7_ = lean_ctor_get(v_t_5_, 0);
lean_inc(v_value_7_);
lean_dec_ref_known(v_t_5_, 1);
v___x_8_ = lean_apply_1(v_k_6_, v_value_7_);
return v___x_8_;
}
else
{
uint8_t v_value_9_; lean_object* v___x_10_; lean_object* v___x_11_; 
v_value_9_ = lean_ctor_get_uint8(v_t_5_, 0);
lean_dec_ref_known(v_t_5_, 0);
v___x_10_ = lean_box(v_value_9_);
v___x_11_ = lean_apply_1(v_k_6_, v___x_10_);
return v___x_11_;
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_Scalar_ctorElim(lean_object* v_motive_12_, lean_object* v_ctorIdx_13_, lean_object* v_t_14_, lean_object* v_h_15_, lean_object* v_k_16_){
_start:
{
lean_object* v___x_17_; 
v___x_17_ = lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_Scalar_ctorElim___redArg(v_t_14_, v_k_16_);
return v___x_17_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_Scalar_ctorElim___boxed(lean_object* v_motive_18_, lean_object* v_ctorIdx_19_, lean_object* v_t_20_, lean_object* v_h_21_, lean_object* v_k_22_){
_start:
{
lean_object* v_res_23_; 
v_res_23_ = lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_Scalar_ctorElim(v_motive_18_, v_ctorIdx_19_, v_t_20_, v_h_21_, v_k_22_);
lean_dec(v_ctorIdx_19_);
return v_res_23_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_Scalar_int_elim___redArg(lean_object* v_t_24_, lean_object* v_int_25_){
_start:
{
lean_object* v___x_26_; 
v___x_26_ = lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_Scalar_ctorElim___redArg(v_t_24_, v_int_25_);
return v___x_26_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_Scalar_int_elim(lean_object* v_motive_27_, lean_object* v_t_28_, lean_object* v_h_29_, lean_object* v_int_30_){
_start:
{
lean_object* v___x_31_; 
v___x_31_ = lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_Scalar_ctorElim___redArg(v_t_28_, v_int_30_);
return v___x_31_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_Scalar_bool_elim___redArg(lean_object* v_t_32_, lean_object* v_bool_33_){
_start:
{
lean_object* v___x_34_; 
v___x_34_ = lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_Scalar_ctorElim___redArg(v_t_32_, v_bool_33_);
return v___x_34_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_Scalar_bool_elim(lean_object* v_motive_35_, lean_object* v_t_36_, lean_object* v_h_37_, lean_object* v_bool_38_){
_start:
{
lean_object* v___x_39_; 
v___x_39_ = lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_Scalar_ctorElim___redArg(v_t_36_, v_bool_38_);
return v___x_39_;
}
}
static lean_object* _init_lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_instReprScalar_repr___closed__3(void){
_start:
{
lean_object* v___x_46_; lean_object* v___x_47_; 
v___x_46_ = lean_unsigned_to_nat(0u);
v___x_47_ = lean_nat_to_int(v___x_46_);
return v___x_47_;
}
}
static lean_object* _init_lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_instReprScalar_repr___closed__4(void){
_start:
{
lean_object* v___x_48_; lean_object* v___x_49_; 
v___x_48_ = lean_unsigned_to_nat(2u);
v___x_49_ = lean_nat_to_int(v___x_48_);
return v___x_49_;
}
}
static lean_object* _init_lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_instReprScalar_repr___closed__5(void){
_start:
{
lean_object* v___x_50_; lean_object* v___x_51_; 
v___x_50_ = lean_unsigned_to_nat(1u);
v___x_51_ = lean_nat_to_int(v___x_50_);
return v___x_51_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_instReprScalar_repr(lean_object* v_x_58_, lean_object* v_prec_59_){
_start:
{
lean_object* v___y_61_; lean_object* v___y_62_; lean_object* v___y_63_; 
if (lean_obj_tag(v_x_58_) == 0)
{
lean_object* v_value_69_; lean_object* v___x_71_; uint8_t v_isShared_72_; uint8_t v_isSharedCheck_92_; 
v_value_69_ = lean_ctor_get(v_x_58_, 0);
v_isSharedCheck_92_ = !lean_is_exclusive(v_x_58_);
if (v_isSharedCheck_92_ == 0)
{
v___x_71_ = v_x_58_;
v_isShared_72_ = v_isSharedCheck_92_;
goto v_resetjp_70_;
}
else
{
lean_inc(v_value_69_);
lean_dec(v_x_58_);
v___x_71_ = lean_box(0);
v_isShared_72_ = v_isSharedCheck_92_;
goto v_resetjp_70_;
}
v_resetjp_70_:
{
lean_object* v___y_74_; lean_object* v___x_88_; uint8_t v___x_89_; 
v___x_88_ = lean_unsigned_to_nat(1024u);
v___x_89_ = lean_nat_dec_le(v___x_88_, v_prec_59_);
if (v___x_89_ == 0)
{
lean_object* v___x_90_; 
v___x_90_ = lean_obj_once(&lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_instReprScalar_repr___closed__4, &lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_instReprScalar_repr___closed__4_once, _init_lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_instReprScalar_repr___closed__4);
v___y_74_ = v___x_90_;
goto v___jp_73_;
}
else
{
lean_object* v___x_91_; 
v___x_91_ = lean_obj_once(&lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_instReprScalar_repr___closed__5, &lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_instReprScalar_repr___closed__5_once, _init_lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_instReprScalar_repr___closed__5);
v___y_74_ = v___x_91_;
goto v___jp_73_;
}
v___jp_73_:
{
lean_object* v___x_75_; lean_object* v___x_76_; uint8_t v___x_77_; 
v___x_75_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_instReprScalar_repr___closed__2));
v___x_76_ = lean_obj_once(&lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_instReprScalar_repr___closed__3, &lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_instReprScalar_repr___closed__3_once, _init_lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_instReprScalar_repr___closed__3);
v___x_77_ = lean_int_dec_lt(v_value_69_, v___x_76_);
if (v___x_77_ == 0)
{
lean_object* v___x_78_; lean_object* v___x_80_; 
v___x_78_ = l_Int_repr(v_value_69_);
lean_dec(v_value_69_);
if (v_isShared_72_ == 0)
{
lean_ctor_set_tag(v___x_71_, 3);
lean_ctor_set(v___x_71_, 0, v___x_78_);
v___x_80_ = v___x_71_;
goto v_reusejp_79_;
}
else
{
lean_object* v_reuseFailAlloc_81_; 
v_reuseFailAlloc_81_ = lean_alloc_ctor(3, 1, 0);
lean_ctor_set(v_reuseFailAlloc_81_, 0, v___x_78_);
v___x_80_ = v_reuseFailAlloc_81_;
goto v_reusejp_79_;
}
v_reusejp_79_:
{
v___y_61_ = v___y_74_;
v___y_62_ = v___x_75_;
v___y_63_ = v___x_80_;
goto v___jp_60_;
}
}
else
{
lean_object* v___x_82_; lean_object* v___x_83_; lean_object* v___x_85_; 
v___x_82_ = lean_unsigned_to_nat(1024u);
v___x_83_ = l_Int_repr(v_value_69_);
lean_dec(v_value_69_);
if (v_isShared_72_ == 0)
{
lean_ctor_set_tag(v___x_71_, 3);
lean_ctor_set(v___x_71_, 0, v___x_83_);
v___x_85_ = v___x_71_;
goto v_reusejp_84_;
}
else
{
lean_object* v_reuseFailAlloc_87_; 
v_reuseFailAlloc_87_ = lean_alloc_ctor(3, 1, 0);
lean_ctor_set(v_reuseFailAlloc_87_, 0, v___x_83_);
v___x_85_ = v_reuseFailAlloc_87_;
goto v_reusejp_84_;
}
v_reusejp_84_:
{
lean_object* v___x_86_; 
v___x_86_ = l_Repr_addAppParen(v___x_85_, v___x_82_);
v___y_61_ = v___y_74_;
v___y_62_ = v___x_75_;
v___y_63_ = v___x_86_;
goto v___jp_60_;
}
}
}
}
}
else
{
uint8_t v_value_93_; lean_object* v___y_95_; lean_object* v___x_103_; uint8_t v___x_104_; 
v_value_93_ = lean_ctor_get_uint8(v_x_58_, 0);
lean_dec_ref_known(v_x_58_, 0);
v___x_103_ = lean_unsigned_to_nat(1024u);
v___x_104_ = lean_nat_dec_le(v___x_103_, v_prec_59_);
if (v___x_104_ == 0)
{
lean_object* v___x_105_; 
v___x_105_ = lean_obj_once(&lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_instReprScalar_repr___closed__4, &lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_instReprScalar_repr___closed__4_once, _init_lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_instReprScalar_repr___closed__4);
v___y_95_ = v___x_105_;
goto v___jp_94_;
}
else
{
lean_object* v___x_106_; 
v___x_106_ = lean_obj_once(&lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_instReprScalar_repr___closed__5, &lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_instReprScalar_repr___closed__5_once, _init_lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_instReprScalar_repr___closed__5);
v___y_95_ = v___x_106_;
goto v___jp_94_;
}
v___jp_94_:
{
lean_object* v___x_96_; lean_object* v___x_97_; lean_object* v___x_98_; lean_object* v___x_99_; uint8_t v___x_100_; lean_object* v___x_101_; lean_object* v___x_102_; 
v___x_96_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_instReprScalar_repr___closed__8));
v___x_97_ = l_Bool_repr___redArg(v_value_93_);
v___x_98_ = lean_alloc_ctor(5, 2, 0);
lean_ctor_set(v___x_98_, 0, v___x_96_);
lean_ctor_set(v___x_98_, 1, v___x_97_);
lean_inc(v___y_95_);
v___x_99_ = lean_alloc_ctor(4, 2, 0);
lean_ctor_set(v___x_99_, 0, v___y_95_);
lean_ctor_set(v___x_99_, 1, v___x_98_);
v___x_100_ = 0;
v___x_101_ = lean_alloc_ctor(6, 1, 1);
lean_ctor_set(v___x_101_, 0, v___x_99_);
lean_ctor_set_uint8(v___x_101_, sizeof(void*)*1, v___x_100_);
v___x_102_ = l_Repr_addAppParen(v___x_101_, v_prec_59_);
return v___x_102_;
}
}
v___jp_60_:
{
lean_object* v___x_64_; lean_object* v___x_65_; uint8_t v___x_66_; lean_object* v___x_67_; lean_object* v___x_68_; 
lean_inc(v___y_62_);
v___x_64_ = lean_alloc_ctor(5, 2, 0);
lean_ctor_set(v___x_64_, 0, v___y_62_);
lean_ctor_set(v___x_64_, 1, v___y_63_);
lean_inc(v___y_61_);
v___x_65_ = lean_alloc_ctor(4, 2, 0);
lean_ctor_set(v___x_65_, 0, v___y_61_);
lean_ctor_set(v___x_65_, 1, v___x_64_);
v___x_66_ = 0;
v___x_67_ = lean_alloc_ctor(6, 1, 1);
lean_ctor_set(v___x_67_, 0, v___x_65_);
lean_ctor_set_uint8(v___x_67_, sizeof(void*)*1, v___x_66_);
v___x_68_ = l_Repr_addAppParen(v___x_67_, v_prec_59_);
return v___x_68_;
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_instReprScalar_repr___boxed(lean_object* v_x_107_, lean_object* v_prec_108_){
_start:
{
lean_object* v_res_109_; 
v_res_109_ = lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_instReprScalar_repr(v_x_107_, v_prec_108_);
lean_dec(v_prec_108_);
return v_res_109_;
}
}
LEAN_EXPORT uint8_t lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_instBEqScalar_beq(lean_object* v_x_112_, lean_object* v_x_113_){
_start:
{
if (lean_obj_tag(v_x_112_) == 0)
{
if (lean_obj_tag(v_x_113_) == 0)
{
lean_object* v_value_114_; lean_object* v_value_115_; uint8_t v___x_116_; 
v_value_114_ = lean_ctor_get(v_x_112_, 0);
v_value_115_ = lean_ctor_get(v_x_113_, 0);
v___x_116_ = lean_int_dec_eq(v_value_114_, v_value_115_);
return v___x_116_;
}
else
{
uint8_t v___x_117_; 
v___x_117_ = 0;
return v___x_117_;
}
}
else
{
if (lean_obj_tag(v_x_113_) == 1)
{
uint8_t v_value_118_; 
v_value_118_ = lean_ctor_get_uint8(v_x_113_, 0);
if (v_value_118_ == 0)
{
uint8_t v_value_119_; 
v_value_119_ = lean_ctor_get_uint8(v_x_112_, 0);
if (v_value_119_ == 0)
{
uint8_t v___x_120_; 
v___x_120_ = 1;
return v___x_120_;
}
else
{
return v_value_118_;
}
}
else
{
uint8_t v_value_121_; 
v_value_121_ = lean_ctor_get_uint8(v_x_112_, 0);
return v_value_121_;
}
}
else
{
uint8_t v___x_122_; 
v___x_122_ = 0;
return v___x_122_;
}
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_instBEqScalar_beq___boxed(lean_object* v_x_123_, lean_object* v_x_124_){
_start:
{
uint8_t v_res_125_; lean_object* v_r_126_; 
v_res_125_ = lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_instBEqScalar_beq(v_x_123_, v_x_124_);
lean_dec_ref(v_x_124_);
lean_dec_ref(v_x_123_);
v_r_126_ = lean_box(v_res_125_);
return v_r_126_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_Scalar_sort(lean_object* v_x_129_){
_start:
{
if (lean_obj_tag(v_x_129_) == 0)
{
lean_object* v___x_130_; 
v___x_130_ = lean_box(2);
return v___x_130_;
}
else
{
lean_object* v___x_131_; 
v___x_131_ = lean_box(1);
return v___x_131_;
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_Scalar_sort___boxed(lean_object* v_x_132_){
_start:
{
lean_object* v_res_133_; 
v_res_133_ = lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_Scalar_sort(v_x_132_);
lean_dec_ref(v_x_132_);
return v_res_133_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_needInt(lean_object* v_x_137_){
_start:
{
if (lean_obj_tag(v_x_137_) == 0)
{
lean_object* v_value_138_; lean_object* v___x_140_; uint8_t v_isShared_141_; uint8_t v_isSharedCheck_145_; 
v_value_138_ = lean_ctor_get(v_x_137_, 0);
v_isSharedCheck_145_ = !lean_is_exclusive(v_x_137_);
if (v_isSharedCheck_145_ == 0)
{
v___x_140_ = v_x_137_;
v_isShared_141_ = v_isSharedCheck_145_;
goto v_resetjp_139_;
}
else
{
lean_inc(v_value_138_);
lean_dec(v_x_137_);
v___x_140_ = lean_box(0);
v_isShared_141_ = v_isSharedCheck_145_;
goto v_resetjp_139_;
}
v_resetjp_139_:
{
lean_object* v___x_143_; 
if (v_isShared_141_ == 0)
{
lean_ctor_set_tag(v___x_140_, 1);
v___x_143_ = v___x_140_;
goto v_reusejp_142_;
}
else
{
lean_object* v_reuseFailAlloc_144_; 
v_reuseFailAlloc_144_ = lean_alloc_ctor(1, 1, 0);
lean_ctor_set(v_reuseFailAlloc_144_, 0, v_value_138_);
v___x_143_ = v_reuseFailAlloc_144_;
goto v_reusejp_142_;
}
v_reusejp_142_:
{
return v___x_143_;
}
}
}
else
{
lean_object* v___x_146_; 
lean_dec_ref(v_x_137_);
v___x_146_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_needInt___closed__1));
return v___x_146_;
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_needBool(lean_object* v_x_150_){
_start:
{
if (lean_obj_tag(v_x_150_) == 1)
{
uint8_t v_value_151_; lean_object* v___x_152_; lean_object* v___x_153_; 
v_value_151_ = lean_ctor_get_uint8(v_x_150_, 0);
v___x_152_ = lean_box(v_value_151_);
v___x_153_ = lean_alloc_ctor(1, 1, 0);
lean_ctor_set(v___x_153_, 0, v___x_152_);
return v___x_153_;
}
else
{
lean_object* v___x_154_; 
v___x_154_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_needBool___closed__1));
return v___x_154_;
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_needBool___boxed(lean_object* v_x_155_){
_start:
{
lean_object* v_res_156_; 
v_res_156_ = lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_needBool(v_x_155_);
lean_dec_ref(v_x_155_);
return v_res_156_;
}
}
LEAN_EXPORT uint8_t lp_llmlangLogosBinding_List_beq___at___00LLMLang_LogosScalarDenotation_evalSmt_spec__0(lean_object* v_x_157_, lean_object* v_x_158_){
_start:
{
if (lean_obj_tag(v_x_157_) == 0)
{
if (lean_obj_tag(v_x_158_) == 0)
{
uint8_t v___x_159_; 
v___x_159_ = 1;
return v___x_159_;
}
else
{
uint8_t v___x_160_; 
v___x_160_ = 0;
return v___x_160_;
}
}
else
{
if (lean_obj_tag(v_x_158_) == 0)
{
uint8_t v___x_161_; 
v___x_161_ = 0;
return v___x_161_;
}
else
{
lean_object* v_head_162_; lean_object* v_tail_163_; lean_object* v_head_164_; lean_object* v_tail_165_; uint8_t v___x_166_; 
v_head_162_ = lean_ctor_get(v_x_157_, 0);
v_tail_163_ = lean_ctor_get(v_x_157_, 1);
v_head_164_ = lean_ctor_get(v_x_158_, 0);
v_tail_165_ = lean_ctor_get(v_x_158_, 1);
v___x_166_ = lean_nat_dec_eq(v_head_162_, v_head_164_);
if (v___x_166_ == 0)
{
return v___x_166_;
}
else
{
v_x_157_ = v_tail_163_;
v_x_158_ = v_tail_165_;
goto _start;
}
}
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_beq___at___00LLMLang_LogosScalarDenotation_evalSmt_spec__0___boxed(lean_object* v_x_168_, lean_object* v_x_169_){
_start:
{
uint8_t v_res_170_; lean_object* v_r_171_; 
v_res_170_ = lp_llmlangLogosBinding_List_beq___at___00LLMLang_LogosScalarDenotation_evalSmt_spec__0(v_x_168_, v_x_169_);
lean_dec(v_x_169_);
lean_dec(v_x_168_);
v_r_171_ = lean_box(v_res_170_);
return v_r_171_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_find_x3f___at___00LLMLang_LogosScalarDenotation_evalSmt_spec__1(lean_object* v_a_172_, lean_object* v_x_173_){
_start:
{
if (lean_obj_tag(v_x_173_) == 0)
{
lean_object* v___x_174_; 
v___x_174_ = lean_box(0);
return v___x_174_;
}
else
{
lean_object* v_head_175_; lean_object* v_tail_176_; lean_object* v_fst_177_; uint8_t v___x_178_; 
v_head_175_ = lean_ctor_get(v_x_173_, 0);
v_tail_176_ = lean_ctor_get(v_x_173_, 1);
v_fst_177_ = lean_ctor_get(v_head_175_, 0);
v___x_178_ = lp_llmlangLogosBinding_List_beq___at___00LLMLang_LogosScalarDenotation_evalSmt_spec__0(v_fst_177_, v_a_172_);
if (v___x_178_ == 0)
{
v_x_173_ = v_tail_176_;
goto _start;
}
else
{
lean_object* v___x_180_; 
lean_inc(v_head_175_);
v___x_180_ = lean_alloc_ctor(1, 1, 0);
lean_ctor_set(v___x_180_, 0, v_head_175_);
return v___x_180_;
}
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_find_x3f___at___00LLMLang_LogosScalarDenotation_evalSmt_spec__1___boxed(lean_object* v_a_181_, lean_object* v_x_182_){
_start:
{
lean_object* v_res_183_; 
v_res_183_ = lp_llmlangLogosBinding_List_find_x3f___at___00LLMLang_LogosScalarDenotation_evalSmt_spec__1(v_a_181_, v_x_182_);
lean_dec(v_x_182_);
lean_dec(v_a_181_);
return v_res_183_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_evalSmt(lean_object* v_env_199_, lean_object* v_x_200_){
_start:
{
uint8_t v___y_202_; uint8_t v___y_206_; uint8_t v___y_210_; 
switch(lean_obj_tag(v_x_200_))
{
case 2:
{
lean_object* v_a_213_; lean_object* v___x_215_; uint8_t v_isShared_216_; uint8_t v_isSharedCheck_221_; 
v_a_213_ = lean_ctor_get(v_x_200_, 0);
v_isSharedCheck_221_ = !lean_is_exclusive(v_x_200_);
if (v_isSharedCheck_221_ == 0)
{
v___x_215_ = v_x_200_;
v_isShared_216_ = v_isSharedCheck_221_;
goto v_resetjp_214_;
}
else
{
lean_inc(v_a_213_);
lean_dec(v_x_200_);
v___x_215_ = lean_box(0);
v_isShared_216_ = v_isSharedCheck_221_;
goto v_resetjp_214_;
}
v_resetjp_214_:
{
lean_object* v___x_218_; 
if (v_isShared_216_ == 0)
{
lean_ctor_set_tag(v___x_215_, 0);
v___x_218_ = v___x_215_;
goto v_reusejp_217_;
}
else
{
lean_object* v_reuseFailAlloc_220_; 
v_reuseFailAlloc_220_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v_reuseFailAlloc_220_, 0, v_a_213_);
v___x_218_ = v_reuseFailAlloc_220_;
goto v_reusejp_217_;
}
v_reusejp_217_:
{
lean_object* v___x_219_; 
v___x_219_ = lean_alloc_ctor(1, 1, 0);
lean_ctor_set(v___x_219_, 0, v___x_218_);
return v___x_219_;
}
}
}
case 1:
{
uint8_t v_a_222_; lean_object* v___x_224_; uint8_t v_isShared_225_; uint8_t v_isSharedCheck_230_; 
v_a_222_ = lean_ctor_get_uint8(v_x_200_, 0);
v_isSharedCheck_230_ = !lean_is_exclusive(v_x_200_);
if (v_isSharedCheck_230_ == 0)
{
v___x_224_ = v_x_200_;
v_isShared_225_ = v_isSharedCheck_230_;
goto v_resetjp_223_;
}
else
{
lean_dec(v_x_200_);
v___x_224_ = lean_box(0);
v_isShared_225_ = v_isSharedCheck_230_;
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
lean_object* v_reuseFailAlloc_229_; 
v_reuseFailAlloc_229_ = lean_alloc_ctor(1, 0, 1);
lean_ctor_set_uint8(v_reuseFailAlloc_229_, 0, v_a_222_);
v___x_227_ = v_reuseFailAlloc_229_;
goto v_reusejp_226_;
}
v_reusejp_226_:
{
lean_object* v___x_228_; 
v___x_228_ = lean_alloc_ctor(1, 1, 0);
lean_ctor_set(v___x_228_, 0, v___x_227_);
return v___x_228_;
}
}
}
case 11:
{
lean_object* v_a_231_; lean_object* v_a_232_; lean_object* v___x_233_; 
v_a_231_ = lean_ctor_get(v_x_200_, 0);
lean_inc(v_a_231_);
v_a_232_ = lean_ctor_get(v_x_200_, 1);
lean_inc(v_a_232_);
lean_dec_ref_known(v_x_200_, 2);
v___x_233_ = lp_llmlangLogosBinding_List_find_x3f___at___00LLMLang_LogosScalarDenotation_evalSmt_spec__1(v_a_231_, v_env_199_);
lean_dec(v_a_231_);
if (lean_obj_tag(v___x_233_) == 1)
{
lean_object* v_val_234_; lean_object* v___x_236_; uint8_t v_isShared_237_; uint8_t v_isSharedCheck_245_; 
v_val_234_ = lean_ctor_get(v___x_233_, 0);
v_isSharedCheck_245_ = !lean_is_exclusive(v___x_233_);
if (v_isSharedCheck_245_ == 0)
{
v___x_236_ = v___x_233_;
v_isShared_237_ = v_isSharedCheck_245_;
goto v_resetjp_235_;
}
else
{
lean_inc(v_val_234_);
lean_dec(v___x_233_);
v___x_236_ = lean_box(0);
v_isShared_237_ = v_isSharedCheck_245_;
goto v_resetjp_235_;
}
v_resetjp_235_:
{
lean_object* v_snd_238_; lean_object* v___x_239_; uint8_t v___x_240_; 
v_snd_238_ = lean_ctor_get(v_val_234_, 1);
lean_inc(v_snd_238_);
lean_dec(v_val_234_);
v___x_239_ = lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_Scalar_sort(v_snd_238_);
v___x_240_ = lp_Cpc_Smtm_instDecidableEqSmtType_decEq__1(v___x_239_, v_a_232_);
if (v___x_240_ == 0)
{
lean_object* v___x_241_; 
lean_dec(v_snd_238_);
lean_del_object(v___x_236_);
v___x_241_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_evalSmt___closed__1));
return v___x_241_;
}
else
{
lean_object* v___x_243_; 
if (v_isShared_237_ == 0)
{
lean_ctor_set(v___x_236_, 0, v_snd_238_);
v___x_243_ = v___x_236_;
goto v_reusejp_242_;
}
else
{
lean_object* v_reuseFailAlloc_244_; 
v_reuseFailAlloc_244_ = lean_alloc_ctor(1, 1, 0);
lean_ctor_set(v_reuseFailAlloc_244_, 0, v_snd_238_);
v___x_243_ = v_reuseFailAlloc_244_;
goto v_reusejp_242_;
}
v_reusejp_242_:
{
return v___x_243_;
}
}
}
}
else
{
lean_object* v___x_246_; 
lean_dec(v___x_233_);
lean_dec(v_a_232_);
v___x_246_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_evalSmt___closed__3));
return v___x_246_;
}
}
case 20:
{
lean_object* v_a_247_; lean_object* v_a_248_; lean_object* v___x_249_; 
v_a_247_ = lean_ctor_get(v_x_200_, 0);
lean_inc(v_a_247_);
v_a_248_ = lean_ctor_get(v_x_200_, 1);
lean_inc(v_a_248_);
lean_dec_ref_known(v_x_200_, 2);
v___x_249_ = lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_evalSmt(v_env_199_, v_a_247_);
if (lean_obj_tag(v___x_249_) == 0)
{
lean_dec(v_a_248_);
return v___x_249_;
}
else
{
lean_object* v_a_250_; lean_object* v___x_251_; 
v_a_250_ = lean_ctor_get(v___x_249_, 0);
lean_inc(v_a_250_);
lean_dec_ref_known(v___x_249_, 1);
v___x_251_ = lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_needInt(v_a_250_);
if (lean_obj_tag(v___x_251_) == 0)
{
lean_object* v_a_252_; lean_object* v___x_254_; uint8_t v_isShared_255_; uint8_t v_isSharedCheck_259_; 
lean_dec(v_a_248_);
v_a_252_ = lean_ctor_get(v___x_251_, 0);
v_isSharedCheck_259_ = !lean_is_exclusive(v___x_251_);
if (v_isSharedCheck_259_ == 0)
{
v___x_254_ = v___x_251_;
v_isShared_255_ = v_isSharedCheck_259_;
goto v_resetjp_253_;
}
else
{
lean_inc(v_a_252_);
lean_dec(v___x_251_);
v___x_254_ = lean_box(0);
v_isShared_255_ = v_isSharedCheck_259_;
goto v_resetjp_253_;
}
v_resetjp_253_:
{
lean_object* v___x_257_; 
if (v_isShared_255_ == 0)
{
v___x_257_ = v___x_254_;
goto v_reusejp_256_;
}
else
{
lean_object* v_reuseFailAlloc_258_; 
v_reuseFailAlloc_258_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v_reuseFailAlloc_258_, 0, v_a_252_);
v___x_257_ = v_reuseFailAlloc_258_;
goto v_reusejp_256_;
}
v_reusejp_256_:
{
return v___x_257_;
}
}
}
else
{
lean_object* v_a_260_; lean_object* v___x_261_; 
v_a_260_ = lean_ctor_get(v___x_251_, 0);
lean_inc(v_a_260_);
lean_dec_ref_known(v___x_251_, 1);
v___x_261_ = lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_evalSmt(v_env_199_, v_a_248_);
if (lean_obj_tag(v___x_261_) == 0)
{
lean_dec(v_a_260_);
return v___x_261_;
}
else
{
lean_object* v_a_262_; lean_object* v___x_264_; uint8_t v_isShared_265_; uint8_t v_isSharedCheck_287_; 
v_a_262_ = lean_ctor_get(v___x_261_, 0);
v_isSharedCheck_287_ = !lean_is_exclusive(v___x_261_);
if (v_isSharedCheck_287_ == 0)
{
v___x_264_ = v___x_261_;
v_isShared_265_ = v_isSharedCheck_287_;
goto v_resetjp_263_;
}
else
{
lean_inc(v_a_262_);
lean_dec(v___x_261_);
v___x_264_ = lean_box(0);
v_isShared_265_ = v_isSharedCheck_287_;
goto v_resetjp_263_;
}
v_resetjp_263_:
{
lean_object* v___x_266_; 
v___x_266_ = lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_needInt(v_a_262_);
if (lean_obj_tag(v___x_266_) == 0)
{
lean_object* v_a_267_; lean_object* v___x_269_; uint8_t v_isShared_270_; uint8_t v_isSharedCheck_274_; 
lean_del_object(v___x_264_);
lean_dec(v_a_260_);
v_a_267_ = lean_ctor_get(v___x_266_, 0);
v_isSharedCheck_274_ = !lean_is_exclusive(v___x_266_);
if (v_isSharedCheck_274_ == 0)
{
v___x_269_ = v___x_266_;
v_isShared_270_ = v_isSharedCheck_274_;
goto v_resetjp_268_;
}
else
{
lean_inc(v_a_267_);
lean_dec(v___x_266_);
v___x_269_ = lean_box(0);
v_isShared_270_ = v_isSharedCheck_274_;
goto v_resetjp_268_;
}
v_resetjp_268_:
{
lean_object* v___x_272_; 
if (v_isShared_270_ == 0)
{
v___x_272_ = v___x_269_;
goto v_reusejp_271_;
}
else
{
lean_object* v_reuseFailAlloc_273_; 
v_reuseFailAlloc_273_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v_reuseFailAlloc_273_, 0, v_a_267_);
v___x_272_ = v_reuseFailAlloc_273_;
goto v_reusejp_271_;
}
v_reusejp_271_:
{
return v___x_272_;
}
}
}
else
{
lean_object* v_a_275_; lean_object* v___x_277_; uint8_t v_isShared_278_; uint8_t v_isSharedCheck_286_; 
v_a_275_ = lean_ctor_get(v___x_266_, 0);
v_isSharedCheck_286_ = !lean_is_exclusive(v___x_266_);
if (v_isSharedCheck_286_ == 0)
{
v___x_277_ = v___x_266_;
v_isShared_278_ = v_isSharedCheck_286_;
goto v_resetjp_276_;
}
else
{
lean_inc(v_a_275_);
lean_dec(v___x_266_);
v___x_277_ = lean_box(0);
v_isShared_278_ = v_isSharedCheck_286_;
goto v_resetjp_276_;
}
v_resetjp_276_:
{
lean_object* v___x_279_; lean_object* v___x_281_; 
v___x_279_ = lean_int_add(v_a_260_, v_a_275_);
lean_dec(v_a_275_);
lean_dec(v_a_260_);
if (v_isShared_265_ == 0)
{
lean_ctor_set_tag(v___x_264_, 0);
lean_ctor_set(v___x_264_, 0, v___x_279_);
v___x_281_ = v___x_264_;
goto v_reusejp_280_;
}
else
{
lean_object* v_reuseFailAlloc_285_; 
v_reuseFailAlloc_285_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v_reuseFailAlloc_285_, 0, v___x_279_);
v___x_281_ = v_reuseFailAlloc_285_;
goto v_reusejp_280_;
}
v_reusejp_280_:
{
lean_object* v___x_283_; 
if (v_isShared_278_ == 0)
{
lean_ctor_set(v___x_277_, 0, v___x_281_);
v___x_283_ = v___x_277_;
goto v_reusejp_282_;
}
else
{
lean_object* v_reuseFailAlloc_284_; 
v_reuseFailAlloc_284_ = lean_alloc_ctor(1, 1, 0);
lean_ctor_set(v_reuseFailAlloc_284_, 0, v___x_281_);
v___x_283_ = v_reuseFailAlloc_284_;
goto v_reusejp_282_;
}
v_reusejp_282_:
{
return v___x_283_;
}
}
}
}
}
}
}
}
}
case 21:
{
lean_object* v_a_288_; lean_object* v_a_289_; lean_object* v___x_290_; 
v_a_288_ = lean_ctor_get(v_x_200_, 0);
lean_inc(v_a_288_);
v_a_289_ = lean_ctor_get(v_x_200_, 1);
lean_inc(v_a_289_);
lean_dec_ref_known(v_x_200_, 2);
v___x_290_ = lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_evalSmt(v_env_199_, v_a_288_);
if (lean_obj_tag(v___x_290_) == 0)
{
lean_dec(v_a_289_);
return v___x_290_;
}
else
{
lean_object* v_a_291_; lean_object* v___x_292_; 
v_a_291_ = lean_ctor_get(v___x_290_, 0);
lean_inc(v_a_291_);
lean_dec_ref_known(v___x_290_, 1);
v___x_292_ = lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_needInt(v_a_291_);
if (lean_obj_tag(v___x_292_) == 0)
{
lean_object* v_a_293_; lean_object* v___x_295_; uint8_t v_isShared_296_; uint8_t v_isSharedCheck_300_; 
lean_dec(v_a_289_);
v_a_293_ = lean_ctor_get(v___x_292_, 0);
v_isSharedCheck_300_ = !lean_is_exclusive(v___x_292_);
if (v_isSharedCheck_300_ == 0)
{
v___x_295_ = v___x_292_;
v_isShared_296_ = v_isSharedCheck_300_;
goto v_resetjp_294_;
}
else
{
lean_inc(v_a_293_);
lean_dec(v___x_292_);
v___x_295_ = lean_box(0);
v_isShared_296_ = v_isSharedCheck_300_;
goto v_resetjp_294_;
}
v_resetjp_294_:
{
lean_object* v___x_298_; 
if (v_isShared_296_ == 0)
{
v___x_298_ = v___x_295_;
goto v_reusejp_297_;
}
else
{
lean_object* v_reuseFailAlloc_299_; 
v_reuseFailAlloc_299_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v_reuseFailAlloc_299_, 0, v_a_293_);
v___x_298_ = v_reuseFailAlloc_299_;
goto v_reusejp_297_;
}
v_reusejp_297_:
{
return v___x_298_;
}
}
}
else
{
lean_object* v_a_301_; lean_object* v___x_302_; 
v_a_301_ = lean_ctor_get(v___x_292_, 0);
lean_inc(v_a_301_);
lean_dec_ref_known(v___x_292_, 1);
v___x_302_ = lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_evalSmt(v_env_199_, v_a_289_);
if (lean_obj_tag(v___x_302_) == 0)
{
lean_dec(v_a_301_);
return v___x_302_;
}
else
{
lean_object* v_a_303_; lean_object* v___x_305_; uint8_t v_isShared_306_; uint8_t v_isSharedCheck_328_; 
v_a_303_ = lean_ctor_get(v___x_302_, 0);
v_isSharedCheck_328_ = !lean_is_exclusive(v___x_302_);
if (v_isSharedCheck_328_ == 0)
{
v___x_305_ = v___x_302_;
v_isShared_306_ = v_isSharedCheck_328_;
goto v_resetjp_304_;
}
else
{
lean_inc(v_a_303_);
lean_dec(v___x_302_);
v___x_305_ = lean_box(0);
v_isShared_306_ = v_isSharedCheck_328_;
goto v_resetjp_304_;
}
v_resetjp_304_:
{
lean_object* v___x_307_; 
v___x_307_ = lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_needInt(v_a_303_);
if (lean_obj_tag(v___x_307_) == 0)
{
lean_object* v_a_308_; lean_object* v___x_310_; uint8_t v_isShared_311_; uint8_t v_isSharedCheck_315_; 
lean_del_object(v___x_305_);
lean_dec(v_a_301_);
v_a_308_ = lean_ctor_get(v___x_307_, 0);
v_isSharedCheck_315_ = !lean_is_exclusive(v___x_307_);
if (v_isSharedCheck_315_ == 0)
{
v___x_310_ = v___x_307_;
v_isShared_311_ = v_isSharedCheck_315_;
goto v_resetjp_309_;
}
else
{
lean_inc(v_a_308_);
lean_dec(v___x_307_);
v___x_310_ = lean_box(0);
v_isShared_311_ = v_isSharedCheck_315_;
goto v_resetjp_309_;
}
v_resetjp_309_:
{
lean_object* v___x_313_; 
if (v_isShared_311_ == 0)
{
v___x_313_ = v___x_310_;
goto v_reusejp_312_;
}
else
{
lean_object* v_reuseFailAlloc_314_; 
v_reuseFailAlloc_314_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v_reuseFailAlloc_314_, 0, v_a_308_);
v___x_313_ = v_reuseFailAlloc_314_;
goto v_reusejp_312_;
}
v_reusejp_312_:
{
return v___x_313_;
}
}
}
else
{
lean_object* v_a_316_; lean_object* v___x_318_; uint8_t v_isShared_319_; uint8_t v_isSharedCheck_327_; 
v_a_316_ = lean_ctor_get(v___x_307_, 0);
v_isSharedCheck_327_ = !lean_is_exclusive(v___x_307_);
if (v_isSharedCheck_327_ == 0)
{
v___x_318_ = v___x_307_;
v_isShared_319_ = v_isSharedCheck_327_;
goto v_resetjp_317_;
}
else
{
lean_inc(v_a_316_);
lean_dec(v___x_307_);
v___x_318_ = lean_box(0);
v_isShared_319_ = v_isSharedCheck_327_;
goto v_resetjp_317_;
}
v_resetjp_317_:
{
lean_object* v___x_320_; lean_object* v___x_322_; 
v___x_320_ = lean_int_sub(v_a_301_, v_a_316_);
lean_dec(v_a_316_);
lean_dec(v_a_301_);
if (v_isShared_306_ == 0)
{
lean_ctor_set_tag(v___x_305_, 0);
lean_ctor_set(v___x_305_, 0, v___x_320_);
v___x_322_ = v___x_305_;
goto v_reusejp_321_;
}
else
{
lean_object* v_reuseFailAlloc_326_; 
v_reuseFailAlloc_326_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v_reuseFailAlloc_326_, 0, v___x_320_);
v___x_322_ = v_reuseFailAlloc_326_;
goto v_reusejp_321_;
}
v_reusejp_321_:
{
lean_object* v___x_324_; 
if (v_isShared_319_ == 0)
{
lean_ctor_set(v___x_318_, 0, v___x_322_);
v___x_324_ = v___x_318_;
goto v_reusejp_323_;
}
else
{
lean_object* v_reuseFailAlloc_325_; 
v_reuseFailAlloc_325_ = lean_alloc_ctor(1, 1, 0);
lean_ctor_set(v_reuseFailAlloc_325_, 0, v___x_322_);
v___x_324_ = v_reuseFailAlloc_325_;
goto v_reusejp_323_;
}
v_reusejp_323_:
{
return v___x_324_;
}
}
}
}
}
}
}
}
}
case 31:
{
lean_object* v_a_329_; lean_object* v___x_330_; 
v_a_329_ = lean_ctor_get(v_x_200_, 0);
lean_inc(v_a_329_);
lean_dec_ref_known(v_x_200_, 1);
v___x_330_ = lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_evalSmt(v_env_199_, v_a_329_);
if (lean_obj_tag(v___x_330_) == 0)
{
return v___x_330_;
}
else
{
lean_object* v_a_331_; lean_object* v___x_333_; uint8_t v_isShared_334_; uint8_t v_isSharedCheck_356_; 
v_a_331_ = lean_ctor_get(v___x_330_, 0);
v_isSharedCheck_356_ = !lean_is_exclusive(v___x_330_);
if (v_isSharedCheck_356_ == 0)
{
v___x_333_ = v___x_330_;
v_isShared_334_ = v_isSharedCheck_356_;
goto v_resetjp_332_;
}
else
{
lean_inc(v_a_331_);
lean_dec(v___x_330_);
v___x_333_ = lean_box(0);
v_isShared_334_ = v_isSharedCheck_356_;
goto v_resetjp_332_;
}
v_resetjp_332_:
{
lean_object* v___x_335_; 
v___x_335_ = lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_needInt(v_a_331_);
if (lean_obj_tag(v___x_335_) == 0)
{
lean_object* v_a_336_; lean_object* v___x_338_; uint8_t v_isShared_339_; uint8_t v_isSharedCheck_343_; 
lean_del_object(v___x_333_);
v_a_336_ = lean_ctor_get(v___x_335_, 0);
v_isSharedCheck_343_ = !lean_is_exclusive(v___x_335_);
if (v_isSharedCheck_343_ == 0)
{
v___x_338_ = v___x_335_;
v_isShared_339_ = v_isSharedCheck_343_;
goto v_resetjp_337_;
}
else
{
lean_inc(v_a_336_);
lean_dec(v___x_335_);
v___x_338_ = lean_box(0);
v_isShared_339_ = v_isSharedCheck_343_;
goto v_resetjp_337_;
}
v_resetjp_337_:
{
lean_object* v___x_341_; 
if (v_isShared_339_ == 0)
{
v___x_341_ = v___x_338_;
goto v_reusejp_340_;
}
else
{
lean_object* v_reuseFailAlloc_342_; 
v_reuseFailAlloc_342_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v_reuseFailAlloc_342_, 0, v_a_336_);
v___x_341_ = v_reuseFailAlloc_342_;
goto v_reusejp_340_;
}
v_reusejp_340_:
{
return v___x_341_;
}
}
}
else
{
lean_object* v_a_344_; lean_object* v___x_346_; uint8_t v_isShared_347_; uint8_t v_isSharedCheck_355_; 
v_a_344_ = lean_ctor_get(v___x_335_, 0);
v_isSharedCheck_355_ = !lean_is_exclusive(v___x_335_);
if (v_isSharedCheck_355_ == 0)
{
v___x_346_ = v___x_335_;
v_isShared_347_ = v_isSharedCheck_355_;
goto v_resetjp_345_;
}
else
{
lean_inc(v_a_344_);
lean_dec(v___x_335_);
v___x_346_ = lean_box(0);
v_isShared_347_ = v_isSharedCheck_355_;
goto v_resetjp_345_;
}
v_resetjp_345_:
{
lean_object* v___x_348_; lean_object* v___x_350_; 
v___x_348_ = lean_int_neg(v_a_344_);
lean_dec(v_a_344_);
if (v_isShared_334_ == 0)
{
lean_ctor_set_tag(v___x_333_, 0);
lean_ctor_set(v___x_333_, 0, v___x_348_);
v___x_350_ = v___x_333_;
goto v_reusejp_349_;
}
else
{
lean_object* v_reuseFailAlloc_354_; 
v_reuseFailAlloc_354_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v_reuseFailAlloc_354_, 0, v___x_348_);
v___x_350_ = v_reuseFailAlloc_354_;
goto v_reusejp_349_;
}
v_reusejp_349_:
{
lean_object* v___x_352_; 
if (v_isShared_347_ == 0)
{
lean_ctor_set(v___x_346_, 0, v___x_350_);
v___x_352_ = v___x_346_;
goto v_reusejp_351_;
}
else
{
lean_object* v_reuseFailAlloc_353_; 
v_reuseFailAlloc_353_ = lean_alloc_ctor(1, 1, 0);
lean_ctor_set(v_reuseFailAlloc_353_, 0, v___x_350_);
v___x_352_ = v_reuseFailAlloc_353_;
goto v_reusejp_351_;
}
v_reusejp_351_:
{
return v___x_352_;
}
}
}
}
}
}
}
case 22:
{
lean_object* v_a_357_; lean_object* v_a_358_; lean_object* v___x_359_; 
v_a_357_ = lean_ctor_get(v_x_200_, 0);
lean_inc(v_a_357_);
v_a_358_ = lean_ctor_get(v_x_200_, 1);
lean_inc(v_a_358_);
lean_dec_ref_known(v_x_200_, 2);
v___x_359_ = lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_evalSmt(v_env_199_, v_a_357_);
if (lean_obj_tag(v___x_359_) == 0)
{
lean_dec(v_a_358_);
return v___x_359_;
}
else
{
lean_object* v_a_360_; lean_object* v___x_361_; 
v_a_360_ = lean_ctor_get(v___x_359_, 0);
lean_inc(v_a_360_);
lean_dec_ref_known(v___x_359_, 1);
v___x_361_ = lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_needInt(v_a_360_);
if (lean_obj_tag(v___x_361_) == 0)
{
lean_object* v_a_362_; lean_object* v___x_364_; uint8_t v_isShared_365_; uint8_t v_isSharedCheck_369_; 
lean_dec(v_a_358_);
v_a_362_ = lean_ctor_get(v___x_361_, 0);
v_isSharedCheck_369_ = !lean_is_exclusive(v___x_361_);
if (v_isSharedCheck_369_ == 0)
{
v___x_364_ = v___x_361_;
v_isShared_365_ = v_isSharedCheck_369_;
goto v_resetjp_363_;
}
else
{
lean_inc(v_a_362_);
lean_dec(v___x_361_);
v___x_364_ = lean_box(0);
v_isShared_365_ = v_isSharedCheck_369_;
goto v_resetjp_363_;
}
v_resetjp_363_:
{
lean_object* v___x_367_; 
if (v_isShared_365_ == 0)
{
v___x_367_ = v___x_364_;
goto v_reusejp_366_;
}
else
{
lean_object* v_reuseFailAlloc_368_; 
v_reuseFailAlloc_368_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v_reuseFailAlloc_368_, 0, v_a_362_);
v___x_367_ = v_reuseFailAlloc_368_;
goto v_reusejp_366_;
}
v_reusejp_366_:
{
return v___x_367_;
}
}
}
else
{
lean_object* v_a_370_; lean_object* v___x_371_; 
v_a_370_ = lean_ctor_get(v___x_361_, 0);
lean_inc(v_a_370_);
lean_dec_ref_known(v___x_361_, 1);
v___x_371_ = lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_evalSmt(v_env_199_, v_a_358_);
if (lean_obj_tag(v___x_371_) == 0)
{
lean_dec(v_a_370_);
return v___x_371_;
}
else
{
lean_object* v_a_372_; lean_object* v___x_374_; uint8_t v_isShared_375_; uint8_t v_isSharedCheck_397_; 
v_a_372_ = lean_ctor_get(v___x_371_, 0);
v_isSharedCheck_397_ = !lean_is_exclusive(v___x_371_);
if (v_isSharedCheck_397_ == 0)
{
v___x_374_ = v___x_371_;
v_isShared_375_ = v_isSharedCheck_397_;
goto v_resetjp_373_;
}
else
{
lean_inc(v_a_372_);
lean_dec(v___x_371_);
v___x_374_ = lean_box(0);
v_isShared_375_ = v_isSharedCheck_397_;
goto v_resetjp_373_;
}
v_resetjp_373_:
{
lean_object* v___x_376_; 
v___x_376_ = lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_needInt(v_a_372_);
if (lean_obj_tag(v___x_376_) == 0)
{
lean_object* v_a_377_; lean_object* v___x_379_; uint8_t v_isShared_380_; uint8_t v_isSharedCheck_384_; 
lean_del_object(v___x_374_);
lean_dec(v_a_370_);
v_a_377_ = lean_ctor_get(v___x_376_, 0);
v_isSharedCheck_384_ = !lean_is_exclusive(v___x_376_);
if (v_isSharedCheck_384_ == 0)
{
v___x_379_ = v___x_376_;
v_isShared_380_ = v_isSharedCheck_384_;
goto v_resetjp_378_;
}
else
{
lean_inc(v_a_377_);
lean_dec(v___x_376_);
v___x_379_ = lean_box(0);
v_isShared_380_ = v_isSharedCheck_384_;
goto v_resetjp_378_;
}
v_resetjp_378_:
{
lean_object* v___x_382_; 
if (v_isShared_380_ == 0)
{
v___x_382_ = v___x_379_;
goto v_reusejp_381_;
}
else
{
lean_object* v_reuseFailAlloc_383_; 
v_reuseFailAlloc_383_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v_reuseFailAlloc_383_, 0, v_a_377_);
v___x_382_ = v_reuseFailAlloc_383_;
goto v_reusejp_381_;
}
v_reusejp_381_:
{
return v___x_382_;
}
}
}
else
{
lean_object* v_a_385_; lean_object* v___x_387_; uint8_t v_isShared_388_; uint8_t v_isSharedCheck_396_; 
v_a_385_ = lean_ctor_get(v___x_376_, 0);
v_isSharedCheck_396_ = !lean_is_exclusive(v___x_376_);
if (v_isSharedCheck_396_ == 0)
{
v___x_387_ = v___x_376_;
v_isShared_388_ = v_isSharedCheck_396_;
goto v_resetjp_386_;
}
else
{
lean_inc(v_a_385_);
lean_dec(v___x_376_);
v___x_387_ = lean_box(0);
v_isShared_388_ = v_isSharedCheck_396_;
goto v_resetjp_386_;
}
v_resetjp_386_:
{
lean_object* v___x_389_; lean_object* v___x_391_; 
v___x_389_ = lean_int_mul(v_a_370_, v_a_385_);
lean_dec(v_a_385_);
lean_dec(v_a_370_);
if (v_isShared_375_ == 0)
{
lean_ctor_set_tag(v___x_374_, 0);
lean_ctor_set(v___x_374_, 0, v___x_389_);
v___x_391_ = v___x_374_;
goto v_reusejp_390_;
}
else
{
lean_object* v_reuseFailAlloc_395_; 
v_reuseFailAlloc_395_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v_reuseFailAlloc_395_, 0, v___x_389_);
v___x_391_ = v_reuseFailAlloc_395_;
goto v_reusejp_390_;
}
v_reusejp_390_:
{
lean_object* v___x_393_; 
if (v_isShared_388_ == 0)
{
lean_ctor_set(v___x_387_, 0, v___x_391_);
v___x_393_ = v___x_387_;
goto v_reusejp_392_;
}
else
{
lean_object* v_reuseFailAlloc_394_; 
v_reuseFailAlloc_394_ = lean_alloc_ctor(1, 1, 0);
lean_ctor_set(v_reuseFailAlloc_394_, 0, v___x_391_);
v___x_393_ = v_reuseFailAlloc_394_;
goto v_reusejp_392_;
}
v_reusejp_392_:
{
return v___x_393_;
}
}
}
}
}
}
}
}
}
case 23:
{
lean_object* v_a_398_; lean_object* v_a_399_; lean_object* v___x_400_; 
v_a_398_ = lean_ctor_get(v_x_200_, 0);
lean_inc(v_a_398_);
v_a_399_ = lean_ctor_get(v_x_200_, 1);
lean_inc(v_a_399_);
lean_dec_ref_known(v_x_200_, 2);
v___x_400_ = lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_evalSmt(v_env_199_, v_a_398_);
if (lean_obj_tag(v___x_400_) == 0)
{
lean_dec(v_a_399_);
return v___x_400_;
}
else
{
lean_object* v_a_401_; lean_object* v___x_402_; 
v_a_401_ = lean_ctor_get(v___x_400_, 0);
lean_inc(v_a_401_);
lean_dec_ref_known(v___x_400_, 1);
v___x_402_ = lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_needInt(v_a_401_);
if (lean_obj_tag(v___x_402_) == 0)
{
lean_object* v_a_403_; lean_object* v___x_405_; uint8_t v_isShared_406_; uint8_t v_isSharedCheck_410_; 
lean_dec(v_a_399_);
v_a_403_ = lean_ctor_get(v___x_402_, 0);
v_isSharedCheck_410_ = !lean_is_exclusive(v___x_402_);
if (v_isSharedCheck_410_ == 0)
{
v___x_405_ = v___x_402_;
v_isShared_406_ = v_isSharedCheck_410_;
goto v_resetjp_404_;
}
else
{
lean_inc(v_a_403_);
lean_dec(v___x_402_);
v___x_405_ = lean_box(0);
v_isShared_406_ = v_isSharedCheck_410_;
goto v_resetjp_404_;
}
v_resetjp_404_:
{
lean_object* v___x_408_; 
if (v_isShared_406_ == 0)
{
v___x_408_ = v___x_405_;
goto v_reusejp_407_;
}
else
{
lean_object* v_reuseFailAlloc_409_; 
v_reuseFailAlloc_409_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v_reuseFailAlloc_409_, 0, v_a_403_);
v___x_408_ = v_reuseFailAlloc_409_;
goto v_reusejp_407_;
}
v_reusejp_407_:
{
return v___x_408_;
}
}
}
else
{
lean_object* v_a_411_; lean_object* v___x_412_; 
v_a_411_ = lean_ctor_get(v___x_402_, 0);
lean_inc(v_a_411_);
lean_dec_ref_known(v___x_402_, 1);
v___x_412_ = lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_evalSmt(v_env_199_, v_a_399_);
if (lean_obj_tag(v___x_412_) == 0)
{
lean_dec(v_a_411_);
return v___x_412_;
}
else
{
lean_object* v_a_413_; lean_object* v___x_414_; 
v_a_413_ = lean_ctor_get(v___x_412_, 0);
lean_inc(v_a_413_);
lean_dec_ref_known(v___x_412_, 1);
v___x_414_ = lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_needInt(v_a_413_);
if (lean_obj_tag(v___x_414_) == 0)
{
lean_object* v_a_415_; lean_object* v___x_417_; uint8_t v_isShared_418_; uint8_t v_isSharedCheck_422_; 
lean_dec(v_a_411_);
v_a_415_ = lean_ctor_get(v___x_414_, 0);
v_isSharedCheck_422_ = !lean_is_exclusive(v___x_414_);
if (v_isSharedCheck_422_ == 0)
{
v___x_417_ = v___x_414_;
v_isShared_418_ = v_isSharedCheck_422_;
goto v_resetjp_416_;
}
else
{
lean_inc(v_a_415_);
lean_dec(v___x_414_);
v___x_417_ = lean_box(0);
v_isShared_418_ = v_isSharedCheck_422_;
goto v_resetjp_416_;
}
v_resetjp_416_:
{
lean_object* v___x_420_; 
if (v_isShared_418_ == 0)
{
v___x_420_ = v___x_417_;
goto v_reusejp_419_;
}
else
{
lean_object* v_reuseFailAlloc_421_; 
v_reuseFailAlloc_421_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v_reuseFailAlloc_421_, 0, v_a_415_);
v___x_420_ = v_reuseFailAlloc_421_;
goto v_reusejp_419_;
}
v_reusejp_419_:
{
return v___x_420_;
}
}
}
else
{
lean_object* v_a_423_; lean_object* v___x_425_; uint8_t v_isShared_426_; uint8_t v_isSharedCheck_432_; 
v_a_423_ = lean_ctor_get(v___x_414_, 0);
v_isSharedCheck_432_ = !lean_is_exclusive(v___x_414_);
if (v_isSharedCheck_432_ == 0)
{
v___x_425_ = v___x_414_;
v_isShared_426_ = v_isSharedCheck_432_;
goto v_resetjp_424_;
}
else
{
lean_inc(v_a_423_);
lean_dec(v___x_414_);
v___x_425_ = lean_box(0);
v_isShared_426_ = v_isSharedCheck_432_;
goto v_resetjp_424_;
}
v_resetjp_424_:
{
uint8_t v___x_427_; lean_object* v___x_428_; lean_object* v___x_430_; 
v___x_427_ = lean_int_dec_lt(v_a_411_, v_a_423_);
lean_dec(v_a_423_);
lean_dec(v_a_411_);
v___x_428_ = lean_alloc_ctor(1, 0, 1);
lean_ctor_set_uint8(v___x_428_, 0, v___x_427_);
if (v_isShared_426_ == 0)
{
lean_ctor_set(v___x_425_, 0, v___x_428_);
v___x_430_ = v___x_425_;
goto v_reusejp_429_;
}
else
{
lean_object* v_reuseFailAlloc_431_; 
v_reuseFailAlloc_431_ = lean_alloc_ctor(1, 1, 0);
lean_ctor_set(v_reuseFailAlloc_431_, 0, v___x_428_);
v___x_430_ = v_reuseFailAlloc_431_;
goto v_reusejp_429_;
}
v_reusejp_429_:
{
return v___x_430_;
}
}
}
}
}
}
}
case 24:
{
lean_object* v_a_433_; lean_object* v_a_434_; lean_object* v___x_435_; 
v_a_433_ = lean_ctor_get(v_x_200_, 0);
lean_inc(v_a_433_);
v_a_434_ = lean_ctor_get(v_x_200_, 1);
lean_inc(v_a_434_);
lean_dec_ref_known(v_x_200_, 2);
v___x_435_ = lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_evalSmt(v_env_199_, v_a_433_);
if (lean_obj_tag(v___x_435_) == 0)
{
lean_dec(v_a_434_);
return v___x_435_;
}
else
{
lean_object* v_a_436_; lean_object* v___x_437_; 
v_a_436_ = lean_ctor_get(v___x_435_, 0);
lean_inc(v_a_436_);
lean_dec_ref_known(v___x_435_, 1);
v___x_437_ = lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_needInt(v_a_436_);
if (lean_obj_tag(v___x_437_) == 0)
{
lean_object* v_a_438_; lean_object* v___x_440_; uint8_t v_isShared_441_; uint8_t v_isSharedCheck_445_; 
lean_dec(v_a_434_);
v_a_438_ = lean_ctor_get(v___x_437_, 0);
v_isSharedCheck_445_ = !lean_is_exclusive(v___x_437_);
if (v_isSharedCheck_445_ == 0)
{
v___x_440_ = v___x_437_;
v_isShared_441_ = v_isSharedCheck_445_;
goto v_resetjp_439_;
}
else
{
lean_inc(v_a_438_);
lean_dec(v___x_437_);
v___x_440_ = lean_box(0);
v_isShared_441_ = v_isSharedCheck_445_;
goto v_resetjp_439_;
}
v_resetjp_439_:
{
lean_object* v___x_443_; 
if (v_isShared_441_ == 0)
{
v___x_443_ = v___x_440_;
goto v_reusejp_442_;
}
else
{
lean_object* v_reuseFailAlloc_444_; 
v_reuseFailAlloc_444_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v_reuseFailAlloc_444_, 0, v_a_438_);
v___x_443_ = v_reuseFailAlloc_444_;
goto v_reusejp_442_;
}
v_reusejp_442_:
{
return v___x_443_;
}
}
}
else
{
lean_object* v_a_446_; lean_object* v___x_447_; 
v_a_446_ = lean_ctor_get(v___x_437_, 0);
lean_inc(v_a_446_);
lean_dec_ref_known(v___x_437_, 1);
v___x_447_ = lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_evalSmt(v_env_199_, v_a_434_);
if (lean_obj_tag(v___x_447_) == 0)
{
lean_dec(v_a_446_);
return v___x_447_;
}
else
{
lean_object* v_a_448_; lean_object* v___x_449_; 
v_a_448_ = lean_ctor_get(v___x_447_, 0);
lean_inc(v_a_448_);
lean_dec_ref_known(v___x_447_, 1);
v___x_449_ = lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_needInt(v_a_448_);
if (lean_obj_tag(v___x_449_) == 0)
{
lean_object* v_a_450_; lean_object* v___x_452_; uint8_t v_isShared_453_; uint8_t v_isSharedCheck_457_; 
lean_dec(v_a_446_);
v_a_450_ = lean_ctor_get(v___x_449_, 0);
v_isSharedCheck_457_ = !lean_is_exclusive(v___x_449_);
if (v_isSharedCheck_457_ == 0)
{
v___x_452_ = v___x_449_;
v_isShared_453_ = v_isSharedCheck_457_;
goto v_resetjp_451_;
}
else
{
lean_inc(v_a_450_);
lean_dec(v___x_449_);
v___x_452_ = lean_box(0);
v_isShared_453_ = v_isSharedCheck_457_;
goto v_resetjp_451_;
}
v_resetjp_451_:
{
lean_object* v___x_455_; 
if (v_isShared_453_ == 0)
{
v___x_455_ = v___x_452_;
goto v_reusejp_454_;
}
else
{
lean_object* v_reuseFailAlloc_456_; 
v_reuseFailAlloc_456_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v_reuseFailAlloc_456_, 0, v_a_450_);
v___x_455_ = v_reuseFailAlloc_456_;
goto v_reusejp_454_;
}
v_reusejp_454_:
{
return v___x_455_;
}
}
}
else
{
lean_object* v_a_458_; lean_object* v___x_460_; uint8_t v_isShared_461_; uint8_t v_isSharedCheck_467_; 
v_a_458_ = lean_ctor_get(v___x_449_, 0);
v_isSharedCheck_467_ = !lean_is_exclusive(v___x_449_);
if (v_isSharedCheck_467_ == 0)
{
v___x_460_ = v___x_449_;
v_isShared_461_ = v_isSharedCheck_467_;
goto v_resetjp_459_;
}
else
{
lean_inc(v_a_458_);
lean_dec(v___x_449_);
v___x_460_ = lean_box(0);
v_isShared_461_ = v_isSharedCheck_467_;
goto v_resetjp_459_;
}
v_resetjp_459_:
{
uint8_t v___x_462_; lean_object* v___x_463_; lean_object* v___x_465_; 
v___x_462_ = lean_int_dec_le(v_a_446_, v_a_458_);
lean_dec(v_a_458_);
lean_dec(v_a_446_);
v___x_463_ = lean_alloc_ctor(1, 0, 1);
lean_ctor_set_uint8(v___x_463_, 0, v___x_462_);
if (v_isShared_461_ == 0)
{
lean_ctor_set(v___x_460_, 0, v___x_463_);
v___x_465_ = v___x_460_;
goto v_reusejp_464_;
}
else
{
lean_object* v_reuseFailAlloc_466_; 
v_reuseFailAlloc_466_ = lean_alloc_ctor(1, 1, 0);
lean_ctor_set(v_reuseFailAlloc_466_, 0, v___x_463_);
v___x_465_ = v_reuseFailAlloc_466_;
goto v_reusejp_464_;
}
v_reusejp_464_:
{
return v___x_465_;
}
}
}
}
}
}
}
case 18:
{
lean_object* v_a_468_; lean_object* v_a_469_; lean_object* v___x_470_; 
v_a_468_ = lean_ctor_get(v_x_200_, 0);
lean_inc(v_a_468_);
v_a_469_ = lean_ctor_get(v_x_200_, 1);
lean_inc(v_a_469_);
lean_dec_ref_known(v_x_200_, 2);
v___x_470_ = lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_evalSmt(v_env_199_, v_a_468_);
if (lean_obj_tag(v___x_470_) == 0)
{
lean_dec(v_a_469_);
return v___x_470_;
}
else
{
lean_object* v_a_471_; lean_object* v___x_472_; 
v_a_471_ = lean_ctor_get(v___x_470_, 0);
lean_inc(v_a_471_);
lean_dec_ref_known(v___x_470_, 1);
v___x_472_ = lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_evalSmt(v_env_199_, v_a_469_);
if (lean_obj_tag(v___x_472_) == 0)
{
lean_dec(v_a_471_);
return v___x_472_;
}
else
{
lean_object* v_a_473_; lean_object* v___x_475_; uint8_t v_isShared_476_; uint8_t v_isSharedCheck_486_; 
v_a_473_ = lean_ctor_get(v___x_472_, 0);
v_isSharedCheck_486_ = !lean_is_exclusive(v___x_472_);
if (v_isSharedCheck_486_ == 0)
{
v___x_475_ = v___x_472_;
v_isShared_476_ = v_isSharedCheck_486_;
goto v_resetjp_474_;
}
else
{
lean_inc(v_a_473_);
lean_dec(v___x_472_);
v___x_475_ = lean_box(0);
v_isShared_476_ = v_isSharedCheck_486_;
goto v_resetjp_474_;
}
v_resetjp_474_:
{
lean_object* v___x_477_; lean_object* v___x_478_; uint8_t v___x_479_; 
v___x_477_ = lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_Scalar_sort(v_a_471_);
v___x_478_ = lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_Scalar_sort(v_a_473_);
v___x_479_ = lp_Cpc_Smtm_instDecidableEqSmtType_decEq__1(v___x_477_, v___x_478_);
if (v___x_479_ == 0)
{
lean_object* v___x_480_; 
lean_del_object(v___x_475_);
lean_dec(v_a_473_);
lean_dec(v_a_471_);
v___x_480_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_evalSmt___closed__5));
return v___x_480_;
}
else
{
uint8_t v___x_481_; lean_object* v___x_482_; lean_object* v___x_484_; 
v___x_481_ = lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_instBEqScalar_beq(v_a_471_, v_a_473_);
lean_dec(v_a_473_);
lean_dec(v_a_471_);
v___x_482_ = lean_alloc_ctor(1, 0, 1);
lean_ctor_set_uint8(v___x_482_, 0, v___x_481_);
if (v_isShared_476_ == 0)
{
lean_ctor_set(v___x_475_, 0, v___x_482_);
v___x_484_ = v___x_475_;
goto v_reusejp_483_;
}
else
{
lean_object* v_reuseFailAlloc_485_; 
v_reuseFailAlloc_485_ = lean_alloc_ctor(1, 1, 0);
lean_ctor_set(v_reuseFailAlloc_485_, 0, v___x_482_);
v___x_484_ = v_reuseFailAlloc_485_;
goto v_reusejp_483_;
}
v_reusejp_483_:
{
return v___x_484_;
}
}
}
}
}
}
case 13:
{
lean_object* v_a_487_; lean_object* v___x_488_; 
v_a_487_ = lean_ctor_get(v_x_200_, 0);
lean_inc(v_a_487_);
lean_dec_ref_known(v_x_200_, 1);
v___x_488_ = lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_evalSmt(v_env_199_, v_a_487_);
if (lean_obj_tag(v___x_488_) == 0)
{
return v___x_488_;
}
else
{
lean_object* v_a_489_; lean_object* v___x_490_; 
v_a_489_ = lean_ctor_get(v___x_488_, 0);
lean_inc(v_a_489_);
lean_dec_ref_known(v___x_488_, 1);
v___x_490_ = lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_needBool(v_a_489_);
lean_dec(v_a_489_);
if (lean_obj_tag(v___x_490_) == 0)
{
lean_object* v_a_491_; lean_object* v___x_493_; uint8_t v_isShared_494_; uint8_t v_isSharedCheck_498_; 
v_a_491_ = lean_ctor_get(v___x_490_, 0);
v_isSharedCheck_498_ = !lean_is_exclusive(v___x_490_);
if (v_isSharedCheck_498_ == 0)
{
v___x_493_ = v___x_490_;
v_isShared_494_ = v_isSharedCheck_498_;
goto v_resetjp_492_;
}
else
{
lean_inc(v_a_491_);
lean_dec(v___x_490_);
v___x_493_ = lean_box(0);
v_isShared_494_ = v_isSharedCheck_498_;
goto v_resetjp_492_;
}
v_resetjp_492_:
{
lean_object* v___x_496_; 
if (v_isShared_494_ == 0)
{
v___x_496_ = v___x_493_;
goto v_reusejp_495_;
}
else
{
lean_object* v_reuseFailAlloc_497_; 
v_reuseFailAlloc_497_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v_reuseFailAlloc_497_, 0, v_a_491_);
v___x_496_ = v_reuseFailAlloc_497_;
goto v_reusejp_495_;
}
v_reusejp_495_:
{
return v___x_496_;
}
}
}
else
{
lean_object* v_a_499_; uint8_t v___x_500_; 
v_a_499_ = lean_ctor_get(v___x_490_, 0);
lean_inc(v_a_499_);
lean_dec_ref_known(v___x_490_, 1);
v___x_500_ = lean_unbox(v_a_499_);
lean_dec(v_a_499_);
if (v___x_500_ == 0)
{
uint8_t v___x_501_; 
v___x_501_ = 1;
v___y_202_ = v___x_501_;
goto v___jp_201_;
}
else
{
uint8_t v___x_502_; 
v___x_502_ = 0;
v___y_202_ = v___x_502_;
goto v___jp_201_;
}
}
}
}
case 15:
{
lean_object* v_a_503_; lean_object* v_a_504_; lean_object* v___x_505_; 
v_a_503_ = lean_ctor_get(v_x_200_, 0);
lean_inc(v_a_503_);
v_a_504_ = lean_ctor_get(v_x_200_, 1);
lean_inc(v_a_504_);
lean_dec_ref_known(v_x_200_, 2);
v___x_505_ = lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_evalSmt(v_env_199_, v_a_503_);
if (lean_obj_tag(v___x_505_) == 0)
{
lean_dec(v_a_504_);
return v___x_505_;
}
else
{
lean_object* v_a_506_; lean_object* v___x_507_; 
v_a_506_ = lean_ctor_get(v___x_505_, 0);
lean_inc(v_a_506_);
lean_dec_ref_known(v___x_505_, 1);
v___x_507_ = lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_needBool(v_a_506_);
lean_dec(v_a_506_);
if (lean_obj_tag(v___x_507_) == 0)
{
lean_object* v_a_508_; lean_object* v___x_510_; uint8_t v_isShared_511_; uint8_t v_isSharedCheck_515_; 
lean_dec(v_a_504_);
v_a_508_ = lean_ctor_get(v___x_507_, 0);
v_isSharedCheck_515_ = !lean_is_exclusive(v___x_507_);
if (v_isSharedCheck_515_ == 0)
{
v___x_510_ = v___x_507_;
v_isShared_511_ = v_isSharedCheck_515_;
goto v_resetjp_509_;
}
else
{
lean_inc(v_a_508_);
lean_dec(v___x_507_);
v___x_510_ = lean_box(0);
v_isShared_511_ = v_isSharedCheck_515_;
goto v_resetjp_509_;
}
v_resetjp_509_:
{
lean_object* v___x_513_; 
if (v_isShared_511_ == 0)
{
v___x_513_ = v___x_510_;
goto v_reusejp_512_;
}
else
{
lean_object* v_reuseFailAlloc_514_; 
v_reuseFailAlloc_514_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v_reuseFailAlloc_514_, 0, v_a_508_);
v___x_513_ = v_reuseFailAlloc_514_;
goto v_reusejp_512_;
}
v_reusejp_512_:
{
return v___x_513_;
}
}
}
else
{
lean_object* v_a_516_; lean_object* v___x_517_; 
v_a_516_ = lean_ctor_get(v___x_507_, 0);
lean_inc(v_a_516_);
lean_dec_ref_known(v___x_507_, 1);
v___x_517_ = lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_evalSmt(v_env_199_, v_a_504_);
if (lean_obj_tag(v___x_517_) == 0)
{
lean_dec(v_a_516_);
return v___x_517_;
}
else
{
lean_object* v_a_518_; lean_object* v___x_519_; 
v_a_518_ = lean_ctor_get(v___x_517_, 0);
lean_inc(v_a_518_);
lean_dec_ref_known(v___x_517_, 1);
v___x_519_ = lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_needBool(v_a_518_);
lean_dec(v_a_518_);
if (lean_obj_tag(v___x_519_) == 0)
{
lean_object* v_a_520_; lean_object* v___x_522_; uint8_t v_isShared_523_; uint8_t v_isSharedCheck_527_; 
lean_dec(v_a_516_);
v_a_520_ = lean_ctor_get(v___x_519_, 0);
v_isSharedCheck_527_ = !lean_is_exclusive(v___x_519_);
if (v_isSharedCheck_527_ == 0)
{
v___x_522_ = v___x_519_;
v_isShared_523_ = v_isSharedCheck_527_;
goto v_resetjp_521_;
}
else
{
lean_inc(v_a_520_);
lean_dec(v___x_519_);
v___x_522_ = lean_box(0);
v_isShared_523_ = v_isSharedCheck_527_;
goto v_resetjp_521_;
}
v_resetjp_521_:
{
lean_object* v___x_525_; 
if (v_isShared_523_ == 0)
{
v___x_525_ = v___x_522_;
goto v_reusejp_524_;
}
else
{
lean_object* v_reuseFailAlloc_526_; 
v_reuseFailAlloc_526_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v_reuseFailAlloc_526_, 0, v_a_520_);
v___x_525_ = v_reuseFailAlloc_526_;
goto v_reusejp_524_;
}
v_reusejp_524_:
{
return v___x_525_;
}
}
}
else
{
uint8_t v___x_528_; 
v___x_528_ = lean_unbox(v_a_516_);
if (v___x_528_ == 0)
{
uint8_t v___x_529_; 
lean_dec_ref_known(v___x_519_, 1);
v___x_529_ = lean_unbox(v_a_516_);
lean_dec(v_a_516_);
v___y_206_ = v___x_529_;
goto v___jp_205_;
}
else
{
lean_object* v_a_530_; uint8_t v___x_531_; 
lean_dec(v_a_516_);
v_a_530_ = lean_ctor_get(v___x_519_, 0);
lean_inc(v_a_530_);
lean_dec_ref_known(v___x_519_, 1);
v___x_531_ = lean_unbox(v_a_530_);
lean_dec(v_a_530_);
v___y_206_ = v___x_531_;
goto v___jp_205_;
}
}
}
}
}
}
case 14:
{
lean_object* v_a_532_; lean_object* v_a_533_; lean_object* v___x_534_; 
v_a_532_ = lean_ctor_get(v_x_200_, 0);
lean_inc(v_a_532_);
v_a_533_ = lean_ctor_get(v_x_200_, 1);
lean_inc(v_a_533_);
lean_dec_ref_known(v_x_200_, 2);
v___x_534_ = lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_evalSmt(v_env_199_, v_a_532_);
if (lean_obj_tag(v___x_534_) == 0)
{
lean_dec(v_a_533_);
return v___x_534_;
}
else
{
lean_object* v_a_535_; lean_object* v___x_536_; 
v_a_535_ = lean_ctor_get(v___x_534_, 0);
lean_inc(v_a_535_);
lean_dec_ref_known(v___x_534_, 1);
v___x_536_ = lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_needBool(v_a_535_);
lean_dec(v_a_535_);
if (lean_obj_tag(v___x_536_) == 0)
{
lean_object* v_a_537_; lean_object* v___x_539_; uint8_t v_isShared_540_; uint8_t v_isSharedCheck_544_; 
lean_dec(v_a_533_);
v_a_537_ = lean_ctor_get(v___x_536_, 0);
v_isSharedCheck_544_ = !lean_is_exclusive(v___x_536_);
if (v_isSharedCheck_544_ == 0)
{
v___x_539_ = v___x_536_;
v_isShared_540_ = v_isSharedCheck_544_;
goto v_resetjp_538_;
}
else
{
lean_inc(v_a_537_);
lean_dec(v___x_536_);
v___x_539_ = lean_box(0);
v_isShared_540_ = v_isSharedCheck_544_;
goto v_resetjp_538_;
}
v_resetjp_538_:
{
lean_object* v___x_542_; 
if (v_isShared_540_ == 0)
{
v___x_542_ = v___x_539_;
goto v_reusejp_541_;
}
else
{
lean_object* v_reuseFailAlloc_543_; 
v_reuseFailAlloc_543_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v_reuseFailAlloc_543_, 0, v_a_537_);
v___x_542_ = v_reuseFailAlloc_543_;
goto v_reusejp_541_;
}
v_reusejp_541_:
{
return v___x_542_;
}
}
}
else
{
lean_object* v_a_545_; lean_object* v___x_546_; 
v_a_545_ = lean_ctor_get(v___x_536_, 0);
lean_inc(v_a_545_);
lean_dec_ref_known(v___x_536_, 1);
v___x_546_ = lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_evalSmt(v_env_199_, v_a_533_);
if (lean_obj_tag(v___x_546_) == 0)
{
lean_dec(v_a_545_);
return v___x_546_;
}
else
{
lean_object* v_a_547_; lean_object* v___x_548_; 
v_a_547_ = lean_ctor_get(v___x_546_, 0);
lean_inc(v_a_547_);
lean_dec_ref_known(v___x_546_, 1);
v___x_548_ = lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_needBool(v_a_547_);
lean_dec(v_a_547_);
if (lean_obj_tag(v___x_548_) == 0)
{
lean_object* v_a_549_; lean_object* v___x_551_; uint8_t v_isShared_552_; uint8_t v_isSharedCheck_556_; 
lean_dec(v_a_545_);
v_a_549_ = lean_ctor_get(v___x_548_, 0);
v_isSharedCheck_556_ = !lean_is_exclusive(v___x_548_);
if (v_isSharedCheck_556_ == 0)
{
v___x_551_ = v___x_548_;
v_isShared_552_ = v_isSharedCheck_556_;
goto v_resetjp_550_;
}
else
{
lean_inc(v_a_549_);
lean_dec(v___x_548_);
v___x_551_ = lean_box(0);
v_isShared_552_ = v_isSharedCheck_556_;
goto v_resetjp_550_;
}
v_resetjp_550_:
{
lean_object* v___x_554_; 
if (v_isShared_552_ == 0)
{
v___x_554_ = v___x_551_;
goto v_reusejp_553_;
}
else
{
lean_object* v_reuseFailAlloc_555_; 
v_reuseFailAlloc_555_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v_reuseFailAlloc_555_, 0, v_a_549_);
v___x_554_ = v_reuseFailAlloc_555_;
goto v_reusejp_553_;
}
v_reusejp_553_:
{
return v___x_554_;
}
}
}
else
{
uint8_t v___x_557_; 
v___x_557_ = lean_unbox(v_a_545_);
if (v___x_557_ == 0)
{
lean_object* v_a_558_; uint8_t v___x_559_; 
lean_dec(v_a_545_);
v_a_558_ = lean_ctor_get(v___x_548_, 0);
lean_inc(v_a_558_);
lean_dec_ref_known(v___x_548_, 1);
v___x_559_ = lean_unbox(v_a_558_);
lean_dec(v_a_558_);
v___y_210_ = v___x_559_;
goto v___jp_209_;
}
else
{
uint8_t v___x_560_; 
lean_dec_ref_known(v___x_548_, 1);
v___x_560_ = lean_unbox(v_a_545_);
lean_dec(v_a_545_);
v___y_210_ = v___x_560_;
goto v___jp_209_;
}
}
}
}
}
}
case 12:
{
lean_object* v_a_561_; lean_object* v_a_562_; lean_object* v_a_563_; lean_object* v___x_564_; 
v_a_561_ = lean_ctor_get(v_x_200_, 0);
lean_inc(v_a_561_);
v_a_562_ = lean_ctor_get(v_x_200_, 1);
lean_inc(v_a_562_);
v_a_563_ = lean_ctor_get(v_x_200_, 2);
lean_inc(v_a_563_);
lean_dec_ref_known(v_x_200_, 3);
v___x_564_ = lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_evalSmt(v_env_199_, v_a_561_);
if (lean_obj_tag(v___x_564_) == 0)
{
lean_dec(v_a_563_);
lean_dec(v_a_562_);
return v___x_564_;
}
else
{
lean_object* v_a_565_; lean_object* v___x_566_; 
v_a_565_ = lean_ctor_get(v___x_564_, 0);
lean_inc(v_a_565_);
lean_dec_ref_known(v___x_564_, 1);
v___x_566_ = lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_needBool(v_a_565_);
lean_dec(v_a_565_);
if (lean_obj_tag(v___x_566_) == 0)
{
lean_object* v_a_567_; lean_object* v___x_569_; uint8_t v_isShared_570_; uint8_t v_isSharedCheck_574_; 
lean_dec(v_a_563_);
lean_dec(v_a_562_);
v_a_567_ = lean_ctor_get(v___x_566_, 0);
v_isSharedCheck_574_ = !lean_is_exclusive(v___x_566_);
if (v_isSharedCheck_574_ == 0)
{
v___x_569_ = v___x_566_;
v_isShared_570_ = v_isSharedCheck_574_;
goto v_resetjp_568_;
}
else
{
lean_inc(v_a_567_);
lean_dec(v___x_566_);
v___x_569_ = lean_box(0);
v_isShared_570_ = v_isSharedCheck_574_;
goto v_resetjp_568_;
}
v_resetjp_568_:
{
lean_object* v___x_572_; 
if (v_isShared_570_ == 0)
{
v___x_572_ = v___x_569_;
goto v_reusejp_571_;
}
else
{
lean_object* v_reuseFailAlloc_573_; 
v_reuseFailAlloc_573_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v_reuseFailAlloc_573_, 0, v_a_567_);
v___x_572_ = v_reuseFailAlloc_573_;
goto v_reusejp_571_;
}
v_reusejp_571_:
{
return v___x_572_;
}
}
}
else
{
lean_object* v_a_575_; lean_object* v___x_576_; 
v_a_575_ = lean_ctor_get(v___x_566_, 0);
lean_inc(v_a_575_);
lean_dec_ref_known(v___x_566_, 1);
v___x_576_ = lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_evalSmt(v_env_199_, v_a_562_);
if (lean_obj_tag(v___x_576_) == 0)
{
lean_dec(v_a_575_);
lean_dec(v_a_563_);
return v___x_576_;
}
else
{
lean_object* v_a_577_; lean_object* v___x_578_; 
v_a_577_ = lean_ctor_get(v___x_576_, 0);
v___x_578_ = lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_evalSmt(v_env_199_, v_a_563_);
if (lean_obj_tag(v___x_578_) == 0)
{
lean_dec_ref_known(v___x_576_, 1);
lean_dec(v_a_575_);
return v___x_578_;
}
else
{
lean_object* v_a_579_; lean_object* v___x_580_; lean_object* v___x_581_; uint8_t v___x_582_; 
v_a_579_ = lean_ctor_get(v___x_578_, 0);
v___x_580_ = lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_Scalar_sort(v_a_577_);
v___x_581_ = lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_Scalar_sort(v_a_579_);
v___x_582_ = lp_Cpc_Smtm_instDecidableEqSmtType_decEq__1(v___x_580_, v___x_581_);
if (v___x_582_ == 0)
{
lean_object* v___x_583_; 
lean_dec_ref_known(v___x_578_, 1);
lean_dec_ref_known(v___x_576_, 1);
lean_dec(v_a_575_);
v___x_583_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_evalSmt___closed__7));
return v___x_583_;
}
else
{
uint8_t v___x_584_; 
v___x_584_ = lean_unbox(v_a_575_);
lean_dec(v_a_575_);
if (v___x_584_ == 0)
{
lean_dec_ref_known(v___x_576_, 1);
return v___x_578_;
}
else
{
lean_dec_ref_known(v___x_578_, 1);
return v___x_576_;
}
}
}
}
}
}
}
default: 
{
lean_object* v___x_585_; 
lean_dec(v_x_200_);
v___x_585_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_evalSmt___closed__9));
return v___x_585_;
}
}
v___jp_201_:
{
lean_object* v___x_203_; lean_object* v___x_204_; 
v___x_203_ = lean_alloc_ctor(1, 0, 1);
lean_ctor_set_uint8(v___x_203_, 0, v___y_202_);
v___x_204_ = lean_alloc_ctor(1, 1, 0);
lean_ctor_set(v___x_204_, 0, v___x_203_);
return v___x_204_;
}
v___jp_205_:
{
lean_object* v___x_207_; lean_object* v___x_208_; 
v___x_207_ = lean_alloc_ctor(1, 0, 1);
lean_ctor_set_uint8(v___x_207_, 0, v___y_206_);
v___x_208_ = lean_alloc_ctor(1, 1, 0);
lean_ctor_set(v___x_208_, 0, v___x_207_);
return v___x_208_;
}
v___jp_209_:
{
lean_object* v___x_211_; lean_object* v___x_212_; 
v___x_211_ = lean_alloc_ctor(1, 0, 1);
lean_ctor_set_uint8(v___x_211_, 0, v___y_210_);
v___x_212_ = lean_alloc_ctor(1, 1, 0);
lean_ctor_set(v___x_212_, 0, v___x_211_);
return v___x_212_;
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_evalSmt___boxed(lean_object* v_env_586_, lean_object* v_x_587_){
_start:
{
lean_object* v_res_588_; 
v_res_588_ = lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_evalSmt(v_env_586_, v_x_587_);
lean_dec(v_env_586_);
return v_res_588_;
}
}
lean_object* initialize_Init(uint8_t builtin);
lean_object* initialize_Init(uint8_t builtin);
lean_object* initialize_Cpc_Cpc_SmtSyntax(uint8_t builtin);
void lean_initialize_runtime_module();
static bool _G_initialized = false;
LEAN_EXPORT lean_object* initialize_llmlangLogosBinding_LogosScalarEvaluation(uint8_t builtin) {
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
res = initialize_Cpc_Cpc_SmtSyntax(builtin);
if (lean_io_result_is_error(res)) return res;
lean_dec_ref(res);
return lean_io_result_mk_ok(lean_box(0));
}
#ifdef __cplusplus
}
#endif
