// Lean compiler output
// Module: QuerySymbolRenaming
// Imports: public import Init public meta import Init public import LogosQueryAdapter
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
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_QuerySymbolRenaming_rename___redArg(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_QuerySymbolRenaming_renameList(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_QuerySymbolRenaming_rename(lean_object*, uint8_t, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_QuerySymbolRenaming_rename___boxed(lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_QuerySymbolRenaming_pullback(lean_object*, lean_object*, lean_object*, uint8_t);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_QuerySymbolRenaming_pullback___boxed(lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_QuerySymbolRenaming_rename___redArg(lean_object* v_f_1_, lean_object* v_x_2_){
_start:
{
switch(lean_obj_tag(v_x_2_))
{
case 2:
{
lean_object* v_a_3_; lean_object* v___x_5_; uint8_t v_isShared_6_; uint8_t v_isSharedCheck_11_; 
v_a_3_ = lean_ctor_get(v_x_2_, 0);
v_isSharedCheck_11_ = !lean_is_exclusive(v_x_2_);
if (v_isSharedCheck_11_ == 0)
{
v___x_5_ = v_x_2_;
v_isShared_6_ = v_isSharedCheck_11_;
goto v_resetjp_4_;
}
else
{
lean_inc(v_a_3_);
lean_dec(v_x_2_);
v___x_5_ = lean_box(0);
v_isShared_6_ = v_isSharedCheck_11_;
goto v_resetjp_4_;
}
v_resetjp_4_:
{
lean_object* v___x_7_; lean_object* v___x_9_; 
v___x_7_ = lean_apply_1(v_f_1_, v_a_3_);
if (v_isShared_6_ == 0)
{
lean_ctor_set(v___x_5_, 0, v___x_7_);
v___x_9_ = v___x_5_;
goto v_reusejp_8_;
}
else
{
lean_object* v_reuseFailAlloc_10_; 
v_reuseFailAlloc_10_ = lean_alloc_ctor(2, 1, 0);
lean_ctor_set(v_reuseFailAlloc_10_, 0, v___x_7_);
v___x_9_ = v_reuseFailAlloc_10_;
goto v_reusejp_8_;
}
v_reusejp_8_:
{
return v___x_9_;
}
}
}
case 3:
{
lean_object* v_a_12_; lean_object* v___x_14_; uint8_t v_isShared_15_; uint8_t v_isSharedCheck_20_; 
v_a_12_ = lean_ctor_get(v_x_2_, 0);
v_isSharedCheck_20_ = !lean_is_exclusive(v_x_2_);
if (v_isSharedCheck_20_ == 0)
{
v___x_14_ = v_x_2_;
v_isShared_15_ = v_isSharedCheck_20_;
goto v_resetjp_13_;
}
else
{
lean_inc(v_a_12_);
lean_dec(v_x_2_);
v___x_14_ = lean_box(0);
v_isShared_15_ = v_isSharedCheck_20_;
goto v_resetjp_13_;
}
v_resetjp_13_:
{
lean_object* v___x_16_; lean_object* v___x_18_; 
v___x_16_ = lean_apply_1(v_f_1_, v_a_12_);
if (v_isShared_15_ == 0)
{
lean_ctor_set(v___x_14_, 0, v___x_16_);
v___x_18_ = v___x_14_;
goto v_reusejp_17_;
}
else
{
lean_object* v_reuseFailAlloc_19_; 
v_reuseFailAlloc_19_ = lean_alloc_ctor(3, 1, 0);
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
v_a_21_ = lean_ctor_get(v_x_2_, 0);
v_isSharedCheck_29_ = !lean_is_exclusive(v_x_2_);
if (v_isSharedCheck_29_ == 0)
{
v___x_23_ = v_x_2_;
v_isShared_24_ = v_isSharedCheck_29_;
goto v_resetjp_22_;
}
else
{
lean_inc(v_a_21_);
lean_dec(v_x_2_);
v___x_23_ = lean_box(0);
v_isShared_24_ = v_isSharedCheck_29_;
goto v_resetjp_22_;
}
v_resetjp_22_:
{
lean_object* v___x_25_; lean_object* v___x_27_; 
v___x_25_ = lp_llmlangLogosBinding_LLMLang_QuerySymbolRenaming_rename___redArg(v_f_1_, v_a_21_);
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
lean_object* v_a_30_; lean_object* v___x_32_; uint8_t v_isShared_33_; uint8_t v_isSharedCheck_38_; 
v_a_30_ = lean_ctor_get(v_x_2_, 0);
v_isSharedCheck_38_ = !lean_is_exclusive(v_x_2_);
if (v_isSharedCheck_38_ == 0)
{
v___x_32_ = v_x_2_;
v_isShared_33_ = v_isSharedCheck_38_;
goto v_resetjp_31_;
}
else
{
lean_inc(v_a_30_);
lean_dec(v_x_2_);
v___x_32_ = lean_box(0);
v_isShared_33_ = v_isSharedCheck_38_;
goto v_resetjp_31_;
}
v_resetjp_31_:
{
lean_object* v___x_34_; lean_object* v___x_36_; 
v___x_34_ = lp_llmlangLogosBinding_LLMLang_QuerySymbolRenaming_rename___redArg(v_f_1_, v_a_30_);
if (v_isShared_33_ == 0)
{
lean_ctor_set(v___x_32_, 0, v___x_34_);
v___x_36_ = v___x_32_;
goto v_reusejp_35_;
}
else
{
lean_object* v_reuseFailAlloc_37_; 
v_reuseFailAlloc_37_ = lean_alloc_ctor(5, 1, 0);
lean_ctor_set(v_reuseFailAlloc_37_, 0, v___x_34_);
v___x_36_ = v_reuseFailAlloc_37_;
goto v_reusejp_35_;
}
v_reusejp_35_:
{
return v___x_36_;
}
}
}
case 6:
{
lean_object* v_a_39_; lean_object* v_a_40_; lean_object* v___x_42_; uint8_t v_isShared_43_; uint8_t v_isSharedCheck_49_; 
v_a_39_ = lean_ctor_get(v_x_2_, 0);
v_a_40_ = lean_ctor_get(v_x_2_, 1);
v_isSharedCheck_49_ = !lean_is_exclusive(v_x_2_);
if (v_isSharedCheck_49_ == 0)
{
v___x_42_ = v_x_2_;
v_isShared_43_ = v_isSharedCheck_49_;
goto v_resetjp_41_;
}
else
{
lean_inc(v_a_40_);
lean_inc(v_a_39_);
lean_dec(v_x_2_);
v___x_42_ = lean_box(0);
v_isShared_43_ = v_isSharedCheck_49_;
goto v_resetjp_41_;
}
v_resetjp_41_:
{
lean_object* v___x_44_; lean_object* v___x_45_; lean_object* v___x_47_; 
lean_inc_ref(v_f_1_);
v___x_44_ = lp_llmlangLogosBinding_LLMLang_QuerySymbolRenaming_rename___redArg(v_f_1_, v_a_39_);
v___x_45_ = lp_llmlangLogosBinding_LLMLang_QuerySymbolRenaming_rename___redArg(v_f_1_, v_a_40_);
if (v_isShared_43_ == 0)
{
lean_ctor_set(v___x_42_, 1, v___x_45_);
lean_ctor_set(v___x_42_, 0, v___x_44_);
v___x_47_ = v___x_42_;
goto v_reusejp_46_;
}
else
{
lean_object* v_reuseFailAlloc_48_; 
v_reuseFailAlloc_48_ = lean_alloc_ctor(6, 2, 0);
lean_ctor_set(v_reuseFailAlloc_48_, 0, v___x_44_);
lean_ctor_set(v_reuseFailAlloc_48_, 1, v___x_45_);
v___x_47_ = v_reuseFailAlloc_48_;
goto v_reusejp_46_;
}
v_reusejp_46_:
{
return v___x_47_;
}
}
}
case 7:
{
lean_object* v_a_50_; lean_object* v_a_51_; lean_object* v___x_53_; uint8_t v_isShared_54_; uint8_t v_isSharedCheck_60_; 
v_a_50_ = lean_ctor_get(v_x_2_, 0);
v_a_51_ = lean_ctor_get(v_x_2_, 1);
v_isSharedCheck_60_ = !lean_is_exclusive(v_x_2_);
if (v_isSharedCheck_60_ == 0)
{
v___x_53_ = v_x_2_;
v_isShared_54_ = v_isSharedCheck_60_;
goto v_resetjp_52_;
}
else
{
lean_inc(v_a_51_);
lean_inc(v_a_50_);
lean_dec(v_x_2_);
v___x_53_ = lean_box(0);
v_isShared_54_ = v_isSharedCheck_60_;
goto v_resetjp_52_;
}
v_resetjp_52_:
{
lean_object* v___x_55_; lean_object* v___x_56_; lean_object* v___x_58_; 
lean_inc_ref(v_f_1_);
v___x_55_ = lp_llmlangLogosBinding_LLMLang_QuerySymbolRenaming_rename___redArg(v_f_1_, v_a_50_);
v___x_56_ = lp_llmlangLogosBinding_LLMLang_QuerySymbolRenaming_rename___redArg(v_f_1_, v_a_51_);
if (v_isShared_54_ == 0)
{
lean_ctor_set(v___x_53_, 1, v___x_56_);
lean_ctor_set(v___x_53_, 0, v___x_55_);
v___x_58_ = v___x_53_;
goto v_reusejp_57_;
}
else
{
lean_object* v_reuseFailAlloc_59_; 
v_reuseFailAlloc_59_ = lean_alloc_ctor(7, 2, 0);
lean_ctor_set(v_reuseFailAlloc_59_, 0, v___x_55_);
lean_ctor_set(v_reuseFailAlloc_59_, 1, v___x_56_);
v___x_58_ = v_reuseFailAlloc_59_;
goto v_reusejp_57_;
}
v_reusejp_57_:
{
return v___x_58_;
}
}
}
case 8:
{
lean_object* v_a_61_; lean_object* v_a_62_; lean_object* v___x_64_; uint8_t v_isShared_65_; uint8_t v_isSharedCheck_71_; 
v_a_61_ = lean_ctor_get(v_x_2_, 0);
v_a_62_ = lean_ctor_get(v_x_2_, 1);
v_isSharedCheck_71_ = !lean_is_exclusive(v_x_2_);
if (v_isSharedCheck_71_ == 0)
{
v___x_64_ = v_x_2_;
v_isShared_65_ = v_isSharedCheck_71_;
goto v_resetjp_63_;
}
else
{
lean_inc(v_a_62_);
lean_inc(v_a_61_);
lean_dec(v_x_2_);
v___x_64_ = lean_box(0);
v_isShared_65_ = v_isSharedCheck_71_;
goto v_resetjp_63_;
}
v_resetjp_63_:
{
lean_object* v___x_66_; lean_object* v___x_67_; lean_object* v___x_69_; 
lean_inc_ref(v_f_1_);
v___x_66_ = lp_llmlangLogosBinding_LLMLang_QuerySymbolRenaming_rename___redArg(v_f_1_, v_a_61_);
v___x_67_ = lp_llmlangLogosBinding_LLMLang_QuerySymbolRenaming_rename___redArg(v_f_1_, v_a_62_);
if (v_isShared_65_ == 0)
{
lean_ctor_set(v___x_64_, 1, v___x_67_);
lean_ctor_set(v___x_64_, 0, v___x_66_);
v___x_69_ = v___x_64_;
goto v_reusejp_68_;
}
else
{
lean_object* v_reuseFailAlloc_70_; 
v_reuseFailAlloc_70_ = lean_alloc_ctor(8, 2, 0);
lean_ctor_set(v_reuseFailAlloc_70_, 0, v___x_66_);
lean_ctor_set(v_reuseFailAlloc_70_, 1, v___x_67_);
v___x_69_ = v_reuseFailAlloc_70_;
goto v_reusejp_68_;
}
v_reusejp_68_:
{
return v___x_69_;
}
}
}
case 9:
{
lean_object* v_a_72_; lean_object* v_a_73_; lean_object* v___x_75_; uint8_t v_isShared_76_; uint8_t v_isSharedCheck_82_; 
v_a_72_ = lean_ctor_get(v_x_2_, 0);
v_a_73_ = lean_ctor_get(v_x_2_, 1);
v_isSharedCheck_82_ = !lean_is_exclusive(v_x_2_);
if (v_isSharedCheck_82_ == 0)
{
v___x_75_ = v_x_2_;
v_isShared_76_ = v_isSharedCheck_82_;
goto v_resetjp_74_;
}
else
{
lean_inc(v_a_73_);
lean_inc(v_a_72_);
lean_dec(v_x_2_);
v___x_75_ = lean_box(0);
v_isShared_76_ = v_isSharedCheck_82_;
goto v_resetjp_74_;
}
v_resetjp_74_:
{
lean_object* v___x_77_; lean_object* v___x_78_; lean_object* v___x_80_; 
lean_inc_ref(v_f_1_);
v___x_77_ = lp_llmlangLogosBinding_LLMLang_QuerySymbolRenaming_rename___redArg(v_f_1_, v_a_72_);
v___x_78_ = lp_llmlangLogosBinding_LLMLang_QuerySymbolRenaming_rename___redArg(v_f_1_, v_a_73_);
if (v_isShared_76_ == 0)
{
lean_ctor_set(v___x_75_, 1, v___x_78_);
lean_ctor_set(v___x_75_, 0, v___x_77_);
v___x_80_ = v___x_75_;
goto v_reusejp_79_;
}
else
{
lean_object* v_reuseFailAlloc_81_; 
v_reuseFailAlloc_81_ = lean_alloc_ctor(9, 2, 0);
lean_ctor_set(v_reuseFailAlloc_81_, 0, v___x_77_);
lean_ctor_set(v_reuseFailAlloc_81_, 1, v___x_78_);
v___x_80_ = v_reuseFailAlloc_81_;
goto v_reusejp_79_;
}
v_reusejp_79_:
{
return v___x_80_;
}
}
}
case 10:
{
lean_object* v_a_83_; lean_object* v_a_84_; lean_object* v___x_86_; uint8_t v_isShared_87_; uint8_t v_isSharedCheck_93_; 
v_a_83_ = lean_ctor_get(v_x_2_, 0);
v_a_84_ = lean_ctor_get(v_x_2_, 1);
v_isSharedCheck_93_ = !lean_is_exclusive(v_x_2_);
if (v_isSharedCheck_93_ == 0)
{
v___x_86_ = v_x_2_;
v_isShared_87_ = v_isSharedCheck_93_;
goto v_resetjp_85_;
}
else
{
lean_inc(v_a_84_);
lean_inc(v_a_83_);
lean_dec(v_x_2_);
v___x_86_ = lean_box(0);
v_isShared_87_ = v_isSharedCheck_93_;
goto v_resetjp_85_;
}
v_resetjp_85_:
{
lean_object* v___x_88_; lean_object* v___x_89_; lean_object* v___x_91_; 
lean_inc_ref(v_f_1_);
v___x_88_ = lp_llmlangLogosBinding_LLMLang_QuerySymbolRenaming_rename___redArg(v_f_1_, v_a_83_);
v___x_89_ = lp_llmlangLogosBinding_LLMLang_QuerySymbolRenaming_rename___redArg(v_f_1_, v_a_84_);
if (v_isShared_87_ == 0)
{
lean_ctor_set(v___x_86_, 1, v___x_89_);
lean_ctor_set(v___x_86_, 0, v___x_88_);
v___x_91_ = v___x_86_;
goto v_reusejp_90_;
}
else
{
lean_object* v_reuseFailAlloc_92_; 
v_reuseFailAlloc_92_ = lean_alloc_ctor(10, 2, 0);
lean_ctor_set(v_reuseFailAlloc_92_, 0, v___x_88_);
lean_ctor_set(v_reuseFailAlloc_92_, 1, v___x_89_);
v___x_91_ = v_reuseFailAlloc_92_;
goto v_reusejp_90_;
}
v_reusejp_90_:
{
return v___x_91_;
}
}
}
case 11:
{
lean_object* v_a_94_; lean_object* v_a_95_; lean_object* v___x_97_; uint8_t v_isShared_98_; uint8_t v_isSharedCheck_104_; 
v_a_94_ = lean_ctor_get(v_x_2_, 0);
v_a_95_ = lean_ctor_get(v_x_2_, 1);
v_isSharedCheck_104_ = !lean_is_exclusive(v_x_2_);
if (v_isSharedCheck_104_ == 0)
{
v___x_97_ = v_x_2_;
v_isShared_98_ = v_isSharedCheck_104_;
goto v_resetjp_96_;
}
else
{
lean_inc(v_a_95_);
lean_inc(v_a_94_);
lean_dec(v_x_2_);
v___x_97_ = lean_box(0);
v_isShared_98_ = v_isSharedCheck_104_;
goto v_resetjp_96_;
}
v_resetjp_96_:
{
lean_object* v___x_99_; lean_object* v___x_100_; lean_object* v___x_102_; 
lean_inc_ref(v_f_1_);
v___x_99_ = lp_llmlangLogosBinding_LLMLang_QuerySymbolRenaming_rename___redArg(v_f_1_, v_a_94_);
v___x_100_ = lp_llmlangLogosBinding_LLMLang_QuerySymbolRenaming_rename___redArg(v_f_1_, v_a_95_);
if (v_isShared_98_ == 0)
{
lean_ctor_set(v___x_97_, 1, v___x_100_);
lean_ctor_set(v___x_97_, 0, v___x_99_);
v___x_102_ = v___x_97_;
goto v_reusejp_101_;
}
else
{
lean_object* v_reuseFailAlloc_103_; 
v_reuseFailAlloc_103_ = lean_alloc_ctor(11, 2, 0);
lean_ctor_set(v_reuseFailAlloc_103_, 0, v___x_99_);
lean_ctor_set(v_reuseFailAlloc_103_, 1, v___x_100_);
v___x_102_ = v_reuseFailAlloc_103_;
goto v_reusejp_101_;
}
v_reusejp_101_:
{
return v___x_102_;
}
}
}
case 12:
{
lean_object* v_a_105_; lean_object* v_a_106_; lean_object* v___x_108_; uint8_t v_isShared_109_; uint8_t v_isSharedCheck_115_; 
v_a_105_ = lean_ctor_get(v_x_2_, 0);
v_a_106_ = lean_ctor_get(v_x_2_, 1);
v_isSharedCheck_115_ = !lean_is_exclusive(v_x_2_);
if (v_isSharedCheck_115_ == 0)
{
v___x_108_ = v_x_2_;
v_isShared_109_ = v_isSharedCheck_115_;
goto v_resetjp_107_;
}
else
{
lean_inc(v_a_106_);
lean_inc(v_a_105_);
lean_dec(v_x_2_);
v___x_108_ = lean_box(0);
v_isShared_109_ = v_isSharedCheck_115_;
goto v_resetjp_107_;
}
v_resetjp_107_:
{
lean_object* v___x_110_; lean_object* v___x_111_; lean_object* v___x_113_; 
lean_inc_ref(v_f_1_);
v___x_110_ = lp_llmlangLogosBinding_LLMLang_QuerySymbolRenaming_rename___redArg(v_f_1_, v_a_105_);
v___x_111_ = lp_llmlangLogosBinding_LLMLang_QuerySymbolRenaming_rename___redArg(v_f_1_, v_a_106_);
if (v_isShared_109_ == 0)
{
lean_ctor_set(v___x_108_, 1, v___x_111_);
lean_ctor_set(v___x_108_, 0, v___x_110_);
v___x_113_ = v___x_108_;
goto v_reusejp_112_;
}
else
{
lean_object* v_reuseFailAlloc_114_; 
v_reuseFailAlloc_114_ = lean_alloc_ctor(12, 2, 0);
lean_ctor_set(v_reuseFailAlloc_114_, 0, v___x_110_);
lean_ctor_set(v_reuseFailAlloc_114_, 1, v___x_111_);
v___x_113_ = v_reuseFailAlloc_114_;
goto v_reusejp_112_;
}
v_reusejp_112_:
{
return v___x_113_;
}
}
}
case 13:
{
lean_object* v_a_116_; lean_object* v___x_118_; uint8_t v_isShared_119_; uint8_t v_isSharedCheck_124_; 
v_a_116_ = lean_ctor_get(v_x_2_, 0);
v_isSharedCheck_124_ = !lean_is_exclusive(v_x_2_);
if (v_isSharedCheck_124_ == 0)
{
v___x_118_ = v_x_2_;
v_isShared_119_ = v_isSharedCheck_124_;
goto v_resetjp_117_;
}
else
{
lean_inc(v_a_116_);
lean_dec(v_x_2_);
v___x_118_ = lean_box(0);
v_isShared_119_ = v_isSharedCheck_124_;
goto v_resetjp_117_;
}
v_resetjp_117_:
{
lean_object* v___x_120_; lean_object* v___x_122_; 
v___x_120_ = lp_llmlangLogosBinding_LLMLang_QuerySymbolRenaming_renameList(v_f_1_, v_a_116_);
if (v_isShared_119_ == 0)
{
lean_ctor_set(v___x_118_, 0, v___x_120_);
v___x_122_ = v___x_118_;
goto v_reusejp_121_;
}
else
{
lean_object* v_reuseFailAlloc_123_; 
v_reuseFailAlloc_123_ = lean_alloc_ctor(13, 1, 0);
lean_ctor_set(v_reuseFailAlloc_123_, 0, v___x_120_);
v___x_122_ = v_reuseFailAlloc_123_;
goto v_reusejp_121_;
}
v_reusejp_121_:
{
return v___x_122_;
}
}
}
case 14:
{
lean_object* v_a_125_; lean_object* v___x_127_; uint8_t v_isShared_128_; uint8_t v_isSharedCheck_133_; 
v_a_125_ = lean_ctor_get(v_x_2_, 0);
v_isSharedCheck_133_ = !lean_is_exclusive(v_x_2_);
if (v_isSharedCheck_133_ == 0)
{
v___x_127_ = v_x_2_;
v_isShared_128_ = v_isSharedCheck_133_;
goto v_resetjp_126_;
}
else
{
lean_inc(v_a_125_);
lean_dec(v_x_2_);
v___x_127_ = lean_box(0);
v_isShared_128_ = v_isSharedCheck_133_;
goto v_resetjp_126_;
}
v_resetjp_126_:
{
lean_object* v___x_129_; lean_object* v___x_131_; 
v___x_129_ = lp_llmlangLogosBinding_LLMLang_QuerySymbolRenaming_renameList(v_f_1_, v_a_125_);
if (v_isShared_128_ == 0)
{
lean_ctor_set(v___x_127_, 0, v___x_129_);
v___x_131_ = v___x_127_;
goto v_reusejp_130_;
}
else
{
lean_object* v_reuseFailAlloc_132_; 
v_reuseFailAlloc_132_ = lean_alloc_ctor(14, 1, 0);
lean_ctor_set(v_reuseFailAlloc_132_, 0, v___x_129_);
v___x_131_ = v_reuseFailAlloc_132_;
goto v_reusejp_130_;
}
v_reusejp_130_:
{
return v___x_131_;
}
}
}
case 15:
{
lean_object* v_a_134_; lean_object* v_a_135_; lean_object* v_a_136_; lean_object* v___x_138_; uint8_t v_isShared_139_; uint8_t v_isSharedCheck_146_; 
v_a_134_ = lean_ctor_get(v_x_2_, 0);
v_a_135_ = lean_ctor_get(v_x_2_, 1);
v_a_136_ = lean_ctor_get(v_x_2_, 2);
v_isSharedCheck_146_ = !lean_is_exclusive(v_x_2_);
if (v_isSharedCheck_146_ == 0)
{
v___x_138_ = v_x_2_;
v_isShared_139_ = v_isSharedCheck_146_;
goto v_resetjp_137_;
}
else
{
lean_inc(v_a_136_);
lean_inc(v_a_135_);
lean_inc(v_a_134_);
lean_dec(v_x_2_);
v___x_138_ = lean_box(0);
v_isShared_139_ = v_isSharedCheck_146_;
goto v_resetjp_137_;
}
v_resetjp_137_:
{
lean_object* v___x_140_; lean_object* v___x_141_; lean_object* v___x_142_; lean_object* v___x_144_; 
lean_inc_ref_n(v_f_1_, 2);
v___x_140_ = lp_llmlangLogosBinding_LLMLang_QuerySymbolRenaming_rename___redArg(v_f_1_, v_a_134_);
v___x_141_ = lp_llmlangLogosBinding_LLMLang_QuerySymbolRenaming_rename___redArg(v_f_1_, v_a_135_);
v___x_142_ = lp_llmlangLogosBinding_LLMLang_QuerySymbolRenaming_rename___redArg(v_f_1_, v_a_136_);
if (v_isShared_139_ == 0)
{
lean_ctor_set(v___x_138_, 2, v___x_142_);
lean_ctor_set(v___x_138_, 1, v___x_141_);
lean_ctor_set(v___x_138_, 0, v___x_140_);
v___x_144_ = v___x_138_;
goto v_reusejp_143_;
}
else
{
lean_object* v_reuseFailAlloc_145_; 
v_reuseFailAlloc_145_ = lean_alloc_ctor(15, 3, 0);
lean_ctor_set(v_reuseFailAlloc_145_, 0, v___x_140_);
lean_ctor_set(v_reuseFailAlloc_145_, 1, v___x_141_);
lean_ctor_set(v_reuseFailAlloc_145_, 2, v___x_142_);
v___x_144_ = v_reuseFailAlloc_145_;
goto v_reusejp_143_;
}
v_reusejp_143_:
{
return v___x_144_;
}
}
}
case 16:
{
lean_object* v_a_147_; lean_object* v_a_148_; lean_object* v_a_149_; lean_object* v___x_151_; uint8_t v_isShared_152_; uint8_t v_isSharedCheck_159_; 
v_a_147_ = lean_ctor_get(v_x_2_, 0);
v_a_148_ = lean_ctor_get(v_x_2_, 1);
v_a_149_ = lean_ctor_get(v_x_2_, 2);
v_isSharedCheck_159_ = !lean_is_exclusive(v_x_2_);
if (v_isSharedCheck_159_ == 0)
{
v___x_151_ = v_x_2_;
v_isShared_152_ = v_isSharedCheck_159_;
goto v_resetjp_150_;
}
else
{
lean_inc(v_a_149_);
lean_inc(v_a_148_);
lean_inc(v_a_147_);
lean_dec(v_x_2_);
v___x_151_ = lean_box(0);
v_isShared_152_ = v_isSharedCheck_159_;
goto v_resetjp_150_;
}
v_resetjp_150_:
{
lean_object* v___x_153_; lean_object* v___x_154_; lean_object* v___x_155_; lean_object* v___x_157_; 
lean_inc_ref_n(v_f_1_, 2);
v___x_153_ = lp_llmlangLogosBinding_LLMLang_QuerySymbolRenaming_rename___redArg(v_f_1_, v_a_147_);
v___x_154_ = lp_llmlangLogosBinding_LLMLang_QuerySymbolRenaming_rename___redArg(v_f_1_, v_a_148_);
v___x_155_ = lp_llmlangLogosBinding_LLMLang_QuerySymbolRenaming_rename___redArg(v_f_1_, v_a_149_);
if (v_isShared_152_ == 0)
{
lean_ctor_set(v___x_151_, 2, v___x_155_);
lean_ctor_set(v___x_151_, 1, v___x_154_);
lean_ctor_set(v___x_151_, 0, v___x_153_);
v___x_157_ = v___x_151_;
goto v_reusejp_156_;
}
else
{
lean_object* v_reuseFailAlloc_158_; 
v_reuseFailAlloc_158_ = lean_alloc_ctor(16, 3, 0);
lean_ctor_set(v_reuseFailAlloc_158_, 0, v___x_153_);
lean_ctor_set(v_reuseFailAlloc_158_, 1, v___x_154_);
lean_ctor_set(v_reuseFailAlloc_158_, 2, v___x_155_);
v___x_157_ = v_reuseFailAlloc_158_;
goto v_reusejp_156_;
}
v_reusejp_156_:
{
return v___x_157_;
}
}
}
default: 
{
lean_dec_ref(v_f_1_);
return v_x_2_;
}
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_QuerySymbolRenaming_renameList(lean_object* v_f_160_, lean_object* v_x_161_){
_start:
{
if (lean_obj_tag(v_x_161_) == 0)
{
lean_dec_ref(v_f_160_);
return v_x_161_;
}
else
{
lean_object* v_head_162_; lean_object* v_tail_163_; lean_object* v___x_165_; uint8_t v_isShared_166_; uint8_t v_isSharedCheck_172_; 
v_head_162_ = lean_ctor_get(v_x_161_, 0);
v_tail_163_ = lean_ctor_get(v_x_161_, 1);
v_isSharedCheck_172_ = !lean_is_exclusive(v_x_161_);
if (v_isSharedCheck_172_ == 0)
{
v___x_165_ = v_x_161_;
v_isShared_166_ = v_isSharedCheck_172_;
goto v_resetjp_164_;
}
else
{
lean_inc(v_tail_163_);
lean_inc(v_head_162_);
lean_dec(v_x_161_);
v___x_165_ = lean_box(0);
v_isShared_166_ = v_isSharedCheck_172_;
goto v_resetjp_164_;
}
v_resetjp_164_:
{
lean_object* v___x_167_; lean_object* v___x_168_; lean_object* v___x_170_; 
lean_inc_ref(v_f_160_);
v___x_167_ = lp_llmlangLogosBinding_LLMLang_QuerySymbolRenaming_rename___redArg(v_f_160_, v_head_162_);
v___x_168_ = lp_llmlangLogosBinding_LLMLang_QuerySymbolRenaming_renameList(v_f_160_, v_tail_163_);
if (v_isShared_166_ == 0)
{
lean_ctor_set(v___x_165_, 1, v___x_168_);
lean_ctor_set(v___x_165_, 0, v___x_167_);
v___x_170_ = v___x_165_;
goto v_reusejp_169_;
}
else
{
lean_object* v_reuseFailAlloc_171_; 
v_reuseFailAlloc_171_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v_reuseFailAlloc_171_, 0, v___x_167_);
lean_ctor_set(v_reuseFailAlloc_171_, 1, v___x_168_);
v___x_170_ = v_reuseFailAlloc_171_;
goto v_reusejp_169_;
}
v_reusejp_169_:
{
return v___x_170_;
}
}
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_QuerySymbolRenaming_rename(lean_object* v_f_173_, uint8_t v_x_174_, lean_object* v_x_175_){
_start:
{
lean_object* v___x_176_; 
v___x_176_ = lp_llmlangLogosBinding_LLMLang_QuerySymbolRenaming_rename___redArg(v_f_173_, v_x_175_);
return v___x_176_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_QuerySymbolRenaming_rename___boxed(lean_object* v_f_177_, lean_object* v_x_178_, lean_object* v_x_179_){
_start:
{
uint8_t v_x_646__boxed_180_; lean_object* v_res_181_; 
v_x_646__boxed_180_ = lean_unbox(v_x_178_);
v_res_181_ = lp_llmlangLogosBinding_LLMLang_QuerySymbolRenaming_rename(v_f_177_, v_x_646__boxed_180_, v_x_179_);
return v_res_181_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_QuerySymbolRenaming_pullback(lean_object* v_f_182_, lean_object* v_env_183_, lean_object* v_name_184_, uint8_t v_sort_185_){
_start:
{
lean_object* v___x_186_; lean_object* v___x_187_; lean_object* v___x_188_; 
v___x_186_ = lean_apply_1(v_f_182_, v_name_184_);
v___x_187_ = lean_box(v_sort_185_);
v___x_188_ = lean_apply_2(v_env_183_, v___x_186_, v___x_187_);
return v___x_188_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_QuerySymbolRenaming_pullback___boxed(lean_object* v_f_189_, lean_object* v_env_190_, lean_object* v_name_191_, lean_object* v_sort_192_){
_start:
{
uint8_t v_sort_boxed_193_; lean_object* v_res_194_; 
v_sort_boxed_193_ = lean_unbox(v_sort_192_);
v_res_194_ = lp_llmlangLogosBinding_LLMLang_QuerySymbolRenaming_pullback(v_f_189_, v_env_190_, v_name_191_, v_sort_boxed_193_);
return v_res_194_;
}
}
lean_object* initialize_Init(uint8_t builtin);
lean_object* initialize_Init(uint8_t builtin);
lean_object* initialize_llmlangLogosBinding_LogosQueryAdapter(uint8_t builtin);
void lean_initialize_runtime_module();
static bool _G_initialized = false;
LEAN_EXPORT lean_object* initialize_llmlangLogosBinding_QuerySymbolRenaming(uint8_t builtin) {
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
res = initialize_llmlangLogosBinding_LogosQueryAdapter(builtin);
if (lean_io_result_is_error(res)) return res;
lean_dec_ref(res);
return lean_io_result_mk_ok(lean_box(0));
}
#ifdef __cplusplus
}
#endif
