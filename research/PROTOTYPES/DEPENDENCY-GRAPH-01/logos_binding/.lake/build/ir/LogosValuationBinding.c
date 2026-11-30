// Lean compiler output
// Module: LogosValuationBinding
// Imports: public import Init public meta import Init public import LogosScalarPreservation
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
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_LogosValuationBinding_0__LLMLang_LogosBinding_resolveQuerySymbol_match__1_splitter___redArg(lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_LogosValuationBinding_0__LLMLang_LogosBinding_resolveQuerySymbol_match__1_splitter(lean_object*, lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_LogosValuationBinding_0__LLMLang_LogosScalarDenotation_smtSort(uint8_t);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_LogosValuationBinding_0__LLMLang_LogosScalarDenotation_smtSort___boxed(lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_LogosValuationBinding_0__LLMLang_LogosBinding_hasExpectedSort_match__1_splitter___redArg(lean_object*, uint8_t, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_LogosValuationBinding_0__LLMLang_LogosBinding_hasExpectedSort_match__1_splitter___redArg___boxed(lean_object*, lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_LogosValuationBinding_0__LLMLang_LogosBinding_hasExpectedSort_match__1_splitter(lean_object*, lean_object*, uint8_t, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_LogosValuationBinding_0__LLMLang_LogosBinding_hasExpectedSort_match__1_splitter___boxed(lean_object*, lean_object*, lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_LogosValuationBinding_0__LLMLang_LogosBinding_resolveQuerySymbol_match__1_splitter___redArg(lean_object* v_x_1_, lean_object* v_h__1_2_, lean_object* v_h__2_3_, lean_object* v_h__3_4_){
_start:
{
if (lean_obj_tag(v_x_1_) == 0)
{
lean_object* v___x_5_; lean_object* v___x_6_; 
lean_dec(v_h__3_4_);
lean_dec(v_h__1_2_);
v___x_5_ = lean_box(0);
v___x_6_ = lean_apply_1(v_h__2_3_, v___x_5_);
return v___x_6_;
}
else
{
lean_object* v_tail_7_; 
lean_dec(v_h__2_3_);
v_tail_7_ = lean_ctor_get(v_x_1_, 1);
if (lean_obj_tag(v_tail_7_) == 0)
{
lean_object* v_head_8_; lean_object* v_fst_9_; lean_object* v_snd_10_; lean_object* v___x_11_; 
v_head_8_ = lean_ctor_get(v_x_1_, 0);
lean_inc(v_head_8_);
lean_dec_ref_known(v_x_1_, 2);
lean_dec(v_h__3_4_);
v_fst_9_ = lean_ctor_get(v_head_8_, 0);
lean_inc(v_fst_9_);
v_snd_10_ = lean_ctor_get(v_head_8_, 1);
lean_inc(v_snd_10_);
lean_dec(v_head_8_);
v___x_11_ = lean_apply_2(v_h__1_2_, v_fst_9_, v_snd_10_);
return v___x_11_;
}
else
{
lean_object* v___x_12_; 
lean_dec(v_h__1_2_);
v___x_12_ = lean_apply_3(v_h__3_4_, v_x_1_, lean_box(0), lean_box(0));
return v___x_12_;
}
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_LogosValuationBinding_0__LLMLang_LogosBinding_resolveQuerySymbol_match__1_splitter(lean_object* v_motive_13_, lean_object* v_x_14_, lean_object* v_h__1_15_, lean_object* v_h__2_16_, lean_object* v_h__3_17_){
_start:
{
if (lean_obj_tag(v_x_14_) == 0)
{
lean_object* v___x_18_; lean_object* v___x_19_; 
lean_dec(v_h__3_17_);
lean_dec(v_h__1_15_);
v___x_18_ = lean_box(0);
v___x_19_ = lean_apply_1(v_h__2_16_, v___x_18_);
return v___x_19_;
}
else
{
lean_object* v_tail_20_; 
lean_dec(v_h__2_16_);
v_tail_20_ = lean_ctor_get(v_x_14_, 1);
if (lean_obj_tag(v_tail_20_) == 0)
{
lean_object* v_head_21_; lean_object* v_fst_22_; lean_object* v_snd_23_; lean_object* v___x_24_; 
v_head_21_ = lean_ctor_get(v_x_14_, 0);
lean_inc(v_head_21_);
lean_dec_ref_known(v_x_14_, 2);
lean_dec(v_h__3_17_);
v_fst_22_ = lean_ctor_get(v_head_21_, 0);
lean_inc(v_fst_22_);
v_snd_23_ = lean_ctor_get(v_head_21_, 1);
lean_inc(v_snd_23_);
lean_dec(v_head_21_);
v___x_24_ = lean_apply_2(v_h__1_15_, v_fst_22_, v_snd_23_);
return v___x_24_;
}
else
{
lean_object* v___x_25_; 
lean_dec(v_h__1_15_);
v___x_25_ = lean_apply_3(v_h__3_17_, v_x_14_, lean_box(0), lean_box(0));
return v___x_25_;
}
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_LogosValuationBinding_0__LLMLang_LogosScalarDenotation_smtSort(uint8_t v_x_26_){
_start:
{
if (v_x_26_ == 0)
{
lean_object* v___x_27_; 
v___x_27_ = lean_box(2);
return v___x_27_;
}
else
{
lean_object* v___x_28_; 
v___x_28_ = lean_box(1);
return v___x_28_;
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_LogosValuationBinding_0__LLMLang_LogosScalarDenotation_smtSort___boxed(lean_object* v_x_29_){
_start:
{
uint8_t v_x_18__boxed_30_; lean_object* v_res_31_; 
v_x_18__boxed_30_ = lean_unbox(v_x_29_);
v_res_31_ = lp_llmlangLogosBinding___private_LogosValuationBinding_0__LLMLang_LogosScalarDenotation_smtSort(v_x_18__boxed_30_);
return v_res_31_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_LogosValuationBinding_0__LLMLang_LogosBinding_hasExpectedSort_match__1_splitter___redArg(lean_object* v_x_32_, uint8_t v_x_33_, lean_object* v_h__1_34_, lean_object* v_h__2_35_, lean_object* v_h__3_36_){
_start:
{
if (lean_obj_tag(v_x_32_) == 24)
{
lean_object* v_a_37_; 
v_a_37_ = lean_ctor_get(v_x_32_, 1);
switch(lean_obj_tag(v_a_37_))
{
case 7:
{
lean_dec(v_h__2_35_);
if (v_x_33_ == 1)
{
lean_object* v_a_38_; lean_object* v___x_39_; 
lean_dec(v_h__3_36_);
v_a_38_ = lean_ctor_get(v_x_32_, 0);
lean_inc(v_a_38_);
lean_dec_ref_known(v_x_32_, 2);
v___x_39_ = lean_apply_1(v_h__1_34_, v_a_38_);
return v___x_39_;
}
else
{
lean_object* v___x_40_; lean_object* v___x_41_; 
lean_dec(v_h__1_34_);
v___x_40_ = lean_box(v_x_33_);
v___x_41_ = lean_apply_4(v_h__3_36_, v_x_32_, v___x_40_, lean_box(0), lean_box(0));
return v___x_41_;
}
}
case 0:
{
uint8_t v_a_42_; 
lean_dec(v_h__1_34_);
v_a_42_ = lean_ctor_get_uint8(v_a_37_, 0);
if (v_a_42_ == 0)
{
if (v_x_33_ == 0)
{
lean_object* v_a_43_; lean_object* v___x_44_; 
lean_dec(v_h__3_36_);
v_a_43_ = lean_ctor_get(v_x_32_, 0);
lean_inc(v_a_43_);
lean_dec_ref_known(v_x_32_, 2);
v___x_44_ = lean_apply_1(v_h__2_35_, v_a_43_);
return v___x_44_;
}
else
{
lean_object* v___x_45_; lean_object* v___x_46_; 
lean_dec(v_h__2_35_);
v___x_45_ = lean_box(v_x_33_);
v___x_46_ = lean_apply_4(v_h__3_36_, v_x_32_, v___x_45_, lean_box(0), lean_box(0));
return v___x_46_;
}
}
else
{
lean_object* v___x_47_; lean_object* v___x_48_; 
lean_dec(v_h__2_35_);
v___x_47_ = lean_box(v_x_33_);
v___x_48_ = lean_apply_4(v_h__3_36_, v_x_32_, v___x_47_, lean_box(0), lean_box(0));
return v___x_48_;
}
}
default: 
{
lean_object* v___x_49_; lean_object* v___x_50_; 
lean_dec(v_h__2_35_);
lean_dec(v_h__1_34_);
v___x_49_ = lean_box(v_x_33_);
v___x_50_ = lean_apply_4(v_h__3_36_, v_x_32_, v___x_49_, lean_box(0), lean_box(0));
return v___x_50_;
}
}
}
else
{
lean_object* v___x_51_; lean_object* v___x_52_; 
lean_dec(v_h__2_35_);
lean_dec(v_h__1_34_);
v___x_51_ = lean_box(v_x_33_);
v___x_52_ = lean_apply_4(v_h__3_36_, v_x_32_, v___x_51_, lean_box(0), lean_box(0));
return v___x_52_;
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_LogosValuationBinding_0__LLMLang_LogosBinding_hasExpectedSort_match__1_splitter___redArg___boxed(lean_object* v_x_53_, lean_object* v_x_54_, lean_object* v_h__1_55_, lean_object* v_h__2_56_, lean_object* v_h__3_57_){
_start:
{
uint8_t v_x_41__boxed_58_; lean_object* v_res_59_; 
v_x_41__boxed_58_ = lean_unbox(v_x_54_);
v_res_59_ = lp_llmlangLogosBinding___private_LogosValuationBinding_0__LLMLang_LogosBinding_hasExpectedSort_match__1_splitter___redArg(v_x_53_, v_x_41__boxed_58_, v_h__1_55_, v_h__2_56_, v_h__3_57_);
return v_res_59_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_LogosValuationBinding_0__LLMLang_LogosBinding_hasExpectedSort_match__1_splitter(lean_object* v_motive_60_, lean_object* v_x_61_, uint8_t v_x_62_, lean_object* v_h__1_63_, lean_object* v_h__2_64_, lean_object* v_h__3_65_){
_start:
{
if (lean_obj_tag(v_x_61_) == 24)
{
lean_object* v_a_66_; 
v_a_66_ = lean_ctor_get(v_x_61_, 1);
switch(lean_obj_tag(v_a_66_))
{
case 7:
{
lean_dec(v_h__2_64_);
if (v_x_62_ == 1)
{
lean_object* v_a_67_; lean_object* v___x_68_; 
lean_dec(v_h__3_65_);
v_a_67_ = lean_ctor_get(v_x_61_, 0);
lean_inc(v_a_67_);
lean_dec_ref_known(v_x_61_, 2);
v___x_68_ = lean_apply_1(v_h__1_63_, v_a_67_);
return v___x_68_;
}
else
{
lean_object* v___x_69_; lean_object* v___x_70_; 
lean_dec(v_h__1_63_);
v___x_69_ = lean_box(v_x_62_);
v___x_70_ = lean_apply_4(v_h__3_65_, v_x_61_, v___x_69_, lean_box(0), lean_box(0));
return v___x_70_;
}
}
case 0:
{
uint8_t v_a_71_; 
lean_dec(v_h__1_63_);
v_a_71_ = lean_ctor_get_uint8(v_a_66_, 0);
if (v_a_71_ == 0)
{
if (v_x_62_ == 0)
{
lean_object* v_a_72_; lean_object* v___x_73_; 
lean_dec(v_h__3_65_);
v_a_72_ = lean_ctor_get(v_x_61_, 0);
lean_inc(v_a_72_);
lean_dec_ref_known(v_x_61_, 2);
v___x_73_ = lean_apply_1(v_h__2_64_, v_a_72_);
return v___x_73_;
}
else
{
lean_object* v___x_74_; lean_object* v___x_75_; 
lean_dec(v_h__2_64_);
v___x_74_ = lean_box(v_x_62_);
v___x_75_ = lean_apply_4(v_h__3_65_, v_x_61_, v___x_74_, lean_box(0), lean_box(0));
return v___x_75_;
}
}
else
{
lean_object* v___x_76_; lean_object* v___x_77_; 
lean_dec(v_h__2_64_);
v___x_76_ = lean_box(v_x_62_);
v___x_77_ = lean_apply_4(v_h__3_65_, v_x_61_, v___x_76_, lean_box(0), lean_box(0));
return v___x_77_;
}
}
default: 
{
lean_object* v___x_78_; lean_object* v___x_79_; 
lean_dec(v_h__2_64_);
lean_dec(v_h__1_63_);
v___x_78_ = lean_box(v_x_62_);
v___x_79_ = lean_apply_4(v_h__3_65_, v_x_61_, v___x_78_, lean_box(0), lean_box(0));
return v___x_79_;
}
}
}
else
{
lean_object* v___x_80_; lean_object* v___x_81_; 
lean_dec(v_h__2_64_);
lean_dec(v_h__1_63_);
v___x_80_ = lean_box(v_x_62_);
v___x_81_ = lean_apply_4(v_h__3_65_, v_x_61_, v___x_80_, lean_box(0), lean_box(0));
return v___x_81_;
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_LogosValuationBinding_0__LLMLang_LogosBinding_hasExpectedSort_match__1_splitter___boxed(lean_object* v_motive_82_, lean_object* v_x_83_, lean_object* v_x_84_, lean_object* v_h__1_85_, lean_object* v_h__2_86_, lean_object* v_h__3_87_){
_start:
{
uint8_t v_x_79__boxed_88_; lean_object* v_res_89_; 
v_x_79__boxed_88_ = lean_unbox(v_x_84_);
v_res_89_ = lp_llmlangLogosBinding___private_LogosValuationBinding_0__LLMLang_LogosBinding_hasExpectedSort_match__1_splitter(v_motive_82_, v_x_83_, v_x_79__boxed_88_, v_h__1_85_, v_h__2_86_, v_h__3_87_);
return v_res_89_;
}
}
lean_object* initialize_Init(uint8_t builtin);
lean_object* initialize_Init(uint8_t builtin);
lean_object* initialize_llmlangLogosBinding_LogosScalarPreservation(uint8_t builtin);
void lean_initialize();
static bool _G_initialized = false;
LEAN_EXPORT lean_object* initialize_llmlangLogosBinding_LogosValuationBinding(uint8_t builtin) {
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
res = initialize_llmlangLogosBinding_LogosScalarPreservation(builtin);
if (lean_io_result_is_error(res)) return res;
lean_dec_ref(res);
return lean_io_result_mk_ok(lean_box(0));
}
#ifdef __cplusplus
}
#endif
