// Lean compiler output
// Module: CheckedSourceSemantics
// Imports: public import Init public meta import Init public import SourceSyntax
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
lean_object* l_List_appendTR___redArg(lean_object*, lean_object*);
lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_instDecidableEqExprSort___boxed(lean_object*, lean_object*);
uint8_t l_List_elem___redArg(lean_object*, lean_object*, lean_object*);
uint8_t l_Option_instDecidableEq___redArg(lean_object*, lean_object*, lean_object*);
uint8_t lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableWellFormed__1(lean_object*);
lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_SourceScope_resolveRead(lean_object*, lean_object*);
uint8_t l_List_decidableBAll___redArg(lean_object*, lean_object*);
lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_translateExpr(uint8_t, lean_object*);
lean_object* lean_obj_tag_nat(lean_object*);
uint8_t lean_nat_dec_eq(lean_object*, lean_object*);
lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_instBEqVariableId_beq___boxed(lean_object*, lean_object*);
lean_object* lean_nat_to_int(lean_object*);
lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_evalExpr(uint8_t, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_CheckedSourceSemantics_expressionReads___redArg(lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_CheckedSourceSemantics_expressionReads___redArg___boxed(lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_CheckedSourceSemantics_expressionReads(uint8_t, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_CheckedSourceSemantics_expressionReads___boxed(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_CheckedSourceSemantics_querySymbols___redArg(lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_CheckedSourceSemantics_querySymbols___redArg___boxed(lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_CheckedSourceSemantics_querySymbols(uint8_t, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_CheckedSourceSemantics_querySymbols___boxed(lean_object*, lean_object*);
LEAN_EXPORT uint8_t lp_llmlangLogosBinding_LLMLang_CheckedSourceSemantics_instDecidableExpressionWellTyped___redArg___lam__0(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_CheckedSourceSemantics_instDecidableExpressionWellTyped___redArg___lam__0___boxed(lean_object*, lean_object*);
LEAN_EXPORT uint8_t lp_llmlangLogosBinding_LLMLang_CheckedSourceSemantics_instDecidableExpressionWellTyped___redArg(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_CheckedSourceSemantics_instDecidableExpressionWellTyped___redArg___boxed(lean_object*, lean_object*);
LEAN_EXPORT uint8_t lp_llmlangLogosBinding_LLMLang_CheckedSourceSemantics_instDecidableExpressionWellTyped(uint8_t, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_CheckedSourceSemantics_instDecidableExpressionWellTyped___boxed(lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_CheckedSourceSemantics_checkedTranslate(uint8_t, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_CheckedSourceSemantics_checkedTranslate___boxed(lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_CheckedSourceSemantics_RuntimeEnv_lookup(lean_object*, lean_object*, uint8_t);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_CheckedSourceSemantics_RuntimeEnv_lookup___boxed(lean_object*, lean_object*, lean_object*);
LEAN_EXPORT uint8_t lp_llmlangLogosBinding_LLMLang_CheckedSourceSemantics_instDecidableSatisfies___lam__0(lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_CheckedSourceSemantics_instDecidableSatisfies___lam__0___boxed(lean_object*, lean_object*, lean_object*, lean_object*);
static const lean_closure_object lp_llmlangLogosBinding_LLMLang_CheckedSourceSemantics_instDecidableSatisfies___closed__0_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_closure_object) + sizeof(void*)*0, .m_other = 0, .m_tag = 245}, .m_fun = (void*)lp_llmlangLogosBinding_LLMLang_SourceSyntax_instBEqVariableId_beq___boxed, .m_arity = 2, .m_num_fixed = 0, .m_objs = {} };
static const lean_object* lp_llmlangLogosBinding_LLMLang_CheckedSourceSemantics_instDecidableSatisfies___closed__0 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_CheckedSourceSemantics_instDecidableSatisfies___closed__0_value;
LEAN_EXPORT uint8_t lp_llmlangLogosBinding_LLMLang_CheckedSourceSemantics_instDecidableSatisfies(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_CheckedSourceSemantics_instDecidableSatisfies___boxed(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_CheckedSourceSemantics_RuntimeEnv_read(lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_CheckedSourceSemantics_RuntimeEnv_read___boxed(lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_CheckedSourceSemantics_extendEnvironment(lean_object*, lean_object*, lean_object*, lean_object*, uint8_t);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_CheckedSourceSemantics_extendEnvironment___boxed(lean_object*, lean_object*, lean_object*, lean_object*, lean_object*);
static lean_once_cell_t lp_llmlangLogosBinding___private_CheckedSourceSemantics_0__LLMLang_CheckedSourceSemantics_zeroEnvironment___redArg___closed__0_once = LEAN_ONCE_CELL_INITIALIZER;
static lean_object* lp_llmlangLogosBinding___private_CheckedSourceSemantics_0__LLMLang_CheckedSourceSemantics_zeroEnvironment___redArg___closed__0;
static lean_once_cell_t lp_llmlangLogosBinding___private_CheckedSourceSemantics_0__LLMLang_CheckedSourceSemantics_zeroEnvironment___redArg___closed__1_once = LEAN_ONCE_CELL_INITIALIZER;
static lean_object* lp_llmlangLogosBinding___private_CheckedSourceSemantics_0__LLMLang_CheckedSourceSemantics_zeroEnvironment___redArg___closed__1;
static const lean_ctor_object lp_llmlangLogosBinding___private_CheckedSourceSemantics_0__LLMLang_CheckedSourceSemantics_zeroEnvironment___redArg___closed__2_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*0 + 8, .m_other = 0, .m_tag = 1}, .m_objs = {LEAN_SCALAR_PTR_LITERAL(0, 0, 0, 0, 0, 0, 0, 0)}};
static const lean_object* lp_llmlangLogosBinding___private_CheckedSourceSemantics_0__LLMLang_CheckedSourceSemantics_zeroEnvironment___redArg___closed__2 = (const lean_object*)&lp_llmlangLogosBinding___private_CheckedSourceSemantics_0__LLMLang_CheckedSourceSemantics_zeroEnvironment___redArg___closed__2_value;
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_CheckedSourceSemantics_0__LLMLang_CheckedSourceSemantics_zeroEnvironment___redArg(uint8_t);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_CheckedSourceSemantics_0__LLMLang_CheckedSourceSemantics_zeroEnvironment___redArg___boxed(lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_CheckedSourceSemantics_0__LLMLang_CheckedSourceSemantics_zeroEnvironment(lean_object*, uint8_t);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_CheckedSourceSemantics_0__LLMLang_CheckedSourceSemantics_zeroEnvironment___boxed(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_CheckedSourceSemantics_evaluateChecked(uint8_t, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_CheckedSourceSemantics_evaluateChecked___boxed(lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_CheckedSourceSemantics_expressionReads___redArg(lean_object* v_x_1_){
_start:
{
lean_object* v_a_3_; lean_object* v_b_4_; lean_object* v_a_9_; lean_object* v_b_10_; 
switch(lean_obj_tag(v_x_1_))
{
case 2:
{
lean_object* v_a_14_; uint8_t v___x_15_; lean_object* v___x_16_; lean_object* v___x_17_; lean_object* v___x_18_; 
v_a_14_ = lean_ctor_get(v_x_1_, 0);
v___x_15_ = 0;
lean_inc_ref(v_a_14_);
v___x_16_ = lean_alloc_ctor(0, 1, 1);
lean_ctor_set(v___x_16_, 0, v_a_14_);
lean_ctor_set_uint8(v___x_16_, sizeof(void*)*1, v___x_15_);
v___x_17_ = lean_box(0);
v___x_18_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v___x_18_, 0, v___x_16_);
lean_ctor_set(v___x_18_, 1, v___x_17_);
return v___x_18_;
}
case 3:
{
lean_object* v_a_19_; uint8_t v___x_20_; lean_object* v___x_21_; lean_object* v___x_22_; lean_object* v___x_23_; 
v_a_19_ = lean_ctor_get(v_x_1_, 0);
v___x_20_ = 1;
lean_inc_ref(v_a_19_);
v___x_21_ = lean_alloc_ctor(0, 1, 1);
lean_ctor_set(v___x_21_, 0, v_a_19_);
lean_ctor_set_uint8(v___x_21_, sizeof(void*)*1, v___x_20_);
v___x_22_ = lean_box(0);
v___x_23_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v___x_23_, 0, v___x_21_);
lean_ctor_set(v___x_23_, 1, v___x_22_);
return v___x_23_;
}
case 4:
{
lean_object* v_a_24_; 
v_a_24_ = lean_ctor_get(v_x_1_, 0);
v_x_1_ = v_a_24_;
goto _start;
}
case 5:
{
lean_object* v_a_26_; lean_object* v_a_27_; 
v_a_26_ = lean_ctor_get(v_x_1_, 0);
v_a_27_ = lean_ctor_get(v_x_1_, 1);
v_a_3_ = v_a_26_;
v_b_4_ = v_a_27_;
goto v___jp_2_;
}
case 6:
{
lean_object* v_a_28_; lean_object* v_a_29_; 
v_a_28_ = lean_ctor_get(v_x_1_, 0);
v_a_29_ = lean_ctor_get(v_x_1_, 1);
v_a_3_ = v_a_28_;
v_b_4_ = v_a_29_;
goto v___jp_2_;
}
case 7:
{
lean_object* v_a_30_; 
v_a_30_ = lean_ctor_get(v_x_1_, 1);
v_x_1_ = v_a_30_;
goto _start;
}
case 8:
{
lean_object* v_a_32_; 
v_a_32_ = lean_ctor_get(v_x_1_, 0);
v_x_1_ = v_a_32_;
goto _start;
}
case 9:
{
lean_object* v_a_34_; lean_object* v_a_35_; 
v_a_34_ = lean_ctor_get(v_x_1_, 0);
v_a_35_ = lean_ctor_get(v_x_1_, 1);
v_a_3_ = v_a_34_;
v_b_4_ = v_a_35_;
goto v___jp_2_;
}
case 10:
{
lean_object* v_a_36_; lean_object* v_a_37_; 
v_a_36_ = lean_ctor_get(v_x_1_, 0);
v_a_37_ = lean_ctor_get(v_x_1_, 1);
v_a_9_ = v_a_36_;
v_b_10_ = v_a_37_;
goto v___jp_8_;
}
case 11:
{
lean_object* v_a_38_; lean_object* v_a_39_; 
v_a_38_ = lean_ctor_get(v_x_1_, 0);
v_a_39_ = lean_ctor_get(v_x_1_, 1);
v_a_3_ = v_a_38_;
v_b_4_ = v_a_39_;
goto v___jp_2_;
}
case 12:
{
lean_object* v_a_40_; lean_object* v_a_41_; 
v_a_40_ = lean_ctor_get(v_x_1_, 0);
v_a_41_ = lean_ctor_get(v_x_1_, 1);
v_a_3_ = v_a_40_;
v_b_4_ = v_a_41_;
goto v___jp_2_;
}
case 13:
{
lean_object* v_a_42_; lean_object* v_a_43_; 
v_a_42_ = lean_ctor_get(v_x_1_, 0);
v_a_43_ = lean_ctor_get(v_x_1_, 1);
v_a_9_ = v_a_42_;
v_b_10_ = v_a_43_;
goto v___jp_8_;
}
case 14:
{
lean_object* v_a_44_; lean_object* v_a_45_; 
v_a_44_ = lean_ctor_get(v_x_1_, 0);
v_a_45_ = lean_ctor_get(v_x_1_, 1);
v_a_9_ = v_a_44_;
v_b_10_ = v_a_45_;
goto v___jp_8_;
}
case 15:
{
lean_object* v_a_46_; lean_object* v_a_47_; lean_object* v_a_48_; lean_object* v___x_49_; lean_object* v___x_50_; lean_object* v___x_51_; lean_object* v___x_52_; lean_object* v___x_53_; 
v_a_46_ = lean_ctor_get(v_x_1_, 0);
v_a_47_ = lean_ctor_get(v_x_1_, 1);
v_a_48_ = lean_ctor_get(v_x_1_, 2);
v___x_49_ = lp_llmlangLogosBinding_LLMLang_CheckedSourceSemantics_expressionReads___redArg(v_a_46_);
v___x_50_ = lp_llmlangLogosBinding_LLMLang_CheckedSourceSemantics_expressionReads___redArg(v_a_47_);
v___x_51_ = l_List_appendTR___redArg(v___x_49_, v___x_50_);
v___x_52_ = lp_llmlangLogosBinding_LLMLang_CheckedSourceSemantics_expressionReads___redArg(v_a_48_);
v___x_53_ = l_List_appendTR___redArg(v___x_51_, v___x_52_);
return v___x_53_;
}
case 16:
{
lean_object* v_a_54_; lean_object* v_a_55_; lean_object* v_a_56_; lean_object* v___x_57_; lean_object* v___x_58_; lean_object* v___x_59_; lean_object* v___x_60_; lean_object* v___x_61_; 
v_a_54_ = lean_ctor_get(v_x_1_, 0);
v_a_55_ = lean_ctor_get(v_x_1_, 1);
v_a_56_ = lean_ctor_get(v_x_1_, 2);
v___x_57_ = lp_llmlangLogosBinding_LLMLang_CheckedSourceSemantics_expressionReads___redArg(v_a_54_);
v___x_58_ = lp_llmlangLogosBinding_LLMLang_CheckedSourceSemantics_expressionReads___redArg(v_a_55_);
v___x_59_ = l_List_appendTR___redArg(v___x_57_, v___x_58_);
v___x_60_ = lp_llmlangLogosBinding_LLMLang_CheckedSourceSemantics_expressionReads___redArg(v_a_56_);
v___x_61_ = l_List_appendTR___redArg(v___x_59_, v___x_60_);
return v___x_61_;
}
default: 
{
lean_object* v___x_62_; 
v___x_62_ = lean_box(0);
return v___x_62_;
}
}
v___jp_2_:
{
lean_object* v___x_5_; lean_object* v___x_6_; lean_object* v___x_7_; 
v___x_5_ = lp_llmlangLogosBinding_LLMLang_CheckedSourceSemantics_expressionReads___redArg(v_a_3_);
v___x_6_ = lp_llmlangLogosBinding_LLMLang_CheckedSourceSemantics_expressionReads___redArg(v_b_4_);
v___x_7_ = l_List_appendTR___redArg(v___x_5_, v___x_6_);
return v___x_7_;
}
v___jp_8_:
{
lean_object* v___x_11_; lean_object* v___x_12_; lean_object* v___x_13_; 
v___x_11_ = lp_llmlangLogosBinding_LLMLang_CheckedSourceSemantics_expressionReads___redArg(v_a_9_);
v___x_12_ = lp_llmlangLogosBinding_LLMLang_CheckedSourceSemantics_expressionReads___redArg(v_b_10_);
v___x_13_ = l_List_appendTR___redArg(v___x_11_, v___x_12_);
return v___x_13_;
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_CheckedSourceSemantics_expressionReads___redArg___boxed(lean_object* v_x_63_){
_start:
{
lean_object* v_res_64_; 
v_res_64_ = lp_llmlangLogosBinding_LLMLang_CheckedSourceSemantics_expressionReads___redArg(v_x_63_);
lean_dec_ref(v_x_63_);
return v_res_64_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_CheckedSourceSemantics_expressionReads(uint8_t v_x_65_, lean_object* v_x_66_){
_start:
{
lean_object* v___x_67_; 
v___x_67_ = lp_llmlangLogosBinding_LLMLang_CheckedSourceSemantics_expressionReads___redArg(v_x_66_);
return v___x_67_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_CheckedSourceSemantics_expressionReads___boxed(lean_object* v_x_68_, lean_object* v_x_69_){
_start:
{
uint8_t v_x_415__boxed_70_; lean_object* v_res_71_; 
v_x_415__boxed_70_ = lean_unbox(v_x_68_);
v_res_71_ = lp_llmlangLogosBinding_LLMLang_CheckedSourceSemantics_expressionReads(v_x_415__boxed_70_, v_x_69_);
lean_dec_ref(v_x_69_);
return v_res_71_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_CheckedSourceSemantics_querySymbols___redArg(lean_object* v_x_72_){
_start:
{
lean_object* v_a_74_; lean_object* v_b_75_; lean_object* v_a_80_; lean_object* v_b_81_; 
switch(lean_obj_tag(v_x_72_))
{
case 2:
{
lean_object* v_a_85_; uint8_t v___x_86_; lean_object* v___x_87_; lean_object* v___x_88_; lean_object* v___x_89_; 
v_a_85_ = lean_ctor_get(v_x_72_, 0);
v___x_86_ = 0;
lean_inc_ref(v_a_85_);
v___x_87_ = lean_alloc_ctor(0, 1, 1);
lean_ctor_set(v___x_87_, 0, v_a_85_);
lean_ctor_set_uint8(v___x_87_, sizeof(void*)*1, v___x_86_);
v___x_88_ = lean_box(0);
v___x_89_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v___x_89_, 0, v___x_87_);
lean_ctor_set(v___x_89_, 1, v___x_88_);
return v___x_89_;
}
case 3:
{
lean_object* v_a_90_; uint8_t v___x_91_; lean_object* v___x_92_; lean_object* v___x_93_; lean_object* v___x_94_; 
v_a_90_ = lean_ctor_get(v_x_72_, 0);
v___x_91_ = 1;
lean_inc_ref(v_a_90_);
v___x_92_ = lean_alloc_ctor(0, 1, 1);
lean_ctor_set(v___x_92_, 0, v_a_90_);
lean_ctor_set_uint8(v___x_92_, sizeof(void*)*1, v___x_91_);
v___x_93_ = lean_box(0);
v___x_94_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v___x_94_, 0, v___x_92_);
lean_ctor_set(v___x_94_, 1, v___x_93_);
return v___x_94_;
}
case 4:
{
lean_object* v_a_95_; 
v_a_95_ = lean_ctor_get(v_x_72_, 0);
v_x_72_ = v_a_95_;
goto _start;
}
case 5:
{
lean_object* v_a_97_; lean_object* v_a_98_; 
v_a_97_ = lean_ctor_get(v_x_72_, 0);
v_a_98_ = lean_ctor_get(v_x_72_, 1);
v_a_74_ = v_a_97_;
v_b_75_ = v_a_98_;
goto v___jp_73_;
}
case 6:
{
lean_object* v_a_99_; lean_object* v_a_100_; 
v_a_99_ = lean_ctor_get(v_x_72_, 0);
v_a_100_ = lean_ctor_get(v_x_72_, 1);
v_a_74_ = v_a_99_;
v_b_75_ = v_a_100_;
goto v___jp_73_;
}
case 7:
{
lean_object* v_a_101_; 
v_a_101_ = lean_ctor_get(v_x_72_, 1);
v_x_72_ = v_a_101_;
goto _start;
}
case 8:
{
lean_object* v_a_103_; 
v_a_103_ = lean_ctor_get(v_x_72_, 0);
v_x_72_ = v_a_103_;
goto _start;
}
case 9:
{
lean_object* v_a_105_; lean_object* v_a_106_; 
v_a_105_ = lean_ctor_get(v_x_72_, 0);
v_a_106_ = lean_ctor_get(v_x_72_, 1);
v_a_74_ = v_a_105_;
v_b_75_ = v_a_106_;
goto v___jp_73_;
}
case 10:
{
lean_object* v_a_107_; lean_object* v_a_108_; 
v_a_107_ = lean_ctor_get(v_x_72_, 0);
v_a_108_ = lean_ctor_get(v_x_72_, 1);
v_a_80_ = v_a_107_;
v_b_81_ = v_a_108_;
goto v___jp_79_;
}
case 11:
{
lean_object* v_a_109_; lean_object* v_a_110_; 
v_a_109_ = lean_ctor_get(v_x_72_, 0);
v_a_110_ = lean_ctor_get(v_x_72_, 1);
v_a_74_ = v_a_109_;
v_b_75_ = v_a_110_;
goto v___jp_73_;
}
case 12:
{
lean_object* v_a_111_; lean_object* v_a_112_; 
v_a_111_ = lean_ctor_get(v_x_72_, 0);
v_a_112_ = lean_ctor_get(v_x_72_, 1);
v_a_74_ = v_a_111_;
v_b_75_ = v_a_112_;
goto v___jp_73_;
}
case 13:
{
lean_object* v_a_113_; lean_object* v_a_114_; 
v_a_113_ = lean_ctor_get(v_x_72_, 0);
v_a_114_ = lean_ctor_get(v_x_72_, 1);
v_a_80_ = v_a_113_;
v_b_81_ = v_a_114_;
goto v___jp_79_;
}
case 14:
{
lean_object* v_a_115_; lean_object* v_a_116_; 
v_a_115_ = lean_ctor_get(v_x_72_, 0);
v_a_116_ = lean_ctor_get(v_x_72_, 1);
v_a_80_ = v_a_115_;
v_b_81_ = v_a_116_;
goto v___jp_79_;
}
case 15:
{
lean_object* v_a_117_; lean_object* v_a_118_; lean_object* v_a_119_; lean_object* v___x_120_; lean_object* v___x_121_; lean_object* v___x_122_; lean_object* v___x_123_; lean_object* v___x_124_; 
v_a_117_ = lean_ctor_get(v_x_72_, 0);
v_a_118_ = lean_ctor_get(v_x_72_, 1);
v_a_119_ = lean_ctor_get(v_x_72_, 2);
v___x_120_ = lp_llmlangLogosBinding_LLMLang_CheckedSourceSemantics_querySymbols___redArg(v_a_117_);
v___x_121_ = lp_llmlangLogosBinding_LLMLang_CheckedSourceSemantics_querySymbols___redArg(v_a_118_);
v___x_122_ = l_List_appendTR___redArg(v___x_120_, v___x_121_);
v___x_123_ = lp_llmlangLogosBinding_LLMLang_CheckedSourceSemantics_querySymbols___redArg(v_a_119_);
v___x_124_ = l_List_appendTR___redArg(v___x_122_, v___x_123_);
return v___x_124_;
}
case 16:
{
lean_object* v_a_125_; lean_object* v_a_126_; lean_object* v_a_127_; lean_object* v___x_128_; lean_object* v___x_129_; lean_object* v___x_130_; lean_object* v___x_131_; lean_object* v___x_132_; 
v_a_125_ = lean_ctor_get(v_x_72_, 0);
v_a_126_ = lean_ctor_get(v_x_72_, 1);
v_a_127_ = lean_ctor_get(v_x_72_, 2);
v___x_128_ = lp_llmlangLogosBinding_LLMLang_CheckedSourceSemantics_querySymbols___redArg(v_a_125_);
v___x_129_ = lp_llmlangLogosBinding_LLMLang_CheckedSourceSemantics_querySymbols___redArg(v_a_126_);
v___x_130_ = l_List_appendTR___redArg(v___x_128_, v___x_129_);
v___x_131_ = lp_llmlangLogosBinding_LLMLang_CheckedSourceSemantics_querySymbols___redArg(v_a_127_);
v___x_132_ = l_List_appendTR___redArg(v___x_130_, v___x_131_);
return v___x_132_;
}
default: 
{
lean_object* v___x_133_; 
v___x_133_ = lean_box(0);
return v___x_133_;
}
}
v___jp_73_:
{
lean_object* v___x_76_; lean_object* v___x_77_; lean_object* v___x_78_; 
v___x_76_ = lp_llmlangLogosBinding_LLMLang_CheckedSourceSemantics_querySymbols___redArg(v_a_74_);
v___x_77_ = lp_llmlangLogosBinding_LLMLang_CheckedSourceSemantics_querySymbols___redArg(v_b_75_);
v___x_78_ = l_List_appendTR___redArg(v___x_76_, v___x_77_);
return v___x_78_;
}
v___jp_79_:
{
lean_object* v___x_82_; lean_object* v___x_83_; lean_object* v___x_84_; 
v___x_82_ = lp_llmlangLogosBinding_LLMLang_CheckedSourceSemantics_querySymbols___redArg(v_a_80_);
v___x_83_ = lp_llmlangLogosBinding_LLMLang_CheckedSourceSemantics_querySymbols___redArg(v_b_81_);
v___x_84_ = l_List_appendTR___redArg(v___x_82_, v___x_83_);
return v___x_84_;
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_CheckedSourceSemantics_querySymbols___redArg___boxed(lean_object* v_x_134_){
_start:
{
lean_object* v_res_135_; 
v_res_135_ = lp_llmlangLogosBinding_LLMLang_CheckedSourceSemantics_querySymbols___redArg(v_x_134_);
lean_dec_ref(v_x_134_);
return v_res_135_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_CheckedSourceSemantics_querySymbols(uint8_t v_x_136_, lean_object* v_x_137_){
_start:
{
lean_object* v___x_138_; 
v___x_138_ = lp_llmlangLogosBinding_LLMLang_CheckedSourceSemantics_querySymbols___redArg(v_x_137_);
return v___x_138_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_CheckedSourceSemantics_querySymbols___boxed(lean_object* v_x_139_, lean_object* v_x_140_){
_start:
{
uint8_t v_x_415__boxed_141_; lean_object* v_res_142_; 
v_x_415__boxed_141_ = lean_unbox(v_x_139_);
v_res_142_ = lp_llmlangLogosBinding_LLMLang_CheckedSourceSemantics_querySymbols(v_x_415__boxed_141_, v_x_140_);
lean_dec_ref(v_x_140_);
return v_res_142_;
}
}
LEAN_EXPORT uint8_t lp_llmlangLogosBinding_LLMLang_CheckedSourceSemantics_instDecidableExpressionWellTyped___redArg___lam__0(lean_object* v_scope_143_, lean_object* v_a_144_){
_start:
{
lean_object* v___x_145_; 
v___x_145_ = lp_llmlangLogosBinding_LLMLang_SourceSyntax_SourceScope_resolveRead(v_scope_143_, v_a_144_);
if (lean_obj_tag(v___x_145_) == 0)
{
uint8_t v___x_146_; 
v___x_146_ = 0;
return v___x_146_;
}
else
{
uint8_t v___x_147_; 
lean_dec_ref_known(v___x_145_, 1);
v___x_147_ = 1;
return v___x_147_;
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_CheckedSourceSemantics_instDecidableExpressionWellTyped___redArg___lam__0___boxed(lean_object* v_scope_148_, lean_object* v_a_149_){
_start:
{
uint8_t v_res_150_; lean_object* v_r_151_; 
v_res_150_ = lp_llmlangLogosBinding_LLMLang_CheckedSourceSemantics_instDecidableExpressionWellTyped___redArg___lam__0(v_scope_148_, v_a_149_);
lean_dec_ref(v_a_149_);
v_r_151_ = lean_box(v_res_150_);
return v_r_151_;
}
}
LEAN_EXPORT uint8_t lp_llmlangLogosBinding_LLMLang_CheckedSourceSemantics_instDecidableExpressionWellTyped___redArg(lean_object* v_scope_152_, lean_object* v_expression_153_){
_start:
{
lean_object* v___f_154_; lean_object* v___x_155_; uint8_t v___x_156_; 
v___f_154_ = lean_alloc_closure((void*)(lp_llmlangLogosBinding_LLMLang_CheckedSourceSemantics_instDecidableExpressionWellTyped___redArg___lam__0___boxed), 2, 1);
lean_closure_set(v___f_154_, 0, v_scope_152_);
v___x_155_ = lp_llmlangLogosBinding_LLMLang_CheckedSourceSemantics_expressionReads___redArg(v_expression_153_);
v___x_156_ = l_List_decidableBAll___redArg(v___f_154_, v___x_155_);
return v___x_156_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_CheckedSourceSemantics_instDecidableExpressionWellTyped___redArg___boxed(lean_object* v_scope_157_, lean_object* v_expression_158_){
_start:
{
uint8_t v_res_159_; lean_object* v_r_160_; 
v_res_159_ = lp_llmlangLogosBinding_LLMLang_CheckedSourceSemantics_instDecidableExpressionWellTyped___redArg(v_scope_157_, v_expression_158_);
lean_dec_ref(v_expression_158_);
v_r_160_ = lean_box(v_res_159_);
return v_r_160_;
}
}
LEAN_EXPORT uint8_t lp_llmlangLogosBinding_LLMLang_CheckedSourceSemantics_instDecidableExpressionWellTyped(uint8_t v_s_161_, lean_object* v_scope_162_, lean_object* v_expression_163_){
_start:
{
uint8_t v___x_164_; 
v___x_164_ = lp_llmlangLogosBinding_LLMLang_CheckedSourceSemantics_instDecidableExpressionWellTyped___redArg(v_scope_162_, v_expression_163_);
return v___x_164_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_CheckedSourceSemantics_instDecidableExpressionWellTyped___boxed(lean_object* v_s_165_, lean_object* v_scope_166_, lean_object* v_expression_167_){
_start:
{
uint8_t v_s_boxed_168_; uint8_t v_res_169_; lean_object* v_r_170_; 
v_s_boxed_168_ = lean_unbox(v_s_165_);
v_res_169_ = lp_llmlangLogosBinding_LLMLang_CheckedSourceSemantics_instDecidableExpressionWellTyped(v_s_boxed_168_, v_scope_166_, v_expression_167_);
lean_dec_ref(v_expression_167_);
v_r_170_ = lean_box(v_res_169_);
return v_r_170_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_CheckedSourceSemantics_checkedTranslate(uint8_t v_s_171_, lean_object* v_scope_172_, lean_object* v_expression_173_){
_start:
{
uint8_t v___x_174_; 
lean_inc_ref(v_scope_172_);
v___x_174_ = lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableWellFormed__1(v_scope_172_);
if (v___x_174_ == 0)
{
lean_object* v___x_175_; 
lean_dec_ref(v_expression_173_);
lean_dec_ref(v_scope_172_);
v___x_175_ = lean_box(0);
return v___x_175_;
}
else
{
uint8_t v___x_176_; 
v___x_176_ = lp_llmlangLogosBinding_LLMLang_CheckedSourceSemantics_instDecidableExpressionWellTyped___redArg(v_scope_172_, v_expression_173_);
if (v___x_176_ == 0)
{
lean_object* v___x_177_; 
lean_dec_ref(v_expression_173_);
v___x_177_ = lean_box(0);
return v___x_177_;
}
else
{
lean_object* v___x_178_; lean_object* v___x_179_; 
v___x_178_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_translateExpr(v_s_171_, v_expression_173_);
v___x_179_ = lean_alloc_ctor(1, 1, 0);
lean_ctor_set(v___x_179_, 0, v___x_178_);
return v___x_179_;
}
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_CheckedSourceSemantics_checkedTranslate___boxed(lean_object* v_s_180_, lean_object* v_scope_181_, lean_object* v_expression_182_){
_start:
{
uint8_t v_s_boxed_183_; lean_object* v_res_184_; 
v_s_boxed_183_ = lean_unbox(v_s_180_);
v_res_184_ = lp_llmlangLogosBinding_LLMLang_CheckedSourceSemantics_checkedTranslate(v_s_boxed_183_, v_scope_181_, v_expression_182_);
return v_res_184_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_CheckedSourceSemantics_RuntimeEnv_lookup(lean_object* v_env_185_, lean_object* v_id_186_, uint8_t v_sort_187_){
_start:
{
lean_object* v___x_188_; 
v___x_188_ = lean_apply_1(v_env_185_, v_id_186_);
if (lean_obj_tag(v___x_188_) == 0)
{
lean_object* v___x_189_; 
v___x_189_ = lean_box(0);
return v___x_189_;
}
else
{
lean_object* v_val_190_; lean_object* v___x_192_; uint8_t v_isShared_193_; uint8_t v_isSharedCheck_204_; 
v_val_190_ = lean_ctor_get(v___x_188_, 0);
v_isSharedCheck_204_ = !lean_is_exclusive(v___x_188_);
if (v_isSharedCheck_204_ == 0)
{
v___x_192_ = v___x_188_;
v_isShared_193_ = v_isSharedCheck_204_;
goto v_resetjp_191_;
}
else
{
lean_inc(v_val_190_);
lean_dec(v___x_188_);
v___x_192_ = lean_box(0);
v_isShared_193_ = v_isSharedCheck_204_;
goto v_resetjp_191_;
}
v_resetjp_191_:
{
lean_object* v_fst_194_; lean_object* v_snd_195_; lean_object* v___x_196_; lean_object* v___x_197_; lean_object* v___x_198_; uint8_t v___x_199_; 
v_fst_194_ = lean_ctor_get(v_val_190_, 0);
lean_inc(v_fst_194_);
v_snd_195_ = lean_ctor_get(v_val_190_, 1);
lean_inc(v_snd_195_);
lean_dec(v_val_190_);
v___x_196_ = lean_obj_tag_nat(v_fst_194_);
lean_dec(v_fst_194_);
v___x_197_ = lean_box(v_sort_187_);
v___x_198_ = lean_obj_tag_nat(v___x_197_);
lean_dec(v___x_197_);
v___x_199_ = lean_nat_dec_eq(v___x_196_, v___x_198_);
if (v___x_199_ == 0)
{
lean_object* v___x_200_; 
lean_dec(v_snd_195_);
lean_del_object(v___x_192_);
v___x_200_ = lean_box(0);
return v___x_200_;
}
else
{
lean_object* v___x_202_; 
if (v_isShared_193_ == 0)
{
lean_ctor_set(v___x_192_, 0, v_snd_195_);
v___x_202_ = v___x_192_;
goto v_reusejp_201_;
}
else
{
lean_object* v_reuseFailAlloc_203_; 
v_reuseFailAlloc_203_ = lean_alloc_ctor(1, 1, 0);
lean_ctor_set(v_reuseFailAlloc_203_, 0, v_snd_195_);
v___x_202_ = v_reuseFailAlloc_203_;
goto v_reusejp_201_;
}
v_reusejp_201_:
{
return v___x_202_;
}
}
}
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_CheckedSourceSemantics_RuntimeEnv_lookup___boxed(lean_object* v_env_205_, lean_object* v_id_206_, lean_object* v_sort_207_){
_start:
{
uint8_t v_sort_boxed_208_; lean_object* v_res_209_; 
v_sort_boxed_208_ = lean_unbox(v_sort_207_);
v_res_209_ = lp_llmlangLogosBinding_LLMLang_CheckedSourceSemantics_RuntimeEnv_lookup(v_env_205_, v_id_206_, v_sort_boxed_208_);
return v_res_209_;
}
}
LEAN_EXPORT uint8_t lp_llmlangLogosBinding_LLMLang_CheckedSourceSemantics_instDecidableSatisfies___lam__0(lean_object* v___x_210_, lean_object* v_initialized_211_, lean_object* v_env_212_, lean_object* v_a_213_){
_start:
{
lean_object* v_id_214_; uint8_t v_sort_215_; lean_object* v___x_216_; lean_object* v___y_218_; lean_object* v___x_225_; 
v_id_214_ = lean_ctor_get(v_a_213_, 0);
lean_inc_n(v_id_214_, 2);
v_sort_215_ = lean_ctor_get_uint8(v_a_213_, sizeof(void*)*2 + 1);
lean_dec_ref(v_a_213_);
v___x_216_ = lean_alloc_closure((void*)(lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_instDecidableEqExprSort___boxed), 2, 0);
v___x_225_ = lean_apply_1(v_env_212_, v_id_214_);
if (lean_obj_tag(v___x_225_) == 0)
{
lean_object* v___x_226_; 
v___x_226_ = lean_box(0);
v___y_218_ = v___x_226_;
goto v___jp_217_;
}
else
{
lean_object* v_val_227_; lean_object* v___x_229_; uint8_t v_isShared_230_; uint8_t v_isSharedCheck_235_; 
v_val_227_ = lean_ctor_get(v___x_225_, 0);
v_isSharedCheck_235_ = !lean_is_exclusive(v___x_225_);
if (v_isSharedCheck_235_ == 0)
{
v___x_229_ = v___x_225_;
v_isShared_230_ = v_isSharedCheck_235_;
goto v_resetjp_228_;
}
else
{
lean_inc(v_val_227_);
lean_dec(v___x_225_);
v___x_229_ = lean_box(0);
v_isShared_230_ = v_isSharedCheck_235_;
goto v_resetjp_228_;
}
v_resetjp_228_:
{
lean_object* v_fst_231_; lean_object* v___x_233_; 
v_fst_231_ = lean_ctor_get(v_val_227_, 0);
lean_inc(v_fst_231_);
lean_dec(v_val_227_);
if (v_isShared_230_ == 0)
{
lean_ctor_set(v___x_229_, 0, v_fst_231_);
v___x_233_ = v___x_229_;
goto v_reusejp_232_;
}
else
{
lean_object* v_reuseFailAlloc_234_; 
v_reuseFailAlloc_234_ = lean_alloc_ctor(1, 1, 0);
lean_ctor_set(v_reuseFailAlloc_234_, 0, v_fst_231_);
v___x_233_ = v_reuseFailAlloc_234_;
goto v_reusejp_232_;
}
v_reusejp_232_:
{
v___y_218_ = v___x_233_;
goto v___jp_217_;
}
}
}
v___jp_217_:
{
uint8_t v___x_219_; 
v___x_219_ = l_List_elem___redArg(v___x_210_, v_id_214_, v_initialized_211_);
if (v___x_219_ == 0)
{
lean_object* v___x_220_; uint8_t v___x_221_; 
v___x_220_ = lean_box(0);
v___x_221_ = l_Option_instDecidableEq___redArg(v___x_216_, v___y_218_, v___x_220_);
return v___x_221_;
}
else
{
lean_object* v___x_222_; lean_object* v___x_223_; uint8_t v___x_224_; 
v___x_222_ = lean_box(v_sort_215_);
v___x_223_ = lean_alloc_ctor(1, 1, 0);
lean_ctor_set(v___x_223_, 0, v___x_222_);
v___x_224_ = l_Option_instDecidableEq___redArg(v___x_216_, v___y_218_, v___x_223_);
return v___x_224_;
}
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_CheckedSourceSemantics_instDecidableSatisfies___lam__0___boxed(lean_object* v___x_236_, lean_object* v_initialized_237_, lean_object* v_env_238_, lean_object* v_a_239_){
_start:
{
uint8_t v_res_240_; lean_object* v_r_241_; 
v_res_240_ = lp_llmlangLogosBinding_LLMLang_CheckedSourceSemantics_instDecidableSatisfies___lam__0(v___x_236_, v_initialized_237_, v_env_238_, v_a_239_);
v_r_241_ = lean_box(v_res_240_);
return v_r_241_;
}
}
LEAN_EXPORT uint8_t lp_llmlangLogosBinding_LLMLang_CheckedSourceSemantics_instDecidableSatisfies(lean_object* v_env_243_, lean_object* v_scope_244_){
_start:
{
lean_object* v_context_245_; lean_object* v_initialized_246_; lean_object* v___x_247_; lean_object* v___f_248_; uint8_t v___x_249_; 
v_context_245_ = lean_ctor_get(v_scope_244_, 0);
lean_inc(v_context_245_);
v_initialized_246_ = lean_ctor_get(v_scope_244_, 2);
lean_inc(v_initialized_246_);
lean_dec_ref(v_scope_244_);
v___x_247_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_CheckedSourceSemantics_instDecidableSatisfies___closed__0));
v___f_248_ = lean_alloc_closure((void*)(lp_llmlangLogosBinding_LLMLang_CheckedSourceSemantics_instDecidableSatisfies___lam__0___boxed), 4, 3);
lean_closure_set(v___f_248_, 0, v___x_247_);
lean_closure_set(v___f_248_, 1, v_initialized_246_);
lean_closure_set(v___f_248_, 2, v_env_243_);
v___x_249_ = l_List_decidableBAll___redArg(v___f_248_, v_context_245_);
return v___x_249_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_CheckedSourceSemantics_instDecidableSatisfies___boxed(lean_object* v_env_250_, lean_object* v_scope_251_){
_start:
{
uint8_t v_res_252_; lean_object* v_r_253_; 
v_res_252_ = lp_llmlangLogosBinding_LLMLang_CheckedSourceSemantics_instDecidableSatisfies(v_env_250_, v_scope_251_);
v_r_253_ = lean_box(v_res_252_);
return v_r_253_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_CheckedSourceSemantics_RuntimeEnv_read(lean_object* v_env_254_, lean_object* v_scope_255_, lean_object* v_ref_256_){
_start:
{
lean_object* v___x_257_; 
v___x_257_ = lp_llmlangLogosBinding_LLMLang_SourceSyntax_SourceScope_resolveRead(v_scope_255_, v_ref_256_);
if (lean_obj_tag(v___x_257_) == 0)
{
lean_object* v___x_258_; 
lean_dec_ref(v_env_254_);
v___x_258_ = lean_box(0);
return v___x_258_;
}
else
{
lean_object* v_val_259_; lean_object* v_id_260_; uint8_t v_sort_261_; lean_object* v___x_262_; 
v_val_259_ = lean_ctor_get(v___x_257_, 0);
lean_inc(v_val_259_);
lean_dec_ref_known(v___x_257_, 1);
v_id_260_ = lean_ctor_get(v_val_259_, 0);
lean_inc(v_id_260_);
lean_dec(v_val_259_);
v_sort_261_ = lean_ctor_get_uint8(v_ref_256_, sizeof(void*)*1);
v___x_262_ = lp_llmlangLogosBinding_LLMLang_CheckedSourceSemantics_RuntimeEnv_lookup(v_env_254_, v_id_260_, v_sort_261_);
return v___x_262_;
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_CheckedSourceSemantics_RuntimeEnv_read___boxed(lean_object* v_env_263_, lean_object* v_scope_264_, lean_object* v_ref_265_){
_start:
{
lean_object* v_res_266_; 
v_res_266_ = lp_llmlangLogosBinding_LLMLang_CheckedSourceSemantics_RuntimeEnv_read(v_env_263_, v_scope_264_, v_ref_265_);
lean_dec_ref(v_ref_265_);
return v_res_266_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_CheckedSourceSemantics_extendEnvironment(lean_object* v_scope_267_, lean_object* v_env_268_, lean_object* v_fallback_269_, lean_object* v_name_270_, uint8_t v_sort_271_){
_start:
{
lean_object* v___x_272_; lean_object* v___x_273_; 
lean_inc_ref(v_name_270_);
v___x_272_ = lean_alloc_ctor(0, 1, 1);
lean_ctor_set(v___x_272_, 0, v_name_270_);
lean_ctor_set_uint8(v___x_272_, sizeof(void*)*1, v_sort_271_);
v___x_273_ = lp_llmlangLogosBinding_LLMLang_CheckedSourceSemantics_RuntimeEnv_read(v_env_268_, v_scope_267_, v___x_272_);
lean_dec_ref_known(v___x_272_, 1);
if (lean_obj_tag(v___x_273_) == 0)
{
lean_object* v___x_274_; lean_object* v___x_275_; 
v___x_274_ = lean_box(v_sort_271_);
v___x_275_ = lean_apply_2(v_fallback_269_, v_name_270_, v___x_274_);
return v___x_275_;
}
else
{
lean_object* v_val_276_; 
lean_dec_ref(v_name_270_);
lean_dec_ref(v_fallback_269_);
v_val_276_ = lean_ctor_get(v___x_273_, 0);
lean_inc(v_val_276_);
lean_dec_ref_known(v___x_273_, 1);
return v_val_276_;
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_CheckedSourceSemantics_extendEnvironment___boxed(lean_object* v_scope_277_, lean_object* v_env_278_, lean_object* v_fallback_279_, lean_object* v_name_280_, lean_object* v_sort_281_){
_start:
{
uint8_t v_sort_boxed_282_; lean_object* v_res_283_; 
v_sort_boxed_282_ = lean_unbox(v_sort_281_);
v_res_283_ = lp_llmlangLogosBinding_LLMLang_CheckedSourceSemantics_extendEnvironment(v_scope_277_, v_env_278_, v_fallback_279_, v_name_280_, v_sort_boxed_282_);
return v_res_283_;
}
}
static lean_object* _init_lp_llmlangLogosBinding___private_CheckedSourceSemantics_0__LLMLang_CheckedSourceSemantics_zeroEnvironment___redArg___closed__0(void){
_start:
{
lean_object* v___x_284_; lean_object* v___x_285_; 
v___x_284_ = lean_unsigned_to_nat(0u);
v___x_285_ = lean_nat_to_int(v___x_284_);
return v___x_285_;
}
}
static lean_object* _init_lp_llmlangLogosBinding___private_CheckedSourceSemantics_0__LLMLang_CheckedSourceSemantics_zeroEnvironment___redArg___closed__1(void){
_start:
{
lean_object* v___x_286_; lean_object* v___x_287_; 
v___x_286_ = lean_obj_once(&lp_llmlangLogosBinding___private_CheckedSourceSemantics_0__LLMLang_CheckedSourceSemantics_zeroEnvironment___redArg___closed__0, &lp_llmlangLogosBinding___private_CheckedSourceSemantics_0__LLMLang_CheckedSourceSemantics_zeroEnvironment___redArg___closed__0_once, _init_lp_llmlangLogosBinding___private_CheckedSourceSemantics_0__LLMLang_CheckedSourceSemantics_zeroEnvironment___redArg___closed__0);
v___x_287_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v___x_287_, 0, v___x_286_);
return v___x_287_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_CheckedSourceSemantics_0__LLMLang_CheckedSourceSemantics_zeroEnvironment___redArg(uint8_t v_x_290_){
_start:
{
if (v_x_290_ == 0)
{
lean_object* v___x_291_; 
v___x_291_ = lean_obj_once(&lp_llmlangLogosBinding___private_CheckedSourceSemantics_0__LLMLang_CheckedSourceSemantics_zeroEnvironment___redArg___closed__1, &lp_llmlangLogosBinding___private_CheckedSourceSemantics_0__LLMLang_CheckedSourceSemantics_zeroEnvironment___redArg___closed__1_once, _init_lp_llmlangLogosBinding___private_CheckedSourceSemantics_0__LLMLang_CheckedSourceSemantics_zeroEnvironment___redArg___closed__1);
return v___x_291_;
}
else
{
lean_object* v___x_292_; 
v___x_292_ = ((lean_object*)(lp_llmlangLogosBinding___private_CheckedSourceSemantics_0__LLMLang_CheckedSourceSemantics_zeroEnvironment___redArg___closed__2));
return v___x_292_;
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_CheckedSourceSemantics_0__LLMLang_CheckedSourceSemantics_zeroEnvironment___redArg___boxed(lean_object* v_x_293_){
_start:
{
uint8_t v_x_41__boxed_294_; lean_object* v_res_295_; 
v_x_41__boxed_294_ = lean_unbox(v_x_293_);
v_res_295_ = lp_llmlangLogosBinding___private_CheckedSourceSemantics_0__LLMLang_CheckedSourceSemantics_zeroEnvironment___redArg(v_x_41__boxed_294_);
return v_res_295_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_CheckedSourceSemantics_0__LLMLang_CheckedSourceSemantics_zeroEnvironment(lean_object* v_x_296_, uint8_t v_x_297_){
_start:
{
lean_object* v___x_298_; 
v___x_298_ = lp_llmlangLogosBinding___private_CheckedSourceSemantics_0__LLMLang_CheckedSourceSemantics_zeroEnvironment___redArg(v_x_297_);
return v___x_298_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_CheckedSourceSemantics_0__LLMLang_CheckedSourceSemantics_zeroEnvironment___boxed(lean_object* v_x_299_, lean_object* v_x_300_){
_start:
{
uint8_t v_x_55__boxed_301_; lean_object* v_res_302_; 
v_x_55__boxed_301_ = lean_unbox(v_x_300_);
v_res_302_ = lp_llmlangLogosBinding___private_CheckedSourceSemantics_0__LLMLang_CheckedSourceSemantics_zeroEnvironment(v_x_299_, v_x_55__boxed_301_);
lean_dec_ref(v_x_299_);
return v_res_302_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_CheckedSourceSemantics_evaluateChecked(uint8_t v_s_303_, lean_object* v_scope_304_, lean_object* v_env_305_, lean_object* v_expression_306_){
_start:
{
uint8_t v___x_307_; 
lean_inc_ref(v_scope_304_);
v___x_307_ = lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableWellFormed__1(v_scope_304_);
if (v___x_307_ == 0)
{
lean_object* v___x_308_; 
lean_dec_ref(v_expression_306_);
lean_dec_ref(v_env_305_);
lean_dec_ref(v_scope_304_);
v___x_308_ = lean_box(0);
return v___x_308_;
}
else
{
uint8_t v___x_309_; 
lean_inc_ref(v_scope_304_);
v___x_309_ = lp_llmlangLogosBinding_LLMLang_CheckedSourceSemantics_instDecidableExpressionWellTyped___redArg(v_scope_304_, v_expression_306_);
if (v___x_309_ == 0)
{
lean_object* v___x_310_; 
lean_dec_ref(v_expression_306_);
lean_dec_ref(v_env_305_);
lean_dec_ref(v_scope_304_);
v___x_310_ = lean_box(0);
return v___x_310_;
}
else
{
uint8_t v___x_311_; 
lean_inc_ref(v_scope_304_);
lean_inc_ref(v_env_305_);
v___x_311_ = lp_llmlangLogosBinding_LLMLang_CheckedSourceSemantics_instDecidableSatisfies(v_env_305_, v_scope_304_);
if (v___x_311_ == 0)
{
lean_object* v___x_312_; 
lean_dec_ref(v_expression_306_);
lean_dec_ref(v_env_305_);
lean_dec_ref(v_scope_304_);
v___x_312_ = lean_box(0);
return v___x_312_;
}
else
{
lean_object* v___x_313_; lean_object* v___x_314_; lean_object* v___x_315_; lean_object* v___x_316_; 
v___x_313_ = lean_alloc_closure((void*)(lp_llmlangLogosBinding___private_CheckedSourceSemantics_0__LLMLang_CheckedSourceSemantics_zeroEnvironment___boxed), 2, 0);
v___x_314_ = lean_alloc_closure((void*)(lp_llmlangLogosBinding_LLMLang_CheckedSourceSemantics_extendEnvironment___boxed), 5, 3);
lean_closure_set(v___x_314_, 0, v_scope_304_);
lean_closure_set(v___x_314_, 1, v_env_305_);
lean_closure_set(v___x_314_, 2, v___x_313_);
v___x_315_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_evalExpr(v_s_303_, v_expression_306_, v___x_314_);
v___x_316_ = lean_alloc_ctor(1, 1, 0);
lean_ctor_set(v___x_316_, 0, v___x_315_);
return v___x_316_;
}
}
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_CheckedSourceSemantics_evaluateChecked___boxed(lean_object* v_s_317_, lean_object* v_scope_318_, lean_object* v_env_319_, lean_object* v_expression_320_){
_start:
{
uint8_t v_s_boxed_321_; lean_object* v_res_322_; 
v_s_boxed_321_ = lean_unbox(v_s_317_);
v_res_322_ = lp_llmlangLogosBinding_LLMLang_CheckedSourceSemantics_evaluateChecked(v_s_boxed_321_, v_scope_318_, v_env_319_, v_expression_320_);
return v_res_322_;
}
}
lean_object* initialize_Init(uint8_t builtin);
lean_object* initialize_Init(uint8_t builtin);
lean_object* initialize_llmlangLogosBinding_SourceSyntax(uint8_t builtin);
void lean_initialize_runtime_module();
static bool _G_initialized = false;
LEAN_EXPORT lean_object* initialize_llmlangLogosBinding_CheckedSourceSemantics(uint8_t builtin) {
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
res = initialize_llmlangLogosBinding_SourceSyntax(builtin);
if (lean_io_result_is_error(res)) return res;
lean_dec_ref(res);
return lean_io_result_mk_ok(lean_box(0));
}
#ifdef __cplusplus
}
#endif
