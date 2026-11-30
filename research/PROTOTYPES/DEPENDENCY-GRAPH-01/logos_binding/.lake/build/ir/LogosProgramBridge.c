// Lean compiler output
// Module: LogosProgramBridge
// Imports: public import Init public meta import Init public import LogosRenderedSorts public import LogosValuationBinding public import SourceQueryEnvelope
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
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_LogosProgramBridge_0__LLMLang_LogosScalarDenotation_reify(lean_object*, uint8_t, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_LogosProgramBridge_0__LLMLang_LogosScalarDenotation_reify___boxed(lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_LogosProgramBridge_0__LLMLang_LogosScalarDenotation_reify(lean_object* v_rename_1_, uint8_t v_x_2_, lean_object* v_x_3_){
_start:
{
if (v_x_2_ == 0)
{
switch(lean_obj_tag(v_x_3_))
{
case 0:
{
lean_object* v_a_4_; lean_object* v___x_6_; uint8_t v_isShared_7_; uint8_t v_isSharedCheck_11_; 
lean_dec_ref(v_rename_1_);
v_a_4_ = lean_ctor_get(v_x_3_, 0);
v_isSharedCheck_11_ = !lean_is_exclusive(v_x_3_);
if (v_isSharedCheck_11_ == 0)
{
v___x_6_ = v_x_3_;
v_isShared_7_ = v_isSharedCheck_11_;
goto v_resetjp_5_;
}
else
{
lean_inc(v_a_4_);
lean_dec(v_x_3_);
v___x_6_ = lean_box(0);
v_isShared_7_ = v_isSharedCheck_11_;
goto v_resetjp_5_;
}
v_resetjp_5_:
{
lean_object* v___x_9_; 
if (v_isShared_7_ == 0)
{
v___x_9_ = v___x_6_;
goto v_reusejp_8_;
}
else
{
lean_object* v_reuseFailAlloc_10_; 
v_reuseFailAlloc_10_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v_reuseFailAlloc_10_, 0, v_a_4_);
v___x_9_ = v_reuseFailAlloc_10_;
goto v_reusejp_8_;
}
v_reusejp_8_:
{
return v___x_9_;
}
}
}
case 2:
{
lean_object* v_a_12_; lean_object* v___x_14_; uint8_t v_isShared_15_; uint8_t v_isSharedCheck_20_; 
v_a_12_ = lean_ctor_get(v_x_3_, 0);
v_isSharedCheck_20_ = !lean_is_exclusive(v_x_3_);
if (v_isSharedCheck_20_ == 0)
{
v___x_14_ = v_x_3_;
v_isShared_15_ = v_isSharedCheck_20_;
goto v_resetjp_13_;
}
else
{
lean_inc(v_a_12_);
lean_dec(v_x_3_);
v___x_14_ = lean_box(0);
v_isShared_15_ = v_isSharedCheck_20_;
goto v_resetjp_13_;
}
v_resetjp_13_:
{
lean_object* v___x_16_; lean_object* v___x_18_; 
v___x_16_ = lean_apply_1(v_rename_1_, v_a_12_);
if (v_isShared_15_ == 0)
{
lean_ctor_set(v___x_14_, 0, v___x_16_);
v___x_18_ = v___x_14_;
goto v_reusejp_17_;
}
else
{
lean_object* v_reuseFailAlloc_19_; 
v_reuseFailAlloc_19_ = lean_alloc_ctor(2, 1, 0);
lean_ctor_set(v_reuseFailAlloc_19_, 0, v___x_16_);
v___x_18_ = v_reuseFailAlloc_19_;
goto v_reusejp_17_;
}
v_reusejp_17_:
{
return v___x_18_;
}
}
}
case 4:
{
lean_object* v_a_21_; lean_object* v___x_23_; uint8_t v_isShared_24_; uint8_t v_isSharedCheck_29_; 
v_a_21_ = lean_ctor_get(v_x_3_, 0);
v_isSharedCheck_29_ = !lean_is_exclusive(v_x_3_);
if (v_isSharedCheck_29_ == 0)
{
v___x_23_ = v_x_3_;
v_isShared_24_ = v_isSharedCheck_29_;
goto v_resetjp_22_;
}
else
{
lean_inc(v_a_21_);
lean_dec(v_x_3_);
v___x_23_ = lean_box(0);
v_isShared_24_ = v_isSharedCheck_29_;
goto v_resetjp_22_;
}
v_resetjp_22_:
{
lean_object* v___x_25_; lean_object* v___x_27_; 
v___x_25_ = lp_llmlangLogosBinding___private_LogosProgramBridge_0__LLMLang_LogosScalarDenotation_reify(v_rename_1_, v_x_2_, v_a_21_);
if (v_isShared_24_ == 0)
{
lean_ctor_set(v___x_23_, 0, v___x_25_);
v___x_27_ = v___x_23_;
goto v_reusejp_26_;
}
else
{
lean_object* v_reuseFailAlloc_28_; 
v_reuseFailAlloc_28_ = lean_alloc_ctor(4, 1, 0);
lean_ctor_set(v_reuseFailAlloc_28_, 0, v___x_25_);
v___x_27_ = v_reuseFailAlloc_28_;
goto v_reusejp_26_;
}
v_reusejp_26_:
{
return v___x_27_;
}
}
}
case 5:
{
lean_object* v_a_30_; lean_object* v_a_31_; lean_object* v___x_33_; uint8_t v_isShared_34_; uint8_t v_isSharedCheck_40_; 
v_a_30_ = lean_ctor_get(v_x_3_, 0);
v_a_31_ = lean_ctor_get(v_x_3_, 1);
v_isSharedCheck_40_ = !lean_is_exclusive(v_x_3_);
if (v_isSharedCheck_40_ == 0)
{
v___x_33_ = v_x_3_;
v_isShared_34_ = v_isSharedCheck_40_;
goto v_resetjp_32_;
}
else
{
lean_inc(v_a_31_);
lean_inc(v_a_30_);
lean_dec(v_x_3_);
v___x_33_ = lean_box(0);
v_isShared_34_ = v_isSharedCheck_40_;
goto v_resetjp_32_;
}
v_resetjp_32_:
{
lean_object* v___x_35_; lean_object* v___x_36_; lean_object* v___x_38_; 
lean_inc_ref(v_rename_1_);
v___x_35_ = lp_llmlangLogosBinding___private_LogosProgramBridge_0__LLMLang_LogosScalarDenotation_reify(v_rename_1_, v_x_2_, v_a_30_);
v___x_36_ = lp_llmlangLogosBinding___private_LogosProgramBridge_0__LLMLang_LogosScalarDenotation_reify(v_rename_1_, v_x_2_, v_a_31_);
if (v_isShared_34_ == 0)
{
lean_ctor_set(v___x_33_, 1, v___x_36_);
lean_ctor_set(v___x_33_, 0, v___x_35_);
v___x_38_ = v___x_33_;
goto v_reusejp_37_;
}
else
{
lean_object* v_reuseFailAlloc_39_; 
v_reuseFailAlloc_39_ = lean_alloc_ctor(5, 2, 0);
lean_ctor_set(v_reuseFailAlloc_39_, 0, v___x_35_);
lean_ctor_set(v_reuseFailAlloc_39_, 1, v___x_36_);
v___x_38_ = v_reuseFailAlloc_39_;
goto v_reusejp_37_;
}
v_reusejp_37_:
{
return v___x_38_;
}
}
}
case 6:
{
lean_object* v_a_41_; lean_object* v_a_42_; lean_object* v___x_44_; uint8_t v_isShared_45_; uint8_t v_isSharedCheck_51_; 
v_a_41_ = lean_ctor_get(v_x_3_, 0);
v_a_42_ = lean_ctor_get(v_x_3_, 1);
v_isSharedCheck_51_ = !lean_is_exclusive(v_x_3_);
if (v_isSharedCheck_51_ == 0)
{
v___x_44_ = v_x_3_;
v_isShared_45_ = v_isSharedCheck_51_;
goto v_resetjp_43_;
}
else
{
lean_inc(v_a_42_);
lean_inc(v_a_41_);
lean_dec(v_x_3_);
v___x_44_ = lean_box(0);
v_isShared_45_ = v_isSharedCheck_51_;
goto v_resetjp_43_;
}
v_resetjp_43_:
{
lean_object* v___x_46_; lean_object* v___x_47_; lean_object* v___x_49_; 
lean_inc_ref(v_rename_1_);
v___x_46_ = lp_llmlangLogosBinding___private_LogosProgramBridge_0__LLMLang_LogosScalarDenotation_reify(v_rename_1_, v_x_2_, v_a_41_);
v___x_47_ = lp_llmlangLogosBinding___private_LogosProgramBridge_0__LLMLang_LogosScalarDenotation_reify(v_rename_1_, v_x_2_, v_a_42_);
if (v_isShared_45_ == 0)
{
lean_ctor_set(v___x_44_, 1, v___x_47_);
lean_ctor_set(v___x_44_, 0, v___x_46_);
v___x_49_ = v___x_44_;
goto v_reusejp_48_;
}
else
{
lean_object* v_reuseFailAlloc_50_; 
v_reuseFailAlloc_50_ = lean_alloc_ctor(6, 2, 0);
lean_ctor_set(v_reuseFailAlloc_50_, 0, v___x_46_);
lean_ctor_set(v_reuseFailAlloc_50_, 1, v___x_47_);
v___x_49_ = v_reuseFailAlloc_50_;
goto v_reusejp_48_;
}
v_reusejp_48_:
{
return v___x_49_;
}
}
}
case 7:
{
lean_object* v_a_52_; lean_object* v_a_53_; lean_object* v___x_55_; uint8_t v_isShared_56_; uint8_t v_isSharedCheck_61_; 
v_a_52_ = lean_ctor_get(v_x_3_, 0);
v_a_53_ = lean_ctor_get(v_x_3_, 1);
v_isSharedCheck_61_ = !lean_is_exclusive(v_x_3_);
if (v_isSharedCheck_61_ == 0)
{
v___x_55_ = v_x_3_;
v_isShared_56_ = v_isSharedCheck_61_;
goto v_resetjp_54_;
}
else
{
lean_inc(v_a_53_);
lean_inc(v_a_52_);
lean_dec(v_x_3_);
v___x_55_ = lean_box(0);
v_isShared_56_ = v_isSharedCheck_61_;
goto v_resetjp_54_;
}
v_resetjp_54_:
{
lean_object* v___x_57_; lean_object* v___x_59_; 
v___x_57_ = lp_llmlangLogosBinding___private_LogosProgramBridge_0__LLMLang_LogosScalarDenotation_reify(v_rename_1_, v_x_2_, v_a_53_);
if (v_isShared_56_ == 0)
{
lean_ctor_set(v___x_55_, 1, v___x_57_);
v___x_59_ = v___x_55_;
goto v_reusejp_58_;
}
else
{
lean_object* v_reuseFailAlloc_60_; 
v_reuseFailAlloc_60_ = lean_alloc_ctor(7, 2, 0);
lean_ctor_set(v_reuseFailAlloc_60_, 0, v_a_52_);
lean_ctor_set(v_reuseFailAlloc_60_, 1, v___x_57_);
v___x_59_ = v_reuseFailAlloc_60_;
goto v_reusejp_58_;
}
v_reusejp_58_:
{
return v___x_59_;
}
}
}
default: 
{
lean_object* v_a_62_; lean_object* v_a_63_; lean_object* v_a_64_; lean_object* v___x_66_; uint8_t v_isShared_67_; uint8_t v_isSharedCheck_75_; 
v_a_62_ = lean_ctor_get(v_x_3_, 0);
v_a_63_ = lean_ctor_get(v_x_3_, 1);
v_a_64_ = lean_ctor_get(v_x_3_, 2);
v_isSharedCheck_75_ = !lean_is_exclusive(v_x_3_);
if (v_isSharedCheck_75_ == 0)
{
v___x_66_ = v_x_3_;
v_isShared_67_ = v_isSharedCheck_75_;
goto v_resetjp_65_;
}
else
{
lean_inc(v_a_64_);
lean_inc(v_a_63_);
lean_inc(v_a_62_);
lean_dec(v_x_3_);
v___x_66_ = lean_box(0);
v_isShared_67_ = v_isSharedCheck_75_;
goto v_resetjp_65_;
}
v_resetjp_65_:
{
uint8_t v___x_68_; lean_object* v___x_69_; lean_object* v___x_70_; lean_object* v___x_71_; lean_object* v___x_73_; 
v___x_68_ = 1;
lean_inc_ref_n(v_rename_1_, 2);
v___x_69_ = lp_llmlangLogosBinding___private_LogosProgramBridge_0__LLMLang_LogosScalarDenotation_reify(v_rename_1_, v___x_68_, v_a_62_);
v___x_70_ = lp_llmlangLogosBinding___private_LogosProgramBridge_0__LLMLang_LogosScalarDenotation_reify(v_rename_1_, v_x_2_, v_a_63_);
v___x_71_ = lp_llmlangLogosBinding___private_LogosProgramBridge_0__LLMLang_LogosScalarDenotation_reify(v_rename_1_, v_x_2_, v_a_64_);
if (v_isShared_67_ == 0)
{
lean_ctor_set(v___x_66_, 2, v___x_71_);
lean_ctor_set(v___x_66_, 1, v___x_70_);
lean_ctor_set(v___x_66_, 0, v___x_69_);
v___x_73_ = v___x_66_;
goto v_reusejp_72_;
}
else
{
lean_object* v_reuseFailAlloc_74_; 
v_reuseFailAlloc_74_ = lean_alloc_ctor(15, 3, 0);
lean_ctor_set(v_reuseFailAlloc_74_, 0, v___x_69_);
lean_ctor_set(v_reuseFailAlloc_74_, 1, v___x_70_);
lean_ctor_set(v_reuseFailAlloc_74_, 2, v___x_71_);
v___x_73_ = v_reuseFailAlloc_74_;
goto v_reusejp_72_;
}
v_reusejp_72_:
{
return v___x_73_;
}
}
}
}
}
else
{
switch(lean_obj_tag(v_x_3_))
{
case 1:
{
uint8_t v_a_76_; lean_object* v___x_78_; uint8_t v_isShared_79_; uint8_t v_isSharedCheck_83_; 
lean_dec_ref(v_rename_1_);
v_a_76_ = lean_ctor_get_uint8(v_x_3_, 0);
v_isSharedCheck_83_ = !lean_is_exclusive(v_x_3_);
if (v_isSharedCheck_83_ == 0)
{
v___x_78_ = v_x_3_;
v_isShared_79_ = v_isSharedCheck_83_;
goto v_resetjp_77_;
}
else
{
lean_dec(v_x_3_);
v___x_78_ = lean_box(0);
v_isShared_79_ = v_isSharedCheck_83_;
goto v_resetjp_77_;
}
v_resetjp_77_:
{
lean_object* v___x_81_; 
if (v_isShared_79_ == 0)
{
v___x_81_ = v___x_78_;
goto v_reusejp_80_;
}
else
{
lean_object* v_reuseFailAlloc_82_; 
v_reuseFailAlloc_82_ = lean_alloc_ctor(1, 0, 1);
lean_ctor_set_uint8(v_reuseFailAlloc_82_, 0, v_a_76_);
v___x_81_ = v_reuseFailAlloc_82_;
goto v_reusejp_80_;
}
v_reusejp_80_:
{
return v___x_81_;
}
}
}
case 3:
{
lean_object* v_a_84_; lean_object* v___x_86_; uint8_t v_isShared_87_; uint8_t v_isSharedCheck_92_; 
v_a_84_ = lean_ctor_get(v_x_3_, 0);
v_isSharedCheck_92_ = !lean_is_exclusive(v_x_3_);
if (v_isSharedCheck_92_ == 0)
{
v___x_86_ = v_x_3_;
v_isShared_87_ = v_isSharedCheck_92_;
goto v_resetjp_85_;
}
else
{
lean_inc(v_a_84_);
lean_dec(v_x_3_);
v___x_86_ = lean_box(0);
v_isShared_87_ = v_isSharedCheck_92_;
goto v_resetjp_85_;
}
v_resetjp_85_:
{
lean_object* v___x_88_; lean_object* v___x_90_; 
v___x_88_ = lean_apply_1(v_rename_1_, v_a_84_);
if (v_isShared_87_ == 0)
{
lean_ctor_set(v___x_86_, 0, v___x_88_);
v___x_90_ = v___x_86_;
goto v_reusejp_89_;
}
else
{
lean_object* v_reuseFailAlloc_91_; 
v_reuseFailAlloc_91_ = lean_alloc_ctor(3, 1, 0);
lean_ctor_set(v_reuseFailAlloc_91_, 0, v___x_88_);
v___x_90_ = v_reuseFailAlloc_91_;
goto v_reusejp_89_;
}
v_reusejp_89_:
{
return v___x_90_;
}
}
}
case 8:
{
lean_object* v_a_93_; lean_object* v___x_95_; uint8_t v_isShared_96_; uint8_t v_isSharedCheck_101_; 
v_a_93_ = lean_ctor_get(v_x_3_, 0);
v_isSharedCheck_101_ = !lean_is_exclusive(v_x_3_);
if (v_isSharedCheck_101_ == 0)
{
v___x_95_ = v_x_3_;
v_isShared_96_ = v_isSharedCheck_101_;
goto v_resetjp_94_;
}
else
{
lean_inc(v_a_93_);
lean_dec(v_x_3_);
v___x_95_ = lean_box(0);
v_isShared_96_ = v_isSharedCheck_101_;
goto v_resetjp_94_;
}
v_resetjp_94_:
{
lean_object* v___x_97_; lean_object* v___x_99_; 
v___x_97_ = lp_llmlangLogosBinding___private_LogosProgramBridge_0__LLMLang_LogosScalarDenotation_reify(v_rename_1_, v_x_2_, v_a_93_);
if (v_isShared_96_ == 0)
{
lean_ctor_set(v___x_95_, 0, v___x_97_);
v___x_99_ = v___x_95_;
goto v_reusejp_98_;
}
else
{
lean_object* v_reuseFailAlloc_100_; 
v_reuseFailAlloc_100_ = lean_alloc_ctor(8, 1, 0);
lean_ctor_set(v_reuseFailAlloc_100_, 0, v___x_97_);
v___x_99_ = v_reuseFailAlloc_100_;
goto v_reusejp_98_;
}
v_reusejp_98_:
{
return v___x_99_;
}
}
}
case 9:
{
lean_object* v_a_102_; lean_object* v_a_103_; lean_object* v___x_105_; uint8_t v_isShared_106_; uint8_t v_isSharedCheck_113_; 
v_a_102_ = lean_ctor_get(v_x_3_, 0);
v_a_103_ = lean_ctor_get(v_x_3_, 1);
v_isSharedCheck_113_ = !lean_is_exclusive(v_x_3_);
if (v_isSharedCheck_113_ == 0)
{
v___x_105_ = v_x_3_;
v_isShared_106_ = v_isSharedCheck_113_;
goto v_resetjp_104_;
}
else
{
lean_inc(v_a_103_);
lean_inc(v_a_102_);
lean_dec(v_x_3_);
v___x_105_ = lean_box(0);
v_isShared_106_ = v_isSharedCheck_113_;
goto v_resetjp_104_;
}
v_resetjp_104_:
{
uint8_t v___x_107_; lean_object* v___x_108_; lean_object* v___x_109_; lean_object* v___x_111_; 
v___x_107_ = 0;
lean_inc_ref(v_rename_1_);
v___x_108_ = lp_llmlangLogosBinding___private_LogosProgramBridge_0__LLMLang_LogosScalarDenotation_reify(v_rename_1_, v___x_107_, v_a_102_);
v___x_109_ = lp_llmlangLogosBinding___private_LogosProgramBridge_0__LLMLang_LogosScalarDenotation_reify(v_rename_1_, v___x_107_, v_a_103_);
if (v_isShared_106_ == 0)
{
lean_ctor_set(v___x_105_, 1, v___x_109_);
lean_ctor_set(v___x_105_, 0, v___x_108_);
v___x_111_ = v___x_105_;
goto v_reusejp_110_;
}
else
{
lean_object* v_reuseFailAlloc_112_; 
v_reuseFailAlloc_112_ = lean_alloc_ctor(9, 2, 0);
lean_ctor_set(v_reuseFailAlloc_112_, 0, v___x_108_);
lean_ctor_set(v_reuseFailAlloc_112_, 1, v___x_109_);
v___x_111_ = v_reuseFailAlloc_112_;
goto v_reusejp_110_;
}
v_reusejp_110_:
{
return v___x_111_;
}
}
}
case 10:
{
lean_object* v_a_114_; lean_object* v_a_115_; lean_object* v___x_117_; uint8_t v_isShared_118_; uint8_t v_isSharedCheck_124_; 
v_a_114_ = lean_ctor_get(v_x_3_, 0);
v_a_115_ = lean_ctor_get(v_x_3_, 1);
v_isSharedCheck_124_ = !lean_is_exclusive(v_x_3_);
if (v_isSharedCheck_124_ == 0)
{
v___x_117_ = v_x_3_;
v_isShared_118_ = v_isSharedCheck_124_;
goto v_resetjp_116_;
}
else
{
lean_inc(v_a_115_);
lean_inc(v_a_114_);
lean_dec(v_x_3_);
v___x_117_ = lean_box(0);
v_isShared_118_ = v_isSharedCheck_124_;
goto v_resetjp_116_;
}
v_resetjp_116_:
{
lean_object* v___x_119_; lean_object* v___x_120_; lean_object* v___x_122_; 
lean_inc_ref(v_rename_1_);
v___x_119_ = lp_llmlangLogosBinding___private_LogosProgramBridge_0__LLMLang_LogosScalarDenotation_reify(v_rename_1_, v_x_2_, v_a_114_);
v___x_120_ = lp_llmlangLogosBinding___private_LogosProgramBridge_0__LLMLang_LogosScalarDenotation_reify(v_rename_1_, v_x_2_, v_a_115_);
if (v_isShared_118_ == 0)
{
lean_ctor_set(v___x_117_, 1, v___x_120_);
lean_ctor_set(v___x_117_, 0, v___x_119_);
v___x_122_ = v___x_117_;
goto v_reusejp_121_;
}
else
{
lean_object* v_reuseFailAlloc_123_; 
v_reuseFailAlloc_123_ = lean_alloc_ctor(10, 2, 0);
lean_ctor_set(v_reuseFailAlloc_123_, 0, v___x_119_);
lean_ctor_set(v_reuseFailAlloc_123_, 1, v___x_120_);
v___x_122_ = v_reuseFailAlloc_123_;
goto v_reusejp_121_;
}
v_reusejp_121_:
{
return v___x_122_;
}
}
}
case 11:
{
lean_object* v_a_125_; lean_object* v_a_126_; lean_object* v___x_128_; uint8_t v_isShared_129_; uint8_t v_isSharedCheck_136_; 
v_a_125_ = lean_ctor_get(v_x_3_, 0);
v_a_126_ = lean_ctor_get(v_x_3_, 1);
v_isSharedCheck_136_ = !lean_is_exclusive(v_x_3_);
if (v_isSharedCheck_136_ == 0)
{
v___x_128_ = v_x_3_;
v_isShared_129_ = v_isSharedCheck_136_;
goto v_resetjp_127_;
}
else
{
lean_inc(v_a_126_);
lean_inc(v_a_125_);
lean_dec(v_x_3_);
v___x_128_ = lean_box(0);
v_isShared_129_ = v_isSharedCheck_136_;
goto v_resetjp_127_;
}
v_resetjp_127_:
{
uint8_t v___x_130_; lean_object* v___x_131_; lean_object* v___x_132_; lean_object* v___x_134_; 
v___x_130_ = 0;
lean_inc_ref(v_rename_1_);
v___x_131_ = lp_llmlangLogosBinding___private_LogosProgramBridge_0__LLMLang_LogosScalarDenotation_reify(v_rename_1_, v___x_130_, v_a_125_);
v___x_132_ = lp_llmlangLogosBinding___private_LogosProgramBridge_0__LLMLang_LogosScalarDenotation_reify(v_rename_1_, v___x_130_, v_a_126_);
if (v_isShared_129_ == 0)
{
lean_ctor_set(v___x_128_, 1, v___x_132_);
lean_ctor_set(v___x_128_, 0, v___x_131_);
v___x_134_ = v___x_128_;
goto v_reusejp_133_;
}
else
{
lean_object* v_reuseFailAlloc_135_; 
v_reuseFailAlloc_135_ = lean_alloc_ctor(11, 2, 0);
lean_ctor_set(v_reuseFailAlloc_135_, 0, v___x_131_);
lean_ctor_set(v_reuseFailAlloc_135_, 1, v___x_132_);
v___x_134_ = v_reuseFailAlloc_135_;
goto v_reusejp_133_;
}
v_reusejp_133_:
{
return v___x_134_;
}
}
}
case 12:
{
lean_object* v_a_137_; lean_object* v_a_138_; lean_object* v___x_140_; uint8_t v_isShared_141_; uint8_t v_isSharedCheck_148_; 
v_a_137_ = lean_ctor_get(v_x_3_, 0);
v_a_138_ = lean_ctor_get(v_x_3_, 1);
v_isSharedCheck_148_ = !lean_is_exclusive(v_x_3_);
if (v_isSharedCheck_148_ == 0)
{
v___x_140_ = v_x_3_;
v_isShared_141_ = v_isSharedCheck_148_;
goto v_resetjp_139_;
}
else
{
lean_inc(v_a_138_);
lean_inc(v_a_137_);
lean_dec(v_x_3_);
v___x_140_ = lean_box(0);
v_isShared_141_ = v_isSharedCheck_148_;
goto v_resetjp_139_;
}
v_resetjp_139_:
{
uint8_t v___x_142_; lean_object* v___x_143_; lean_object* v___x_144_; lean_object* v___x_146_; 
v___x_142_ = 0;
lean_inc_ref(v_rename_1_);
v___x_143_ = lp_llmlangLogosBinding___private_LogosProgramBridge_0__LLMLang_LogosScalarDenotation_reify(v_rename_1_, v___x_142_, v_a_137_);
v___x_144_ = lp_llmlangLogosBinding___private_LogosProgramBridge_0__LLMLang_LogosScalarDenotation_reify(v_rename_1_, v___x_142_, v_a_138_);
if (v_isShared_141_ == 0)
{
lean_ctor_set(v___x_140_, 1, v___x_144_);
lean_ctor_set(v___x_140_, 0, v___x_143_);
v___x_146_ = v___x_140_;
goto v_reusejp_145_;
}
else
{
lean_object* v_reuseFailAlloc_147_; 
v_reuseFailAlloc_147_ = lean_alloc_ctor(12, 2, 0);
lean_ctor_set(v_reuseFailAlloc_147_, 0, v___x_143_);
lean_ctor_set(v_reuseFailAlloc_147_, 1, v___x_144_);
v___x_146_ = v_reuseFailAlloc_147_;
goto v_reusejp_145_;
}
v_reusejp_145_:
{
return v___x_146_;
}
}
}
case 13:
{
lean_object* v_a_149_; lean_object* v_a_150_; lean_object* v___x_152_; uint8_t v_isShared_153_; uint8_t v_isSharedCheck_159_; 
v_a_149_ = lean_ctor_get(v_x_3_, 0);
v_a_150_ = lean_ctor_get(v_x_3_, 1);
v_isSharedCheck_159_ = !lean_is_exclusive(v_x_3_);
if (v_isSharedCheck_159_ == 0)
{
v___x_152_ = v_x_3_;
v_isShared_153_ = v_isSharedCheck_159_;
goto v_resetjp_151_;
}
else
{
lean_inc(v_a_150_);
lean_inc(v_a_149_);
lean_dec(v_x_3_);
v___x_152_ = lean_box(0);
v_isShared_153_ = v_isSharedCheck_159_;
goto v_resetjp_151_;
}
v_resetjp_151_:
{
lean_object* v___x_154_; lean_object* v___x_155_; lean_object* v___x_157_; 
lean_inc_ref(v_rename_1_);
v___x_154_ = lp_llmlangLogosBinding___private_LogosProgramBridge_0__LLMLang_LogosScalarDenotation_reify(v_rename_1_, v_x_2_, v_a_149_);
v___x_155_ = lp_llmlangLogosBinding___private_LogosProgramBridge_0__LLMLang_LogosScalarDenotation_reify(v_rename_1_, v_x_2_, v_a_150_);
if (v_isShared_153_ == 0)
{
lean_ctor_set(v___x_152_, 1, v___x_155_);
lean_ctor_set(v___x_152_, 0, v___x_154_);
v___x_157_ = v___x_152_;
goto v_reusejp_156_;
}
else
{
lean_object* v_reuseFailAlloc_158_; 
v_reuseFailAlloc_158_ = lean_alloc_ctor(13, 2, 0);
lean_ctor_set(v_reuseFailAlloc_158_, 0, v___x_154_);
lean_ctor_set(v_reuseFailAlloc_158_, 1, v___x_155_);
v___x_157_ = v_reuseFailAlloc_158_;
goto v_reusejp_156_;
}
v_reusejp_156_:
{
return v___x_157_;
}
}
}
case 14:
{
lean_object* v_a_160_; lean_object* v_a_161_; lean_object* v___x_163_; uint8_t v_isShared_164_; uint8_t v_isSharedCheck_170_; 
v_a_160_ = lean_ctor_get(v_x_3_, 0);
v_a_161_ = lean_ctor_get(v_x_3_, 1);
v_isSharedCheck_170_ = !lean_is_exclusive(v_x_3_);
if (v_isSharedCheck_170_ == 0)
{
v___x_163_ = v_x_3_;
v_isShared_164_ = v_isSharedCheck_170_;
goto v_resetjp_162_;
}
else
{
lean_inc(v_a_161_);
lean_inc(v_a_160_);
lean_dec(v_x_3_);
v___x_163_ = lean_box(0);
v_isShared_164_ = v_isSharedCheck_170_;
goto v_resetjp_162_;
}
v_resetjp_162_:
{
lean_object* v___x_165_; lean_object* v___x_166_; lean_object* v___x_168_; 
lean_inc_ref(v_rename_1_);
v___x_165_ = lp_llmlangLogosBinding___private_LogosProgramBridge_0__LLMLang_LogosScalarDenotation_reify(v_rename_1_, v_x_2_, v_a_160_);
v___x_166_ = lp_llmlangLogosBinding___private_LogosProgramBridge_0__LLMLang_LogosScalarDenotation_reify(v_rename_1_, v_x_2_, v_a_161_);
if (v_isShared_164_ == 0)
{
lean_ctor_set(v___x_163_, 1, v___x_166_);
lean_ctor_set(v___x_163_, 0, v___x_165_);
v___x_168_ = v___x_163_;
goto v_reusejp_167_;
}
else
{
lean_object* v_reuseFailAlloc_169_; 
v_reuseFailAlloc_169_ = lean_alloc_ctor(14, 2, 0);
lean_ctor_set(v_reuseFailAlloc_169_, 0, v___x_165_);
lean_ctor_set(v_reuseFailAlloc_169_, 1, v___x_166_);
v___x_168_ = v_reuseFailAlloc_169_;
goto v_reusejp_167_;
}
v_reusejp_167_:
{
return v___x_168_;
}
}
}
default: 
{
lean_object* v_a_171_; lean_object* v_a_172_; lean_object* v_a_173_; lean_object* v___x_175_; uint8_t v_isShared_176_; uint8_t v_isSharedCheck_183_; 
v_a_171_ = lean_ctor_get(v_x_3_, 0);
v_a_172_ = lean_ctor_get(v_x_3_, 1);
v_a_173_ = lean_ctor_get(v_x_3_, 2);
v_isSharedCheck_183_ = !lean_is_exclusive(v_x_3_);
if (v_isSharedCheck_183_ == 0)
{
v___x_175_ = v_x_3_;
v_isShared_176_ = v_isSharedCheck_183_;
goto v_resetjp_174_;
}
else
{
lean_inc(v_a_173_);
lean_inc(v_a_172_);
lean_inc(v_a_171_);
lean_dec(v_x_3_);
v___x_175_ = lean_box(0);
v_isShared_176_ = v_isSharedCheck_183_;
goto v_resetjp_174_;
}
v_resetjp_174_:
{
lean_object* v___x_177_; lean_object* v___x_178_; lean_object* v___x_179_; lean_object* v___x_181_; 
lean_inc_ref_n(v_rename_1_, 2);
v___x_177_ = lp_llmlangLogosBinding___private_LogosProgramBridge_0__LLMLang_LogosScalarDenotation_reify(v_rename_1_, v_x_2_, v_a_171_);
v___x_178_ = lp_llmlangLogosBinding___private_LogosProgramBridge_0__LLMLang_LogosScalarDenotation_reify(v_rename_1_, v_x_2_, v_a_172_);
v___x_179_ = lp_llmlangLogosBinding___private_LogosProgramBridge_0__LLMLang_LogosScalarDenotation_reify(v_rename_1_, v_x_2_, v_a_173_);
if (v_isShared_176_ == 0)
{
lean_ctor_set(v___x_175_, 2, v___x_179_);
lean_ctor_set(v___x_175_, 1, v___x_178_);
lean_ctor_set(v___x_175_, 0, v___x_177_);
v___x_181_ = v___x_175_;
goto v_reusejp_180_;
}
else
{
lean_object* v_reuseFailAlloc_182_; 
v_reuseFailAlloc_182_ = lean_alloc_ctor(16, 3, 0);
lean_ctor_set(v_reuseFailAlloc_182_, 0, v___x_177_);
lean_ctor_set(v_reuseFailAlloc_182_, 1, v___x_178_);
lean_ctor_set(v_reuseFailAlloc_182_, 2, v___x_179_);
v___x_181_ = v_reuseFailAlloc_182_;
goto v_reusejp_180_;
}
v_reusejp_180_:
{
return v___x_181_;
}
}
}
}
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_LogosProgramBridge_0__LLMLang_LogosScalarDenotation_reify___boxed(lean_object* v_rename_184_, lean_object* v_x_185_, lean_object* v_x_186_){
_start:
{
uint8_t v_x_419__boxed_187_; lean_object* v_res_188_; 
v_x_419__boxed_187_ = lean_unbox(v_x_185_);
v_res_188_ = lp_llmlangLogosBinding___private_LogosProgramBridge_0__LLMLang_LogosScalarDenotation_reify(v_rename_184_, v_x_419__boxed_187_, v_x_186_);
return v_res_188_;
}
}
lean_object* initialize_Init(uint8_t builtin);
lean_object* initialize_Init(uint8_t builtin);
lean_object* initialize_llmlangLogosBinding_LogosRenderedSorts(uint8_t builtin);
lean_object* initialize_llmlangLogosBinding_LogosValuationBinding(uint8_t builtin);
lean_object* initialize_llmlangLogosBinding_SourceQueryEnvelope(uint8_t builtin);
void lean_initialize();
static bool _G_initialized = false;
LEAN_EXPORT lean_object* initialize_llmlangLogosBinding_LogosProgramBridge(uint8_t builtin) {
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
res = initialize_llmlangLogosBinding_LogosRenderedSorts(builtin);
if (lean_io_result_is_error(res)) return res;
lean_dec_ref(res);
res = initialize_llmlangLogosBinding_LogosValuationBinding(builtin);
if (lean_io_result_is_error(res)) return res;
lean_dec_ref(res);
res = initialize_llmlangLogosBinding_SourceQueryEnvelope(builtin);
if (lean_io_result_is_error(res)) return res;
lean_dec_ref(res);
return lean_io_result_mk_ok(lean_box(0));
}
#ifdef __cplusplus
}
#endif
