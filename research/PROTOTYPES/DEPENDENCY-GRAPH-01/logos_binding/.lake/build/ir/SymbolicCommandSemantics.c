// Lean compiler output
// Module: SymbolicCommandSemantics
// Imports: public import Init public meta import Init public import SourceCommandSemantics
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
lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_evalQuery(uint8_t, lean_object*, lean_object*);
uint8_t lean_nat_dec_eq(lean_object*, lean_object*);
uint8_t lp_llmlangLogosBinding_List_elem___at___00LLMLang_SourceCommandSemantics_Command_check_spec__0(lean_object*, lean_object*);
lean_object* lp_llmlangLogosBinding_List_find_x3f___at___00LLMLang_SourceSyntax_lookupDeclaration_spec__0(lean_object*, lean_object*);
lean_object* lp_llmlangLogosBinding_LLMLang_SourceSyntax_SourceScope_resolveRead(lean_object*, lean_object*);
lean_object* lean_obj_tag_nat(lean_object*);
lean_object* lean_nat_to_int(lean_object*);
lean_object* lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_translateExpr(uint8_t, lean_object*);
lean_object* lean_mk_empty_array_with_capacity(lean_object*);
lean_object* lean_array_to_list(lean_object*);
lean_object* l_List_foldl___at___00Array_appendList_spec__0___redArg(lean_object*, lean_object*);
lean_object* l_List_appendTR___redArg(lean_object*, lean_object*);
uint8_t lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableWellFormed__1(lean_object*);
lean_object* lp_llmlangLogosBinding_LLMLang_SourceCommandSemantics_Command_check(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SymbolicCommandSemantics_substitute___redArg(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SymbolicCommandSemantics_substitute(lean_object*, uint8_t, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SymbolicCommandSemantics_substitute___boxed(lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SymbolicCommandSemantics_0__LLMLang_SymbolicCommandSemantics_initialSymbol(lean_object*, uint8_t);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SymbolicCommandSemantics_0__LLMLang_SymbolicCommandSemantics_initialSymbol___boxed(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SymbolicCommandSemantics_SymbolicState_initial___lam__0(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SymbolicCommandSemantics_SymbolicState_initial___lam__0___boxed(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SymbolicCommandSemantics_SymbolicState_initial(lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SymbolicCommandSemantics_SymbolicState_denote___lam__0(lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SymbolicCommandSemantics_SymbolicState_denote(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SymbolicCommandSemantics_0__LLMLang_CheckedSourceSemantics_RuntimeEnv_lookup_match__1_splitter___redArg(lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SymbolicCommandSemantics_0__LLMLang_CheckedSourceSemantics_RuntimeEnv_lookup_match__1_splitter(lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SymbolicCommandSemantics_0__LLMLang_SymbolicCommandSemantics_SymbolicState_lookupTerm(lean_object*, lean_object*, uint8_t);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SymbolicCommandSemantics_0__LLMLang_SymbolicCommandSemantics_SymbolicState_lookupTerm___boxed(lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SymbolicCommandSemantics_0__LLMLang_SymbolicCommandSemantics_SymbolicState_readTerm(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SymbolicCommandSemantics_0__LLMLang_SymbolicCommandSemantics_SymbolicState_readTerm___boxed(lean_object*, lean_object*);
static lean_once_cell_t lp_llmlangLogosBinding___private_SymbolicCommandSemantics_0__LLMLang_SymbolicCommandSemantics_defaultTerm___closed__0_once = LEAN_ONCE_CELL_INITIALIZER;
static lean_object* lp_llmlangLogosBinding___private_SymbolicCommandSemantics_0__LLMLang_SymbolicCommandSemantics_defaultTerm___closed__0;
static lean_once_cell_t lp_llmlangLogosBinding___private_SymbolicCommandSemantics_0__LLMLang_SymbolicCommandSemantics_defaultTerm___closed__1_once = LEAN_ONCE_CELL_INITIALIZER;
static lean_object* lp_llmlangLogosBinding___private_SymbolicCommandSemantics_0__LLMLang_SymbolicCommandSemantics_defaultTerm___closed__1;
static const lean_ctor_object lp_llmlangLogosBinding___private_SymbolicCommandSemantics_0__LLMLang_SymbolicCommandSemantics_defaultTerm___closed__2_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*0 + 8, .m_other = 0, .m_tag = 1}, .m_objs = {LEAN_SCALAR_PTR_LITERAL(0, 0, 0, 0, 0, 0, 0, 0)}};
static const lean_object* lp_llmlangLogosBinding___private_SymbolicCommandSemantics_0__LLMLang_SymbolicCommandSemantics_defaultTerm___closed__2 = (const lean_object*)&lp_llmlangLogosBinding___private_SymbolicCommandSemantics_0__LLMLang_SymbolicCommandSemantics_defaultTerm___closed__2_value;
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SymbolicCommandSemantics_0__LLMLang_SymbolicCommandSemantics_defaultTerm(uint8_t);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SymbolicCommandSemantics_0__LLMLang_SymbolicCommandSemantics_defaultTerm___boxed(lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SymbolicCommandSemantics_SymbolicState_lowerSlot(lean_object*, lean_object*, uint8_t);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SymbolicCommandSemantics_SymbolicState_lowerSlot___boxed(lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SymbolicCommandSemantics_0__LLMLang_SymbolicCommandSemantics_SymbolicState_bindings(lean_object*, lean_object*, uint8_t);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SymbolicCommandSemantics_0__LLMLang_SymbolicCommandSemantics_SymbolicState_bindings___boxed(lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SymbolicCommandSemantics_SymbolicState_lower(uint8_t, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SymbolicCommandSemantics_SymbolicState_lower___boxed(lean_object*, lean_object*, lean_object*);
LEAN_EXPORT uint8_t lp_llmlangLogosBinding_List_all___at___00LLMLang_SymbolicCommandSemantics_guardsHold_spec__0(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_all___at___00LLMLang_SymbolicCommandSemantics_guardsHold_spec__0___boxed(lean_object*, lean_object*);
LEAN_EXPORT uint8_t lp_llmlangLogosBinding_LLMLang_SymbolicCommandSemantics_guardsHold(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SymbolicCommandSemantics_guardsHold___boxed(lean_object*, lean_object*);
LEAN_EXPORT uint8_t lp_llmlangLogosBinding_LLMLang_SymbolicCommandSemantics_SymbolicState_active(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SymbolicCommandSemantics_SymbolicState_active___boxed(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SymbolicCommandSemantics_0__LLMLang_SymbolicCommandSemantics_SymbolicState_assume(lean_object*, lean_object*, uint8_t);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SymbolicCommandSemantics_0__LLMLang_SymbolicCommandSemantics_SymbolicState_assume___boxed(lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SymbolicCommandSemantics_0__LLMLang_SymbolicCommandSemantics_SymbolicState_write___lam__0(lean_object*, lean_object*, uint8_t, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SymbolicCommandSemantics_0__LLMLang_SymbolicCommandSemantics_SymbolicState_write___lam__0___boxed(lean_object*, lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SymbolicCommandSemantics_0__LLMLang_SymbolicCommandSemantics_SymbolicState_write(uint8_t, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SymbolicCommandSemantics_0__LLMLang_SymbolicCommandSemantics_SymbolicState_write___boxed(lean_object*, lean_object*, lean_object*, lean_object*);
static const lean_array_object lp_llmlangLogosBinding___private_SymbolicCommandSemantics_0__LLMLang_SymbolicCommandSemantics_executeSymbolically___closed__0_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_array_object) + sizeof(void*)*0, .m_other = 0, .m_tag = 246}, .m_size = 0, .m_capacity = 0, .m_data = {}};
static const lean_object* lp_llmlangLogosBinding___private_SymbolicCommandSemantics_0__LLMLang_SymbolicCommandSemantics_executeSymbolically___closed__0 = (const lean_object*)&lp_llmlangLogosBinding___private_SymbolicCommandSemantics_0__LLMLang_SymbolicCommandSemantics_executeSymbolically___closed__0_value;
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SymbolicCommandSemantics_0__LLMLang_SymbolicCommandSemantics_executeSymbolically(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_Init_Data_List_Impl_0__List_flatMapTR_go___at___00__private_SymbolicCommandSemantics_0__LLMLang_SymbolicCommandSemantics_executeSymbolically_spec__0(lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SymbolicCommandSemantics_translateCommands(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SymbolicCommandSemantics_substitute___redArg(lean_object* v_bindings_1_, lean_object* v_x_2_){
_start:
{
switch(lean_obj_tag(v_x_2_))
{
case 2:
{
lean_object* v_a_3_; uint8_t v___x_4_; lean_object* v___x_5_; lean_object* v___x_6_; 
v_a_3_ = lean_ctor_get(v_x_2_, 0);
lean_inc_ref(v_a_3_);
lean_dec_ref_known(v_x_2_, 1);
v___x_4_ = 0;
v___x_5_ = lean_box(v___x_4_);
v___x_6_ = lean_apply_2(v_bindings_1_, v_a_3_, v___x_5_);
return v___x_6_;
}
case 3:
{
lean_object* v_a_7_; uint8_t v___x_8_; lean_object* v___x_9_; lean_object* v___x_10_; 
v_a_7_ = lean_ctor_get(v_x_2_, 0);
lean_inc_ref(v_a_7_);
lean_dec_ref_known(v_x_2_, 1);
v___x_8_ = 1;
v___x_9_ = lean_box(v___x_8_);
v___x_10_ = lean_apply_2(v_bindings_1_, v_a_7_, v___x_9_);
return v___x_10_;
}
case 4:
{
lean_object* v_a_11_; lean_object* v___x_13_; uint8_t v_isShared_14_; uint8_t v_isSharedCheck_19_; 
v_a_11_ = lean_ctor_get(v_x_2_, 0);
v_isSharedCheck_19_ = !lean_is_exclusive(v_x_2_);
if (v_isSharedCheck_19_ == 0)
{
v___x_13_ = v_x_2_;
v_isShared_14_ = v_isSharedCheck_19_;
goto v_resetjp_12_;
}
else
{
lean_inc(v_a_11_);
lean_dec(v_x_2_);
v___x_13_ = lean_box(0);
v_isShared_14_ = v_isSharedCheck_19_;
goto v_resetjp_12_;
}
v_resetjp_12_:
{
lean_object* v___x_15_; lean_object* v___x_17_; 
v___x_15_ = lp_llmlangLogosBinding_LLMLang_SymbolicCommandSemantics_substitute___redArg(v_bindings_1_, v_a_11_);
if (v_isShared_14_ == 0)
{
lean_ctor_set(v___x_13_, 0, v___x_15_);
v___x_17_ = v___x_13_;
goto v_reusejp_16_;
}
else
{
lean_object* v_reuseFailAlloc_18_; 
v_reuseFailAlloc_18_ = lean_alloc_ctor(4, 1, 0);
lean_ctor_set(v_reuseFailAlloc_18_, 0, v___x_15_);
v___x_17_ = v_reuseFailAlloc_18_;
goto v_reusejp_16_;
}
v_reusejp_16_:
{
return v___x_17_;
}
}
}
case 5:
{
lean_object* v_a_20_; lean_object* v_a_21_; lean_object* v___x_23_; uint8_t v_isShared_24_; uint8_t v_isSharedCheck_30_; 
v_a_20_ = lean_ctor_get(v_x_2_, 0);
v_a_21_ = lean_ctor_get(v_x_2_, 1);
v_isSharedCheck_30_ = !lean_is_exclusive(v_x_2_);
if (v_isSharedCheck_30_ == 0)
{
v___x_23_ = v_x_2_;
v_isShared_24_ = v_isSharedCheck_30_;
goto v_resetjp_22_;
}
else
{
lean_inc(v_a_21_);
lean_inc(v_a_20_);
lean_dec(v_x_2_);
v___x_23_ = lean_box(0);
v_isShared_24_ = v_isSharedCheck_30_;
goto v_resetjp_22_;
}
v_resetjp_22_:
{
lean_object* v___x_25_; lean_object* v___x_26_; lean_object* v___x_28_; 
lean_inc_ref(v_bindings_1_);
v___x_25_ = lp_llmlangLogosBinding_LLMLang_SymbolicCommandSemantics_substitute___redArg(v_bindings_1_, v_a_20_);
v___x_26_ = lp_llmlangLogosBinding_LLMLang_SymbolicCommandSemantics_substitute___redArg(v_bindings_1_, v_a_21_);
if (v_isShared_24_ == 0)
{
lean_ctor_set(v___x_23_, 1, v___x_26_);
lean_ctor_set(v___x_23_, 0, v___x_25_);
v___x_28_ = v___x_23_;
goto v_reusejp_27_;
}
else
{
lean_object* v_reuseFailAlloc_29_; 
v_reuseFailAlloc_29_ = lean_alloc_ctor(5, 2, 0);
lean_ctor_set(v_reuseFailAlloc_29_, 0, v___x_25_);
lean_ctor_set(v_reuseFailAlloc_29_, 1, v___x_26_);
v___x_28_ = v_reuseFailAlloc_29_;
goto v_reusejp_27_;
}
v_reusejp_27_:
{
return v___x_28_;
}
}
}
case 6:
{
lean_object* v_a_31_; lean_object* v_a_32_; lean_object* v___x_34_; uint8_t v_isShared_35_; uint8_t v_isSharedCheck_41_; 
v_a_31_ = lean_ctor_get(v_x_2_, 0);
v_a_32_ = lean_ctor_get(v_x_2_, 1);
v_isSharedCheck_41_ = !lean_is_exclusive(v_x_2_);
if (v_isSharedCheck_41_ == 0)
{
v___x_34_ = v_x_2_;
v_isShared_35_ = v_isSharedCheck_41_;
goto v_resetjp_33_;
}
else
{
lean_inc(v_a_32_);
lean_inc(v_a_31_);
lean_dec(v_x_2_);
v___x_34_ = lean_box(0);
v_isShared_35_ = v_isSharedCheck_41_;
goto v_resetjp_33_;
}
v_resetjp_33_:
{
lean_object* v___x_36_; lean_object* v___x_37_; lean_object* v___x_39_; 
lean_inc_ref(v_bindings_1_);
v___x_36_ = lp_llmlangLogosBinding_LLMLang_SymbolicCommandSemantics_substitute___redArg(v_bindings_1_, v_a_31_);
v___x_37_ = lp_llmlangLogosBinding_LLMLang_SymbolicCommandSemantics_substitute___redArg(v_bindings_1_, v_a_32_);
if (v_isShared_35_ == 0)
{
lean_ctor_set(v___x_34_, 1, v___x_37_);
lean_ctor_set(v___x_34_, 0, v___x_36_);
v___x_39_ = v___x_34_;
goto v_reusejp_38_;
}
else
{
lean_object* v_reuseFailAlloc_40_; 
v_reuseFailAlloc_40_ = lean_alloc_ctor(6, 2, 0);
lean_ctor_set(v_reuseFailAlloc_40_, 0, v___x_36_);
lean_ctor_set(v_reuseFailAlloc_40_, 1, v___x_37_);
v___x_39_ = v_reuseFailAlloc_40_;
goto v_reusejp_38_;
}
v_reusejp_38_:
{
return v___x_39_;
}
}
}
case 7:
{
lean_object* v_a_42_; lean_object* v_a_43_; lean_object* v___x_45_; uint8_t v_isShared_46_; uint8_t v_isSharedCheck_51_; 
v_a_42_ = lean_ctor_get(v_x_2_, 0);
v_a_43_ = lean_ctor_get(v_x_2_, 1);
v_isSharedCheck_51_ = !lean_is_exclusive(v_x_2_);
if (v_isSharedCheck_51_ == 0)
{
v___x_45_ = v_x_2_;
v_isShared_46_ = v_isSharedCheck_51_;
goto v_resetjp_44_;
}
else
{
lean_inc(v_a_43_);
lean_inc(v_a_42_);
lean_dec(v_x_2_);
v___x_45_ = lean_box(0);
v_isShared_46_ = v_isSharedCheck_51_;
goto v_resetjp_44_;
}
v_resetjp_44_:
{
lean_object* v___x_47_; lean_object* v___x_49_; 
v___x_47_ = lp_llmlangLogosBinding_LLMLang_SymbolicCommandSemantics_substitute___redArg(v_bindings_1_, v_a_43_);
if (v_isShared_46_ == 0)
{
lean_ctor_set(v___x_45_, 1, v___x_47_);
v___x_49_ = v___x_45_;
goto v_reusejp_48_;
}
else
{
lean_object* v_reuseFailAlloc_50_; 
v_reuseFailAlloc_50_ = lean_alloc_ctor(7, 2, 0);
lean_ctor_set(v_reuseFailAlloc_50_, 0, v_a_42_);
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
case 8:
{
lean_object* v_a_52_; lean_object* v___x_54_; uint8_t v_isShared_55_; uint8_t v_isSharedCheck_60_; 
v_a_52_ = lean_ctor_get(v_x_2_, 0);
v_isSharedCheck_60_ = !lean_is_exclusive(v_x_2_);
if (v_isSharedCheck_60_ == 0)
{
v___x_54_ = v_x_2_;
v_isShared_55_ = v_isSharedCheck_60_;
goto v_resetjp_53_;
}
else
{
lean_inc(v_a_52_);
lean_dec(v_x_2_);
v___x_54_ = lean_box(0);
v_isShared_55_ = v_isSharedCheck_60_;
goto v_resetjp_53_;
}
v_resetjp_53_:
{
lean_object* v___x_56_; lean_object* v___x_58_; 
v___x_56_ = lp_llmlangLogosBinding_LLMLang_SymbolicCommandSemantics_substitute___redArg(v_bindings_1_, v_a_52_);
if (v_isShared_55_ == 0)
{
lean_ctor_set(v___x_54_, 0, v___x_56_);
v___x_58_ = v___x_54_;
goto v_reusejp_57_;
}
else
{
lean_object* v_reuseFailAlloc_59_; 
v_reuseFailAlloc_59_ = lean_alloc_ctor(8, 1, 0);
lean_ctor_set(v_reuseFailAlloc_59_, 0, v___x_56_);
v___x_58_ = v_reuseFailAlloc_59_;
goto v_reusejp_57_;
}
v_reusejp_57_:
{
return v___x_58_;
}
}
}
case 9:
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
lean_inc_ref(v_bindings_1_);
v___x_66_ = lp_llmlangLogosBinding_LLMLang_SymbolicCommandSemantics_substitute___redArg(v_bindings_1_, v_a_61_);
v___x_67_ = lp_llmlangLogosBinding_LLMLang_SymbolicCommandSemantics_substitute___redArg(v_bindings_1_, v_a_62_);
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
v_reuseFailAlloc_70_ = lean_alloc_ctor(9, 2, 0);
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
case 10:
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
lean_inc_ref(v_bindings_1_);
v___x_77_ = lp_llmlangLogosBinding_LLMLang_SymbolicCommandSemantics_substitute___redArg(v_bindings_1_, v_a_72_);
v___x_78_ = lp_llmlangLogosBinding_LLMLang_SymbolicCommandSemantics_substitute___redArg(v_bindings_1_, v_a_73_);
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
v_reuseFailAlloc_81_ = lean_alloc_ctor(10, 2, 0);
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
case 11:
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
lean_inc_ref(v_bindings_1_);
v___x_88_ = lp_llmlangLogosBinding_LLMLang_SymbolicCommandSemantics_substitute___redArg(v_bindings_1_, v_a_83_);
v___x_89_ = lp_llmlangLogosBinding_LLMLang_SymbolicCommandSemantics_substitute___redArg(v_bindings_1_, v_a_84_);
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
v_reuseFailAlloc_92_ = lean_alloc_ctor(11, 2, 0);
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
case 12:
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
lean_inc_ref(v_bindings_1_);
v___x_99_ = lp_llmlangLogosBinding_LLMLang_SymbolicCommandSemantics_substitute___redArg(v_bindings_1_, v_a_94_);
v___x_100_ = lp_llmlangLogosBinding_LLMLang_SymbolicCommandSemantics_substitute___redArg(v_bindings_1_, v_a_95_);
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
v_reuseFailAlloc_103_ = lean_alloc_ctor(12, 2, 0);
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
case 13:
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
lean_inc_ref(v_bindings_1_);
v___x_110_ = lp_llmlangLogosBinding_LLMLang_SymbolicCommandSemantics_substitute___redArg(v_bindings_1_, v_a_105_);
v___x_111_ = lp_llmlangLogosBinding_LLMLang_SymbolicCommandSemantics_substitute___redArg(v_bindings_1_, v_a_106_);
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
v_reuseFailAlloc_114_ = lean_alloc_ctor(13, 2, 0);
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
case 14:
{
lean_object* v_a_116_; lean_object* v_a_117_; lean_object* v___x_119_; uint8_t v_isShared_120_; uint8_t v_isSharedCheck_126_; 
v_a_116_ = lean_ctor_get(v_x_2_, 0);
v_a_117_ = lean_ctor_get(v_x_2_, 1);
v_isSharedCheck_126_ = !lean_is_exclusive(v_x_2_);
if (v_isSharedCheck_126_ == 0)
{
v___x_119_ = v_x_2_;
v_isShared_120_ = v_isSharedCheck_126_;
goto v_resetjp_118_;
}
else
{
lean_inc(v_a_117_);
lean_inc(v_a_116_);
lean_dec(v_x_2_);
v___x_119_ = lean_box(0);
v_isShared_120_ = v_isSharedCheck_126_;
goto v_resetjp_118_;
}
v_resetjp_118_:
{
lean_object* v___x_121_; lean_object* v___x_122_; lean_object* v___x_124_; 
lean_inc_ref(v_bindings_1_);
v___x_121_ = lp_llmlangLogosBinding_LLMLang_SymbolicCommandSemantics_substitute___redArg(v_bindings_1_, v_a_116_);
v___x_122_ = lp_llmlangLogosBinding_LLMLang_SymbolicCommandSemantics_substitute___redArg(v_bindings_1_, v_a_117_);
if (v_isShared_120_ == 0)
{
lean_ctor_set(v___x_119_, 1, v___x_122_);
lean_ctor_set(v___x_119_, 0, v___x_121_);
v___x_124_ = v___x_119_;
goto v_reusejp_123_;
}
else
{
lean_object* v_reuseFailAlloc_125_; 
v_reuseFailAlloc_125_ = lean_alloc_ctor(14, 2, 0);
lean_ctor_set(v_reuseFailAlloc_125_, 0, v___x_121_);
lean_ctor_set(v_reuseFailAlloc_125_, 1, v___x_122_);
v___x_124_ = v_reuseFailAlloc_125_;
goto v_reusejp_123_;
}
v_reusejp_123_:
{
return v___x_124_;
}
}
}
case 15:
{
lean_object* v_a_127_; lean_object* v_a_128_; lean_object* v_a_129_; lean_object* v___x_131_; uint8_t v_isShared_132_; uint8_t v_isSharedCheck_139_; 
v_a_127_ = lean_ctor_get(v_x_2_, 0);
v_a_128_ = lean_ctor_get(v_x_2_, 1);
v_a_129_ = lean_ctor_get(v_x_2_, 2);
v_isSharedCheck_139_ = !lean_is_exclusive(v_x_2_);
if (v_isSharedCheck_139_ == 0)
{
v___x_131_ = v_x_2_;
v_isShared_132_ = v_isSharedCheck_139_;
goto v_resetjp_130_;
}
else
{
lean_inc(v_a_129_);
lean_inc(v_a_128_);
lean_inc(v_a_127_);
lean_dec(v_x_2_);
v___x_131_ = lean_box(0);
v_isShared_132_ = v_isSharedCheck_139_;
goto v_resetjp_130_;
}
v_resetjp_130_:
{
lean_object* v___x_133_; lean_object* v___x_134_; lean_object* v___x_135_; lean_object* v___x_137_; 
lean_inc_ref_n(v_bindings_1_, 2);
v___x_133_ = lp_llmlangLogosBinding_LLMLang_SymbolicCommandSemantics_substitute___redArg(v_bindings_1_, v_a_127_);
v___x_134_ = lp_llmlangLogosBinding_LLMLang_SymbolicCommandSemantics_substitute___redArg(v_bindings_1_, v_a_128_);
v___x_135_ = lp_llmlangLogosBinding_LLMLang_SymbolicCommandSemantics_substitute___redArg(v_bindings_1_, v_a_129_);
if (v_isShared_132_ == 0)
{
lean_ctor_set(v___x_131_, 2, v___x_135_);
lean_ctor_set(v___x_131_, 1, v___x_134_);
lean_ctor_set(v___x_131_, 0, v___x_133_);
v___x_137_ = v___x_131_;
goto v_reusejp_136_;
}
else
{
lean_object* v_reuseFailAlloc_138_; 
v_reuseFailAlloc_138_ = lean_alloc_ctor(15, 3, 0);
lean_ctor_set(v_reuseFailAlloc_138_, 0, v___x_133_);
lean_ctor_set(v_reuseFailAlloc_138_, 1, v___x_134_);
lean_ctor_set(v_reuseFailAlloc_138_, 2, v___x_135_);
v___x_137_ = v_reuseFailAlloc_138_;
goto v_reusejp_136_;
}
v_reusejp_136_:
{
return v___x_137_;
}
}
}
case 16:
{
lean_object* v_a_140_; lean_object* v_a_141_; lean_object* v_a_142_; lean_object* v___x_144_; uint8_t v_isShared_145_; uint8_t v_isSharedCheck_152_; 
v_a_140_ = lean_ctor_get(v_x_2_, 0);
v_a_141_ = lean_ctor_get(v_x_2_, 1);
v_a_142_ = lean_ctor_get(v_x_2_, 2);
v_isSharedCheck_152_ = !lean_is_exclusive(v_x_2_);
if (v_isSharedCheck_152_ == 0)
{
v___x_144_ = v_x_2_;
v_isShared_145_ = v_isSharedCheck_152_;
goto v_resetjp_143_;
}
else
{
lean_inc(v_a_142_);
lean_inc(v_a_141_);
lean_inc(v_a_140_);
lean_dec(v_x_2_);
v___x_144_ = lean_box(0);
v_isShared_145_ = v_isSharedCheck_152_;
goto v_resetjp_143_;
}
v_resetjp_143_:
{
lean_object* v___x_146_; lean_object* v___x_147_; lean_object* v___x_148_; lean_object* v___x_150_; 
lean_inc_ref_n(v_bindings_1_, 2);
v___x_146_ = lp_llmlangLogosBinding_LLMLang_SymbolicCommandSemantics_substitute___redArg(v_bindings_1_, v_a_140_);
v___x_147_ = lp_llmlangLogosBinding_LLMLang_SymbolicCommandSemantics_substitute___redArg(v_bindings_1_, v_a_141_);
v___x_148_ = lp_llmlangLogosBinding_LLMLang_SymbolicCommandSemantics_substitute___redArg(v_bindings_1_, v_a_142_);
if (v_isShared_145_ == 0)
{
lean_ctor_set(v___x_144_, 2, v___x_148_);
lean_ctor_set(v___x_144_, 1, v___x_147_);
lean_ctor_set(v___x_144_, 0, v___x_146_);
v___x_150_ = v___x_144_;
goto v_reusejp_149_;
}
else
{
lean_object* v_reuseFailAlloc_151_; 
v_reuseFailAlloc_151_ = lean_alloc_ctor(16, 3, 0);
lean_ctor_set(v_reuseFailAlloc_151_, 0, v___x_146_);
lean_ctor_set(v_reuseFailAlloc_151_, 1, v___x_147_);
lean_ctor_set(v_reuseFailAlloc_151_, 2, v___x_148_);
v___x_150_ = v_reuseFailAlloc_151_;
goto v_reusejp_149_;
}
v_reusejp_149_:
{
return v___x_150_;
}
}
}
default: 
{
lean_dec_ref(v_bindings_1_);
return v_x_2_;
}
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SymbolicCommandSemantics_substitute(lean_object* v_bindings_153_, uint8_t v_x_154_, lean_object* v_x_155_){
_start:
{
lean_object* v___x_156_; 
v___x_156_ = lp_llmlangLogosBinding_LLMLang_SymbolicCommandSemantics_substitute___redArg(v_bindings_153_, v_x_155_);
return v___x_156_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SymbolicCommandSemantics_substitute___boxed(lean_object* v_bindings_157_, lean_object* v_x_158_, lean_object* v_x_159_){
_start:
{
uint8_t v_x_592__boxed_160_; lean_object* v_res_161_; 
v_x_592__boxed_160_ = lean_unbox(v_x_158_);
v_res_161_ = lp_llmlangLogosBinding_LLMLang_SymbolicCommandSemantics_substitute(v_bindings_157_, v_x_592__boxed_160_, v_x_159_);
return v_res_161_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SymbolicCommandSemantics_0__LLMLang_SymbolicCommandSemantics_initialSymbol(lean_object* v_name_162_, uint8_t v_x_163_){
_start:
{
if (v_x_163_ == 0)
{
lean_object* v___x_164_; 
v___x_164_ = lean_alloc_ctor(2, 1, 0);
lean_ctor_set(v___x_164_, 0, v_name_162_);
return v___x_164_;
}
else
{
lean_object* v___x_165_; 
v___x_165_ = lean_alloc_ctor(3, 1, 0);
lean_ctor_set(v___x_165_, 0, v_name_162_);
return v___x_165_;
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SymbolicCommandSemantics_0__LLMLang_SymbolicCommandSemantics_initialSymbol___boxed(lean_object* v_name_166_, lean_object* v_x_167_){
_start:
{
uint8_t v_x_18__boxed_168_; lean_object* v_res_169_; 
v_x_18__boxed_168_ = lean_unbox(v_x_167_);
v_res_169_ = lp_llmlangLogosBinding___private_SymbolicCommandSemantics_0__LLMLang_SymbolicCommandSemantics_initialSymbol(v_name_166_, v_x_18__boxed_168_);
return v_res_169_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SymbolicCommandSemantics_SymbolicState_initial___lam__0(lean_object* v_scope_170_, lean_object* v_id_171_){
_start:
{
lean_object* v_context_172_; lean_object* v_initialized_173_; lean_object* v___x_174_; 
v_context_172_ = lean_ctor_get(v_scope_170_, 0);
v_initialized_173_ = lean_ctor_get(v_scope_170_, 2);
v___x_174_ = lp_llmlangLogosBinding_List_find_x3f___at___00LLMLang_SourceSyntax_lookupDeclaration_spec__0(v_id_171_, v_context_172_);
if (lean_obj_tag(v___x_174_) == 0)
{
lean_object* v___x_175_; 
v___x_175_ = lean_box(0);
return v___x_175_;
}
else
{
lean_object* v_val_176_; lean_object* v___x_178_; uint8_t v_isShared_179_; uint8_t v_isSharedCheck_190_; 
v_val_176_ = lean_ctor_get(v___x_174_, 0);
v_isSharedCheck_190_ = !lean_is_exclusive(v___x_174_);
if (v_isSharedCheck_190_ == 0)
{
v___x_178_ = v___x_174_;
v_isShared_179_ = v_isSharedCheck_190_;
goto v_resetjp_177_;
}
else
{
lean_inc(v_val_176_);
lean_dec(v___x_174_);
v___x_178_ = lean_box(0);
v_isShared_179_ = v_isSharedCheck_190_;
goto v_resetjp_177_;
}
v_resetjp_177_:
{
uint8_t v___x_180_; 
v___x_180_ = lp_llmlangLogosBinding_List_elem___at___00LLMLang_SourceCommandSemantics_Command_check_spec__0(v_id_171_, v_initialized_173_);
if (v___x_180_ == 0)
{
lean_object* v___x_181_; 
lean_del_object(v___x_178_);
lean_dec(v_val_176_);
v___x_181_ = lean_box(0);
return v___x_181_;
}
else
{
lean_object* v_sourceName_182_; uint8_t v_sort_183_; lean_object* v___x_184_; lean_object* v___x_185_; lean_object* v___x_186_; lean_object* v___x_188_; 
v_sourceName_182_ = lean_ctor_get(v_val_176_, 1);
lean_inc_ref(v_sourceName_182_);
v_sort_183_ = lean_ctor_get_uint8(v_val_176_, sizeof(void*)*2 + 1);
lean_dec(v_val_176_);
v___x_184_ = lp_llmlangLogosBinding___private_SymbolicCommandSemantics_0__LLMLang_SymbolicCommandSemantics_initialSymbol(v_sourceName_182_, v_sort_183_);
v___x_185_ = lean_box(v_sort_183_);
v___x_186_ = lean_alloc_ctor(0, 2, 0);
lean_ctor_set(v___x_186_, 0, v___x_185_);
lean_ctor_set(v___x_186_, 1, v___x_184_);
if (v_isShared_179_ == 0)
{
lean_ctor_set(v___x_178_, 0, v___x_186_);
v___x_188_ = v___x_178_;
goto v_reusejp_187_;
}
else
{
lean_object* v_reuseFailAlloc_189_; 
v_reuseFailAlloc_189_ = lean_alloc_ctor(1, 1, 0);
lean_ctor_set(v_reuseFailAlloc_189_, 0, v___x_186_);
v___x_188_ = v_reuseFailAlloc_189_;
goto v_reusejp_187_;
}
v_reusejp_187_:
{
return v___x_188_;
}
}
}
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SymbolicCommandSemantics_SymbolicState_initial___lam__0___boxed(lean_object* v_scope_191_, lean_object* v_id_192_){
_start:
{
lean_object* v_res_193_; 
v_res_193_ = lp_llmlangLogosBinding_LLMLang_SymbolicCommandSemantics_SymbolicState_initial___lam__0(v_scope_191_, v_id_192_);
lean_dec(v_id_192_);
lean_dec_ref(v_scope_191_);
return v_res_193_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SymbolicCommandSemantics_SymbolicState_initial(lean_object* v_scope_194_){
_start:
{
lean_object* v___f_195_; lean_object* v___x_196_; lean_object* v___x_197_; 
lean_inc_ref(v_scope_194_);
v___f_195_ = lean_alloc_closure((void*)(lp_llmlangLogosBinding_LLMLang_SymbolicCommandSemantics_SymbolicState_initial___lam__0___boxed), 2, 1);
lean_closure_set(v___f_195_, 0, v_scope_194_);
v___x_196_ = lean_box(0);
v___x_197_ = lean_alloc_ctor(0, 3, 0);
lean_ctor_set(v___x_197_, 0, v_scope_194_);
lean_ctor_set(v___x_197_, 1, v___f_195_);
lean_ctor_set(v___x_197_, 2, v___x_196_);
return v___x_197_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SymbolicCommandSemantics_SymbolicState_denote___lam__0(lean_object* v_slots_198_, lean_object* v_valuation_199_, lean_object* v_id_200_){
_start:
{
lean_object* v___x_201_; 
v___x_201_ = lean_apply_1(v_slots_198_, v_id_200_);
if (lean_obj_tag(v___x_201_) == 0)
{
lean_object* v___x_202_; 
lean_dec_ref(v_valuation_199_);
v___x_202_ = lean_box(0);
return v___x_202_;
}
else
{
lean_object* v_val_203_; lean_object* v___x_205_; uint8_t v_isShared_206_; uint8_t v_isSharedCheck_221_; 
v_val_203_ = lean_ctor_get(v___x_201_, 0);
v_isSharedCheck_221_ = !lean_is_exclusive(v___x_201_);
if (v_isSharedCheck_221_ == 0)
{
v___x_205_ = v___x_201_;
v_isShared_206_ = v_isSharedCheck_221_;
goto v_resetjp_204_;
}
else
{
lean_inc(v_val_203_);
lean_dec(v___x_201_);
v___x_205_ = lean_box(0);
v_isShared_206_ = v_isSharedCheck_221_;
goto v_resetjp_204_;
}
v_resetjp_204_:
{
lean_object* v_fst_207_; lean_object* v_snd_208_; lean_object* v___x_210_; uint8_t v_isShared_211_; uint8_t v_isSharedCheck_220_; 
v_fst_207_ = lean_ctor_get(v_val_203_, 0);
v_snd_208_ = lean_ctor_get(v_val_203_, 1);
v_isSharedCheck_220_ = !lean_is_exclusive(v_val_203_);
if (v_isSharedCheck_220_ == 0)
{
v___x_210_ = v_val_203_;
v_isShared_211_ = v_isSharedCheck_220_;
goto v_resetjp_209_;
}
else
{
lean_inc(v_snd_208_);
lean_inc(v_fst_207_);
lean_dec(v_val_203_);
v___x_210_ = lean_box(0);
v_isShared_211_ = v_isSharedCheck_220_;
goto v_resetjp_209_;
}
v_resetjp_209_:
{
uint8_t v___x_212_; lean_object* v___x_213_; lean_object* v___x_215_; 
v___x_212_ = lean_unbox(v_fst_207_);
v___x_213_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_evalQuery(v___x_212_, v_snd_208_, v_valuation_199_);
if (v_isShared_211_ == 0)
{
lean_ctor_set(v___x_210_, 1, v___x_213_);
v___x_215_ = v___x_210_;
goto v_reusejp_214_;
}
else
{
lean_object* v_reuseFailAlloc_219_; 
v_reuseFailAlloc_219_ = lean_alloc_ctor(0, 2, 0);
lean_ctor_set(v_reuseFailAlloc_219_, 0, v_fst_207_);
lean_ctor_set(v_reuseFailAlloc_219_, 1, v___x_213_);
v___x_215_ = v_reuseFailAlloc_219_;
goto v_reusejp_214_;
}
v_reusejp_214_:
{
lean_object* v___x_217_; 
if (v_isShared_206_ == 0)
{
lean_ctor_set(v___x_205_, 0, v___x_215_);
v___x_217_ = v___x_205_;
goto v_reusejp_216_;
}
else
{
lean_object* v_reuseFailAlloc_218_; 
v_reuseFailAlloc_218_ = lean_alloc_ctor(1, 1, 0);
lean_ctor_set(v_reuseFailAlloc_218_, 0, v___x_215_);
v___x_217_ = v_reuseFailAlloc_218_;
goto v_reusejp_216_;
}
v_reusejp_216_:
{
return v___x_217_;
}
}
}
}
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SymbolicCommandSemantics_SymbolicState_denote(lean_object* v_state_222_, lean_object* v_valuation_223_){
_start:
{
lean_object* v_scope_224_; lean_object* v_slots_225_; lean_object* v___f_226_; lean_object* v___x_227_; 
v_scope_224_ = lean_ctor_get(v_state_222_, 0);
lean_inc_ref(v_scope_224_);
v_slots_225_ = lean_ctor_get(v_state_222_, 1);
lean_inc_ref(v_slots_225_);
lean_dec_ref(v_state_222_);
v___f_226_ = lean_alloc_closure((void*)(lp_llmlangLogosBinding_LLMLang_SymbolicCommandSemantics_SymbolicState_denote___lam__0), 3, 2);
lean_closure_set(v___f_226_, 0, v_slots_225_);
lean_closure_set(v___f_226_, 1, v_valuation_223_);
v___x_227_ = lean_alloc_ctor(0, 2, 0);
lean_ctor_set(v___x_227_, 0, v_scope_224_);
lean_ctor_set(v___x_227_, 1, v___f_226_);
return v___x_227_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SymbolicCommandSemantics_0__LLMLang_CheckedSourceSemantics_RuntimeEnv_lookup_match__1_splitter___redArg(lean_object* v_x_228_, lean_object* v_h__1_229_, lean_object* v_h__2_230_){
_start:
{
if (lean_obj_tag(v_x_228_) == 0)
{
lean_object* v___x_231_; lean_object* v___x_232_; 
lean_dec(v_h__2_230_);
v___x_231_ = lean_box(0);
v___x_232_ = lean_apply_1(v_h__1_229_, v___x_231_);
return v___x_232_;
}
else
{
lean_object* v_val_233_; lean_object* v_fst_234_; lean_object* v_snd_235_; lean_object* v___x_236_; 
lean_dec(v_h__1_229_);
v_val_233_ = lean_ctor_get(v_x_228_, 0);
lean_inc(v_val_233_);
lean_dec_ref_known(v_x_228_, 1);
v_fst_234_ = lean_ctor_get(v_val_233_, 0);
lean_inc(v_fst_234_);
v_snd_235_ = lean_ctor_get(v_val_233_, 1);
lean_inc(v_snd_235_);
lean_dec(v_val_233_);
v___x_236_ = lean_apply_2(v_h__2_230_, v_fst_234_, v_snd_235_);
return v___x_236_;
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SymbolicCommandSemantics_0__LLMLang_CheckedSourceSemantics_RuntimeEnv_lookup_match__1_splitter(lean_object* v_motive_237_, lean_object* v_x_238_, lean_object* v_h__1_239_, lean_object* v_h__2_240_){
_start:
{
if (lean_obj_tag(v_x_238_) == 0)
{
lean_object* v___x_241_; lean_object* v___x_242_; 
lean_dec(v_h__2_240_);
v___x_241_ = lean_box(0);
v___x_242_ = lean_apply_1(v_h__1_239_, v___x_241_);
return v___x_242_;
}
else
{
lean_object* v_val_243_; lean_object* v_fst_244_; lean_object* v_snd_245_; lean_object* v___x_246_; 
lean_dec(v_h__1_239_);
v_val_243_ = lean_ctor_get(v_x_238_, 0);
lean_inc(v_val_243_);
lean_dec_ref_known(v_x_238_, 1);
v_fst_244_ = lean_ctor_get(v_val_243_, 0);
lean_inc(v_fst_244_);
v_snd_245_ = lean_ctor_get(v_val_243_, 1);
lean_inc(v_snd_245_);
lean_dec(v_val_243_);
v___x_246_ = lean_apply_2(v_h__2_240_, v_fst_244_, v_snd_245_);
return v___x_246_;
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SymbolicCommandSemantics_0__LLMLang_SymbolicCommandSemantics_SymbolicState_lookupTerm(lean_object* v_state_247_, lean_object* v_id_248_, uint8_t v_sort_249_){
_start:
{
lean_object* v_slots_250_; lean_object* v___x_251_; 
v_slots_250_ = lean_ctor_get(v_state_247_, 1);
lean_inc_ref(v_slots_250_);
lean_dec_ref(v_state_247_);
v___x_251_ = lean_apply_1(v_slots_250_, v_id_248_);
if (lean_obj_tag(v___x_251_) == 0)
{
lean_object* v___x_252_; 
v___x_252_ = lean_box(0);
return v___x_252_;
}
else
{
lean_object* v_val_253_; lean_object* v___x_255_; uint8_t v_isShared_256_; uint8_t v_isSharedCheck_267_; 
v_val_253_ = lean_ctor_get(v___x_251_, 0);
v_isSharedCheck_267_ = !lean_is_exclusive(v___x_251_);
if (v_isSharedCheck_267_ == 0)
{
v___x_255_ = v___x_251_;
v_isShared_256_ = v_isSharedCheck_267_;
goto v_resetjp_254_;
}
else
{
lean_inc(v_val_253_);
lean_dec(v___x_251_);
v___x_255_ = lean_box(0);
v_isShared_256_ = v_isSharedCheck_267_;
goto v_resetjp_254_;
}
v_resetjp_254_:
{
lean_object* v_fst_257_; lean_object* v_snd_258_; lean_object* v___x_259_; lean_object* v___x_260_; lean_object* v___x_261_; uint8_t v___x_262_; 
v_fst_257_ = lean_ctor_get(v_val_253_, 0);
lean_inc(v_fst_257_);
v_snd_258_ = lean_ctor_get(v_val_253_, 1);
lean_inc(v_snd_258_);
lean_dec(v_val_253_);
v___x_259_ = lean_obj_tag_nat(v_fst_257_);
lean_dec(v_fst_257_);
v___x_260_ = lean_box(v_sort_249_);
v___x_261_ = lean_obj_tag_nat(v___x_260_);
lean_dec(v___x_260_);
v___x_262_ = lean_nat_dec_eq(v___x_259_, v___x_261_);
if (v___x_262_ == 0)
{
lean_object* v___x_263_; 
lean_dec(v_snd_258_);
lean_del_object(v___x_255_);
v___x_263_ = lean_box(0);
return v___x_263_;
}
else
{
lean_object* v___x_265_; 
if (v_isShared_256_ == 0)
{
lean_ctor_set(v___x_255_, 0, v_snd_258_);
v___x_265_ = v___x_255_;
goto v_reusejp_264_;
}
else
{
lean_object* v_reuseFailAlloc_266_; 
v_reuseFailAlloc_266_ = lean_alloc_ctor(1, 1, 0);
lean_ctor_set(v_reuseFailAlloc_266_, 0, v_snd_258_);
v___x_265_ = v_reuseFailAlloc_266_;
goto v_reusejp_264_;
}
v_reusejp_264_:
{
return v___x_265_;
}
}
}
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SymbolicCommandSemantics_0__LLMLang_SymbolicCommandSemantics_SymbolicState_lookupTerm___boxed(lean_object* v_state_268_, lean_object* v_id_269_, lean_object* v_sort_270_){
_start:
{
uint8_t v_sort_boxed_271_; lean_object* v_res_272_; 
v_sort_boxed_271_ = lean_unbox(v_sort_270_);
v_res_272_ = lp_llmlangLogosBinding___private_SymbolicCommandSemantics_0__LLMLang_SymbolicCommandSemantics_SymbolicState_lookupTerm(v_state_268_, v_id_269_, v_sort_boxed_271_);
return v_res_272_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SymbolicCommandSemantics_0__LLMLang_SymbolicCommandSemantics_SymbolicState_readTerm(lean_object* v_state_273_, lean_object* v_ref_274_){
_start:
{
lean_object* v_scope_275_; lean_object* v___x_276_; 
v_scope_275_ = lean_ctor_get(v_state_273_, 0);
lean_inc_ref(v_scope_275_);
v___x_276_ = lp_llmlangLogosBinding_LLMLang_SourceSyntax_SourceScope_resolveRead(v_scope_275_, v_ref_274_);
if (lean_obj_tag(v___x_276_) == 0)
{
lean_object* v___x_277_; 
lean_dec_ref(v_state_273_);
v___x_277_ = lean_box(0);
return v___x_277_;
}
else
{
lean_object* v_val_278_; lean_object* v_id_279_; uint8_t v_sort_280_; lean_object* v___x_281_; 
v_val_278_ = lean_ctor_get(v___x_276_, 0);
lean_inc(v_val_278_);
lean_dec_ref_known(v___x_276_, 1);
v_id_279_ = lean_ctor_get(v_val_278_, 0);
lean_inc(v_id_279_);
lean_dec(v_val_278_);
v_sort_280_ = lean_ctor_get_uint8(v_ref_274_, sizeof(void*)*1);
v___x_281_ = lp_llmlangLogosBinding___private_SymbolicCommandSemantics_0__LLMLang_SymbolicCommandSemantics_SymbolicState_lookupTerm(v_state_273_, v_id_279_, v_sort_280_);
return v___x_281_;
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SymbolicCommandSemantics_0__LLMLang_SymbolicCommandSemantics_SymbolicState_readTerm___boxed(lean_object* v_state_282_, lean_object* v_ref_283_){
_start:
{
lean_object* v_res_284_; 
v_res_284_ = lp_llmlangLogosBinding___private_SymbolicCommandSemantics_0__LLMLang_SymbolicCommandSemantics_SymbolicState_readTerm(v_state_282_, v_ref_283_);
lean_dec_ref(v_ref_283_);
return v_res_284_;
}
}
static lean_object* _init_lp_llmlangLogosBinding___private_SymbolicCommandSemantics_0__LLMLang_SymbolicCommandSemantics_defaultTerm___closed__0(void){
_start:
{
lean_object* v___x_285_; lean_object* v___x_286_; 
v___x_285_ = lean_unsigned_to_nat(0u);
v___x_286_ = lean_nat_to_int(v___x_285_);
return v___x_286_;
}
}
static lean_object* _init_lp_llmlangLogosBinding___private_SymbolicCommandSemantics_0__LLMLang_SymbolicCommandSemantics_defaultTerm___closed__1(void){
_start:
{
lean_object* v___x_287_; lean_object* v___x_288_; 
v___x_287_ = lean_obj_once(&lp_llmlangLogosBinding___private_SymbolicCommandSemantics_0__LLMLang_SymbolicCommandSemantics_defaultTerm___closed__0, &lp_llmlangLogosBinding___private_SymbolicCommandSemantics_0__LLMLang_SymbolicCommandSemantics_defaultTerm___closed__0_once, _init_lp_llmlangLogosBinding___private_SymbolicCommandSemantics_0__LLMLang_SymbolicCommandSemantics_defaultTerm___closed__0);
v___x_288_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v___x_288_, 0, v___x_287_);
return v___x_288_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SymbolicCommandSemantics_0__LLMLang_SymbolicCommandSemantics_defaultTerm(uint8_t v_x_291_){
_start:
{
if (v_x_291_ == 0)
{
lean_object* v___x_292_; 
v___x_292_ = lean_obj_once(&lp_llmlangLogosBinding___private_SymbolicCommandSemantics_0__LLMLang_SymbolicCommandSemantics_defaultTerm___closed__1, &lp_llmlangLogosBinding___private_SymbolicCommandSemantics_0__LLMLang_SymbolicCommandSemantics_defaultTerm___closed__1_once, _init_lp_llmlangLogosBinding___private_SymbolicCommandSemantics_0__LLMLang_SymbolicCommandSemantics_defaultTerm___closed__1);
return v___x_292_;
}
else
{
lean_object* v___x_293_; 
v___x_293_ = ((lean_object*)(lp_llmlangLogosBinding___private_SymbolicCommandSemantics_0__LLMLang_SymbolicCommandSemantics_defaultTerm___closed__2));
return v___x_293_;
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SymbolicCommandSemantics_0__LLMLang_SymbolicCommandSemantics_defaultTerm___boxed(lean_object* v_x_294_){
_start:
{
uint8_t v_x_39__boxed_295_; lean_object* v_res_296_; 
v_x_39__boxed_295_ = lean_unbox(v_x_294_);
v_res_296_ = lp_llmlangLogosBinding___private_SymbolicCommandSemantics_0__LLMLang_SymbolicCommandSemantics_defaultTerm(v_x_39__boxed_295_);
return v_res_296_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SymbolicCommandSemantics_SymbolicState_lowerSlot(lean_object* v_state_297_, lean_object* v_id_298_, uint8_t v_sort_299_){
_start:
{
lean_object* v___x_300_; 
v___x_300_ = lp_llmlangLogosBinding___private_SymbolicCommandSemantics_0__LLMLang_SymbolicCommandSemantics_SymbolicState_lookupTerm(v_state_297_, v_id_298_, v_sort_299_);
if (lean_obj_tag(v___x_300_) == 0)
{
lean_object* v___x_301_; 
v___x_301_ = lp_llmlangLogosBinding___private_SymbolicCommandSemantics_0__LLMLang_SymbolicCommandSemantics_defaultTerm(v_sort_299_);
return v___x_301_;
}
else
{
lean_object* v_val_302_; 
v_val_302_ = lean_ctor_get(v___x_300_, 0);
lean_inc(v_val_302_);
lean_dec_ref_known(v___x_300_, 1);
return v_val_302_;
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SymbolicCommandSemantics_SymbolicState_lowerSlot___boxed(lean_object* v_state_303_, lean_object* v_id_304_, lean_object* v_sort_305_){
_start:
{
uint8_t v_sort_boxed_306_; lean_object* v_res_307_; 
v_sort_boxed_306_ = lean_unbox(v_sort_305_);
v_res_307_ = lp_llmlangLogosBinding_LLMLang_SymbolicCommandSemantics_SymbolicState_lowerSlot(v_state_303_, v_id_304_, v_sort_boxed_306_);
return v_res_307_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SymbolicCommandSemantics_0__LLMLang_SymbolicCommandSemantics_SymbolicState_bindings(lean_object* v_state_308_, lean_object* v_name_309_, uint8_t v_sort_310_){
_start:
{
lean_object* v___x_311_; lean_object* v___x_312_; 
v___x_311_ = lean_alloc_ctor(0, 1, 1);
lean_ctor_set(v___x_311_, 0, v_name_309_);
lean_ctor_set_uint8(v___x_311_, sizeof(void*)*1, v_sort_310_);
v___x_312_ = lp_llmlangLogosBinding___private_SymbolicCommandSemantics_0__LLMLang_SymbolicCommandSemantics_SymbolicState_readTerm(v_state_308_, v___x_311_);
lean_dec_ref_known(v___x_311_, 1);
if (lean_obj_tag(v___x_312_) == 0)
{
lean_object* v___x_313_; 
v___x_313_ = lp_llmlangLogosBinding___private_SymbolicCommandSemantics_0__LLMLang_SymbolicCommandSemantics_defaultTerm(v_sort_310_);
return v___x_313_;
}
else
{
lean_object* v_val_314_; 
v_val_314_ = lean_ctor_get(v___x_312_, 0);
lean_inc(v_val_314_);
lean_dec_ref_known(v___x_312_, 1);
return v_val_314_;
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SymbolicCommandSemantics_0__LLMLang_SymbolicCommandSemantics_SymbolicState_bindings___boxed(lean_object* v_state_315_, lean_object* v_name_316_, lean_object* v_sort_317_){
_start:
{
uint8_t v_sort_boxed_318_; lean_object* v_res_319_; 
v_sort_boxed_318_ = lean_unbox(v_sort_317_);
v_res_319_ = lp_llmlangLogosBinding___private_SymbolicCommandSemantics_0__LLMLang_SymbolicCommandSemantics_SymbolicState_bindings(v_state_315_, v_name_316_, v_sort_boxed_318_);
return v_res_319_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SymbolicCommandSemantics_SymbolicState_lower(uint8_t v_s_320_, lean_object* v_state_321_, lean_object* v_expr_322_){
_start:
{
lean_object* v___x_323_; lean_object* v___x_324_; lean_object* v___x_325_; 
v___x_323_ = lean_alloc_closure((void*)(lp_llmlangLogosBinding___private_SymbolicCommandSemantics_0__LLMLang_SymbolicCommandSemantics_SymbolicState_bindings___boxed), 3, 1);
lean_closure_set(v___x_323_, 0, v_state_321_);
v___x_324_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_translateExpr(v_s_320_, v_expr_322_);
v___x_325_ = lp_llmlangLogosBinding_LLMLang_SymbolicCommandSemantics_substitute___redArg(v___x_323_, v___x_324_);
return v___x_325_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SymbolicCommandSemantics_SymbolicState_lower___boxed(lean_object* v_s_326_, lean_object* v_state_327_, lean_object* v_expr_328_){
_start:
{
uint8_t v_s_boxed_329_; lean_object* v_res_330_; 
v_s_boxed_329_ = lean_unbox(v_s_326_);
v_res_330_ = lp_llmlangLogosBinding_LLMLang_SymbolicCommandSemantics_SymbolicState_lower(v_s_boxed_329_, v_state_327_, v_expr_328_);
return v_res_330_;
}
}
LEAN_EXPORT uint8_t lp_llmlangLogosBinding_List_all___at___00LLMLang_SymbolicCommandSemantics_guardsHold_spec__0(lean_object* v_valuation_331_, lean_object* v_x_332_){
_start:
{
if (lean_obj_tag(v_x_332_) == 0)
{
uint8_t v___x_333_; 
lean_dec_ref(v_valuation_331_);
v___x_333_ = 1;
return v___x_333_;
}
else
{
lean_object* v_head_334_; lean_object* v_tail_335_; lean_object* v_test_336_; uint8_t v_expected_337_; uint8_t v___x_338_; lean_object* v___x_339_; 
v_head_334_ = lean_ctor_get(v_x_332_, 0);
lean_inc(v_head_334_);
v_tail_335_ = lean_ctor_get(v_x_332_, 1);
lean_inc(v_tail_335_);
lean_dec_ref_known(v_x_332_, 2);
v_test_336_ = lean_ctor_get(v_head_334_, 0);
lean_inc_ref(v_test_336_);
v_expected_337_ = lean_ctor_get_uint8(v_head_334_, sizeof(void*)*1);
lean_dec(v_head_334_);
v___x_338_ = 1;
lean_inc_ref(v_valuation_331_);
v___x_339_ = lp_llmlangLogosBinding_LLMLang_SourceQuerySemantics_evalQuery(v___x_338_, v_test_336_, v_valuation_331_);
if (v_expected_337_ == 0)
{
uint8_t v_a_340_; 
v_a_340_ = lean_ctor_get_uint8(v___x_339_, 0);
lean_dec_ref(v___x_339_);
if (v_a_340_ == 0)
{
v_x_332_ = v_tail_335_;
goto _start;
}
else
{
lean_dec(v_tail_335_);
lean_dec_ref(v_valuation_331_);
return v_expected_337_;
}
}
else
{
uint8_t v_a_342_; 
v_a_342_ = lean_ctor_get_uint8(v___x_339_, 0);
lean_dec_ref(v___x_339_);
if (v_a_342_ == 0)
{
lean_dec(v_tail_335_);
lean_dec_ref(v_valuation_331_);
return v_a_342_;
}
else
{
v_x_332_ = v_tail_335_;
goto _start;
}
}
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_all___at___00LLMLang_SymbolicCommandSemantics_guardsHold_spec__0___boxed(lean_object* v_valuation_344_, lean_object* v_x_345_){
_start:
{
uint8_t v_res_346_; lean_object* v_r_347_; 
v_res_346_ = lp_llmlangLogosBinding_List_all___at___00LLMLang_SymbolicCommandSemantics_guardsHold_spec__0(v_valuation_344_, v_x_345_);
v_r_347_ = lean_box(v_res_346_);
return v_r_347_;
}
}
LEAN_EXPORT uint8_t lp_llmlangLogosBinding_LLMLang_SymbolicCommandSemantics_guardsHold(lean_object* v_guards_348_, lean_object* v_valuation_349_){
_start:
{
uint8_t v___x_350_; 
v___x_350_ = lp_llmlangLogosBinding_List_all___at___00LLMLang_SymbolicCommandSemantics_guardsHold_spec__0(v_valuation_349_, v_guards_348_);
return v___x_350_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SymbolicCommandSemantics_guardsHold___boxed(lean_object* v_guards_351_, lean_object* v_valuation_352_){
_start:
{
uint8_t v_res_353_; lean_object* v_r_354_; 
v_res_353_ = lp_llmlangLogosBinding_LLMLang_SymbolicCommandSemantics_guardsHold(v_guards_351_, v_valuation_352_);
v_r_354_ = lean_box(v_res_353_);
return v_r_354_;
}
}
LEAN_EXPORT uint8_t lp_llmlangLogosBinding_LLMLang_SymbolicCommandSemantics_SymbolicState_active(lean_object* v_state_355_, lean_object* v_valuation_356_){
_start:
{
lean_object* v_guards_357_; uint8_t v___x_358_; 
v_guards_357_ = lean_ctor_get(v_state_355_, 2);
lean_inc(v_guards_357_);
lean_dec_ref(v_state_355_);
v___x_358_ = lp_llmlangLogosBinding_List_all___at___00LLMLang_SymbolicCommandSemantics_guardsHold_spec__0(v_valuation_356_, v_guards_357_);
return v___x_358_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SymbolicCommandSemantics_SymbolicState_active___boxed(lean_object* v_state_359_, lean_object* v_valuation_360_){
_start:
{
uint8_t v_res_361_; lean_object* v_r_362_; 
v_res_361_ = lp_llmlangLogosBinding_LLMLang_SymbolicCommandSemantics_SymbolicState_active(v_state_359_, v_valuation_360_);
v_r_362_ = lean_box(v_res_361_);
return v_r_362_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SymbolicCommandSemantics_0__LLMLang_SymbolicCommandSemantics_SymbolicState_assume(lean_object* v_state_363_, lean_object* v_test_364_, uint8_t v_expected_365_){
_start:
{
lean_object* v_scope_366_; lean_object* v_slots_367_; lean_object* v_guards_368_; lean_object* v___x_370_; uint8_t v_isShared_371_; uint8_t v_isSharedCheck_377_; 
v_scope_366_ = lean_ctor_get(v_state_363_, 0);
v_slots_367_ = lean_ctor_get(v_state_363_, 1);
v_guards_368_ = lean_ctor_get(v_state_363_, 2);
v_isSharedCheck_377_ = !lean_is_exclusive(v_state_363_);
if (v_isSharedCheck_377_ == 0)
{
v___x_370_ = v_state_363_;
v_isShared_371_ = v_isSharedCheck_377_;
goto v_resetjp_369_;
}
else
{
lean_inc(v_guards_368_);
lean_inc(v_slots_367_);
lean_inc(v_scope_366_);
lean_dec(v_state_363_);
v___x_370_ = lean_box(0);
v_isShared_371_ = v_isSharedCheck_377_;
goto v_resetjp_369_;
}
v_resetjp_369_:
{
lean_object* v___x_372_; lean_object* v___x_373_; lean_object* v___x_375_; 
v___x_372_ = lean_alloc_ctor(0, 1, 1);
lean_ctor_set(v___x_372_, 0, v_test_364_);
lean_ctor_set_uint8(v___x_372_, sizeof(void*)*1, v_expected_365_);
v___x_373_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v___x_373_, 0, v___x_372_);
lean_ctor_set(v___x_373_, 1, v_guards_368_);
if (v_isShared_371_ == 0)
{
lean_ctor_set(v___x_370_, 2, v___x_373_);
v___x_375_ = v___x_370_;
goto v_reusejp_374_;
}
else
{
lean_object* v_reuseFailAlloc_376_; 
v_reuseFailAlloc_376_ = lean_alloc_ctor(0, 3, 0);
lean_ctor_set(v_reuseFailAlloc_376_, 0, v_scope_366_);
lean_ctor_set(v_reuseFailAlloc_376_, 1, v_slots_367_);
lean_ctor_set(v_reuseFailAlloc_376_, 2, v___x_373_);
v___x_375_ = v_reuseFailAlloc_376_;
goto v_reusejp_374_;
}
v_reusejp_374_:
{
return v___x_375_;
}
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SymbolicCommandSemantics_0__LLMLang_SymbolicCommandSemantics_SymbolicState_assume___boxed(lean_object* v_state_378_, lean_object* v_test_379_, lean_object* v_expected_380_){
_start:
{
uint8_t v_expected_boxed_381_; lean_object* v_res_382_; 
v_expected_boxed_381_ = lean_unbox(v_expected_380_);
v_res_382_ = lp_llmlangLogosBinding___private_SymbolicCommandSemantics_0__LLMLang_SymbolicCommandSemantics_SymbolicState_assume(v_state_378_, v_test_379_, v_expected_boxed_381_);
return v_res_382_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SymbolicCommandSemantics_0__LLMLang_SymbolicCommandSemantics_SymbolicState_write___lam__0(lean_object* v___y_383_, lean_object* v_slots_384_, uint8_t v_s_385_, lean_object* v_term_386_, lean_object* v_id_387_){
_start:
{
uint8_t v___x_388_; 
v___x_388_ = lean_nat_dec_eq(v_id_387_, v___y_383_);
if (v___x_388_ == 0)
{
lean_object* v___x_389_; 
lean_dec_ref(v_term_386_);
v___x_389_ = lean_apply_1(v_slots_384_, v_id_387_);
return v___x_389_;
}
else
{
lean_object* v___x_390_; lean_object* v___x_391_; lean_object* v___x_392_; 
lean_dec(v_id_387_);
lean_dec_ref(v_slots_384_);
v___x_390_ = lean_box(v_s_385_);
v___x_391_ = lean_alloc_ctor(0, 2, 0);
lean_ctor_set(v___x_391_, 0, v___x_390_);
lean_ctor_set(v___x_391_, 1, v_term_386_);
v___x_392_ = lean_alloc_ctor(1, 1, 0);
lean_ctor_set(v___x_392_, 0, v___x_391_);
return v___x_392_;
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SymbolicCommandSemantics_0__LLMLang_SymbolicCommandSemantics_SymbolicState_write___lam__0___boxed(lean_object* v___y_393_, lean_object* v_slots_394_, lean_object* v_s_395_, lean_object* v_term_396_, lean_object* v_id_397_){
_start:
{
uint8_t v_s_boxed_398_; lean_object* v_res_399_; 
v_s_boxed_398_ = lean_unbox(v_s_395_);
v_res_399_ = lp_llmlangLogosBinding___private_SymbolicCommandSemantics_0__LLMLang_SymbolicCommandSemantics_SymbolicState_write___lam__0(v___y_393_, v_slots_394_, v_s_boxed_398_, v_term_396_, v_id_397_);
lean_dec(v___y_393_);
return v_res_399_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SymbolicCommandSemantics_0__LLMLang_SymbolicCommandSemantics_SymbolicState_write(uint8_t v_s_400_, lean_object* v_state_401_, lean_object* v_target_402_, lean_object* v_term_403_){
_start:
{
lean_object* v_scope_404_; lean_object* v_slots_405_; lean_object* v_guards_406_; lean_object* v___x_408_; uint8_t v_isShared_409_; uint8_t v_isSharedCheck_433_; 
v_scope_404_ = lean_ctor_get(v_state_401_, 0);
v_slots_405_ = lean_ctor_get(v_state_401_, 1);
v_guards_406_ = lean_ctor_get(v_state_401_, 2);
v_isSharedCheck_433_ = !lean_is_exclusive(v_state_401_);
if (v_isSharedCheck_433_ == 0)
{
v___x_408_ = v_state_401_;
v_isShared_409_ = v_isSharedCheck_433_;
goto v_resetjp_407_;
}
else
{
lean_inc(v_guards_406_);
lean_inc(v_slots_405_);
lean_inc(v_scope_404_);
lean_dec(v_state_401_);
v___x_408_ = lean_box(0);
v_isShared_409_ = v_isSharedCheck_433_;
goto v_resetjp_407_;
}
v_resetjp_407_:
{
lean_object* v_context_410_; lean_object* v_visible_411_; lean_object* v_initialized_412_; lean_object* v___x_414_; uint8_t v_isShared_415_; uint8_t v_isSharedCheck_432_; 
v_context_410_ = lean_ctor_get(v_scope_404_, 0);
v_visible_411_ = lean_ctor_get(v_scope_404_, 1);
v_initialized_412_ = lean_ctor_get(v_scope_404_, 2);
v_isSharedCheck_432_ = !lean_is_exclusive(v_scope_404_);
if (v_isSharedCheck_432_ == 0)
{
v___x_414_ = v_scope_404_;
v_isShared_415_ = v_isSharedCheck_432_;
goto v_resetjp_413_;
}
else
{
lean_inc(v_initialized_412_);
lean_inc(v_visible_411_);
lean_inc(v_context_410_);
lean_dec(v_scope_404_);
v___x_414_ = lean_box(0);
v_isShared_415_ = v_isSharedCheck_432_;
goto v_resetjp_413_;
}
v_resetjp_413_:
{
lean_object* v___y_417_; lean_object* v___y_418_; lean_object* v___y_426_; lean_object* v_id_431_; 
v_id_431_ = lean_ctor_get(v_target_402_, 0);
lean_inc(v_id_431_);
lean_dec_ref(v_target_402_);
v___y_426_ = v_id_431_;
goto v___jp_425_;
v___jp_416_:
{
lean_object* v___x_420_; 
if (v_isShared_415_ == 0)
{
lean_ctor_set(v___x_414_, 2, v___y_418_);
v___x_420_ = v___x_414_;
goto v_reusejp_419_;
}
else
{
lean_object* v_reuseFailAlloc_424_; 
v_reuseFailAlloc_424_ = lean_alloc_ctor(0, 3, 0);
lean_ctor_set(v_reuseFailAlloc_424_, 0, v_context_410_);
lean_ctor_set(v_reuseFailAlloc_424_, 1, v_visible_411_);
lean_ctor_set(v_reuseFailAlloc_424_, 2, v___y_418_);
v___x_420_ = v_reuseFailAlloc_424_;
goto v_reusejp_419_;
}
v_reusejp_419_:
{
lean_object* v___x_422_; 
if (v_isShared_409_ == 0)
{
lean_ctor_set(v___x_408_, 1, v___y_417_);
lean_ctor_set(v___x_408_, 0, v___x_420_);
v___x_422_ = v___x_408_;
goto v_reusejp_421_;
}
else
{
lean_object* v_reuseFailAlloc_423_; 
v_reuseFailAlloc_423_ = lean_alloc_ctor(0, 3, 0);
lean_ctor_set(v_reuseFailAlloc_423_, 0, v___x_420_);
lean_ctor_set(v_reuseFailAlloc_423_, 1, v___y_417_);
lean_ctor_set(v_reuseFailAlloc_423_, 2, v_guards_406_);
v___x_422_ = v_reuseFailAlloc_423_;
goto v_reusejp_421_;
}
v_reusejp_421_:
{
return v___x_422_;
}
}
}
v___jp_425_:
{
lean_object* v___x_427_; lean_object* v___f_428_; uint8_t v___x_429_; 
v___x_427_ = lean_box(v_s_400_);
lean_inc(v___y_426_);
v___f_428_ = lean_alloc_closure((void*)(lp_llmlangLogosBinding___private_SymbolicCommandSemantics_0__LLMLang_SymbolicCommandSemantics_SymbolicState_write___lam__0___boxed), 5, 4);
lean_closure_set(v___f_428_, 0, v___y_426_);
lean_closure_set(v___f_428_, 1, v_slots_405_);
lean_closure_set(v___f_428_, 2, v___x_427_);
lean_closure_set(v___f_428_, 3, v_term_403_);
v___x_429_ = lp_llmlangLogosBinding_List_elem___at___00LLMLang_SourceCommandSemantics_Command_check_spec__0(v___y_426_, v_initialized_412_);
if (v___x_429_ == 0)
{
lean_object* v___x_430_; 
v___x_430_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v___x_430_, 0, v___y_426_);
lean_ctor_set(v___x_430_, 1, v_initialized_412_);
v___y_417_ = v___f_428_;
v___y_418_ = v___x_430_;
goto v___jp_416_;
}
else
{
lean_dec(v___y_426_);
v___y_417_ = v___f_428_;
v___y_418_ = v_initialized_412_;
goto v___jp_416_;
}
}
}
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SymbolicCommandSemantics_0__LLMLang_SymbolicCommandSemantics_SymbolicState_write___boxed(lean_object* v_s_434_, lean_object* v_state_435_, lean_object* v_target_436_, lean_object* v_term_437_){
_start:
{
uint8_t v_s_boxed_438_; lean_object* v_res_439_; 
v_s_boxed_438_ = lean_unbox(v_s_434_);
v_res_439_ = lp_llmlangLogosBinding___private_SymbolicCommandSemantics_0__LLMLang_SymbolicCommandSemantics_SymbolicState_write(v_s_boxed_438_, v_state_435_, v_target_436_, v_term_437_);
return v_res_439_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SymbolicCommandSemantics_0__LLMLang_SymbolicCommandSemantics_executeSymbolically(lean_object* v_x_442_, lean_object* v_x_443_){
_start:
{
switch(lean_obj_tag(v_x_442_))
{
case 0:
{
lean_object* v___x_444_; lean_object* v___x_445_; 
v___x_444_ = lean_box(0);
v___x_445_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v___x_445_, 0, v_x_443_);
lean_ctor_set(v___x_445_, 1, v___x_444_);
return v___x_445_;
}
case 1:
{
uint8_t v_sort_446_; lean_object* v_target_447_; lean_object* v_rhs_448_; lean_object* v___x_449_; lean_object* v___x_450_; lean_object* v___x_451_; lean_object* v___x_452_; 
v_sort_446_ = lean_ctor_get_uint8(v_x_442_, sizeof(void*)*2);
v_target_447_ = lean_ctor_get(v_x_442_, 0);
lean_inc_ref(v_target_447_);
v_rhs_448_ = lean_ctor_get(v_x_442_, 1);
lean_inc_ref(v_rhs_448_);
lean_dec_ref_known(v_x_442_, 2);
lean_inc_ref(v_x_443_);
v___x_449_ = lp_llmlangLogosBinding_LLMLang_SymbolicCommandSemantics_SymbolicState_lower(v_sort_446_, v_x_443_, v_rhs_448_);
v___x_450_ = lp_llmlangLogosBinding___private_SymbolicCommandSemantics_0__LLMLang_SymbolicCommandSemantics_SymbolicState_write(v_sort_446_, v_x_443_, v_target_447_, v___x_449_);
v___x_451_ = lean_box(0);
v___x_452_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v___x_452_, 0, v___x_450_);
lean_ctor_set(v___x_452_, 1, v___x_451_);
return v___x_452_;
}
case 2:
{
lean_object* v_first_453_; lean_object* v_second_454_; lean_object* v___x_455_; lean_object* v___x_456_; lean_object* v___x_457_; 
v_first_453_ = lean_ctor_get(v_x_442_, 0);
lean_inc(v_first_453_);
v_second_454_ = lean_ctor_get(v_x_442_, 1);
lean_inc(v_second_454_);
lean_dec_ref_known(v_x_442_, 2);
v___x_455_ = lp_llmlangLogosBinding___private_SymbolicCommandSemantics_0__LLMLang_SymbolicCommandSemantics_executeSymbolically(v_first_453_, v_x_443_);
v___x_456_ = ((lean_object*)(lp_llmlangLogosBinding___private_SymbolicCommandSemantics_0__LLMLang_SymbolicCommandSemantics_executeSymbolically___closed__0));
v___x_457_ = lp_llmlangLogosBinding___private_Init_Data_List_Impl_0__List_flatMapTR_go___at___00__private_SymbolicCommandSemantics_0__LLMLang_SymbolicCommandSemantics_executeSymbolically_spec__0(v_second_454_, v___x_455_, v___x_456_);
return v___x_457_;
}
default: 
{
lean_object* v_condition_458_; lean_object* v_onTrue_459_; lean_object* v_onFalse_460_; uint8_t v___x_461_; lean_object* v_test_462_; uint8_t v___x_463_; lean_object* v___x_464_; lean_object* v___x_465_; uint8_t v___x_466_; lean_object* v___x_467_; lean_object* v___x_468_; lean_object* v___x_469_; 
v_condition_458_ = lean_ctor_get(v_x_442_, 0);
lean_inc_ref(v_condition_458_);
v_onTrue_459_ = lean_ctor_get(v_x_442_, 1);
lean_inc(v_onTrue_459_);
v_onFalse_460_ = lean_ctor_get(v_x_442_, 2);
lean_inc(v_onFalse_460_);
lean_dec_ref_known(v_x_442_, 3);
v___x_461_ = 1;
lean_inc_ref_n(v_x_443_, 2);
v_test_462_ = lp_llmlangLogosBinding_LLMLang_SymbolicCommandSemantics_SymbolicState_lower(v___x_461_, v_x_443_, v_condition_458_);
v___x_463_ = 1;
lean_inc_ref(v_test_462_);
v___x_464_ = lp_llmlangLogosBinding___private_SymbolicCommandSemantics_0__LLMLang_SymbolicCommandSemantics_SymbolicState_assume(v_x_443_, v_test_462_, v___x_463_);
v___x_465_ = lp_llmlangLogosBinding___private_SymbolicCommandSemantics_0__LLMLang_SymbolicCommandSemantics_executeSymbolically(v_onTrue_459_, v___x_464_);
v___x_466_ = 0;
v___x_467_ = lp_llmlangLogosBinding___private_SymbolicCommandSemantics_0__LLMLang_SymbolicCommandSemantics_SymbolicState_assume(v_x_443_, v_test_462_, v___x_466_);
v___x_468_ = lp_llmlangLogosBinding___private_SymbolicCommandSemantics_0__LLMLang_SymbolicCommandSemantics_executeSymbolically(v_onFalse_460_, v___x_467_);
v___x_469_ = l_List_appendTR___redArg(v___x_465_, v___x_468_);
return v___x_469_;
}
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_Init_Data_List_Impl_0__List_flatMapTR_go___at___00__private_SymbolicCommandSemantics_0__LLMLang_SymbolicCommandSemantics_executeSymbolically_spec__0(lean_object* v_second_470_, lean_object* v_a_471_, lean_object* v_a_472_){
_start:
{
if (lean_obj_tag(v_a_471_) == 0)
{
lean_object* v___x_473_; 
lean_dec(v_second_470_);
v___x_473_ = lean_array_to_list(v_a_472_);
return v___x_473_;
}
else
{
lean_object* v_head_474_; lean_object* v_tail_475_; lean_object* v___x_476_; lean_object* v___x_477_; 
v_head_474_ = lean_ctor_get(v_a_471_, 0);
lean_inc(v_head_474_);
v_tail_475_ = lean_ctor_get(v_a_471_, 1);
lean_inc(v_tail_475_);
lean_dec_ref_known(v_a_471_, 2);
lean_inc(v_second_470_);
v___x_476_ = lp_llmlangLogosBinding___private_SymbolicCommandSemantics_0__LLMLang_SymbolicCommandSemantics_executeSymbolically(v_second_470_, v_head_474_);
v___x_477_ = l_List_foldl___at___00Array_appendList_spec__0___redArg(v_a_472_, v___x_476_);
v_a_471_ = v_tail_475_;
v_a_472_ = v___x_477_;
goto _start;
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SymbolicCommandSemantics_translateCommands(lean_object* v_command_479_, lean_object* v_scope_480_){
_start:
{
uint8_t v___x_481_; 
lean_inc_ref(v_scope_480_);
v___x_481_ = lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableWellFormed__1(v_scope_480_);
if (v___x_481_ == 0)
{
lean_object* v___x_482_; 
lean_dec_ref(v_scope_480_);
lean_dec(v_command_479_);
v___x_482_ = lean_box(0);
return v___x_482_;
}
else
{
lean_object* v___x_483_; 
lean_inc(v_command_479_);
lean_inc_ref(v_scope_480_);
v___x_483_ = lp_llmlangLogosBinding_LLMLang_SourceCommandSemantics_Command_check(v_scope_480_, v_command_479_);
if (lean_obj_tag(v___x_483_) == 0)
{
lean_object* v___x_484_; 
lean_dec_ref(v_scope_480_);
lean_dec(v_command_479_);
v___x_484_ = lean_box(0);
return v___x_484_;
}
else
{
lean_object* v___x_486_; uint8_t v_isShared_487_; uint8_t v_isSharedCheck_493_; 
v_isSharedCheck_493_ = !lean_is_exclusive(v___x_483_);
if (v_isSharedCheck_493_ == 0)
{
lean_object* v_unused_494_; 
v_unused_494_ = lean_ctor_get(v___x_483_, 0);
lean_dec(v_unused_494_);
v___x_486_ = v___x_483_;
v_isShared_487_ = v_isSharedCheck_493_;
goto v_resetjp_485_;
}
else
{
lean_dec(v___x_483_);
v___x_486_ = lean_box(0);
v_isShared_487_ = v_isSharedCheck_493_;
goto v_resetjp_485_;
}
v_resetjp_485_:
{
lean_object* v___x_488_; lean_object* v___x_489_; lean_object* v___x_491_; 
v___x_488_ = lp_llmlangLogosBinding_LLMLang_SymbolicCommandSemantics_SymbolicState_initial(v_scope_480_);
v___x_489_ = lp_llmlangLogosBinding___private_SymbolicCommandSemantics_0__LLMLang_SymbolicCommandSemantics_executeSymbolically(v_command_479_, v___x_488_);
if (v_isShared_487_ == 0)
{
lean_ctor_set(v___x_486_, 0, v___x_489_);
v___x_491_ = v___x_486_;
goto v_reusejp_490_;
}
else
{
lean_object* v_reuseFailAlloc_492_; 
v_reuseFailAlloc_492_ = lean_alloc_ctor(1, 1, 0);
lean_ctor_set(v_reuseFailAlloc_492_, 0, v___x_489_);
v___x_491_ = v_reuseFailAlloc_492_;
goto v_reusejp_490_;
}
v_reusejp_490_:
{
return v___x_491_;
}
}
}
}
}
}
lean_object* initialize_Init(uint8_t builtin);
lean_object* initialize_Init(uint8_t builtin);
lean_object* initialize_llmlangLogosBinding_SourceCommandSemantics(uint8_t builtin);
void lean_initialize_runtime_module();
static bool _G_initialized = false;
LEAN_EXPORT lean_object* initialize_llmlangLogosBinding_SymbolicCommandSemantics(uint8_t builtin) {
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
res = initialize_llmlangLogosBinding_SourceCommandSemantics(builtin);
if (lean_io_result_is_error(res)) return res;
lean_dec_ref(res);
return lean_io_result_mk_ok(lean_box(0));
}
#ifdef __cplusplus
}
#endif
