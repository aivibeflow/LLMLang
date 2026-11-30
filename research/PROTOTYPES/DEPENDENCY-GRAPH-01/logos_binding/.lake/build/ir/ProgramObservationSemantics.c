// Lean compiler output
// Module: ProgramObservationSemantics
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
lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableEqVariableId___boxed(lean_object*, lean_object*);
lean_object* l_List_mapTR_loop___redArg(lean_object*, lean_object*, lean_object*);
uint8_t l_List_nodupDecidable___redArg(lean_object*, lean_object*);
uint8_t lp_llmlangLogosBinding_LLMLang_SourceSyntax_SourceScope_permits(lean_object*, uint8_t, lean_object*, uint8_t);
uint8_t l_List_decidableBAll___redArg(lean_object*, lean_object*);
uint8_t lp_llmlangLogosBinding_List_all___at___00LLMLang_SymbolicCommandSemantics_guardsHold_spec__0(lean_object*, lean_object*);
lean_object* lp_llmlangLogosBinding_LLMLang_SourceCommandSemantics_Program_check___redArg(lean_object*, lean_object*);
lean_object* lean_obj_tag_nat(lean_object*);
lean_object* lp_llmlangLogosBinding_LLMLang_SymbolicCommandSemantics_SymbolicState_lower(uint8_t, lean_object*, lean_object*);
lean_object* lp_llmlangLogosBinding_LLMLang_SymbolicCommandSemantics_SymbolicState_lowerSlot(lean_object*, lean_object*, uint8_t);
lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_evalQuery(uint8_t, lean_object*, lean_object*);
lean_object* lp_llmlangLogosBinding_LLMLang_SymbolicCommandSemantics_translateCommands(lean_object*, lean_object*);
lean_object* l_List_reverse___redArg(lean_object*);
lean_object* lp_llmlangLogosBinding_LLMLang_SourceCommandSemantics_Program_execute(uint8_t, lean_object*, lean_object*);
lean_object* lp_llmlangLogosBinding_LLMLang_CheckedSourceSemantics_RuntimeEnv_lookup(lean_object*, lean_object*, uint8_t);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_ProgramObservationSemantics_instDecidableValid___lam__0(lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_ProgramObservationSemantics_instDecidableValid___lam__0___boxed(lean_object*);
LEAN_EXPORT uint8_t lp_llmlangLogosBinding_LLMLang_ProgramObservationSemantics_instDecidableValid___lam__1(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_ProgramObservationSemantics_instDecidableValid___lam__1___boxed(lean_object*, lean_object*);
static const lean_closure_object lp_llmlangLogosBinding_LLMLang_ProgramObservationSemantics_instDecidableValid___closed__0_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_closure_object) + sizeof(void*)*0, .m_other = 0, .m_tag = 245}, .m_fun = (void*)lp_llmlangLogosBinding_LLMLang_ProgramObservationSemantics_instDecidableValid___lam__0___boxed, .m_arity = 1, .m_num_fixed = 0, .m_objs = {} };
static const lean_object* lp_llmlangLogosBinding_LLMLang_ProgramObservationSemantics_instDecidableValid___closed__0 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_ProgramObservationSemantics_instDecidableValid___closed__0_value;
LEAN_EXPORT uint8_t lp_llmlangLogosBinding_LLMLang_ProgramObservationSemantics_instDecidableValid(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_ProgramObservationSemantics_instDecidableValid___boxed(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_ProgramObservationSemantics_checkObservedProgram___redArg(lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_ProgramObservationSemantics_checkObservedProgram(uint8_t, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_ProgramObservationSemantics_checkObservedProgram___boxed(lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_ProgramObservationSemantics_StateValues_ctorIdx___impl___redArg(lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_ProgramObservationSemantics_StateValues_ctorIdx___impl___redArg___boxed(lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_ProgramObservationSemantics_StateValues_ctorIdx___impl(lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_ProgramObservationSemantics_StateValues_ctorIdx___impl___boxed(lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_ProgramObservationSemantics_StateValues_ctorElim___redArg(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_ProgramObservationSemantics_StateValues_ctorElim(lean_object*, lean_object*, lean_object*, lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_ProgramObservationSemantics_StateValues_ctorElim___boxed(lean_object*, lean_object*, lean_object*, lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_ProgramObservationSemantics_StateValues_nil_elim___redArg(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_ProgramObservationSemantics_StateValues_nil_elim(lean_object*, lean_object*, lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_ProgramObservationSemantics_StateValues_nil_elim___boxed(lean_object*, lean_object*, lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_ProgramObservationSemantics_StateValues_cons_elim___redArg(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_ProgramObservationSemantics_StateValues_cons_elim(lean_object*, lean_object*, lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_ProgramObservationSemantics_StateValues_cons_elim___boxed(lean_object*, lean_object*, lean_object*, lean_object*, lean_object*, lean_object*);
static const lean_ctor_object lp_llmlangLogosBinding___private_ProgramObservationSemantics_0__LLMLang_ProgramObservationSemantics_readFields___closed__0_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 1}, .m_objs = {((lean_object*)(((size_t)(0) << 1) | 1))}};
static const lean_object* lp_llmlangLogosBinding___private_ProgramObservationSemantics_0__LLMLang_ProgramObservationSemantics_readFields___closed__0 = (const lean_object*)&lp_llmlangLogosBinding___private_ProgramObservationSemantics_0__LLMLang_ProgramObservationSemantics_readFields___closed__0_value;
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_ProgramObservationSemantics_0__LLMLang_ProgramObservationSemantics_readFields(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_ProgramObservationSemantics_0__LLMLang_ProgramObservationSemantics_lowerFields(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_ProgramObservationSemantics_StateValues_denote___redArg(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_ProgramObservationSemantics_StateValues_denote(lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_ProgramObservationSemantics_StateValues_denote___boxed(lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_ProgramObservationSemantics_Observation_denote___redArg(uint8_t, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_ProgramObservationSemantics_Observation_denote___redArg___boxed(lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_ProgramObservationSemantics_Observation_denote(uint8_t, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_ProgramObservationSemantics_Observation_denote___boxed(lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_ProgramObservationSemantics_observeProgram(uint8_t, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_ProgramObservationSemantics_observeProgram___boxed(lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT uint8_t lp_llmlangLogosBinding_LLMLang_ProgramObservationSemantics_ObservationPath_active___redArg(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_ProgramObservationSemantics_ObservationPath_active___redArg___boxed(lean_object*, lean_object*);
LEAN_EXPORT uint8_t lp_llmlangLogosBinding_LLMLang_ProgramObservationSemantics_ObservationPath_active(uint8_t, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_ProgramObservationSemantics_ObservationPath_active___boxed(lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_ProgramObservationSemantics_0__LLMLang_ProgramObservationSemantics_observePath(uint8_t, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_ProgramObservationSemantics_0__LLMLang_ProgramObservationSemantics_observePath___boxed(lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_mapTR_loop___at___00LLMLang_ProgramObservationSemantics_translateProgramObservations_spec__0(uint8_t, lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_mapTR_loop___at___00LLMLang_ProgramObservationSemantics_translateProgramObservations_spec__0___boxed(lean_object*, lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_ProgramObservationSemantics_translateProgramObservations(uint8_t, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_ProgramObservationSemantics_translateProgramObservations___boxed(lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_ProgramObservationSemantics_instDecidableValid___lam__0(lean_object* v_self_1_){
_start:
{
lean_object* v_id_2_; 
v_id_2_ = lean_ctor_get(v_self_1_, 0);
lean_inc(v_id_2_);
return v_id_2_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_ProgramObservationSemantics_instDecidableValid___lam__0___boxed(lean_object* v_self_3_){
_start:
{
lean_object* v_res_4_; 
v_res_4_ = lp_llmlangLogosBinding_LLMLang_ProgramObservationSemantics_instDecidableValid___lam__0(v_self_3_);
lean_dec_ref(v_self_3_);
return v_res_4_;
}
}
LEAN_EXPORT uint8_t lp_llmlangLogosBinding_LLMLang_ProgramObservationSemantics_instDecidableValid___lam__1(lean_object* v_scope_5_, lean_object* v_a_6_){
_start:
{
lean_object* v_id_7_; uint8_t v_sort_8_; uint8_t v___x_9_; uint8_t v___x_10_; 
v_id_7_ = lean_ctor_get(v_a_6_, 0);
v_sort_8_ = lean_ctor_get_uint8(v_a_6_, sizeof(void*)*1);
v___x_9_ = 2;
v___x_10_ = lp_llmlangLogosBinding_LLMLang_SourceSyntax_SourceScope_permits(v_scope_5_, v___x_9_, v_id_7_, v_sort_8_);
return v___x_10_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_ProgramObservationSemantics_instDecidableValid___lam__1___boxed(lean_object* v_scope_11_, lean_object* v_a_12_){
_start:
{
uint8_t v_res_13_; lean_object* v_r_14_; 
v_res_13_ = lp_llmlangLogosBinding_LLMLang_ProgramObservationSemantics_instDecidableValid___lam__1(v_scope_11_, v_a_12_);
lean_dec_ref(v_a_12_);
v_r_14_ = lean_box(v_res_13_);
return v_r_14_;
}
}
LEAN_EXPORT uint8_t lp_llmlangLogosBinding_LLMLang_ProgramObservationSemantics_instDecidableValid(lean_object* v_contract_16_, lean_object* v_scope_17_){
_start:
{
lean_object* v___f_18_; lean_object* v___x_19_; lean_object* v___x_20_; lean_object* v___x_21_; uint8_t v___x_22_; 
v___f_18_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_ProgramObservationSemantics_instDecidableValid___closed__0));
v___x_19_ = lean_alloc_closure((void*)(lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableEqVariableId___boxed), 2, 0);
v___x_20_ = lean_box(0);
lean_inc(v_contract_16_);
v___x_21_ = l_List_mapTR_loop___redArg(v___f_18_, v_contract_16_, v___x_20_);
v___x_22_ = l_List_nodupDecidable___redArg(v___x_19_, v___x_21_);
if (v___x_22_ == 0)
{
lean_dec_ref(v_scope_17_);
lean_dec(v_contract_16_);
return v___x_22_;
}
else
{
lean_object* v___f_23_; uint8_t v___x_24_; 
v___f_23_ = lean_alloc_closure((void*)(lp_llmlangLogosBinding_LLMLang_ProgramObservationSemantics_instDecidableValid___lam__1___boxed), 2, 1);
lean_closure_set(v___f_23_, 0, v_scope_17_);
v___x_24_ = l_List_decidableBAll___redArg(v___f_23_, v_contract_16_);
return v___x_24_;
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_ProgramObservationSemantics_instDecidableValid___boxed(lean_object* v_contract_25_, lean_object* v_scope_26_){
_start:
{
uint8_t v_res_27_; lean_object* v_r_28_; 
v_res_27_ = lp_llmlangLogosBinding_LLMLang_ProgramObservationSemantics_instDecidableValid(v_contract_25_, v_scope_26_);
v_r_28_ = lean_box(v_res_27_);
return v_r_28_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_ProgramObservationSemantics_checkObservedProgram___redArg(lean_object* v_program_29_, lean_object* v_contract_30_, lean_object* v_entry_31_){
_start:
{
lean_object* v___x_32_; 
v___x_32_ = lp_llmlangLogosBinding_LLMLang_SourceCommandSemantics_Program_check___redArg(v_program_29_, v_entry_31_);
if (lean_obj_tag(v___x_32_) == 0)
{
lean_dec(v_contract_30_);
return v___x_32_;
}
else
{
lean_object* v_val_33_; uint8_t v___x_34_; 
v_val_33_ = lean_ctor_get(v___x_32_, 0);
lean_inc(v_val_33_);
v___x_34_ = lp_llmlangLogosBinding_LLMLang_ProgramObservationSemantics_instDecidableValid(v_contract_30_, v_val_33_);
if (v___x_34_ == 0)
{
lean_object* v___x_35_; 
lean_dec_ref_known(v___x_32_, 1);
v___x_35_ = lean_box(0);
return v___x_35_;
}
else
{
return v___x_32_;
}
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_ProgramObservationSemantics_checkObservedProgram(uint8_t v_sort_36_, lean_object* v_program_37_, lean_object* v_contract_38_, lean_object* v_entry_39_){
_start:
{
lean_object* v___x_40_; 
v___x_40_ = lp_llmlangLogosBinding_LLMLang_ProgramObservationSemantics_checkObservedProgram___redArg(v_program_37_, v_contract_38_, v_entry_39_);
return v___x_40_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_ProgramObservationSemantics_checkObservedProgram___boxed(lean_object* v_sort_41_, lean_object* v_program_42_, lean_object* v_contract_43_, lean_object* v_entry_44_){
_start:
{
uint8_t v_sort_boxed_45_; lean_object* v_res_46_; 
v_sort_boxed_45_ = lean_unbox(v_sort_41_);
v_res_46_ = lp_llmlangLogosBinding_LLMLang_ProgramObservationSemantics_checkObservedProgram(v_sort_boxed_45_, v_program_42_, v_contract_43_, v_entry_44_);
return v_res_46_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_ProgramObservationSemantics_StateValues_ctorIdx___impl___redArg(lean_object* v_x_47_){
_start:
{
lean_object* v___x_48_; 
v___x_48_ = lean_obj_tag_nat(v_x_47_);
return v___x_48_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_ProgramObservationSemantics_StateValues_ctorIdx___impl___redArg___boxed(lean_object* v_x_49_){
_start:
{
lean_object* v_res_50_; 
v_res_50_ = lp_llmlangLogosBinding_LLMLang_ProgramObservationSemantics_StateValues_ctorIdx___impl___redArg(v_x_49_);
lean_dec(v_x_49_);
return v_res_50_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_ProgramObservationSemantics_StateValues_ctorIdx___impl(lean_object* v_payload_51_, lean_object* v_a_52_, lean_object* v_x_53_){
_start:
{
lean_object* v___x_54_; 
v___x_54_ = lean_obj_tag_nat(v_x_53_);
return v___x_54_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_ProgramObservationSemantics_StateValues_ctorIdx___impl___boxed(lean_object* v_payload_55_, lean_object* v_a_56_, lean_object* v_x_57_){
_start:
{
lean_object* v_res_58_; 
v_res_58_ = lp_llmlangLogosBinding_LLMLang_ProgramObservationSemantics_StateValues_ctorIdx___impl(v_payload_55_, v_a_56_, v_x_57_);
lean_dec(v_x_57_);
lean_dec(v_a_56_);
return v_res_58_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_ProgramObservationSemantics_StateValues_ctorElim___redArg(lean_object* v_t_59_, lean_object* v_k_60_){
_start:
{
if (lean_obj_tag(v_t_59_) == 0)
{
return v_k_60_;
}
else
{
lean_object* v_field_61_; lean_object* v_rest_62_; lean_object* v_value_63_; lean_object* v_tail_64_; lean_object* v___x_65_; 
v_field_61_ = lean_ctor_get(v_t_59_, 0);
lean_inc_ref(v_field_61_);
v_rest_62_ = lean_ctor_get(v_t_59_, 1);
lean_inc(v_rest_62_);
v_value_63_ = lean_ctor_get(v_t_59_, 2);
lean_inc(v_value_63_);
v_tail_64_ = lean_ctor_get(v_t_59_, 3);
lean_inc(v_tail_64_);
lean_dec_ref_known(v_t_59_, 4);
v___x_65_ = lean_apply_4(v_k_60_, v_field_61_, v_rest_62_, v_value_63_, v_tail_64_);
return v___x_65_;
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_ProgramObservationSemantics_StateValues_ctorElim(lean_object* v_payload_66_, lean_object* v_motive_67_, lean_object* v_ctorIdx_68_, lean_object* v_a_69_, lean_object* v_t_70_, lean_object* v_h_71_, lean_object* v_k_72_){
_start:
{
lean_object* v___x_73_; 
v___x_73_ = lp_llmlangLogosBinding_LLMLang_ProgramObservationSemantics_StateValues_ctorElim___redArg(v_t_70_, v_k_72_);
return v___x_73_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_ProgramObservationSemantics_StateValues_ctorElim___boxed(lean_object* v_payload_74_, lean_object* v_motive_75_, lean_object* v_ctorIdx_76_, lean_object* v_a_77_, lean_object* v_t_78_, lean_object* v_h_79_, lean_object* v_k_80_){
_start:
{
lean_object* v_res_81_; 
v_res_81_ = lp_llmlangLogosBinding_LLMLang_ProgramObservationSemantics_StateValues_ctorElim(v_payload_74_, v_motive_75_, v_ctorIdx_76_, v_a_77_, v_t_78_, v_h_79_, v_k_80_);
lean_dec(v_a_77_);
lean_dec(v_ctorIdx_76_);
return v_res_81_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_ProgramObservationSemantics_StateValues_nil_elim___redArg(lean_object* v_t_82_, lean_object* v_nil_83_){
_start:
{
lean_object* v___x_84_; 
v___x_84_ = lp_llmlangLogosBinding_LLMLang_ProgramObservationSemantics_StateValues_ctorElim___redArg(v_t_82_, v_nil_83_);
return v___x_84_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_ProgramObservationSemantics_StateValues_nil_elim(lean_object* v_payload_85_, lean_object* v_motive_86_, lean_object* v_a_87_, lean_object* v_t_88_, lean_object* v_h_89_, lean_object* v_nil_90_){
_start:
{
lean_object* v___x_91_; 
v___x_91_ = lp_llmlangLogosBinding_LLMLang_ProgramObservationSemantics_StateValues_ctorElim___redArg(v_t_88_, v_nil_90_);
return v___x_91_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_ProgramObservationSemantics_StateValues_nil_elim___boxed(lean_object* v_payload_92_, lean_object* v_motive_93_, lean_object* v_a_94_, lean_object* v_t_95_, lean_object* v_h_96_, lean_object* v_nil_97_){
_start:
{
lean_object* v_res_98_; 
v_res_98_ = lp_llmlangLogosBinding_LLMLang_ProgramObservationSemantics_StateValues_nil_elim(v_payload_92_, v_motive_93_, v_a_94_, v_t_95_, v_h_96_, v_nil_97_);
lean_dec(v_a_94_);
return v_res_98_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_ProgramObservationSemantics_StateValues_cons_elim___redArg(lean_object* v_t_99_, lean_object* v_cons_100_){
_start:
{
lean_object* v___x_101_; 
v___x_101_ = lp_llmlangLogosBinding_LLMLang_ProgramObservationSemantics_StateValues_ctorElim___redArg(v_t_99_, v_cons_100_);
return v___x_101_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_ProgramObservationSemantics_StateValues_cons_elim(lean_object* v_payload_102_, lean_object* v_motive_103_, lean_object* v_a_104_, lean_object* v_t_105_, lean_object* v_h_106_, lean_object* v_cons_107_){
_start:
{
lean_object* v___x_108_; 
v___x_108_ = lp_llmlangLogosBinding_LLMLang_ProgramObservationSemantics_StateValues_ctorElim___redArg(v_t_105_, v_cons_107_);
return v___x_108_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_ProgramObservationSemantics_StateValues_cons_elim___boxed(lean_object* v_payload_109_, lean_object* v_motive_110_, lean_object* v_a_111_, lean_object* v_t_112_, lean_object* v_h_113_, lean_object* v_cons_114_){
_start:
{
lean_object* v_res_115_; 
v_res_115_ = lp_llmlangLogosBinding_LLMLang_ProgramObservationSemantics_StateValues_cons_elim(v_payload_109_, v_motive_110_, v_a_111_, v_t_112_, v_h_113_, v_cons_114_);
lean_dec(v_a_111_);
return v_res_115_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_ProgramObservationSemantics_0__LLMLang_ProgramObservationSemantics_readFields(lean_object* v_env_118_, lean_object* v_x_119_){
_start:
{
if (lean_obj_tag(v_x_119_) == 0)
{
lean_object* v___x_120_; 
lean_dec_ref(v_env_118_);
v___x_120_ = ((lean_object*)(lp_llmlangLogosBinding___private_ProgramObservationSemantics_0__LLMLang_ProgramObservationSemantics_readFields___closed__0));
return v___x_120_;
}
else
{
lean_object* v_head_121_; lean_object* v_tail_122_; lean_object* v_id_123_; uint8_t v_sort_124_; lean_object* v___x_125_; 
v_head_121_ = lean_ctor_get(v_x_119_, 0);
lean_inc(v_head_121_);
v_tail_122_ = lean_ctor_get(v_x_119_, 1);
lean_inc(v_tail_122_);
lean_dec_ref_known(v_x_119_, 2);
v_id_123_ = lean_ctor_get(v_head_121_, 0);
v_sort_124_ = lean_ctor_get_uint8(v_head_121_, sizeof(void*)*1);
lean_inc(v_id_123_);
lean_inc_ref(v_env_118_);
v___x_125_ = lp_llmlangLogosBinding_LLMLang_CheckedSourceSemantics_RuntimeEnv_lookup(v_env_118_, v_id_123_, v_sort_124_);
if (lean_obj_tag(v___x_125_) == 0)
{
lean_object* v___x_126_; 
lean_dec(v_tail_122_);
lean_dec(v_head_121_);
lean_dec_ref(v_env_118_);
v___x_126_ = lean_box(0);
return v___x_126_;
}
else
{
lean_object* v_val_127_; lean_object* v___x_128_; 
v_val_127_ = lean_ctor_get(v___x_125_, 0);
lean_inc(v_val_127_);
lean_dec_ref_known(v___x_125_, 1);
lean_inc(v_tail_122_);
v___x_128_ = lp_llmlangLogosBinding___private_ProgramObservationSemantics_0__LLMLang_ProgramObservationSemantics_readFields(v_env_118_, v_tail_122_);
if (lean_obj_tag(v___x_128_) == 0)
{
lean_dec(v_val_127_);
lean_dec(v_tail_122_);
lean_dec(v_head_121_);
return v___x_128_;
}
else
{
lean_object* v_val_129_; lean_object* v___x_131_; uint8_t v_isShared_132_; uint8_t v_isSharedCheck_137_; 
v_val_129_ = lean_ctor_get(v___x_128_, 0);
v_isSharedCheck_137_ = !lean_is_exclusive(v___x_128_);
if (v_isSharedCheck_137_ == 0)
{
v___x_131_ = v___x_128_;
v_isShared_132_ = v_isSharedCheck_137_;
goto v_resetjp_130_;
}
else
{
lean_inc(v_val_129_);
lean_dec(v___x_128_);
v___x_131_ = lean_box(0);
v_isShared_132_ = v_isSharedCheck_137_;
goto v_resetjp_130_;
}
v_resetjp_130_:
{
lean_object* v___x_133_; lean_object* v___x_135_; 
v___x_133_ = lean_alloc_ctor(1, 4, 0);
lean_ctor_set(v___x_133_, 0, v_head_121_);
lean_ctor_set(v___x_133_, 1, v_tail_122_);
lean_ctor_set(v___x_133_, 2, v_val_127_);
lean_ctor_set(v___x_133_, 3, v_val_129_);
if (v_isShared_132_ == 0)
{
lean_ctor_set(v___x_131_, 0, v___x_133_);
v___x_135_ = v___x_131_;
goto v_reusejp_134_;
}
else
{
lean_object* v_reuseFailAlloc_136_; 
v_reuseFailAlloc_136_ = lean_alloc_ctor(1, 1, 0);
lean_ctor_set(v_reuseFailAlloc_136_, 0, v___x_133_);
v___x_135_ = v_reuseFailAlloc_136_;
goto v_reusejp_134_;
}
v_reusejp_134_:
{
return v___x_135_;
}
}
}
}
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_ProgramObservationSemantics_0__LLMLang_ProgramObservationSemantics_lowerFields(lean_object* v_state_138_, lean_object* v_x_139_){
_start:
{
if (lean_obj_tag(v_x_139_) == 0)
{
lean_object* v___x_140_; 
lean_dec_ref(v_state_138_);
v___x_140_ = lean_box(0);
return v___x_140_;
}
else
{
lean_object* v_head_141_; lean_object* v_tail_142_; lean_object* v_id_143_; uint8_t v_sort_144_; lean_object* v___x_145_; lean_object* v___x_146_; lean_object* v___x_147_; 
v_head_141_ = lean_ctor_get(v_x_139_, 0);
lean_inc(v_head_141_);
v_tail_142_ = lean_ctor_get(v_x_139_, 1);
lean_inc_n(v_tail_142_, 2);
lean_dec_ref_known(v_x_139_, 2);
v_id_143_ = lean_ctor_get(v_head_141_, 0);
v_sort_144_ = lean_ctor_get_uint8(v_head_141_, sizeof(void*)*1);
lean_inc(v_id_143_);
lean_inc_ref(v_state_138_);
v___x_145_ = lp_llmlangLogosBinding_LLMLang_SymbolicCommandSemantics_SymbolicState_lowerSlot(v_state_138_, v_id_143_, v_sort_144_);
v___x_146_ = lp_llmlangLogosBinding___private_ProgramObservationSemantics_0__LLMLang_ProgramObservationSemantics_lowerFields(v_state_138_, v_tail_142_);
v___x_147_ = lean_alloc_ctor(1, 4, 0);
lean_ctor_set(v___x_147_, 0, v_head_141_);
lean_ctor_set(v___x_147_, 1, v_tail_142_);
lean_ctor_set(v___x_147_, 2, v___x_145_);
lean_ctor_set(v___x_147_, 3, v___x_146_);
return v___x_147_;
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_ProgramObservationSemantics_StateValues_denote___redArg(lean_object* v_valuation_148_, lean_object* v_x_149_){
_start:
{
if (lean_obj_tag(v_x_149_) == 0)
{
lean_object* v___x_150_; 
lean_dec_ref(v_valuation_148_);
v___x_150_ = lean_box(0);
return v___x_150_;
}
else
{
lean_object* v_field_151_; lean_object* v_rest_152_; lean_object* v_value_153_; lean_object* v_tail_154_; lean_object* v___x_156_; uint8_t v_isShared_157_; uint8_t v_isSharedCheck_164_; 
v_field_151_ = lean_ctor_get(v_x_149_, 0);
v_rest_152_ = lean_ctor_get(v_x_149_, 1);
v_value_153_ = lean_ctor_get(v_x_149_, 2);
v_tail_154_ = lean_ctor_get(v_x_149_, 3);
v_isSharedCheck_164_ = !lean_is_exclusive(v_x_149_);
if (v_isSharedCheck_164_ == 0)
{
v___x_156_ = v_x_149_;
v_isShared_157_ = v_isSharedCheck_164_;
goto v_resetjp_155_;
}
else
{
lean_inc(v_tail_154_);
lean_inc(v_value_153_);
lean_inc(v_rest_152_);
lean_inc(v_field_151_);
lean_dec(v_x_149_);
v___x_156_ = lean_box(0);
v_isShared_157_ = v_isSharedCheck_164_;
goto v_resetjp_155_;
}
v_resetjp_155_:
{
uint8_t v_sort_158_; lean_object* v___x_159_; lean_object* v___x_160_; lean_object* v___x_162_; 
v_sort_158_ = lean_ctor_get_uint8(v_field_151_, sizeof(void*)*1);
lean_inc_ref(v_valuation_148_);
v___x_159_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_evalQuery(v_sort_158_, v_value_153_, v_valuation_148_);
v___x_160_ = lp_llmlangLogosBinding_LLMLang_ProgramObservationSemantics_StateValues_denote___redArg(v_valuation_148_, v_tail_154_);
if (v_isShared_157_ == 0)
{
lean_ctor_set(v___x_156_, 3, v___x_160_);
lean_ctor_set(v___x_156_, 2, v___x_159_);
v___x_162_ = v___x_156_;
goto v_reusejp_161_;
}
else
{
lean_object* v_reuseFailAlloc_163_; 
v_reuseFailAlloc_163_ = lean_alloc_ctor(1, 4, 0);
lean_ctor_set(v_reuseFailAlloc_163_, 0, v_field_151_);
lean_ctor_set(v_reuseFailAlloc_163_, 1, v_rest_152_);
lean_ctor_set(v_reuseFailAlloc_163_, 2, v___x_159_);
lean_ctor_set(v_reuseFailAlloc_163_, 3, v___x_160_);
v___x_162_ = v_reuseFailAlloc_163_;
goto v_reusejp_161_;
}
v_reusejp_161_:
{
return v___x_162_;
}
}
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_ProgramObservationSemantics_StateValues_denote(lean_object* v_fields_165_, lean_object* v_valuation_166_, lean_object* v_x_167_){
_start:
{
lean_object* v___x_168_; 
v___x_168_ = lp_llmlangLogosBinding_LLMLang_ProgramObservationSemantics_StateValues_denote___redArg(v_valuation_166_, v_x_167_);
return v___x_168_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_ProgramObservationSemantics_StateValues_denote___boxed(lean_object* v_fields_169_, lean_object* v_valuation_170_, lean_object* v_x_171_){
_start:
{
lean_object* v_res_172_; 
v_res_172_ = lp_llmlangLogosBinding_LLMLang_ProgramObservationSemantics_StateValues_denote(v_fields_169_, v_valuation_170_, v_x_171_);
lean_dec(v_fields_169_);
return v_res_172_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_ProgramObservationSemantics_Observation_denote___redArg(uint8_t v_sort_173_, lean_object* v_observation_174_, lean_object* v_valuation_175_){
_start:
{
lean_object* v_returned_176_; lean_object* v_state_177_; lean_object* v___x_179_; uint8_t v_isShared_180_; uint8_t v_isSharedCheck_186_; 
v_returned_176_ = lean_ctor_get(v_observation_174_, 0);
v_state_177_ = lean_ctor_get(v_observation_174_, 1);
v_isSharedCheck_186_ = !lean_is_exclusive(v_observation_174_);
if (v_isSharedCheck_186_ == 0)
{
v___x_179_ = v_observation_174_;
v_isShared_180_ = v_isSharedCheck_186_;
goto v_resetjp_178_;
}
else
{
lean_inc(v_state_177_);
lean_inc(v_returned_176_);
lean_dec(v_observation_174_);
v___x_179_ = lean_box(0);
v_isShared_180_ = v_isSharedCheck_186_;
goto v_resetjp_178_;
}
v_resetjp_178_:
{
lean_object* v___x_181_; lean_object* v___x_182_; lean_object* v___x_184_; 
lean_inc_ref(v_valuation_175_);
v___x_181_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_evalQuery(v_sort_173_, v_returned_176_, v_valuation_175_);
v___x_182_ = lp_llmlangLogosBinding_LLMLang_ProgramObservationSemantics_StateValues_denote___redArg(v_valuation_175_, v_state_177_);
if (v_isShared_180_ == 0)
{
lean_ctor_set(v___x_179_, 1, v___x_182_);
lean_ctor_set(v___x_179_, 0, v___x_181_);
v___x_184_ = v___x_179_;
goto v_reusejp_183_;
}
else
{
lean_object* v_reuseFailAlloc_185_; 
v_reuseFailAlloc_185_ = lean_alloc_ctor(0, 2, 0);
lean_ctor_set(v_reuseFailAlloc_185_, 0, v___x_181_);
lean_ctor_set(v_reuseFailAlloc_185_, 1, v___x_182_);
v___x_184_ = v_reuseFailAlloc_185_;
goto v_reusejp_183_;
}
v_reusejp_183_:
{
return v___x_184_;
}
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_ProgramObservationSemantics_Observation_denote___redArg___boxed(lean_object* v_sort_187_, lean_object* v_observation_188_, lean_object* v_valuation_189_){
_start:
{
uint8_t v_sort_boxed_190_; lean_object* v_res_191_; 
v_sort_boxed_190_ = lean_unbox(v_sort_187_);
v_res_191_ = lp_llmlangLogosBinding_LLMLang_ProgramObservationSemantics_Observation_denote___redArg(v_sort_boxed_190_, v_observation_188_, v_valuation_189_);
return v_res_191_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_ProgramObservationSemantics_Observation_denote(uint8_t v_sort_192_, lean_object* v_fields_193_, lean_object* v_observation_194_, lean_object* v_valuation_195_){
_start:
{
lean_object* v___x_196_; 
v___x_196_ = lp_llmlangLogosBinding_LLMLang_ProgramObservationSemantics_Observation_denote___redArg(v_sort_192_, v_observation_194_, v_valuation_195_);
return v___x_196_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_ProgramObservationSemantics_Observation_denote___boxed(lean_object* v_sort_197_, lean_object* v_fields_198_, lean_object* v_observation_199_, lean_object* v_valuation_200_){
_start:
{
uint8_t v_sort_boxed_201_; lean_object* v_res_202_; 
v_sort_boxed_201_ = lean_unbox(v_sort_197_);
v_res_202_ = lp_llmlangLogosBinding_LLMLang_ProgramObservationSemantics_Observation_denote(v_sort_boxed_201_, v_fields_198_, v_observation_199_, v_valuation_200_);
lean_dec(v_fields_198_);
return v_res_202_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_ProgramObservationSemantics_observeProgram(uint8_t v_sort_203_, lean_object* v_program_204_, lean_object* v_contract_205_, lean_object* v_initial_206_){
_start:
{
lean_object* v_scope_207_; lean_object* v___x_208_; 
v_scope_207_ = lean_ctor_get(v_initial_206_, 0);
lean_inc_ref(v_scope_207_);
lean_inc(v_contract_205_);
lean_inc_ref(v_program_204_);
v___x_208_ = lp_llmlangLogosBinding_LLMLang_ProgramObservationSemantics_checkObservedProgram___redArg(v_program_204_, v_contract_205_, v_scope_207_);
if (lean_obj_tag(v___x_208_) == 0)
{
lean_object* v___x_209_; 
lean_dec_ref(v_initial_206_);
lean_dec(v_contract_205_);
lean_dec_ref(v_program_204_);
v___x_209_ = lean_box(0);
return v___x_209_;
}
else
{
lean_object* v___x_210_; 
lean_dec_ref_known(v___x_208_, 1);
v___x_210_ = lp_llmlangLogosBinding_LLMLang_SourceCommandSemantics_Program_execute(v_sort_203_, v_program_204_, v_initial_206_);
if (lean_obj_tag(v___x_210_) == 0)
{
lean_object* v___x_211_; 
lean_dec(v_contract_205_);
v___x_211_ = lean_box(0);
return v___x_211_;
}
else
{
lean_object* v_val_212_; lean_object* v_fst_213_; lean_object* v_snd_214_; lean_object* v_env_215_; lean_object* v___x_217_; uint8_t v_isShared_218_; uint8_t v_isSharedCheck_232_; 
v_val_212_ = lean_ctor_get(v___x_210_, 0);
lean_inc(v_val_212_);
lean_dec_ref_known(v___x_210_, 1);
v_fst_213_ = lean_ctor_get(v_val_212_, 0);
lean_inc(v_fst_213_);
v_snd_214_ = lean_ctor_get(v_val_212_, 1);
lean_inc(v_snd_214_);
lean_dec(v_val_212_);
v_env_215_ = lean_ctor_get(v_fst_213_, 1);
v_isSharedCheck_232_ = !lean_is_exclusive(v_fst_213_);
if (v_isSharedCheck_232_ == 0)
{
lean_object* v_unused_233_; 
v_unused_233_ = lean_ctor_get(v_fst_213_, 0);
lean_dec(v_unused_233_);
v___x_217_ = v_fst_213_;
v_isShared_218_ = v_isSharedCheck_232_;
goto v_resetjp_216_;
}
else
{
lean_inc(v_env_215_);
lean_dec(v_fst_213_);
v___x_217_ = lean_box(0);
v_isShared_218_ = v_isSharedCheck_232_;
goto v_resetjp_216_;
}
v_resetjp_216_:
{
lean_object* v___x_219_; 
v___x_219_ = lp_llmlangLogosBinding___private_ProgramObservationSemantics_0__LLMLang_ProgramObservationSemantics_readFields(v_env_215_, v_contract_205_);
if (lean_obj_tag(v___x_219_) == 0)
{
lean_object* v___x_220_; 
lean_del_object(v___x_217_);
lean_dec(v_snd_214_);
v___x_220_ = lean_box(0);
return v___x_220_;
}
else
{
lean_object* v_val_221_; lean_object* v___x_223_; uint8_t v_isShared_224_; uint8_t v_isSharedCheck_231_; 
v_val_221_ = lean_ctor_get(v___x_219_, 0);
v_isSharedCheck_231_ = !lean_is_exclusive(v___x_219_);
if (v_isSharedCheck_231_ == 0)
{
v___x_223_ = v___x_219_;
v_isShared_224_ = v_isSharedCheck_231_;
goto v_resetjp_222_;
}
else
{
lean_inc(v_val_221_);
lean_dec(v___x_219_);
v___x_223_ = lean_box(0);
v_isShared_224_ = v_isSharedCheck_231_;
goto v_resetjp_222_;
}
v_resetjp_222_:
{
lean_object* v___x_226_; 
if (v_isShared_218_ == 0)
{
lean_ctor_set(v___x_217_, 1, v_val_221_);
lean_ctor_set(v___x_217_, 0, v_snd_214_);
v___x_226_ = v___x_217_;
goto v_reusejp_225_;
}
else
{
lean_object* v_reuseFailAlloc_230_; 
v_reuseFailAlloc_230_ = lean_alloc_ctor(0, 2, 0);
lean_ctor_set(v_reuseFailAlloc_230_, 0, v_snd_214_);
lean_ctor_set(v_reuseFailAlloc_230_, 1, v_val_221_);
v___x_226_ = v_reuseFailAlloc_230_;
goto v_reusejp_225_;
}
v_reusejp_225_:
{
lean_object* v___x_228_; 
if (v_isShared_224_ == 0)
{
lean_ctor_set(v___x_223_, 0, v___x_226_);
v___x_228_ = v___x_223_;
goto v_reusejp_227_;
}
else
{
lean_object* v_reuseFailAlloc_229_; 
v_reuseFailAlloc_229_ = lean_alloc_ctor(1, 1, 0);
lean_ctor_set(v_reuseFailAlloc_229_, 0, v___x_226_);
v___x_228_ = v_reuseFailAlloc_229_;
goto v_reusejp_227_;
}
v_reusejp_227_:
{
return v___x_228_;
}
}
}
}
}
}
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_ProgramObservationSemantics_observeProgram___boxed(lean_object* v_sort_234_, lean_object* v_program_235_, lean_object* v_contract_236_, lean_object* v_initial_237_){
_start:
{
uint8_t v_sort_boxed_238_; lean_object* v_res_239_; 
v_sort_boxed_238_ = lean_unbox(v_sort_234_);
v_res_239_ = lp_llmlangLogosBinding_LLMLang_ProgramObservationSemantics_observeProgram(v_sort_boxed_238_, v_program_235_, v_contract_236_, v_initial_237_);
return v_res_239_;
}
}
LEAN_EXPORT uint8_t lp_llmlangLogosBinding_LLMLang_ProgramObservationSemantics_ObservationPath_active___redArg(lean_object* v_path_240_, lean_object* v_valuation_241_){
_start:
{
lean_object* v_guards_242_; uint8_t v___x_243_; 
v_guards_242_ = lean_ctor_get(v_path_240_, 0);
lean_inc(v_guards_242_);
lean_dec_ref(v_path_240_);
v___x_243_ = lp_llmlangLogosBinding_List_all___at___00LLMLang_SymbolicCommandSemantics_guardsHold_spec__0(v_valuation_241_, v_guards_242_);
return v___x_243_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_ProgramObservationSemantics_ObservationPath_active___redArg___boxed(lean_object* v_path_244_, lean_object* v_valuation_245_){
_start:
{
uint8_t v_res_246_; lean_object* v_r_247_; 
v_res_246_ = lp_llmlangLogosBinding_LLMLang_ProgramObservationSemantics_ObservationPath_active___redArg(v_path_244_, v_valuation_245_);
v_r_247_ = lean_box(v_res_246_);
return v_r_247_;
}
}
LEAN_EXPORT uint8_t lp_llmlangLogosBinding_LLMLang_ProgramObservationSemantics_ObservationPath_active(uint8_t v_sort_248_, lean_object* v_fields_249_, lean_object* v_path_250_, lean_object* v_valuation_251_){
_start:
{
uint8_t v___x_252_; 
v___x_252_ = lp_llmlangLogosBinding_LLMLang_ProgramObservationSemantics_ObservationPath_active___redArg(v_path_250_, v_valuation_251_);
return v___x_252_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_ProgramObservationSemantics_ObservationPath_active___boxed(lean_object* v_sort_253_, lean_object* v_fields_254_, lean_object* v_path_255_, lean_object* v_valuation_256_){
_start:
{
uint8_t v_sort_boxed_257_; uint8_t v_res_258_; lean_object* v_r_259_; 
v_sort_boxed_257_ = lean_unbox(v_sort_253_);
v_res_258_ = lp_llmlangLogosBinding_LLMLang_ProgramObservationSemantics_ObservationPath_active(v_sort_boxed_257_, v_fields_254_, v_path_255_, v_valuation_256_);
lean_dec(v_fields_254_);
v_r_259_ = lean_box(v_res_258_);
return v_r_259_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_ProgramObservationSemantics_0__LLMLang_ProgramObservationSemantics_observePath(uint8_t v_sort_260_, lean_object* v_program_261_, lean_object* v_contract_262_, lean_object* v_path_263_){
_start:
{
lean_object* v_guards_264_; lean_object* v_result_265_; lean_object* v___x_267_; uint8_t v_isShared_268_; uint8_t v_isSharedCheck_275_; 
v_guards_264_ = lean_ctor_get(v_path_263_, 2);
lean_inc(v_guards_264_);
v_result_265_ = lean_ctor_get(v_program_261_, 1);
v_isSharedCheck_275_ = !lean_is_exclusive(v_program_261_);
if (v_isSharedCheck_275_ == 0)
{
lean_object* v_unused_276_; 
v_unused_276_ = lean_ctor_get(v_program_261_, 0);
lean_dec(v_unused_276_);
v___x_267_ = v_program_261_;
v_isShared_268_ = v_isSharedCheck_275_;
goto v_resetjp_266_;
}
else
{
lean_inc(v_result_265_);
lean_dec(v_program_261_);
v___x_267_ = lean_box(0);
v_isShared_268_ = v_isSharedCheck_275_;
goto v_resetjp_266_;
}
v_resetjp_266_:
{
lean_object* v___x_269_; lean_object* v___x_270_; lean_object* v___x_272_; 
lean_inc_ref(v_path_263_);
v___x_269_ = lp_llmlangLogosBinding_LLMLang_SymbolicCommandSemantics_SymbolicState_lower(v_sort_260_, v_path_263_, v_result_265_);
v___x_270_ = lp_llmlangLogosBinding___private_ProgramObservationSemantics_0__LLMLang_ProgramObservationSemantics_lowerFields(v_path_263_, v_contract_262_);
if (v_isShared_268_ == 0)
{
lean_ctor_set(v___x_267_, 1, v___x_270_);
lean_ctor_set(v___x_267_, 0, v___x_269_);
v___x_272_ = v___x_267_;
goto v_reusejp_271_;
}
else
{
lean_object* v_reuseFailAlloc_274_; 
v_reuseFailAlloc_274_ = lean_alloc_ctor(0, 2, 0);
lean_ctor_set(v_reuseFailAlloc_274_, 0, v___x_269_);
lean_ctor_set(v_reuseFailAlloc_274_, 1, v___x_270_);
v___x_272_ = v_reuseFailAlloc_274_;
goto v_reusejp_271_;
}
v_reusejp_271_:
{
lean_object* v___x_273_; 
v___x_273_ = lean_alloc_ctor(0, 2, 0);
lean_ctor_set(v___x_273_, 0, v_guards_264_);
lean_ctor_set(v___x_273_, 1, v___x_272_);
return v___x_273_;
}
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_ProgramObservationSemantics_0__LLMLang_ProgramObservationSemantics_observePath___boxed(lean_object* v_sort_277_, lean_object* v_program_278_, lean_object* v_contract_279_, lean_object* v_path_280_){
_start:
{
uint8_t v_sort_boxed_281_; lean_object* v_res_282_; 
v_sort_boxed_281_ = lean_unbox(v_sort_277_);
v_res_282_ = lp_llmlangLogosBinding___private_ProgramObservationSemantics_0__LLMLang_ProgramObservationSemantics_observePath(v_sort_boxed_281_, v_program_278_, v_contract_279_, v_path_280_);
return v_res_282_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_mapTR_loop___at___00LLMLang_ProgramObservationSemantics_translateProgramObservations_spec__0(uint8_t v_sort_283_, lean_object* v_program_284_, lean_object* v_contract_285_, lean_object* v_a_286_, lean_object* v_a_287_){
_start:
{
if (lean_obj_tag(v_a_286_) == 0)
{
lean_object* v___x_288_; 
lean_dec(v_contract_285_);
lean_dec_ref(v_program_284_);
v___x_288_ = l_List_reverse___redArg(v_a_287_);
return v___x_288_;
}
else
{
lean_object* v_head_289_; lean_object* v_tail_290_; lean_object* v___x_292_; uint8_t v_isShared_293_; uint8_t v_isSharedCheck_299_; 
v_head_289_ = lean_ctor_get(v_a_286_, 0);
v_tail_290_ = lean_ctor_get(v_a_286_, 1);
v_isSharedCheck_299_ = !lean_is_exclusive(v_a_286_);
if (v_isSharedCheck_299_ == 0)
{
v___x_292_ = v_a_286_;
v_isShared_293_ = v_isSharedCheck_299_;
goto v_resetjp_291_;
}
else
{
lean_inc(v_tail_290_);
lean_inc(v_head_289_);
lean_dec(v_a_286_);
v___x_292_ = lean_box(0);
v_isShared_293_ = v_isSharedCheck_299_;
goto v_resetjp_291_;
}
v_resetjp_291_:
{
lean_object* v___x_294_; lean_object* v___x_296_; 
lean_inc(v_contract_285_);
lean_inc_ref(v_program_284_);
v___x_294_ = lp_llmlangLogosBinding___private_ProgramObservationSemantics_0__LLMLang_ProgramObservationSemantics_observePath(v_sort_283_, v_program_284_, v_contract_285_, v_head_289_);
if (v_isShared_293_ == 0)
{
lean_ctor_set(v___x_292_, 1, v_a_287_);
lean_ctor_set(v___x_292_, 0, v___x_294_);
v___x_296_ = v___x_292_;
goto v_reusejp_295_;
}
else
{
lean_object* v_reuseFailAlloc_298_; 
v_reuseFailAlloc_298_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v_reuseFailAlloc_298_, 0, v___x_294_);
lean_ctor_set(v_reuseFailAlloc_298_, 1, v_a_287_);
v___x_296_ = v_reuseFailAlloc_298_;
goto v_reusejp_295_;
}
v_reusejp_295_:
{
v_a_286_ = v_tail_290_;
v_a_287_ = v___x_296_;
goto _start;
}
}
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_mapTR_loop___at___00LLMLang_ProgramObservationSemantics_translateProgramObservations_spec__0___boxed(lean_object* v_sort_300_, lean_object* v_program_301_, lean_object* v_contract_302_, lean_object* v_a_303_, lean_object* v_a_304_){
_start:
{
uint8_t v_sort_boxed_305_; lean_object* v_res_306_; 
v_sort_boxed_305_ = lean_unbox(v_sort_300_);
v_res_306_ = lp_llmlangLogosBinding_List_mapTR_loop___at___00LLMLang_ProgramObservationSemantics_translateProgramObservations_spec__0(v_sort_boxed_305_, v_program_301_, v_contract_302_, v_a_303_, v_a_304_);
return v_res_306_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_ProgramObservationSemantics_translateProgramObservations(uint8_t v_sort_307_, lean_object* v_program_308_, lean_object* v_contract_309_, lean_object* v_entry_310_){
_start:
{
lean_object* v___x_311_; 
lean_inc_ref(v_entry_310_);
lean_inc(v_contract_309_);
lean_inc_ref(v_program_308_);
v___x_311_ = lp_llmlangLogosBinding_LLMLang_ProgramObservationSemantics_checkObservedProgram___redArg(v_program_308_, v_contract_309_, v_entry_310_);
if (lean_obj_tag(v___x_311_) == 0)
{
lean_object* v___x_312_; 
lean_dec_ref(v_entry_310_);
lean_dec(v_contract_309_);
lean_dec_ref(v_program_308_);
v___x_312_ = lean_box(0);
return v___x_312_;
}
else
{
lean_object* v_body_313_; lean_object* v___x_314_; 
lean_dec_ref_known(v___x_311_, 1);
v_body_313_ = lean_ctor_get(v_program_308_, 0);
lean_inc(v_body_313_);
v___x_314_ = lp_llmlangLogosBinding_LLMLang_SymbolicCommandSemantics_translateCommands(v_body_313_, v_entry_310_);
if (lean_obj_tag(v___x_314_) == 0)
{
lean_object* v___x_315_; 
lean_dec(v_contract_309_);
lean_dec_ref(v_program_308_);
v___x_315_ = lean_box(0);
return v___x_315_;
}
else
{
lean_object* v_val_316_; lean_object* v___x_318_; uint8_t v_isShared_319_; uint8_t v_isSharedCheck_325_; 
v_val_316_ = lean_ctor_get(v___x_314_, 0);
v_isSharedCheck_325_ = !lean_is_exclusive(v___x_314_);
if (v_isSharedCheck_325_ == 0)
{
v___x_318_ = v___x_314_;
v_isShared_319_ = v_isSharedCheck_325_;
goto v_resetjp_317_;
}
else
{
lean_inc(v_val_316_);
lean_dec(v___x_314_);
v___x_318_ = lean_box(0);
v_isShared_319_ = v_isSharedCheck_325_;
goto v_resetjp_317_;
}
v_resetjp_317_:
{
lean_object* v___x_320_; lean_object* v___x_321_; lean_object* v___x_323_; 
v___x_320_ = lean_box(0);
v___x_321_ = lp_llmlangLogosBinding_List_mapTR_loop___at___00LLMLang_ProgramObservationSemantics_translateProgramObservations_spec__0(v_sort_307_, v_program_308_, v_contract_309_, v_val_316_, v___x_320_);
if (v_isShared_319_ == 0)
{
lean_ctor_set(v___x_318_, 0, v___x_321_);
v___x_323_ = v___x_318_;
goto v_reusejp_322_;
}
else
{
lean_object* v_reuseFailAlloc_324_; 
v_reuseFailAlloc_324_ = lean_alloc_ctor(1, 1, 0);
lean_ctor_set(v_reuseFailAlloc_324_, 0, v___x_321_);
v___x_323_ = v_reuseFailAlloc_324_;
goto v_reusejp_322_;
}
v_reusejp_322_:
{
return v___x_323_;
}
}
}
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_ProgramObservationSemantics_translateProgramObservations___boxed(lean_object* v_sort_326_, lean_object* v_program_327_, lean_object* v_contract_328_, lean_object* v_entry_329_){
_start:
{
uint8_t v_sort_boxed_330_; lean_object* v_res_331_; 
v_sort_boxed_330_ = lean_unbox(v_sort_326_);
v_res_331_ = lp_llmlangLogosBinding_LLMLang_ProgramObservationSemantics_translateProgramObservations(v_sort_boxed_330_, v_program_327_, v_contract_328_, v_entry_329_);
return v_res_331_;
}
}
lean_object* initialize_Init(uint8_t builtin);
lean_object* initialize_Init(uint8_t builtin);
lean_object* initialize_llmlangLogosBinding_SymbolicCommandSemantics(uint8_t builtin);
void lean_initialize_runtime_module();
static bool _G_initialized = false;
LEAN_EXPORT lean_object* initialize_llmlangLogosBinding_ProgramObservationSemantics(uint8_t builtin) {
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
return lean_io_result_mk_ok(lean_box(0));
}
#ifdef __cplusplus
}
#endif
