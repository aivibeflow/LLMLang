// Lean compiler output
// Module: LogosQueryAdapter
// Imports: public import Init public meta import Init public import QfLiaQuery public import CheckedSourceSemantics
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
lean_object* lean_int_neg(lean_object*);
lean_object* lean_int_add(lean_object*, lean_object*);
lean_object* lean_int_sub(lean_object*, lean_object*);
lean_object* lean_int_mul(lean_object*, lean_object*);
uint8_t lean_int_dec_eq(lean_object*, lean_object*);
uint8_t lean_int_dec_lt(lean_object*, lean_object*);
uint8_t lean_int_dec_le(lean_object*, lean_object*);
uint8_t l_List_all___at___00List_and_spec__0(lean_object*);
uint8_t l_List_any___at___00List_or_spec__0(lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosQueryAdapter_toLogosQueryTerm(uint8_t, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosQueryAdapter_toLogosQueryTerm___boxed(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_LogosQueryAdapter_0__LLMLang_LogosBinding_QueryTerm_isIntLiteral_match__1_splitter___redArg(lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_LogosQueryAdapter_0__LLMLang_LogosBinding_QueryTerm_isIntLiteral_match__1_splitter(lean_object*, lean_object*, lean_object*, lean_object*);
static const lean_ctor_object lp_llmlangLogosBinding_LLMLang_LogosQueryAdapter_evalLogosQuery___closed__0_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*0 + 8, .m_other = 0, .m_tag = 1}, .m_objs = {LEAN_SCALAR_PTR_LITERAL(1, 0, 0, 0, 0, 0, 0, 0)}};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosQueryAdapter_evalLogosQuery___closed__0 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosQueryAdapter_evalLogosQuery___closed__0_value;
static const lean_ctor_object lp_llmlangLogosBinding_LLMLang_LogosQueryAdapter_evalLogosQuery___closed__1_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*0 + 8, .m_other = 0, .m_tag = 1}, .m_objs = {LEAN_SCALAR_PTR_LITERAL(0, 0, 0, 0, 0, 0, 0, 0)}};
static const lean_object* lp_llmlangLogosBinding_LLMLang_LogosQueryAdapter_evalLogosQuery___closed__1 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_LogosQueryAdapter_evalLogosQuery___closed__1_value;
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosQueryAdapter_evalLogosQuery(uint8_t, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosQueryAdapter_evalLogosQueryList(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosQueryAdapter_evalLogosQuery___boxed(lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosQueryAdapter_evalLogosQuerySigma(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_LogosQueryAdapter_0__LLMLang_SourceQuerySemantics_asInt_match__1_splitter___redArg(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_LogosQueryAdapter_0__LLMLang_SourceQuerySemantics_asInt_match__1_splitter(lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_LogosQueryAdapter_0__LLMLang_SourceQuerySemantics_asBool_match__1_splitter___redArg(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_LogosQueryAdapter_0__LLMLang_SourceQuerySemantics_asBool_match__1_splitter___redArg___boxed(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_LogosQueryAdapter_0__LLMLang_SourceQuerySemantics_asBool_match__1_splitter(lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_LogosQueryAdapter_0__LLMLang_SourceQuerySemantics_asBool_match__1_splitter___boxed(lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosQueryAdapter_toLogosQueryTerm(uint8_t v_x_1_, lean_object* v_x_2_){
_start:
{
if (v_x_1_ == 0)
{
switch(lean_obj_tag(v_x_2_))
{
case 0:
{
lean_object* v_a_3_; lean_object* v___x_5_; uint8_t v_isShared_6_; uint8_t v_isSharedCheck_10_; 
v_a_3_ = lean_ctor_get(v_x_2_, 0);
v_isSharedCheck_10_ = !lean_is_exclusive(v_x_2_);
if (v_isSharedCheck_10_ == 0)
{
v___x_5_ = v_x_2_;
v_isShared_6_ = v_isSharedCheck_10_;
goto v_resetjp_4_;
}
else
{
lean_inc(v_a_3_);
lean_dec(v_x_2_);
v___x_5_ = lean_box(0);
v_isShared_6_ = v_isSharedCheck_10_;
goto v_resetjp_4_;
}
v_resetjp_4_:
{
lean_object* v___x_8_; 
if (v_isShared_6_ == 0)
{
v___x_8_ = v___x_5_;
goto v_reusejp_7_;
}
else
{
lean_object* v_reuseFailAlloc_9_; 
v_reuseFailAlloc_9_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v_reuseFailAlloc_9_, 0, v_a_3_);
v___x_8_ = v_reuseFailAlloc_9_;
goto v_reusejp_7_;
}
v_reusejp_7_:
{
return v___x_8_;
}
}
}
case 2:
{
lean_object* v_a_11_; lean_object* v___x_13_; uint8_t v_isShared_14_; uint8_t v_isSharedCheck_18_; 
v_a_11_ = lean_ctor_get(v_x_2_, 0);
v_isSharedCheck_18_ = !lean_is_exclusive(v_x_2_);
if (v_isSharedCheck_18_ == 0)
{
v___x_13_ = v_x_2_;
v_isShared_14_ = v_isSharedCheck_18_;
goto v_resetjp_12_;
}
else
{
lean_inc(v_a_11_);
lean_dec(v_x_2_);
v___x_13_ = lean_box(0);
v_isShared_14_ = v_isSharedCheck_18_;
goto v_resetjp_12_;
}
v_resetjp_12_:
{
lean_object* v___x_16_; 
if (v_isShared_14_ == 0)
{
v___x_16_ = v___x_13_;
goto v_reusejp_15_;
}
else
{
lean_object* v_reuseFailAlloc_17_; 
v_reuseFailAlloc_17_ = lean_alloc_ctor(2, 1, 0);
lean_ctor_set(v_reuseFailAlloc_17_, 0, v_a_11_);
v___x_16_ = v_reuseFailAlloc_17_;
goto v_reusejp_15_;
}
v_reusejp_15_:
{
return v___x_16_;
}
}
}
case 4:
{
lean_object* v_a_19_; lean_object* v___x_21_; uint8_t v_isShared_22_; uint8_t v_isSharedCheck_27_; 
v_a_19_ = lean_ctor_get(v_x_2_, 0);
v_isSharedCheck_27_ = !lean_is_exclusive(v_x_2_);
if (v_isSharedCheck_27_ == 0)
{
v___x_21_ = v_x_2_;
v_isShared_22_ = v_isSharedCheck_27_;
goto v_resetjp_20_;
}
else
{
lean_inc(v_a_19_);
lean_dec(v_x_2_);
v___x_21_ = lean_box(0);
v_isShared_22_ = v_isSharedCheck_27_;
goto v_resetjp_20_;
}
v_resetjp_20_:
{
lean_object* v___x_23_; lean_object* v___x_25_; 
v___x_23_ = lp_llmlangLogosBinding_LLMLang_LogosQueryAdapter_toLogosQueryTerm(v_x_1_, v_a_19_);
if (v_isShared_22_ == 0)
{
lean_ctor_set_tag(v___x_21_, 5);
lean_ctor_set(v___x_21_, 0, v___x_23_);
v___x_25_ = v___x_21_;
goto v_reusejp_24_;
}
else
{
lean_object* v_reuseFailAlloc_26_; 
v_reuseFailAlloc_26_ = lean_alloc_ctor(5, 1, 0);
lean_ctor_set(v_reuseFailAlloc_26_, 0, v___x_23_);
v___x_25_ = v_reuseFailAlloc_26_;
goto v_reusejp_24_;
}
v_reusejp_24_:
{
return v___x_25_;
}
}
}
case 5:
{
lean_object* v_a_28_; lean_object* v_a_29_; lean_object* v___x_31_; uint8_t v_isShared_32_; uint8_t v_isSharedCheck_38_; 
v_a_28_ = lean_ctor_get(v_x_2_, 0);
v_a_29_ = lean_ctor_get(v_x_2_, 1);
v_isSharedCheck_38_ = !lean_is_exclusive(v_x_2_);
if (v_isSharedCheck_38_ == 0)
{
v___x_31_ = v_x_2_;
v_isShared_32_ = v_isSharedCheck_38_;
goto v_resetjp_30_;
}
else
{
lean_inc(v_a_29_);
lean_inc(v_a_28_);
lean_dec(v_x_2_);
v___x_31_ = lean_box(0);
v_isShared_32_ = v_isSharedCheck_38_;
goto v_resetjp_30_;
}
v_resetjp_30_:
{
lean_object* v___x_33_; lean_object* v___x_34_; lean_object* v___x_36_; 
v___x_33_ = lp_llmlangLogosBinding_LLMLang_LogosQueryAdapter_toLogosQueryTerm(v_x_1_, v_a_28_);
v___x_34_ = lp_llmlangLogosBinding_LLMLang_LogosQueryAdapter_toLogosQueryTerm(v_x_1_, v_a_29_);
if (v_isShared_32_ == 0)
{
lean_ctor_set_tag(v___x_31_, 6);
lean_ctor_set(v___x_31_, 1, v___x_34_);
lean_ctor_set(v___x_31_, 0, v___x_33_);
v___x_36_ = v___x_31_;
goto v_reusejp_35_;
}
else
{
lean_object* v_reuseFailAlloc_37_; 
v_reuseFailAlloc_37_ = lean_alloc_ctor(6, 2, 0);
lean_ctor_set(v_reuseFailAlloc_37_, 0, v___x_33_);
lean_ctor_set(v_reuseFailAlloc_37_, 1, v___x_34_);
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
v___x_44_ = lp_llmlangLogosBinding_LLMLang_LogosQueryAdapter_toLogosQueryTerm(v_x_1_, v_a_39_);
v___x_45_ = lp_llmlangLogosBinding_LLMLang_LogosQueryAdapter_toLogosQueryTerm(v_x_1_, v_a_40_);
if (v_isShared_43_ == 0)
{
lean_ctor_set_tag(v___x_42_, 7);
lean_ctor_set(v___x_42_, 1, v___x_45_);
lean_ctor_set(v___x_42_, 0, v___x_44_);
v___x_47_ = v___x_42_;
goto v_reusejp_46_;
}
else
{
lean_object* v_reuseFailAlloc_48_; 
v_reuseFailAlloc_48_ = lean_alloc_ctor(7, 2, 0);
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
v___x_55_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v___x_55_, 0, v_a_50_);
v___x_56_ = lp_llmlangLogosBinding_LLMLang_LogosQueryAdapter_toLogosQueryTerm(v_x_1_, v_a_51_);
if (v_isShared_54_ == 0)
{
lean_ctor_set_tag(v___x_53_, 8);
lean_ctor_set(v___x_53_, 1, v___x_56_);
lean_ctor_set(v___x_53_, 0, v___x_55_);
v___x_58_ = v___x_53_;
goto v_reusejp_57_;
}
else
{
lean_object* v_reuseFailAlloc_59_; 
v_reuseFailAlloc_59_ = lean_alloc_ctor(8, 2, 0);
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
default: 
{
lean_object* v_a_61_; lean_object* v_a_62_; lean_object* v_a_63_; lean_object* v___x_65_; uint8_t v_isShared_66_; uint8_t v_isSharedCheck_74_; 
v_a_61_ = lean_ctor_get(v_x_2_, 0);
v_a_62_ = lean_ctor_get(v_x_2_, 1);
v_a_63_ = lean_ctor_get(v_x_2_, 2);
v_isSharedCheck_74_ = !lean_is_exclusive(v_x_2_);
if (v_isSharedCheck_74_ == 0)
{
v___x_65_ = v_x_2_;
v_isShared_66_ = v_isSharedCheck_74_;
goto v_resetjp_64_;
}
else
{
lean_inc(v_a_63_);
lean_inc(v_a_62_);
lean_inc(v_a_61_);
lean_dec(v_x_2_);
v___x_65_ = lean_box(0);
v_isShared_66_ = v_isSharedCheck_74_;
goto v_resetjp_64_;
}
v_resetjp_64_:
{
uint8_t v___x_67_; lean_object* v___x_68_; lean_object* v___x_69_; lean_object* v___x_70_; lean_object* v___x_72_; 
v___x_67_ = 1;
v___x_68_ = lp_llmlangLogosBinding_LLMLang_LogosQueryAdapter_toLogosQueryTerm(v___x_67_, v_a_61_);
v___x_69_ = lp_llmlangLogosBinding_LLMLang_LogosQueryAdapter_toLogosQueryTerm(v_x_1_, v_a_62_);
v___x_70_ = lp_llmlangLogosBinding_LLMLang_LogosQueryAdapter_toLogosQueryTerm(v_x_1_, v_a_63_);
if (v_isShared_66_ == 0)
{
lean_ctor_set(v___x_65_, 2, v___x_70_);
lean_ctor_set(v___x_65_, 1, v___x_69_);
lean_ctor_set(v___x_65_, 0, v___x_68_);
v___x_72_ = v___x_65_;
goto v_reusejp_71_;
}
else
{
lean_object* v_reuseFailAlloc_73_; 
v_reuseFailAlloc_73_ = lean_alloc_ctor(15, 3, 0);
lean_ctor_set(v_reuseFailAlloc_73_, 0, v___x_68_);
lean_ctor_set(v_reuseFailAlloc_73_, 1, v___x_69_);
lean_ctor_set(v_reuseFailAlloc_73_, 2, v___x_70_);
v___x_72_ = v_reuseFailAlloc_73_;
goto v_reusejp_71_;
}
v_reusejp_71_:
{
return v___x_72_;
}
}
}
}
}
else
{
switch(lean_obj_tag(v_x_2_))
{
case 1:
{
uint8_t v_a_75_; lean_object* v___x_77_; uint8_t v_isShared_78_; uint8_t v_isSharedCheck_82_; 
v_a_75_ = lean_ctor_get_uint8(v_x_2_, 0);
v_isSharedCheck_82_ = !lean_is_exclusive(v_x_2_);
if (v_isSharedCheck_82_ == 0)
{
v___x_77_ = v_x_2_;
v_isShared_78_ = v_isSharedCheck_82_;
goto v_resetjp_76_;
}
else
{
lean_dec(v_x_2_);
v___x_77_ = lean_box(0);
v_isShared_78_ = v_isSharedCheck_82_;
goto v_resetjp_76_;
}
v_resetjp_76_:
{
lean_object* v___x_80_; 
if (v_isShared_78_ == 0)
{
v___x_80_ = v___x_77_;
goto v_reusejp_79_;
}
else
{
lean_object* v_reuseFailAlloc_81_; 
v_reuseFailAlloc_81_ = lean_alloc_ctor(1, 0, 1);
lean_ctor_set_uint8(v_reuseFailAlloc_81_, 0, v_a_75_);
v___x_80_ = v_reuseFailAlloc_81_;
goto v_reusejp_79_;
}
v_reusejp_79_:
{
return v___x_80_;
}
}
}
case 3:
{
lean_object* v_a_83_; lean_object* v___x_85_; uint8_t v_isShared_86_; uint8_t v_isSharedCheck_90_; 
v_a_83_ = lean_ctor_get(v_x_2_, 0);
v_isSharedCheck_90_ = !lean_is_exclusive(v_x_2_);
if (v_isSharedCheck_90_ == 0)
{
v___x_85_ = v_x_2_;
v_isShared_86_ = v_isSharedCheck_90_;
goto v_resetjp_84_;
}
else
{
lean_inc(v_a_83_);
lean_dec(v_x_2_);
v___x_85_ = lean_box(0);
v_isShared_86_ = v_isSharedCheck_90_;
goto v_resetjp_84_;
}
v_resetjp_84_:
{
lean_object* v___x_88_; 
if (v_isShared_86_ == 0)
{
v___x_88_ = v___x_85_;
goto v_reusejp_87_;
}
else
{
lean_object* v_reuseFailAlloc_89_; 
v_reuseFailAlloc_89_ = lean_alloc_ctor(3, 1, 0);
lean_ctor_set(v_reuseFailAlloc_89_, 0, v_a_83_);
v___x_88_ = v_reuseFailAlloc_89_;
goto v_reusejp_87_;
}
v_reusejp_87_:
{
return v___x_88_;
}
}
}
case 8:
{
lean_object* v_a_91_; lean_object* v___x_93_; uint8_t v_isShared_94_; uint8_t v_isSharedCheck_99_; 
v_a_91_ = lean_ctor_get(v_x_2_, 0);
v_isSharedCheck_99_ = !lean_is_exclusive(v_x_2_);
if (v_isSharedCheck_99_ == 0)
{
v___x_93_ = v_x_2_;
v_isShared_94_ = v_isSharedCheck_99_;
goto v_resetjp_92_;
}
else
{
lean_inc(v_a_91_);
lean_dec(v_x_2_);
v___x_93_ = lean_box(0);
v_isShared_94_ = v_isSharedCheck_99_;
goto v_resetjp_92_;
}
v_resetjp_92_:
{
lean_object* v___x_95_; lean_object* v___x_97_; 
v___x_95_ = lp_llmlangLogosBinding_LLMLang_LogosQueryAdapter_toLogosQueryTerm(v_x_1_, v_a_91_);
if (v_isShared_94_ == 0)
{
lean_ctor_set_tag(v___x_93_, 4);
lean_ctor_set(v___x_93_, 0, v___x_95_);
v___x_97_ = v___x_93_;
goto v_reusejp_96_;
}
else
{
lean_object* v_reuseFailAlloc_98_; 
v_reuseFailAlloc_98_ = lean_alloc_ctor(4, 1, 0);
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
case 9:
{
lean_object* v_a_100_; lean_object* v_a_101_; lean_object* v___x_103_; uint8_t v_isShared_104_; uint8_t v_isSharedCheck_111_; 
v_a_100_ = lean_ctor_get(v_x_2_, 0);
v_a_101_ = lean_ctor_get(v_x_2_, 1);
v_isSharedCheck_111_ = !lean_is_exclusive(v_x_2_);
if (v_isSharedCheck_111_ == 0)
{
v___x_103_ = v_x_2_;
v_isShared_104_ = v_isSharedCheck_111_;
goto v_resetjp_102_;
}
else
{
lean_inc(v_a_101_);
lean_inc(v_a_100_);
lean_dec(v_x_2_);
v___x_103_ = lean_box(0);
v_isShared_104_ = v_isSharedCheck_111_;
goto v_resetjp_102_;
}
v_resetjp_102_:
{
uint8_t v___x_105_; lean_object* v___x_106_; lean_object* v___x_107_; lean_object* v___x_109_; 
v___x_105_ = 0;
v___x_106_ = lp_llmlangLogosBinding_LLMLang_LogosQueryAdapter_toLogosQueryTerm(v___x_105_, v_a_100_);
v___x_107_ = lp_llmlangLogosBinding_LLMLang_LogosQueryAdapter_toLogosQueryTerm(v___x_105_, v_a_101_);
if (v_isShared_104_ == 0)
{
lean_ctor_set(v___x_103_, 1, v___x_107_);
lean_ctor_set(v___x_103_, 0, v___x_106_);
v___x_109_ = v___x_103_;
goto v_reusejp_108_;
}
else
{
lean_object* v_reuseFailAlloc_110_; 
v_reuseFailAlloc_110_ = lean_alloc_ctor(9, 2, 0);
lean_ctor_set(v_reuseFailAlloc_110_, 0, v___x_106_);
lean_ctor_set(v_reuseFailAlloc_110_, 1, v___x_107_);
v___x_109_ = v_reuseFailAlloc_110_;
goto v_reusejp_108_;
}
v_reusejp_108_:
{
return v___x_109_;
}
}
}
case 10:
{
lean_object* v_a_112_; lean_object* v_a_113_; lean_object* v___x_115_; uint8_t v_isShared_116_; uint8_t v_isSharedCheck_122_; 
v_a_112_ = lean_ctor_get(v_x_2_, 0);
v_a_113_ = lean_ctor_get(v_x_2_, 1);
v_isSharedCheck_122_ = !lean_is_exclusive(v_x_2_);
if (v_isSharedCheck_122_ == 0)
{
v___x_115_ = v_x_2_;
v_isShared_116_ = v_isSharedCheck_122_;
goto v_resetjp_114_;
}
else
{
lean_inc(v_a_113_);
lean_inc(v_a_112_);
lean_dec(v_x_2_);
v___x_115_ = lean_box(0);
v_isShared_116_ = v_isSharedCheck_122_;
goto v_resetjp_114_;
}
v_resetjp_114_:
{
lean_object* v___x_117_; lean_object* v___x_118_; lean_object* v___x_120_; 
v___x_117_ = lp_llmlangLogosBinding_LLMLang_LogosQueryAdapter_toLogosQueryTerm(v_x_1_, v_a_112_);
v___x_118_ = lp_llmlangLogosBinding_LLMLang_LogosQueryAdapter_toLogosQueryTerm(v_x_1_, v_a_113_);
if (v_isShared_116_ == 0)
{
lean_ctor_set(v___x_115_, 1, v___x_118_);
lean_ctor_set(v___x_115_, 0, v___x_117_);
v___x_120_ = v___x_115_;
goto v_reusejp_119_;
}
else
{
lean_object* v_reuseFailAlloc_121_; 
v_reuseFailAlloc_121_ = lean_alloc_ctor(10, 2, 0);
lean_ctor_set(v_reuseFailAlloc_121_, 0, v___x_117_);
lean_ctor_set(v_reuseFailAlloc_121_, 1, v___x_118_);
v___x_120_ = v_reuseFailAlloc_121_;
goto v_reusejp_119_;
}
v_reusejp_119_:
{
return v___x_120_;
}
}
}
case 11:
{
lean_object* v_a_123_; lean_object* v_a_124_; lean_object* v___x_126_; uint8_t v_isShared_127_; uint8_t v_isSharedCheck_134_; 
v_a_123_ = lean_ctor_get(v_x_2_, 0);
v_a_124_ = lean_ctor_get(v_x_2_, 1);
v_isSharedCheck_134_ = !lean_is_exclusive(v_x_2_);
if (v_isSharedCheck_134_ == 0)
{
v___x_126_ = v_x_2_;
v_isShared_127_ = v_isSharedCheck_134_;
goto v_resetjp_125_;
}
else
{
lean_inc(v_a_124_);
lean_inc(v_a_123_);
lean_dec(v_x_2_);
v___x_126_ = lean_box(0);
v_isShared_127_ = v_isSharedCheck_134_;
goto v_resetjp_125_;
}
v_resetjp_125_:
{
uint8_t v___x_128_; lean_object* v___x_129_; lean_object* v___x_130_; lean_object* v___x_132_; 
v___x_128_ = 0;
v___x_129_ = lp_llmlangLogosBinding_LLMLang_LogosQueryAdapter_toLogosQueryTerm(v___x_128_, v_a_123_);
v___x_130_ = lp_llmlangLogosBinding_LLMLang_LogosQueryAdapter_toLogosQueryTerm(v___x_128_, v_a_124_);
if (v_isShared_127_ == 0)
{
lean_ctor_set(v___x_126_, 1, v___x_130_);
lean_ctor_set(v___x_126_, 0, v___x_129_);
v___x_132_ = v___x_126_;
goto v_reusejp_131_;
}
else
{
lean_object* v_reuseFailAlloc_133_; 
v_reuseFailAlloc_133_ = lean_alloc_ctor(11, 2, 0);
lean_ctor_set(v_reuseFailAlloc_133_, 0, v___x_129_);
lean_ctor_set(v_reuseFailAlloc_133_, 1, v___x_130_);
v___x_132_ = v_reuseFailAlloc_133_;
goto v_reusejp_131_;
}
v_reusejp_131_:
{
return v___x_132_;
}
}
}
case 12:
{
lean_object* v_a_135_; lean_object* v_a_136_; lean_object* v___x_138_; uint8_t v_isShared_139_; uint8_t v_isSharedCheck_146_; 
v_a_135_ = lean_ctor_get(v_x_2_, 0);
v_a_136_ = lean_ctor_get(v_x_2_, 1);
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
lean_dec(v_x_2_);
v___x_138_ = lean_box(0);
v_isShared_139_ = v_isSharedCheck_146_;
goto v_resetjp_137_;
}
v_resetjp_137_:
{
uint8_t v___x_140_; lean_object* v___x_141_; lean_object* v___x_142_; lean_object* v___x_144_; 
v___x_140_ = 0;
v___x_141_ = lp_llmlangLogosBinding_LLMLang_LogosQueryAdapter_toLogosQueryTerm(v___x_140_, v_a_135_);
v___x_142_ = lp_llmlangLogosBinding_LLMLang_LogosQueryAdapter_toLogosQueryTerm(v___x_140_, v_a_136_);
if (v_isShared_139_ == 0)
{
lean_ctor_set(v___x_138_, 1, v___x_142_);
lean_ctor_set(v___x_138_, 0, v___x_141_);
v___x_144_ = v___x_138_;
goto v_reusejp_143_;
}
else
{
lean_object* v_reuseFailAlloc_145_; 
v_reuseFailAlloc_145_ = lean_alloc_ctor(12, 2, 0);
lean_ctor_set(v_reuseFailAlloc_145_, 0, v___x_141_);
lean_ctor_set(v_reuseFailAlloc_145_, 1, v___x_142_);
v___x_144_ = v_reuseFailAlloc_145_;
goto v_reusejp_143_;
}
v_reusejp_143_:
{
return v___x_144_;
}
}
}
case 13:
{
lean_object* v_a_147_; lean_object* v_a_148_; lean_object* v___x_150_; uint8_t v_isShared_151_; uint8_t v_isSharedCheck_160_; 
v_a_147_ = lean_ctor_get(v_x_2_, 0);
v_a_148_ = lean_ctor_get(v_x_2_, 1);
v_isSharedCheck_160_ = !lean_is_exclusive(v_x_2_);
if (v_isSharedCheck_160_ == 0)
{
v___x_150_ = v_x_2_;
v_isShared_151_ = v_isSharedCheck_160_;
goto v_resetjp_149_;
}
else
{
lean_inc(v_a_148_);
lean_inc(v_a_147_);
lean_dec(v_x_2_);
v___x_150_ = lean_box(0);
v_isShared_151_ = v_isSharedCheck_160_;
goto v_resetjp_149_;
}
v_resetjp_149_:
{
lean_object* v___x_152_; lean_object* v___x_153_; lean_object* v___x_154_; lean_object* v___x_156_; 
v___x_152_ = lp_llmlangLogosBinding_LLMLang_LogosQueryAdapter_toLogosQueryTerm(v_x_1_, v_a_147_);
v___x_153_ = lp_llmlangLogosBinding_LLMLang_LogosQueryAdapter_toLogosQueryTerm(v_x_1_, v_a_148_);
v___x_154_ = lean_box(0);
if (v_isShared_151_ == 0)
{
lean_ctor_set_tag(v___x_150_, 1);
lean_ctor_set(v___x_150_, 1, v___x_154_);
lean_ctor_set(v___x_150_, 0, v___x_153_);
v___x_156_ = v___x_150_;
goto v_reusejp_155_;
}
else
{
lean_object* v_reuseFailAlloc_159_; 
v_reuseFailAlloc_159_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v_reuseFailAlloc_159_, 0, v___x_153_);
lean_ctor_set(v_reuseFailAlloc_159_, 1, v___x_154_);
v___x_156_ = v_reuseFailAlloc_159_;
goto v_reusejp_155_;
}
v_reusejp_155_:
{
lean_object* v___x_157_; lean_object* v___x_158_; 
v___x_157_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v___x_157_, 0, v___x_152_);
lean_ctor_set(v___x_157_, 1, v___x_156_);
v___x_158_ = lean_alloc_ctor(13, 1, 0);
lean_ctor_set(v___x_158_, 0, v___x_157_);
return v___x_158_;
}
}
}
case 14:
{
lean_object* v_a_161_; lean_object* v_a_162_; lean_object* v___x_164_; uint8_t v_isShared_165_; uint8_t v_isSharedCheck_174_; 
v_a_161_ = lean_ctor_get(v_x_2_, 0);
v_a_162_ = lean_ctor_get(v_x_2_, 1);
v_isSharedCheck_174_ = !lean_is_exclusive(v_x_2_);
if (v_isSharedCheck_174_ == 0)
{
v___x_164_ = v_x_2_;
v_isShared_165_ = v_isSharedCheck_174_;
goto v_resetjp_163_;
}
else
{
lean_inc(v_a_162_);
lean_inc(v_a_161_);
lean_dec(v_x_2_);
v___x_164_ = lean_box(0);
v_isShared_165_ = v_isSharedCheck_174_;
goto v_resetjp_163_;
}
v_resetjp_163_:
{
lean_object* v___x_166_; lean_object* v___x_167_; lean_object* v___x_168_; lean_object* v___x_170_; 
v___x_166_ = lp_llmlangLogosBinding_LLMLang_LogosQueryAdapter_toLogosQueryTerm(v_x_1_, v_a_161_);
v___x_167_ = lp_llmlangLogosBinding_LLMLang_LogosQueryAdapter_toLogosQueryTerm(v_x_1_, v_a_162_);
v___x_168_ = lean_box(0);
if (v_isShared_165_ == 0)
{
lean_ctor_set_tag(v___x_164_, 1);
lean_ctor_set(v___x_164_, 1, v___x_168_);
lean_ctor_set(v___x_164_, 0, v___x_167_);
v___x_170_ = v___x_164_;
goto v_reusejp_169_;
}
else
{
lean_object* v_reuseFailAlloc_173_; 
v_reuseFailAlloc_173_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v_reuseFailAlloc_173_, 0, v___x_167_);
lean_ctor_set(v_reuseFailAlloc_173_, 1, v___x_168_);
v___x_170_ = v_reuseFailAlloc_173_;
goto v_reusejp_169_;
}
v_reusejp_169_:
{
lean_object* v___x_171_; lean_object* v___x_172_; 
v___x_171_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v___x_171_, 0, v___x_166_);
lean_ctor_set(v___x_171_, 1, v___x_170_);
v___x_172_ = lean_alloc_ctor(14, 1, 0);
lean_ctor_set(v___x_172_, 0, v___x_171_);
return v___x_172_;
}
}
}
default: 
{
lean_object* v_a_175_; lean_object* v_a_176_; lean_object* v_a_177_; lean_object* v___x_179_; uint8_t v_isShared_180_; uint8_t v_isSharedCheck_187_; 
v_a_175_ = lean_ctor_get(v_x_2_, 0);
v_a_176_ = lean_ctor_get(v_x_2_, 1);
v_a_177_ = lean_ctor_get(v_x_2_, 2);
v_isSharedCheck_187_ = !lean_is_exclusive(v_x_2_);
if (v_isSharedCheck_187_ == 0)
{
v___x_179_ = v_x_2_;
v_isShared_180_ = v_isSharedCheck_187_;
goto v_resetjp_178_;
}
else
{
lean_inc(v_a_177_);
lean_inc(v_a_176_);
lean_inc(v_a_175_);
lean_dec(v_x_2_);
v___x_179_ = lean_box(0);
v_isShared_180_ = v_isSharedCheck_187_;
goto v_resetjp_178_;
}
v_resetjp_178_:
{
lean_object* v___x_181_; lean_object* v___x_182_; lean_object* v___x_183_; lean_object* v___x_185_; 
v___x_181_ = lp_llmlangLogosBinding_LLMLang_LogosQueryAdapter_toLogosQueryTerm(v_x_1_, v_a_175_);
v___x_182_ = lp_llmlangLogosBinding_LLMLang_LogosQueryAdapter_toLogosQueryTerm(v_x_1_, v_a_176_);
v___x_183_ = lp_llmlangLogosBinding_LLMLang_LogosQueryAdapter_toLogosQueryTerm(v_x_1_, v_a_177_);
if (v_isShared_180_ == 0)
{
lean_ctor_set(v___x_179_, 2, v___x_183_);
lean_ctor_set(v___x_179_, 1, v___x_182_);
lean_ctor_set(v___x_179_, 0, v___x_181_);
v___x_185_ = v___x_179_;
goto v_reusejp_184_;
}
else
{
lean_object* v_reuseFailAlloc_186_; 
v_reuseFailAlloc_186_ = lean_alloc_ctor(16, 3, 0);
lean_ctor_set(v_reuseFailAlloc_186_, 0, v___x_181_);
lean_ctor_set(v_reuseFailAlloc_186_, 1, v___x_182_);
lean_ctor_set(v_reuseFailAlloc_186_, 2, v___x_183_);
v___x_185_ = v_reuseFailAlloc_186_;
goto v_reusejp_184_;
}
v_reusejp_184_:
{
return v___x_185_;
}
}
}
}
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosQueryAdapter_toLogosQueryTerm___boxed(lean_object* v_x_188_, lean_object* v_x_189_){
_start:
{
uint8_t v_x_429__boxed_190_; lean_object* v_res_191_; 
v_x_429__boxed_190_ = lean_unbox(v_x_188_);
v_res_191_ = lp_llmlangLogosBinding_LLMLang_LogosQueryAdapter_toLogosQueryTerm(v_x_429__boxed_190_, v_x_189_);
return v_res_191_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_LogosQueryAdapter_0__LLMLang_LogosBinding_QueryTerm_isIntLiteral_match__1_splitter___redArg(lean_object* v_x_192_, lean_object* v_h__1_193_, lean_object* v_h__2_194_){
_start:
{
if (lean_obj_tag(v_x_192_) == 0)
{
lean_object* v_a_195_; lean_object* v___x_196_; 
lean_dec(v_h__2_194_);
v_a_195_ = lean_ctor_get(v_x_192_, 0);
lean_inc(v_a_195_);
lean_dec_ref_known(v_x_192_, 1);
v___x_196_ = lean_apply_1(v_h__1_193_, v_a_195_);
return v___x_196_;
}
else
{
lean_object* v___x_197_; 
lean_dec(v_h__1_193_);
v___x_197_ = lean_apply_2(v_h__2_194_, v_x_192_, lean_box(0));
return v___x_197_;
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_LogosQueryAdapter_0__LLMLang_LogosBinding_QueryTerm_isIntLiteral_match__1_splitter(lean_object* v_motive_198_, lean_object* v_x_199_, lean_object* v_h__1_200_, lean_object* v_h__2_201_){
_start:
{
if (lean_obj_tag(v_x_199_) == 0)
{
lean_object* v_a_202_; lean_object* v___x_203_; 
lean_dec(v_h__2_201_);
v_a_202_ = lean_ctor_get(v_x_199_, 0);
lean_inc(v_a_202_);
lean_dec_ref_known(v_x_199_, 1);
v___x_203_ = lean_apply_1(v_h__1_200_, v_a_202_);
return v___x_203_;
}
else
{
lean_object* v___x_204_; 
lean_dec(v_h__1_200_);
v___x_204_ = lean_apply_2(v_h__2_201_, v_x_199_, lean_box(0));
return v___x_204_;
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosQueryAdapter_evalLogosQuery(uint8_t v_x_209_, lean_object* v_x_210_, lean_object* v_x_211_){
_start:
{
if (v_x_209_ == 0)
{
switch(lean_obj_tag(v_x_210_))
{
case 0:
{
lean_object* v_a_212_; lean_object* v___x_214_; uint8_t v_isShared_215_; uint8_t v_isSharedCheck_219_; 
lean_dec_ref(v_x_211_);
v_a_212_ = lean_ctor_get(v_x_210_, 0);
v_isSharedCheck_219_ = !lean_is_exclusive(v_x_210_);
if (v_isSharedCheck_219_ == 0)
{
v___x_214_ = v_x_210_;
v_isShared_215_ = v_isSharedCheck_219_;
goto v_resetjp_213_;
}
else
{
lean_inc(v_a_212_);
lean_dec(v_x_210_);
v___x_214_ = lean_box(0);
v_isShared_215_ = v_isSharedCheck_219_;
goto v_resetjp_213_;
}
v_resetjp_213_:
{
lean_object* v___x_217_; 
if (v_isShared_215_ == 0)
{
v___x_217_ = v___x_214_;
goto v_reusejp_216_;
}
else
{
lean_object* v_reuseFailAlloc_218_; 
v_reuseFailAlloc_218_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v_reuseFailAlloc_218_, 0, v_a_212_);
v___x_217_ = v_reuseFailAlloc_218_;
goto v_reusejp_216_;
}
v_reusejp_216_:
{
return v___x_217_;
}
}
}
case 2:
{
lean_object* v_a_220_; lean_object* v___x_221_; lean_object* v___x_222_; 
v_a_220_ = lean_ctor_get(v_x_210_, 0);
lean_inc_ref(v_a_220_);
lean_dec_ref_known(v_x_210_, 1);
v___x_221_ = lean_box(v_x_209_);
v___x_222_ = lean_apply_2(v_x_211_, v_a_220_, v___x_221_);
return v___x_222_;
}
case 5:
{
lean_object* v_a_223_; lean_object* v___x_224_; lean_object* v_a_225_; lean_object* v___x_227_; uint8_t v_isShared_228_; uint8_t v_isSharedCheck_233_; 
v_a_223_ = lean_ctor_get(v_x_210_, 0);
lean_inc_ref(v_a_223_);
lean_dec_ref_known(v_x_210_, 1);
v___x_224_ = lp_llmlangLogosBinding_LLMLang_LogosQueryAdapter_evalLogosQuery(v_x_209_, v_a_223_, v_x_211_);
v_a_225_ = lean_ctor_get(v___x_224_, 0);
v_isSharedCheck_233_ = !lean_is_exclusive(v___x_224_);
if (v_isSharedCheck_233_ == 0)
{
v___x_227_ = v___x_224_;
v_isShared_228_ = v_isSharedCheck_233_;
goto v_resetjp_226_;
}
else
{
lean_inc(v_a_225_);
lean_dec(v___x_224_);
v___x_227_ = lean_box(0);
v_isShared_228_ = v_isSharedCheck_233_;
goto v_resetjp_226_;
}
v_resetjp_226_:
{
lean_object* v___x_229_; lean_object* v___x_231_; 
v___x_229_ = lean_int_neg(v_a_225_);
lean_dec(v_a_225_);
if (v_isShared_228_ == 0)
{
lean_ctor_set(v___x_227_, 0, v___x_229_);
v___x_231_ = v___x_227_;
goto v_reusejp_230_;
}
else
{
lean_object* v_reuseFailAlloc_232_; 
v_reuseFailAlloc_232_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v_reuseFailAlloc_232_, 0, v___x_229_);
v___x_231_ = v_reuseFailAlloc_232_;
goto v_reusejp_230_;
}
v_reusejp_230_:
{
return v___x_231_;
}
}
}
case 6:
{
lean_object* v_a_234_; lean_object* v_a_235_; lean_object* v___x_236_; lean_object* v_a_237_; lean_object* v___x_238_; lean_object* v_a_239_; lean_object* v___x_241_; uint8_t v_isShared_242_; uint8_t v_isSharedCheck_247_; 
v_a_234_ = lean_ctor_get(v_x_210_, 0);
lean_inc_ref(v_a_234_);
v_a_235_ = lean_ctor_get(v_x_210_, 1);
lean_inc_ref(v_a_235_);
lean_dec_ref_known(v_x_210_, 2);
lean_inc_ref(v_x_211_);
v___x_236_ = lp_llmlangLogosBinding_LLMLang_LogosQueryAdapter_evalLogosQuery(v_x_209_, v_a_234_, v_x_211_);
v_a_237_ = lean_ctor_get(v___x_236_, 0);
lean_inc(v_a_237_);
lean_dec_ref(v___x_236_);
v___x_238_ = lp_llmlangLogosBinding_LLMLang_LogosQueryAdapter_evalLogosQuery(v_x_209_, v_a_235_, v_x_211_);
v_a_239_ = lean_ctor_get(v___x_238_, 0);
v_isSharedCheck_247_ = !lean_is_exclusive(v___x_238_);
if (v_isSharedCheck_247_ == 0)
{
v___x_241_ = v___x_238_;
v_isShared_242_ = v_isSharedCheck_247_;
goto v_resetjp_240_;
}
else
{
lean_inc(v_a_239_);
lean_dec(v___x_238_);
v___x_241_ = lean_box(0);
v_isShared_242_ = v_isSharedCheck_247_;
goto v_resetjp_240_;
}
v_resetjp_240_:
{
lean_object* v___x_243_; lean_object* v___x_245_; 
v___x_243_ = lean_int_add(v_a_237_, v_a_239_);
lean_dec(v_a_239_);
lean_dec(v_a_237_);
if (v_isShared_242_ == 0)
{
lean_ctor_set(v___x_241_, 0, v___x_243_);
v___x_245_ = v___x_241_;
goto v_reusejp_244_;
}
else
{
lean_object* v_reuseFailAlloc_246_; 
v_reuseFailAlloc_246_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v_reuseFailAlloc_246_, 0, v___x_243_);
v___x_245_ = v_reuseFailAlloc_246_;
goto v_reusejp_244_;
}
v_reusejp_244_:
{
return v___x_245_;
}
}
}
case 7:
{
lean_object* v_a_248_; lean_object* v_a_249_; lean_object* v___x_250_; lean_object* v_a_251_; lean_object* v___x_252_; lean_object* v_a_253_; lean_object* v___x_255_; uint8_t v_isShared_256_; uint8_t v_isSharedCheck_261_; 
v_a_248_ = lean_ctor_get(v_x_210_, 0);
lean_inc_ref(v_a_248_);
v_a_249_ = lean_ctor_get(v_x_210_, 1);
lean_inc_ref(v_a_249_);
lean_dec_ref_known(v_x_210_, 2);
lean_inc_ref(v_x_211_);
v___x_250_ = lp_llmlangLogosBinding_LLMLang_LogosQueryAdapter_evalLogosQuery(v_x_209_, v_a_248_, v_x_211_);
v_a_251_ = lean_ctor_get(v___x_250_, 0);
lean_inc(v_a_251_);
lean_dec_ref(v___x_250_);
v___x_252_ = lp_llmlangLogosBinding_LLMLang_LogosQueryAdapter_evalLogosQuery(v_x_209_, v_a_249_, v_x_211_);
v_a_253_ = lean_ctor_get(v___x_252_, 0);
v_isSharedCheck_261_ = !lean_is_exclusive(v___x_252_);
if (v_isSharedCheck_261_ == 0)
{
v___x_255_ = v___x_252_;
v_isShared_256_ = v_isSharedCheck_261_;
goto v_resetjp_254_;
}
else
{
lean_inc(v_a_253_);
lean_dec(v___x_252_);
v___x_255_ = lean_box(0);
v_isShared_256_ = v_isSharedCheck_261_;
goto v_resetjp_254_;
}
v_resetjp_254_:
{
lean_object* v___x_257_; lean_object* v___x_259_; 
v___x_257_ = lean_int_sub(v_a_251_, v_a_253_);
lean_dec(v_a_253_);
lean_dec(v_a_251_);
if (v_isShared_256_ == 0)
{
lean_ctor_set(v___x_255_, 0, v___x_257_);
v___x_259_ = v___x_255_;
goto v_reusejp_258_;
}
else
{
lean_object* v_reuseFailAlloc_260_; 
v_reuseFailAlloc_260_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v_reuseFailAlloc_260_, 0, v___x_257_);
v___x_259_ = v_reuseFailAlloc_260_;
goto v_reusejp_258_;
}
v_reusejp_258_:
{
return v___x_259_;
}
}
}
case 8:
{
lean_object* v_a_262_; lean_object* v_a_263_; lean_object* v___x_264_; lean_object* v_a_265_; lean_object* v___x_266_; lean_object* v_a_267_; lean_object* v___x_269_; uint8_t v_isShared_270_; uint8_t v_isSharedCheck_275_; 
v_a_262_ = lean_ctor_get(v_x_210_, 0);
lean_inc_ref(v_a_262_);
v_a_263_ = lean_ctor_get(v_x_210_, 1);
lean_inc_ref(v_a_263_);
lean_dec_ref_known(v_x_210_, 2);
lean_inc_ref(v_x_211_);
v___x_264_ = lp_llmlangLogosBinding_LLMLang_LogosQueryAdapter_evalLogosQuery(v_x_209_, v_a_262_, v_x_211_);
v_a_265_ = lean_ctor_get(v___x_264_, 0);
lean_inc(v_a_265_);
lean_dec_ref(v___x_264_);
v___x_266_ = lp_llmlangLogosBinding_LLMLang_LogosQueryAdapter_evalLogosQuery(v_x_209_, v_a_263_, v_x_211_);
v_a_267_ = lean_ctor_get(v___x_266_, 0);
v_isSharedCheck_275_ = !lean_is_exclusive(v___x_266_);
if (v_isSharedCheck_275_ == 0)
{
v___x_269_ = v___x_266_;
v_isShared_270_ = v_isSharedCheck_275_;
goto v_resetjp_268_;
}
else
{
lean_inc(v_a_267_);
lean_dec(v___x_266_);
v___x_269_ = lean_box(0);
v_isShared_270_ = v_isSharedCheck_275_;
goto v_resetjp_268_;
}
v_resetjp_268_:
{
lean_object* v___x_271_; lean_object* v___x_273_; 
v___x_271_ = lean_int_mul(v_a_265_, v_a_267_);
lean_dec(v_a_267_);
lean_dec(v_a_265_);
if (v_isShared_270_ == 0)
{
lean_ctor_set(v___x_269_, 0, v___x_271_);
v___x_273_ = v___x_269_;
goto v_reusejp_272_;
}
else
{
lean_object* v_reuseFailAlloc_274_; 
v_reuseFailAlloc_274_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v_reuseFailAlloc_274_, 0, v___x_271_);
v___x_273_ = v_reuseFailAlloc_274_;
goto v_reusejp_272_;
}
v_reusejp_272_:
{
return v___x_273_;
}
}
}
default: 
{
lean_object* v_a_276_; lean_object* v_a_277_; lean_object* v_a_278_; uint8_t v___x_279_; lean_object* v___x_280_; uint8_t v_a_281_; 
v_a_276_ = lean_ctor_get(v_x_210_, 0);
lean_inc_ref(v_a_276_);
v_a_277_ = lean_ctor_get(v_x_210_, 1);
lean_inc_ref(v_a_277_);
v_a_278_ = lean_ctor_get(v_x_210_, 2);
lean_inc_ref(v_a_278_);
lean_dec_ref_known(v_x_210_, 3);
v___x_279_ = 1;
lean_inc_ref(v_x_211_);
v___x_280_ = lp_llmlangLogosBinding_LLMLang_LogosQueryAdapter_evalLogosQuery(v___x_279_, v_a_276_, v_x_211_);
v_a_281_ = lean_ctor_get_uint8(v___x_280_, 0);
lean_dec_ref(v___x_280_);
if (v_a_281_ == 0)
{
lean_dec_ref(v_a_277_);
v_x_210_ = v_a_278_;
goto _start;
}
else
{
lean_dec_ref(v_a_278_);
v_x_210_ = v_a_277_;
goto _start;
}
}
}
}
else
{
switch(lean_obj_tag(v_x_210_))
{
case 1:
{
uint8_t v_a_284_; lean_object* v___x_286_; uint8_t v_isShared_287_; uint8_t v_isSharedCheck_291_; 
lean_dec_ref(v_x_211_);
v_a_284_ = lean_ctor_get_uint8(v_x_210_, 0);
v_isSharedCheck_291_ = !lean_is_exclusive(v_x_210_);
if (v_isSharedCheck_291_ == 0)
{
v___x_286_ = v_x_210_;
v_isShared_287_ = v_isSharedCheck_291_;
goto v_resetjp_285_;
}
else
{
lean_dec(v_x_210_);
v___x_286_ = lean_box(0);
v_isShared_287_ = v_isSharedCheck_291_;
goto v_resetjp_285_;
}
v_resetjp_285_:
{
lean_object* v___x_289_; 
if (v_isShared_287_ == 0)
{
v___x_289_ = v___x_286_;
goto v_reusejp_288_;
}
else
{
lean_object* v_reuseFailAlloc_290_; 
v_reuseFailAlloc_290_ = lean_alloc_ctor(1, 0, 1);
lean_ctor_set_uint8(v_reuseFailAlloc_290_, 0, v_a_284_);
v___x_289_ = v_reuseFailAlloc_290_;
goto v_reusejp_288_;
}
v_reusejp_288_:
{
return v___x_289_;
}
}
}
case 3:
{
lean_object* v_a_292_; lean_object* v___x_293_; lean_object* v___x_294_; 
v_a_292_ = lean_ctor_get(v_x_210_, 0);
lean_inc_ref(v_a_292_);
lean_dec_ref_known(v_x_210_, 1);
v___x_293_ = lean_box(v_x_209_);
v___x_294_ = lean_apply_2(v_x_211_, v_a_292_, v___x_293_);
return v___x_294_;
}
case 4:
{
lean_object* v_a_295_; lean_object* v___x_296_; uint8_t v_a_297_; 
v_a_295_ = lean_ctor_get(v_x_210_, 0);
lean_inc_ref(v_a_295_);
lean_dec_ref_known(v_x_210_, 1);
v___x_296_ = lp_llmlangLogosBinding_LLMLang_LogosQueryAdapter_evalLogosQuery(v_x_209_, v_a_295_, v_x_211_);
v_a_297_ = lean_ctor_get_uint8(v___x_296_, 0);
lean_dec_ref(v___x_296_);
if (v_a_297_ == 0)
{
lean_object* v___x_298_; 
v___x_298_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_LogosQueryAdapter_evalLogosQuery___closed__0));
return v___x_298_;
}
else
{
lean_object* v___x_299_; 
v___x_299_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_LogosQueryAdapter_evalLogosQuery___closed__1));
return v___x_299_;
}
}
case 9:
{
lean_object* v_a_300_; lean_object* v_a_301_; uint8_t v___x_302_; lean_object* v___x_303_; lean_object* v_a_304_; lean_object* v___x_305_; lean_object* v_a_306_; uint8_t v___x_307_; lean_object* v___x_308_; 
v_a_300_ = lean_ctor_get(v_x_210_, 0);
lean_inc_ref(v_a_300_);
v_a_301_ = lean_ctor_get(v_x_210_, 1);
lean_inc_ref(v_a_301_);
lean_dec_ref_known(v_x_210_, 2);
v___x_302_ = 0;
lean_inc_ref(v_x_211_);
v___x_303_ = lp_llmlangLogosBinding_LLMLang_LogosQueryAdapter_evalLogosQuery(v___x_302_, v_a_300_, v_x_211_);
v_a_304_ = lean_ctor_get(v___x_303_, 0);
lean_inc(v_a_304_);
lean_dec_ref(v___x_303_);
v___x_305_ = lp_llmlangLogosBinding_LLMLang_LogosQueryAdapter_evalLogosQuery(v___x_302_, v_a_301_, v_x_211_);
v_a_306_ = lean_ctor_get(v___x_305_, 0);
lean_inc(v_a_306_);
lean_dec_ref(v___x_305_);
v___x_307_ = lean_int_dec_eq(v_a_304_, v_a_306_);
lean_dec(v_a_306_);
lean_dec(v_a_304_);
v___x_308_ = lean_alloc_ctor(1, 0, 1);
lean_ctor_set_uint8(v___x_308_, 0, v___x_307_);
return v___x_308_;
}
case 10:
{
lean_object* v_a_309_; lean_object* v_a_310_; lean_object* v___x_311_; uint8_t v_a_312_; lean_object* v___x_313_; uint8_t v_a_314_; 
v_a_309_ = lean_ctor_get(v_x_210_, 0);
lean_inc_ref(v_a_309_);
v_a_310_ = lean_ctor_get(v_x_210_, 1);
lean_inc_ref(v_a_310_);
lean_dec_ref_known(v_x_210_, 2);
lean_inc_ref(v_x_211_);
v___x_311_ = lp_llmlangLogosBinding_LLMLang_LogosQueryAdapter_evalLogosQuery(v_x_209_, v_a_309_, v_x_211_);
v_a_312_ = lean_ctor_get_uint8(v___x_311_, 0);
v___x_313_ = lp_llmlangLogosBinding_LLMLang_LogosQueryAdapter_evalLogosQuery(v_x_209_, v_a_310_, v_x_211_);
v_a_314_ = lean_ctor_get_uint8(v___x_313_, 0);
if (v_a_314_ == 0)
{
lean_dec_ref(v___x_311_);
if (v_a_312_ == 0)
{
lean_object* v___x_315_; 
lean_dec_ref(v___x_313_);
v___x_315_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_LogosQueryAdapter_evalLogosQuery___closed__0));
return v___x_315_;
}
else
{
return v___x_313_;
}
}
else
{
lean_dec_ref(v___x_313_);
return v___x_311_;
}
}
case 11:
{
lean_object* v_a_316_; lean_object* v_a_317_; uint8_t v___x_318_; lean_object* v___x_319_; lean_object* v_a_320_; lean_object* v___x_321_; lean_object* v_a_322_; uint8_t v___x_323_; lean_object* v___x_324_; 
v_a_316_ = lean_ctor_get(v_x_210_, 0);
lean_inc_ref(v_a_316_);
v_a_317_ = lean_ctor_get(v_x_210_, 1);
lean_inc_ref(v_a_317_);
lean_dec_ref_known(v_x_210_, 2);
v___x_318_ = 0;
lean_inc_ref(v_x_211_);
v___x_319_ = lp_llmlangLogosBinding_LLMLang_LogosQueryAdapter_evalLogosQuery(v___x_318_, v_a_316_, v_x_211_);
v_a_320_ = lean_ctor_get(v___x_319_, 0);
lean_inc(v_a_320_);
lean_dec_ref(v___x_319_);
v___x_321_ = lp_llmlangLogosBinding_LLMLang_LogosQueryAdapter_evalLogosQuery(v___x_318_, v_a_317_, v_x_211_);
v_a_322_ = lean_ctor_get(v___x_321_, 0);
lean_inc(v_a_322_);
lean_dec_ref(v___x_321_);
v___x_323_ = lean_int_dec_lt(v_a_320_, v_a_322_);
lean_dec(v_a_322_);
lean_dec(v_a_320_);
v___x_324_ = lean_alloc_ctor(1, 0, 1);
lean_ctor_set_uint8(v___x_324_, 0, v___x_323_);
return v___x_324_;
}
case 12:
{
lean_object* v_a_325_; lean_object* v_a_326_; uint8_t v___x_327_; lean_object* v___x_328_; lean_object* v_a_329_; lean_object* v___x_330_; lean_object* v_a_331_; uint8_t v___x_332_; lean_object* v___x_333_; 
v_a_325_ = lean_ctor_get(v_x_210_, 0);
lean_inc_ref(v_a_325_);
v_a_326_ = lean_ctor_get(v_x_210_, 1);
lean_inc_ref(v_a_326_);
lean_dec_ref_known(v_x_210_, 2);
v___x_327_ = 0;
lean_inc_ref(v_x_211_);
v___x_328_ = lp_llmlangLogosBinding_LLMLang_LogosQueryAdapter_evalLogosQuery(v___x_327_, v_a_325_, v_x_211_);
v_a_329_ = lean_ctor_get(v___x_328_, 0);
lean_inc(v_a_329_);
lean_dec_ref(v___x_328_);
v___x_330_ = lp_llmlangLogosBinding_LLMLang_LogosQueryAdapter_evalLogosQuery(v___x_327_, v_a_326_, v_x_211_);
v_a_331_ = lean_ctor_get(v___x_330_, 0);
lean_inc(v_a_331_);
lean_dec_ref(v___x_330_);
v___x_332_ = lean_int_dec_le(v_a_329_, v_a_331_);
lean_dec(v_a_331_);
lean_dec(v_a_329_);
v___x_333_ = lean_alloc_ctor(1, 0, 1);
lean_ctor_set_uint8(v___x_333_, 0, v___x_332_);
return v___x_333_;
}
case 13:
{
lean_object* v_a_334_; lean_object* v___x_335_; uint8_t v___x_336_; lean_object* v___x_337_; 
v_a_334_ = lean_ctor_get(v_x_210_, 0);
lean_inc(v_a_334_);
lean_dec_ref_known(v_x_210_, 1);
v___x_335_ = lp_llmlangLogosBinding_LLMLang_LogosQueryAdapter_evalLogosQueryList(v_a_334_, v_x_211_);
v___x_336_ = l_List_all___at___00List_and_spec__0(v___x_335_);
lean_dec(v___x_335_);
v___x_337_ = lean_alloc_ctor(1, 0, 1);
lean_ctor_set_uint8(v___x_337_, 0, v___x_336_);
return v___x_337_;
}
case 14:
{
lean_object* v_a_338_; lean_object* v___x_339_; uint8_t v___x_340_; lean_object* v___x_341_; 
v_a_338_ = lean_ctor_get(v_x_210_, 0);
lean_inc(v_a_338_);
lean_dec_ref_known(v_x_210_, 1);
v___x_339_ = lp_llmlangLogosBinding_LLMLang_LogosQueryAdapter_evalLogosQueryList(v_a_338_, v_x_211_);
v___x_340_ = l_List_any___at___00List_or_spec__0(v___x_339_);
lean_dec(v___x_339_);
v___x_341_ = lean_alloc_ctor(1, 0, 1);
lean_ctor_set_uint8(v___x_341_, 0, v___x_340_);
return v___x_341_;
}
default: 
{
lean_object* v_a_342_; lean_object* v_a_343_; lean_object* v_a_344_; lean_object* v___x_345_; uint8_t v_a_346_; 
v_a_342_ = lean_ctor_get(v_x_210_, 0);
lean_inc_ref(v_a_342_);
v_a_343_ = lean_ctor_get(v_x_210_, 1);
lean_inc_ref(v_a_343_);
v_a_344_ = lean_ctor_get(v_x_210_, 2);
lean_inc_ref(v_a_344_);
lean_dec_ref_known(v_x_210_, 3);
lean_inc_ref(v_x_211_);
v___x_345_ = lp_llmlangLogosBinding_LLMLang_LogosQueryAdapter_evalLogosQuery(v_x_209_, v_a_342_, v_x_211_);
v_a_346_ = lean_ctor_get_uint8(v___x_345_, 0);
lean_dec_ref(v___x_345_);
if (v_a_346_ == 0)
{
lean_dec_ref(v_a_343_);
v_x_210_ = v_a_344_;
goto _start;
}
else
{
lean_dec_ref(v_a_344_);
v_x_210_ = v_a_343_;
goto _start;
}
}
}
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosQueryAdapter_evalLogosQueryList(lean_object* v_x_349_, lean_object* v_x_350_){
_start:
{
if (lean_obj_tag(v_x_349_) == 0)
{
lean_object* v___x_351_; 
lean_dec_ref(v_x_350_);
v___x_351_ = lean_box(0);
return v___x_351_;
}
else
{
lean_object* v_head_352_; lean_object* v_tail_353_; lean_object* v___x_355_; uint8_t v_isShared_356_; uint8_t v_isSharedCheck_365_; 
v_head_352_ = lean_ctor_get(v_x_349_, 0);
v_tail_353_ = lean_ctor_get(v_x_349_, 1);
v_isSharedCheck_365_ = !lean_is_exclusive(v_x_349_);
if (v_isSharedCheck_365_ == 0)
{
v___x_355_ = v_x_349_;
v_isShared_356_ = v_isSharedCheck_365_;
goto v_resetjp_354_;
}
else
{
lean_inc(v_tail_353_);
lean_inc(v_head_352_);
lean_dec(v_x_349_);
v___x_355_ = lean_box(0);
v_isShared_356_ = v_isSharedCheck_365_;
goto v_resetjp_354_;
}
v_resetjp_354_:
{
uint8_t v___x_357_; lean_object* v___x_358_; uint8_t v_a_359_; lean_object* v___x_360_; lean_object* v___x_361_; lean_object* v___x_363_; 
v___x_357_ = 1;
lean_inc_ref(v_x_350_);
v___x_358_ = lp_llmlangLogosBinding_LLMLang_LogosQueryAdapter_evalLogosQuery(v___x_357_, v_head_352_, v_x_350_);
v_a_359_ = lean_ctor_get_uint8(v___x_358_, 0);
lean_dec_ref(v___x_358_);
v___x_360_ = lp_llmlangLogosBinding_LLMLang_LogosQueryAdapter_evalLogosQueryList(v_tail_353_, v_x_350_);
v___x_361_ = lean_box(v_a_359_);
if (v_isShared_356_ == 0)
{
lean_ctor_set(v___x_355_, 1, v___x_360_);
lean_ctor_set(v___x_355_, 0, v___x_361_);
v___x_363_ = v___x_355_;
goto v_reusejp_362_;
}
else
{
lean_object* v_reuseFailAlloc_364_; 
v_reuseFailAlloc_364_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v_reuseFailAlloc_364_, 0, v___x_361_);
lean_ctor_set(v_reuseFailAlloc_364_, 1, v___x_360_);
v___x_363_ = v_reuseFailAlloc_364_;
goto v_reusejp_362_;
}
v_reusejp_362_:
{
return v___x_363_;
}
}
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosQueryAdapter_evalLogosQuery___boxed(lean_object* v_x_366_, lean_object* v_x_367_, lean_object* v_x_368_){
_start:
{
uint8_t v_x_859__boxed_369_; lean_object* v_res_370_; 
v_x_859__boxed_369_ = lean_unbox(v_x_366_);
v_res_370_ = lp_llmlangLogosBinding_LLMLang_LogosQueryAdapter_evalLogosQuery(v_x_859__boxed_369_, v_x_367_, v_x_368_);
return v_res_370_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_LogosQueryAdapter_evalLogosQuerySigma(lean_object* v_query_371_, lean_object* v_env_372_){
_start:
{
lean_object* v_fst_373_; lean_object* v_snd_374_; uint8_t v___x_375_; lean_object* v___x_376_; 
v_fst_373_ = lean_ctor_get(v_query_371_, 0);
lean_inc(v_fst_373_);
v_snd_374_ = lean_ctor_get(v_query_371_, 1);
lean_inc(v_snd_374_);
lean_dec_ref(v_query_371_);
v___x_375_ = lean_unbox(v_fst_373_);
lean_dec(v_fst_373_);
v___x_376_ = lp_llmlangLogosBinding_LLMLang_LogosQueryAdapter_evalLogosQuery(v___x_375_, v_snd_374_, v_env_372_);
return v___x_376_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_LogosQueryAdapter_0__LLMLang_SourceQuerySemantics_asInt_match__1_splitter___redArg(lean_object* v_x_377_, lean_object* v_h__1_378_){
_start:
{
lean_object* v_a_379_; lean_object* v___x_380_; 
v_a_379_ = lean_ctor_get(v_x_377_, 0);
lean_inc(v_a_379_);
lean_dec_ref(v_x_377_);
v___x_380_ = lean_apply_1(v_h__1_378_, v_a_379_);
return v___x_380_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_LogosQueryAdapter_0__LLMLang_SourceQuerySemantics_asInt_match__1_splitter(lean_object* v_motive_381_, lean_object* v_x_382_, lean_object* v_h__1_383_){
_start:
{
lean_object* v_a_384_; lean_object* v___x_385_; 
v_a_384_ = lean_ctor_get(v_x_382_, 0);
lean_inc(v_a_384_);
lean_dec_ref(v_x_382_);
v___x_385_ = lean_apply_1(v_h__1_383_, v_a_384_);
return v___x_385_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_LogosQueryAdapter_0__LLMLang_SourceQuerySemantics_asBool_match__1_splitter___redArg(lean_object* v_x_386_, lean_object* v_h__1_387_){
_start:
{
uint8_t v_a_388_; lean_object* v___x_389_; lean_object* v___x_390_; 
v_a_388_ = lean_ctor_get_uint8(v_x_386_, 0);
v___x_389_ = lean_box(v_a_388_);
v___x_390_ = lean_apply_1(v_h__1_387_, v___x_389_);
return v___x_390_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_LogosQueryAdapter_0__LLMLang_SourceQuerySemantics_asBool_match__1_splitter___redArg___boxed(lean_object* v_x_391_, lean_object* v_h__1_392_){
_start:
{
lean_object* v_res_393_; 
v_res_393_ = lp_llmlangLogosBinding___private_LogosQueryAdapter_0__LLMLang_SourceQuerySemantics_asBool_match__1_splitter___redArg(v_x_391_, v_h__1_392_);
lean_dec_ref(v_x_391_);
return v_res_393_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_LogosQueryAdapter_0__LLMLang_SourceQuerySemantics_asBool_match__1_splitter(lean_object* v_motive_394_, lean_object* v_x_395_, lean_object* v_h__1_396_){
_start:
{
uint8_t v_a_397_; lean_object* v___x_398_; lean_object* v___x_399_; 
v_a_397_ = lean_ctor_get_uint8(v_x_395_, 0);
v___x_398_ = lean_box(v_a_397_);
v___x_399_ = lean_apply_1(v_h__1_396_, v___x_398_);
return v___x_399_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_LogosQueryAdapter_0__LLMLang_SourceQuerySemantics_asBool_match__1_splitter___boxed(lean_object* v_motive_400_, lean_object* v_x_401_, lean_object* v_h__1_402_){
_start:
{
lean_object* v_res_403_; 
v_res_403_ = lp_llmlangLogosBinding___private_LogosQueryAdapter_0__LLMLang_SourceQuerySemantics_asBool_match__1_splitter(v_motive_400_, v_x_401_, v_h__1_402_);
lean_dec_ref(v_x_401_);
return v_res_403_;
}
}
lean_object* initialize_Init(uint8_t builtin);
lean_object* initialize_Init(uint8_t builtin);
lean_object* initialize_llmlangLogosBinding_QfLiaQuery(uint8_t builtin);
lean_object* initialize_llmlangLogosBinding_CheckedSourceSemantics(uint8_t builtin);
void lean_initialize_runtime_module();
static bool _G_initialized = false;
LEAN_EXPORT lean_object* initialize_llmlangLogosBinding_LogosQueryAdapter(uint8_t builtin) {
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
res = initialize_llmlangLogosBinding_QfLiaQuery(builtin);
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
