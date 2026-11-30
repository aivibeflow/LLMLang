// Lean compiler output
// Module: SourceCommandSemantics
// Imports: public import Init public meta import Init public import CheckedSourceSemantics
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
uint8_t lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableWellFormed__1(lean_object*);
uint8_t lean_nat_dec_eq(lean_object*, lean_object*);
lean_object* lp_llmlangLogosBinding_List_find_x3f___at___00LLMLang_SourceSyntax_lookupDeclaration_spec__0(lean_object*, lean_object*);
lean_object* lean_obj_tag_nat(lean_object*);
uint8_t lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableAllows(lean_object*, uint8_t, lean_object*);
uint8_t lp_llmlangLogosBinding_LLMLang_CheckedSourceSemantics_instDecidableExpressionWellTyped___redArg(lean_object*, lean_object*);
lean_object* l_List_reverse___redArg(lean_object*);
uint8_t lp_llmlangLogosBinding_LLMLang_CheckedSourceSemantics_instDecidableSatisfies(lean_object*, lean_object*);
lean_object* lp_llmlangLogosBinding_LLMLang_CheckedSourceSemantics_evaluateChecked(uint8_t, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceCommandSemantics_WriteTarget_ctorIdx___impl(lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceCommandSemantics_WriteTarget_ctorIdx___impl___boxed(lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceCommandSemantics_WriteTarget_ctorElim___redArg(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceCommandSemantics_WriteTarget_ctorElim(lean_object*, lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceCommandSemantics_WriteTarget_ctorElim___boxed(lean_object*, lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceCommandSemantics_WriteTarget_local_elim___redArg(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceCommandSemantics_WriteTarget_local_elim(lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceCommandSemantics_WriteTarget_state_elim___redArg(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceCommandSemantics_WriteTarget_state_elim(lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceCommandSemantics_WriteTarget_id(lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceCommandSemantics_WriteTarget_id___boxed(lean_object*);
LEAN_EXPORT uint8_t lp_llmlangLogosBinding_LLMLang_SourceCommandSemantics_WriteTarget_role(lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceCommandSemantics_WriteTarget_role___boxed(lean_object*);
LEAN_EXPORT uint8_t lp_llmlangLogosBinding_LLMLang_SourceCommandSemantics_WriteTarget_permitted(lean_object*, lean_object*, uint8_t);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceCommandSemantics_WriteTarget_permitted___boxed(lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceCommandSemantics_Command_ctorIdx___impl(lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceCommandSemantics_Command_ctorIdx___impl___boxed(lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceCommandSemantics_Command_ctorElim___redArg(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceCommandSemantics_Command_ctorElim(lean_object*, lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceCommandSemantics_Command_ctorElim___boxed(lean_object*, lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceCommandSemantics_Command_skip_elim___redArg(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceCommandSemantics_Command_skip_elim(lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceCommandSemantics_Command_assign_elim___redArg(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceCommandSemantics_Command_assign_elim(lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceCommandSemantics_Command_seq_elim___redArg(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceCommandSemantics_Command_seq_elim(lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceCommandSemantics_Command_branch_elim___redArg(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceCommandSemantics_Command_branch_elim(lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT uint8_t lp_llmlangLogosBinding_List_elem___at___00LLMLang_SourceCommandSemantics_Command_check_spec__0(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_elem___at___00LLMLang_SourceCommandSemantics_Command_check_spec__0___boxed(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_filterTR_loop___at___00LLMLang_SourceCommandSemantics_Command_check_spec__1(lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_filterTR_loop___at___00LLMLang_SourceCommandSemantics_Command_check_spec__1___boxed(lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceCommandSemantics_Command_check(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceCommandSemantics_Program_check___redArg(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceCommandSemantics_Program_check(uint8_t, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceCommandSemantics_Program_check___boxed(lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceCommandSemantics_Configuration_write___lam__0(lean_object*, lean_object*, uint8_t, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceCommandSemantics_Configuration_write___lam__0___boxed(lean_object*, lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceCommandSemantics_Configuration_write(uint8_t, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceCommandSemantics_Configuration_write___boxed(lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceCommandSemantics_Command_execute(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SourceCommandSemantics_0__LLMLang_SourceQuerySemantics_asBool_match__1_splitter___redArg(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SourceCommandSemantics_0__LLMLang_SourceQuerySemantics_asBool_match__1_splitter___redArg___boxed(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SourceCommandSemantics_0__LLMLang_SourceQuerySemantics_asBool_match__1_splitter(lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SourceCommandSemantics_0__LLMLang_SourceQuerySemantics_asBool_match__1_splitter___boxed(lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceCommandSemantics_Program_execute(uint8_t, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceCommandSemantics_Program_execute___boxed(lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceCommandSemantics_WriteTarget_ctorIdx___impl(lean_object* v_x_1_){
_start:
{
lean_object* v___x_2_; 
v___x_2_ = lean_obj_tag_nat(v_x_1_);
return v___x_2_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceCommandSemantics_WriteTarget_ctorIdx___impl___boxed(lean_object* v_x_3_){
_start:
{
lean_object* v_res_4_; 
v_res_4_ = lp_llmlangLogosBinding_LLMLang_SourceCommandSemantics_WriteTarget_ctorIdx___impl(v_x_3_);
lean_dec_ref(v_x_3_);
return v_res_4_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceCommandSemantics_WriteTarget_ctorElim___redArg(lean_object* v_t_5_, lean_object* v_k_6_){
_start:
{
lean_object* v_id_7_; lean_object* v___x_8_; 
v_id_7_ = lean_ctor_get(v_t_5_, 0);
lean_inc(v_id_7_);
lean_dec_ref(v_t_5_);
v___x_8_ = lean_apply_1(v_k_6_, v_id_7_);
return v___x_8_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceCommandSemantics_WriteTarget_ctorElim(lean_object* v_motive_9_, lean_object* v_ctorIdx_10_, lean_object* v_t_11_, lean_object* v_h_12_, lean_object* v_k_13_){
_start:
{
lean_object* v___x_14_; 
v___x_14_ = lp_llmlangLogosBinding_LLMLang_SourceCommandSemantics_WriteTarget_ctorElim___redArg(v_t_11_, v_k_13_);
return v___x_14_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceCommandSemantics_WriteTarget_ctorElim___boxed(lean_object* v_motive_15_, lean_object* v_ctorIdx_16_, lean_object* v_t_17_, lean_object* v_h_18_, lean_object* v_k_19_){
_start:
{
lean_object* v_res_20_; 
v_res_20_ = lp_llmlangLogosBinding_LLMLang_SourceCommandSemantics_WriteTarget_ctorElim(v_motive_15_, v_ctorIdx_16_, v_t_17_, v_h_18_, v_k_19_);
lean_dec(v_ctorIdx_16_);
return v_res_20_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceCommandSemantics_WriteTarget_local_elim___redArg(lean_object* v_t_21_, lean_object* v_local_22_){
_start:
{
lean_object* v___x_23_; 
v___x_23_ = lp_llmlangLogosBinding_LLMLang_SourceCommandSemantics_WriteTarget_ctorElim___redArg(v_t_21_, v_local_22_);
return v___x_23_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceCommandSemantics_WriteTarget_local_elim(lean_object* v_motive_24_, lean_object* v_t_25_, lean_object* v_h_26_, lean_object* v_local_27_){
_start:
{
lean_object* v___x_28_; 
v___x_28_ = lp_llmlangLogosBinding_LLMLang_SourceCommandSemantics_WriteTarget_ctorElim___redArg(v_t_25_, v_local_27_);
return v___x_28_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceCommandSemantics_WriteTarget_state_elim___redArg(lean_object* v_t_29_, lean_object* v_state_30_){
_start:
{
lean_object* v___x_31_; 
v___x_31_ = lp_llmlangLogosBinding_LLMLang_SourceCommandSemantics_WriteTarget_ctorElim___redArg(v_t_29_, v_state_30_);
return v___x_31_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceCommandSemantics_WriteTarget_state_elim(lean_object* v_motive_32_, lean_object* v_t_33_, lean_object* v_h_34_, lean_object* v_state_35_){
_start:
{
lean_object* v___x_36_; 
v___x_36_ = lp_llmlangLogosBinding_LLMLang_SourceCommandSemantics_WriteTarget_ctorElim___redArg(v_t_33_, v_state_35_);
return v___x_36_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceCommandSemantics_WriteTarget_id(lean_object* v_x_37_){
_start:
{
lean_object* v_id_38_; 
v_id_38_ = lean_ctor_get(v_x_37_, 0);
lean_inc(v_id_38_);
return v_id_38_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceCommandSemantics_WriteTarget_id___boxed(lean_object* v_x_39_){
_start:
{
lean_object* v_res_40_; 
v_res_40_ = lp_llmlangLogosBinding_LLMLang_SourceCommandSemantics_WriteTarget_id(v_x_39_);
lean_dec_ref(v_x_39_);
return v_res_40_;
}
}
LEAN_EXPORT uint8_t lp_llmlangLogosBinding_LLMLang_SourceCommandSemantics_WriteTarget_role(lean_object* v_x_41_){
_start:
{
if (lean_obj_tag(v_x_41_) == 0)
{
uint8_t v___x_42_; 
v___x_42_ = 1;
return v___x_42_;
}
else
{
uint8_t v___x_43_; 
v___x_43_ = 2;
return v___x_43_;
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceCommandSemantics_WriteTarget_role___boxed(lean_object* v_x_44_){
_start:
{
uint8_t v_res_45_; lean_object* v_r_46_; 
v_res_45_ = lp_llmlangLogosBinding_LLMLang_SourceCommandSemantics_WriteTarget_role(v_x_44_);
lean_dec_ref(v_x_44_);
v_r_46_ = lean_box(v_res_45_);
return v_r_46_;
}
}
LEAN_EXPORT uint8_t lp_llmlangLogosBinding_LLMLang_SourceCommandSemantics_WriteTarget_permitted(lean_object* v_target_47_, lean_object* v_scope_48_, uint8_t v_sort_49_){
_start:
{
uint8_t v___x_50_; 
lean_inc_ref(v_scope_48_);
v___x_50_ = lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableWellFormed__1(v_scope_48_);
if (v___x_50_ == 0)
{
lean_dec_ref(v_scope_48_);
return v___x_50_;
}
else
{
lean_object* v_context_51_; lean_object* v___y_53_; lean_object* v_id_72_; 
v_context_51_ = lean_ctor_get(v_scope_48_, 0);
v_id_72_ = lean_ctor_get(v_target_47_, 0);
v___y_53_ = v_id_72_;
goto v___jp_52_;
v___jp_52_:
{
lean_object* v___x_54_; 
v___x_54_ = lp_llmlangLogosBinding_List_find_x3f___at___00LLMLang_SourceSyntax_lookupDeclaration_spec__0(v___y_53_, v_context_51_);
if (lean_obj_tag(v___x_54_) == 0)
{
uint8_t v___x_55_; 
lean_dec_ref(v_scope_48_);
v___x_55_ = 0;
return v___x_55_;
}
else
{
lean_object* v_val_56_; uint8_t v_role_57_; uint8_t v_sort_58_; uint8_t v___x_59_; lean_object* v___x_60_; lean_object* v___x_61_; lean_object* v___x_62_; lean_object* v___x_63_; uint8_t v___x_64_; 
v_val_56_ = lean_ctor_get(v___x_54_, 0);
lean_inc(v_val_56_);
lean_dec_ref_known(v___x_54_, 1);
v_role_57_ = lean_ctor_get_uint8(v_val_56_, sizeof(void*)*2);
v_sort_58_ = lean_ctor_get_uint8(v_val_56_, sizeof(void*)*2 + 1);
v___x_59_ = lp_llmlangLogosBinding_LLMLang_SourceCommandSemantics_WriteTarget_role(v_target_47_);
v___x_60_ = lean_box(v_role_57_);
v___x_61_ = lean_obj_tag_nat(v___x_60_);
lean_dec(v___x_60_);
v___x_62_ = lean_box(v___x_59_);
v___x_63_ = lean_obj_tag_nat(v___x_62_);
lean_dec(v___x_62_);
v___x_64_ = lean_nat_dec_eq(v___x_61_, v___x_63_);
if (v___x_64_ == 0)
{
lean_dec(v_val_56_);
lean_dec_ref(v_scope_48_);
return v___x_64_;
}
else
{
lean_object* v___x_65_; lean_object* v___x_66_; lean_object* v___x_67_; lean_object* v___x_68_; uint8_t v___x_69_; 
v___x_65_ = lean_box(v_sort_58_);
v___x_66_ = lean_obj_tag_nat(v___x_65_);
lean_dec(v___x_65_);
v___x_67_ = lean_box(v_sort_49_);
v___x_68_ = lean_obj_tag_nat(v___x_67_);
lean_dec(v___x_67_);
v___x_69_ = lean_nat_dec_eq(v___x_66_, v___x_68_);
if (v___x_69_ == 0)
{
lean_dec(v_val_56_);
lean_dec_ref(v_scope_48_);
return v___x_69_;
}
else
{
uint8_t v___x_70_; uint8_t v___x_71_; 
v___x_70_ = 1;
v___x_71_ = lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableAllows(v_scope_48_, v___x_70_, v_val_56_);
if (v___x_71_ == 0)
{
return v___x_71_;
}
else
{
return v___x_50_;
}
}
}
}
}
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceCommandSemantics_WriteTarget_permitted___boxed(lean_object* v_target_73_, lean_object* v_scope_74_, lean_object* v_sort_75_){
_start:
{
uint8_t v_sort_boxed_76_; uint8_t v_res_77_; lean_object* v_r_78_; 
v_sort_boxed_76_ = lean_unbox(v_sort_75_);
v_res_77_ = lp_llmlangLogosBinding_LLMLang_SourceCommandSemantics_WriteTarget_permitted(v_target_73_, v_scope_74_, v_sort_boxed_76_);
lean_dec_ref(v_target_73_);
v_r_78_ = lean_box(v_res_77_);
return v_r_78_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceCommandSemantics_Command_ctorIdx___impl(lean_object* v_x_79_){
_start:
{
lean_object* v___x_80_; 
v___x_80_ = lean_obj_tag_nat(v_x_79_);
return v___x_80_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceCommandSemantics_Command_ctorIdx___impl___boxed(lean_object* v_x_81_){
_start:
{
lean_object* v_res_82_; 
v_res_82_ = lp_llmlangLogosBinding_LLMLang_SourceCommandSemantics_Command_ctorIdx___impl(v_x_81_);
lean_dec(v_x_81_);
return v_res_82_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceCommandSemantics_Command_ctorElim___redArg(lean_object* v_t_83_, lean_object* v_k_84_){
_start:
{
switch(lean_obj_tag(v_t_83_))
{
case 0:
{
return v_k_84_;
}
case 1:
{
uint8_t v_sort_85_; lean_object* v_target_86_; lean_object* v_rhs_87_; lean_object* v___x_88_; lean_object* v___x_89_; 
v_sort_85_ = lean_ctor_get_uint8(v_t_83_, sizeof(void*)*2);
v_target_86_ = lean_ctor_get(v_t_83_, 0);
lean_inc_ref(v_target_86_);
v_rhs_87_ = lean_ctor_get(v_t_83_, 1);
lean_inc_ref(v_rhs_87_);
lean_dec_ref_known(v_t_83_, 2);
v___x_88_ = lean_box(v_sort_85_);
v___x_89_ = lean_apply_3(v_k_84_, v___x_88_, v_target_86_, v_rhs_87_);
return v___x_89_;
}
case 2:
{
lean_object* v_first_90_; lean_object* v_second_91_; lean_object* v___x_92_; 
v_first_90_ = lean_ctor_get(v_t_83_, 0);
lean_inc(v_first_90_);
v_second_91_ = lean_ctor_get(v_t_83_, 1);
lean_inc(v_second_91_);
lean_dec_ref_known(v_t_83_, 2);
v___x_92_ = lean_apply_2(v_k_84_, v_first_90_, v_second_91_);
return v___x_92_;
}
default: 
{
lean_object* v_condition_93_; lean_object* v_onTrue_94_; lean_object* v_onFalse_95_; lean_object* v___x_96_; 
v_condition_93_ = lean_ctor_get(v_t_83_, 0);
lean_inc_ref(v_condition_93_);
v_onTrue_94_ = lean_ctor_get(v_t_83_, 1);
lean_inc(v_onTrue_94_);
v_onFalse_95_ = lean_ctor_get(v_t_83_, 2);
lean_inc(v_onFalse_95_);
lean_dec_ref_known(v_t_83_, 3);
v___x_96_ = lean_apply_3(v_k_84_, v_condition_93_, v_onTrue_94_, v_onFalse_95_);
return v___x_96_;
}
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceCommandSemantics_Command_ctorElim(lean_object* v_motive_97_, lean_object* v_ctorIdx_98_, lean_object* v_t_99_, lean_object* v_h_100_, lean_object* v_k_101_){
_start:
{
lean_object* v___x_102_; 
v___x_102_ = lp_llmlangLogosBinding_LLMLang_SourceCommandSemantics_Command_ctorElim___redArg(v_t_99_, v_k_101_);
return v___x_102_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceCommandSemantics_Command_ctorElim___boxed(lean_object* v_motive_103_, lean_object* v_ctorIdx_104_, lean_object* v_t_105_, lean_object* v_h_106_, lean_object* v_k_107_){
_start:
{
lean_object* v_res_108_; 
v_res_108_ = lp_llmlangLogosBinding_LLMLang_SourceCommandSemantics_Command_ctorElim(v_motive_103_, v_ctorIdx_104_, v_t_105_, v_h_106_, v_k_107_);
lean_dec(v_ctorIdx_104_);
return v_res_108_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceCommandSemantics_Command_skip_elim___redArg(lean_object* v_t_109_, lean_object* v_skip_110_){
_start:
{
lean_object* v___x_111_; 
v___x_111_ = lp_llmlangLogosBinding_LLMLang_SourceCommandSemantics_Command_ctorElim___redArg(v_t_109_, v_skip_110_);
return v___x_111_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceCommandSemantics_Command_skip_elim(lean_object* v_motive_112_, lean_object* v_t_113_, lean_object* v_h_114_, lean_object* v_skip_115_){
_start:
{
lean_object* v___x_116_; 
v___x_116_ = lp_llmlangLogosBinding_LLMLang_SourceCommandSemantics_Command_ctorElim___redArg(v_t_113_, v_skip_115_);
return v___x_116_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceCommandSemantics_Command_assign_elim___redArg(lean_object* v_t_117_, lean_object* v_assign_118_){
_start:
{
lean_object* v___x_119_; 
v___x_119_ = lp_llmlangLogosBinding_LLMLang_SourceCommandSemantics_Command_ctorElim___redArg(v_t_117_, v_assign_118_);
return v___x_119_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceCommandSemantics_Command_assign_elim(lean_object* v_motive_120_, lean_object* v_t_121_, lean_object* v_h_122_, lean_object* v_assign_123_){
_start:
{
lean_object* v___x_124_; 
v___x_124_ = lp_llmlangLogosBinding_LLMLang_SourceCommandSemantics_Command_ctorElim___redArg(v_t_121_, v_assign_123_);
return v___x_124_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceCommandSemantics_Command_seq_elim___redArg(lean_object* v_t_125_, lean_object* v_seq_126_){
_start:
{
lean_object* v___x_127_; 
v___x_127_ = lp_llmlangLogosBinding_LLMLang_SourceCommandSemantics_Command_ctorElim___redArg(v_t_125_, v_seq_126_);
return v___x_127_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceCommandSemantics_Command_seq_elim(lean_object* v_motive_128_, lean_object* v_t_129_, lean_object* v_h_130_, lean_object* v_seq_131_){
_start:
{
lean_object* v___x_132_; 
v___x_132_ = lp_llmlangLogosBinding_LLMLang_SourceCommandSemantics_Command_ctorElim___redArg(v_t_129_, v_seq_131_);
return v___x_132_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceCommandSemantics_Command_branch_elim___redArg(lean_object* v_t_133_, lean_object* v_branch_134_){
_start:
{
lean_object* v___x_135_; 
v___x_135_ = lp_llmlangLogosBinding_LLMLang_SourceCommandSemantics_Command_ctorElim___redArg(v_t_133_, v_branch_134_);
return v___x_135_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceCommandSemantics_Command_branch_elim(lean_object* v_motive_136_, lean_object* v_t_137_, lean_object* v_h_138_, lean_object* v_branch_139_){
_start:
{
lean_object* v___x_140_; 
v___x_140_ = lp_llmlangLogosBinding_LLMLang_SourceCommandSemantics_Command_ctorElim___redArg(v_t_137_, v_branch_139_);
return v___x_140_;
}
}
LEAN_EXPORT uint8_t lp_llmlangLogosBinding_List_elem___at___00LLMLang_SourceCommandSemantics_Command_check_spec__0(lean_object* v_a_141_, lean_object* v_x_142_){
_start:
{
if (lean_obj_tag(v_x_142_) == 0)
{
uint8_t v___x_143_; 
v___x_143_ = 0;
return v___x_143_;
}
else
{
lean_object* v_head_144_; lean_object* v_tail_145_; uint8_t v___x_146_; 
v_head_144_ = lean_ctor_get(v_x_142_, 0);
v_tail_145_ = lean_ctor_get(v_x_142_, 1);
v___x_146_ = lean_nat_dec_eq(v_a_141_, v_head_144_);
if (v___x_146_ == 0)
{
v_x_142_ = v_tail_145_;
goto _start;
}
else
{
return v___x_146_;
}
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_elem___at___00LLMLang_SourceCommandSemantics_Command_check_spec__0___boxed(lean_object* v_a_148_, lean_object* v_x_149_){
_start:
{
uint8_t v_res_150_; lean_object* v_r_151_; 
v_res_150_ = lp_llmlangLogosBinding_List_elem___at___00LLMLang_SourceCommandSemantics_Command_check_spec__0(v_a_148_, v_x_149_);
lean_dec(v_x_149_);
lean_dec(v_a_148_);
v_r_151_ = lean_box(v_res_150_);
return v_r_151_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_filterTR_loop___at___00LLMLang_SourceCommandSemantics_Command_check_spec__1(lean_object* v_val_152_, lean_object* v_a_153_, lean_object* v_a_154_){
_start:
{
if (lean_obj_tag(v_a_153_) == 0)
{
lean_object* v___x_155_; 
v___x_155_ = l_List_reverse___redArg(v_a_154_);
return v___x_155_;
}
else
{
lean_object* v_head_156_; lean_object* v_tail_157_; lean_object* v___x_159_; uint8_t v_isShared_160_; uint8_t v_isSharedCheck_167_; 
v_head_156_ = lean_ctor_get(v_a_153_, 0);
v_tail_157_ = lean_ctor_get(v_a_153_, 1);
v_isSharedCheck_167_ = !lean_is_exclusive(v_a_153_);
if (v_isSharedCheck_167_ == 0)
{
v___x_159_ = v_a_153_;
v_isShared_160_ = v_isSharedCheck_167_;
goto v_resetjp_158_;
}
else
{
lean_inc(v_tail_157_);
lean_inc(v_head_156_);
lean_dec(v_a_153_);
v___x_159_ = lean_box(0);
v_isShared_160_ = v_isSharedCheck_167_;
goto v_resetjp_158_;
}
v_resetjp_158_:
{
uint8_t v___x_161_; 
v___x_161_ = lp_llmlangLogosBinding_List_elem___at___00LLMLang_SourceCommandSemantics_Command_check_spec__0(v_head_156_, v_val_152_);
if (v___x_161_ == 0)
{
lean_del_object(v___x_159_);
lean_dec(v_head_156_);
v_a_153_ = v_tail_157_;
goto _start;
}
else
{
lean_object* v___x_164_; 
if (v_isShared_160_ == 0)
{
lean_ctor_set(v___x_159_, 1, v_a_154_);
v___x_164_ = v___x_159_;
goto v_reusejp_163_;
}
else
{
lean_object* v_reuseFailAlloc_166_; 
v_reuseFailAlloc_166_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v_reuseFailAlloc_166_, 0, v_head_156_);
lean_ctor_set(v_reuseFailAlloc_166_, 1, v_a_154_);
v___x_164_ = v_reuseFailAlloc_166_;
goto v_reusejp_163_;
}
v_reusejp_163_:
{
v_a_153_ = v_tail_157_;
v_a_154_ = v___x_164_;
goto _start;
}
}
}
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_filterTR_loop___at___00LLMLang_SourceCommandSemantics_Command_check_spec__1___boxed(lean_object* v_val_168_, lean_object* v_a_169_, lean_object* v_a_170_){
_start:
{
lean_object* v_res_171_; 
v_res_171_ = lp_llmlangLogosBinding_List_filterTR_loop___at___00LLMLang_SourceCommandSemantics_Command_check_spec__1(v_val_168_, v_a_169_, v_a_170_);
lean_dec(v_val_168_);
return v_res_171_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceCommandSemantics_Command_check(lean_object* v_scope_172_, lean_object* v_x_173_){
_start:
{
lean_object* v___y_175_; 
switch(lean_obj_tag(v_x_173_))
{
case 0:
{
lean_object* v_initialized_181_; lean_object* v___x_182_; 
v_initialized_181_ = lean_ctor_get(v_scope_172_, 2);
lean_inc(v_initialized_181_);
lean_dec_ref(v_scope_172_);
v___x_182_ = lean_alloc_ctor(1, 1, 0);
lean_ctor_set(v___x_182_, 0, v_initialized_181_);
return v___x_182_;
}
case 1:
{
uint8_t v_sort_183_; lean_object* v_target_184_; lean_object* v_rhs_185_; uint8_t v___x_186_; 
v_sort_183_ = lean_ctor_get_uint8(v_x_173_, sizeof(void*)*2);
v_target_184_ = lean_ctor_get(v_x_173_, 0);
lean_inc_ref(v_target_184_);
v_rhs_185_ = lean_ctor_get(v_x_173_, 1);
lean_inc_ref(v_rhs_185_);
lean_dec_ref_known(v_x_173_, 2);
lean_inc_ref(v_scope_172_);
v___x_186_ = lp_llmlangLogosBinding_LLMLang_SourceCommandSemantics_WriteTarget_permitted(v_target_184_, v_scope_172_, v_sort_183_);
if (v___x_186_ == 0)
{
lean_object* v___x_187_; 
lean_dec_ref(v_rhs_185_);
lean_dec_ref(v_target_184_);
lean_dec_ref(v_scope_172_);
v___x_187_ = lean_box(0);
return v___x_187_;
}
else
{
uint8_t v___x_188_; 
lean_inc_ref(v_scope_172_);
v___x_188_ = lp_llmlangLogosBinding_LLMLang_CheckedSourceSemantics_instDecidableExpressionWellTyped___redArg(v_scope_172_, v_rhs_185_);
lean_dec_ref(v_rhs_185_);
if (v___x_188_ == 0)
{
lean_object* v___x_189_; 
lean_dec_ref(v_target_184_);
lean_dec_ref(v_scope_172_);
v___x_189_ = lean_box(0);
return v___x_189_;
}
else
{
lean_object* v_id_190_; 
v_id_190_ = lean_ctor_get(v_target_184_, 0);
lean_inc(v_id_190_);
lean_dec_ref(v_target_184_);
v___y_175_ = v_id_190_;
goto v___jp_174_;
}
}
}
case 2:
{
lean_object* v_first_191_; lean_object* v_second_192_; lean_object* v___x_193_; 
v_first_191_ = lean_ctor_get(v_x_173_, 0);
lean_inc(v_first_191_);
v_second_192_ = lean_ctor_get(v_x_173_, 1);
lean_inc(v_second_192_);
lean_dec_ref_known(v_x_173_, 2);
lean_inc_ref(v_scope_172_);
v___x_193_ = lp_llmlangLogosBinding_LLMLang_SourceCommandSemantics_Command_check(v_scope_172_, v_first_191_);
if (lean_obj_tag(v___x_193_) == 0)
{
lean_dec(v_second_192_);
lean_dec_ref(v_scope_172_);
return v___x_193_;
}
else
{
lean_object* v_val_194_; lean_object* v_context_195_; lean_object* v_visible_196_; lean_object* v___x_198_; uint8_t v_isShared_199_; uint8_t v_isSharedCheck_204_; 
v_val_194_ = lean_ctor_get(v___x_193_, 0);
lean_inc(v_val_194_);
lean_dec_ref_known(v___x_193_, 1);
v_context_195_ = lean_ctor_get(v_scope_172_, 0);
v_visible_196_ = lean_ctor_get(v_scope_172_, 1);
v_isSharedCheck_204_ = !lean_is_exclusive(v_scope_172_);
if (v_isSharedCheck_204_ == 0)
{
lean_object* v_unused_205_; 
v_unused_205_ = lean_ctor_get(v_scope_172_, 2);
lean_dec(v_unused_205_);
v___x_198_ = v_scope_172_;
v_isShared_199_ = v_isSharedCheck_204_;
goto v_resetjp_197_;
}
else
{
lean_inc(v_visible_196_);
lean_inc(v_context_195_);
lean_dec(v_scope_172_);
v___x_198_ = lean_box(0);
v_isShared_199_ = v_isSharedCheck_204_;
goto v_resetjp_197_;
}
v_resetjp_197_:
{
lean_object* v___x_201_; 
if (v_isShared_199_ == 0)
{
lean_ctor_set(v___x_198_, 2, v_val_194_);
v___x_201_ = v___x_198_;
goto v_reusejp_200_;
}
else
{
lean_object* v_reuseFailAlloc_203_; 
v_reuseFailAlloc_203_ = lean_alloc_ctor(0, 3, 0);
lean_ctor_set(v_reuseFailAlloc_203_, 0, v_context_195_);
lean_ctor_set(v_reuseFailAlloc_203_, 1, v_visible_196_);
lean_ctor_set(v_reuseFailAlloc_203_, 2, v_val_194_);
v___x_201_ = v_reuseFailAlloc_203_;
goto v_reusejp_200_;
}
v_reusejp_200_:
{
v_scope_172_ = v___x_201_;
v_x_173_ = v_second_192_;
goto _start;
}
}
}
}
default: 
{
lean_object* v_condition_206_; lean_object* v_onTrue_207_; lean_object* v_onFalse_208_; uint8_t v___x_209_; 
v_condition_206_ = lean_ctor_get(v_x_173_, 0);
lean_inc_ref(v_condition_206_);
v_onTrue_207_ = lean_ctor_get(v_x_173_, 1);
lean_inc(v_onTrue_207_);
v_onFalse_208_ = lean_ctor_get(v_x_173_, 2);
lean_inc(v_onFalse_208_);
lean_dec_ref_known(v_x_173_, 3);
lean_inc_ref(v_scope_172_);
v___x_209_ = lp_llmlangLogosBinding_LLMLang_CheckedSourceSemantics_instDecidableExpressionWellTyped___redArg(v_scope_172_, v_condition_206_);
lean_dec_ref(v_condition_206_);
if (v___x_209_ == 0)
{
lean_object* v___x_210_; 
lean_dec(v_onFalse_208_);
lean_dec(v_onTrue_207_);
lean_dec_ref(v_scope_172_);
v___x_210_ = lean_box(0);
return v___x_210_;
}
else
{
lean_object* v___x_211_; 
lean_inc_ref(v_scope_172_);
v___x_211_ = lp_llmlangLogosBinding_LLMLang_SourceCommandSemantics_Command_check(v_scope_172_, v_onTrue_207_);
if (lean_obj_tag(v___x_211_) == 0)
{
lean_dec(v_onFalse_208_);
lean_dec_ref(v_scope_172_);
return v___x_211_;
}
else
{
lean_object* v_val_212_; lean_object* v___x_213_; 
v_val_212_ = lean_ctor_get(v___x_211_, 0);
lean_inc(v_val_212_);
lean_dec_ref_known(v___x_211_, 1);
v___x_213_ = lp_llmlangLogosBinding_LLMLang_SourceCommandSemantics_Command_check(v_scope_172_, v_onFalse_208_);
if (lean_obj_tag(v___x_213_) == 0)
{
lean_dec(v_val_212_);
return v___x_213_;
}
else
{
lean_object* v_val_214_; lean_object* v___x_216_; uint8_t v_isShared_217_; uint8_t v_isSharedCheck_223_; 
v_val_214_ = lean_ctor_get(v___x_213_, 0);
v_isSharedCheck_223_ = !lean_is_exclusive(v___x_213_);
if (v_isSharedCheck_223_ == 0)
{
v___x_216_ = v___x_213_;
v_isShared_217_ = v_isSharedCheck_223_;
goto v_resetjp_215_;
}
else
{
lean_inc(v_val_214_);
lean_dec(v___x_213_);
v___x_216_ = lean_box(0);
v_isShared_217_ = v_isSharedCheck_223_;
goto v_resetjp_215_;
}
v_resetjp_215_:
{
lean_object* v___x_218_; lean_object* v___x_219_; lean_object* v___x_221_; 
v___x_218_ = lean_box(0);
v___x_219_ = lp_llmlangLogosBinding_List_filterTR_loop___at___00LLMLang_SourceCommandSemantics_Command_check_spec__1(v_val_214_, v_val_212_, v___x_218_);
lean_dec(v_val_214_);
if (v_isShared_217_ == 0)
{
lean_ctor_set(v___x_216_, 0, v___x_219_);
v___x_221_ = v___x_216_;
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
}
}
}
}
}
v___jp_174_:
{
lean_object* v_initialized_176_; uint8_t v___x_177_; 
v_initialized_176_ = lean_ctor_get(v_scope_172_, 2);
lean_inc(v_initialized_176_);
lean_dec_ref(v_scope_172_);
v___x_177_ = lp_llmlangLogosBinding_List_elem___at___00LLMLang_SourceCommandSemantics_Command_check_spec__0(v___y_175_, v_initialized_176_);
if (v___x_177_ == 0)
{
lean_object* v___x_178_; lean_object* v___x_179_; 
v___x_178_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v___x_178_, 0, v___y_175_);
lean_ctor_set(v___x_178_, 1, v_initialized_176_);
v___x_179_ = lean_alloc_ctor(1, 1, 0);
lean_ctor_set(v___x_179_, 0, v___x_178_);
return v___x_179_;
}
else
{
lean_object* v___x_180_; 
lean_dec(v___y_175_);
v___x_180_ = lean_alloc_ctor(1, 1, 0);
lean_ctor_set(v___x_180_, 0, v_initialized_176_);
return v___x_180_;
}
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceCommandSemantics_Program_check___redArg(lean_object* v_program_224_, lean_object* v_entry_225_){
_start:
{
uint8_t v___x_226_; 
lean_inc_ref(v_entry_225_);
v___x_226_ = lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableWellFormed__1(v_entry_225_);
if (v___x_226_ == 0)
{
lean_object* v___x_227_; 
lean_dec_ref(v_entry_225_);
lean_dec_ref(v_program_224_);
v___x_227_ = lean_box(0);
return v___x_227_;
}
else
{
lean_object* v_body_228_; lean_object* v_result_229_; lean_object* v___x_230_; 
v_body_228_ = lean_ctor_get(v_program_224_, 0);
lean_inc(v_body_228_);
v_result_229_ = lean_ctor_get(v_program_224_, 1);
lean_inc_ref(v_result_229_);
lean_dec_ref(v_program_224_);
lean_inc_ref(v_entry_225_);
v___x_230_ = lp_llmlangLogosBinding_LLMLang_SourceCommandSemantics_Command_check(v_entry_225_, v_body_228_);
if (lean_obj_tag(v___x_230_) == 0)
{
lean_object* v___x_231_; 
lean_dec_ref(v_result_229_);
lean_dec_ref(v_entry_225_);
v___x_231_ = lean_box(0);
return v___x_231_;
}
else
{
lean_object* v_val_232_; lean_object* v___x_234_; uint8_t v_isShared_235_; uint8_t v_isSharedCheck_251_; 
v_val_232_ = lean_ctor_get(v___x_230_, 0);
v_isSharedCheck_251_ = !lean_is_exclusive(v___x_230_);
if (v_isSharedCheck_251_ == 0)
{
v___x_234_ = v___x_230_;
v_isShared_235_ = v_isSharedCheck_251_;
goto v_resetjp_233_;
}
else
{
lean_inc(v_val_232_);
lean_dec(v___x_230_);
v___x_234_ = lean_box(0);
v_isShared_235_ = v_isSharedCheck_251_;
goto v_resetjp_233_;
}
v_resetjp_233_:
{
lean_object* v_context_236_; lean_object* v_visible_237_; lean_object* v___x_239_; uint8_t v_isShared_240_; uint8_t v_isSharedCheck_249_; 
v_context_236_ = lean_ctor_get(v_entry_225_, 0);
v_visible_237_ = lean_ctor_get(v_entry_225_, 1);
v_isSharedCheck_249_ = !lean_is_exclusive(v_entry_225_);
if (v_isSharedCheck_249_ == 0)
{
lean_object* v_unused_250_; 
v_unused_250_ = lean_ctor_get(v_entry_225_, 2);
lean_dec(v_unused_250_);
v___x_239_ = v_entry_225_;
v_isShared_240_ = v_isSharedCheck_249_;
goto v_resetjp_238_;
}
else
{
lean_inc(v_visible_237_);
lean_inc(v_context_236_);
lean_dec(v_entry_225_);
v___x_239_ = lean_box(0);
v_isShared_240_ = v_isSharedCheck_249_;
goto v_resetjp_238_;
}
v_resetjp_238_:
{
lean_object* v___x_242_; 
if (v_isShared_240_ == 0)
{
lean_ctor_set(v___x_239_, 2, v_val_232_);
v___x_242_ = v___x_239_;
goto v_reusejp_241_;
}
else
{
lean_object* v_reuseFailAlloc_248_; 
v_reuseFailAlloc_248_ = lean_alloc_ctor(0, 3, 0);
lean_ctor_set(v_reuseFailAlloc_248_, 0, v_context_236_);
lean_ctor_set(v_reuseFailAlloc_248_, 1, v_visible_237_);
lean_ctor_set(v_reuseFailAlloc_248_, 2, v_val_232_);
v___x_242_ = v_reuseFailAlloc_248_;
goto v_reusejp_241_;
}
v_reusejp_241_:
{
uint8_t v___x_243_; 
lean_inc_ref(v___x_242_);
v___x_243_ = lp_llmlangLogosBinding_LLMLang_CheckedSourceSemantics_instDecidableExpressionWellTyped___redArg(v___x_242_, v_result_229_);
lean_dec_ref(v_result_229_);
if (v___x_243_ == 0)
{
lean_object* v___x_244_; 
lean_dec_ref(v___x_242_);
lean_del_object(v___x_234_);
v___x_244_ = lean_box(0);
return v___x_244_;
}
else
{
lean_object* v___x_246_; 
if (v_isShared_235_ == 0)
{
lean_ctor_set(v___x_234_, 0, v___x_242_);
v___x_246_ = v___x_234_;
goto v_reusejp_245_;
}
else
{
lean_object* v_reuseFailAlloc_247_; 
v_reuseFailAlloc_247_ = lean_alloc_ctor(1, 1, 0);
lean_ctor_set(v_reuseFailAlloc_247_, 0, v___x_242_);
v___x_246_ = v_reuseFailAlloc_247_;
goto v_reusejp_245_;
}
v_reusejp_245_:
{
return v___x_246_;
}
}
}
}
}
}
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceCommandSemantics_Program_check(uint8_t v_sort_252_, lean_object* v_program_253_, lean_object* v_entry_254_){
_start:
{
lean_object* v___x_255_; 
v___x_255_ = lp_llmlangLogosBinding_LLMLang_SourceCommandSemantics_Program_check___redArg(v_program_253_, v_entry_254_);
return v___x_255_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceCommandSemantics_Program_check___boxed(lean_object* v_sort_256_, lean_object* v_program_257_, lean_object* v_entry_258_){
_start:
{
uint8_t v_sort_boxed_259_; lean_object* v_res_260_; 
v_sort_boxed_259_ = lean_unbox(v_sort_256_);
v_res_260_ = lp_llmlangLogosBinding_LLMLang_SourceCommandSemantics_Program_check(v_sort_boxed_259_, v_program_257_, v_entry_258_);
return v_res_260_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceCommandSemantics_Configuration_write___lam__0(lean_object* v___y_261_, lean_object* v_env_262_, uint8_t v_sort_263_, lean_object* v_value_264_, lean_object* v_id_265_){
_start:
{
uint8_t v___x_266_; 
v___x_266_ = lean_nat_dec_eq(v_id_265_, v___y_261_);
if (v___x_266_ == 0)
{
lean_object* v___x_267_; 
lean_dec_ref(v_value_264_);
v___x_267_ = lean_apply_1(v_env_262_, v_id_265_);
return v___x_267_;
}
else
{
lean_object* v___x_268_; lean_object* v___x_269_; lean_object* v___x_270_; 
lean_dec(v_id_265_);
lean_dec_ref(v_env_262_);
v___x_268_ = lean_box(v_sort_263_);
v___x_269_ = lean_alloc_ctor(0, 2, 0);
lean_ctor_set(v___x_269_, 0, v___x_268_);
lean_ctor_set(v___x_269_, 1, v_value_264_);
v___x_270_ = lean_alloc_ctor(1, 1, 0);
lean_ctor_set(v___x_270_, 0, v___x_269_);
return v___x_270_;
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceCommandSemantics_Configuration_write___lam__0___boxed(lean_object* v___y_271_, lean_object* v_env_272_, lean_object* v_sort_273_, lean_object* v_value_274_, lean_object* v_id_275_){
_start:
{
uint8_t v_sort_boxed_276_; lean_object* v_res_277_; 
v_sort_boxed_276_ = lean_unbox(v_sort_273_);
v_res_277_ = lp_llmlangLogosBinding_LLMLang_SourceCommandSemantics_Configuration_write___lam__0(v___y_271_, v_env_272_, v_sort_boxed_276_, v_value_274_, v_id_275_);
lean_dec(v___y_271_);
return v_res_277_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceCommandSemantics_Configuration_write(uint8_t v_sort_278_, lean_object* v_configuration_279_, lean_object* v_target_280_, lean_object* v_value_281_){
_start:
{
lean_object* v_scope_282_; lean_object* v_env_283_; lean_object* v___x_285_; uint8_t v_isShared_286_; uint8_t v_isSharedCheck_310_; 
v_scope_282_ = lean_ctor_get(v_configuration_279_, 0);
v_env_283_ = lean_ctor_get(v_configuration_279_, 1);
v_isSharedCheck_310_ = !lean_is_exclusive(v_configuration_279_);
if (v_isSharedCheck_310_ == 0)
{
v___x_285_ = v_configuration_279_;
v_isShared_286_ = v_isSharedCheck_310_;
goto v_resetjp_284_;
}
else
{
lean_inc(v_env_283_);
lean_inc(v_scope_282_);
lean_dec(v_configuration_279_);
v___x_285_ = lean_box(0);
v_isShared_286_ = v_isSharedCheck_310_;
goto v_resetjp_284_;
}
v_resetjp_284_:
{
lean_object* v_context_287_; lean_object* v_visible_288_; lean_object* v_initialized_289_; lean_object* v___x_291_; uint8_t v_isShared_292_; uint8_t v_isSharedCheck_309_; 
v_context_287_ = lean_ctor_get(v_scope_282_, 0);
v_visible_288_ = lean_ctor_get(v_scope_282_, 1);
v_initialized_289_ = lean_ctor_get(v_scope_282_, 2);
v_isSharedCheck_309_ = !lean_is_exclusive(v_scope_282_);
if (v_isSharedCheck_309_ == 0)
{
v___x_291_ = v_scope_282_;
v_isShared_292_ = v_isSharedCheck_309_;
goto v_resetjp_290_;
}
else
{
lean_inc(v_initialized_289_);
lean_inc(v_visible_288_);
lean_inc(v_context_287_);
lean_dec(v_scope_282_);
v___x_291_ = lean_box(0);
v_isShared_292_ = v_isSharedCheck_309_;
goto v_resetjp_290_;
}
v_resetjp_290_:
{
lean_object* v___y_294_; lean_object* v___y_295_; lean_object* v___y_303_; lean_object* v_id_308_; 
v_id_308_ = lean_ctor_get(v_target_280_, 0);
lean_inc(v_id_308_);
lean_dec_ref(v_target_280_);
v___y_303_ = v_id_308_;
goto v___jp_302_;
v___jp_293_:
{
lean_object* v___x_297_; 
if (v_isShared_292_ == 0)
{
lean_ctor_set(v___x_291_, 2, v___y_295_);
v___x_297_ = v___x_291_;
goto v_reusejp_296_;
}
else
{
lean_object* v_reuseFailAlloc_301_; 
v_reuseFailAlloc_301_ = lean_alloc_ctor(0, 3, 0);
lean_ctor_set(v_reuseFailAlloc_301_, 0, v_context_287_);
lean_ctor_set(v_reuseFailAlloc_301_, 1, v_visible_288_);
lean_ctor_set(v_reuseFailAlloc_301_, 2, v___y_295_);
v___x_297_ = v_reuseFailAlloc_301_;
goto v_reusejp_296_;
}
v_reusejp_296_:
{
lean_object* v___x_299_; 
if (v_isShared_286_ == 0)
{
lean_ctor_set(v___x_285_, 1, v___y_294_);
lean_ctor_set(v___x_285_, 0, v___x_297_);
v___x_299_ = v___x_285_;
goto v_reusejp_298_;
}
else
{
lean_object* v_reuseFailAlloc_300_; 
v_reuseFailAlloc_300_ = lean_alloc_ctor(0, 2, 0);
lean_ctor_set(v_reuseFailAlloc_300_, 0, v___x_297_);
lean_ctor_set(v_reuseFailAlloc_300_, 1, v___y_294_);
v___x_299_ = v_reuseFailAlloc_300_;
goto v_reusejp_298_;
}
v_reusejp_298_:
{
return v___x_299_;
}
}
}
v___jp_302_:
{
lean_object* v___x_304_; lean_object* v___f_305_; uint8_t v___x_306_; 
v___x_304_ = lean_box(v_sort_278_);
lean_inc(v___y_303_);
v___f_305_ = lean_alloc_closure((void*)(lp_llmlangLogosBinding_LLMLang_SourceCommandSemantics_Configuration_write___lam__0___boxed), 5, 4);
lean_closure_set(v___f_305_, 0, v___y_303_);
lean_closure_set(v___f_305_, 1, v_env_283_);
lean_closure_set(v___f_305_, 2, v___x_304_);
lean_closure_set(v___f_305_, 3, v_value_281_);
v___x_306_ = lp_llmlangLogosBinding_List_elem___at___00LLMLang_SourceCommandSemantics_Command_check_spec__0(v___y_303_, v_initialized_289_);
if (v___x_306_ == 0)
{
lean_object* v___x_307_; 
v___x_307_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v___x_307_, 0, v___y_303_);
lean_ctor_set(v___x_307_, 1, v_initialized_289_);
v___y_294_ = v___f_305_;
v___y_295_ = v___x_307_;
goto v___jp_293_;
}
else
{
lean_dec(v___y_303_);
v___y_294_ = v___f_305_;
v___y_295_ = v_initialized_289_;
goto v___jp_293_;
}
}
}
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceCommandSemantics_Configuration_write___boxed(lean_object* v_sort_311_, lean_object* v_configuration_312_, lean_object* v_target_313_, lean_object* v_value_314_){
_start:
{
uint8_t v_sort_boxed_315_; lean_object* v_res_316_; 
v_sort_boxed_315_ = lean_unbox(v_sort_311_);
v_res_316_ = lp_llmlangLogosBinding_LLMLang_SourceCommandSemantics_Configuration_write(v_sort_boxed_315_, v_configuration_312_, v_target_313_, v_value_314_);
return v_res_316_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceCommandSemantics_Command_execute(lean_object* v_x_317_, lean_object* v_x_318_){
_start:
{
switch(lean_obj_tag(v_x_317_))
{
case 0:
{
lean_object* v___x_319_; 
v___x_319_ = lean_alloc_ctor(1, 1, 0);
lean_ctor_set(v___x_319_, 0, v_x_318_);
return v___x_319_;
}
case 1:
{
uint8_t v_sort_320_; lean_object* v_target_321_; lean_object* v_rhs_322_; lean_object* v_scope_323_; lean_object* v_env_324_; uint8_t v___x_325_; 
v_sort_320_ = lean_ctor_get_uint8(v_x_317_, sizeof(void*)*2);
v_target_321_ = lean_ctor_get(v_x_317_, 0);
lean_inc_ref(v_target_321_);
v_rhs_322_ = lean_ctor_get(v_x_317_, 1);
lean_inc_ref(v_rhs_322_);
lean_dec_ref_known(v_x_317_, 2);
v_scope_323_ = lean_ctor_get(v_x_318_, 0);
v_env_324_ = lean_ctor_get(v_x_318_, 1);
lean_inc_ref(v_scope_323_);
v___x_325_ = lp_llmlangLogosBinding_LLMLang_SourceCommandSemantics_WriteTarget_permitted(v_target_321_, v_scope_323_, v_sort_320_);
if (v___x_325_ == 0)
{
lean_object* v___x_326_; 
lean_dec_ref(v_rhs_322_);
lean_dec_ref(v_target_321_);
lean_dec_ref(v_x_318_);
v___x_326_ = lean_box(0);
return v___x_326_;
}
else
{
lean_object* v___x_327_; 
lean_inc_ref(v_env_324_);
lean_inc_ref(v_scope_323_);
v___x_327_ = lp_llmlangLogosBinding_LLMLang_CheckedSourceSemantics_evaluateChecked(v_sort_320_, v_scope_323_, v_env_324_, v_rhs_322_);
if (lean_obj_tag(v___x_327_) == 0)
{
lean_object* v___x_328_; 
lean_dec_ref(v_target_321_);
lean_dec_ref(v_x_318_);
v___x_328_ = lean_box(0);
return v___x_328_;
}
else
{
lean_object* v_val_329_; lean_object* v___x_331_; uint8_t v_isShared_332_; uint8_t v_isSharedCheck_337_; 
v_val_329_ = lean_ctor_get(v___x_327_, 0);
v_isSharedCheck_337_ = !lean_is_exclusive(v___x_327_);
if (v_isSharedCheck_337_ == 0)
{
v___x_331_ = v___x_327_;
v_isShared_332_ = v_isSharedCheck_337_;
goto v_resetjp_330_;
}
else
{
lean_inc(v_val_329_);
lean_dec(v___x_327_);
v___x_331_ = lean_box(0);
v_isShared_332_ = v_isSharedCheck_337_;
goto v_resetjp_330_;
}
v_resetjp_330_:
{
lean_object* v___x_333_; lean_object* v___x_335_; 
v___x_333_ = lp_llmlangLogosBinding_LLMLang_SourceCommandSemantics_Configuration_write(v_sort_320_, v_x_318_, v_target_321_, v_val_329_);
if (v_isShared_332_ == 0)
{
lean_ctor_set(v___x_331_, 0, v___x_333_);
v___x_335_ = v___x_331_;
goto v_reusejp_334_;
}
else
{
lean_object* v_reuseFailAlloc_336_; 
v_reuseFailAlloc_336_ = lean_alloc_ctor(1, 1, 0);
lean_ctor_set(v_reuseFailAlloc_336_, 0, v___x_333_);
v___x_335_ = v_reuseFailAlloc_336_;
goto v_reusejp_334_;
}
v_reusejp_334_:
{
return v___x_335_;
}
}
}
}
}
case 2:
{
lean_object* v_first_338_; lean_object* v_second_339_; lean_object* v___x_340_; 
v_first_338_ = lean_ctor_get(v_x_317_, 0);
lean_inc(v_first_338_);
v_second_339_ = lean_ctor_get(v_x_317_, 1);
lean_inc(v_second_339_);
lean_dec_ref_known(v_x_317_, 2);
v___x_340_ = lp_llmlangLogosBinding_LLMLang_SourceCommandSemantics_Command_execute(v_first_338_, v_x_318_);
if (lean_obj_tag(v___x_340_) == 0)
{
lean_dec(v_second_339_);
return v___x_340_;
}
else
{
lean_object* v_val_341_; 
v_val_341_ = lean_ctor_get(v___x_340_, 0);
lean_inc(v_val_341_);
lean_dec_ref_known(v___x_340_, 1);
v_x_317_ = v_second_339_;
v_x_318_ = v_val_341_;
goto _start;
}
}
default: 
{
lean_object* v_condition_343_; lean_object* v_onTrue_344_; lean_object* v_onFalse_345_; lean_object* v_scope_346_; lean_object* v_env_347_; uint8_t v___x_348_; lean_object* v___x_349_; 
v_condition_343_ = lean_ctor_get(v_x_317_, 0);
lean_inc_ref(v_condition_343_);
v_onTrue_344_ = lean_ctor_get(v_x_317_, 1);
lean_inc(v_onTrue_344_);
v_onFalse_345_ = lean_ctor_get(v_x_317_, 2);
lean_inc(v_onFalse_345_);
lean_dec_ref_known(v_x_317_, 3);
v_scope_346_ = lean_ctor_get(v_x_318_, 0);
v_env_347_ = lean_ctor_get(v_x_318_, 1);
v___x_348_ = 1;
lean_inc_ref(v_env_347_);
lean_inc_ref(v_scope_346_);
v___x_349_ = lp_llmlangLogosBinding_LLMLang_CheckedSourceSemantics_evaluateChecked(v___x_348_, v_scope_346_, v_env_347_, v_condition_343_);
if (lean_obj_tag(v___x_349_) == 0)
{
lean_object* v___x_350_; 
lean_dec(v_onFalse_345_);
lean_dec(v_onTrue_344_);
lean_dec_ref(v_x_318_);
v___x_350_ = lean_box(0);
return v___x_350_;
}
else
{
lean_object* v_val_351_; uint8_t v_a_352_; 
v_val_351_ = lean_ctor_get(v___x_349_, 0);
lean_inc(v_val_351_);
lean_dec_ref_known(v___x_349_, 1);
v_a_352_ = lean_ctor_get_uint8(v_val_351_, 0);
lean_dec(v_val_351_);
if (v_a_352_ == 0)
{
lean_dec(v_onTrue_344_);
v_x_317_ = v_onFalse_345_;
goto _start;
}
else
{
lean_dec(v_onFalse_345_);
v_x_317_ = v_onTrue_344_;
goto _start;
}
}
}
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SourceCommandSemantics_0__LLMLang_SourceQuerySemantics_asBool_match__1_splitter___redArg(lean_object* v_x_355_, lean_object* v_h__1_356_){
_start:
{
uint8_t v_a_357_; lean_object* v___x_358_; lean_object* v___x_359_; 
v_a_357_ = lean_ctor_get_uint8(v_x_355_, 0);
v___x_358_ = lean_box(v_a_357_);
v___x_359_ = lean_apply_1(v_h__1_356_, v___x_358_);
return v___x_359_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SourceCommandSemantics_0__LLMLang_SourceQuerySemantics_asBool_match__1_splitter___redArg___boxed(lean_object* v_x_360_, lean_object* v_h__1_361_){
_start:
{
lean_object* v_res_362_; 
v_res_362_ = lp_llmlangLogosBinding___private_SourceCommandSemantics_0__LLMLang_SourceQuerySemantics_asBool_match__1_splitter___redArg(v_x_360_, v_h__1_361_);
lean_dec_ref(v_x_360_);
return v_res_362_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SourceCommandSemantics_0__LLMLang_SourceQuerySemantics_asBool_match__1_splitter(lean_object* v_motive_363_, lean_object* v_x_364_, lean_object* v_h__1_365_){
_start:
{
uint8_t v_a_366_; lean_object* v___x_367_; lean_object* v___x_368_; 
v_a_366_ = lean_ctor_get_uint8(v_x_364_, 0);
v___x_367_ = lean_box(v_a_366_);
v___x_368_ = lean_apply_1(v_h__1_365_, v___x_367_);
return v___x_368_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SourceCommandSemantics_0__LLMLang_SourceQuerySemantics_asBool_match__1_splitter___boxed(lean_object* v_motive_369_, lean_object* v_x_370_, lean_object* v_h__1_371_){
_start:
{
lean_object* v_res_372_; 
v_res_372_ = lp_llmlangLogosBinding___private_SourceCommandSemantics_0__LLMLang_SourceQuerySemantics_asBool_match__1_splitter(v_motive_369_, v_x_370_, v_h__1_371_);
lean_dec_ref(v_x_370_);
return v_res_372_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceCommandSemantics_Program_execute(uint8_t v_sort_373_, lean_object* v_program_374_, lean_object* v_initial_375_){
_start:
{
lean_object* v_scope_376_; lean_object* v_env_377_; lean_object* v___x_378_; 
v_scope_376_ = lean_ctor_get(v_initial_375_, 0);
v_env_377_ = lean_ctor_get(v_initial_375_, 1);
lean_inc_ref(v_scope_376_);
lean_inc_ref(v_program_374_);
v___x_378_ = lp_llmlangLogosBinding_LLMLang_SourceCommandSemantics_Program_check___redArg(v_program_374_, v_scope_376_);
if (lean_obj_tag(v___x_378_) == 0)
{
lean_object* v___x_379_; 
lean_dec_ref(v_initial_375_);
lean_dec_ref(v_program_374_);
v___x_379_ = lean_box(0);
return v___x_379_;
}
else
{
uint8_t v___x_380_; 
lean_dec_ref_known(v___x_378_, 1);
lean_inc_ref(v_scope_376_);
lean_inc_ref(v_env_377_);
v___x_380_ = lp_llmlangLogosBinding_LLMLang_CheckedSourceSemantics_instDecidableSatisfies(v_env_377_, v_scope_376_);
if (v___x_380_ == 0)
{
lean_object* v___x_381_; 
lean_dec_ref(v_initial_375_);
lean_dec_ref(v_program_374_);
v___x_381_ = lean_box(0);
return v___x_381_;
}
else
{
lean_object* v_body_382_; lean_object* v_result_383_; lean_object* v___x_385_; uint8_t v_isShared_386_; uint8_t v_isSharedCheck_405_; 
v_body_382_ = lean_ctor_get(v_program_374_, 0);
v_result_383_ = lean_ctor_get(v_program_374_, 1);
v_isSharedCheck_405_ = !lean_is_exclusive(v_program_374_);
if (v_isSharedCheck_405_ == 0)
{
v___x_385_ = v_program_374_;
v_isShared_386_ = v_isSharedCheck_405_;
goto v_resetjp_384_;
}
else
{
lean_inc(v_result_383_);
lean_inc(v_body_382_);
lean_dec(v_program_374_);
v___x_385_ = lean_box(0);
v_isShared_386_ = v_isSharedCheck_405_;
goto v_resetjp_384_;
}
v_resetjp_384_:
{
lean_object* v___x_387_; 
v___x_387_ = lp_llmlangLogosBinding_LLMLang_SourceCommandSemantics_Command_execute(v_body_382_, v_initial_375_);
if (lean_obj_tag(v___x_387_) == 0)
{
lean_object* v___x_388_; 
lean_del_object(v___x_385_);
lean_dec_ref(v_result_383_);
v___x_388_ = lean_box(0);
return v___x_388_;
}
else
{
lean_object* v_val_389_; lean_object* v_scope_390_; lean_object* v_env_391_; lean_object* v___x_392_; 
v_val_389_ = lean_ctor_get(v___x_387_, 0);
lean_inc(v_val_389_);
lean_dec_ref_known(v___x_387_, 1);
v_scope_390_ = lean_ctor_get(v_val_389_, 0);
v_env_391_ = lean_ctor_get(v_val_389_, 1);
lean_inc_ref(v_env_391_);
lean_inc_ref(v_scope_390_);
v___x_392_ = lp_llmlangLogosBinding_LLMLang_CheckedSourceSemantics_evaluateChecked(v_sort_373_, v_scope_390_, v_env_391_, v_result_383_);
if (lean_obj_tag(v___x_392_) == 0)
{
lean_object* v___x_393_; 
lean_dec(v_val_389_);
lean_del_object(v___x_385_);
v___x_393_ = lean_box(0);
return v___x_393_;
}
else
{
lean_object* v_val_394_; lean_object* v___x_396_; uint8_t v_isShared_397_; uint8_t v_isSharedCheck_404_; 
v_val_394_ = lean_ctor_get(v___x_392_, 0);
v_isSharedCheck_404_ = !lean_is_exclusive(v___x_392_);
if (v_isSharedCheck_404_ == 0)
{
v___x_396_ = v___x_392_;
v_isShared_397_ = v_isSharedCheck_404_;
goto v_resetjp_395_;
}
else
{
lean_inc(v_val_394_);
lean_dec(v___x_392_);
v___x_396_ = lean_box(0);
v_isShared_397_ = v_isSharedCheck_404_;
goto v_resetjp_395_;
}
v_resetjp_395_:
{
lean_object* v___x_399_; 
if (v_isShared_386_ == 0)
{
lean_ctor_set(v___x_385_, 1, v_val_394_);
lean_ctor_set(v___x_385_, 0, v_val_389_);
v___x_399_ = v___x_385_;
goto v_reusejp_398_;
}
else
{
lean_object* v_reuseFailAlloc_403_; 
v_reuseFailAlloc_403_ = lean_alloc_ctor(0, 2, 0);
lean_ctor_set(v_reuseFailAlloc_403_, 0, v_val_389_);
lean_ctor_set(v_reuseFailAlloc_403_, 1, v_val_394_);
v___x_399_ = v_reuseFailAlloc_403_;
goto v_reusejp_398_;
}
v_reusejp_398_:
{
lean_object* v___x_401_; 
if (v_isShared_397_ == 0)
{
lean_ctor_set(v___x_396_, 0, v___x_399_);
v___x_401_ = v___x_396_;
goto v_reusejp_400_;
}
else
{
lean_object* v_reuseFailAlloc_402_; 
v_reuseFailAlloc_402_ = lean_alloc_ctor(1, 1, 0);
lean_ctor_set(v_reuseFailAlloc_402_, 0, v___x_399_);
v___x_401_ = v_reuseFailAlloc_402_;
goto v_reusejp_400_;
}
v_reusejp_400_:
{
return v___x_401_;
}
}
}
}
}
}
}
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceCommandSemantics_Program_execute___boxed(lean_object* v_sort_406_, lean_object* v_program_407_, lean_object* v_initial_408_){
_start:
{
uint8_t v_sort_boxed_409_; lean_object* v_res_410_; 
v_sort_boxed_409_ = lean_unbox(v_sort_406_);
v_res_410_ = lp_llmlangLogosBinding_LLMLang_SourceCommandSemantics_Program_execute(v_sort_boxed_409_, v_program_407_, v_initial_408_);
return v_res_410_;
}
}
lean_object* initialize_Init(uint8_t builtin);
lean_object* initialize_Init(uint8_t builtin);
lean_object* initialize_llmlangLogosBinding_CheckedSourceSemantics(uint8_t builtin);
void lean_initialize_runtime_module();
static bool _G_initialized = false;
LEAN_EXPORT lean_object* initialize_llmlangLogosBinding_SourceCommandSemantics(uint8_t builtin) {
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
res = initialize_llmlangLogosBinding_CheckedSourceSemantics(builtin);
if (lean_io_result_is_error(res)) return res;
lean_dec_ref(res);
return lean_io_result_mk_ok(lean_box(0));
}
#ifdef __cplusplus
}
#endif
