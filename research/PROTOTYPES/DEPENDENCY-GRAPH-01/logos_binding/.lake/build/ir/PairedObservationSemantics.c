// Lean compiler output
// Module: PairedObservationSemantics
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
uint8_t lean_int_dec_eq(lean_object*, lean_object*);
lean_object* l_List_reverse___redArg(lean_object*);
uint8_t lp_llmlangLogosBinding_LLMLang_ProgramObservationSemantics_ObservationPath_active___redArg(lean_object*, lean_object*);
lean_object* lp_llmlangLogosBinding_LLMLang_ProgramObservationSemantics_Observation_denote___redArg(uint8_t, lean_object*, lean_object*);
lean_object* lp_llmlangLogosBinding_LLMLang_SymbolicCommandSemantics_SymbolicState_initial(lean_object*);
lean_object* lp_llmlangLogosBinding_LLMLang_SymbolicCommandSemantics_SymbolicState_denote(lean_object*, lean_object*);
lean_object* lp_llmlangLogosBinding_LLMLang_ProgramObservationSemantics_observeProgram(uint8_t, lean_object*, lean_object*, lean_object*);
uint8_t lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableWellFormed__1(lean_object*);
lean_object* lp_llmlangLogosBinding_List_find_x3f___at___00LLMLang_SourceSyntax_lookupDeclaration_spec__0(lean_object*, lean_object*);
lean_object* lean_obj_tag_nat(lean_object*);
uint8_t lean_nat_dec_eq(lean_object*, lean_object*);
uint8_t lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableAllows(lean_object*, uint8_t, lean_object*);
uint8_t l_List_elem___redArg(lean_object*, lean_object*, lean_object*);
lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_instBEqVariableId_beq___boxed(lean_object*, lean_object*);
uint8_t l_List_decidableBAll___redArg(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_PairedObservationSemantics_resolveInputFactor(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_PairedObservationSemantics_resolveInputFactor___boxed(lean_object*, lean_object*);
LEAN_EXPORT uint8_t lp_llmlangLogosBinding_LLMLang_PairedObservationSemantics_instDecidableEqValue__pairedObservationSemantics___redArg(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_PairedObservationSemantics_instDecidableEqValue__pairedObservationSemantics___redArg___boxed(lean_object*, lean_object*);
LEAN_EXPORT uint8_t lp_llmlangLogosBinding_LLMLang_PairedObservationSemantics_instDecidableEqValue__pairedObservationSemantics(uint8_t, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_PairedObservationSemantics_instDecidableEqValue__pairedObservationSemantics___boxed(lean_object*, lean_object*, lean_object*);
LEAN_EXPORT uint8_t lp_llmlangLogosBinding_LLMLang_PairedObservationSemantics_instDecidableAgreeOnOtherSlots___lam__0(lean_object*, lean_object*, lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_PairedObservationSemantics_instDecidableAgreeOnOtherSlots___lam__0___boxed(lean_object*, lean_object*, lean_object*, lean_object*, lean_object*, lean_object*);
static const lean_closure_object lp_llmlangLogosBinding_LLMLang_PairedObservationSemantics_instDecidableAgreeOnOtherSlots___closed__0_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_closure_object) + sizeof(void*)*0, .m_other = 0, .m_tag = 245}, .m_fun = (void*)lp_llmlangLogosBinding_LLMLang_SourceSyntax_instBEqVariableId_beq___boxed, .m_arity = 2, .m_num_fixed = 0, .m_objs = {} };
static const lean_object* lp_llmlangLogosBinding_LLMLang_PairedObservationSemantics_instDecidableAgreeOnOtherSlots___closed__0 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_PairedObservationSemantics_instDecidableAgreeOnOtherSlots___closed__0_value;
LEAN_EXPORT uint8_t lp_llmlangLogosBinding_LLMLang_PairedObservationSemantics_instDecidableAgreeOnOtherSlots(lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_PairedObservationSemantics_instDecidableAgreeOnOtherSlots___boxed(lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_PairedObservationSemantics_PairedValuations_check(lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_PairedObservationSemantics_PairedValuations_leftInitial___redArg(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_PairedObservationSemantics_PairedValuations_leftInitial(lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_PairedObservationSemantics_PairedValuations_leftInitial___boxed(lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_PairedObservationSemantics_PairedValuations_rightInitial___redArg(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_PairedObservationSemantics_PairedValuations_rightInitial(lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_PairedObservationSemantics_PairedValuations_rightInitial___boxed(lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_PairedObservationSemantics_observeConcretePair___redArg(uint8_t, lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_PairedObservationSemantics_observeConcretePair___redArg___boxed(lean_object*, lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_PairedObservationSemantics_observeConcretePair(uint8_t, lean_object*, lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_PairedObservationSemantics_observeConcretePair___boxed(lean_object*, lean_object*, lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_filterTR_loop___at___00__private_PairedObservationSemantics_0__LLMLang_PairedObservationSemantics_observeActivePath_spec__0___redArg(lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_mapTR_loop___at___00__private_PairedObservationSemantics_0__LLMLang_PairedObservationSemantics_observeActivePath_spec__1___redArg(uint8_t, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_mapTR_loop___at___00__private_PairedObservationSemantics_0__LLMLang_PairedObservationSemantics_observeActivePath_spec__1___redArg___boxed(lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_PairedObservationSemantics_0__LLMLang_PairedObservationSemantics_observeActivePath(uint8_t, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_PairedObservationSemantics_0__LLMLang_PairedObservationSemantics_observeActivePath___boxed(lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_filterTR_loop___at___00__private_PairedObservationSemantics_0__LLMLang_PairedObservationSemantics_observeActivePath_spec__0(uint8_t, lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_filterTR_loop___at___00__private_PairedObservationSemantics_0__LLMLang_PairedObservationSemantics_observeActivePath_spec__0___boxed(lean_object*, lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_mapTR_loop___at___00__private_PairedObservationSemantics_0__LLMLang_PairedObservationSemantics_observeActivePath_spec__1(uint8_t, lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_mapTR_loop___at___00__private_PairedObservationSemantics_0__LLMLang_PairedObservationSemantics_observeActivePath_spec__1___boxed(lean_object*, lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_PairedObservationSemantics_observeSymbolicPair___redArg(uint8_t, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_PairedObservationSemantics_observeSymbolicPair___redArg___boxed(lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_PairedObservationSemantics_observeSymbolicPair(uint8_t, lean_object*, lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_PairedObservationSemantics_observeSymbolicPair___boxed(lean_object*, lean_object*, lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_PairedObservationSemantics_resolveInputFactor(lean_object* v_scope_1_, lean_object* v_factor_2_){
_start:
{
uint8_t v___x_3_; 
lean_inc_ref(v_scope_1_);
v___x_3_ = lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableWellFormed__1(v_scope_1_);
if (v___x_3_ == 0)
{
lean_object* v___x_4_; 
lean_dec_ref(v_scope_1_);
v___x_4_ = lean_box(0);
return v___x_4_;
}
else
{
lean_object* v_context_5_; lean_object* v___x_6_; 
v_context_5_ = lean_ctor_get(v_scope_1_, 0);
v___x_6_ = lp_llmlangLogosBinding_List_find_x3f___at___00LLMLang_SourceSyntax_lookupDeclaration_spec__0(v_factor_2_, v_context_5_);
if (lean_obj_tag(v___x_6_) == 0)
{
lean_dec_ref(v_scope_1_);
return v___x_6_;
}
else
{
lean_object* v_val_7_; uint8_t v_role_8_; lean_object* v___x_9_; lean_object* v___x_10_; lean_object* v___x_11_; uint8_t v___x_12_; 
v_val_7_ = lean_ctor_get(v___x_6_, 0);
v_role_8_ = lean_ctor_get_uint8(v_val_7_, sizeof(void*)*2);
v___x_9_ = lean_box(v_role_8_);
v___x_10_ = lean_obj_tag_nat(v___x_9_);
lean_dec(v___x_9_);
v___x_11_ = lean_unsigned_to_nat(0u);
v___x_12_ = lean_nat_dec_eq(v___x_10_, v___x_11_);
if (v___x_12_ == 0)
{
lean_object* v___x_13_; 
lean_dec_ref_known(v___x_6_, 1);
lean_dec_ref(v_scope_1_);
v___x_13_ = lean_box(0);
return v___x_13_;
}
else
{
uint8_t v___x_14_; uint8_t v___x_15_; 
v___x_14_ = 0;
lean_inc(v_val_7_);
v___x_15_ = lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableAllows(v_scope_1_, v___x_14_, v_val_7_);
if (v___x_15_ == 0)
{
lean_object* v___x_16_; 
lean_dec_ref_known(v___x_6_, 1);
v___x_16_ = lean_box(0);
return v___x_16_;
}
else
{
return v___x_6_;
}
}
}
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_PairedObservationSemantics_resolveInputFactor___boxed(lean_object* v_scope_17_, lean_object* v_factor_18_){
_start:
{
lean_object* v_res_19_; 
v_res_19_ = lp_llmlangLogosBinding_LLMLang_PairedObservationSemantics_resolveInputFactor(v_scope_17_, v_factor_18_);
lean_dec(v_factor_18_);
return v_res_19_;
}
}
LEAN_EXPORT uint8_t lp_llmlangLogosBinding_LLMLang_PairedObservationSemantics_instDecidableEqValue__pairedObservationSemantics___redArg(lean_object* v_left_20_, lean_object* v_right_21_){
_start:
{
if (lean_obj_tag(v_left_20_) == 0)
{
lean_object* v_l_22_; lean_object* v_r_23_; uint8_t v___x_24_; 
v_l_22_ = lean_ctor_get(v_left_20_, 0);
v_r_23_ = lean_ctor_get(v_right_21_, 0);
v___x_24_ = lean_int_dec_eq(v_l_22_, v_r_23_);
return v___x_24_;
}
else
{
uint8_t v_r_25_; 
v_r_25_ = lean_ctor_get_uint8(v_right_21_, 0);
if (v_r_25_ == 0)
{
uint8_t v_l_26_; 
v_l_26_ = lean_ctor_get_uint8(v_left_20_, 0);
if (v_l_26_ == 0)
{
uint8_t v___x_27_; 
v___x_27_ = 1;
return v___x_27_;
}
else
{
return v_r_25_;
}
}
else
{
uint8_t v_l_28_; 
v_l_28_ = lean_ctor_get_uint8(v_left_20_, 0);
return v_l_28_;
}
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_PairedObservationSemantics_instDecidableEqValue__pairedObservationSemantics___redArg___boxed(lean_object* v_left_29_, lean_object* v_right_30_){
_start:
{
uint8_t v_res_31_; lean_object* v_r_32_; 
v_res_31_ = lp_llmlangLogosBinding_LLMLang_PairedObservationSemantics_instDecidableEqValue__pairedObservationSemantics___redArg(v_left_29_, v_right_30_);
lean_dec_ref(v_right_30_);
lean_dec_ref(v_left_29_);
v_r_32_ = lean_box(v_res_31_);
return v_r_32_;
}
}
LEAN_EXPORT uint8_t lp_llmlangLogosBinding_LLMLang_PairedObservationSemantics_instDecidableEqValue__pairedObservationSemantics(uint8_t v_sort_33_, lean_object* v_left_34_, lean_object* v_right_35_){
_start:
{
uint8_t v___x_36_; 
v___x_36_ = lp_llmlangLogosBinding_LLMLang_PairedObservationSemantics_instDecidableEqValue__pairedObservationSemantics___redArg(v_left_34_, v_right_35_);
return v___x_36_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_PairedObservationSemantics_instDecidableEqValue__pairedObservationSemantics___boxed(lean_object* v_sort_37_, lean_object* v_left_38_, lean_object* v_right_39_){
_start:
{
uint8_t v_sort_boxed_40_; uint8_t v_res_41_; lean_object* v_r_42_; 
v_sort_boxed_40_ = lean_unbox(v_sort_37_);
v_res_41_ = lp_llmlangLogosBinding_LLMLang_PairedObservationSemantics_instDecidableEqValue__pairedObservationSemantics(v_sort_boxed_40_, v_left_38_, v_right_39_);
lean_dec_ref(v_right_39_);
lean_dec_ref(v_left_38_);
v_r_42_ = lean_box(v_res_41_);
return v_r_42_;
}
}
LEAN_EXPORT uint8_t lp_llmlangLogosBinding_LLMLang_PairedObservationSemantics_instDecidableAgreeOnOtherSlots___lam__0(lean_object* v___x_43_, lean_object* v_initialized_44_, lean_object* v_factor_45_, lean_object* v_left_46_, lean_object* v_right_47_, lean_object* v_a_48_){
_start:
{
lean_object* v_id_49_; lean_object* v_sourceName_50_; uint8_t v_sort_51_; uint8_t v___x_52_; 
v_id_49_ = lean_ctor_get(v_a_48_, 0);
lean_inc_n(v_id_49_, 2);
v_sourceName_50_ = lean_ctor_get(v_a_48_, 1);
lean_inc_ref(v_sourceName_50_);
v_sort_51_ = lean_ctor_get_uint8(v_a_48_, sizeof(void*)*2 + 1);
lean_dec_ref(v_a_48_);
v___x_52_ = l_List_elem___redArg(v___x_43_, v_id_49_, v_initialized_44_);
if (v___x_52_ == 0)
{
uint8_t v___x_53_; 
lean_dec_ref(v_sourceName_50_);
lean_dec(v_id_49_);
lean_dec_ref(v_right_47_);
lean_dec_ref(v_left_46_);
v___x_53_ = 1;
return v___x_53_;
}
else
{
uint8_t v___x_54_; 
v___x_54_ = lean_nat_dec_eq(v_id_49_, v_factor_45_);
lean_dec(v_id_49_);
if (v___x_54_ == 0)
{
lean_object* v___x_55_; lean_object* v___x_56_; lean_object* v___x_57_; lean_object* v___x_58_; uint8_t v___x_59_; 
v___x_55_ = lean_box(v_sort_51_);
lean_inc_ref(v_sourceName_50_);
v___x_56_ = lean_apply_2(v_left_46_, v_sourceName_50_, v___x_55_);
v___x_57_ = lean_box(v_sort_51_);
v___x_58_ = lean_apply_2(v_right_47_, v_sourceName_50_, v___x_57_);
v___x_59_ = lp_llmlangLogosBinding_LLMLang_PairedObservationSemantics_instDecidableEqValue__pairedObservationSemantics___redArg(v___x_56_, v___x_58_);
lean_dec_ref(v___x_58_);
lean_dec_ref(v___x_56_);
return v___x_59_;
}
else
{
lean_dec_ref(v_sourceName_50_);
lean_dec_ref(v_right_47_);
lean_dec_ref(v_left_46_);
return v___x_52_;
}
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_PairedObservationSemantics_instDecidableAgreeOnOtherSlots___lam__0___boxed(lean_object* v___x_60_, lean_object* v_initialized_61_, lean_object* v_factor_62_, lean_object* v_left_63_, lean_object* v_right_64_, lean_object* v_a_65_){
_start:
{
uint8_t v_res_66_; lean_object* v_r_67_; 
v_res_66_ = lp_llmlangLogosBinding_LLMLang_PairedObservationSemantics_instDecidableAgreeOnOtherSlots___lam__0(v___x_60_, v_initialized_61_, v_factor_62_, v_left_63_, v_right_64_, v_a_65_);
lean_dec(v_factor_62_);
v_r_67_ = lean_box(v_res_66_);
return v_r_67_;
}
}
LEAN_EXPORT uint8_t lp_llmlangLogosBinding_LLMLang_PairedObservationSemantics_instDecidableAgreeOnOtherSlots(lean_object* v_scope_69_, lean_object* v_factor_70_, lean_object* v_left_71_, lean_object* v_right_72_){
_start:
{
lean_object* v_context_73_; lean_object* v_initialized_74_; lean_object* v___x_75_; lean_object* v___f_76_; uint8_t v___x_77_; 
v_context_73_ = lean_ctor_get(v_scope_69_, 0);
lean_inc(v_context_73_);
v_initialized_74_ = lean_ctor_get(v_scope_69_, 2);
lean_inc(v_initialized_74_);
lean_dec_ref(v_scope_69_);
v___x_75_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_PairedObservationSemantics_instDecidableAgreeOnOtherSlots___closed__0));
v___f_76_ = lean_alloc_closure((void*)(lp_llmlangLogosBinding_LLMLang_PairedObservationSemantics_instDecidableAgreeOnOtherSlots___lam__0___boxed), 6, 5);
lean_closure_set(v___f_76_, 0, v___x_75_);
lean_closure_set(v___f_76_, 1, v_initialized_74_);
lean_closure_set(v___f_76_, 2, v_factor_70_);
lean_closure_set(v___f_76_, 3, v_left_71_);
lean_closure_set(v___f_76_, 4, v_right_72_);
v___x_77_ = l_List_decidableBAll___redArg(v___f_76_, v_context_73_);
return v___x_77_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_PairedObservationSemantics_instDecidableAgreeOnOtherSlots___boxed(lean_object* v_scope_78_, lean_object* v_factor_79_, lean_object* v_left_80_, lean_object* v_right_81_){
_start:
{
uint8_t v_res_82_; lean_object* v_r_83_; 
v_res_82_ = lp_llmlangLogosBinding_LLMLang_PairedObservationSemantics_instDecidableAgreeOnOtherSlots(v_scope_78_, v_factor_79_, v_left_80_, v_right_81_);
v_r_83_ = lean_box(v_res_82_);
return v_r_83_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_PairedObservationSemantics_PairedValuations_check(lean_object* v_scope_84_, lean_object* v_factor_85_, lean_object* v_left_86_, lean_object* v_right_87_){
_start:
{
lean_object* v___x_88_; 
lean_inc_ref(v_scope_84_);
v___x_88_ = lp_llmlangLogosBinding_LLMLang_PairedObservationSemantics_resolveInputFactor(v_scope_84_, v_factor_85_);
if (lean_obj_tag(v___x_88_) == 0)
{
lean_object* v___x_89_; 
lean_dec_ref(v_right_87_);
lean_dec_ref(v_left_86_);
lean_dec(v_factor_85_);
lean_dec_ref(v_scope_84_);
v___x_89_ = lean_box(0);
return v___x_89_;
}
else
{
lean_object* v___x_91_; uint8_t v_isShared_92_; uint8_t v_isSharedCheck_99_; 
v_isSharedCheck_99_ = !lean_is_exclusive(v___x_88_);
if (v_isSharedCheck_99_ == 0)
{
lean_object* v_unused_100_; 
v_unused_100_ = lean_ctor_get(v___x_88_, 0);
lean_dec(v_unused_100_);
v___x_91_ = v___x_88_;
v_isShared_92_ = v_isSharedCheck_99_;
goto v_resetjp_90_;
}
else
{
lean_dec(v___x_88_);
v___x_91_ = lean_box(0);
v_isShared_92_ = v_isSharedCheck_99_;
goto v_resetjp_90_;
}
v_resetjp_90_:
{
uint8_t v___x_93_; 
lean_inc_ref(v_right_87_);
lean_inc_ref(v_left_86_);
v___x_93_ = lp_llmlangLogosBinding_LLMLang_PairedObservationSemantics_instDecidableAgreeOnOtherSlots(v_scope_84_, v_factor_85_, v_left_86_, v_right_87_);
if (v___x_93_ == 0)
{
lean_object* v___x_94_; 
lean_del_object(v___x_91_);
lean_dec_ref(v_right_87_);
lean_dec_ref(v_left_86_);
v___x_94_ = lean_box(0);
return v___x_94_;
}
else
{
lean_object* v___x_95_; lean_object* v___x_97_; 
v___x_95_ = lean_alloc_ctor(0, 2, 0);
lean_ctor_set(v___x_95_, 0, v_left_86_);
lean_ctor_set(v___x_95_, 1, v_right_87_);
if (v_isShared_92_ == 0)
{
lean_ctor_set(v___x_91_, 0, v___x_95_);
v___x_97_ = v___x_91_;
goto v_reusejp_96_;
}
else
{
lean_object* v_reuseFailAlloc_98_; 
v_reuseFailAlloc_98_ = lean_alloc_ctor(1, 1, 0);
lean_ctor_set(v_reuseFailAlloc_98_, 0, v___x_95_);
v___x_97_ = v_reuseFailAlloc_98_;
goto v_reusejp_96_;
}
v_reusejp_96_:
{
return v___x_97_;
}
}
}
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_PairedObservationSemantics_PairedValuations_leftInitial___redArg(lean_object* v_scope_101_, lean_object* v_pair_102_){
_start:
{
lean_object* v_left_103_; lean_object* v___x_104_; lean_object* v___x_105_; 
v_left_103_ = lean_ctor_get(v_pair_102_, 0);
lean_inc_ref(v_left_103_);
lean_dec_ref(v_pair_102_);
v___x_104_ = lp_llmlangLogosBinding_LLMLang_SymbolicCommandSemantics_SymbolicState_initial(v_scope_101_);
v___x_105_ = lp_llmlangLogosBinding_LLMLang_SymbolicCommandSemantics_SymbolicState_denote(v___x_104_, v_left_103_);
return v___x_105_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_PairedObservationSemantics_PairedValuations_leftInitial(lean_object* v_scope_106_, lean_object* v_factor_107_, lean_object* v_pair_108_){
_start:
{
lean_object* v___x_109_; 
v___x_109_ = lp_llmlangLogosBinding_LLMLang_PairedObservationSemantics_PairedValuations_leftInitial___redArg(v_scope_106_, v_pair_108_);
return v___x_109_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_PairedObservationSemantics_PairedValuations_leftInitial___boxed(lean_object* v_scope_110_, lean_object* v_factor_111_, lean_object* v_pair_112_){
_start:
{
lean_object* v_res_113_; 
v_res_113_ = lp_llmlangLogosBinding_LLMLang_PairedObservationSemantics_PairedValuations_leftInitial(v_scope_110_, v_factor_111_, v_pair_112_);
lean_dec(v_factor_111_);
return v_res_113_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_PairedObservationSemantics_PairedValuations_rightInitial___redArg(lean_object* v_scope_114_, lean_object* v_pair_115_){
_start:
{
lean_object* v_right_116_; lean_object* v___x_117_; lean_object* v___x_118_; 
v_right_116_ = lean_ctor_get(v_pair_115_, 1);
lean_inc_ref(v_right_116_);
lean_dec_ref(v_pair_115_);
v___x_117_ = lp_llmlangLogosBinding_LLMLang_SymbolicCommandSemantics_SymbolicState_initial(v_scope_114_);
v___x_118_ = lp_llmlangLogosBinding_LLMLang_SymbolicCommandSemantics_SymbolicState_denote(v___x_117_, v_right_116_);
return v___x_118_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_PairedObservationSemantics_PairedValuations_rightInitial(lean_object* v_scope_119_, lean_object* v_factor_120_, lean_object* v_pair_121_){
_start:
{
lean_object* v___x_122_; 
v___x_122_ = lp_llmlangLogosBinding_LLMLang_PairedObservationSemantics_PairedValuations_rightInitial___redArg(v_scope_119_, v_pair_121_);
return v___x_122_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_PairedObservationSemantics_PairedValuations_rightInitial___boxed(lean_object* v_scope_123_, lean_object* v_factor_124_, lean_object* v_pair_125_){
_start:
{
lean_object* v_res_126_; 
v_res_126_ = lp_llmlangLogosBinding_LLMLang_PairedObservationSemantics_PairedValuations_rightInitial(v_scope_123_, v_factor_124_, v_pair_125_);
lean_dec(v_factor_124_);
return v_res_126_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_PairedObservationSemantics_observeConcretePair___redArg(uint8_t v_sort_127_, lean_object* v_program_128_, lean_object* v_contract_129_, lean_object* v_scope_130_, lean_object* v_pair_131_){
_start:
{
lean_object* v___x_132_; lean_object* v___x_133_; 
lean_inc_ref(v_pair_131_);
lean_inc_ref(v_scope_130_);
v___x_132_ = lp_llmlangLogosBinding_LLMLang_PairedObservationSemantics_PairedValuations_leftInitial___redArg(v_scope_130_, v_pair_131_);
lean_inc(v_contract_129_);
lean_inc_ref(v_program_128_);
v___x_133_ = lp_llmlangLogosBinding_LLMLang_ProgramObservationSemantics_observeProgram(v_sort_127_, v_program_128_, v_contract_129_, v___x_132_);
if (lean_obj_tag(v___x_133_) == 0)
{
lean_object* v___x_134_; 
lean_dec_ref(v_pair_131_);
lean_dec_ref(v_scope_130_);
lean_dec(v_contract_129_);
lean_dec_ref(v_program_128_);
v___x_134_ = lean_box(0);
return v___x_134_;
}
else
{
lean_object* v_val_135_; lean_object* v___x_136_; lean_object* v___x_137_; 
v_val_135_ = lean_ctor_get(v___x_133_, 0);
lean_inc(v_val_135_);
lean_dec_ref_known(v___x_133_, 1);
v___x_136_ = lp_llmlangLogosBinding_LLMLang_PairedObservationSemantics_PairedValuations_rightInitial___redArg(v_scope_130_, v_pair_131_);
v___x_137_ = lp_llmlangLogosBinding_LLMLang_ProgramObservationSemantics_observeProgram(v_sort_127_, v_program_128_, v_contract_129_, v___x_136_);
if (lean_obj_tag(v___x_137_) == 0)
{
lean_object* v___x_138_; 
lean_dec(v_val_135_);
v___x_138_ = lean_box(0);
return v___x_138_;
}
else
{
lean_object* v_val_139_; lean_object* v___x_141_; uint8_t v_isShared_142_; uint8_t v_isSharedCheck_147_; 
v_val_139_ = lean_ctor_get(v___x_137_, 0);
v_isSharedCheck_147_ = !lean_is_exclusive(v___x_137_);
if (v_isSharedCheck_147_ == 0)
{
v___x_141_ = v___x_137_;
v_isShared_142_ = v_isSharedCheck_147_;
goto v_resetjp_140_;
}
else
{
lean_inc(v_val_139_);
lean_dec(v___x_137_);
v___x_141_ = lean_box(0);
v_isShared_142_ = v_isSharedCheck_147_;
goto v_resetjp_140_;
}
v_resetjp_140_:
{
lean_object* v___x_143_; lean_object* v___x_145_; 
v___x_143_ = lean_alloc_ctor(0, 2, 0);
lean_ctor_set(v___x_143_, 0, v_val_135_);
lean_ctor_set(v___x_143_, 1, v_val_139_);
if (v_isShared_142_ == 0)
{
lean_ctor_set(v___x_141_, 0, v___x_143_);
v___x_145_ = v___x_141_;
goto v_reusejp_144_;
}
else
{
lean_object* v_reuseFailAlloc_146_; 
v_reuseFailAlloc_146_ = lean_alloc_ctor(1, 1, 0);
lean_ctor_set(v_reuseFailAlloc_146_, 0, v___x_143_);
v___x_145_ = v_reuseFailAlloc_146_;
goto v_reusejp_144_;
}
v_reusejp_144_:
{
return v___x_145_;
}
}
}
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_PairedObservationSemantics_observeConcretePair___redArg___boxed(lean_object* v_sort_148_, lean_object* v_program_149_, lean_object* v_contract_150_, lean_object* v_scope_151_, lean_object* v_pair_152_){
_start:
{
uint8_t v_sort_boxed_153_; lean_object* v_res_154_; 
v_sort_boxed_153_ = lean_unbox(v_sort_148_);
v_res_154_ = lp_llmlangLogosBinding_LLMLang_PairedObservationSemantics_observeConcretePair___redArg(v_sort_boxed_153_, v_program_149_, v_contract_150_, v_scope_151_, v_pair_152_);
return v_res_154_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_PairedObservationSemantics_observeConcretePair(uint8_t v_sort_155_, lean_object* v_program_156_, lean_object* v_contract_157_, lean_object* v_scope_158_, lean_object* v_factor_159_, lean_object* v_pair_160_){
_start:
{
lean_object* v___x_161_; 
v___x_161_ = lp_llmlangLogosBinding_LLMLang_PairedObservationSemantics_observeConcretePair___redArg(v_sort_155_, v_program_156_, v_contract_157_, v_scope_158_, v_pair_160_);
return v___x_161_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_PairedObservationSemantics_observeConcretePair___boxed(lean_object* v_sort_162_, lean_object* v_program_163_, lean_object* v_contract_164_, lean_object* v_scope_165_, lean_object* v_factor_166_, lean_object* v_pair_167_){
_start:
{
uint8_t v_sort_boxed_168_; lean_object* v_res_169_; 
v_sort_boxed_168_ = lean_unbox(v_sort_162_);
v_res_169_ = lp_llmlangLogosBinding_LLMLang_PairedObservationSemantics_observeConcretePair(v_sort_boxed_168_, v_program_163_, v_contract_164_, v_scope_165_, v_factor_166_, v_pair_167_);
lean_dec(v_factor_166_);
return v_res_169_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_filterTR_loop___at___00__private_PairedObservationSemantics_0__LLMLang_PairedObservationSemantics_observeActivePath_spec__0___redArg(lean_object* v_valuation_170_, lean_object* v_a_171_, lean_object* v_a_172_){
_start:
{
if (lean_obj_tag(v_a_171_) == 0)
{
lean_object* v___x_173_; 
lean_dec_ref(v_valuation_170_);
v___x_173_ = l_List_reverse___redArg(v_a_172_);
return v___x_173_;
}
else
{
lean_object* v_head_174_; lean_object* v_tail_175_; lean_object* v___x_177_; uint8_t v_isShared_178_; uint8_t v_isSharedCheck_185_; 
v_head_174_ = lean_ctor_get(v_a_171_, 0);
v_tail_175_ = lean_ctor_get(v_a_171_, 1);
v_isSharedCheck_185_ = !lean_is_exclusive(v_a_171_);
if (v_isSharedCheck_185_ == 0)
{
v___x_177_ = v_a_171_;
v_isShared_178_ = v_isSharedCheck_185_;
goto v_resetjp_176_;
}
else
{
lean_inc(v_tail_175_);
lean_inc(v_head_174_);
lean_dec(v_a_171_);
v___x_177_ = lean_box(0);
v_isShared_178_ = v_isSharedCheck_185_;
goto v_resetjp_176_;
}
v_resetjp_176_:
{
uint8_t v___x_179_; 
lean_inc_ref(v_valuation_170_);
lean_inc(v_head_174_);
v___x_179_ = lp_llmlangLogosBinding_LLMLang_ProgramObservationSemantics_ObservationPath_active___redArg(v_head_174_, v_valuation_170_);
if (v___x_179_ == 0)
{
lean_del_object(v___x_177_);
lean_dec(v_head_174_);
v_a_171_ = v_tail_175_;
goto _start;
}
else
{
lean_object* v___x_182_; 
if (v_isShared_178_ == 0)
{
lean_ctor_set(v___x_177_, 1, v_a_172_);
v___x_182_ = v___x_177_;
goto v_reusejp_181_;
}
else
{
lean_object* v_reuseFailAlloc_184_; 
v_reuseFailAlloc_184_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v_reuseFailAlloc_184_, 0, v_head_174_);
lean_ctor_set(v_reuseFailAlloc_184_, 1, v_a_172_);
v___x_182_ = v_reuseFailAlloc_184_;
goto v_reusejp_181_;
}
v_reusejp_181_:
{
v_a_171_ = v_tail_175_;
v_a_172_ = v___x_182_;
goto _start;
}
}
}
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_mapTR_loop___at___00__private_PairedObservationSemantics_0__LLMLang_PairedObservationSemantics_observeActivePath_spec__1___redArg(uint8_t v_sort_186_, lean_object* v_valuation_187_, lean_object* v_a_188_, lean_object* v_a_189_){
_start:
{
if (lean_obj_tag(v_a_188_) == 0)
{
lean_object* v___x_190_; 
lean_dec_ref(v_valuation_187_);
v___x_190_ = l_List_reverse___redArg(v_a_189_);
return v___x_190_;
}
else
{
lean_object* v_head_191_; lean_object* v_tail_192_; lean_object* v___x_194_; uint8_t v_isShared_195_; uint8_t v_isSharedCheck_202_; 
v_head_191_ = lean_ctor_get(v_a_188_, 0);
v_tail_192_ = lean_ctor_get(v_a_188_, 1);
v_isSharedCheck_202_ = !lean_is_exclusive(v_a_188_);
if (v_isSharedCheck_202_ == 0)
{
v___x_194_ = v_a_188_;
v_isShared_195_ = v_isSharedCheck_202_;
goto v_resetjp_193_;
}
else
{
lean_inc(v_tail_192_);
lean_inc(v_head_191_);
lean_dec(v_a_188_);
v___x_194_ = lean_box(0);
v_isShared_195_ = v_isSharedCheck_202_;
goto v_resetjp_193_;
}
v_resetjp_193_:
{
lean_object* v_terms_196_; lean_object* v___x_197_; lean_object* v___x_199_; 
v_terms_196_ = lean_ctor_get(v_head_191_, 1);
lean_inc_ref(v_terms_196_);
lean_dec(v_head_191_);
lean_inc_ref(v_valuation_187_);
v___x_197_ = lp_llmlangLogosBinding_LLMLang_ProgramObservationSemantics_Observation_denote___redArg(v_sort_186_, v_terms_196_, v_valuation_187_);
if (v_isShared_195_ == 0)
{
lean_ctor_set(v___x_194_, 1, v_a_189_);
lean_ctor_set(v___x_194_, 0, v___x_197_);
v___x_199_ = v___x_194_;
goto v_reusejp_198_;
}
else
{
lean_object* v_reuseFailAlloc_201_; 
v_reuseFailAlloc_201_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v_reuseFailAlloc_201_, 0, v___x_197_);
lean_ctor_set(v_reuseFailAlloc_201_, 1, v_a_189_);
v___x_199_ = v_reuseFailAlloc_201_;
goto v_reusejp_198_;
}
v_reusejp_198_:
{
v_a_188_ = v_tail_192_;
v_a_189_ = v___x_199_;
goto _start;
}
}
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_mapTR_loop___at___00__private_PairedObservationSemantics_0__LLMLang_PairedObservationSemantics_observeActivePath_spec__1___redArg___boxed(lean_object* v_sort_203_, lean_object* v_valuation_204_, lean_object* v_a_205_, lean_object* v_a_206_){
_start:
{
uint8_t v_sort_boxed_207_; lean_object* v_res_208_; 
v_sort_boxed_207_ = lean_unbox(v_sort_203_);
v_res_208_ = lp_llmlangLogosBinding_List_mapTR_loop___at___00__private_PairedObservationSemantics_0__LLMLang_PairedObservationSemantics_observeActivePath_spec__1___redArg(v_sort_boxed_207_, v_valuation_204_, v_a_205_, v_a_206_);
return v_res_208_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_PairedObservationSemantics_0__LLMLang_PairedObservationSemantics_observeActivePath(uint8_t v_sort_209_, lean_object* v_fields_210_, lean_object* v_paths_211_, lean_object* v_valuation_212_){
_start:
{
lean_object* v___x_213_; lean_object* v___x_214_; lean_object* v___x_215_; 
v___x_213_ = lean_box(0);
lean_inc_ref(v_valuation_212_);
v___x_214_ = lp_llmlangLogosBinding_List_filterTR_loop___at___00__private_PairedObservationSemantics_0__LLMLang_PairedObservationSemantics_observeActivePath_spec__0___redArg(v_valuation_212_, v_paths_211_, v___x_213_);
v___x_215_ = lp_llmlangLogosBinding_List_mapTR_loop___at___00__private_PairedObservationSemantics_0__LLMLang_PairedObservationSemantics_observeActivePath_spec__1___redArg(v_sort_209_, v_valuation_212_, v___x_214_, v___x_213_);
if (lean_obj_tag(v___x_215_) == 1)
{
lean_object* v_tail_216_; 
v_tail_216_ = lean_ctor_get(v___x_215_, 1);
if (lean_obj_tag(v_tail_216_) == 0)
{
lean_object* v_head_217_; lean_object* v___x_218_; 
v_head_217_ = lean_ctor_get(v___x_215_, 0);
lean_inc(v_head_217_);
lean_dec_ref_known(v___x_215_, 2);
v___x_218_ = lean_alloc_ctor(1, 1, 0);
lean_ctor_set(v___x_218_, 0, v_head_217_);
return v___x_218_;
}
else
{
lean_object* v___x_219_; 
lean_dec_ref_known(v___x_215_, 2);
v___x_219_ = lean_box(0);
return v___x_219_;
}
}
else
{
lean_object* v___x_220_; 
lean_dec(v___x_215_);
v___x_220_ = lean_box(0);
return v___x_220_;
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_PairedObservationSemantics_0__LLMLang_PairedObservationSemantics_observeActivePath___boxed(lean_object* v_sort_221_, lean_object* v_fields_222_, lean_object* v_paths_223_, lean_object* v_valuation_224_){
_start:
{
uint8_t v_sort_boxed_225_; lean_object* v_res_226_; 
v_sort_boxed_225_ = lean_unbox(v_sort_221_);
v_res_226_ = lp_llmlangLogosBinding___private_PairedObservationSemantics_0__LLMLang_PairedObservationSemantics_observeActivePath(v_sort_boxed_225_, v_fields_222_, v_paths_223_, v_valuation_224_);
lean_dec(v_fields_222_);
return v_res_226_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_filterTR_loop___at___00__private_PairedObservationSemantics_0__LLMLang_PairedObservationSemantics_observeActivePath_spec__0(uint8_t v_sort_227_, lean_object* v_fields_228_, lean_object* v_valuation_229_, lean_object* v_a_230_, lean_object* v_a_231_){
_start:
{
lean_object* v___x_232_; 
v___x_232_ = lp_llmlangLogosBinding_List_filterTR_loop___at___00__private_PairedObservationSemantics_0__LLMLang_PairedObservationSemantics_observeActivePath_spec__0___redArg(v_valuation_229_, v_a_230_, v_a_231_);
return v___x_232_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_filterTR_loop___at___00__private_PairedObservationSemantics_0__LLMLang_PairedObservationSemantics_observeActivePath_spec__0___boxed(lean_object* v_sort_233_, lean_object* v_fields_234_, lean_object* v_valuation_235_, lean_object* v_a_236_, lean_object* v_a_237_){
_start:
{
uint8_t v_sort_boxed_238_; lean_object* v_res_239_; 
v_sort_boxed_238_ = lean_unbox(v_sort_233_);
v_res_239_ = lp_llmlangLogosBinding_List_filterTR_loop___at___00__private_PairedObservationSemantics_0__LLMLang_PairedObservationSemantics_observeActivePath_spec__0(v_sort_boxed_238_, v_fields_234_, v_valuation_235_, v_a_236_, v_a_237_);
lean_dec(v_fields_234_);
return v_res_239_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_mapTR_loop___at___00__private_PairedObservationSemantics_0__LLMLang_PairedObservationSemantics_observeActivePath_spec__1(uint8_t v_sort_240_, lean_object* v_fields_241_, lean_object* v_valuation_242_, lean_object* v_a_243_, lean_object* v_a_244_){
_start:
{
lean_object* v___x_245_; 
v___x_245_ = lp_llmlangLogosBinding_List_mapTR_loop___at___00__private_PairedObservationSemantics_0__LLMLang_PairedObservationSemantics_observeActivePath_spec__1___redArg(v_sort_240_, v_valuation_242_, v_a_243_, v_a_244_);
return v___x_245_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_mapTR_loop___at___00__private_PairedObservationSemantics_0__LLMLang_PairedObservationSemantics_observeActivePath_spec__1___boxed(lean_object* v_sort_246_, lean_object* v_fields_247_, lean_object* v_valuation_248_, lean_object* v_a_249_, lean_object* v_a_250_){
_start:
{
uint8_t v_sort_boxed_251_; lean_object* v_res_252_; 
v_sort_boxed_251_ = lean_unbox(v_sort_246_);
v_res_252_ = lp_llmlangLogosBinding_List_mapTR_loop___at___00__private_PairedObservationSemantics_0__LLMLang_PairedObservationSemantics_observeActivePath_spec__1(v_sort_boxed_251_, v_fields_247_, v_valuation_248_, v_a_249_, v_a_250_);
lean_dec(v_fields_247_);
return v_res_252_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_PairedObservationSemantics_observeSymbolicPair___redArg(uint8_t v_sort_253_, lean_object* v_fields_254_, lean_object* v_paths_255_, lean_object* v_pair_256_){
_start:
{
lean_object* v_left_257_; lean_object* v_right_258_; lean_object* v___x_260_; uint8_t v_isShared_261_; uint8_t v_isSharedCheck_278_; 
v_left_257_ = lean_ctor_get(v_pair_256_, 0);
v_right_258_ = lean_ctor_get(v_pair_256_, 1);
v_isSharedCheck_278_ = !lean_is_exclusive(v_pair_256_);
if (v_isSharedCheck_278_ == 0)
{
v___x_260_ = v_pair_256_;
v_isShared_261_ = v_isSharedCheck_278_;
goto v_resetjp_259_;
}
else
{
lean_inc(v_right_258_);
lean_inc(v_left_257_);
lean_dec(v_pair_256_);
v___x_260_ = lean_box(0);
v_isShared_261_ = v_isSharedCheck_278_;
goto v_resetjp_259_;
}
v_resetjp_259_:
{
lean_object* v___x_262_; 
lean_inc(v_paths_255_);
v___x_262_ = lp_llmlangLogosBinding___private_PairedObservationSemantics_0__LLMLang_PairedObservationSemantics_observeActivePath(v_sort_253_, v_fields_254_, v_paths_255_, v_left_257_);
if (lean_obj_tag(v___x_262_) == 0)
{
lean_object* v___x_263_; 
lean_del_object(v___x_260_);
lean_dec_ref(v_right_258_);
lean_dec(v_paths_255_);
v___x_263_ = lean_box(0);
return v___x_263_;
}
else
{
lean_object* v_val_264_; lean_object* v___x_265_; 
v_val_264_ = lean_ctor_get(v___x_262_, 0);
lean_inc(v_val_264_);
lean_dec_ref_known(v___x_262_, 1);
v___x_265_ = lp_llmlangLogosBinding___private_PairedObservationSemantics_0__LLMLang_PairedObservationSemantics_observeActivePath(v_sort_253_, v_fields_254_, v_paths_255_, v_right_258_);
if (lean_obj_tag(v___x_265_) == 0)
{
lean_object* v___x_266_; 
lean_dec(v_val_264_);
lean_del_object(v___x_260_);
v___x_266_ = lean_box(0);
return v___x_266_;
}
else
{
lean_object* v_val_267_; lean_object* v___x_269_; uint8_t v_isShared_270_; uint8_t v_isSharedCheck_277_; 
v_val_267_ = lean_ctor_get(v___x_265_, 0);
v_isSharedCheck_277_ = !lean_is_exclusive(v___x_265_);
if (v_isSharedCheck_277_ == 0)
{
v___x_269_ = v___x_265_;
v_isShared_270_ = v_isSharedCheck_277_;
goto v_resetjp_268_;
}
else
{
lean_inc(v_val_267_);
lean_dec(v___x_265_);
v___x_269_ = lean_box(0);
v_isShared_270_ = v_isSharedCheck_277_;
goto v_resetjp_268_;
}
v_resetjp_268_:
{
lean_object* v___x_272_; 
if (v_isShared_261_ == 0)
{
lean_ctor_set(v___x_260_, 1, v_val_267_);
lean_ctor_set(v___x_260_, 0, v_val_264_);
v___x_272_ = v___x_260_;
goto v_reusejp_271_;
}
else
{
lean_object* v_reuseFailAlloc_276_; 
v_reuseFailAlloc_276_ = lean_alloc_ctor(0, 2, 0);
lean_ctor_set(v_reuseFailAlloc_276_, 0, v_val_264_);
lean_ctor_set(v_reuseFailAlloc_276_, 1, v_val_267_);
v___x_272_ = v_reuseFailAlloc_276_;
goto v_reusejp_271_;
}
v_reusejp_271_:
{
lean_object* v___x_274_; 
if (v_isShared_270_ == 0)
{
lean_ctor_set(v___x_269_, 0, v___x_272_);
v___x_274_ = v___x_269_;
goto v_reusejp_273_;
}
else
{
lean_object* v_reuseFailAlloc_275_; 
v_reuseFailAlloc_275_ = lean_alloc_ctor(1, 1, 0);
lean_ctor_set(v_reuseFailAlloc_275_, 0, v___x_272_);
v___x_274_ = v_reuseFailAlloc_275_;
goto v_reusejp_273_;
}
v_reusejp_273_:
{
return v___x_274_;
}
}
}
}
}
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_PairedObservationSemantics_observeSymbolicPair___redArg___boxed(lean_object* v_sort_279_, lean_object* v_fields_280_, lean_object* v_paths_281_, lean_object* v_pair_282_){
_start:
{
uint8_t v_sort_boxed_283_; lean_object* v_res_284_; 
v_sort_boxed_283_ = lean_unbox(v_sort_279_);
v_res_284_ = lp_llmlangLogosBinding_LLMLang_PairedObservationSemantics_observeSymbolicPair___redArg(v_sort_boxed_283_, v_fields_280_, v_paths_281_, v_pair_282_);
lean_dec(v_fields_280_);
return v_res_284_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_PairedObservationSemantics_observeSymbolicPair(uint8_t v_sort_285_, lean_object* v_fields_286_, lean_object* v_paths_287_, lean_object* v_scope_288_, lean_object* v_factor_289_, lean_object* v_pair_290_){
_start:
{
lean_object* v___x_291_; 
v___x_291_ = lp_llmlangLogosBinding_LLMLang_PairedObservationSemantics_observeSymbolicPair___redArg(v_sort_285_, v_fields_286_, v_paths_287_, v_pair_290_);
return v___x_291_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_PairedObservationSemantics_observeSymbolicPair___boxed(lean_object* v_sort_292_, lean_object* v_fields_293_, lean_object* v_paths_294_, lean_object* v_scope_295_, lean_object* v_factor_296_, lean_object* v_pair_297_){
_start:
{
uint8_t v_sort_boxed_298_; lean_object* v_res_299_; 
v_sort_boxed_298_ = lean_unbox(v_sort_292_);
v_res_299_ = lp_llmlangLogosBinding_LLMLang_PairedObservationSemantics_observeSymbolicPair(v_sort_boxed_298_, v_fields_293_, v_paths_294_, v_scope_295_, v_factor_296_, v_pair_297_);
lean_dec(v_factor_296_);
lean_dec_ref(v_scope_295_);
lean_dec(v_fields_293_);
return v_res_299_;
}
}
lean_object* initialize_Init(uint8_t builtin);
lean_object* initialize_Init(uint8_t builtin);
lean_object* initialize_llmlangLogosBinding_ProgramObservationSemantics(uint8_t builtin);
void lean_initialize_runtime_module();
static bool _G_initialized = false;
LEAN_EXPORT lean_object* initialize_llmlangLogosBinding_PairedObservationSemantics(uint8_t builtin) {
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
return lean_io_result_mk_ok(lean_box(0));
}
#ifdef __cplusplus
}
#endif
