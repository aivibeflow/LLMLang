// Lean compiler output
// Module: SourceWireRefutation
// Imports: public import Init public meta import Init public import SourceQueryEnvelope public import Cpc.Api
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
lean_object* lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_decodeSourceEnvelope(uint8_t, lean_object*, lean_object*, lean_object*, lean_object*, lean_object*);
lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_checkQueryAssumptions(lean_object*, lean_object*);
uint8_t lp_Cpc_Eo_logos__verdict(lean_object*, lean_object*);
lean_object* l_Repr_addAppParen(lean_object*, lean_object*);
lean_object* l_String_quote(lean_object*);
uint8_t lean_nat_dec_le(lean_object*, lean_object*);
lean_object* lean_nat_to_int(lean_object*);
lean_object* lean_obj_tag_nat(lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_RefutationError_ctorIdx___impl(lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_RefutationError_ctorIdx___impl___boxed(lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_RefutationError_ctorElim___redArg(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_RefutationError_ctorElim(lean_object*, lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_RefutationError_ctorElim___boxed(lean_object*, lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_RefutationError_sourceOrWire_elim___redArg(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_RefutationError_sourceOrWire_elim(lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_RefutationError_assumptions_elim___redArg(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_RefutationError_assumptions_elim(lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_RefutationError_checker_elim___redArg(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_RefutationError_checker_elim(lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_RefutationError_incomplete_elim___redArg(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_RefutationError_incomplete_elim(lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_RefutationError_incorrect_elim___redArg(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_RefutationError_incorrect_elim(lean_object*, lean_object*, lean_object*, lean_object*);
static const lean_string_object lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_instReprRefutationError_repr___closed__0_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 56, .m_capacity = 56, .m_length = 55, .m_data = "LLMLang.SourceWireRefutation.RefutationError.incomplete"};
static const lean_object* lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_instReprRefutationError_repr___closed__0 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_instReprRefutationError_repr___closed__0_value;
static const lean_ctor_object lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_instReprRefutationError_repr___closed__1_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 3}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_instReprRefutationError_repr___closed__0_value)}};
static const lean_object* lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_instReprRefutationError_repr___closed__1 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_instReprRefutationError_repr___closed__1_value;
static const lean_string_object lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_instReprRefutationError_repr___closed__2_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 55, .m_capacity = 55, .m_length = 54, .m_data = "LLMLang.SourceWireRefutation.RefutationError.incorrect"};
static const lean_object* lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_instReprRefutationError_repr___closed__2 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_instReprRefutationError_repr___closed__2_value;
static const lean_ctor_object lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_instReprRefutationError_repr___closed__3_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 3}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_instReprRefutationError_repr___closed__2_value)}};
static const lean_object* lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_instReprRefutationError_repr___closed__3 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_instReprRefutationError_repr___closed__3_value;
static const lean_string_object lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_instReprRefutationError_repr___closed__4_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 58, .m_capacity = 58, .m_length = 57, .m_data = "LLMLang.SourceWireRefutation.RefutationError.sourceOrWire"};
static const lean_object* lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_instReprRefutationError_repr___closed__4 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_instReprRefutationError_repr___closed__4_value;
static const lean_ctor_object lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_instReprRefutationError_repr___closed__5_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 3}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_instReprRefutationError_repr___closed__4_value)}};
static const lean_object* lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_instReprRefutationError_repr___closed__5 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_instReprRefutationError_repr___closed__5_value;
static const lean_ctor_object lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_instReprRefutationError_repr___closed__6_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*2 + 0, .m_other = 2, .m_tag = 5}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_instReprRefutationError_repr___closed__5_value),((lean_object*)(((size_t)(1) << 1) | 1))}};
static const lean_object* lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_instReprRefutationError_repr___closed__6 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_instReprRefutationError_repr___closed__6_value;
static lean_once_cell_t lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_instReprRefutationError_repr___closed__7_once = LEAN_ONCE_CELL_INITIALIZER;
static lean_object* lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_instReprRefutationError_repr___closed__7;
static lean_once_cell_t lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_instReprRefutationError_repr___closed__8_once = LEAN_ONCE_CELL_INITIALIZER;
static lean_object* lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_instReprRefutationError_repr___closed__8;
static const lean_string_object lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_instReprRefutationError_repr___closed__9_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 57, .m_capacity = 57, .m_length = 56, .m_data = "LLMLang.SourceWireRefutation.RefutationError.assumptions"};
static const lean_object* lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_instReprRefutationError_repr___closed__9 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_instReprRefutationError_repr___closed__9_value;
static const lean_ctor_object lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_instReprRefutationError_repr___closed__10_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 3}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_instReprRefutationError_repr___closed__9_value)}};
static const lean_object* lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_instReprRefutationError_repr___closed__10 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_instReprRefutationError_repr___closed__10_value;
static const lean_ctor_object lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_instReprRefutationError_repr___closed__11_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*2 + 0, .m_other = 2, .m_tag = 5}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_instReprRefutationError_repr___closed__10_value),((lean_object*)(((size_t)(1) << 1) | 1))}};
static const lean_object* lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_instReprRefutationError_repr___closed__11 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_instReprRefutationError_repr___closed__11_value;
static const lean_string_object lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_instReprRefutationError_repr___closed__12_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 53, .m_capacity = 53, .m_length = 52, .m_data = "LLMLang.SourceWireRefutation.RefutationError.checker"};
static const lean_object* lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_instReprRefutationError_repr___closed__12 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_instReprRefutationError_repr___closed__12_value;
static const lean_ctor_object lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_instReprRefutationError_repr___closed__13_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 3}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_instReprRefutationError_repr___closed__12_value)}};
static const lean_object* lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_instReprRefutationError_repr___closed__13 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_instReprRefutationError_repr___closed__13_value;
static const lean_ctor_object lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_instReprRefutationError_repr___closed__14_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*2 + 0, .m_other = 2, .m_tag = 5}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_instReprRefutationError_repr___closed__13_value),((lean_object*)(((size_t)(1) << 1) | 1))}};
static const lean_object* lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_instReprRefutationError_repr___closed__14 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_instReprRefutationError_repr___closed__14_value;
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_instReprRefutationError_repr(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_instReprRefutationError_repr___boxed(lean_object*, lean_object*);
static const lean_closure_object lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_instReprRefutationError___closed__0_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_closure_object) + sizeof(void*)*0, .m_other = 0, .m_tag = 245}, .m_fun = (void*)lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_instReprRefutationError_repr___boxed, .m_arity = 2, .m_num_fixed = 0, .m_objs = {} };
static const lean_object* lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_instReprRefutationError___closed__0 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_instReprRefutationError___closed__0_value;
LEAN_EXPORT const lean_object* lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_instReprRefutationError = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_instReprRefutationError___closed__0_value;
static const lean_ctor_object lp_llmlangLogosBinding___private_SourceWireRefutation_0__LLMLang_SourceWireRefutation_checkDecodedRefutation___closed__0_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 0}, .m_objs = {((lean_object*)(((size_t)(4) << 1) | 1))}};
static const lean_object* lp_llmlangLogosBinding___private_SourceWireRefutation_0__LLMLang_SourceWireRefutation_checkDecodedRefutation___closed__0 = (const lean_object*)&lp_llmlangLogosBinding___private_SourceWireRefutation_0__LLMLang_SourceWireRefutation_checkDecodedRefutation___closed__0_value;
static const lean_ctor_object lp_llmlangLogosBinding___private_SourceWireRefutation_0__LLMLang_SourceWireRefutation_checkDecodedRefutation___closed__1_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 0}, .m_objs = {((lean_object*)(((size_t)(3) << 1) | 1))}};
static const lean_object* lp_llmlangLogosBinding___private_SourceWireRefutation_0__LLMLang_SourceWireRefutation_checkDecodedRefutation___closed__1 = (const lean_object*)&lp_llmlangLogosBinding___private_SourceWireRefutation_0__LLMLang_SourceWireRefutation_checkDecodedRefutation___closed__1_value;
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SourceWireRefutation_0__LLMLang_SourceWireRefutation_checkDecodedRefutation(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_checkWithEvidence(uint8_t, lean_object*, lean_object*, lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_checkWithEvidence___boxed(lean_object*, lean_object*, lean_object*, lean_object*, lean_object*, lean_object*, lean_object*);
static const lean_ctor_object lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_check___closed__0_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 1}, .m_objs = {((lean_object*)(((size_t)(0) << 1) | 1))}};
static const lean_object* lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_check___closed__0 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_check___closed__0_value;
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_check(uint8_t, lean_object*, lean_object*, lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_check___boxed(lean_object*, lean_object*, lean_object*, lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_RefutationError_ctorIdx___impl(lean_object* v_x_1_){
_start:
{
lean_object* v___x_2_; 
v___x_2_ = lean_obj_tag_nat(v_x_1_);
return v___x_2_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_RefutationError_ctorIdx___impl___boxed(lean_object* v_x_3_){
_start:
{
lean_object* v_res_4_; 
v_res_4_ = lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_RefutationError_ctorIdx___impl(v_x_3_);
lean_dec(v_x_3_);
return v_res_4_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_RefutationError_ctorElim___redArg(lean_object* v_t_5_, lean_object* v_k_6_){
_start:
{
switch(lean_obj_tag(v_t_5_))
{
case 0:
{
lean_object* v_reason_7_; lean_object* v___x_8_; 
v_reason_7_ = lean_ctor_get(v_t_5_, 0);
lean_inc_ref(v_reason_7_);
lean_dec_ref_known(v_t_5_, 1);
v___x_8_ = lean_apply_1(v_k_6_, v_reason_7_);
return v___x_8_;
}
case 1:
{
lean_object* v_reason_9_; lean_object* v___x_10_; 
v_reason_9_ = lean_ctor_get(v_t_5_, 0);
lean_inc_ref(v_reason_9_);
lean_dec_ref_known(v_t_5_, 1);
v___x_10_ = lean_apply_1(v_k_6_, v_reason_9_);
return v___x_10_;
}
case 2:
{
lean_object* v_reason_11_; lean_object* v___x_12_; 
v_reason_11_ = lean_ctor_get(v_t_5_, 0);
lean_inc_ref(v_reason_11_);
lean_dec_ref_known(v_t_5_, 1);
v___x_12_ = lean_apply_1(v_k_6_, v_reason_11_);
return v___x_12_;
}
default: 
{
lean_dec(v_t_5_);
return v_k_6_;
}
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_RefutationError_ctorElim(lean_object* v_motive_13_, lean_object* v_ctorIdx_14_, lean_object* v_t_15_, lean_object* v_h_16_, lean_object* v_k_17_){
_start:
{
lean_object* v___x_18_; 
v___x_18_ = lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_RefutationError_ctorElim___redArg(v_t_15_, v_k_17_);
return v___x_18_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_RefutationError_ctorElim___boxed(lean_object* v_motive_19_, lean_object* v_ctorIdx_20_, lean_object* v_t_21_, lean_object* v_h_22_, lean_object* v_k_23_){
_start:
{
lean_object* v_res_24_; 
v_res_24_ = lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_RefutationError_ctorElim(v_motive_19_, v_ctorIdx_20_, v_t_21_, v_h_22_, v_k_23_);
lean_dec(v_ctorIdx_20_);
return v_res_24_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_RefutationError_sourceOrWire_elim___redArg(lean_object* v_t_25_, lean_object* v_sourceOrWire_26_){
_start:
{
lean_object* v___x_27_; 
v___x_27_ = lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_RefutationError_ctorElim___redArg(v_t_25_, v_sourceOrWire_26_);
return v___x_27_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_RefutationError_sourceOrWire_elim(lean_object* v_motive_28_, lean_object* v_t_29_, lean_object* v_h_30_, lean_object* v_sourceOrWire_31_){
_start:
{
lean_object* v___x_32_; 
v___x_32_ = lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_RefutationError_ctorElim___redArg(v_t_29_, v_sourceOrWire_31_);
return v___x_32_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_RefutationError_assumptions_elim___redArg(lean_object* v_t_33_, lean_object* v_assumptions_34_){
_start:
{
lean_object* v___x_35_; 
v___x_35_ = lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_RefutationError_ctorElim___redArg(v_t_33_, v_assumptions_34_);
return v___x_35_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_RefutationError_assumptions_elim(lean_object* v_motive_36_, lean_object* v_t_37_, lean_object* v_h_38_, lean_object* v_assumptions_39_){
_start:
{
lean_object* v___x_40_; 
v___x_40_ = lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_RefutationError_ctorElim___redArg(v_t_37_, v_assumptions_39_);
return v___x_40_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_RefutationError_checker_elim___redArg(lean_object* v_t_41_, lean_object* v_checker_42_){
_start:
{
lean_object* v___x_43_; 
v___x_43_ = lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_RefutationError_ctorElim___redArg(v_t_41_, v_checker_42_);
return v___x_43_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_RefutationError_checker_elim(lean_object* v_motive_44_, lean_object* v_t_45_, lean_object* v_h_46_, lean_object* v_checker_47_){
_start:
{
lean_object* v___x_48_; 
v___x_48_ = lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_RefutationError_ctorElim___redArg(v_t_45_, v_checker_47_);
return v___x_48_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_RefutationError_incomplete_elim___redArg(lean_object* v_t_49_, lean_object* v_incomplete_50_){
_start:
{
lean_object* v___x_51_; 
v___x_51_ = lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_RefutationError_ctorElim___redArg(v_t_49_, v_incomplete_50_);
return v___x_51_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_RefutationError_incomplete_elim(lean_object* v_motive_52_, lean_object* v_t_53_, lean_object* v_h_54_, lean_object* v_incomplete_55_){
_start:
{
lean_object* v___x_56_; 
v___x_56_ = lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_RefutationError_ctorElim___redArg(v_t_53_, v_incomplete_55_);
return v___x_56_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_RefutationError_incorrect_elim___redArg(lean_object* v_t_57_, lean_object* v_incorrect_58_){
_start:
{
lean_object* v___x_59_; 
v___x_59_ = lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_RefutationError_ctorElim___redArg(v_t_57_, v_incorrect_58_);
return v___x_59_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_RefutationError_incorrect_elim(lean_object* v_motive_60_, lean_object* v_t_61_, lean_object* v_h_62_, lean_object* v_incorrect_63_){
_start:
{
lean_object* v___x_64_; 
v___x_64_ = lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_RefutationError_ctorElim___redArg(v_t_61_, v_incorrect_63_);
return v___x_64_;
}
}
static lean_object* _init_lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_instReprRefutationError_repr___closed__7(void){
_start:
{
lean_object* v___x_77_; lean_object* v___x_78_; 
v___x_77_ = lean_unsigned_to_nat(2u);
v___x_78_ = lean_nat_to_int(v___x_77_);
return v___x_78_;
}
}
static lean_object* _init_lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_instReprRefutationError_repr___closed__8(void){
_start:
{
lean_object* v___x_79_; lean_object* v___x_80_; 
v___x_79_ = lean_unsigned_to_nat(1u);
v___x_80_ = lean_nat_to_int(v___x_79_);
return v___x_80_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_instReprRefutationError_repr(lean_object* v_x_93_, lean_object* v_prec_94_){
_start:
{
lean_object* v___y_96_; lean_object* v___y_103_; 
switch(lean_obj_tag(v_x_93_))
{
case 0:
{
lean_object* v_reason_109_; lean_object* v___x_111_; uint8_t v_isShared_112_; uint8_t v_isSharedCheck_129_; 
v_reason_109_ = lean_ctor_get(v_x_93_, 0);
v_isSharedCheck_129_ = !lean_is_exclusive(v_x_93_);
if (v_isSharedCheck_129_ == 0)
{
v___x_111_ = v_x_93_;
v_isShared_112_ = v_isSharedCheck_129_;
goto v_resetjp_110_;
}
else
{
lean_inc(v_reason_109_);
lean_dec(v_x_93_);
v___x_111_ = lean_box(0);
v_isShared_112_ = v_isSharedCheck_129_;
goto v_resetjp_110_;
}
v_resetjp_110_:
{
lean_object* v___y_114_; lean_object* v___x_125_; uint8_t v___x_126_; 
v___x_125_ = lean_unsigned_to_nat(1024u);
v___x_126_ = lean_nat_dec_le(v___x_125_, v_prec_94_);
if (v___x_126_ == 0)
{
lean_object* v___x_127_; 
v___x_127_ = lean_obj_once(&lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_instReprRefutationError_repr___closed__7, &lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_instReprRefutationError_repr___closed__7_once, _init_lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_instReprRefutationError_repr___closed__7);
v___y_114_ = v___x_127_;
goto v___jp_113_;
}
else
{
lean_object* v___x_128_; 
v___x_128_ = lean_obj_once(&lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_instReprRefutationError_repr___closed__8, &lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_instReprRefutationError_repr___closed__8_once, _init_lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_instReprRefutationError_repr___closed__8);
v___y_114_ = v___x_128_;
goto v___jp_113_;
}
v___jp_113_:
{
lean_object* v___x_115_; lean_object* v___x_116_; lean_object* v___x_118_; 
v___x_115_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_instReprRefutationError_repr___closed__6));
v___x_116_ = l_String_quote(v_reason_109_);
if (v_isShared_112_ == 0)
{
lean_ctor_set_tag(v___x_111_, 3);
lean_ctor_set(v___x_111_, 0, v___x_116_);
v___x_118_ = v___x_111_;
goto v_reusejp_117_;
}
else
{
lean_object* v_reuseFailAlloc_124_; 
v_reuseFailAlloc_124_ = lean_alloc_ctor(3, 1, 0);
lean_ctor_set(v_reuseFailAlloc_124_, 0, v___x_116_);
v___x_118_ = v_reuseFailAlloc_124_;
goto v_reusejp_117_;
}
v_reusejp_117_:
{
lean_object* v___x_119_; lean_object* v___x_120_; uint8_t v___x_121_; lean_object* v___x_122_; lean_object* v___x_123_; 
v___x_119_ = lean_alloc_ctor(5, 2, 0);
lean_ctor_set(v___x_119_, 0, v___x_115_);
lean_ctor_set(v___x_119_, 1, v___x_118_);
lean_inc(v___y_114_);
v___x_120_ = lean_alloc_ctor(4, 2, 0);
lean_ctor_set(v___x_120_, 0, v___y_114_);
lean_ctor_set(v___x_120_, 1, v___x_119_);
v___x_121_ = 0;
v___x_122_ = lean_alloc_ctor(6, 1, 1);
lean_ctor_set(v___x_122_, 0, v___x_120_);
lean_ctor_set_uint8(v___x_122_, sizeof(void*)*1, v___x_121_);
v___x_123_ = l_Repr_addAppParen(v___x_122_, v_prec_94_);
return v___x_123_;
}
}
}
}
case 1:
{
lean_object* v_reason_130_; lean_object* v___x_132_; uint8_t v_isShared_133_; uint8_t v_isSharedCheck_150_; 
v_reason_130_ = lean_ctor_get(v_x_93_, 0);
v_isSharedCheck_150_ = !lean_is_exclusive(v_x_93_);
if (v_isSharedCheck_150_ == 0)
{
v___x_132_ = v_x_93_;
v_isShared_133_ = v_isSharedCheck_150_;
goto v_resetjp_131_;
}
else
{
lean_inc(v_reason_130_);
lean_dec(v_x_93_);
v___x_132_ = lean_box(0);
v_isShared_133_ = v_isSharedCheck_150_;
goto v_resetjp_131_;
}
v_resetjp_131_:
{
lean_object* v___y_135_; lean_object* v___x_146_; uint8_t v___x_147_; 
v___x_146_ = lean_unsigned_to_nat(1024u);
v___x_147_ = lean_nat_dec_le(v___x_146_, v_prec_94_);
if (v___x_147_ == 0)
{
lean_object* v___x_148_; 
v___x_148_ = lean_obj_once(&lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_instReprRefutationError_repr___closed__7, &lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_instReprRefutationError_repr___closed__7_once, _init_lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_instReprRefutationError_repr___closed__7);
v___y_135_ = v___x_148_;
goto v___jp_134_;
}
else
{
lean_object* v___x_149_; 
v___x_149_ = lean_obj_once(&lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_instReprRefutationError_repr___closed__8, &lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_instReprRefutationError_repr___closed__8_once, _init_lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_instReprRefutationError_repr___closed__8);
v___y_135_ = v___x_149_;
goto v___jp_134_;
}
v___jp_134_:
{
lean_object* v___x_136_; lean_object* v___x_137_; lean_object* v___x_139_; 
v___x_136_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_instReprRefutationError_repr___closed__11));
v___x_137_ = l_String_quote(v_reason_130_);
if (v_isShared_133_ == 0)
{
lean_ctor_set_tag(v___x_132_, 3);
lean_ctor_set(v___x_132_, 0, v___x_137_);
v___x_139_ = v___x_132_;
goto v_reusejp_138_;
}
else
{
lean_object* v_reuseFailAlloc_145_; 
v_reuseFailAlloc_145_ = lean_alloc_ctor(3, 1, 0);
lean_ctor_set(v_reuseFailAlloc_145_, 0, v___x_137_);
v___x_139_ = v_reuseFailAlloc_145_;
goto v_reusejp_138_;
}
v_reusejp_138_:
{
lean_object* v___x_140_; lean_object* v___x_141_; uint8_t v___x_142_; lean_object* v___x_143_; lean_object* v___x_144_; 
v___x_140_ = lean_alloc_ctor(5, 2, 0);
lean_ctor_set(v___x_140_, 0, v___x_136_);
lean_ctor_set(v___x_140_, 1, v___x_139_);
lean_inc(v___y_135_);
v___x_141_ = lean_alloc_ctor(4, 2, 0);
lean_ctor_set(v___x_141_, 0, v___y_135_);
lean_ctor_set(v___x_141_, 1, v___x_140_);
v___x_142_ = 0;
v___x_143_ = lean_alloc_ctor(6, 1, 1);
lean_ctor_set(v___x_143_, 0, v___x_141_);
lean_ctor_set_uint8(v___x_143_, sizeof(void*)*1, v___x_142_);
v___x_144_ = l_Repr_addAppParen(v___x_143_, v_prec_94_);
return v___x_144_;
}
}
}
}
case 2:
{
lean_object* v_reason_151_; lean_object* v___x_153_; uint8_t v_isShared_154_; uint8_t v_isSharedCheck_171_; 
v_reason_151_ = lean_ctor_get(v_x_93_, 0);
v_isSharedCheck_171_ = !lean_is_exclusive(v_x_93_);
if (v_isSharedCheck_171_ == 0)
{
v___x_153_ = v_x_93_;
v_isShared_154_ = v_isSharedCheck_171_;
goto v_resetjp_152_;
}
else
{
lean_inc(v_reason_151_);
lean_dec(v_x_93_);
v___x_153_ = lean_box(0);
v_isShared_154_ = v_isSharedCheck_171_;
goto v_resetjp_152_;
}
v_resetjp_152_:
{
lean_object* v___y_156_; lean_object* v___x_167_; uint8_t v___x_168_; 
v___x_167_ = lean_unsigned_to_nat(1024u);
v___x_168_ = lean_nat_dec_le(v___x_167_, v_prec_94_);
if (v___x_168_ == 0)
{
lean_object* v___x_169_; 
v___x_169_ = lean_obj_once(&lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_instReprRefutationError_repr___closed__7, &lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_instReprRefutationError_repr___closed__7_once, _init_lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_instReprRefutationError_repr___closed__7);
v___y_156_ = v___x_169_;
goto v___jp_155_;
}
else
{
lean_object* v___x_170_; 
v___x_170_ = lean_obj_once(&lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_instReprRefutationError_repr___closed__8, &lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_instReprRefutationError_repr___closed__8_once, _init_lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_instReprRefutationError_repr___closed__8);
v___y_156_ = v___x_170_;
goto v___jp_155_;
}
v___jp_155_:
{
lean_object* v___x_157_; lean_object* v___x_158_; lean_object* v___x_160_; 
v___x_157_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_instReprRefutationError_repr___closed__14));
v___x_158_ = l_String_quote(v_reason_151_);
if (v_isShared_154_ == 0)
{
lean_ctor_set_tag(v___x_153_, 3);
lean_ctor_set(v___x_153_, 0, v___x_158_);
v___x_160_ = v___x_153_;
goto v_reusejp_159_;
}
else
{
lean_object* v_reuseFailAlloc_166_; 
v_reuseFailAlloc_166_ = lean_alloc_ctor(3, 1, 0);
lean_ctor_set(v_reuseFailAlloc_166_, 0, v___x_158_);
v___x_160_ = v_reuseFailAlloc_166_;
goto v_reusejp_159_;
}
v_reusejp_159_:
{
lean_object* v___x_161_; lean_object* v___x_162_; uint8_t v___x_163_; lean_object* v___x_164_; lean_object* v___x_165_; 
v___x_161_ = lean_alloc_ctor(5, 2, 0);
lean_ctor_set(v___x_161_, 0, v___x_157_);
lean_ctor_set(v___x_161_, 1, v___x_160_);
lean_inc(v___y_156_);
v___x_162_ = lean_alloc_ctor(4, 2, 0);
lean_ctor_set(v___x_162_, 0, v___y_156_);
lean_ctor_set(v___x_162_, 1, v___x_161_);
v___x_163_ = 0;
v___x_164_ = lean_alloc_ctor(6, 1, 1);
lean_ctor_set(v___x_164_, 0, v___x_162_);
lean_ctor_set_uint8(v___x_164_, sizeof(void*)*1, v___x_163_);
v___x_165_ = l_Repr_addAppParen(v___x_164_, v_prec_94_);
return v___x_165_;
}
}
}
}
case 3:
{
lean_object* v___x_172_; uint8_t v___x_173_; 
v___x_172_ = lean_unsigned_to_nat(1024u);
v___x_173_ = lean_nat_dec_le(v___x_172_, v_prec_94_);
if (v___x_173_ == 0)
{
lean_object* v___x_174_; 
v___x_174_ = lean_obj_once(&lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_instReprRefutationError_repr___closed__7, &lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_instReprRefutationError_repr___closed__7_once, _init_lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_instReprRefutationError_repr___closed__7);
v___y_96_ = v___x_174_;
goto v___jp_95_;
}
else
{
lean_object* v___x_175_; 
v___x_175_ = lean_obj_once(&lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_instReprRefutationError_repr___closed__8, &lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_instReprRefutationError_repr___closed__8_once, _init_lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_instReprRefutationError_repr___closed__8);
v___y_96_ = v___x_175_;
goto v___jp_95_;
}
}
default: 
{
lean_object* v___x_176_; uint8_t v___x_177_; 
v___x_176_ = lean_unsigned_to_nat(1024u);
v___x_177_ = lean_nat_dec_le(v___x_176_, v_prec_94_);
if (v___x_177_ == 0)
{
lean_object* v___x_178_; 
v___x_178_ = lean_obj_once(&lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_instReprRefutationError_repr___closed__7, &lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_instReprRefutationError_repr___closed__7_once, _init_lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_instReprRefutationError_repr___closed__7);
v___y_103_ = v___x_178_;
goto v___jp_102_;
}
else
{
lean_object* v___x_179_; 
v___x_179_ = lean_obj_once(&lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_instReprRefutationError_repr___closed__8, &lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_instReprRefutationError_repr___closed__8_once, _init_lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_instReprRefutationError_repr___closed__8);
v___y_103_ = v___x_179_;
goto v___jp_102_;
}
}
}
v___jp_95_:
{
lean_object* v___x_97_; lean_object* v___x_98_; uint8_t v___x_99_; lean_object* v___x_100_; lean_object* v___x_101_; 
v___x_97_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_instReprRefutationError_repr___closed__1));
lean_inc(v___y_96_);
v___x_98_ = lean_alloc_ctor(4, 2, 0);
lean_ctor_set(v___x_98_, 0, v___y_96_);
lean_ctor_set(v___x_98_, 1, v___x_97_);
v___x_99_ = 0;
v___x_100_ = lean_alloc_ctor(6, 1, 1);
lean_ctor_set(v___x_100_, 0, v___x_98_);
lean_ctor_set_uint8(v___x_100_, sizeof(void*)*1, v___x_99_);
v___x_101_ = l_Repr_addAppParen(v___x_100_, v_prec_94_);
return v___x_101_;
}
v___jp_102_:
{
lean_object* v___x_104_; lean_object* v___x_105_; uint8_t v___x_106_; lean_object* v___x_107_; lean_object* v___x_108_; 
v___x_104_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_instReprRefutationError_repr___closed__3));
lean_inc(v___y_103_);
v___x_105_ = lean_alloc_ctor(4, 2, 0);
lean_ctor_set(v___x_105_, 0, v___y_103_);
lean_ctor_set(v___x_105_, 1, v___x_104_);
v___x_106_ = 0;
v___x_107_ = lean_alloc_ctor(6, 1, 1);
lean_ctor_set(v___x_107_, 0, v___x_105_);
lean_ctor_set_uint8(v___x_107_, sizeof(void*)*1, v___x_106_);
v___x_108_ = l_Repr_addAppParen(v___x_107_, v_prec_94_);
return v___x_108_;
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_instReprRefutationError_repr___boxed(lean_object* v_x_180_, lean_object* v_prec_181_){
_start:
{
lean_object* v_res_182_; 
v_res_182_ = lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_instReprRefutationError_repr(v_x_180_, v_prec_181_);
lean_dec(v_prec_181_);
return v_res_182_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SourceWireRefutation_0__LLMLang_SourceWireRefutation_checkDecodedRefutation(lean_object* v_source_189_, lean_object* v_proof_190_){
_start:
{
if (lean_obj_tag(v_source_189_) == 0)
{
lean_object* v_a_191_; lean_object* v___x_193_; uint8_t v_isShared_194_; uint8_t v_isSharedCheck_199_; 
lean_dec_ref(v_proof_190_);
v_a_191_ = lean_ctor_get(v_source_189_, 0);
v_isSharedCheck_199_ = !lean_is_exclusive(v_source_189_);
if (v_isSharedCheck_199_ == 0)
{
v___x_193_ = v_source_189_;
v_isShared_194_ = v_isSharedCheck_199_;
goto v_resetjp_192_;
}
else
{
lean_inc(v_a_191_);
lean_dec(v_source_189_);
v___x_193_ = lean_box(0);
v_isShared_194_ = v_isSharedCheck_199_;
goto v_resetjp_192_;
}
v_resetjp_192_:
{
lean_object* v___x_195_; lean_object* v___x_197_; 
v___x_195_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v___x_195_, 0, v_a_191_);
if (v_isShared_194_ == 0)
{
lean_ctor_set(v___x_193_, 0, v___x_195_);
v___x_197_ = v___x_193_;
goto v_reusejp_196_;
}
else
{
lean_object* v_reuseFailAlloc_198_; 
v_reuseFailAlloc_198_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v_reuseFailAlloc_198_, 0, v___x_195_);
v___x_197_ = v_reuseFailAlloc_198_;
goto v_reusejp_196_;
}
v_reusejp_196_:
{
return v___x_197_;
}
}
}
else
{
lean_object* v_a_200_; lean_object* v___x_201_; 
v_a_200_ = lean_ctor_get(v_source_189_, 0);
lean_inc_n(v_a_200_, 2);
lean_dec_ref_known(v_source_189_, 1);
v___x_201_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_checkQueryAssumptions(v_proof_190_, v_a_200_);
if (lean_obj_tag(v___x_201_) == 0)
{
lean_object* v_a_202_; lean_object* v___x_204_; uint8_t v_isShared_205_; uint8_t v_isSharedCheck_210_; 
lean_dec(v_a_200_);
v_a_202_ = lean_ctor_get(v___x_201_, 0);
v_isSharedCheck_210_ = !lean_is_exclusive(v___x_201_);
if (v_isSharedCheck_210_ == 0)
{
v___x_204_ = v___x_201_;
v_isShared_205_ = v_isSharedCheck_210_;
goto v_resetjp_203_;
}
else
{
lean_inc(v_a_202_);
lean_dec(v___x_201_);
v___x_204_ = lean_box(0);
v_isShared_205_ = v_isSharedCheck_210_;
goto v_resetjp_203_;
}
v_resetjp_203_:
{
lean_object* v___x_206_; lean_object* v___x_208_; 
v___x_206_ = lean_alloc_ctor(1, 1, 0);
lean_ctor_set(v___x_206_, 0, v_a_202_);
if (v_isShared_205_ == 0)
{
lean_ctor_set(v___x_204_, 0, v___x_206_);
v___x_208_ = v___x_204_;
goto v_reusejp_207_;
}
else
{
lean_object* v_reuseFailAlloc_209_; 
v_reuseFailAlloc_209_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v_reuseFailAlloc_209_, 0, v___x_206_);
v___x_208_ = v_reuseFailAlloc_209_;
goto v_reusejp_207_;
}
v_reusejp_207_:
{
return v___x_208_;
}
}
}
else
{
lean_object* v_a_211_; lean_object* v___x_213_; uint8_t v_isShared_214_; uint8_t v_isSharedCheck_225_; 
v_a_211_ = lean_ctor_get(v___x_201_, 0);
v_isSharedCheck_225_ = !lean_is_exclusive(v___x_201_);
if (v_isSharedCheck_225_ == 0)
{
v___x_213_ = v___x_201_;
v_isShared_214_ = v_isSharedCheck_225_;
goto v_resetjp_212_;
}
else
{
lean_inc(v_a_211_);
lean_dec(v___x_201_);
v___x_213_ = lean_box(0);
v_isShared_214_ = v_isSharedCheck_225_;
goto v_resetjp_212_;
}
v_resetjp_212_:
{
lean_object* v_parsed_215_; lean_object* v_assumptions_216_; lean_object* v_commands_217_; uint8_t v___x_218_; 
v_parsed_215_ = lean_ctor_get(v_a_211_, 0);
v_assumptions_216_ = lean_ctor_get(v_parsed_215_, 0);
v_commands_217_ = lean_ctor_get(v_parsed_215_, 1);
lean_inc(v_commands_217_);
lean_inc(v_assumptions_216_);
v___x_218_ = lp_Cpc_Eo_logos__verdict(v_assumptions_216_, v_commands_217_);
switch(v___x_218_)
{
case 0:
{
lean_object* v___x_219_; lean_object* v___x_221_; 
v___x_219_ = lean_alloc_ctor(0, 2, 0);
lean_ctor_set(v___x_219_, 0, v_a_200_);
lean_ctor_set(v___x_219_, 1, v_a_211_);
if (v_isShared_214_ == 0)
{
lean_ctor_set(v___x_213_, 0, v___x_219_);
v___x_221_ = v___x_213_;
goto v_reusejp_220_;
}
else
{
lean_object* v_reuseFailAlloc_222_; 
v_reuseFailAlloc_222_ = lean_alloc_ctor(1, 1, 0);
lean_ctor_set(v_reuseFailAlloc_222_, 0, v___x_219_);
v___x_221_ = v_reuseFailAlloc_222_;
goto v_reusejp_220_;
}
v_reusejp_220_:
{
return v___x_221_;
}
}
case 1:
{
lean_object* v___x_223_; 
lean_del_object(v___x_213_);
lean_dec(v_a_211_);
lean_dec(v_a_200_);
v___x_223_ = ((lean_object*)(lp_llmlangLogosBinding___private_SourceWireRefutation_0__LLMLang_SourceWireRefutation_checkDecodedRefutation___closed__0));
return v___x_223_;
}
default: 
{
lean_object* v___x_224_; 
lean_del_object(v___x_213_);
lean_dec(v_a_211_);
lean_dec(v_a_200_);
v___x_224_ = ((lean_object*)(lp_llmlangLogosBinding___private_SourceWireRefutation_0__LLMLang_SourceWireRefutation_checkDecodedRefutation___closed__1));
return v___x_224_;
}
}
}
}
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_checkWithEvidence(uint8_t v_sort_226_, lean_object* v_program_227_, lean_object* v_contract_228_, lean_object* v_scope_229_, lean_object* v_factor_230_, lean_object* v_wire_231_, lean_object* v_proof_232_){
_start:
{
lean_object* v___x_233_; lean_object* v___x_234_; 
v___x_233_ = lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_decodeSourceEnvelope(v_sort_226_, v_program_227_, v_contract_228_, v_scope_229_, v_factor_230_, v_wire_231_);
v___x_234_ = lp_llmlangLogosBinding___private_SourceWireRefutation_0__LLMLang_SourceWireRefutation_checkDecodedRefutation(v___x_233_, v_proof_232_);
return v___x_234_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_checkWithEvidence___boxed(lean_object* v_sort_235_, lean_object* v_program_236_, lean_object* v_contract_237_, lean_object* v_scope_238_, lean_object* v_factor_239_, lean_object* v_wire_240_, lean_object* v_proof_241_){
_start:
{
uint8_t v_sort_boxed_242_; lean_object* v_res_243_; 
v_sort_boxed_242_ = lean_unbox(v_sort_235_);
v_res_243_ = lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_checkWithEvidence(v_sort_boxed_242_, v_program_236_, v_contract_237_, v_scope_238_, v_factor_239_, v_wire_240_, v_proof_241_);
return v_res_243_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_check(uint8_t v_sort_246_, lean_object* v_program_247_, lean_object* v_contract_248_, lean_object* v_scope_249_, lean_object* v_factor_250_, lean_object* v_wire_251_, lean_object* v_proof_252_){
_start:
{
lean_object* v___x_253_; 
v___x_253_ = lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_checkWithEvidence(v_sort_246_, v_program_247_, v_contract_248_, v_scope_249_, v_factor_250_, v_wire_251_, v_proof_252_);
if (lean_obj_tag(v___x_253_) == 0)
{
lean_object* v_a_254_; lean_object* v___x_256_; uint8_t v_isShared_257_; uint8_t v_isSharedCheck_261_; 
v_a_254_ = lean_ctor_get(v___x_253_, 0);
v_isSharedCheck_261_ = !lean_is_exclusive(v___x_253_);
if (v_isSharedCheck_261_ == 0)
{
v___x_256_ = v___x_253_;
v_isShared_257_ = v_isSharedCheck_261_;
goto v_resetjp_255_;
}
else
{
lean_inc(v_a_254_);
lean_dec(v___x_253_);
v___x_256_ = lean_box(0);
v_isShared_257_ = v_isSharedCheck_261_;
goto v_resetjp_255_;
}
v_resetjp_255_:
{
lean_object* v___x_259_; 
if (v_isShared_257_ == 0)
{
v___x_259_ = v___x_256_;
goto v_reusejp_258_;
}
else
{
lean_object* v_reuseFailAlloc_260_; 
v_reuseFailAlloc_260_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v_reuseFailAlloc_260_, 0, v_a_254_);
v___x_259_ = v_reuseFailAlloc_260_;
goto v_reusejp_258_;
}
v_reusejp_258_:
{
return v___x_259_;
}
}
}
else
{
lean_object* v___x_262_; 
lean_dec_ref_known(v___x_253_, 1);
v___x_262_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_check___closed__0));
return v___x_262_;
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_check___boxed(lean_object* v_sort_263_, lean_object* v_program_264_, lean_object* v_contract_265_, lean_object* v_scope_266_, lean_object* v_factor_267_, lean_object* v_wire_268_, lean_object* v_proof_269_){
_start:
{
uint8_t v_sort_boxed_270_; lean_object* v_res_271_; 
v_sort_boxed_270_ = lean_unbox(v_sort_263_);
v_res_271_ = lp_llmlangLogosBinding_LLMLang_SourceWireRefutation_check(v_sort_boxed_270_, v_program_264_, v_contract_265_, v_scope_266_, v_factor_267_, v_wire_268_, v_proof_269_);
return v_res_271_;
}
}
lean_object* initialize_Init(uint8_t builtin);
lean_object* initialize_Init(uint8_t builtin);
lean_object* initialize_llmlangLogosBinding_SourceQueryEnvelope(uint8_t builtin);
lean_object* initialize_Cpc_Cpc_Api(uint8_t builtin);
void lean_initialize();
static bool _G_initialized = false;
LEAN_EXPORT lean_object* initialize_llmlangLogosBinding_SourceWireRefutation(uint8_t builtin) {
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
res = initialize_llmlangLogosBinding_SourceQueryEnvelope(builtin);
if (lean_io_result_is_error(res)) return res;
lean_dec_ref(res);
res = initialize_Cpc_Cpc_Api(builtin);
if (lean_io_result_is_error(res)) return res;
lean_dec_ref(res);
return lean_io_result_mk_ok(lean_box(0));
}
#ifdef __cplusplus
}
#endif
