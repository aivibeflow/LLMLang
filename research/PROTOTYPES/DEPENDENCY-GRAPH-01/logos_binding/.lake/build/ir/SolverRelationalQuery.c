// Lean compiler output
// Module: SolverRelationalQuery
// Imports: public import Init public meta import Init public import QfLiaAdmissibility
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
lean_object* lp_llmlangLogosBinding_LLMLang_LogosQueryAdapter_toLogosQueryTerm(uint8_t, lean_object*);
lean_object* lp_llmlangLogosBinding_LLMLang_CanonicalQuerySymbols_symbolBindings(lean_object*, lean_object*);
lean_object* l_List_reverse___redArg(lean_object*);
lean_object* lp_llmlangLogosBinding_LLMLang_CanonicalQuerySymbols_SymbolBinding_name(lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_mapTR_loop___at___00LLMLang_ProgramRelationalQuery_SolverRelationalQuery_declarations_spec__0(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_ProgramRelationalQuery_SolverRelationalQuery_declarations(lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_ProgramRelationalQuery_RelationalQuery_lower(lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_ProgramRelationalQuery_RelationalQuery_lower___boxed(lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_mapTR_loop___at___00LLMLang_ProgramRelationalQuery_SolverRelationalQuery_declarations_spec__0(lean_object* v_a_1_, lean_object* v_a_2_){
_start:
{
if (lean_obj_tag(v_a_1_) == 0)
{
lean_object* v___x_3_; 
v___x_3_ = l_List_reverse___redArg(v_a_2_);
return v___x_3_;
}
else
{
lean_object* v_head_4_; lean_object* v_declaration_5_; lean_object* v_tail_6_; lean_object* v___x_8_; uint8_t v_isShared_9_; uint8_t v_isSharedCheck_24_; 
v_head_4_ = lean_ctor_get(v_a_1_, 0);
lean_inc(v_head_4_);
v_declaration_5_ = lean_ctor_get(v_head_4_, 0);
v_tail_6_ = lean_ctor_get(v_a_1_, 1);
v_isSharedCheck_24_ = !lean_is_exclusive(v_a_1_);
if (v_isSharedCheck_24_ == 0)
{
lean_object* v_unused_25_; 
v_unused_25_ = lean_ctor_get(v_a_1_, 0);
lean_dec(v_unused_25_);
v___x_8_ = v_a_1_;
v_isShared_9_ = v_isSharedCheck_24_;
goto v_resetjp_7_;
}
else
{
lean_inc(v_tail_6_);
lean_dec(v_a_1_);
v___x_8_ = lean_box(0);
v_isShared_9_ = v_isSharedCheck_24_;
goto v_resetjp_7_;
}
v_resetjp_7_:
{
uint8_t v_sort_10_; lean_object* v___x_11_; lean_object* v___x_13_; uint8_t v_isShared_14_; uint8_t v_isSharedCheck_22_; 
v_sort_10_ = lean_ctor_get_uint8(v_declaration_5_, sizeof(void*)*2 + 1);
v___x_11_ = lp_llmlangLogosBinding_LLMLang_CanonicalQuerySymbols_SymbolBinding_name(v_head_4_);
v_isSharedCheck_22_ = !lean_is_exclusive(v_head_4_);
if (v_isSharedCheck_22_ == 0)
{
lean_object* v_unused_23_; 
v_unused_23_ = lean_ctor_get(v_head_4_, 0);
lean_dec(v_unused_23_);
v___x_13_ = v_head_4_;
v_isShared_14_ = v_isSharedCheck_22_;
goto v_resetjp_12_;
}
else
{
lean_dec(v_head_4_);
v___x_13_ = lean_box(0);
v_isShared_14_ = v_isSharedCheck_22_;
goto v_resetjp_12_;
}
v_resetjp_12_:
{
lean_object* v___x_16_; 
if (v_isShared_14_ == 0)
{
lean_ctor_set(v___x_13_, 0, v___x_11_);
v___x_16_ = v___x_13_;
goto v_reusejp_15_;
}
else
{
lean_object* v_reuseFailAlloc_21_; 
v_reuseFailAlloc_21_ = lean_alloc_ctor(0, 1, 1);
lean_ctor_set(v_reuseFailAlloc_21_, 0, v___x_11_);
v___x_16_ = v_reuseFailAlloc_21_;
goto v_reusejp_15_;
}
v_reusejp_15_:
{
lean_object* v___x_18_; 
lean_ctor_set_uint8(v___x_16_, sizeof(void*)*1, v_sort_10_);
if (v_isShared_9_ == 0)
{
lean_ctor_set(v___x_8_, 1, v_a_2_);
lean_ctor_set(v___x_8_, 0, v___x_16_);
v___x_18_ = v___x_8_;
goto v_reusejp_17_;
}
else
{
lean_object* v_reuseFailAlloc_20_; 
v_reuseFailAlloc_20_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v_reuseFailAlloc_20_, 0, v___x_16_);
lean_ctor_set(v_reuseFailAlloc_20_, 1, v_a_2_);
v___x_18_ = v_reuseFailAlloc_20_;
goto v_reusejp_17_;
}
v_reusejp_17_:
{
v_a_1_ = v_tail_6_;
v_a_2_ = v___x_18_;
goto _start;
}
}
}
}
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_ProgramRelationalQuery_SolverRelationalQuery_declarations(lean_object* v_query_26_){
_start:
{
lean_object* v_bindings_27_; lean_object* v___x_28_; lean_object* v___x_29_; 
v_bindings_27_ = lean_ctor_get(v_query_26_, 1);
lean_inc(v_bindings_27_);
lean_dec_ref(v_query_26_);
v___x_28_ = lean_box(0);
v___x_29_ = lp_llmlangLogosBinding_List_mapTR_loop___at___00LLMLang_ProgramRelationalQuery_SolverRelationalQuery_declarations_spec__0(v_bindings_27_, v___x_28_);
return v___x_29_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_ProgramRelationalQuery_RelationalQuery_lower(lean_object* v_scope_30_, lean_object* v_factor_31_, lean_object* v_query_32_){
_start:
{
lean_object* v_formula_33_; lean_object* v___x_35_; uint8_t v_isShared_36_; uint8_t v_isSharedCheck_43_; 
v_formula_33_ = lean_ctor_get(v_query_32_, 1);
v_isSharedCheck_43_ = !lean_is_exclusive(v_query_32_);
if (v_isSharedCheck_43_ == 0)
{
lean_object* v_unused_44_; 
v_unused_44_ = lean_ctor_get(v_query_32_, 0);
lean_dec(v_unused_44_);
v___x_35_ = v_query_32_;
v_isShared_36_ = v_isSharedCheck_43_;
goto v_resetjp_34_;
}
else
{
lean_inc(v_formula_33_);
lean_dec(v_query_32_);
v___x_35_ = lean_box(0);
v_isShared_36_ = v_isSharedCheck_43_;
goto v_resetjp_34_;
}
v_resetjp_34_:
{
uint8_t v___x_37_; lean_object* v___x_38_; lean_object* v___x_39_; lean_object* v___x_41_; 
v___x_37_ = 1;
v___x_38_ = lp_llmlangLogosBinding_LLMLang_LogosQueryAdapter_toLogosQueryTerm(v___x_37_, v_formula_33_);
v___x_39_ = lp_llmlangLogosBinding_LLMLang_CanonicalQuerySymbols_symbolBindings(v_scope_30_, v_factor_31_);
if (v_isShared_36_ == 0)
{
lean_ctor_set(v___x_35_, 1, v___x_39_);
lean_ctor_set(v___x_35_, 0, v___x_38_);
v___x_41_ = v___x_35_;
goto v_reusejp_40_;
}
else
{
lean_object* v_reuseFailAlloc_42_; 
v_reuseFailAlloc_42_ = lean_alloc_ctor(0, 2, 0);
lean_ctor_set(v_reuseFailAlloc_42_, 0, v___x_38_);
lean_ctor_set(v_reuseFailAlloc_42_, 1, v___x_39_);
v___x_41_ = v_reuseFailAlloc_42_;
goto v_reusejp_40_;
}
v_reusejp_40_:
{
return v___x_41_;
}
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_ProgramRelationalQuery_RelationalQuery_lower___boxed(lean_object* v_scope_45_, lean_object* v_factor_46_, lean_object* v_query_47_){
_start:
{
lean_object* v_res_48_; 
v_res_48_ = lp_llmlangLogosBinding_LLMLang_ProgramRelationalQuery_RelationalQuery_lower(v_scope_45_, v_factor_46_, v_query_47_);
lean_dec(v_factor_46_);
return v_res_48_;
}
}
lean_object* initialize_Init(uint8_t builtin);
lean_object* initialize_Init(uint8_t builtin);
lean_object* initialize_llmlangLogosBinding_QfLiaAdmissibility(uint8_t builtin);
void lean_initialize_runtime_module();
static bool _G_initialized = false;
LEAN_EXPORT lean_object* initialize_llmlangLogosBinding_SolverRelationalQuery(uint8_t builtin) {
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
res = initialize_llmlangLogosBinding_QfLiaAdmissibility(builtin);
if (lean_io_result_is_error(res)) return res;
lean_dec_ref(res);
return lean_io_result_mk_ok(lean_box(0));
}
#ifdef __cplusplus
}
#endif
