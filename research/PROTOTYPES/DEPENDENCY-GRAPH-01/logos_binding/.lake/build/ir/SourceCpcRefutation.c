// Lean compiler output
// Module: SourceCpcRefutation
// Imports: public import Init public meta import Init public import SolverRelationalQuery public import LLMLangLogosBinding public import Cpc.Api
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
lean_object* lp_llmlangLogosBinding_LLMLang_ProgramRelationalQuery_compileRelationalQuery(uint8_t, lean_object*, lean_object*, lean_object*, lean_object*);
lean_object* lp_llmlangLogosBinding_LLMLang_ProgramRelationalQuery_RelationalQuery_lower(lean_object*, lean_object*, lean_object*);
lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_parseProofWithState(lean_object*);
lean_object* lp_llmlangLogosBinding_LLMLang_ProgramRelationalQuery_SolverRelationalQuery_declarations(lean_object*);
lean_object* lp_llmlangLogosBinding_List_mapTR_loop___at___00LLMLang_LogosBinding_bindDecodedQueryDeclarations_spec__0(lean_object*, lean_object*);
lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_bindExpectedDeclarations(lean_object*, lean_object*);
lean_object* lp_llmlangLogosBinding_LLMLang_CanonicalQuerySymbols_bindingOnSide(lean_object*, lean_object*, uint8_t);
lean_object* lp_llmlangLogosBinding_LLMLang_CanonicalQuerySymbols_SymbolBinding_name(lean_object*);
lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_renderRelationalAssumptions(lean_object*, uint8_t, lean_object*, lean_object*, lean_object*, lean_object*);
lean_object* lp_Cpc_Eo_instDecidableEqTerm___boxed(lean_object*, lean_object*);
uint8_t l_instDecidableEqList___redArg(lean_object*, lean_object*, lean_object*);
uint8_t lp_Cpc_Eo_logos__verdict(lean_object*, lean_object*);
lean_object* lean_obj_tag_nat(lean_object*);
uint8_t lean_nat_dec_eq(lean_object*, lean_object*);
static const lean_string_object lp_llmlangLogosBinding_LLMLang_SourceCpcRefutation_checkSourceAssumptions___closed__0_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 52, .m_capacity = 52, .m_length = 51, .m_data = "source formula must contain two ordered assumptions"};
static const lean_object* lp_llmlangLogosBinding_LLMLang_SourceCpcRefutation_checkSourceAssumptions___closed__0 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceCpcRefutation_checkSourceAssumptions___closed__0_value;
static const lean_ctor_object lp_llmlangLogosBinding_LLMLang_SourceCpcRefutation_checkSourceAssumptions___closed__1_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 0}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceCpcRefutation_checkSourceAssumptions___closed__0_value)}};
static const lean_object* lp_llmlangLogosBinding_LLMLang_SourceCpcRefutation_checkSourceAssumptions___closed__1 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceCpcRefutation_checkSourceAssumptions___closed__1_value;
static const lean_string_object lp_llmlangLogosBinding_LLMLang_SourceCpcRefutation_checkSourceAssumptions___closed__2_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 55, .m_capacity = 55, .m_length = 54, .m_data = "CPC assumptions differ from the checked source formula"};
static const lean_object* lp_llmlangLogosBinding_LLMLang_SourceCpcRefutation_checkSourceAssumptions___closed__2 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceCpcRefutation_checkSourceAssumptions___closed__2_value;
static const lean_ctor_object lp_llmlangLogosBinding_LLMLang_SourceCpcRefutation_checkSourceAssumptions___closed__3_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 0}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceCpcRefutation_checkSourceAssumptions___closed__2_value)}};
static const lean_object* lp_llmlangLogosBinding_LLMLang_SourceCpcRefutation_checkSourceAssumptions___closed__3 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceCpcRefutation_checkSourceAssumptions___closed__3_value;
static const lean_string_object lp_llmlangLogosBinding_LLMLang_SourceCpcRefutation_checkSourceAssumptions___closed__4_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 63, .m_capacity = 63, .m_length = 62, .m_data = "source program, observation contract or factor is not admitted"};
static const lean_object* lp_llmlangLogosBinding_LLMLang_SourceCpcRefutation_checkSourceAssumptions___closed__4 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceCpcRefutation_checkSourceAssumptions___closed__4_value;
static const lean_ctor_object lp_llmlangLogosBinding_LLMLang_SourceCpcRefutation_checkSourceAssumptions___closed__5_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 0}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceCpcRefutation_checkSourceAssumptions___closed__4_value)}};
static const lean_object* lp_llmlangLogosBinding_LLMLang_SourceCpcRefutation_checkSourceAssumptions___closed__5 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceCpcRefutation_checkSourceAssumptions___closed__5_value;
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceCpcRefutation_checkSourceAssumptions(uint8_t, lean_object*, lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceCpcRefutation_checkSourceAssumptions___boxed(lean_object*, lean_object*, lean_object*, lean_object*, lean_object*, lean_object*);
static const lean_string_object lp_llmlangLogosBinding_LLMLang_SourceCpcRefutation_checkSourceRefutation___closed__0_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 43, .m_capacity = 43, .m_length = 42, .m_data = "Logos did not accept a complete refutation"};
static const lean_object* lp_llmlangLogosBinding_LLMLang_SourceCpcRefutation_checkSourceRefutation___closed__0 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceCpcRefutation_checkSourceRefutation___closed__0_value;
static const lean_ctor_object lp_llmlangLogosBinding_LLMLang_SourceCpcRefutation_checkSourceRefutation___closed__1_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 0}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceCpcRefutation_checkSourceRefutation___closed__0_value)}};
static const lean_object* lp_llmlangLogosBinding_LLMLang_SourceCpcRefutation_checkSourceRefutation___closed__1 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceCpcRefutation_checkSourceRefutation___closed__1_value;
static const lean_ctor_object lp_llmlangLogosBinding_LLMLang_SourceCpcRefutation_checkSourceRefutation___closed__2_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 1}, .m_objs = {((lean_object*)(((size_t)(0) << 1) | 1))}};
static const lean_object* lp_llmlangLogosBinding_LLMLang_SourceCpcRefutation_checkSourceRefutation___closed__2 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceCpcRefutation_checkSourceRefutation___closed__2_value;
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceCpcRefutation_checkSourceRefutation(uint8_t, lean_object*, lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceCpcRefutation_checkSourceRefutation___boxed(lean_object*, lean_object*, lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceCpcRefutation_checkSourceAssumptions(uint8_t v_sort_10_, lean_object* v_program_11_, lean_object* v_contract_12_, lean_object* v_scope_13_, lean_object* v_factor_14_, lean_object* v_proof_15_){
_start:
{
lean_object* v___x_18_; 
lean_inc(v_factor_14_);
lean_inc_ref(v_scope_13_);
v___x_18_ = lp_llmlangLogosBinding_LLMLang_ProgramRelationalQuery_compileRelationalQuery(v_sort_10_, v_program_11_, v_contract_12_, v_scope_13_, v_factor_14_);
if (lean_obj_tag(v___x_18_) == 1)
{
lean_object* v_val_19_; lean_object* v_lowered_20_; lean_object* v_formula_21_; 
v_val_19_ = lean_ctor_get(v___x_18_, 0);
lean_inc_n(v_val_19_, 2);
lean_dec_ref_known(v___x_18_, 1);
v_lowered_20_ = lp_llmlangLogosBinding_LLMLang_ProgramRelationalQuery_RelationalQuery_lower(v_scope_13_, v_factor_14_, v_val_19_);
v_formula_21_ = lean_ctor_get(v_lowered_20_, 0);
if (lean_obj_tag(v_formula_21_) == 13)
{
lean_object* v_a_22_; 
v_a_22_ = lean_ctor_get(v_formula_21_, 0);
if (lean_obj_tag(v_a_22_) == 1)
{
lean_object* v_tail_23_; 
v_tail_23_ = lean_ctor_get(v_a_22_, 1);
if (lean_obj_tag(v_tail_23_) == 1)
{
lean_object* v_tail_24_; 
v_tail_24_ = lean_ctor_get(v_tail_23_, 1);
if (lean_obj_tag(v_tail_24_) == 0)
{
lean_object* v_head_25_; lean_object* v_head_26_; lean_object* v___x_27_; 
v_head_25_ = lean_ctor_get(v_a_22_, 0);
lean_inc(v_head_25_);
v_head_26_ = lean_ctor_get(v_tail_23_, 0);
lean_inc(v_head_26_);
v___x_27_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_parseProofWithState(v_proof_15_);
if (lean_obj_tag(v___x_27_) == 0)
{
lean_object* v_a_28_; lean_object* v___x_30_; uint8_t v_isShared_31_; uint8_t v_isSharedCheck_35_; 
lean_dec(v_head_26_);
lean_dec(v_head_25_);
lean_dec_ref(v_lowered_20_);
lean_dec(v_val_19_);
lean_dec(v_factor_14_);
v_a_28_ = lean_ctor_get(v___x_27_, 0);
v_isSharedCheck_35_ = !lean_is_exclusive(v___x_27_);
if (v_isSharedCheck_35_ == 0)
{
v___x_30_ = v___x_27_;
v_isShared_31_ = v_isSharedCheck_35_;
goto v_resetjp_29_;
}
else
{
lean_inc(v_a_28_);
lean_dec(v___x_27_);
v___x_30_ = lean_box(0);
v_isShared_31_ = v_isSharedCheck_35_;
goto v_resetjp_29_;
}
v_resetjp_29_:
{
lean_object* v___x_33_; 
if (v_isShared_31_ == 0)
{
v___x_33_ = v___x_30_;
goto v_reusejp_32_;
}
else
{
lean_object* v_reuseFailAlloc_34_; 
v_reuseFailAlloc_34_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v_reuseFailAlloc_34_, 0, v_a_28_);
v___x_33_ = v_reuseFailAlloc_34_;
goto v_reusejp_32_;
}
v_reusejp_32_:
{
return v___x_33_;
}
}
}
else
{
lean_object* v_a_36_; lean_object* v_snd_37_; lean_object* v_fst_38_; lean_object* v_fst_39_; lean_object* v_snd_40_; lean_object* v___x_42_; uint8_t v_isShared_43_; uint8_t v_isSharedCheck_88_; 
v_a_36_ = lean_ctor_get(v___x_27_, 0);
lean_inc(v_a_36_);
lean_dec_ref_known(v___x_27_, 1);
v_snd_37_ = lean_ctor_get(v_a_36_, 1);
lean_inc(v_snd_37_);
v_fst_38_ = lean_ctor_get(v_a_36_, 0);
lean_inc(v_fst_38_);
lean_dec(v_a_36_);
v_fst_39_ = lean_ctor_get(v_snd_37_, 0);
v_snd_40_ = lean_ctor_get(v_snd_37_, 1);
v_isSharedCheck_88_ = !lean_is_exclusive(v_snd_37_);
if (v_isSharedCheck_88_ == 0)
{
v___x_42_ = v_snd_37_;
v_isShared_43_ = v_isSharedCheck_88_;
goto v_resetjp_41_;
}
else
{
lean_inc(v_snd_40_);
lean_inc(v_fst_39_);
lean_dec(v_snd_37_);
v___x_42_ = lean_box(0);
v_isShared_43_ = v_isSharedCheck_88_;
goto v_resetjp_41_;
}
v_resetjp_41_:
{
lean_object* v___x_44_; lean_object* v___x_45_; lean_object* v___x_46_; lean_object* v___x_47_; 
v___x_44_ = lp_llmlangLogosBinding_LLMLang_ProgramRelationalQuery_SolverRelationalQuery_declarations(v_lowered_20_);
v___x_45_ = lean_box(0);
v___x_46_ = lp_llmlangLogosBinding_List_mapTR_loop___at___00LLMLang_LogosBinding_bindDecodedQueryDeclarations_spec__0(v___x_44_, v___x_45_);
v___x_47_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_bindExpectedDeclarations(v_snd_40_, v___x_46_);
lean_dec(v_snd_40_);
if (lean_obj_tag(v___x_47_) == 0)
{
lean_object* v_a_48_; lean_object* v___x_50_; uint8_t v_isShared_51_; uint8_t v_isSharedCheck_55_; 
lean_del_object(v___x_42_);
lean_dec(v_fst_39_);
lean_dec(v_fst_38_);
lean_dec(v_head_26_);
lean_dec(v_head_25_);
lean_dec(v_val_19_);
lean_dec(v_factor_14_);
v_a_48_ = lean_ctor_get(v___x_47_, 0);
v_isSharedCheck_55_ = !lean_is_exclusive(v___x_47_);
if (v_isSharedCheck_55_ == 0)
{
v___x_50_ = v___x_47_;
v_isShared_51_ = v_isSharedCheck_55_;
goto v_resetjp_49_;
}
else
{
lean_inc(v_a_48_);
lean_dec(v___x_47_);
v___x_50_ = lean_box(0);
v_isShared_51_ = v_isSharedCheck_55_;
goto v_resetjp_49_;
}
v_resetjp_49_:
{
lean_object* v___x_53_; 
if (v_isShared_51_ == 0)
{
v___x_53_ = v___x_50_;
goto v_reusejp_52_;
}
else
{
lean_object* v_reuseFailAlloc_54_; 
v_reuseFailAlloc_54_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v_reuseFailAlloc_54_, 0, v_a_48_);
v___x_53_ = v_reuseFailAlloc_54_;
goto v_reusejp_52_;
}
v_reusejp_52_:
{
return v___x_53_;
}
}
}
else
{
lean_object* v_selected_56_; lean_object* v_a_57_; uint8_t v_sort_58_; uint8_t v___x_59_; lean_object* v___x_60_; lean_object* v___x_61_; uint8_t v___x_62_; lean_object* v___x_63_; lean_object* v___x_64_; lean_object* v___x_65_; 
v_selected_56_ = lean_ctor_get(v_val_19_, 0);
lean_inc_ref_n(v_selected_56_, 2);
lean_dec(v_val_19_);
v_a_57_ = lean_ctor_get(v___x_47_, 0);
lean_inc(v_a_57_);
lean_dec_ref_known(v___x_47_, 1);
v_sort_58_ = lean_ctor_get_uint8(v_selected_56_, sizeof(void*)*2 + 1);
v___x_59_ = 0;
v___x_60_ = lp_llmlangLogosBinding_LLMLang_CanonicalQuerySymbols_bindingOnSide(v_selected_56_, v_factor_14_, v___x_59_);
v___x_61_ = lp_llmlangLogosBinding_LLMLang_CanonicalQuerySymbols_SymbolBinding_name(v___x_60_);
lean_dec_ref(v___x_60_);
v___x_62_ = 1;
v___x_63_ = lp_llmlangLogosBinding_LLMLang_CanonicalQuerySymbols_bindingOnSide(v_selected_56_, v_factor_14_, v___x_62_);
lean_dec(v_factor_14_);
v___x_64_ = lp_llmlangLogosBinding_LLMLang_CanonicalQuerySymbols_SymbolBinding_name(v___x_63_);
lean_dec_ref(v___x_63_);
v___x_65_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_renderRelationalAssumptions(v_a_57_, v_sort_58_, v___x_61_, v___x_64_, v_head_25_, v_head_26_);
lean_dec_ref(v___x_64_);
lean_dec_ref(v___x_61_);
if (lean_obj_tag(v___x_65_) == 0)
{
lean_object* v_a_66_; lean_object* v___x_68_; uint8_t v_isShared_69_; uint8_t v_isSharedCheck_73_; 
lean_del_object(v___x_42_);
lean_dec(v_fst_39_);
lean_dec(v_fst_38_);
v_a_66_ = lean_ctor_get(v___x_65_, 0);
v_isSharedCheck_73_ = !lean_is_exclusive(v___x_65_);
if (v_isSharedCheck_73_ == 0)
{
v___x_68_ = v___x_65_;
v_isShared_69_ = v_isSharedCheck_73_;
goto v_resetjp_67_;
}
else
{
lean_inc(v_a_66_);
lean_dec(v___x_65_);
v___x_68_ = lean_box(0);
v_isShared_69_ = v_isSharedCheck_73_;
goto v_resetjp_67_;
}
v_resetjp_67_:
{
lean_object* v___x_71_; 
if (v_isShared_69_ == 0)
{
v___x_71_ = v___x_68_;
goto v_reusejp_70_;
}
else
{
lean_object* v_reuseFailAlloc_72_; 
v_reuseFailAlloc_72_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v_reuseFailAlloc_72_, 0, v_a_66_);
v___x_71_ = v_reuseFailAlloc_72_;
goto v_reusejp_70_;
}
v_reusejp_70_:
{
return v___x_71_;
}
}
}
else
{
lean_object* v_a_74_; lean_object* v___x_76_; uint8_t v_isShared_77_; uint8_t v_isSharedCheck_87_; 
v_a_74_ = lean_ctor_get(v___x_65_, 0);
v_isSharedCheck_87_ = !lean_is_exclusive(v___x_65_);
if (v_isSharedCheck_87_ == 0)
{
v___x_76_ = v___x_65_;
v_isShared_77_ = v_isSharedCheck_87_;
goto v_resetjp_75_;
}
else
{
lean_inc(v_a_74_);
lean_dec(v___x_65_);
v___x_76_ = lean_box(0);
v_isShared_77_ = v_isSharedCheck_87_;
goto v_resetjp_75_;
}
v_resetjp_75_:
{
lean_object* v___x_78_; uint8_t v___x_79_; 
v___x_78_ = lean_alloc_closure((void*)(lp_Cpc_Eo_instDecidableEqTerm___boxed), 2, 0);
lean_inc(v_fst_38_);
v___x_79_ = l_instDecidableEqList___redArg(v___x_78_, v_fst_38_, v_a_74_);
if (v___x_79_ == 0)
{
lean_object* v___x_80_; 
lean_del_object(v___x_76_);
lean_del_object(v___x_42_);
lean_dec(v_fst_39_);
lean_dec(v_fst_38_);
v___x_80_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_SourceCpcRefutation_checkSourceAssumptions___closed__3));
return v___x_80_;
}
else
{
lean_object* v___x_82_; 
if (v_isShared_43_ == 0)
{
lean_ctor_set(v___x_42_, 1, v_fst_39_);
lean_ctor_set(v___x_42_, 0, v_fst_38_);
v___x_82_ = v___x_42_;
goto v_reusejp_81_;
}
else
{
lean_object* v_reuseFailAlloc_86_; 
v_reuseFailAlloc_86_ = lean_alloc_ctor(0, 2, 0);
lean_ctor_set(v_reuseFailAlloc_86_, 0, v_fst_38_);
lean_ctor_set(v_reuseFailAlloc_86_, 1, v_fst_39_);
v___x_82_ = v_reuseFailAlloc_86_;
goto v_reusejp_81_;
}
v_reusejp_81_:
{
lean_object* v___x_84_; 
if (v_isShared_77_ == 0)
{
lean_ctor_set(v___x_76_, 0, v___x_82_);
v___x_84_ = v___x_76_;
goto v_reusejp_83_;
}
else
{
lean_object* v_reuseFailAlloc_85_; 
v_reuseFailAlloc_85_ = lean_alloc_ctor(1, 1, 0);
lean_ctor_set(v_reuseFailAlloc_85_, 0, v___x_82_);
v___x_84_ = v_reuseFailAlloc_85_;
goto v_reusejp_83_;
}
v_reusejp_83_:
{
return v___x_84_;
}
}
}
}
}
}
}
}
}
else
{
lean_dec_ref(v_lowered_20_);
lean_dec(v_val_19_);
lean_dec_ref(v_proof_15_);
lean_dec(v_factor_14_);
goto v___jp_16_;
}
}
else
{
lean_dec_ref(v_lowered_20_);
lean_dec(v_val_19_);
lean_dec_ref(v_proof_15_);
lean_dec(v_factor_14_);
goto v___jp_16_;
}
}
else
{
lean_dec_ref(v_lowered_20_);
lean_dec(v_val_19_);
lean_dec_ref(v_proof_15_);
lean_dec(v_factor_14_);
goto v___jp_16_;
}
}
else
{
lean_dec_ref(v_lowered_20_);
lean_dec(v_val_19_);
lean_dec_ref(v_proof_15_);
lean_dec(v_factor_14_);
goto v___jp_16_;
}
}
else
{
lean_object* v___x_89_; 
lean_dec(v___x_18_);
lean_dec_ref(v_proof_15_);
lean_dec(v_factor_14_);
lean_dec_ref(v_scope_13_);
v___x_89_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_SourceCpcRefutation_checkSourceAssumptions___closed__5));
return v___x_89_;
}
v___jp_16_:
{
lean_object* v___x_17_; 
v___x_17_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_SourceCpcRefutation_checkSourceAssumptions___closed__1));
return v___x_17_;
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceCpcRefutation_checkSourceAssumptions___boxed(lean_object* v_sort_90_, lean_object* v_program_91_, lean_object* v_contract_92_, lean_object* v_scope_93_, lean_object* v_factor_94_, lean_object* v_proof_95_){
_start:
{
uint8_t v_sort_boxed_96_; lean_object* v_res_97_; 
v_sort_boxed_96_ = lean_unbox(v_sort_90_);
v_res_97_ = lp_llmlangLogosBinding_LLMLang_SourceCpcRefutation_checkSourceAssumptions(v_sort_boxed_96_, v_program_91_, v_contract_92_, v_scope_93_, v_factor_94_, v_proof_95_);
return v_res_97_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceCpcRefutation_checkSourceRefutation(uint8_t v_sort_103_, lean_object* v_program_104_, lean_object* v_contract_105_, lean_object* v_scope_106_, lean_object* v_factor_107_, lean_object* v_proof_108_){
_start:
{
lean_object* v___x_109_; 
v___x_109_ = lp_llmlangLogosBinding_LLMLang_SourceCpcRefutation_checkSourceAssumptions(v_sort_103_, v_program_104_, v_contract_105_, v_scope_106_, v_factor_107_, v_proof_108_);
if (lean_obj_tag(v___x_109_) == 0)
{
lean_object* v_a_110_; lean_object* v___x_112_; uint8_t v_isShared_113_; uint8_t v_isSharedCheck_117_; 
v_a_110_ = lean_ctor_get(v___x_109_, 0);
v_isSharedCheck_117_ = !lean_is_exclusive(v___x_109_);
if (v_isSharedCheck_117_ == 0)
{
v___x_112_ = v___x_109_;
v_isShared_113_ = v_isSharedCheck_117_;
goto v_resetjp_111_;
}
else
{
lean_inc(v_a_110_);
lean_dec(v___x_109_);
v___x_112_ = lean_box(0);
v_isShared_113_ = v_isSharedCheck_117_;
goto v_resetjp_111_;
}
v_resetjp_111_:
{
lean_object* v___x_115_; 
if (v_isShared_113_ == 0)
{
v___x_115_ = v___x_112_;
goto v_reusejp_114_;
}
else
{
lean_object* v_reuseFailAlloc_116_; 
v_reuseFailAlloc_116_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v_reuseFailAlloc_116_, 0, v_a_110_);
v___x_115_ = v_reuseFailAlloc_116_;
goto v_reusejp_114_;
}
v_reusejp_114_:
{
return v___x_115_;
}
}
}
else
{
lean_object* v_a_118_; lean_object* v_fst_119_; lean_object* v_snd_120_; uint8_t v___x_121_; lean_object* v___x_122_; lean_object* v___x_123_; lean_object* v___x_124_; uint8_t v___x_125_; 
v_a_118_ = lean_ctor_get(v___x_109_, 0);
lean_inc(v_a_118_);
lean_dec_ref_known(v___x_109_, 1);
v_fst_119_ = lean_ctor_get(v_a_118_, 0);
lean_inc(v_fst_119_);
v_snd_120_ = lean_ctor_get(v_a_118_, 1);
lean_inc(v_snd_120_);
lean_dec(v_a_118_);
v___x_121_ = lp_Cpc_Eo_logos__verdict(v_fst_119_, v_snd_120_);
v___x_122_ = lean_box(v___x_121_);
v___x_123_ = lean_obj_tag_nat(v___x_122_);
lean_dec(v___x_122_);
v___x_124_ = lean_unsigned_to_nat(0u);
v___x_125_ = lean_nat_dec_eq(v___x_123_, v___x_124_);
if (v___x_125_ == 0)
{
lean_object* v___x_126_; 
v___x_126_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_SourceCpcRefutation_checkSourceRefutation___closed__1));
return v___x_126_;
}
else
{
lean_object* v___x_127_; 
v___x_127_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_SourceCpcRefutation_checkSourceRefutation___closed__2));
return v___x_127_;
}
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceCpcRefutation_checkSourceRefutation___boxed(lean_object* v_sort_128_, lean_object* v_program_129_, lean_object* v_contract_130_, lean_object* v_scope_131_, lean_object* v_factor_132_, lean_object* v_proof_133_){
_start:
{
uint8_t v_sort_boxed_134_; lean_object* v_res_135_; 
v_sort_boxed_134_ = lean_unbox(v_sort_128_);
v_res_135_ = lp_llmlangLogosBinding_LLMLang_SourceCpcRefutation_checkSourceRefutation(v_sort_boxed_134_, v_program_129_, v_contract_130_, v_scope_131_, v_factor_132_, v_proof_133_);
return v_res_135_;
}
}
lean_object* initialize_Init(uint8_t builtin);
lean_object* initialize_Init(uint8_t builtin);
lean_object* initialize_llmlangLogosBinding_SolverRelationalQuery(uint8_t builtin);
lean_object* initialize_llmlangLogosBinding_LLMLangLogosBinding(uint8_t builtin);
lean_object* initialize_Cpc_Cpc_Api(uint8_t builtin);
void lean_initialize();
static bool _G_initialized = false;
LEAN_EXPORT lean_object* initialize_llmlangLogosBinding_SourceCpcRefutation(uint8_t builtin) {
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
res = initialize_llmlangLogosBinding_SolverRelationalQuery(builtin);
if (lean_io_result_is_error(res)) return res;
lean_dec_ref(res);
res = initialize_llmlangLogosBinding_LLMLangLogosBinding(builtin);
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
