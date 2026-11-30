// Lean compiler output
// Module: LogosScalarPreservation
// Imports: public import Init public meta import Init public import LogosScalarDenotation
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
lean_object* lp_Cpc_____eo__to__smt(lean_object*);
lean_object* lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_evalSmt(lean_object*, lean_object*);
lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_translateExpr(uint8_t, lean_object*);
lean_object* lp_llmlangLogosBinding_LLMLang_LogosQueryAdapter_toLogosQueryTerm(uint8_t, lean_object*);
lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_renderQueryTerm(uint8_t, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_LogosScalarPreservation_0__LLMLang_LogosScalarDenotation_render(lean_object*, uint8_t, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_LogosScalarPreservation_0__LLMLang_LogosScalarDenotation_render___boxed(lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_LogosScalarPreservation_0__LLMLang_LogosScalarDenotation_evaluate(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_LogosScalarPreservation_0__LLMLang_LogosScalarDenotation_evaluate___boxed(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_LogosScalarPreservation_0__LLMLang_LogosScalarDenotation_evalSmt_match__4_splitter___redArg(lean_object*, lean_object*, lean_object*, lean_object*, lean_object*, lean_object*, lean_object*, lean_object*, lean_object*, lean_object*, lean_object*, lean_object*, lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_LogosScalarPreservation_0__LLMLang_LogosScalarDenotation_evalSmt_match__4_splitter(lean_object*, lean_object*, lean_object*, lean_object*, lean_object*, lean_object*, lean_object*, lean_object*, lean_object*, lean_object*, lean_object*, lean_object*, lean_object*, lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_LogosScalarPreservation_0__LLMLang_LogosScalarDenotation_evalSmt_match__4_splitter___boxed(lean_object**);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_LogosScalarPreservation_0__LLMLang_LogosScalarDenotation_evalSmt_match__1_splitter___redArg(lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_LogosScalarPreservation_0__LLMLang_LogosScalarDenotation_evalSmt_match__1_splitter(lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_LogosScalarPreservation_0__LLMLang_LogosScalarDenotation_render(lean_object* v_bindings_1_, uint8_t v_sort_2_, lean_object* v_expr_3_){
_start:
{
lean_object* v___x_4_; lean_object* v___x_5_; lean_object* v___x_6_; 
v___x_4_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_translateExpr(v_sort_2_, v_expr_3_);
v___x_5_ = lp_llmlangLogosBinding_LLMLang_LogosQueryAdapter_toLogosQueryTerm(v_sort_2_, v___x_4_);
v___x_6_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_renderQueryTerm(v_sort_2_, v_bindings_1_, v___x_5_);
return v___x_6_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_LogosScalarPreservation_0__LLMLang_LogosScalarDenotation_render___boxed(lean_object* v_bindings_7_, lean_object* v_sort_8_, lean_object* v_expr_9_){
_start:
{
uint8_t v_sort_boxed_10_; lean_object* v_res_11_; 
v_sort_boxed_10_ = lean_unbox(v_sort_8_);
v_res_11_ = lp_llmlangLogosBinding___private_LogosScalarPreservation_0__LLMLang_LogosScalarDenotation_render(v_bindings_7_, v_sort_boxed_10_, v_expr_9_);
return v_res_11_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_LogosScalarPreservation_0__LLMLang_LogosScalarDenotation_evaluate(lean_object* v_valuation_12_, lean_object* v_term_13_){
_start:
{
lean_object* v___x_14_; lean_object* v___x_15_; 
v___x_14_ = lp_Cpc_____eo__to__smt(v_term_13_);
v___x_15_ = lp_llmlangLogosBinding_LLMLang_LogosScalarDenotation_evalSmt(v_valuation_12_, v___x_14_);
return v___x_15_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_LogosScalarPreservation_0__LLMLang_LogosScalarDenotation_evaluate___boxed(lean_object* v_valuation_16_, lean_object* v_term_17_){
_start:
{
lean_object* v_res_18_; 
v_res_18_ = lp_llmlangLogosBinding___private_LogosScalarPreservation_0__LLMLang_LogosScalarDenotation_evaluate(v_valuation_16_, v_term_17_);
lean_dec(v_valuation_16_);
return v_res_18_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_LogosScalarPreservation_0__LLMLang_LogosScalarDenotation_evalSmt_match__4_splitter___redArg(lean_object* v_x_19_, lean_object* v_h__1_20_, lean_object* v_h__2_21_, lean_object* v_h__3_22_, lean_object* v_h__4_23_, lean_object* v_h__5_24_, lean_object* v_h__6_25_, lean_object* v_h__7_26_, lean_object* v_h__8_27_, lean_object* v_h__9_28_, lean_object* v_h__10_29_, lean_object* v_h__11_30_, lean_object* v_h__12_31_, lean_object* v_h__13_32_, lean_object* v_h__14_33_, lean_object* v_h__15_34_){
_start:
{
switch(lean_obj_tag(v_x_19_))
{
case 2:
{
lean_object* v_a_35_; lean_object* v___x_36_; 
lean_dec(v_h__15_34_);
lean_dec(v_h__14_33_);
lean_dec(v_h__13_32_);
lean_dec(v_h__12_31_);
lean_dec(v_h__11_30_);
lean_dec(v_h__10_29_);
lean_dec(v_h__9_28_);
lean_dec(v_h__8_27_);
lean_dec(v_h__7_26_);
lean_dec(v_h__6_25_);
lean_dec(v_h__5_24_);
lean_dec(v_h__4_23_);
lean_dec(v_h__3_22_);
lean_dec(v_h__2_21_);
v_a_35_ = lean_ctor_get(v_x_19_, 0);
lean_inc(v_a_35_);
lean_dec_ref_known(v_x_19_, 1);
v___x_36_ = lean_apply_1(v_h__1_20_, v_a_35_);
return v___x_36_;
}
case 1:
{
uint8_t v_a_37_; lean_object* v___x_38_; lean_object* v___x_39_; 
lean_dec(v_h__15_34_);
lean_dec(v_h__14_33_);
lean_dec(v_h__13_32_);
lean_dec(v_h__12_31_);
lean_dec(v_h__11_30_);
lean_dec(v_h__10_29_);
lean_dec(v_h__9_28_);
lean_dec(v_h__8_27_);
lean_dec(v_h__7_26_);
lean_dec(v_h__6_25_);
lean_dec(v_h__5_24_);
lean_dec(v_h__4_23_);
lean_dec(v_h__3_22_);
lean_dec(v_h__1_20_);
v_a_37_ = lean_ctor_get_uint8(v_x_19_, 0);
lean_dec_ref_known(v_x_19_, 0);
v___x_38_ = lean_box(v_a_37_);
v___x_39_ = lean_apply_1(v_h__2_21_, v___x_38_);
return v___x_39_;
}
case 11:
{
lean_object* v_a_40_; lean_object* v_a_41_; lean_object* v___x_42_; 
lean_dec(v_h__15_34_);
lean_dec(v_h__14_33_);
lean_dec(v_h__13_32_);
lean_dec(v_h__12_31_);
lean_dec(v_h__11_30_);
lean_dec(v_h__10_29_);
lean_dec(v_h__9_28_);
lean_dec(v_h__8_27_);
lean_dec(v_h__7_26_);
lean_dec(v_h__6_25_);
lean_dec(v_h__5_24_);
lean_dec(v_h__4_23_);
lean_dec(v_h__2_21_);
lean_dec(v_h__1_20_);
v_a_40_ = lean_ctor_get(v_x_19_, 0);
lean_inc(v_a_40_);
v_a_41_ = lean_ctor_get(v_x_19_, 1);
lean_inc(v_a_41_);
lean_dec_ref_known(v_x_19_, 2);
v___x_42_ = lean_apply_2(v_h__3_22_, v_a_40_, v_a_41_);
return v___x_42_;
}
case 20:
{
lean_object* v_a_43_; lean_object* v_a_44_; lean_object* v___x_45_; 
lean_dec(v_h__15_34_);
lean_dec(v_h__14_33_);
lean_dec(v_h__13_32_);
lean_dec(v_h__12_31_);
lean_dec(v_h__11_30_);
lean_dec(v_h__10_29_);
lean_dec(v_h__9_28_);
lean_dec(v_h__8_27_);
lean_dec(v_h__7_26_);
lean_dec(v_h__6_25_);
lean_dec(v_h__5_24_);
lean_dec(v_h__3_22_);
lean_dec(v_h__2_21_);
lean_dec(v_h__1_20_);
v_a_43_ = lean_ctor_get(v_x_19_, 0);
lean_inc(v_a_43_);
v_a_44_ = lean_ctor_get(v_x_19_, 1);
lean_inc(v_a_44_);
lean_dec_ref_known(v_x_19_, 2);
v___x_45_ = lean_apply_2(v_h__4_23_, v_a_43_, v_a_44_);
return v___x_45_;
}
case 21:
{
lean_object* v_a_46_; lean_object* v_a_47_; lean_object* v___x_48_; 
lean_dec(v_h__15_34_);
lean_dec(v_h__14_33_);
lean_dec(v_h__13_32_);
lean_dec(v_h__12_31_);
lean_dec(v_h__11_30_);
lean_dec(v_h__10_29_);
lean_dec(v_h__9_28_);
lean_dec(v_h__8_27_);
lean_dec(v_h__7_26_);
lean_dec(v_h__6_25_);
lean_dec(v_h__4_23_);
lean_dec(v_h__3_22_);
lean_dec(v_h__2_21_);
lean_dec(v_h__1_20_);
v_a_46_ = lean_ctor_get(v_x_19_, 0);
lean_inc(v_a_46_);
v_a_47_ = lean_ctor_get(v_x_19_, 1);
lean_inc(v_a_47_);
lean_dec_ref_known(v_x_19_, 2);
v___x_48_ = lean_apply_2(v_h__5_24_, v_a_46_, v_a_47_);
return v___x_48_;
}
case 31:
{
lean_object* v_a_49_; lean_object* v___x_50_; 
lean_dec(v_h__15_34_);
lean_dec(v_h__14_33_);
lean_dec(v_h__13_32_);
lean_dec(v_h__12_31_);
lean_dec(v_h__11_30_);
lean_dec(v_h__10_29_);
lean_dec(v_h__9_28_);
lean_dec(v_h__8_27_);
lean_dec(v_h__7_26_);
lean_dec(v_h__5_24_);
lean_dec(v_h__4_23_);
lean_dec(v_h__3_22_);
lean_dec(v_h__2_21_);
lean_dec(v_h__1_20_);
v_a_49_ = lean_ctor_get(v_x_19_, 0);
lean_inc(v_a_49_);
lean_dec_ref_known(v_x_19_, 1);
v___x_50_ = lean_apply_1(v_h__6_25_, v_a_49_);
return v___x_50_;
}
case 22:
{
lean_object* v_a_51_; lean_object* v_a_52_; lean_object* v___x_53_; 
lean_dec(v_h__15_34_);
lean_dec(v_h__14_33_);
lean_dec(v_h__13_32_);
lean_dec(v_h__12_31_);
lean_dec(v_h__11_30_);
lean_dec(v_h__10_29_);
lean_dec(v_h__9_28_);
lean_dec(v_h__8_27_);
lean_dec(v_h__6_25_);
lean_dec(v_h__5_24_);
lean_dec(v_h__4_23_);
lean_dec(v_h__3_22_);
lean_dec(v_h__2_21_);
lean_dec(v_h__1_20_);
v_a_51_ = lean_ctor_get(v_x_19_, 0);
lean_inc(v_a_51_);
v_a_52_ = lean_ctor_get(v_x_19_, 1);
lean_inc(v_a_52_);
lean_dec_ref_known(v_x_19_, 2);
v___x_53_ = lean_apply_2(v_h__7_26_, v_a_51_, v_a_52_);
return v___x_53_;
}
case 23:
{
lean_object* v_a_54_; lean_object* v_a_55_; lean_object* v___x_56_; 
lean_dec(v_h__15_34_);
lean_dec(v_h__14_33_);
lean_dec(v_h__13_32_);
lean_dec(v_h__12_31_);
lean_dec(v_h__11_30_);
lean_dec(v_h__10_29_);
lean_dec(v_h__9_28_);
lean_dec(v_h__7_26_);
lean_dec(v_h__6_25_);
lean_dec(v_h__5_24_);
lean_dec(v_h__4_23_);
lean_dec(v_h__3_22_);
lean_dec(v_h__2_21_);
lean_dec(v_h__1_20_);
v_a_54_ = lean_ctor_get(v_x_19_, 0);
lean_inc(v_a_54_);
v_a_55_ = lean_ctor_get(v_x_19_, 1);
lean_inc(v_a_55_);
lean_dec_ref_known(v_x_19_, 2);
v___x_56_ = lean_apply_2(v_h__8_27_, v_a_54_, v_a_55_);
return v___x_56_;
}
case 24:
{
lean_object* v_a_57_; lean_object* v_a_58_; lean_object* v___x_59_; 
lean_dec(v_h__15_34_);
lean_dec(v_h__14_33_);
lean_dec(v_h__13_32_);
lean_dec(v_h__12_31_);
lean_dec(v_h__11_30_);
lean_dec(v_h__10_29_);
lean_dec(v_h__8_27_);
lean_dec(v_h__7_26_);
lean_dec(v_h__6_25_);
lean_dec(v_h__5_24_);
lean_dec(v_h__4_23_);
lean_dec(v_h__3_22_);
lean_dec(v_h__2_21_);
lean_dec(v_h__1_20_);
v_a_57_ = lean_ctor_get(v_x_19_, 0);
lean_inc(v_a_57_);
v_a_58_ = lean_ctor_get(v_x_19_, 1);
lean_inc(v_a_58_);
lean_dec_ref_known(v_x_19_, 2);
v___x_59_ = lean_apply_2(v_h__9_28_, v_a_57_, v_a_58_);
return v___x_59_;
}
case 18:
{
lean_object* v_a_60_; lean_object* v_a_61_; lean_object* v___x_62_; 
lean_dec(v_h__15_34_);
lean_dec(v_h__14_33_);
lean_dec(v_h__13_32_);
lean_dec(v_h__12_31_);
lean_dec(v_h__11_30_);
lean_dec(v_h__9_28_);
lean_dec(v_h__8_27_);
lean_dec(v_h__7_26_);
lean_dec(v_h__6_25_);
lean_dec(v_h__5_24_);
lean_dec(v_h__4_23_);
lean_dec(v_h__3_22_);
lean_dec(v_h__2_21_);
lean_dec(v_h__1_20_);
v_a_60_ = lean_ctor_get(v_x_19_, 0);
lean_inc(v_a_60_);
v_a_61_ = lean_ctor_get(v_x_19_, 1);
lean_inc(v_a_61_);
lean_dec_ref_known(v_x_19_, 2);
v___x_62_ = lean_apply_2(v_h__10_29_, v_a_60_, v_a_61_);
return v___x_62_;
}
case 13:
{
lean_object* v_a_63_; lean_object* v___x_64_; 
lean_dec(v_h__15_34_);
lean_dec(v_h__14_33_);
lean_dec(v_h__13_32_);
lean_dec(v_h__12_31_);
lean_dec(v_h__10_29_);
lean_dec(v_h__9_28_);
lean_dec(v_h__8_27_);
lean_dec(v_h__7_26_);
lean_dec(v_h__6_25_);
lean_dec(v_h__5_24_);
lean_dec(v_h__4_23_);
lean_dec(v_h__3_22_);
lean_dec(v_h__2_21_);
lean_dec(v_h__1_20_);
v_a_63_ = lean_ctor_get(v_x_19_, 0);
lean_inc(v_a_63_);
lean_dec_ref_known(v_x_19_, 1);
v___x_64_ = lean_apply_1(v_h__11_30_, v_a_63_);
return v___x_64_;
}
case 15:
{
lean_object* v_a_65_; lean_object* v_a_66_; lean_object* v___x_67_; 
lean_dec(v_h__15_34_);
lean_dec(v_h__14_33_);
lean_dec(v_h__13_32_);
lean_dec(v_h__11_30_);
lean_dec(v_h__10_29_);
lean_dec(v_h__9_28_);
lean_dec(v_h__8_27_);
lean_dec(v_h__7_26_);
lean_dec(v_h__6_25_);
lean_dec(v_h__5_24_);
lean_dec(v_h__4_23_);
lean_dec(v_h__3_22_);
lean_dec(v_h__2_21_);
lean_dec(v_h__1_20_);
v_a_65_ = lean_ctor_get(v_x_19_, 0);
lean_inc(v_a_65_);
v_a_66_ = lean_ctor_get(v_x_19_, 1);
lean_inc(v_a_66_);
lean_dec_ref_known(v_x_19_, 2);
v___x_67_ = lean_apply_2(v_h__12_31_, v_a_65_, v_a_66_);
return v___x_67_;
}
case 14:
{
lean_object* v_a_68_; lean_object* v_a_69_; lean_object* v___x_70_; 
lean_dec(v_h__15_34_);
lean_dec(v_h__14_33_);
lean_dec(v_h__12_31_);
lean_dec(v_h__11_30_);
lean_dec(v_h__10_29_);
lean_dec(v_h__9_28_);
lean_dec(v_h__8_27_);
lean_dec(v_h__7_26_);
lean_dec(v_h__6_25_);
lean_dec(v_h__5_24_);
lean_dec(v_h__4_23_);
lean_dec(v_h__3_22_);
lean_dec(v_h__2_21_);
lean_dec(v_h__1_20_);
v_a_68_ = lean_ctor_get(v_x_19_, 0);
lean_inc(v_a_68_);
v_a_69_ = lean_ctor_get(v_x_19_, 1);
lean_inc(v_a_69_);
lean_dec_ref_known(v_x_19_, 2);
v___x_70_ = lean_apply_2(v_h__13_32_, v_a_68_, v_a_69_);
return v___x_70_;
}
case 12:
{
lean_object* v_a_71_; lean_object* v_a_72_; lean_object* v_a_73_; lean_object* v___x_74_; 
lean_dec(v_h__15_34_);
lean_dec(v_h__13_32_);
lean_dec(v_h__12_31_);
lean_dec(v_h__11_30_);
lean_dec(v_h__10_29_);
lean_dec(v_h__9_28_);
lean_dec(v_h__8_27_);
lean_dec(v_h__7_26_);
lean_dec(v_h__6_25_);
lean_dec(v_h__5_24_);
lean_dec(v_h__4_23_);
lean_dec(v_h__3_22_);
lean_dec(v_h__2_21_);
lean_dec(v_h__1_20_);
v_a_71_ = lean_ctor_get(v_x_19_, 0);
lean_inc(v_a_71_);
v_a_72_ = lean_ctor_get(v_x_19_, 1);
lean_inc(v_a_72_);
v_a_73_ = lean_ctor_get(v_x_19_, 2);
lean_inc(v_a_73_);
lean_dec_ref_known(v_x_19_, 3);
v___x_74_ = lean_apply_3(v_h__14_33_, v_a_71_, v_a_72_, v_a_73_);
return v___x_74_;
}
default: 
{
lean_object* v___x_75_; 
lean_dec(v_h__14_33_);
lean_dec(v_h__13_32_);
lean_dec(v_h__12_31_);
lean_dec(v_h__11_30_);
lean_dec(v_h__10_29_);
lean_dec(v_h__9_28_);
lean_dec(v_h__8_27_);
lean_dec(v_h__7_26_);
lean_dec(v_h__6_25_);
lean_dec(v_h__5_24_);
lean_dec(v_h__4_23_);
lean_dec(v_h__3_22_);
lean_dec(v_h__2_21_);
lean_dec(v_h__1_20_);
v___x_75_ = lean_apply_15(v_h__15_34_, v_x_19_, lean_box(0), lean_box(0), lean_box(0), lean_box(0), lean_box(0), lean_box(0), lean_box(0), lean_box(0), lean_box(0), lean_box(0), lean_box(0), lean_box(0), lean_box(0), lean_box(0));
return v___x_75_;
}
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_LogosScalarPreservation_0__LLMLang_LogosScalarDenotation_evalSmt_match__4_splitter(lean_object* v_motive_76_, lean_object* v_x_77_, lean_object* v_h__1_78_, lean_object* v_h__2_79_, lean_object* v_h__3_80_, lean_object* v_h__4_81_, lean_object* v_h__5_82_, lean_object* v_h__6_83_, lean_object* v_h__7_84_, lean_object* v_h__8_85_, lean_object* v_h__9_86_, lean_object* v_h__10_87_, lean_object* v_h__11_88_, lean_object* v_h__12_89_, lean_object* v_h__13_90_, lean_object* v_h__14_91_, lean_object* v_h__15_92_){
_start:
{
switch(lean_obj_tag(v_x_77_))
{
case 2:
{
lean_object* v_a_93_; lean_object* v___x_94_; 
lean_dec(v_h__15_92_);
lean_dec(v_h__14_91_);
lean_dec(v_h__13_90_);
lean_dec(v_h__12_89_);
lean_dec(v_h__11_88_);
lean_dec(v_h__10_87_);
lean_dec(v_h__9_86_);
lean_dec(v_h__8_85_);
lean_dec(v_h__7_84_);
lean_dec(v_h__6_83_);
lean_dec(v_h__5_82_);
lean_dec(v_h__4_81_);
lean_dec(v_h__3_80_);
lean_dec(v_h__2_79_);
v_a_93_ = lean_ctor_get(v_x_77_, 0);
lean_inc(v_a_93_);
lean_dec_ref_known(v_x_77_, 1);
v___x_94_ = lean_apply_1(v_h__1_78_, v_a_93_);
return v___x_94_;
}
case 1:
{
uint8_t v_a_95_; lean_object* v___x_96_; lean_object* v___x_97_; 
lean_dec(v_h__15_92_);
lean_dec(v_h__14_91_);
lean_dec(v_h__13_90_);
lean_dec(v_h__12_89_);
lean_dec(v_h__11_88_);
lean_dec(v_h__10_87_);
lean_dec(v_h__9_86_);
lean_dec(v_h__8_85_);
lean_dec(v_h__7_84_);
lean_dec(v_h__6_83_);
lean_dec(v_h__5_82_);
lean_dec(v_h__4_81_);
lean_dec(v_h__3_80_);
lean_dec(v_h__1_78_);
v_a_95_ = lean_ctor_get_uint8(v_x_77_, 0);
lean_dec_ref_known(v_x_77_, 0);
v___x_96_ = lean_box(v_a_95_);
v___x_97_ = lean_apply_1(v_h__2_79_, v___x_96_);
return v___x_97_;
}
case 11:
{
lean_object* v_a_98_; lean_object* v_a_99_; lean_object* v___x_100_; 
lean_dec(v_h__15_92_);
lean_dec(v_h__14_91_);
lean_dec(v_h__13_90_);
lean_dec(v_h__12_89_);
lean_dec(v_h__11_88_);
lean_dec(v_h__10_87_);
lean_dec(v_h__9_86_);
lean_dec(v_h__8_85_);
lean_dec(v_h__7_84_);
lean_dec(v_h__6_83_);
lean_dec(v_h__5_82_);
lean_dec(v_h__4_81_);
lean_dec(v_h__2_79_);
lean_dec(v_h__1_78_);
v_a_98_ = lean_ctor_get(v_x_77_, 0);
lean_inc(v_a_98_);
v_a_99_ = lean_ctor_get(v_x_77_, 1);
lean_inc(v_a_99_);
lean_dec_ref_known(v_x_77_, 2);
v___x_100_ = lean_apply_2(v_h__3_80_, v_a_98_, v_a_99_);
return v___x_100_;
}
case 20:
{
lean_object* v_a_101_; lean_object* v_a_102_; lean_object* v___x_103_; 
lean_dec(v_h__15_92_);
lean_dec(v_h__14_91_);
lean_dec(v_h__13_90_);
lean_dec(v_h__12_89_);
lean_dec(v_h__11_88_);
lean_dec(v_h__10_87_);
lean_dec(v_h__9_86_);
lean_dec(v_h__8_85_);
lean_dec(v_h__7_84_);
lean_dec(v_h__6_83_);
lean_dec(v_h__5_82_);
lean_dec(v_h__3_80_);
lean_dec(v_h__2_79_);
lean_dec(v_h__1_78_);
v_a_101_ = lean_ctor_get(v_x_77_, 0);
lean_inc(v_a_101_);
v_a_102_ = lean_ctor_get(v_x_77_, 1);
lean_inc(v_a_102_);
lean_dec_ref_known(v_x_77_, 2);
v___x_103_ = lean_apply_2(v_h__4_81_, v_a_101_, v_a_102_);
return v___x_103_;
}
case 21:
{
lean_object* v_a_104_; lean_object* v_a_105_; lean_object* v___x_106_; 
lean_dec(v_h__15_92_);
lean_dec(v_h__14_91_);
lean_dec(v_h__13_90_);
lean_dec(v_h__12_89_);
lean_dec(v_h__11_88_);
lean_dec(v_h__10_87_);
lean_dec(v_h__9_86_);
lean_dec(v_h__8_85_);
lean_dec(v_h__7_84_);
lean_dec(v_h__6_83_);
lean_dec(v_h__4_81_);
lean_dec(v_h__3_80_);
lean_dec(v_h__2_79_);
lean_dec(v_h__1_78_);
v_a_104_ = lean_ctor_get(v_x_77_, 0);
lean_inc(v_a_104_);
v_a_105_ = lean_ctor_get(v_x_77_, 1);
lean_inc(v_a_105_);
lean_dec_ref_known(v_x_77_, 2);
v___x_106_ = lean_apply_2(v_h__5_82_, v_a_104_, v_a_105_);
return v___x_106_;
}
case 31:
{
lean_object* v_a_107_; lean_object* v___x_108_; 
lean_dec(v_h__15_92_);
lean_dec(v_h__14_91_);
lean_dec(v_h__13_90_);
lean_dec(v_h__12_89_);
lean_dec(v_h__11_88_);
lean_dec(v_h__10_87_);
lean_dec(v_h__9_86_);
lean_dec(v_h__8_85_);
lean_dec(v_h__7_84_);
lean_dec(v_h__5_82_);
lean_dec(v_h__4_81_);
lean_dec(v_h__3_80_);
lean_dec(v_h__2_79_);
lean_dec(v_h__1_78_);
v_a_107_ = lean_ctor_get(v_x_77_, 0);
lean_inc(v_a_107_);
lean_dec_ref_known(v_x_77_, 1);
v___x_108_ = lean_apply_1(v_h__6_83_, v_a_107_);
return v___x_108_;
}
case 22:
{
lean_object* v_a_109_; lean_object* v_a_110_; lean_object* v___x_111_; 
lean_dec(v_h__15_92_);
lean_dec(v_h__14_91_);
lean_dec(v_h__13_90_);
lean_dec(v_h__12_89_);
lean_dec(v_h__11_88_);
lean_dec(v_h__10_87_);
lean_dec(v_h__9_86_);
lean_dec(v_h__8_85_);
lean_dec(v_h__6_83_);
lean_dec(v_h__5_82_);
lean_dec(v_h__4_81_);
lean_dec(v_h__3_80_);
lean_dec(v_h__2_79_);
lean_dec(v_h__1_78_);
v_a_109_ = lean_ctor_get(v_x_77_, 0);
lean_inc(v_a_109_);
v_a_110_ = lean_ctor_get(v_x_77_, 1);
lean_inc(v_a_110_);
lean_dec_ref_known(v_x_77_, 2);
v___x_111_ = lean_apply_2(v_h__7_84_, v_a_109_, v_a_110_);
return v___x_111_;
}
case 23:
{
lean_object* v_a_112_; lean_object* v_a_113_; lean_object* v___x_114_; 
lean_dec(v_h__15_92_);
lean_dec(v_h__14_91_);
lean_dec(v_h__13_90_);
lean_dec(v_h__12_89_);
lean_dec(v_h__11_88_);
lean_dec(v_h__10_87_);
lean_dec(v_h__9_86_);
lean_dec(v_h__7_84_);
lean_dec(v_h__6_83_);
lean_dec(v_h__5_82_);
lean_dec(v_h__4_81_);
lean_dec(v_h__3_80_);
lean_dec(v_h__2_79_);
lean_dec(v_h__1_78_);
v_a_112_ = lean_ctor_get(v_x_77_, 0);
lean_inc(v_a_112_);
v_a_113_ = lean_ctor_get(v_x_77_, 1);
lean_inc(v_a_113_);
lean_dec_ref_known(v_x_77_, 2);
v___x_114_ = lean_apply_2(v_h__8_85_, v_a_112_, v_a_113_);
return v___x_114_;
}
case 24:
{
lean_object* v_a_115_; lean_object* v_a_116_; lean_object* v___x_117_; 
lean_dec(v_h__15_92_);
lean_dec(v_h__14_91_);
lean_dec(v_h__13_90_);
lean_dec(v_h__12_89_);
lean_dec(v_h__11_88_);
lean_dec(v_h__10_87_);
lean_dec(v_h__8_85_);
lean_dec(v_h__7_84_);
lean_dec(v_h__6_83_);
lean_dec(v_h__5_82_);
lean_dec(v_h__4_81_);
lean_dec(v_h__3_80_);
lean_dec(v_h__2_79_);
lean_dec(v_h__1_78_);
v_a_115_ = lean_ctor_get(v_x_77_, 0);
lean_inc(v_a_115_);
v_a_116_ = lean_ctor_get(v_x_77_, 1);
lean_inc(v_a_116_);
lean_dec_ref_known(v_x_77_, 2);
v___x_117_ = lean_apply_2(v_h__9_86_, v_a_115_, v_a_116_);
return v___x_117_;
}
case 18:
{
lean_object* v_a_118_; lean_object* v_a_119_; lean_object* v___x_120_; 
lean_dec(v_h__15_92_);
lean_dec(v_h__14_91_);
lean_dec(v_h__13_90_);
lean_dec(v_h__12_89_);
lean_dec(v_h__11_88_);
lean_dec(v_h__9_86_);
lean_dec(v_h__8_85_);
lean_dec(v_h__7_84_);
lean_dec(v_h__6_83_);
lean_dec(v_h__5_82_);
lean_dec(v_h__4_81_);
lean_dec(v_h__3_80_);
lean_dec(v_h__2_79_);
lean_dec(v_h__1_78_);
v_a_118_ = lean_ctor_get(v_x_77_, 0);
lean_inc(v_a_118_);
v_a_119_ = lean_ctor_get(v_x_77_, 1);
lean_inc(v_a_119_);
lean_dec_ref_known(v_x_77_, 2);
v___x_120_ = lean_apply_2(v_h__10_87_, v_a_118_, v_a_119_);
return v___x_120_;
}
case 13:
{
lean_object* v_a_121_; lean_object* v___x_122_; 
lean_dec(v_h__15_92_);
lean_dec(v_h__14_91_);
lean_dec(v_h__13_90_);
lean_dec(v_h__12_89_);
lean_dec(v_h__10_87_);
lean_dec(v_h__9_86_);
lean_dec(v_h__8_85_);
lean_dec(v_h__7_84_);
lean_dec(v_h__6_83_);
lean_dec(v_h__5_82_);
lean_dec(v_h__4_81_);
lean_dec(v_h__3_80_);
lean_dec(v_h__2_79_);
lean_dec(v_h__1_78_);
v_a_121_ = lean_ctor_get(v_x_77_, 0);
lean_inc(v_a_121_);
lean_dec_ref_known(v_x_77_, 1);
v___x_122_ = lean_apply_1(v_h__11_88_, v_a_121_);
return v___x_122_;
}
case 15:
{
lean_object* v_a_123_; lean_object* v_a_124_; lean_object* v___x_125_; 
lean_dec(v_h__15_92_);
lean_dec(v_h__14_91_);
lean_dec(v_h__13_90_);
lean_dec(v_h__11_88_);
lean_dec(v_h__10_87_);
lean_dec(v_h__9_86_);
lean_dec(v_h__8_85_);
lean_dec(v_h__7_84_);
lean_dec(v_h__6_83_);
lean_dec(v_h__5_82_);
lean_dec(v_h__4_81_);
lean_dec(v_h__3_80_);
lean_dec(v_h__2_79_);
lean_dec(v_h__1_78_);
v_a_123_ = lean_ctor_get(v_x_77_, 0);
lean_inc(v_a_123_);
v_a_124_ = lean_ctor_get(v_x_77_, 1);
lean_inc(v_a_124_);
lean_dec_ref_known(v_x_77_, 2);
v___x_125_ = lean_apply_2(v_h__12_89_, v_a_123_, v_a_124_);
return v___x_125_;
}
case 14:
{
lean_object* v_a_126_; lean_object* v_a_127_; lean_object* v___x_128_; 
lean_dec(v_h__15_92_);
lean_dec(v_h__14_91_);
lean_dec(v_h__12_89_);
lean_dec(v_h__11_88_);
lean_dec(v_h__10_87_);
lean_dec(v_h__9_86_);
lean_dec(v_h__8_85_);
lean_dec(v_h__7_84_);
lean_dec(v_h__6_83_);
lean_dec(v_h__5_82_);
lean_dec(v_h__4_81_);
lean_dec(v_h__3_80_);
lean_dec(v_h__2_79_);
lean_dec(v_h__1_78_);
v_a_126_ = lean_ctor_get(v_x_77_, 0);
lean_inc(v_a_126_);
v_a_127_ = lean_ctor_get(v_x_77_, 1);
lean_inc(v_a_127_);
lean_dec_ref_known(v_x_77_, 2);
v___x_128_ = lean_apply_2(v_h__13_90_, v_a_126_, v_a_127_);
return v___x_128_;
}
case 12:
{
lean_object* v_a_129_; lean_object* v_a_130_; lean_object* v_a_131_; lean_object* v___x_132_; 
lean_dec(v_h__15_92_);
lean_dec(v_h__13_90_);
lean_dec(v_h__12_89_);
lean_dec(v_h__11_88_);
lean_dec(v_h__10_87_);
lean_dec(v_h__9_86_);
lean_dec(v_h__8_85_);
lean_dec(v_h__7_84_);
lean_dec(v_h__6_83_);
lean_dec(v_h__5_82_);
lean_dec(v_h__4_81_);
lean_dec(v_h__3_80_);
lean_dec(v_h__2_79_);
lean_dec(v_h__1_78_);
v_a_129_ = lean_ctor_get(v_x_77_, 0);
lean_inc(v_a_129_);
v_a_130_ = lean_ctor_get(v_x_77_, 1);
lean_inc(v_a_130_);
v_a_131_ = lean_ctor_get(v_x_77_, 2);
lean_inc(v_a_131_);
lean_dec_ref_known(v_x_77_, 3);
v___x_132_ = lean_apply_3(v_h__14_91_, v_a_129_, v_a_130_, v_a_131_);
return v___x_132_;
}
default: 
{
lean_object* v___x_133_; 
lean_dec(v_h__14_91_);
lean_dec(v_h__13_90_);
lean_dec(v_h__12_89_);
lean_dec(v_h__11_88_);
lean_dec(v_h__10_87_);
lean_dec(v_h__9_86_);
lean_dec(v_h__8_85_);
lean_dec(v_h__7_84_);
lean_dec(v_h__6_83_);
lean_dec(v_h__5_82_);
lean_dec(v_h__4_81_);
lean_dec(v_h__3_80_);
lean_dec(v_h__2_79_);
lean_dec(v_h__1_78_);
v___x_133_ = lean_apply_15(v_h__15_92_, v_x_77_, lean_box(0), lean_box(0), lean_box(0), lean_box(0), lean_box(0), lean_box(0), lean_box(0), lean_box(0), lean_box(0), lean_box(0), lean_box(0), lean_box(0), lean_box(0), lean_box(0));
return v___x_133_;
}
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_LogosScalarPreservation_0__LLMLang_LogosScalarDenotation_evalSmt_match__4_splitter___boxed(lean_object** _args){
lean_object* v_motive_134_ = _args[0];
lean_object* v_x_135_ = _args[1];
lean_object* v_h__1_136_ = _args[2];
lean_object* v_h__2_137_ = _args[3];
lean_object* v_h__3_138_ = _args[4];
lean_object* v_h__4_139_ = _args[5];
lean_object* v_h__5_140_ = _args[6];
lean_object* v_h__6_141_ = _args[7];
lean_object* v_h__7_142_ = _args[8];
lean_object* v_h__8_143_ = _args[9];
lean_object* v_h__9_144_ = _args[10];
lean_object* v_h__10_145_ = _args[11];
lean_object* v_h__11_146_ = _args[12];
lean_object* v_h__12_147_ = _args[13];
lean_object* v_h__13_148_ = _args[14];
lean_object* v_h__14_149_ = _args[15];
lean_object* v_h__15_150_ = _args[16];
_start:
{
lean_object* v_res_151_; 
v_res_151_ = lp_llmlangLogosBinding___private_LogosScalarPreservation_0__LLMLang_LogosScalarDenotation_evalSmt_match__4_splitter(v_motive_134_, v_x_135_, v_h__1_136_, v_h__2_137_, v_h__3_138_, v_h__4_139_, v_h__5_140_, v_h__6_141_, v_h__7_142_, v_h__8_143_, v_h__9_144_, v_h__10_145_, v_h__11_146_, v_h__12_147_, v_h__13_148_, v_h__14_149_, v_h__15_150_);
return v_res_151_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_LogosScalarPreservation_0__LLMLang_LogosScalarDenotation_evalSmt_match__1_splitter___redArg(lean_object* v_x_152_, lean_object* v_h__1_153_, lean_object* v_h__2_154_){
_start:
{
if (lean_obj_tag(v_x_152_) == 1)
{
lean_object* v_val_155_; lean_object* v_fst_156_; lean_object* v_snd_157_; lean_object* v___x_158_; 
lean_dec(v_h__2_154_);
v_val_155_ = lean_ctor_get(v_x_152_, 0);
lean_inc(v_val_155_);
lean_dec_ref_known(v_x_152_, 1);
v_fst_156_ = lean_ctor_get(v_val_155_, 0);
lean_inc(v_fst_156_);
v_snd_157_ = lean_ctor_get(v_val_155_, 1);
lean_inc(v_snd_157_);
lean_dec(v_val_155_);
v___x_158_ = lean_apply_2(v_h__1_153_, v_fst_156_, v_snd_157_);
return v___x_158_;
}
else
{
lean_object* v___x_159_; 
lean_dec(v_h__1_153_);
v___x_159_ = lean_apply_2(v_h__2_154_, v_x_152_, lean_box(0));
return v___x_159_;
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_LogosScalarPreservation_0__LLMLang_LogosScalarDenotation_evalSmt_match__1_splitter(lean_object* v_motive_160_, lean_object* v_x_161_, lean_object* v_h__1_162_, lean_object* v_h__2_163_){
_start:
{
if (lean_obj_tag(v_x_161_) == 1)
{
lean_object* v_val_164_; lean_object* v_fst_165_; lean_object* v_snd_166_; lean_object* v___x_167_; 
lean_dec(v_h__2_163_);
v_val_164_ = lean_ctor_get(v_x_161_, 0);
lean_inc(v_val_164_);
lean_dec_ref_known(v_x_161_, 1);
v_fst_165_ = lean_ctor_get(v_val_164_, 0);
lean_inc(v_fst_165_);
v_snd_166_ = lean_ctor_get(v_val_164_, 1);
lean_inc(v_snd_166_);
lean_dec(v_val_164_);
v___x_167_ = lean_apply_2(v_h__1_162_, v_fst_165_, v_snd_166_);
return v___x_167_;
}
else
{
lean_object* v___x_168_; 
lean_dec(v_h__1_162_);
v___x_168_ = lean_apply_2(v_h__2_163_, v_x_161_, lean_box(0));
return v___x_168_;
}
}
}
lean_object* initialize_Init(uint8_t builtin);
lean_object* initialize_Init(uint8_t builtin);
lean_object* initialize_llmlangLogosBinding_LogosScalarDenotation(uint8_t builtin);
void lean_initialize();
static bool _G_initialized = false;
LEAN_EXPORT lean_object* initialize_llmlangLogosBinding_LogosScalarPreservation(uint8_t builtin) {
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
res = initialize_llmlangLogosBinding_LogosScalarDenotation(builtin);
if (lean_io_result_is_error(res)) return res;
lean_dec_ref(res);
return lean_io_result_mk_ok(lean_box(0));
}
#ifdef __cplusplus
}
#endif
