// Lean compiler output
// Module: SourceQueryEnvelope
// Imports: public import Init public meta import Init public import SolverRelationalQuery public import LLMLangLogosBinding public import QuerySymbolRenaming public import TypedQueryEquality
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
lean_object* l_List_reverse___redArg(lean_object*);
lean_object* l_Lean_JsonNumber_fromNat(lean_object*);
lean_object* l_Lean_Json_mkObj(lean_object*);
lean_object* l_Lean_List_toJson___at___00Lean_Option_toJson___at___00Lean_Server_instToJsonIlean_toJson_spec__1_spec__1(lean_object*);
lean_object* l_Lean_Json_compress(lean_object*);
lean_object* lp_llmlangLogosBinding_LLMLang_ProgramRelationalQuery_compileRelationalQuery(uint8_t, lean_object*, lean_object*, lean_object*, lean_object*);
lean_object* lp_llmlangLogosBinding_LLMLang_ProgramRelationalQuery_RelationalQuery_lower(lean_object*, lean_object*, lean_object*);
lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_symbols___redArg(lean_object*);
lean_object* lp_llmlangLogosBinding_LLMLang_CanonicalQuerySymbols_SymbolBinding_reference(lean_object*);
uint8_t lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableEqReference_decEq(lean_object*, lean_object*);
lean_object* lean_string_append(lean_object*, lean_object*);
lean_object* lp_llmlangLogosBinding_LLMLang_CanonicalQuerySymbols_SymbolBinding_name(lean_object*);
lean_object* l_instDecidableEqString___boxed(lean_object*, lean_object*);
uint8_t l_List_nodupDecidable___redArg(lean_object*, lean_object*);
lean_object* l_Nat_reprFast(lean_object*);
lean_object* lp_llmlangLogosBinding_LLMLang_CanonicalQuerySymbols_bindingOnSide(lean_object*, lean_object*, uint8_t);
lean_object* lp_llmlangLogosBinding_LLMLang_LogosQueryAdapter_toLogosQueryTerm(uint8_t, lean_object*);
lean_object* lp_llmlangLogosBinding_List_find_x3f___at___00LLMLang_CanonicalQuerySymbols_valuationForPair_spec__0(lean_object*, lean_object*);
lean_object* lp_llmlangLogosBinding_LLMLang_QuerySymbolRenaming_rename___redArg(lean_object*, lean_object*);
lean_object* l_Lean_JsonNumber_fromInt(lean_object*);
uint8_t l_instDecidableEqProd___redArg(lean_object*, lean_object*, lean_object*, lean_object*);
lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_instDecidableEqWireDeclaration___boxed(lean_object*, lean_object*);
uint8_t l_instDecidableEqList___redArg(lean_object*, lean_object*, lean_object*);
uint8_t lean_string_dec_eq(lean_object*, lean_object*);
lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeCanonicalRelationalQuery(lean_object*);
lean_object* lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_exactEq___redArg(lean_object*, lean_object*);
static const lean_string_object lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_sortName___closed__0_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 4, .m_capacity = 4, .m_length = 3, .m_data = "Int"};
static const lean_object* lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_sortName___closed__0 = (const lean_object*)&lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_sortName___closed__0_value;
static const lean_string_object lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_sortName___closed__1_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 5, .m_capacity = 5, .m_length = 4, .m_data = "Bool"};
static const lean_object* lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_sortName___closed__1 = (const lean_object*)&lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_sortName___closed__1_value;
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_sortName(uint8_t);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_sortName___boxed(lean_object*);
static const lean_string_object lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_node___closed__0_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 3, .m_capacity = 3, .m_length = 2, .m_data = "op"};
static const lean_object* lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_node___closed__0 = (const lean_object*)&lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_node___closed__0_value;
static const lean_string_object lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_node___closed__1_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 5, .m_capacity = 5, .m_length = 4, .m_data = "sort"};
static const lean_object* lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_node___closed__1 = (const lean_object*)&lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_node___closed__1_value;
static const lean_string_object lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_node___closed__2_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 5, .m_capacity = 5, .m_length = 4, .m_data = "args"};
static const lean_object* lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_node___closed__2 = (const lean_object*)&lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_node___closed__2_value;
static const lean_string_object lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_node___closed__3_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 5, .m_capacity = 5, .m_length = 4, .m_data = "atom"};
static const lean_object* lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_node___closed__3 = (const lean_object*)&lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_node___closed__3_value;
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_node(uint8_t, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_node___boxed(lean_object*, lean_object*, lean_object*, lean_object*);
static const lean_string_object lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_wireName___closed__0_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 3, .m_capacity = 3, .m_length = 2, .m_data = "_L"};
static const lean_object* lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_wireName___closed__0 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_wireName___closed__0_value;
static const lean_string_object lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_wireName___closed__1_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 3, .m_capacity = 3, .m_length = 2, .m_data = "_R"};
static const lean_object* lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_wireName___closed__1 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_wireName___closed__1_value;
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_wireName(lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_wireName___boxed(lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_wireNames(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_wireNames___boxed(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_find_x3f___at___00LLMLang_SourceQueryEnvelope_wireValuation_spec__0(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_find_x3f___at___00LLMLang_SourceQueryEnvelope_wireValuation_spec__0___boxed(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_wireValuation(lean_object*, lean_object*, lean_object*, uint8_t);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_wireValuation___boxed(lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_wireTerm___redArg(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_wireTerm(lean_object*, uint8_t, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_wireTerm___boxed(lean_object*, lean_object*, lean_object*);
LEAN_EXPORT uint8_t lp_llmlangLogosBinding_List_any___at___00__private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_requireCoverage_spec__0(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_any___at___00__private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_requireCoverage_spec__0___boxed(lean_object*, lean_object*);
static const lean_string_object lp_llmlangLogosBinding_List_forIn_x27_loop___at___00__private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_requireCoverage_spec__1___redArg___closed__0_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 34, .m_capacity = 34, .m_length = 33, .m_data = "missing exact source binding for "};
static const lean_object* lp_llmlangLogosBinding_List_forIn_x27_loop___at___00__private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_requireCoverage_spec__1___redArg___closed__0 = (const lean_object*)&lp_llmlangLogosBinding_List_forIn_x27_loop___at___00__private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_requireCoverage_spec__1___redArg___closed__0_value;
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_forIn_x27_loop___at___00__private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_requireCoverage_spec__1___redArg(lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_forIn_x27_loop___at___00__private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_requireCoverage_spec__1___redArg___boxed(lean_object*, lean_object*, lean_object*);
static const lean_ctor_object lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_requireCoverage___redArg___closed__0_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 1}, .m_objs = {((lean_object*)(((size_t)(0) << 1) | 1))}};
static const lean_object* lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_requireCoverage___redArg___closed__0 = (const lean_object*)&lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_requireCoverage___redArg___closed__0_value;
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_requireCoverage___redArg(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_requireCoverage___redArg___boxed(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_requireCoverage(uint8_t, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_requireCoverage___boxed(lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_forIn_x27_loop___at___00__private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_requireCoverage_spec__1(lean_object*, lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_forIn_x27_loop___at___00__private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_requireCoverage_spec__1___boxed(lean_object*, lean_object*, lean_object*, lean_object*, lean_object*);
static const lean_string_object lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encode___redArg___closed__0_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 4, .m_capacity = 4, .m_length = 3, .m_data = "int"};
static const lean_object* lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encode___redArg___closed__0 = (const lean_object*)&lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encode___redArg___closed__0_value;
static const lean_string_object lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encode___redArg___closed__1_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 5, .m_capacity = 5, .m_length = 4, .m_data = "bool"};
static const lean_object* lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encode___redArg___closed__1 = (const lean_object*)&lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encode___redArg___closed__1_value;
static const lean_string_object lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encode___redArg___closed__2_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 7, .m_capacity = 7, .m_length = 6, .m_data = "symbol"};
static const lean_object* lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encode___redArg___closed__2 = (const lean_object*)&lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encode___redArg___closed__2_value;
static const lean_string_object lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encode___redArg___closed__3_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 4, .m_capacity = 4, .m_length = 3, .m_data = "not"};
static const lean_object* lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encode___redArg___closed__3 = (const lean_object*)&lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encode___redArg___closed__3_value;
static const lean_string_object lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encode___redArg___closed__4_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 4, .m_capacity = 4, .m_length = 3, .m_data = "neg"};
static const lean_object* lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encode___redArg___closed__4 = (const lean_object*)&lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encode___redArg___closed__4_value;
static const lean_string_object lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encode___redArg___closed__5_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 4, .m_capacity = 4, .m_length = 3, .m_data = "add"};
static const lean_object* lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encode___redArg___closed__5 = (const lean_object*)&lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encode___redArg___closed__5_value;
static const lean_string_object lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encode___redArg___closed__6_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 4, .m_capacity = 4, .m_length = 3, .m_data = "sub"};
static const lean_object* lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encode___redArg___closed__6 = (const lean_object*)&lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encode___redArg___closed__6_value;
static const lean_string_object lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encode___redArg___closed__7_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 4, .m_capacity = 4, .m_length = 3, .m_data = "mul"};
static const lean_object* lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encode___redArg___closed__7 = (const lean_object*)&lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encode___redArg___closed__7_value;
static const lean_string_object lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encode___redArg___closed__9_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 3, .m_capacity = 3, .m_length = 2, .m_data = "lt"};
static const lean_object* lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encode___redArg___closed__9 = (const lean_object*)&lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encode___redArg___closed__9_value;
static const lean_string_object lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encode___redArg___closed__10_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 3, .m_capacity = 3, .m_length = 2, .m_data = "le"};
static const lean_object* lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encode___redArg___closed__10 = (const lean_object*)&lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encode___redArg___closed__10_value;
static const lean_string_object lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encode___redArg___closed__11_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 4, .m_capacity = 4, .m_length = 3, .m_data = "and"};
static const lean_object* lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encode___redArg___closed__11 = (const lean_object*)&lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encode___redArg___closed__11_value;
static const lean_string_object lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encode___redArg___closed__12_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 3, .m_capacity = 3, .m_length = 2, .m_data = "or"};
static const lean_object* lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encode___redArg___closed__12 = (const lean_object*)&lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encode___redArg___closed__12_value;
static const lean_string_object lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encode___redArg___closed__13_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 4, .m_capacity = 4, .m_length = 3, .m_data = "ite"};
static const lean_object* lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encode___redArg___closed__13 = (const lean_object*)&lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encode___redArg___closed__13_value;
static const lean_string_object lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encode___redArg___closed__8_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 3, .m_capacity = 3, .m_length = 2, .m_data = "eq"};
static const lean_object* lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encode___redArg___closed__8 = (const lean_object*)&lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encode___redArg___closed__8_value;
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encode___redArg(lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encodeList(lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encode(uint8_t, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encode___boxed(lean_object*, lean_object*);
static const lean_string_object lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_declarationJson___closed__0_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 5, .m_capacity = 5, .m_length = 4, .m_data = "name"};
static const lean_object* lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_declarationJson___closed__0 = (const lean_object*)&lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_declarationJson___closed__0_value;
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_declarationJson(lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_declarationJson___boxed(lean_object*);
static const lean_string_object lp_llmlangLogosBinding_List_mapTR_loop___at___00__private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_contractName_spec__0___closed__0_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 3, .m_capacity = 3, .m_length = 2, .m_data = "id"};
static const lean_object* lp_llmlangLogosBinding_List_mapTR_loop___at___00__private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_contractName_spec__0___closed__0 = (const lean_object*)&lp_llmlangLogosBinding_List_mapTR_loop___at___00__private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_contractName_spec__0___closed__0_value;
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_mapTR_loop___at___00__private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_contractName_spec__0(lean_object*, lean_object*);
static const lean_string_object lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_contractName___closed__0_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 9, .m_capacity = 9, .m_length = 8, .m_data = "returned"};
static const lean_object* lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_contractName___closed__0 = (const lean_object*)&lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_contractName___closed__0_value;
static const lean_string_object lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_contractName___closed__1_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 6, .m_capacity = 6, .m_length = 5, .m_data = "state"};
static const lean_object* lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_contractName___closed__1 = (const lean_object*)&lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_contractName___closed__1_value;
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_contractName(uint8_t, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_contractName___boxed(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_mapTR_loop___at___00LLMLang_SourceQueryEnvelope_sourceTypedEnvelope_spec__0(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_mapTR_loop___at___00LLMLang_SourceQueryEnvelope_sourceTypedEnvelope_spec__1(lean_object*, lean_object*);
static const lean_string_object lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_sourceTypedEnvelope___closed__0_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 32, .m_capacity = 32, .m_length = 31, .m_data = "wire symbol names are ambiguous"};
static const lean_object* lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_sourceTypedEnvelope___closed__0 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_sourceTypedEnvelope___closed__0_value;
static const lean_ctor_object lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_sourceTypedEnvelope___closed__1_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 0}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_sourceTypedEnvelope___closed__0_value)}};
static const lean_object* lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_sourceTypedEnvelope___closed__1 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_sourceTypedEnvelope___closed__1_value;
static const lean_string_object lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_sourceTypedEnvelope___closed__2_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 3, .m_capacity = 3, .m_length = 2, .m_data = "f_"};
static const lean_object* lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_sourceTypedEnvelope___closed__2 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_sourceTypedEnvelope___closed__2_value;
static const lean_string_object lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_sourceTypedEnvelope___closed__3_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 52, .m_capacity = 52, .m_length = 51, .m_data = "source formula must contain two ordered assumptions"};
static const lean_object* lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_sourceTypedEnvelope___closed__3 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_sourceTypedEnvelope___closed__3_value;
static const lean_ctor_object lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_sourceTypedEnvelope___closed__4_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 0}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_sourceTypedEnvelope___closed__3_value)}};
static const lean_object* lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_sourceTypedEnvelope___closed__4 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_sourceTypedEnvelope___closed__4_value;
static const lean_string_object lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_sourceTypedEnvelope___closed__5_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 51, .m_capacity = 51, .m_length = 50, .m_data = "source program, contract or factor is not admitted"};
static const lean_object* lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_sourceTypedEnvelope___closed__5 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_sourceTypedEnvelope___closed__5_value;
static const lean_ctor_object lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_sourceTypedEnvelope___closed__6_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 0}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_sourceTypedEnvelope___closed__5_value)}};
static const lean_object* lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_sourceTypedEnvelope___closed__6 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_sourceTypedEnvelope___closed__6_value;
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_sourceTypedEnvelope(uint8_t, lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_sourceTypedEnvelope___boxed(lean_object*, lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_sourceTypedEnvelope_match__4_splitter___redArg(lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_sourceTypedEnvelope_match__4_splitter(lean_object*, lean_object*, lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_sourceTypedEnvelope_match__4_splitter___boxed(lean_object*, lean_object*, lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_sourceTypedEnvelope_match__1_splitter___redArg(lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_sourceTypedEnvelope_match__1_splitter(lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_mapTR_loop___at___00__private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encodeEnvelope_spec__0(lean_object*, lean_object*);
static const lean_string_object lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encodeEnvelope___closed__0_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 7, .m_capacity = 7, .m_length = 6, .m_data = "schema"};
static const lean_object* lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encodeEnvelope___closed__0 = (const lean_object*)&lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encodeEnvelope___closed__0_value;
static const lean_string_object lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encodeEnvelope___closed__1_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 34, .m_capacity = 34, .m_length = 33, .m_data = "llmlang.qf_lia.relational-query/2"};
static const lean_object* lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encodeEnvelope___closed__1 = (const lean_object*)&lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encodeEnvelope___closed__1_value;
static const lean_ctor_object lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encodeEnvelope___closed__2_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 3}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encodeEnvelope___closed__1_value)}};
static const lean_object* lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encodeEnvelope___closed__2 = (const lean_object*)&lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encodeEnvelope___closed__2_value;
static const lean_ctor_object lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encodeEnvelope___closed__3_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*2 + 0, .m_other = 2, .m_tag = 0}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encodeEnvelope___closed__0_value),((lean_object*)&lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encodeEnvelope___closed__2_value)}};
static const lean_object* lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encodeEnvelope___closed__3 = (const lean_object*)&lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encodeEnvelope___closed__3_value;
static const lean_string_object lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encodeEnvelope___closed__4_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 7, .m_capacity = 7, .m_length = 6, .m_data = "factor"};
static const lean_object* lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encodeEnvelope___closed__4 = (const lean_object*)&lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encodeEnvelope___closed__4_value;
static const lean_string_object lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encodeEnvelope___closed__5_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 12, .m_capacity = 12, .m_length = 11, .m_data = "factor_left"};
static const lean_object* lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encodeEnvelope___closed__5 = (const lean_object*)&lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encodeEnvelope___closed__5_value;
static const lean_string_object lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encodeEnvelope___closed__6_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 13, .m_capacity = 13, .m_length = 12, .m_data = "factor_right"};
static const lean_object* lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encodeEnvelope___closed__6 = (const lean_object*)&lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encodeEnvelope___closed__6_value;
static const lean_string_object lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encodeEnvelope___closed__7_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 13, .m_capacity = 13, .m_length = 12, .m_data = "declarations"};
static const lean_object* lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encodeEnvelope___closed__7 = (const lean_object*)&lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encodeEnvelope___closed__7_value;
static const lean_string_object lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encodeEnvelope___closed__8_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 18, .m_capacity = 18, .m_length = 17, .m_data = "factor_difference"};
static const lean_object* lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encodeEnvelope___closed__8 = (const lean_object*)&lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encodeEnvelope___closed__8_value;
static const lean_string_object lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encodeEnvelope___closed__9_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 20, .m_capacity = 20, .m_length = 19, .m_data = "observations_differ"};
static const lean_object* lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encodeEnvelope___closed__9 = (const lean_object*)&lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encodeEnvelope___closed__9_value;
static const lean_string_object lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encodeEnvelope___closed__10_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 21, .m_capacity = 21, .m_length = 20, .m_data = "observation_contract"};
static const lean_object* lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encodeEnvelope___closed__10 = (const lean_object*)&lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encodeEnvelope___closed__10_value;
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encodeEnvelope(lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_sourceEnvelope(uint8_t, lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_sourceEnvelope___boxed(lean_object*, lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT uint8_t lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_compareTypedEnvelopes___lam__0(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_compareTypedEnvelopes___lam__0___boxed(lean_object*, lean_object*);
LEAN_EXPORT uint8_t lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_compareTypedEnvelopes___lam__1(lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_compareTypedEnvelopes___lam__1___boxed(lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT uint8_t lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_compareTypedEnvelopes___lam__2(lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_compareTypedEnvelopes___lam__2___boxed(lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT uint8_t lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_compareTypedEnvelopes___lam__3(lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_compareTypedEnvelopes___lam__3___boxed(lean_object*, lean_object*, lean_object*, lean_object*);
static const lean_closure_object lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_compareTypedEnvelopes___closed__0_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_closure_object) + sizeof(void*)*0, .m_other = 0, .m_tag = 245}, .m_fun = (void*)lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_compareTypedEnvelopes___lam__0___boxed, .m_arity = 2, .m_num_fixed = 0, .m_objs = {} };
static const lean_object* lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_compareTypedEnvelopes___closed__0 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_compareTypedEnvelopes___closed__0_value;
static lean_once_cell_t lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_compareTypedEnvelopes___closed__1_once = LEAN_ONCE_CELL_INITIALIZER;
static lean_object* lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_compareTypedEnvelopes___closed__1;
static lean_once_cell_t lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_compareTypedEnvelopes___closed__2_once = LEAN_ONCE_CELL_INITIALIZER;
static lean_object* lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_compareTypedEnvelopes___closed__2;
static lean_once_cell_t lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_compareTypedEnvelopes___closed__3_once = LEAN_ONCE_CELL_INITIALIZER;
static lean_object* lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_compareTypedEnvelopes___closed__3;
static const lean_ctor_object lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_compareTypedEnvelopes___closed__4_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 1}, .m_objs = {((lean_object*)(((size_t)(0) << 1) | 1))}};
static const lean_object* lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_compareTypedEnvelopes___closed__4 = (const lean_object*)&lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_compareTypedEnvelopes___closed__4_value;
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_compareTypedEnvelopes(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_compareTypedEnvelopes___boxed(lean_object*, lean_object*);
static const lean_string_object lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_checkEnvelope___closed__0_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 53, .m_capacity = 53, .m_length = 52, .m_data = "wire bytes differ from the canonical source envelope"};
static const lean_object* lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_checkEnvelope___closed__0 = (const lean_object*)&lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_checkEnvelope___closed__0_value;
static const lean_ctor_object lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_checkEnvelope___closed__1_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 0}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_checkEnvelope___closed__0_value)}};
static const lean_object* lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_checkEnvelope___closed__1 = (const lean_object*)&lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_checkEnvelope___closed__1_value;
static const lean_string_object lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_checkEnvelope___closed__2_value = {.m_header = {.m_rc = 0, .m_cs_sz = 0, .m_other = 0, .m_tag = 249}, .m_size = 62, .m_capacity = 62, .m_length = 61, .m_data = "decoded query is structurally different from the source query"};
static const lean_object* lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_checkEnvelope___closed__2 = (const lean_object*)&lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_checkEnvelope___closed__2_value;
static const lean_ctor_object lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_checkEnvelope___closed__3_value = {.m_header = {.m_rc = 0, .m_cs_sz = sizeof(lean_ctor_object) + sizeof(void*)*1 + 0, .m_other = 1, .m_tag = 0}, .m_objs = {((lean_object*)&lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_checkEnvelope___closed__2_value)}};
static const lean_object* lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_checkEnvelope___closed__3 = (const lean_object*)&lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_checkEnvelope___closed__3_value;
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_checkEnvelope(lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_decodeSourceEnvelope(uint8_t, lean_object*, lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_decodeSourceEnvelope___boxed(lean_object*, lean_object*, lean_object*, lean_object*, lean_object*, lean_object*);
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_sortName(uint8_t v_x_3_){
_start:
{
if (v_x_3_ == 0)
{
lean_object* v___x_4_; 
v___x_4_ = ((lean_object*)(lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_sortName___closed__0));
return v___x_4_;
}
else
{
lean_object* v___x_5_; 
v___x_5_ = ((lean_object*)(lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_sortName___closed__1));
return v___x_5_;
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_sortName___boxed(lean_object* v_x_6_){
_start:
{
uint8_t v_x_22__boxed_7_; lean_object* v_res_8_; 
v_x_22__boxed_7_ = lean_unbox(v_x_6_);
v_res_8_ = lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_sortName(v_x_22__boxed_7_);
return v_res_8_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_node(uint8_t v_sort_13_, lean_object* v_op_14_, lean_object* v_args_15_, lean_object* v_atom_16_){
_start:
{
lean_object* v___x_17_; lean_object* v___x_18_; lean_object* v___x_19_; lean_object* v___x_20_; lean_object* v___x_21_; lean_object* v___x_22_; lean_object* v___x_23_; lean_object* v___x_24_; lean_object* v___x_25_; lean_object* v___x_26_; lean_object* v___x_27_; lean_object* v___x_28_; lean_object* v___x_29_; lean_object* v___x_30_; lean_object* v___x_31_; lean_object* v___x_32_; lean_object* v___x_33_; lean_object* v___x_34_; 
v___x_17_ = ((lean_object*)(lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_node___closed__0));
v___x_18_ = lean_alloc_ctor(3, 1, 0);
lean_ctor_set(v___x_18_, 0, v_op_14_);
v___x_19_ = lean_alloc_ctor(0, 2, 0);
lean_ctor_set(v___x_19_, 0, v___x_17_);
lean_ctor_set(v___x_19_, 1, v___x_18_);
v___x_20_ = ((lean_object*)(lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_node___closed__1));
v___x_21_ = lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_sortName(v_sort_13_);
v___x_22_ = lean_alloc_ctor(3, 1, 0);
lean_ctor_set(v___x_22_, 0, v___x_21_);
v___x_23_ = lean_alloc_ctor(0, 2, 0);
lean_ctor_set(v___x_23_, 0, v___x_20_);
lean_ctor_set(v___x_23_, 1, v___x_22_);
v___x_24_ = ((lean_object*)(lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_node___closed__2));
v___x_25_ = l_Lean_List_toJson___at___00Lean_Option_toJson___at___00Lean_Server_instToJsonIlean_toJson_spec__1_spec__1(v_args_15_);
v___x_26_ = lean_alloc_ctor(0, 2, 0);
lean_ctor_set(v___x_26_, 0, v___x_24_);
lean_ctor_set(v___x_26_, 1, v___x_25_);
v___x_27_ = ((lean_object*)(lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_node___closed__3));
v___x_28_ = lean_alloc_ctor(0, 2, 0);
lean_ctor_set(v___x_28_, 0, v___x_27_);
lean_ctor_set(v___x_28_, 1, v_atom_16_);
v___x_29_ = lean_box(0);
v___x_30_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v___x_30_, 0, v___x_28_);
lean_ctor_set(v___x_30_, 1, v___x_29_);
v___x_31_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v___x_31_, 0, v___x_26_);
lean_ctor_set(v___x_31_, 1, v___x_30_);
v___x_32_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v___x_32_, 0, v___x_23_);
lean_ctor_set(v___x_32_, 1, v___x_31_);
v___x_33_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v___x_33_, 0, v___x_19_);
lean_ctor_set(v___x_33_, 1, v___x_32_);
v___x_34_ = l_Lean_Json_mkObj(v___x_33_);
lean_dec_ref_known(v___x_33_, 2);
return v___x_34_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_node___boxed(lean_object* v_sort_35_, lean_object* v_op_36_, lean_object* v_args_37_, lean_object* v_atom_38_){
_start:
{
uint8_t v_sort_boxed_39_; lean_object* v_res_40_; 
v_sort_boxed_39_ = lean_unbox(v_sort_35_);
v_res_40_ = lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_node(v_sort_boxed_39_, v_op_36_, v_args_37_, v_atom_38_);
return v_res_40_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_wireName(lean_object* v_binding_43_){
_start:
{
uint8_t v_role_44_; lean_object* v___x_45_; 
v_role_44_ = lean_ctor_get_uint8(v_binding_43_, sizeof(void*)*1);
v___x_45_ = lp_llmlangLogosBinding_LLMLang_CanonicalQuerySymbols_SymbolBinding_name(v_binding_43_);
switch(v_role_44_)
{
case 0:
{
return v___x_45_;
}
case 1:
{
lean_object* v___x_46_; lean_object* v___x_47_; 
v___x_46_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_wireName___closed__0));
v___x_47_ = lean_string_append(v___x_45_, v___x_46_);
return v___x_47_;
}
default: 
{
lean_object* v___x_48_; lean_object* v___x_49_; 
v___x_48_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_wireName___closed__1));
v___x_49_ = lean_string_append(v___x_45_, v___x_48_);
return v___x_49_;
}
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_wireName___boxed(lean_object* v_binding_50_){
_start:
{
lean_object* v_res_51_; 
v_res_51_ = lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_wireName(v_binding_50_);
lean_dec_ref(v_binding_50_);
return v_res_51_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_wireNames(lean_object* v_bindings_52_, lean_object* v_name_53_){
_start:
{
lean_object* v___x_54_; 
v___x_54_ = lp_llmlangLogosBinding_List_find_x3f___at___00LLMLang_CanonicalQuerySymbols_valuationForPair_spec__0(v_name_53_, v_bindings_52_);
if (lean_obj_tag(v___x_54_) == 0)
{
lean_inc_ref(v_name_53_);
return v_name_53_;
}
else
{
lean_object* v_val_55_; lean_object* v___x_56_; 
v_val_55_ = lean_ctor_get(v___x_54_, 0);
lean_inc(v_val_55_);
lean_dec_ref_known(v___x_54_, 1);
v___x_56_ = lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_wireName(v_val_55_);
lean_dec(v_val_55_);
return v___x_56_;
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_wireNames___boxed(lean_object* v_bindings_57_, lean_object* v_name_58_){
_start:
{
lean_object* v_res_59_; 
v_res_59_ = lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_wireNames(v_bindings_57_, v_name_58_);
lean_dec_ref(v_name_58_);
lean_dec(v_bindings_57_);
return v_res_59_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_find_x3f___at___00LLMLang_SourceQueryEnvelope_wireValuation_spec__0(lean_object* v_name_60_, lean_object* v_x_61_){
_start:
{
if (lean_obj_tag(v_x_61_) == 0)
{
lean_object* v___x_62_; 
v___x_62_ = lean_box(0);
return v___x_62_;
}
else
{
lean_object* v_head_63_; lean_object* v_tail_64_; lean_object* v___x_65_; uint8_t v___x_66_; 
v_head_63_ = lean_ctor_get(v_x_61_, 0);
v_tail_64_ = lean_ctor_get(v_x_61_, 1);
v___x_65_ = lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_wireName(v_head_63_);
v___x_66_ = lean_string_dec_eq(v___x_65_, v_name_60_);
lean_dec_ref(v___x_65_);
if (v___x_66_ == 0)
{
v_x_61_ = v_tail_64_;
goto _start;
}
else
{
lean_object* v___x_68_; 
lean_inc(v_head_63_);
v___x_68_ = lean_alloc_ctor(1, 1, 0);
lean_ctor_set(v___x_68_, 0, v_head_63_);
return v___x_68_;
}
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_find_x3f___at___00LLMLang_SourceQueryEnvelope_wireValuation_spec__0___boxed(lean_object* v_name_69_, lean_object* v_x_70_){
_start:
{
lean_object* v_res_71_; 
v_res_71_ = lp_llmlangLogosBinding_List_find_x3f___at___00LLMLang_SourceQueryEnvelope_wireValuation_spec__0(v_name_69_, v_x_70_);
lean_dec(v_x_70_);
lean_dec_ref(v_name_69_);
return v_res_71_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_wireValuation(lean_object* v_bindings_72_, lean_object* v_original_73_, lean_object* v_name_74_, uint8_t v_sort_75_){
_start:
{
lean_object* v___x_76_; 
v___x_76_ = lp_llmlangLogosBinding_List_find_x3f___at___00LLMLang_SourceQueryEnvelope_wireValuation_spec__0(v_name_74_, v_bindings_72_);
if (lean_obj_tag(v___x_76_) == 0)
{
lean_object* v___x_77_; lean_object* v___x_78_; 
v___x_77_ = lean_box(v_sort_75_);
v___x_78_ = lean_apply_2(v_original_73_, v_name_74_, v___x_77_);
return v___x_78_;
}
else
{
lean_object* v_val_79_; lean_object* v___x_80_; lean_object* v___x_81_; lean_object* v___x_82_; 
lean_dec_ref(v_name_74_);
v_val_79_ = lean_ctor_get(v___x_76_, 0);
lean_inc(v_val_79_);
lean_dec_ref_known(v___x_76_, 1);
v___x_80_ = lp_llmlangLogosBinding_LLMLang_CanonicalQuerySymbols_SymbolBinding_name(v_val_79_);
lean_dec(v_val_79_);
v___x_81_ = lean_box(v_sort_75_);
v___x_82_ = lean_apply_2(v_original_73_, v___x_80_, v___x_81_);
return v___x_82_;
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_wireValuation___boxed(lean_object* v_bindings_83_, lean_object* v_original_84_, lean_object* v_name_85_, lean_object* v_sort_86_){
_start:
{
uint8_t v_sort_boxed_87_; lean_object* v_res_88_; 
v_sort_boxed_87_ = lean_unbox(v_sort_86_);
v_res_88_ = lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_wireValuation(v_bindings_83_, v_original_84_, v_name_85_, v_sort_boxed_87_);
lean_dec(v_bindings_83_);
return v_res_88_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_wireTerm___redArg(lean_object* v_bindings_89_, lean_object* v_term_90_){
_start:
{
lean_object* v___x_91_; lean_object* v___x_92_; 
v___x_91_ = lean_alloc_closure((void*)(lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_wireNames___boxed), 2, 1);
lean_closure_set(v___x_91_, 0, v_bindings_89_);
v___x_92_ = lp_llmlangLogosBinding_LLMLang_QuerySymbolRenaming_rename___redArg(v___x_91_, v_term_90_);
return v___x_92_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_wireTerm(lean_object* v_bindings_93_, uint8_t v_sort_94_, lean_object* v_term_95_){
_start:
{
lean_object* v___x_96_; 
v___x_96_ = lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_wireTerm___redArg(v_bindings_93_, v_term_95_);
return v___x_96_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_wireTerm___boxed(lean_object* v_bindings_97_, lean_object* v_sort_98_, lean_object* v_term_99_){
_start:
{
uint8_t v_sort_boxed_100_; lean_object* v_res_101_; 
v_sort_boxed_100_ = lean_unbox(v_sort_98_);
v_res_101_ = lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_wireTerm(v_bindings_97_, v_sort_boxed_100_, v_term_99_);
return v_res_101_;
}
}
LEAN_EXPORT uint8_t lp_llmlangLogosBinding_List_any___at___00__private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_requireCoverage_spec__0(lean_object* v_a_102_, lean_object* v_x_103_){
_start:
{
if (lean_obj_tag(v_x_103_) == 0)
{
uint8_t v___x_104_; 
v___x_104_ = 0;
return v___x_104_;
}
else
{
lean_object* v_head_105_; lean_object* v_tail_106_; lean_object* v___x_107_; uint8_t v___x_108_; 
v_head_105_ = lean_ctor_get(v_x_103_, 0);
lean_inc(v_head_105_);
v_tail_106_ = lean_ctor_get(v_x_103_, 1);
lean_inc(v_tail_106_);
lean_dec_ref_known(v_x_103_, 2);
v___x_107_ = lp_llmlangLogosBinding_LLMLang_CanonicalQuerySymbols_SymbolBinding_reference(v_head_105_);
v___x_108_ = lp_llmlangLogosBinding_LLMLang_SourceSyntax_instDecidableEqReference_decEq(v___x_107_, v_a_102_);
lean_dec_ref(v___x_107_);
if (v___x_108_ == 0)
{
v_x_103_ = v_tail_106_;
goto _start;
}
else
{
lean_dec(v_tail_106_);
return v___x_108_;
}
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_any___at___00__private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_requireCoverage_spec__0___boxed(lean_object* v_a_110_, lean_object* v_x_111_){
_start:
{
uint8_t v_res_112_; lean_object* v_r_113_; 
v_res_112_ = lp_llmlangLogosBinding_List_any___at___00__private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_requireCoverage_spec__0(v_a_110_, v_x_111_);
lean_dec_ref(v_a_110_);
v_r_113_ = lean_box(v_res_112_);
return v_r_113_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_forIn_x27_loop___at___00__private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_requireCoverage_spec__1___redArg(lean_object* v_bindings_115_, lean_object* v_as_x27_116_, lean_object* v_b_117_){
_start:
{
if (lean_obj_tag(v_as_x27_116_) == 0)
{
lean_object* v___x_118_; 
lean_dec(v_bindings_115_);
v___x_118_ = lean_alloc_ctor(1, 1, 0);
lean_ctor_set(v___x_118_, 0, v_b_117_);
return v___x_118_;
}
else
{
lean_object* v_head_119_; lean_object* v_tail_120_; uint8_t v___x_121_; 
v_head_119_ = lean_ctor_get(v_as_x27_116_, 0);
v_tail_120_ = lean_ctor_get(v_as_x27_116_, 1);
lean_inc(v_bindings_115_);
v___x_121_ = lp_llmlangLogosBinding_List_any___at___00__private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_requireCoverage_spec__0(v_head_119_, v_bindings_115_);
if (v___x_121_ == 0)
{
lean_object* v_name_122_; lean_object* v___x_123_; lean_object* v___x_124_; lean_object* v___x_125_; 
lean_dec(v_bindings_115_);
v_name_122_ = lean_ctor_get(v_head_119_, 0);
v___x_123_ = ((lean_object*)(lp_llmlangLogosBinding_List_forIn_x27_loop___at___00__private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_requireCoverage_spec__1___redArg___closed__0));
v___x_124_ = lean_string_append(v___x_123_, v_name_122_);
v___x_125_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v___x_125_, 0, v___x_124_);
return v___x_125_;
}
else
{
lean_object* v___x_126_; 
v___x_126_ = lean_box(0);
v_as_x27_116_ = v_tail_120_;
v_b_117_ = v___x_126_;
goto _start;
}
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_forIn_x27_loop___at___00__private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_requireCoverage_spec__1___redArg___boxed(lean_object* v_bindings_128_, lean_object* v_as_x27_129_, lean_object* v_b_130_){
_start:
{
lean_object* v_res_131_; 
v_res_131_ = lp_llmlangLogosBinding_List_forIn_x27_loop___at___00__private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_requireCoverage_spec__1___redArg(v_bindings_128_, v_as_x27_129_, v_b_130_);
lean_dec(v_as_x27_129_);
return v_res_131_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_requireCoverage___redArg(lean_object* v_bindings_134_, lean_object* v_term_135_){
_start:
{
lean_object* v___x_136_; lean_object* v___x_137_; lean_object* v___x_138_; 
v___x_136_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_symbols___redArg(v_term_135_);
v___x_137_ = lean_box(0);
v___x_138_ = lp_llmlangLogosBinding_List_forIn_x27_loop___at___00__private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_requireCoverage_spec__1___redArg(v_bindings_134_, v___x_136_, v___x_137_);
lean_dec(v___x_136_);
if (lean_obj_tag(v___x_138_) == 0)
{
return v___x_138_;
}
else
{
lean_object* v___x_139_; 
lean_dec_ref_known(v___x_138_, 1);
v___x_139_ = ((lean_object*)(lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_requireCoverage___redArg___closed__0));
return v___x_139_;
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_requireCoverage___redArg___boxed(lean_object* v_bindings_140_, lean_object* v_term_141_){
_start:
{
lean_object* v_res_142_; 
v_res_142_ = lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_requireCoverage___redArg(v_bindings_140_, v_term_141_);
lean_dec_ref(v_term_141_);
return v_res_142_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_requireCoverage(uint8_t v_sort_143_, lean_object* v_bindings_144_, lean_object* v_term_145_){
_start:
{
lean_object* v___x_146_; 
v___x_146_ = lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_requireCoverage___redArg(v_bindings_144_, v_term_145_);
return v___x_146_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_requireCoverage___boxed(lean_object* v_sort_147_, lean_object* v_bindings_148_, lean_object* v_term_149_){
_start:
{
uint8_t v_sort_boxed_150_; lean_object* v_res_151_; 
v_sort_boxed_150_ = lean_unbox(v_sort_147_);
v_res_151_ = lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_requireCoverage(v_sort_boxed_150_, v_bindings_148_, v_term_149_);
lean_dec_ref(v_term_149_);
return v_res_151_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_forIn_x27_loop___at___00__private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_requireCoverage_spec__1(lean_object* v_bindings_152_, lean_object* v_as_153_, lean_object* v_as_x27_154_, lean_object* v_b_155_, lean_object* v_a_156_){
_start:
{
lean_object* v___x_157_; 
v___x_157_ = lp_llmlangLogosBinding_List_forIn_x27_loop___at___00__private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_requireCoverage_spec__1___redArg(v_bindings_152_, v_as_x27_154_, v_b_155_);
return v___x_157_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_forIn_x27_loop___at___00__private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_requireCoverage_spec__1___boxed(lean_object* v_bindings_158_, lean_object* v_as_159_, lean_object* v_as_x27_160_, lean_object* v_b_161_, lean_object* v_a_162_){
_start:
{
lean_object* v_res_163_; 
v_res_163_ = lp_llmlangLogosBinding_List_forIn_x27_loop___at___00__private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_requireCoverage_spec__1(v_bindings_158_, v_as_159_, v_as_x27_160_, v_b_161_, v_a_162_);
lean_dec(v_as_x27_160_);
lean_dec(v_as_159_);
return v_res_163_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encode___redArg(lean_object* v_x_178_){
_start:
{
switch(lean_obj_tag(v_x_178_))
{
case 0:
{
lean_object* v_a_179_; lean_object* v___x_181_; uint8_t v_isShared_182_; uint8_t v_isSharedCheck_191_; 
v_a_179_ = lean_ctor_get(v_x_178_, 0);
v_isSharedCheck_191_ = !lean_is_exclusive(v_x_178_);
if (v_isSharedCheck_191_ == 0)
{
v___x_181_ = v_x_178_;
v_isShared_182_ = v_isSharedCheck_191_;
goto v_resetjp_180_;
}
else
{
lean_inc(v_a_179_);
lean_dec(v_x_178_);
v___x_181_ = lean_box(0);
v_isShared_182_ = v_isSharedCheck_191_;
goto v_resetjp_180_;
}
v_resetjp_180_:
{
uint8_t v___x_183_; lean_object* v___x_184_; lean_object* v___x_185_; lean_object* v___x_186_; lean_object* v___x_188_; 
v___x_183_ = 0;
v___x_184_ = ((lean_object*)(lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encode___redArg___closed__0));
v___x_185_ = lean_box(0);
v___x_186_ = l_Lean_JsonNumber_fromInt(v_a_179_);
if (v_isShared_182_ == 0)
{
lean_ctor_set_tag(v___x_181_, 2);
lean_ctor_set(v___x_181_, 0, v___x_186_);
v___x_188_ = v___x_181_;
goto v_reusejp_187_;
}
else
{
lean_object* v_reuseFailAlloc_190_; 
v_reuseFailAlloc_190_ = lean_alloc_ctor(2, 1, 0);
lean_ctor_set(v_reuseFailAlloc_190_, 0, v___x_186_);
v___x_188_ = v_reuseFailAlloc_190_;
goto v_reusejp_187_;
}
v_reusejp_187_:
{
lean_object* v___x_189_; 
v___x_189_ = lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_node(v___x_183_, v___x_184_, v___x_185_, v___x_188_);
return v___x_189_;
}
}
}
case 1:
{
uint8_t v_a_192_; lean_object* v___x_194_; uint8_t v_isShared_195_; uint8_t v_isSharedCheck_203_; 
v_a_192_ = lean_ctor_get_uint8(v_x_178_, 0);
v_isSharedCheck_203_ = !lean_is_exclusive(v_x_178_);
if (v_isSharedCheck_203_ == 0)
{
v___x_194_ = v_x_178_;
v_isShared_195_ = v_isSharedCheck_203_;
goto v_resetjp_193_;
}
else
{
lean_dec(v_x_178_);
v___x_194_ = lean_box(0);
v_isShared_195_ = v_isSharedCheck_203_;
goto v_resetjp_193_;
}
v_resetjp_193_:
{
uint8_t v___x_196_; lean_object* v___x_197_; lean_object* v___x_198_; lean_object* v___x_200_; 
v___x_196_ = 1;
v___x_197_ = ((lean_object*)(lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encode___redArg___closed__1));
v___x_198_ = lean_box(0);
if (v_isShared_195_ == 0)
{
v___x_200_ = v___x_194_;
goto v_reusejp_199_;
}
else
{
lean_object* v_reuseFailAlloc_202_; 
v_reuseFailAlloc_202_ = lean_alloc_ctor(1, 0, 1);
lean_ctor_set_uint8(v_reuseFailAlloc_202_, 0, v_a_192_);
v___x_200_ = v_reuseFailAlloc_202_;
goto v_reusejp_199_;
}
v_reusejp_199_:
{
lean_object* v___x_201_; 
v___x_201_ = lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_node(v___x_196_, v___x_197_, v___x_198_, v___x_200_);
return v___x_201_;
}
}
}
case 2:
{
lean_object* v_a_204_; lean_object* v___x_206_; uint8_t v_isShared_207_; uint8_t v_isSharedCheck_215_; 
v_a_204_ = lean_ctor_get(v_x_178_, 0);
v_isSharedCheck_215_ = !lean_is_exclusive(v_x_178_);
if (v_isSharedCheck_215_ == 0)
{
v___x_206_ = v_x_178_;
v_isShared_207_ = v_isSharedCheck_215_;
goto v_resetjp_205_;
}
else
{
lean_inc(v_a_204_);
lean_dec(v_x_178_);
v___x_206_ = lean_box(0);
v_isShared_207_ = v_isSharedCheck_215_;
goto v_resetjp_205_;
}
v_resetjp_205_:
{
uint8_t v___x_208_; lean_object* v___x_209_; lean_object* v___x_210_; lean_object* v___x_212_; 
v___x_208_ = 0;
v___x_209_ = ((lean_object*)(lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encode___redArg___closed__2));
v___x_210_ = lean_box(0);
if (v_isShared_207_ == 0)
{
lean_ctor_set_tag(v___x_206_, 3);
v___x_212_ = v___x_206_;
goto v_reusejp_211_;
}
else
{
lean_object* v_reuseFailAlloc_214_; 
v_reuseFailAlloc_214_ = lean_alloc_ctor(3, 1, 0);
lean_ctor_set(v_reuseFailAlloc_214_, 0, v_a_204_);
v___x_212_ = v_reuseFailAlloc_214_;
goto v_reusejp_211_;
}
v_reusejp_211_:
{
lean_object* v___x_213_; 
v___x_213_ = lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_node(v___x_208_, v___x_209_, v___x_210_, v___x_212_);
return v___x_213_;
}
}
}
case 3:
{
lean_object* v_a_216_; lean_object* v___x_218_; uint8_t v_isShared_219_; uint8_t v_isSharedCheck_227_; 
v_a_216_ = lean_ctor_get(v_x_178_, 0);
v_isSharedCheck_227_ = !lean_is_exclusive(v_x_178_);
if (v_isSharedCheck_227_ == 0)
{
v___x_218_ = v_x_178_;
v_isShared_219_ = v_isSharedCheck_227_;
goto v_resetjp_217_;
}
else
{
lean_inc(v_a_216_);
lean_dec(v_x_178_);
v___x_218_ = lean_box(0);
v_isShared_219_ = v_isSharedCheck_227_;
goto v_resetjp_217_;
}
v_resetjp_217_:
{
uint8_t v___x_220_; lean_object* v___x_221_; lean_object* v___x_222_; lean_object* v___x_224_; 
v___x_220_ = 1;
v___x_221_ = ((lean_object*)(lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encode___redArg___closed__2));
v___x_222_ = lean_box(0);
if (v_isShared_219_ == 0)
{
v___x_224_ = v___x_218_;
goto v_reusejp_223_;
}
else
{
lean_object* v_reuseFailAlloc_226_; 
v_reuseFailAlloc_226_ = lean_alloc_ctor(3, 1, 0);
lean_ctor_set(v_reuseFailAlloc_226_, 0, v_a_216_);
v___x_224_ = v_reuseFailAlloc_226_;
goto v_reusejp_223_;
}
v_reusejp_223_:
{
lean_object* v___x_225_; 
v___x_225_ = lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_node(v___x_220_, v___x_221_, v___x_222_, v___x_224_);
return v___x_225_;
}
}
}
case 4:
{
lean_object* v_a_228_; uint8_t v___x_229_; lean_object* v___x_230_; lean_object* v___x_231_; lean_object* v___x_232_; lean_object* v___x_233_; lean_object* v___x_234_; lean_object* v___x_235_; 
v_a_228_ = lean_ctor_get(v_x_178_, 0);
lean_inc_ref(v_a_228_);
lean_dec_ref_known(v_x_178_, 1);
v___x_229_ = 1;
v___x_230_ = ((lean_object*)(lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encode___redArg___closed__3));
v___x_231_ = lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encode___redArg(v_a_228_);
v___x_232_ = lean_box(0);
v___x_233_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v___x_233_, 0, v___x_231_);
lean_ctor_set(v___x_233_, 1, v___x_232_);
v___x_234_ = lean_box(0);
v___x_235_ = lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_node(v___x_229_, v___x_230_, v___x_233_, v___x_234_);
return v___x_235_;
}
case 5:
{
lean_object* v_a_236_; uint8_t v___x_237_; lean_object* v___x_238_; lean_object* v___x_239_; lean_object* v___x_240_; lean_object* v___x_241_; lean_object* v___x_242_; lean_object* v___x_243_; 
v_a_236_ = lean_ctor_get(v_x_178_, 0);
lean_inc_ref(v_a_236_);
lean_dec_ref_known(v_x_178_, 1);
v___x_237_ = 0;
v___x_238_ = ((lean_object*)(lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encode___redArg___closed__4));
v___x_239_ = lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encode___redArg(v_a_236_);
v___x_240_ = lean_box(0);
v___x_241_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v___x_241_, 0, v___x_239_);
lean_ctor_set(v___x_241_, 1, v___x_240_);
v___x_242_ = lean_box(0);
v___x_243_ = lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_node(v___x_237_, v___x_238_, v___x_241_, v___x_242_);
return v___x_243_;
}
case 6:
{
lean_object* v_a_244_; lean_object* v_a_245_; lean_object* v___x_247_; uint8_t v_isShared_248_; uint8_t v_isSharedCheck_260_; 
v_a_244_ = lean_ctor_get(v_x_178_, 0);
v_a_245_ = lean_ctor_get(v_x_178_, 1);
v_isSharedCheck_260_ = !lean_is_exclusive(v_x_178_);
if (v_isSharedCheck_260_ == 0)
{
v___x_247_ = v_x_178_;
v_isShared_248_ = v_isSharedCheck_260_;
goto v_resetjp_246_;
}
else
{
lean_inc(v_a_245_);
lean_inc(v_a_244_);
lean_dec(v_x_178_);
v___x_247_ = lean_box(0);
v_isShared_248_ = v_isSharedCheck_260_;
goto v_resetjp_246_;
}
v_resetjp_246_:
{
uint8_t v___x_249_; lean_object* v___x_250_; lean_object* v___x_251_; lean_object* v___x_252_; lean_object* v___x_253_; lean_object* v___x_255_; 
v___x_249_ = 0;
v___x_250_ = ((lean_object*)(lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encode___redArg___closed__5));
v___x_251_ = lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encode___redArg(v_a_244_);
v___x_252_ = lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encode___redArg(v_a_245_);
v___x_253_ = lean_box(0);
if (v_isShared_248_ == 0)
{
lean_ctor_set_tag(v___x_247_, 1);
lean_ctor_set(v___x_247_, 1, v___x_253_);
lean_ctor_set(v___x_247_, 0, v___x_252_);
v___x_255_ = v___x_247_;
goto v_reusejp_254_;
}
else
{
lean_object* v_reuseFailAlloc_259_; 
v_reuseFailAlloc_259_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v_reuseFailAlloc_259_, 0, v___x_252_);
lean_ctor_set(v_reuseFailAlloc_259_, 1, v___x_253_);
v___x_255_ = v_reuseFailAlloc_259_;
goto v_reusejp_254_;
}
v_reusejp_254_:
{
lean_object* v___x_256_; lean_object* v___x_257_; lean_object* v___x_258_; 
v___x_256_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v___x_256_, 0, v___x_251_);
lean_ctor_set(v___x_256_, 1, v___x_255_);
v___x_257_ = lean_box(0);
v___x_258_ = lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_node(v___x_249_, v___x_250_, v___x_256_, v___x_257_);
return v___x_258_;
}
}
}
case 7:
{
lean_object* v_a_261_; lean_object* v_a_262_; lean_object* v___x_264_; uint8_t v_isShared_265_; uint8_t v_isSharedCheck_277_; 
v_a_261_ = lean_ctor_get(v_x_178_, 0);
v_a_262_ = lean_ctor_get(v_x_178_, 1);
v_isSharedCheck_277_ = !lean_is_exclusive(v_x_178_);
if (v_isSharedCheck_277_ == 0)
{
v___x_264_ = v_x_178_;
v_isShared_265_ = v_isSharedCheck_277_;
goto v_resetjp_263_;
}
else
{
lean_inc(v_a_262_);
lean_inc(v_a_261_);
lean_dec(v_x_178_);
v___x_264_ = lean_box(0);
v_isShared_265_ = v_isSharedCheck_277_;
goto v_resetjp_263_;
}
v_resetjp_263_:
{
uint8_t v___x_266_; lean_object* v___x_267_; lean_object* v___x_268_; lean_object* v___x_269_; lean_object* v___x_270_; lean_object* v___x_272_; 
v___x_266_ = 0;
v___x_267_ = ((lean_object*)(lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encode___redArg___closed__6));
v___x_268_ = lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encode___redArg(v_a_261_);
v___x_269_ = lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encode___redArg(v_a_262_);
v___x_270_ = lean_box(0);
if (v_isShared_265_ == 0)
{
lean_ctor_set_tag(v___x_264_, 1);
lean_ctor_set(v___x_264_, 1, v___x_270_);
lean_ctor_set(v___x_264_, 0, v___x_269_);
v___x_272_ = v___x_264_;
goto v_reusejp_271_;
}
else
{
lean_object* v_reuseFailAlloc_276_; 
v_reuseFailAlloc_276_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v_reuseFailAlloc_276_, 0, v___x_269_);
lean_ctor_set(v_reuseFailAlloc_276_, 1, v___x_270_);
v___x_272_ = v_reuseFailAlloc_276_;
goto v_reusejp_271_;
}
v_reusejp_271_:
{
lean_object* v___x_273_; lean_object* v___x_274_; lean_object* v___x_275_; 
v___x_273_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v___x_273_, 0, v___x_268_);
lean_ctor_set(v___x_273_, 1, v___x_272_);
v___x_274_ = lean_box(0);
v___x_275_ = lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_node(v___x_266_, v___x_267_, v___x_273_, v___x_274_);
return v___x_275_;
}
}
}
case 8:
{
lean_object* v_a_278_; lean_object* v_a_279_; lean_object* v___x_281_; uint8_t v_isShared_282_; uint8_t v_isSharedCheck_294_; 
v_a_278_ = lean_ctor_get(v_x_178_, 0);
v_a_279_ = lean_ctor_get(v_x_178_, 1);
v_isSharedCheck_294_ = !lean_is_exclusive(v_x_178_);
if (v_isSharedCheck_294_ == 0)
{
v___x_281_ = v_x_178_;
v_isShared_282_ = v_isSharedCheck_294_;
goto v_resetjp_280_;
}
else
{
lean_inc(v_a_279_);
lean_inc(v_a_278_);
lean_dec(v_x_178_);
v___x_281_ = lean_box(0);
v_isShared_282_ = v_isSharedCheck_294_;
goto v_resetjp_280_;
}
v_resetjp_280_:
{
uint8_t v___x_283_; lean_object* v___x_284_; lean_object* v___x_285_; lean_object* v___x_286_; lean_object* v___x_287_; lean_object* v___x_289_; 
v___x_283_ = 0;
v___x_284_ = ((lean_object*)(lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encode___redArg___closed__7));
v___x_285_ = lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encode___redArg(v_a_278_);
v___x_286_ = lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encode___redArg(v_a_279_);
v___x_287_ = lean_box(0);
if (v_isShared_282_ == 0)
{
lean_ctor_set_tag(v___x_281_, 1);
lean_ctor_set(v___x_281_, 1, v___x_287_);
lean_ctor_set(v___x_281_, 0, v___x_286_);
v___x_289_ = v___x_281_;
goto v_reusejp_288_;
}
else
{
lean_object* v_reuseFailAlloc_293_; 
v_reuseFailAlloc_293_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v_reuseFailAlloc_293_, 0, v___x_286_);
lean_ctor_set(v_reuseFailAlloc_293_, 1, v___x_287_);
v___x_289_ = v_reuseFailAlloc_293_;
goto v_reusejp_288_;
}
v_reusejp_288_:
{
lean_object* v___x_290_; lean_object* v___x_291_; lean_object* v___x_292_; 
v___x_290_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v___x_290_, 0, v___x_285_);
lean_ctor_set(v___x_290_, 1, v___x_289_);
v___x_291_ = lean_box(0);
v___x_292_ = lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_node(v___x_283_, v___x_284_, v___x_290_, v___x_291_);
return v___x_292_;
}
}
}
case 11:
{
lean_object* v_a_295_; lean_object* v_a_296_; lean_object* v___x_298_; uint8_t v_isShared_299_; uint8_t v_isSharedCheck_311_; 
v_a_295_ = lean_ctor_get(v_x_178_, 0);
v_a_296_ = lean_ctor_get(v_x_178_, 1);
v_isSharedCheck_311_ = !lean_is_exclusive(v_x_178_);
if (v_isSharedCheck_311_ == 0)
{
v___x_298_ = v_x_178_;
v_isShared_299_ = v_isSharedCheck_311_;
goto v_resetjp_297_;
}
else
{
lean_inc(v_a_296_);
lean_inc(v_a_295_);
lean_dec(v_x_178_);
v___x_298_ = lean_box(0);
v_isShared_299_ = v_isSharedCheck_311_;
goto v_resetjp_297_;
}
v_resetjp_297_:
{
uint8_t v___x_300_; lean_object* v___x_301_; lean_object* v___x_302_; lean_object* v___x_303_; lean_object* v___x_304_; lean_object* v___x_306_; 
v___x_300_ = 1;
v___x_301_ = ((lean_object*)(lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encode___redArg___closed__9));
v___x_302_ = lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encode___redArg(v_a_295_);
v___x_303_ = lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encode___redArg(v_a_296_);
v___x_304_ = lean_box(0);
if (v_isShared_299_ == 0)
{
lean_ctor_set_tag(v___x_298_, 1);
lean_ctor_set(v___x_298_, 1, v___x_304_);
lean_ctor_set(v___x_298_, 0, v___x_303_);
v___x_306_ = v___x_298_;
goto v_reusejp_305_;
}
else
{
lean_object* v_reuseFailAlloc_310_; 
v_reuseFailAlloc_310_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v_reuseFailAlloc_310_, 0, v___x_303_);
lean_ctor_set(v_reuseFailAlloc_310_, 1, v___x_304_);
v___x_306_ = v_reuseFailAlloc_310_;
goto v_reusejp_305_;
}
v_reusejp_305_:
{
lean_object* v___x_307_; lean_object* v___x_308_; lean_object* v___x_309_; 
v___x_307_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v___x_307_, 0, v___x_302_);
lean_ctor_set(v___x_307_, 1, v___x_306_);
v___x_308_ = lean_box(0);
v___x_309_ = lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_node(v___x_300_, v___x_301_, v___x_307_, v___x_308_);
return v___x_309_;
}
}
}
case 12:
{
lean_object* v_a_312_; lean_object* v_a_313_; lean_object* v___x_315_; uint8_t v_isShared_316_; uint8_t v_isSharedCheck_328_; 
v_a_312_ = lean_ctor_get(v_x_178_, 0);
v_a_313_ = lean_ctor_get(v_x_178_, 1);
v_isSharedCheck_328_ = !lean_is_exclusive(v_x_178_);
if (v_isSharedCheck_328_ == 0)
{
v___x_315_ = v_x_178_;
v_isShared_316_ = v_isSharedCheck_328_;
goto v_resetjp_314_;
}
else
{
lean_inc(v_a_313_);
lean_inc(v_a_312_);
lean_dec(v_x_178_);
v___x_315_ = lean_box(0);
v_isShared_316_ = v_isSharedCheck_328_;
goto v_resetjp_314_;
}
v_resetjp_314_:
{
uint8_t v___x_317_; lean_object* v___x_318_; lean_object* v___x_319_; lean_object* v___x_320_; lean_object* v___x_321_; lean_object* v___x_323_; 
v___x_317_ = 1;
v___x_318_ = ((lean_object*)(lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encode___redArg___closed__10));
v___x_319_ = lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encode___redArg(v_a_312_);
v___x_320_ = lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encode___redArg(v_a_313_);
v___x_321_ = lean_box(0);
if (v_isShared_316_ == 0)
{
lean_ctor_set_tag(v___x_315_, 1);
lean_ctor_set(v___x_315_, 1, v___x_321_);
lean_ctor_set(v___x_315_, 0, v___x_320_);
v___x_323_ = v___x_315_;
goto v_reusejp_322_;
}
else
{
lean_object* v_reuseFailAlloc_327_; 
v_reuseFailAlloc_327_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v_reuseFailAlloc_327_, 0, v___x_320_);
lean_ctor_set(v_reuseFailAlloc_327_, 1, v___x_321_);
v___x_323_ = v_reuseFailAlloc_327_;
goto v_reusejp_322_;
}
v_reusejp_322_:
{
lean_object* v___x_324_; lean_object* v___x_325_; lean_object* v___x_326_; 
v___x_324_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v___x_324_, 0, v___x_319_);
lean_ctor_set(v___x_324_, 1, v___x_323_);
v___x_325_ = lean_box(0);
v___x_326_ = lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_node(v___x_317_, v___x_318_, v___x_324_, v___x_325_);
return v___x_326_;
}
}
}
case 13:
{
lean_object* v_a_329_; uint8_t v___x_330_; lean_object* v___x_331_; lean_object* v___x_332_; lean_object* v___x_333_; lean_object* v___x_334_; 
v_a_329_ = lean_ctor_get(v_x_178_, 0);
lean_inc(v_a_329_);
lean_dec_ref_known(v_x_178_, 1);
v___x_330_ = 1;
v___x_331_ = ((lean_object*)(lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encode___redArg___closed__11));
v___x_332_ = lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encodeList(v_a_329_);
v___x_333_ = lean_box(0);
v___x_334_ = lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_node(v___x_330_, v___x_331_, v___x_332_, v___x_333_);
return v___x_334_;
}
case 14:
{
lean_object* v_a_335_; uint8_t v___x_336_; lean_object* v___x_337_; lean_object* v___x_338_; lean_object* v___x_339_; lean_object* v___x_340_; 
v_a_335_ = lean_ctor_get(v_x_178_, 0);
lean_inc(v_a_335_);
lean_dec_ref_known(v_x_178_, 1);
v___x_336_ = 1;
v___x_337_ = ((lean_object*)(lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encode___redArg___closed__12));
v___x_338_ = lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encodeList(v_a_335_);
v___x_339_ = lean_box(0);
v___x_340_ = lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_node(v___x_336_, v___x_337_, v___x_338_, v___x_339_);
return v___x_340_;
}
case 15:
{
lean_object* v_a_341_; lean_object* v_a_342_; lean_object* v_a_343_; uint8_t v___x_344_; lean_object* v___x_345_; lean_object* v___x_346_; lean_object* v___x_347_; lean_object* v___x_348_; lean_object* v___x_349_; lean_object* v___x_350_; lean_object* v___x_351_; lean_object* v___x_352_; lean_object* v___x_353_; lean_object* v___x_354_; 
v_a_341_ = lean_ctor_get(v_x_178_, 0);
lean_inc_ref(v_a_341_);
v_a_342_ = lean_ctor_get(v_x_178_, 1);
lean_inc_ref(v_a_342_);
v_a_343_ = lean_ctor_get(v_x_178_, 2);
lean_inc_ref(v_a_343_);
lean_dec_ref_known(v_x_178_, 3);
v___x_344_ = 0;
v___x_345_ = ((lean_object*)(lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encode___redArg___closed__13));
v___x_346_ = lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encode___redArg(v_a_341_);
v___x_347_ = lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encode___redArg(v_a_342_);
v___x_348_ = lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encode___redArg(v_a_343_);
v___x_349_ = lean_box(0);
v___x_350_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v___x_350_, 0, v___x_348_);
lean_ctor_set(v___x_350_, 1, v___x_349_);
v___x_351_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v___x_351_, 0, v___x_347_);
lean_ctor_set(v___x_351_, 1, v___x_350_);
v___x_352_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v___x_352_, 0, v___x_346_);
lean_ctor_set(v___x_352_, 1, v___x_351_);
v___x_353_ = lean_box(0);
v___x_354_ = lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_node(v___x_344_, v___x_345_, v___x_352_, v___x_353_);
return v___x_354_;
}
case 16:
{
lean_object* v_a_355_; lean_object* v_a_356_; lean_object* v_a_357_; uint8_t v___x_358_; lean_object* v___x_359_; lean_object* v___x_360_; lean_object* v___x_361_; lean_object* v___x_362_; lean_object* v___x_363_; lean_object* v___x_364_; lean_object* v___x_365_; lean_object* v___x_366_; lean_object* v___x_367_; lean_object* v___x_368_; 
v_a_355_ = lean_ctor_get(v_x_178_, 0);
lean_inc_ref(v_a_355_);
v_a_356_ = lean_ctor_get(v_x_178_, 1);
lean_inc_ref(v_a_356_);
v_a_357_ = lean_ctor_get(v_x_178_, 2);
lean_inc_ref(v_a_357_);
lean_dec_ref_known(v_x_178_, 3);
v___x_358_ = 1;
v___x_359_ = ((lean_object*)(lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encode___redArg___closed__13));
v___x_360_ = lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encode___redArg(v_a_355_);
v___x_361_ = lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encode___redArg(v_a_356_);
v___x_362_ = lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encode___redArg(v_a_357_);
v___x_363_ = lean_box(0);
v___x_364_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v___x_364_, 0, v___x_362_);
lean_ctor_set(v___x_364_, 1, v___x_363_);
v___x_365_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v___x_365_, 0, v___x_361_);
lean_ctor_set(v___x_365_, 1, v___x_364_);
v___x_366_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v___x_366_, 0, v___x_360_);
lean_ctor_set(v___x_366_, 1, v___x_365_);
v___x_367_ = lean_box(0);
v___x_368_ = lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_node(v___x_358_, v___x_359_, v___x_366_, v___x_367_);
return v___x_368_;
}
default: 
{
lean_object* v_a_369_; lean_object* v_a_370_; lean_object* v___x_372_; uint8_t v_isShared_373_; uint8_t v_isSharedCheck_385_; 
v_a_369_ = lean_ctor_get(v_x_178_, 0);
v_a_370_ = lean_ctor_get(v_x_178_, 1);
v_isSharedCheck_385_ = !lean_is_exclusive(v_x_178_);
if (v_isSharedCheck_385_ == 0)
{
v___x_372_ = v_x_178_;
v_isShared_373_ = v_isSharedCheck_385_;
goto v_resetjp_371_;
}
else
{
lean_inc(v_a_370_);
lean_inc(v_a_369_);
lean_dec(v_x_178_);
v___x_372_ = lean_box(0);
v_isShared_373_ = v_isSharedCheck_385_;
goto v_resetjp_371_;
}
v_resetjp_371_:
{
uint8_t v___x_374_; lean_object* v___x_375_; lean_object* v___x_376_; lean_object* v___x_377_; lean_object* v___x_378_; lean_object* v___x_380_; 
v___x_374_ = 1;
v___x_375_ = ((lean_object*)(lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encode___redArg___closed__8));
v___x_376_ = lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encode___redArg(v_a_369_);
v___x_377_ = lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encode___redArg(v_a_370_);
v___x_378_ = lean_box(0);
if (v_isShared_373_ == 0)
{
lean_ctor_set_tag(v___x_372_, 1);
lean_ctor_set(v___x_372_, 1, v___x_378_);
lean_ctor_set(v___x_372_, 0, v___x_377_);
v___x_380_ = v___x_372_;
goto v_reusejp_379_;
}
else
{
lean_object* v_reuseFailAlloc_384_; 
v_reuseFailAlloc_384_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v_reuseFailAlloc_384_, 0, v___x_377_);
lean_ctor_set(v_reuseFailAlloc_384_, 1, v___x_378_);
v___x_380_ = v_reuseFailAlloc_384_;
goto v_reusejp_379_;
}
v_reusejp_379_:
{
lean_object* v___x_381_; lean_object* v___x_382_; lean_object* v___x_383_; 
v___x_381_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v___x_381_, 0, v___x_376_);
lean_ctor_set(v___x_381_, 1, v___x_380_);
v___x_382_ = lean_box(0);
v___x_383_ = lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_node(v___x_374_, v___x_375_, v___x_381_, v___x_382_);
return v___x_383_;
}
}
}
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encodeList(lean_object* v_x_386_){
_start:
{
if (lean_obj_tag(v_x_386_) == 0)
{
lean_object* v___x_387_; 
v___x_387_ = lean_box(0);
return v___x_387_;
}
else
{
lean_object* v_head_388_; lean_object* v_tail_389_; lean_object* v___x_391_; uint8_t v_isShared_392_; uint8_t v_isSharedCheck_398_; 
v_head_388_ = lean_ctor_get(v_x_386_, 0);
v_tail_389_ = lean_ctor_get(v_x_386_, 1);
v_isSharedCheck_398_ = !lean_is_exclusive(v_x_386_);
if (v_isSharedCheck_398_ == 0)
{
v___x_391_ = v_x_386_;
v_isShared_392_ = v_isSharedCheck_398_;
goto v_resetjp_390_;
}
else
{
lean_inc(v_tail_389_);
lean_inc(v_head_388_);
lean_dec(v_x_386_);
v___x_391_ = lean_box(0);
v_isShared_392_ = v_isSharedCheck_398_;
goto v_resetjp_390_;
}
v_resetjp_390_:
{
lean_object* v___x_393_; lean_object* v___x_394_; lean_object* v___x_396_; 
v___x_393_ = lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encode___redArg(v_head_388_);
v___x_394_ = lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encodeList(v_tail_389_);
if (v_isShared_392_ == 0)
{
lean_ctor_set(v___x_391_, 1, v___x_394_);
lean_ctor_set(v___x_391_, 0, v___x_393_);
v___x_396_ = v___x_391_;
goto v_reusejp_395_;
}
else
{
lean_object* v_reuseFailAlloc_397_; 
v_reuseFailAlloc_397_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v_reuseFailAlloc_397_, 0, v___x_393_);
lean_ctor_set(v_reuseFailAlloc_397_, 1, v___x_394_);
v___x_396_ = v_reuseFailAlloc_397_;
goto v_reusejp_395_;
}
v_reusejp_395_:
{
return v___x_396_;
}
}
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encode(uint8_t v_x_399_, lean_object* v_x_400_){
_start:
{
lean_object* v___x_401_; 
v___x_401_ = lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encode___redArg(v_x_400_);
return v___x_401_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encode___boxed(lean_object* v_x_402_, lean_object* v_x_403_){
_start:
{
uint8_t v_x_988__boxed_404_; lean_object* v_res_405_; 
v_x_988__boxed_404_ = lean_unbox(v_x_402_);
v_res_405_ = lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encode(v_x_988__boxed_404_, v_x_403_);
return v_res_405_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_declarationJson(lean_object* v_declaration_407_){
_start:
{
lean_object* v_name_408_; uint8_t v_sort_409_; lean_object* v___x_410_; lean_object* v___x_411_; lean_object* v___x_412_; lean_object* v___x_413_; lean_object* v___x_414_; lean_object* v___x_415_; lean_object* v___x_416_; lean_object* v___x_417_; lean_object* v___x_418_; lean_object* v___x_419_; lean_object* v___x_420_; 
v_name_408_ = lean_ctor_get(v_declaration_407_, 0);
v_sort_409_ = lean_ctor_get_uint8(v_declaration_407_, sizeof(void*)*1);
v___x_410_ = ((lean_object*)(lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_declarationJson___closed__0));
lean_inc_ref(v_name_408_);
v___x_411_ = lean_alloc_ctor(3, 1, 0);
lean_ctor_set(v___x_411_, 0, v_name_408_);
v___x_412_ = lean_alloc_ctor(0, 2, 0);
lean_ctor_set(v___x_412_, 0, v___x_410_);
lean_ctor_set(v___x_412_, 1, v___x_411_);
v___x_413_ = ((lean_object*)(lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_node___closed__1));
v___x_414_ = lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_sortName(v_sort_409_);
v___x_415_ = lean_alloc_ctor(3, 1, 0);
lean_ctor_set(v___x_415_, 0, v___x_414_);
v___x_416_ = lean_alloc_ctor(0, 2, 0);
lean_ctor_set(v___x_416_, 0, v___x_413_);
lean_ctor_set(v___x_416_, 1, v___x_415_);
v___x_417_ = lean_box(0);
v___x_418_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v___x_418_, 0, v___x_416_);
lean_ctor_set(v___x_418_, 1, v___x_417_);
v___x_419_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v___x_419_, 0, v___x_412_);
lean_ctor_set(v___x_419_, 1, v___x_418_);
v___x_420_ = l_Lean_Json_mkObj(v___x_419_);
lean_dec_ref_known(v___x_419_, 2);
return v___x_420_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_declarationJson___boxed(lean_object* v_declaration_421_){
_start:
{
lean_object* v_res_422_; 
v_res_422_ = lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_declarationJson(v_declaration_421_);
lean_dec_ref(v_declaration_421_);
return v_res_422_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_mapTR_loop___at___00__private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_contractName_spec__0(lean_object* v_a_424_, lean_object* v_a_425_){
_start:
{
if (lean_obj_tag(v_a_424_) == 0)
{
lean_object* v___x_426_; 
v___x_426_ = l_List_reverse___redArg(v_a_425_);
return v___x_426_;
}
else
{
lean_object* v_head_427_; lean_object* v_tail_428_; lean_object* v___x_430_; uint8_t v_isShared_431_; uint8_t v_isSharedCheck_450_; 
v_head_427_ = lean_ctor_get(v_a_424_, 0);
v_tail_428_ = lean_ctor_get(v_a_424_, 1);
v_isSharedCheck_450_ = !lean_is_exclusive(v_a_424_);
if (v_isSharedCheck_450_ == 0)
{
v___x_430_ = v_a_424_;
v_isShared_431_ = v_isSharedCheck_450_;
goto v_resetjp_429_;
}
else
{
lean_inc(v_tail_428_);
lean_inc(v_head_427_);
lean_dec(v_a_424_);
v___x_430_ = lean_box(0);
v_isShared_431_ = v_isSharedCheck_450_;
goto v_resetjp_429_;
}
v_resetjp_429_:
{
lean_object* v_id_432_; uint8_t v_sort_433_; lean_object* v___x_434_; lean_object* v___x_435_; lean_object* v___x_436_; lean_object* v___x_437_; lean_object* v___x_438_; lean_object* v___x_439_; lean_object* v___x_440_; lean_object* v___x_441_; lean_object* v___x_442_; lean_object* v___x_444_; 
v_id_432_ = lean_ctor_get(v_head_427_, 0);
lean_inc(v_id_432_);
v_sort_433_ = lean_ctor_get_uint8(v_head_427_, sizeof(void*)*1);
lean_dec(v_head_427_);
v___x_434_ = ((lean_object*)(lp_llmlangLogosBinding_List_mapTR_loop___at___00__private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_contractName_spec__0___closed__0));
v___x_435_ = l_Lean_JsonNumber_fromNat(v_id_432_);
v___x_436_ = lean_alloc_ctor(2, 1, 0);
lean_ctor_set(v___x_436_, 0, v___x_435_);
v___x_437_ = lean_alloc_ctor(0, 2, 0);
lean_ctor_set(v___x_437_, 0, v___x_434_);
lean_ctor_set(v___x_437_, 1, v___x_436_);
v___x_438_ = ((lean_object*)(lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_node___closed__1));
v___x_439_ = lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_sortName(v_sort_433_);
v___x_440_ = lean_alloc_ctor(3, 1, 0);
lean_ctor_set(v___x_440_, 0, v___x_439_);
v___x_441_ = lean_alloc_ctor(0, 2, 0);
lean_ctor_set(v___x_441_, 0, v___x_438_);
lean_ctor_set(v___x_441_, 1, v___x_440_);
v___x_442_ = lean_box(0);
if (v_isShared_431_ == 0)
{
lean_ctor_set(v___x_430_, 1, v___x_442_);
lean_ctor_set(v___x_430_, 0, v___x_441_);
v___x_444_ = v___x_430_;
goto v_reusejp_443_;
}
else
{
lean_object* v_reuseFailAlloc_449_; 
v_reuseFailAlloc_449_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v_reuseFailAlloc_449_, 0, v___x_441_);
lean_ctor_set(v_reuseFailAlloc_449_, 1, v___x_442_);
v___x_444_ = v_reuseFailAlloc_449_;
goto v_reusejp_443_;
}
v_reusejp_443_:
{
lean_object* v___x_445_; lean_object* v___x_446_; lean_object* v___x_447_; 
v___x_445_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v___x_445_, 0, v___x_437_);
lean_ctor_set(v___x_445_, 1, v___x_444_);
v___x_446_ = l_Lean_Json_mkObj(v___x_445_);
lean_dec_ref_known(v___x_445_, 2);
v___x_447_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v___x_447_, 0, v___x_446_);
lean_ctor_set(v___x_447_, 1, v_a_425_);
v_a_424_ = v_tail_428_;
v_a_425_ = v___x_447_;
goto _start;
}
}
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_contractName(uint8_t v_sort_453_, lean_object* v_contract_454_){
_start:
{
lean_object* v___x_455_; lean_object* v___x_456_; lean_object* v___x_457_; lean_object* v___x_458_; lean_object* v___x_459_; lean_object* v___x_460_; lean_object* v___x_461_; lean_object* v___x_462_; lean_object* v___x_463_; lean_object* v___x_464_; lean_object* v___x_465_; lean_object* v___x_466_; lean_object* v___x_467_; 
v___x_455_ = ((lean_object*)(lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_contractName___closed__0));
v___x_456_ = lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_sortName(v_sort_453_);
v___x_457_ = lean_alloc_ctor(3, 1, 0);
lean_ctor_set(v___x_457_, 0, v___x_456_);
v___x_458_ = lean_alloc_ctor(0, 2, 0);
lean_ctor_set(v___x_458_, 0, v___x_455_);
lean_ctor_set(v___x_458_, 1, v___x_457_);
v___x_459_ = ((lean_object*)(lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_contractName___closed__1));
v___x_460_ = lean_box(0);
v___x_461_ = lp_llmlangLogosBinding_List_mapTR_loop___at___00__private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_contractName_spec__0(v_contract_454_, v___x_460_);
v___x_462_ = l_Lean_List_toJson___at___00Lean_Option_toJson___at___00Lean_Server_instToJsonIlean_toJson_spec__1_spec__1(v___x_461_);
v___x_463_ = lean_alloc_ctor(0, 2, 0);
lean_ctor_set(v___x_463_, 0, v___x_459_);
lean_ctor_set(v___x_463_, 1, v___x_462_);
v___x_464_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v___x_464_, 0, v___x_463_);
lean_ctor_set(v___x_464_, 1, v___x_460_);
v___x_465_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v___x_465_, 0, v___x_458_);
lean_ctor_set(v___x_465_, 1, v___x_464_);
v___x_466_ = l_Lean_Json_mkObj(v___x_465_);
lean_dec_ref_known(v___x_465_, 2);
v___x_467_ = l_Lean_Json_compress(v___x_466_);
return v___x_467_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_contractName___boxed(lean_object* v_sort_468_, lean_object* v_contract_469_){
_start:
{
uint8_t v_sort_boxed_470_; lean_object* v_res_471_; 
v_sort_boxed_470_ = lean_unbox(v_sort_468_);
v_res_471_ = lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_contractName(v_sort_boxed_470_, v_contract_469_);
return v_res_471_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_mapTR_loop___at___00LLMLang_SourceQueryEnvelope_sourceTypedEnvelope_spec__0(lean_object* v_a_472_, lean_object* v_a_473_){
_start:
{
if (lean_obj_tag(v_a_472_) == 0)
{
lean_object* v___x_474_; 
v___x_474_ = l_List_reverse___redArg(v_a_473_);
return v___x_474_;
}
else
{
lean_object* v_head_475_; lean_object* v_tail_476_; lean_object* v___x_478_; uint8_t v_isShared_479_; uint8_t v_isSharedCheck_485_; 
v_head_475_ = lean_ctor_get(v_a_472_, 0);
v_tail_476_ = lean_ctor_get(v_a_472_, 1);
v_isSharedCheck_485_ = !lean_is_exclusive(v_a_472_);
if (v_isSharedCheck_485_ == 0)
{
v___x_478_ = v_a_472_;
v_isShared_479_ = v_isSharedCheck_485_;
goto v_resetjp_477_;
}
else
{
lean_inc(v_tail_476_);
lean_inc(v_head_475_);
lean_dec(v_a_472_);
v___x_478_ = lean_box(0);
v_isShared_479_ = v_isSharedCheck_485_;
goto v_resetjp_477_;
}
v_resetjp_477_:
{
lean_object* v___x_480_; lean_object* v___x_482_; 
v___x_480_ = lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_wireName(v_head_475_);
lean_dec(v_head_475_);
if (v_isShared_479_ == 0)
{
lean_ctor_set(v___x_478_, 1, v_a_473_);
lean_ctor_set(v___x_478_, 0, v___x_480_);
v___x_482_ = v___x_478_;
goto v_reusejp_481_;
}
else
{
lean_object* v_reuseFailAlloc_484_; 
v_reuseFailAlloc_484_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v_reuseFailAlloc_484_, 0, v___x_480_);
lean_ctor_set(v_reuseFailAlloc_484_, 1, v_a_473_);
v___x_482_ = v_reuseFailAlloc_484_;
goto v_reusejp_481_;
}
v_reusejp_481_:
{
v_a_472_ = v_tail_476_;
v_a_473_ = v___x_482_;
goto _start;
}
}
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_mapTR_loop___at___00LLMLang_SourceQueryEnvelope_sourceTypedEnvelope_spec__1(lean_object* v_a_486_, lean_object* v_a_487_){
_start:
{
if (lean_obj_tag(v_a_486_) == 0)
{
lean_object* v___x_488_; 
v___x_488_ = l_List_reverse___redArg(v_a_487_);
return v___x_488_;
}
else
{
lean_object* v_head_489_; lean_object* v_declaration_490_; lean_object* v_tail_491_; lean_object* v___x_493_; uint8_t v_isShared_494_; uint8_t v_isSharedCheck_509_; 
v_head_489_ = lean_ctor_get(v_a_486_, 0);
lean_inc(v_head_489_);
v_declaration_490_ = lean_ctor_get(v_head_489_, 0);
v_tail_491_ = lean_ctor_get(v_a_486_, 1);
v_isSharedCheck_509_ = !lean_is_exclusive(v_a_486_);
if (v_isSharedCheck_509_ == 0)
{
lean_object* v_unused_510_; 
v_unused_510_ = lean_ctor_get(v_a_486_, 0);
lean_dec(v_unused_510_);
v___x_493_ = v_a_486_;
v_isShared_494_ = v_isSharedCheck_509_;
goto v_resetjp_492_;
}
else
{
lean_inc(v_tail_491_);
lean_dec(v_a_486_);
v___x_493_ = lean_box(0);
v_isShared_494_ = v_isSharedCheck_509_;
goto v_resetjp_492_;
}
v_resetjp_492_:
{
uint8_t v_sort_495_; lean_object* v___x_496_; lean_object* v___x_498_; uint8_t v_isShared_499_; uint8_t v_isSharedCheck_507_; 
v_sort_495_ = lean_ctor_get_uint8(v_declaration_490_, sizeof(void*)*2 + 1);
v___x_496_ = lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_wireName(v_head_489_);
v_isSharedCheck_507_ = !lean_is_exclusive(v_head_489_);
if (v_isSharedCheck_507_ == 0)
{
lean_object* v_unused_508_; 
v_unused_508_ = lean_ctor_get(v_head_489_, 0);
lean_dec(v_unused_508_);
v___x_498_ = v_head_489_;
v_isShared_499_ = v_isSharedCheck_507_;
goto v_resetjp_497_;
}
else
{
lean_dec(v_head_489_);
v___x_498_ = lean_box(0);
v_isShared_499_ = v_isSharedCheck_507_;
goto v_resetjp_497_;
}
v_resetjp_497_:
{
lean_object* v___x_501_; 
if (v_isShared_499_ == 0)
{
lean_ctor_set(v___x_498_, 0, v___x_496_);
v___x_501_ = v___x_498_;
goto v_reusejp_500_;
}
else
{
lean_object* v_reuseFailAlloc_506_; 
v_reuseFailAlloc_506_ = lean_alloc_ctor(0, 1, 1);
lean_ctor_set(v_reuseFailAlloc_506_, 0, v___x_496_);
v___x_501_ = v_reuseFailAlloc_506_;
goto v_reusejp_500_;
}
v_reusejp_500_:
{
lean_object* v___x_503_; 
lean_ctor_set_uint8(v___x_501_, sizeof(void*)*1, v_sort_495_);
if (v_isShared_494_ == 0)
{
lean_ctor_set(v___x_493_, 1, v_a_487_);
lean_ctor_set(v___x_493_, 0, v___x_501_);
v___x_503_ = v___x_493_;
goto v_reusejp_502_;
}
else
{
lean_object* v_reuseFailAlloc_505_; 
v_reuseFailAlloc_505_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v_reuseFailAlloc_505_, 0, v___x_501_);
lean_ctor_set(v_reuseFailAlloc_505_, 1, v_a_487_);
v___x_503_ = v_reuseFailAlloc_505_;
goto v_reusejp_502_;
}
v_reusejp_502_:
{
v_a_486_ = v_tail_491_;
v_a_487_ = v___x_503_;
goto _start;
}
}
}
}
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_sourceTypedEnvelope(uint8_t v_sort_521_, lean_object* v_program_522_, lean_object* v_contract_523_, lean_object* v_scope_524_, lean_object* v_factor_525_){
_start:
{
lean_object* v___x_526_; 
lean_inc(v_factor_525_);
lean_inc_ref(v_scope_524_);
lean_inc(v_contract_523_);
v___x_526_ = lp_llmlangLogosBinding_LLMLang_ProgramRelationalQuery_compileRelationalQuery(v_sort_521_, v_program_522_, v_contract_523_, v_scope_524_, v_factor_525_);
if (lean_obj_tag(v___x_526_) == 1)
{
lean_object* v_val_527_; lean_object* v_formula_528_; 
v_val_527_ = lean_ctor_get(v___x_526_, 0);
lean_inc(v_val_527_);
lean_dec_ref_known(v___x_526_, 1);
v_formula_528_ = lean_ctor_get(v_val_527_, 1);
if (lean_obj_tag(v_formula_528_) == 13)
{
lean_object* v_selected_529_; lean_object* v_a_530_; lean_object* v_a_531_; lean_object* v_lowered_532_; lean_object* v_formula_533_; lean_object* v_bindings_534_; lean_object* v___x_535_; 
v_selected_529_ = lean_ctor_get(v_val_527_, 0);
lean_inc_ref(v_selected_529_);
v_a_530_ = lean_ctor_get(v_formula_528_, 0);
lean_inc_ref(v_a_530_);
v_a_531_ = lean_ctor_get(v_formula_528_, 1);
lean_inc_ref(v_a_531_);
v_lowered_532_ = lp_llmlangLogosBinding_LLMLang_ProgramRelationalQuery_RelationalQuery_lower(v_scope_524_, v_factor_525_, v_val_527_);
v_formula_533_ = lean_ctor_get(v_lowered_532_, 0);
lean_inc_ref(v_formula_533_);
v_bindings_534_ = lean_ctor_get(v_lowered_532_, 1);
lean_inc_n(v_bindings_534_, 2);
lean_dec_ref(v_lowered_532_);
v___x_535_ = lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_requireCoverage___redArg(v_bindings_534_, v_formula_533_);
lean_dec_ref(v_formula_533_);
if (lean_obj_tag(v___x_535_) == 0)
{
lean_object* v_a_536_; lean_object* v___x_538_; uint8_t v_isShared_539_; uint8_t v_isSharedCheck_543_; 
lean_dec(v_bindings_534_);
lean_dec_ref(v_a_531_);
lean_dec_ref(v_a_530_);
lean_dec_ref(v_selected_529_);
lean_dec(v_factor_525_);
lean_dec(v_contract_523_);
v_a_536_ = lean_ctor_get(v___x_535_, 0);
v_isSharedCheck_543_ = !lean_is_exclusive(v___x_535_);
if (v_isSharedCheck_543_ == 0)
{
v___x_538_ = v___x_535_;
v_isShared_539_ = v_isSharedCheck_543_;
goto v_resetjp_537_;
}
else
{
lean_inc(v_a_536_);
lean_dec(v___x_535_);
v___x_538_ = lean_box(0);
v_isShared_539_ = v_isSharedCheck_543_;
goto v_resetjp_537_;
}
v_resetjp_537_:
{
lean_object* v___x_541_; 
if (v_isShared_539_ == 0)
{
v___x_541_ = v___x_538_;
goto v_reusejp_540_;
}
else
{
lean_object* v_reuseFailAlloc_542_; 
v_reuseFailAlloc_542_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v_reuseFailAlloc_542_, 0, v_a_536_);
v___x_541_ = v_reuseFailAlloc_542_;
goto v_reusejp_540_;
}
v_reusejp_540_:
{
return v___x_541_;
}
}
}
else
{
lean_object* v___x_545_; uint8_t v_isShared_546_; uint8_t v_isSharedCheck_572_; 
v_isSharedCheck_572_ = !lean_is_exclusive(v___x_535_);
if (v_isSharedCheck_572_ == 0)
{
lean_object* v_unused_573_; 
v_unused_573_ = lean_ctor_get(v___x_535_, 0);
lean_dec(v_unused_573_);
v___x_545_ = v___x_535_;
v_isShared_546_ = v_isSharedCheck_572_;
goto v_resetjp_544_;
}
else
{
lean_dec(v___x_535_);
v___x_545_ = lean_box(0);
v_isShared_546_ = v_isSharedCheck_572_;
goto v_resetjp_544_;
}
v_resetjp_544_:
{
lean_object* v___x_547_; lean_object* v___x_548_; lean_object* v___x_549_; uint8_t v___x_550_; 
v___x_547_ = lean_box(0);
lean_inc(v_bindings_534_);
v___x_548_ = lp_llmlangLogosBinding_List_mapTR_loop___at___00LLMLang_SourceQueryEnvelope_sourceTypedEnvelope_spec__0(v_bindings_534_, v___x_547_);
v___x_549_ = lean_alloc_closure((void*)(l_instDecidableEqString___boxed), 2, 0);
v___x_550_ = l_List_nodupDecidable___redArg(v___x_549_, v___x_548_);
if (v___x_550_ == 0)
{
lean_object* v___x_551_; 
lean_del_object(v___x_545_);
lean_dec(v_bindings_534_);
lean_dec_ref(v_a_531_);
lean_dec_ref(v_a_530_);
lean_dec_ref(v_selected_529_);
lean_dec(v_factor_525_);
lean_dec(v_contract_523_);
v___x_551_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_sourceTypedEnvelope___closed__1));
return v___x_551_;
}
else
{
uint8_t v___x_552_; lean_object* v___x_553_; lean_object* v___x_554_; lean_object* v___x_555_; uint8_t v___x_556_; lean_object* v___x_557_; lean_object* v___x_558_; uint8_t v___x_559_; lean_object* v___x_560_; lean_object* v___x_561_; lean_object* v___x_562_; lean_object* v___x_563_; lean_object* v___x_564_; lean_object* v___x_565_; lean_object* v___x_566_; lean_object* v___x_567_; lean_object* v___x_568_; lean_object* v___x_570_; 
v___x_552_ = 1;
v___x_553_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_sourceTypedEnvelope___closed__2));
lean_inc(v_factor_525_);
v___x_554_ = l_Nat_reprFast(v_factor_525_);
v___x_555_ = lean_string_append(v___x_553_, v___x_554_);
lean_dec_ref(v___x_554_);
v___x_556_ = 0;
lean_inc_ref(v_selected_529_);
v___x_557_ = lp_llmlangLogosBinding_LLMLang_CanonicalQuerySymbols_bindingOnSide(v_selected_529_, v_factor_525_, v___x_556_);
v___x_558_ = lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_wireName(v___x_557_);
lean_dec_ref(v___x_557_);
v___x_559_ = 1;
v___x_560_ = lp_llmlangLogosBinding_LLMLang_CanonicalQuerySymbols_bindingOnSide(v_selected_529_, v_factor_525_, v___x_559_);
lean_dec(v_factor_525_);
v___x_561_ = lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_wireName(v___x_560_);
lean_dec_ref(v___x_560_);
lean_inc_n(v_bindings_534_, 2);
v___x_562_ = lp_llmlangLogosBinding_List_mapTR_loop___at___00LLMLang_SourceQueryEnvelope_sourceTypedEnvelope_spec__1(v_bindings_534_, v___x_547_);
v___x_563_ = lp_llmlangLogosBinding_LLMLang_LogosQueryAdapter_toLogosQueryTerm(v___x_552_, v_a_530_);
v___x_564_ = lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_wireTerm___redArg(v_bindings_534_, v___x_563_);
v___x_565_ = lp_llmlangLogosBinding_LLMLang_LogosQueryAdapter_toLogosQueryTerm(v___x_552_, v_a_531_);
v___x_566_ = lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_wireTerm___redArg(v_bindings_534_, v___x_565_);
v___x_567_ = lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_contractName(v_sort_521_, v_contract_523_);
v___x_568_ = lean_alloc_ctor(0, 7, 0);
lean_ctor_set(v___x_568_, 0, v___x_555_);
lean_ctor_set(v___x_568_, 1, v___x_558_);
lean_ctor_set(v___x_568_, 2, v___x_561_);
lean_ctor_set(v___x_568_, 3, v___x_562_);
lean_ctor_set(v___x_568_, 4, v___x_564_);
lean_ctor_set(v___x_568_, 5, v___x_566_);
lean_ctor_set(v___x_568_, 6, v___x_567_);
if (v_isShared_546_ == 0)
{
lean_ctor_set(v___x_545_, 0, v___x_568_);
v___x_570_ = v___x_545_;
goto v_reusejp_569_;
}
else
{
lean_object* v_reuseFailAlloc_571_; 
v_reuseFailAlloc_571_ = lean_alloc_ctor(1, 1, 0);
lean_ctor_set(v_reuseFailAlloc_571_, 0, v___x_568_);
v___x_570_ = v_reuseFailAlloc_571_;
goto v_reusejp_569_;
}
v_reusejp_569_:
{
return v___x_570_;
}
}
}
}
}
else
{
lean_object* v___x_574_; 
lean_dec(v_val_527_);
lean_dec(v_factor_525_);
lean_dec_ref(v_scope_524_);
lean_dec(v_contract_523_);
v___x_574_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_sourceTypedEnvelope___closed__4));
return v___x_574_;
}
}
else
{
lean_object* v___x_575_; 
lean_dec(v___x_526_);
lean_dec(v_factor_525_);
lean_dec_ref(v_scope_524_);
lean_dec(v_contract_523_);
v___x_575_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_sourceTypedEnvelope___closed__6));
return v___x_575_;
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_sourceTypedEnvelope___boxed(lean_object* v_sort_576_, lean_object* v_program_577_, lean_object* v_contract_578_, lean_object* v_scope_579_, lean_object* v_factor_580_){
_start:
{
uint8_t v_sort_boxed_581_; lean_object* v_res_582_; 
v_sort_boxed_581_ = lean_unbox(v_sort_576_);
v_res_582_ = lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_sourceTypedEnvelope(v_sort_boxed_581_, v_program_577_, v_contract_578_, v_scope_579_, v_factor_580_);
return v_res_582_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_sourceTypedEnvelope_match__4_splitter___redArg(lean_object* v_x_583_, lean_object* v_h__1_584_, lean_object* v_h__2_585_){
_start:
{
if (lean_obj_tag(v_x_583_) == 1)
{
lean_object* v_val_586_; lean_object* v___x_587_; 
lean_dec(v_h__2_585_);
v_val_586_ = lean_ctor_get(v_x_583_, 0);
lean_inc(v_val_586_);
lean_dec_ref_known(v_x_583_, 1);
v___x_587_ = lean_apply_1(v_h__1_584_, v_val_586_);
return v___x_587_;
}
else
{
lean_object* v___x_588_; 
lean_dec(v_h__1_584_);
v___x_588_ = lean_apply_2(v_h__2_585_, v_x_583_, lean_box(0));
return v___x_588_;
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_sourceTypedEnvelope_match__4_splitter(lean_object* v_scope_589_, lean_object* v_factor_590_, lean_object* v_motive_591_, lean_object* v_x_592_, lean_object* v_h__1_593_, lean_object* v_h__2_594_){
_start:
{
if (lean_obj_tag(v_x_592_) == 1)
{
lean_object* v_val_595_; lean_object* v___x_596_; 
lean_dec(v_h__2_594_);
v_val_595_ = lean_ctor_get(v_x_592_, 0);
lean_inc(v_val_595_);
lean_dec_ref_known(v_x_592_, 1);
v___x_596_ = lean_apply_1(v_h__1_593_, v_val_595_);
return v___x_596_;
}
else
{
lean_object* v___x_597_; 
lean_dec(v_h__1_593_);
v___x_597_ = lean_apply_2(v_h__2_594_, v_x_592_, lean_box(0));
return v___x_597_;
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_sourceTypedEnvelope_match__4_splitter___boxed(lean_object* v_scope_598_, lean_object* v_factor_599_, lean_object* v_motive_600_, lean_object* v_x_601_, lean_object* v_h__1_602_, lean_object* v_h__2_603_){
_start:
{
lean_object* v_res_604_; 
v_res_604_ = lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_sourceTypedEnvelope_match__4_splitter(v_scope_598_, v_factor_599_, v_motive_600_, v_x_601_, v_h__1_602_, v_h__2_603_);
lean_dec(v_factor_599_);
lean_dec_ref(v_scope_598_);
return v_res_604_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_sourceTypedEnvelope_match__1_splitter___redArg(lean_object* v_x_605_, lean_object* v_h__1_606_, lean_object* v_h__2_607_){
_start:
{
if (lean_obj_tag(v_x_605_) == 13)
{
lean_object* v_a_608_; lean_object* v_a_609_; lean_object* v___x_610_; 
lean_dec(v_h__2_607_);
v_a_608_ = lean_ctor_get(v_x_605_, 0);
lean_inc_ref(v_a_608_);
v_a_609_ = lean_ctor_get(v_x_605_, 1);
lean_inc_ref(v_a_609_);
lean_dec_ref_known(v_x_605_, 2);
v___x_610_ = lean_apply_2(v_h__1_606_, v_a_608_, v_a_609_);
return v___x_610_;
}
else
{
lean_object* v___x_611_; 
lean_dec(v_h__1_606_);
v___x_611_ = lean_apply_2(v_h__2_607_, v_x_605_, lean_box(0));
return v___x_611_;
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_sourceTypedEnvelope_match__1_splitter(lean_object* v_motive_612_, lean_object* v_x_613_, lean_object* v_h__1_614_, lean_object* v_h__2_615_){
_start:
{
if (lean_obj_tag(v_x_613_) == 13)
{
lean_object* v_a_616_; lean_object* v_a_617_; lean_object* v___x_618_; 
lean_dec(v_h__2_615_);
v_a_616_ = lean_ctor_get(v_x_613_, 0);
lean_inc_ref(v_a_616_);
v_a_617_ = lean_ctor_get(v_x_613_, 1);
lean_inc_ref(v_a_617_);
lean_dec_ref_known(v_x_613_, 2);
v___x_618_ = lean_apply_2(v_h__1_614_, v_a_616_, v_a_617_);
return v___x_618_;
}
else
{
lean_object* v___x_619_; 
lean_dec(v_h__1_614_);
v___x_619_ = lean_apply_2(v_h__2_615_, v_x_613_, lean_box(0));
return v___x_619_;
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_List_mapTR_loop___at___00__private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encodeEnvelope_spec__0(lean_object* v_a_620_, lean_object* v_a_621_){
_start:
{
if (lean_obj_tag(v_a_620_) == 0)
{
lean_object* v___x_622_; 
v___x_622_ = l_List_reverse___redArg(v_a_621_);
return v___x_622_;
}
else
{
lean_object* v_head_623_; lean_object* v_tail_624_; lean_object* v___x_626_; uint8_t v_isShared_627_; uint8_t v_isSharedCheck_633_; 
v_head_623_ = lean_ctor_get(v_a_620_, 0);
v_tail_624_ = lean_ctor_get(v_a_620_, 1);
v_isSharedCheck_633_ = !lean_is_exclusive(v_a_620_);
if (v_isSharedCheck_633_ == 0)
{
v___x_626_ = v_a_620_;
v_isShared_627_ = v_isSharedCheck_633_;
goto v_resetjp_625_;
}
else
{
lean_inc(v_tail_624_);
lean_inc(v_head_623_);
lean_dec(v_a_620_);
v___x_626_ = lean_box(0);
v_isShared_627_ = v_isSharedCheck_633_;
goto v_resetjp_625_;
}
v_resetjp_625_:
{
lean_object* v___x_628_; lean_object* v___x_630_; 
v___x_628_ = lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_declarationJson(v_head_623_);
lean_dec(v_head_623_);
if (v_isShared_627_ == 0)
{
lean_ctor_set(v___x_626_, 1, v_a_621_);
lean_ctor_set(v___x_626_, 0, v___x_628_);
v___x_630_ = v___x_626_;
goto v_reusejp_629_;
}
else
{
lean_object* v_reuseFailAlloc_632_; 
v_reuseFailAlloc_632_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v_reuseFailAlloc_632_, 0, v___x_628_);
lean_ctor_set(v_reuseFailAlloc_632_, 1, v_a_621_);
v___x_630_ = v_reuseFailAlloc_632_;
goto v_reusejp_629_;
}
v_reusejp_629_:
{
v_a_620_ = v_tail_624_;
v_a_621_ = v___x_630_;
goto _start;
}
}
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encodeEnvelope(lean_object* v_query_648_){
_start:
{
lean_object* v_factor_649_; lean_object* v_factorLeft_650_; lean_object* v_factorRight_651_; lean_object* v_declarations_652_; lean_object* v_factorDifference_653_; lean_object* v_observationsDiffer_654_; lean_object* v_observationContract_655_; lean_object* v___x_656_; lean_object* v___x_657_; lean_object* v___x_658_; lean_object* v___x_659_; lean_object* v___x_660_; lean_object* v___x_661_; lean_object* v___x_662_; lean_object* v___x_663_; lean_object* v___x_664_; lean_object* v___x_665_; lean_object* v___x_666_; lean_object* v___x_667_; lean_object* v___x_668_; lean_object* v___x_669_; lean_object* v___x_670_; lean_object* v___x_671_; lean_object* v___x_672_; lean_object* v___x_673_; lean_object* v___x_674_; lean_object* v___x_675_; lean_object* v___x_676_; lean_object* v___x_677_; lean_object* v___x_678_; lean_object* v___x_679_; lean_object* v___x_680_; lean_object* v___x_681_; lean_object* v___x_682_; lean_object* v___x_683_; lean_object* v___x_684_; lean_object* v___x_685_; lean_object* v___x_686_; lean_object* v___x_687_; lean_object* v___x_688_; lean_object* v___x_689_; 
v_factor_649_ = lean_ctor_get(v_query_648_, 0);
lean_inc_ref(v_factor_649_);
v_factorLeft_650_ = lean_ctor_get(v_query_648_, 1);
lean_inc_ref(v_factorLeft_650_);
v_factorRight_651_ = lean_ctor_get(v_query_648_, 2);
lean_inc_ref(v_factorRight_651_);
v_declarations_652_ = lean_ctor_get(v_query_648_, 3);
lean_inc(v_declarations_652_);
v_factorDifference_653_ = lean_ctor_get(v_query_648_, 4);
lean_inc_ref(v_factorDifference_653_);
v_observationsDiffer_654_ = lean_ctor_get(v_query_648_, 5);
lean_inc_ref(v_observationsDiffer_654_);
v_observationContract_655_ = lean_ctor_get(v_query_648_, 6);
lean_inc_ref(v_observationContract_655_);
lean_dec_ref(v_query_648_);
v___x_656_ = ((lean_object*)(lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encodeEnvelope___closed__3));
v___x_657_ = ((lean_object*)(lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encodeEnvelope___closed__4));
v___x_658_ = lean_alloc_ctor(3, 1, 0);
lean_ctor_set(v___x_658_, 0, v_factor_649_);
v___x_659_ = lean_alloc_ctor(0, 2, 0);
lean_ctor_set(v___x_659_, 0, v___x_657_);
lean_ctor_set(v___x_659_, 1, v___x_658_);
v___x_660_ = ((lean_object*)(lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encodeEnvelope___closed__5));
v___x_661_ = lean_alloc_ctor(3, 1, 0);
lean_ctor_set(v___x_661_, 0, v_factorLeft_650_);
v___x_662_ = lean_alloc_ctor(0, 2, 0);
lean_ctor_set(v___x_662_, 0, v___x_660_);
lean_ctor_set(v___x_662_, 1, v___x_661_);
v___x_663_ = ((lean_object*)(lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encodeEnvelope___closed__6));
v___x_664_ = lean_alloc_ctor(3, 1, 0);
lean_ctor_set(v___x_664_, 0, v_factorRight_651_);
v___x_665_ = lean_alloc_ctor(0, 2, 0);
lean_ctor_set(v___x_665_, 0, v___x_663_);
lean_ctor_set(v___x_665_, 1, v___x_664_);
v___x_666_ = ((lean_object*)(lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encodeEnvelope___closed__7));
v___x_667_ = lean_box(0);
v___x_668_ = lp_llmlangLogosBinding_List_mapTR_loop___at___00__private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encodeEnvelope_spec__0(v_declarations_652_, v___x_667_);
v___x_669_ = l_Lean_List_toJson___at___00Lean_Option_toJson___at___00Lean_Server_instToJsonIlean_toJson_spec__1_spec__1(v___x_668_);
v___x_670_ = lean_alloc_ctor(0, 2, 0);
lean_ctor_set(v___x_670_, 0, v___x_666_);
lean_ctor_set(v___x_670_, 1, v___x_669_);
v___x_671_ = ((lean_object*)(lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encodeEnvelope___closed__8));
v___x_672_ = lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encode___redArg(v_factorDifference_653_);
v___x_673_ = lean_alloc_ctor(0, 2, 0);
lean_ctor_set(v___x_673_, 0, v___x_671_);
lean_ctor_set(v___x_673_, 1, v___x_672_);
v___x_674_ = ((lean_object*)(lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encodeEnvelope___closed__9));
v___x_675_ = lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encode___redArg(v_observationsDiffer_654_);
v___x_676_ = lean_alloc_ctor(0, 2, 0);
lean_ctor_set(v___x_676_, 0, v___x_674_);
lean_ctor_set(v___x_676_, 1, v___x_675_);
v___x_677_ = ((lean_object*)(lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encodeEnvelope___closed__10));
v___x_678_ = lean_alloc_ctor(3, 1, 0);
lean_ctor_set(v___x_678_, 0, v_observationContract_655_);
v___x_679_ = lean_alloc_ctor(0, 2, 0);
lean_ctor_set(v___x_679_, 0, v___x_677_);
lean_ctor_set(v___x_679_, 1, v___x_678_);
v___x_680_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v___x_680_, 0, v___x_679_);
lean_ctor_set(v___x_680_, 1, v___x_667_);
v___x_681_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v___x_681_, 0, v___x_676_);
lean_ctor_set(v___x_681_, 1, v___x_680_);
v___x_682_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v___x_682_, 0, v___x_673_);
lean_ctor_set(v___x_682_, 1, v___x_681_);
v___x_683_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v___x_683_, 0, v___x_670_);
lean_ctor_set(v___x_683_, 1, v___x_682_);
v___x_684_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v___x_684_, 0, v___x_665_);
lean_ctor_set(v___x_684_, 1, v___x_683_);
v___x_685_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v___x_685_, 0, v___x_662_);
lean_ctor_set(v___x_685_, 1, v___x_684_);
v___x_686_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v___x_686_, 0, v___x_659_);
lean_ctor_set(v___x_686_, 1, v___x_685_);
v___x_687_ = lean_alloc_ctor(1, 2, 0);
lean_ctor_set(v___x_687_, 0, v___x_656_);
lean_ctor_set(v___x_687_, 1, v___x_686_);
v___x_688_ = l_Lean_Json_mkObj(v___x_687_);
lean_dec_ref_known(v___x_687_, 2);
v___x_689_ = l_Lean_Json_compress(v___x_688_);
return v___x_689_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_sourceEnvelope(uint8_t v_sort_690_, lean_object* v_program_691_, lean_object* v_contract_692_, lean_object* v_scope_693_, lean_object* v_factor_694_){
_start:
{
lean_object* v___x_695_; 
v___x_695_ = lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_sourceTypedEnvelope(v_sort_690_, v_program_691_, v_contract_692_, v_scope_693_, v_factor_694_);
if (lean_obj_tag(v___x_695_) == 0)
{
lean_object* v_a_696_; lean_object* v___x_698_; uint8_t v_isShared_699_; uint8_t v_isSharedCheck_703_; 
v_a_696_ = lean_ctor_get(v___x_695_, 0);
v_isSharedCheck_703_ = !lean_is_exclusive(v___x_695_);
if (v_isSharedCheck_703_ == 0)
{
v___x_698_ = v___x_695_;
v_isShared_699_ = v_isSharedCheck_703_;
goto v_resetjp_697_;
}
else
{
lean_inc(v_a_696_);
lean_dec(v___x_695_);
v___x_698_ = lean_box(0);
v_isShared_699_ = v_isSharedCheck_703_;
goto v_resetjp_697_;
}
v_resetjp_697_:
{
lean_object* v___x_701_; 
if (v_isShared_699_ == 0)
{
v___x_701_ = v___x_698_;
goto v_reusejp_700_;
}
else
{
lean_object* v_reuseFailAlloc_702_; 
v_reuseFailAlloc_702_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v_reuseFailAlloc_702_, 0, v_a_696_);
v___x_701_ = v_reuseFailAlloc_702_;
goto v_reusejp_700_;
}
v_reusejp_700_:
{
return v___x_701_;
}
}
}
else
{
lean_object* v_a_704_; lean_object* v___x_706_; uint8_t v_isShared_707_; uint8_t v_isSharedCheck_712_; 
v_a_704_ = lean_ctor_get(v___x_695_, 0);
v_isSharedCheck_712_ = !lean_is_exclusive(v___x_695_);
if (v_isSharedCheck_712_ == 0)
{
v___x_706_ = v___x_695_;
v_isShared_707_ = v_isSharedCheck_712_;
goto v_resetjp_705_;
}
else
{
lean_inc(v_a_704_);
lean_dec(v___x_695_);
v___x_706_ = lean_box(0);
v_isShared_707_ = v_isSharedCheck_712_;
goto v_resetjp_705_;
}
v_resetjp_705_:
{
lean_object* v___x_708_; lean_object* v___x_710_; 
v___x_708_ = lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encodeEnvelope(v_a_704_);
if (v_isShared_707_ == 0)
{
lean_ctor_set(v___x_706_, 0, v___x_708_);
v___x_710_ = v___x_706_;
goto v_reusejp_709_;
}
else
{
lean_object* v_reuseFailAlloc_711_; 
v_reuseFailAlloc_711_ = lean_alloc_ctor(1, 1, 0);
lean_ctor_set(v_reuseFailAlloc_711_, 0, v___x_708_);
v___x_710_ = v_reuseFailAlloc_711_;
goto v_reusejp_709_;
}
v_reusejp_709_:
{
return v___x_710_;
}
}
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_sourceEnvelope___boxed(lean_object* v_sort_713_, lean_object* v_program_714_, lean_object* v_contract_715_, lean_object* v_scope_716_, lean_object* v_factor_717_){
_start:
{
uint8_t v_sort_boxed_718_; lean_object* v_res_719_; 
v_sort_boxed_718_ = lean_unbox(v_sort_713_);
v_res_719_ = lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_sourceEnvelope(v_sort_boxed_718_, v_program_714_, v_contract_715_, v_scope_716_, v_factor_717_);
return v_res_719_;
}
}
LEAN_EXPORT uint8_t lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_compareTypedEnvelopes___lam__0(lean_object* v_a_720_, lean_object* v_b_721_){
_start:
{
lean_object* v___x_722_; uint8_t v___x_723_; 
v___x_722_ = lean_alloc_closure((void*)(lp_llmlangLogosBinding_LLMLang_LogosBinding_instDecidableEqWireDeclaration___boxed), 2, 0);
v___x_723_ = l_instDecidableEqList___redArg(v___x_722_, v_a_720_, v_b_721_);
return v___x_723_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_compareTypedEnvelopes___lam__0___boxed(lean_object* v_a_724_, lean_object* v_b_725_){
_start:
{
uint8_t v_res_726_; lean_object* v_r_727_; 
v_res_726_ = lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_compareTypedEnvelopes___lam__0(v_a_724_, v_b_725_);
v_r_727_ = lean_box(v_res_726_);
return v_r_727_;
}
}
LEAN_EXPORT uint8_t lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_compareTypedEnvelopes___lam__1(lean_object* v___f_728_, lean_object* v___x_729_, lean_object* v_a_730_, lean_object* v_b_731_){
_start:
{
uint8_t v___x_732_; 
v___x_732_ = l_instDecidableEqProd___redArg(v___f_728_, v___x_729_, v_a_730_, v_b_731_);
return v___x_732_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_compareTypedEnvelopes___lam__1___boxed(lean_object* v___f_733_, lean_object* v___x_734_, lean_object* v_a_735_, lean_object* v_b_736_){
_start:
{
uint8_t v_res_737_; lean_object* v_r_738_; 
v_res_737_ = lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_compareTypedEnvelopes___lam__1(v___f_733_, v___x_734_, v_a_735_, v_b_736_);
v_r_738_ = lean_box(v_res_737_);
return v_r_738_;
}
}
LEAN_EXPORT uint8_t lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_compareTypedEnvelopes___lam__2(lean_object* v___x_739_, lean_object* v___f_740_, lean_object* v_a_741_, lean_object* v_b_742_){
_start:
{
uint8_t v___x_743_; 
v___x_743_ = l_instDecidableEqProd___redArg(v___x_739_, v___f_740_, v_a_741_, v_b_742_);
return v___x_743_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_compareTypedEnvelopes___lam__2___boxed(lean_object* v___x_744_, lean_object* v___f_745_, lean_object* v_a_746_, lean_object* v_b_747_){
_start:
{
uint8_t v_res_748_; lean_object* v_r_749_; 
v_res_748_ = lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_compareTypedEnvelopes___lam__2(v___x_744_, v___f_745_, v_a_746_, v_b_747_);
v_r_749_ = lean_box(v_res_748_);
return v_r_749_;
}
}
LEAN_EXPORT uint8_t lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_compareTypedEnvelopes___lam__3(lean_object* v___x_750_, lean_object* v___f_751_, lean_object* v_a_752_, lean_object* v_b_753_){
_start:
{
uint8_t v___x_754_; 
v___x_754_ = l_instDecidableEqProd___redArg(v___x_750_, v___f_751_, v_a_752_, v_b_753_);
return v___x_754_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_compareTypedEnvelopes___lam__3___boxed(lean_object* v___x_755_, lean_object* v___f_756_, lean_object* v_a_757_, lean_object* v_b_758_){
_start:
{
uint8_t v_res_759_; lean_object* v_r_760_; 
v_res_759_ = lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_compareTypedEnvelopes___lam__3(v___x_755_, v___f_756_, v_a_757_, v_b_758_);
v_r_760_ = lean_box(v_res_759_);
return v_r_760_;
}
}
static lean_object* _init_lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_compareTypedEnvelopes___closed__1(void){
_start:
{
lean_object* v___x_762_; lean_object* v___f_763_; lean_object* v___f_764_; 
v___x_762_ = lean_alloc_closure((void*)(l_instDecidableEqString___boxed), 2, 0);
v___f_763_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_compareTypedEnvelopes___closed__0));
v___f_764_ = lean_alloc_closure((void*)(lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_compareTypedEnvelopes___lam__1___boxed), 4, 2);
lean_closure_set(v___f_764_, 0, v___f_763_);
lean_closure_set(v___f_764_, 1, v___x_762_);
return v___f_764_;
}
}
static lean_object* _init_lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_compareTypedEnvelopes___closed__2(void){
_start:
{
lean_object* v___f_765_; lean_object* v___x_766_; lean_object* v___f_767_; 
v___f_765_ = lean_obj_once(&lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_compareTypedEnvelopes___closed__1, &lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_compareTypedEnvelopes___closed__1_once, _init_lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_compareTypedEnvelopes___closed__1);
v___x_766_ = lean_alloc_closure((void*)(l_instDecidableEqString___boxed), 2, 0);
v___f_767_ = lean_alloc_closure((void*)(lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_compareTypedEnvelopes___lam__2___boxed), 4, 2);
lean_closure_set(v___f_767_, 0, v___x_766_);
lean_closure_set(v___f_767_, 1, v___f_765_);
return v___f_767_;
}
}
static lean_object* _init_lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_compareTypedEnvelopes___closed__3(void){
_start:
{
lean_object* v___f_768_; lean_object* v___x_769_; lean_object* v___f_770_; 
v___f_768_ = lean_obj_once(&lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_compareTypedEnvelopes___closed__2, &lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_compareTypedEnvelopes___closed__2_once, _init_lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_compareTypedEnvelopes___closed__2);
v___x_769_ = lean_alloc_closure((void*)(l_instDecidableEqString___boxed), 2, 0);
v___f_770_ = lean_alloc_closure((void*)(lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_compareTypedEnvelopes___lam__3___boxed), 4, 2);
lean_closure_set(v___f_770_, 0, v___x_769_);
lean_closure_set(v___f_770_, 1, v___f_768_);
return v___f_770_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_compareTypedEnvelopes(lean_object* v_x_772_, lean_object* v_x_773_){
_start:
{
lean_object* v_factor_774_; lean_object* v_factorLeft_775_; lean_object* v_factorRight_776_; lean_object* v_declarations_777_; lean_object* v_factorDifference_778_; lean_object* v_observationsDiffer_779_; lean_object* v_observationContract_780_; lean_object* v_factor_781_; lean_object* v_factorLeft_782_; lean_object* v_factorRight_783_; lean_object* v_declarations_784_; lean_object* v_factorDifference_785_; lean_object* v_observationsDiffer_786_; lean_object* v_observationContract_787_; lean_object* v___x_788_; lean_object* v___f_789_; lean_object* v___x_790_; lean_object* v___x_791_; lean_object* v___x_792_; lean_object* v___x_793_; lean_object* v___x_794_; lean_object* v___x_795_; lean_object* v___x_796_; lean_object* v___x_797_; uint8_t v___x_798_; 
v_factor_774_ = lean_ctor_get(v_x_772_, 0);
v_factorLeft_775_ = lean_ctor_get(v_x_772_, 1);
v_factorRight_776_ = lean_ctor_get(v_x_772_, 2);
v_declarations_777_ = lean_ctor_get(v_x_772_, 3);
v_factorDifference_778_ = lean_ctor_get(v_x_772_, 4);
v_observationsDiffer_779_ = lean_ctor_get(v_x_772_, 5);
v_observationContract_780_ = lean_ctor_get(v_x_772_, 6);
v_factor_781_ = lean_ctor_get(v_x_773_, 0);
v_factorLeft_782_ = lean_ctor_get(v_x_773_, 1);
v_factorRight_783_ = lean_ctor_get(v_x_773_, 2);
v_declarations_784_ = lean_ctor_get(v_x_773_, 3);
v_factorDifference_785_ = lean_ctor_get(v_x_773_, 4);
v_observationsDiffer_786_ = lean_ctor_get(v_x_773_, 5);
v_observationContract_787_ = lean_ctor_get(v_x_773_, 6);
v___x_788_ = lean_alloc_closure((void*)(l_instDecidableEqString___boxed), 2, 0);
v___f_789_ = lean_obj_once(&lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_compareTypedEnvelopes___closed__3, &lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_compareTypedEnvelopes___closed__3_once, _init_lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_compareTypedEnvelopes___closed__3);
lean_inc_ref(v_observationContract_780_);
lean_inc(v_declarations_777_);
v___x_790_ = lean_alloc_ctor(0, 2, 0);
lean_ctor_set(v___x_790_, 0, v_declarations_777_);
lean_ctor_set(v___x_790_, 1, v_observationContract_780_);
lean_inc_ref(v_factorRight_776_);
v___x_791_ = lean_alloc_ctor(0, 2, 0);
lean_ctor_set(v___x_791_, 0, v_factorRight_776_);
lean_ctor_set(v___x_791_, 1, v___x_790_);
lean_inc_ref(v_factorLeft_775_);
v___x_792_ = lean_alloc_ctor(0, 2, 0);
lean_ctor_set(v___x_792_, 0, v_factorLeft_775_);
lean_ctor_set(v___x_792_, 1, v___x_791_);
lean_inc_ref(v_factor_774_);
v___x_793_ = lean_alloc_ctor(0, 2, 0);
lean_ctor_set(v___x_793_, 0, v_factor_774_);
lean_ctor_set(v___x_793_, 1, v___x_792_);
lean_inc_ref(v_observationContract_787_);
lean_inc(v_declarations_784_);
v___x_794_ = lean_alloc_ctor(0, 2, 0);
lean_ctor_set(v___x_794_, 0, v_declarations_784_);
lean_ctor_set(v___x_794_, 1, v_observationContract_787_);
lean_inc_ref(v_factorRight_783_);
v___x_795_ = lean_alloc_ctor(0, 2, 0);
lean_ctor_set(v___x_795_, 0, v_factorRight_783_);
lean_ctor_set(v___x_795_, 1, v___x_794_);
lean_inc_ref(v_factorLeft_782_);
v___x_796_ = lean_alloc_ctor(0, 2, 0);
lean_ctor_set(v___x_796_, 0, v_factorLeft_782_);
lean_ctor_set(v___x_796_, 1, v___x_795_);
lean_inc_ref(v_factor_781_);
v___x_797_ = lean_alloc_ctor(0, 2, 0);
lean_ctor_set(v___x_797_, 0, v_factor_781_);
lean_ctor_set(v___x_797_, 1, v___x_796_);
v___x_798_ = l_instDecidableEqProd___redArg(v___x_788_, v___f_789_, v___x_793_, v___x_797_);
if (v___x_798_ == 0)
{
lean_object* v___x_799_; 
v___x_799_ = lean_box(0);
return v___x_799_;
}
else
{
lean_object* v___x_800_; 
v___x_800_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_exactEq___redArg(v_factorDifference_778_, v_factorDifference_785_);
if (lean_obj_tag(v___x_800_) == 0)
{
return v___x_800_;
}
else
{
lean_object* v___x_801_; 
lean_dec_ref_known(v___x_800_, 1);
v___x_801_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_QueryTerm_exactEq___redArg(v_observationsDiffer_779_, v_observationsDiffer_786_);
if (lean_obj_tag(v___x_801_) == 0)
{
return v___x_801_;
}
else
{
lean_object* v___x_802_; 
lean_dec_ref_known(v___x_801_, 1);
v___x_802_ = ((lean_object*)(lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_compareTypedEnvelopes___closed__4));
return v___x_802_;
}
}
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_compareTypedEnvelopes___boxed(lean_object* v_x_803_, lean_object* v_x_804_){
_start:
{
lean_object* v_res_805_; 
v_res_805_ = lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_compareTypedEnvelopes(v_x_803_, v_x_804_);
lean_dec_ref(v_x_804_);
lean_dec_ref(v_x_803_);
return v_res_805_;
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_checkEnvelope(lean_object* v_source_812_, lean_object* v_actual_813_){
_start:
{
if (lean_obj_tag(v_source_812_) == 0)
{
lean_object* v_a_814_; lean_object* v___x_816_; uint8_t v_isShared_817_; uint8_t v_isSharedCheck_821_; 
lean_dec_ref(v_actual_813_);
v_a_814_ = lean_ctor_get(v_source_812_, 0);
v_isSharedCheck_821_ = !lean_is_exclusive(v_source_812_);
if (v_isSharedCheck_821_ == 0)
{
v___x_816_ = v_source_812_;
v_isShared_817_ = v_isSharedCheck_821_;
goto v_resetjp_815_;
}
else
{
lean_inc(v_a_814_);
lean_dec(v_source_812_);
v___x_816_ = lean_box(0);
v_isShared_817_ = v_isSharedCheck_821_;
goto v_resetjp_815_;
}
v_resetjp_815_:
{
lean_object* v___x_819_; 
if (v_isShared_817_ == 0)
{
v___x_819_ = v___x_816_;
goto v_reusejp_818_;
}
else
{
lean_object* v_reuseFailAlloc_820_; 
v_reuseFailAlloc_820_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v_reuseFailAlloc_820_, 0, v_a_814_);
v___x_819_ = v_reuseFailAlloc_820_;
goto v_reusejp_818_;
}
v_reusejp_818_:
{
return v___x_819_;
}
}
}
else
{
lean_object* v_a_822_; lean_object* v___x_823_; uint8_t v___x_824_; 
v_a_822_ = lean_ctor_get(v_source_812_, 0);
lean_inc_n(v_a_822_, 2);
lean_dec_ref_known(v_source_812_, 1);
v___x_823_ = lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_encodeEnvelope(v_a_822_);
v___x_824_ = lean_string_dec_eq(v___x_823_, v_actual_813_);
lean_dec_ref(v___x_823_);
if (v___x_824_ == 0)
{
lean_object* v___x_825_; 
lean_dec(v_a_822_);
lean_dec_ref(v_actual_813_);
v___x_825_ = ((lean_object*)(lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_checkEnvelope___closed__1));
return v___x_825_;
}
else
{
lean_object* v___x_826_; 
v___x_826_ = lp_llmlangLogosBinding_LLMLang_LogosBinding_decodeCanonicalRelationalQuery(v_actual_813_);
if (lean_obj_tag(v___x_826_) == 0)
{
lean_object* v_a_827_; lean_object* v___x_829_; uint8_t v_isShared_830_; uint8_t v_isSharedCheck_834_; 
lean_dec(v_a_822_);
v_a_827_ = lean_ctor_get(v___x_826_, 0);
v_isSharedCheck_834_ = !lean_is_exclusive(v___x_826_);
if (v_isSharedCheck_834_ == 0)
{
v___x_829_ = v___x_826_;
v_isShared_830_ = v_isSharedCheck_834_;
goto v_resetjp_828_;
}
else
{
lean_inc(v_a_827_);
lean_dec(v___x_826_);
v___x_829_ = lean_box(0);
v_isShared_830_ = v_isSharedCheck_834_;
goto v_resetjp_828_;
}
v_resetjp_828_:
{
lean_object* v___x_832_; 
if (v_isShared_830_ == 0)
{
v___x_832_ = v___x_829_;
goto v_reusejp_831_;
}
else
{
lean_object* v_reuseFailAlloc_833_; 
v_reuseFailAlloc_833_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v_reuseFailAlloc_833_, 0, v_a_827_);
v___x_832_ = v_reuseFailAlloc_833_;
goto v_reusejp_831_;
}
v_reusejp_831_:
{
return v___x_832_;
}
}
}
else
{
lean_object* v_a_835_; lean_object* v___x_837_; uint8_t v_isShared_838_; uint8_t v_isSharedCheck_844_; 
v_a_835_ = lean_ctor_get(v___x_826_, 0);
v_isSharedCheck_844_ = !lean_is_exclusive(v___x_826_);
if (v_isSharedCheck_844_ == 0)
{
v___x_837_ = v___x_826_;
v_isShared_838_ = v_isSharedCheck_844_;
goto v_resetjp_836_;
}
else
{
lean_inc(v_a_835_);
lean_dec(v___x_826_);
v___x_837_ = lean_box(0);
v_isShared_838_ = v_isSharedCheck_844_;
goto v_resetjp_836_;
}
v_resetjp_836_:
{
lean_object* v___x_839_; 
v___x_839_ = lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_compareTypedEnvelopes(v_a_835_, v_a_822_);
lean_dec(v_a_835_);
if (lean_obj_tag(v___x_839_) == 0)
{
lean_object* v___x_840_; 
lean_del_object(v___x_837_);
lean_dec(v_a_822_);
v___x_840_ = ((lean_object*)(lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_checkEnvelope___closed__3));
return v___x_840_;
}
else
{
lean_object* v___x_842_; 
lean_dec_ref_known(v___x_839_, 1);
if (v_isShared_838_ == 0)
{
lean_ctor_set(v___x_837_, 0, v_a_822_);
v___x_842_ = v___x_837_;
goto v_reusejp_841_;
}
else
{
lean_object* v_reuseFailAlloc_843_; 
v_reuseFailAlloc_843_ = lean_alloc_ctor(1, 1, 0);
lean_ctor_set(v_reuseFailAlloc_843_, 0, v_a_822_);
v___x_842_ = v_reuseFailAlloc_843_;
goto v_reusejp_841_;
}
v_reusejp_841_:
{
return v___x_842_;
}
}
}
}
}
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_decodeSourceEnvelope(uint8_t v_sort_845_, lean_object* v_program_846_, lean_object* v_contract_847_, lean_object* v_scope_848_, lean_object* v_factor_849_, lean_object* v_actual_850_){
_start:
{
lean_object* v___x_851_; lean_object* v___x_852_; 
v___x_851_ = lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_sourceTypedEnvelope(v_sort_845_, v_program_846_, v_contract_847_, v_scope_848_, v_factor_849_);
v___x_852_ = lp_llmlangLogosBinding___private_SourceQueryEnvelope_0__LLMLang_SourceQueryEnvelope_checkEnvelope(v___x_851_, v_actual_850_);
if (lean_obj_tag(v___x_852_) == 0)
{
lean_object* v_a_853_; lean_object* v___x_855_; uint8_t v_isShared_856_; uint8_t v_isSharedCheck_860_; 
v_a_853_ = lean_ctor_get(v___x_852_, 0);
v_isSharedCheck_860_ = !lean_is_exclusive(v___x_852_);
if (v_isSharedCheck_860_ == 0)
{
v___x_855_ = v___x_852_;
v_isShared_856_ = v_isSharedCheck_860_;
goto v_resetjp_854_;
}
else
{
lean_inc(v_a_853_);
lean_dec(v___x_852_);
v___x_855_ = lean_box(0);
v_isShared_856_ = v_isSharedCheck_860_;
goto v_resetjp_854_;
}
v_resetjp_854_:
{
lean_object* v___x_858_; 
if (v_isShared_856_ == 0)
{
v___x_858_ = v___x_855_;
goto v_reusejp_857_;
}
else
{
lean_object* v_reuseFailAlloc_859_; 
v_reuseFailAlloc_859_ = lean_alloc_ctor(0, 1, 0);
lean_ctor_set(v_reuseFailAlloc_859_, 0, v_a_853_);
v___x_858_ = v_reuseFailAlloc_859_;
goto v_reusejp_857_;
}
v_reusejp_857_:
{
return v___x_858_;
}
}
}
else
{
lean_object* v_a_861_; lean_object* v___x_863_; uint8_t v_isShared_864_; uint8_t v_isSharedCheck_868_; 
v_a_861_ = lean_ctor_get(v___x_852_, 0);
v_isSharedCheck_868_ = !lean_is_exclusive(v___x_852_);
if (v_isSharedCheck_868_ == 0)
{
v___x_863_ = v___x_852_;
v_isShared_864_ = v_isSharedCheck_868_;
goto v_resetjp_862_;
}
else
{
lean_inc(v_a_861_);
lean_dec(v___x_852_);
v___x_863_ = lean_box(0);
v_isShared_864_ = v_isSharedCheck_868_;
goto v_resetjp_862_;
}
v_resetjp_862_:
{
lean_object* v___x_866_; 
if (v_isShared_864_ == 0)
{
v___x_866_ = v___x_863_;
goto v_reusejp_865_;
}
else
{
lean_object* v_reuseFailAlloc_867_; 
v_reuseFailAlloc_867_ = lean_alloc_ctor(1, 1, 0);
lean_ctor_set(v_reuseFailAlloc_867_, 0, v_a_861_);
v___x_866_ = v_reuseFailAlloc_867_;
goto v_reusejp_865_;
}
v_reusejp_865_:
{
return v___x_866_;
}
}
}
}
}
LEAN_EXPORT lean_object* lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_decodeSourceEnvelope___boxed(lean_object* v_sort_869_, lean_object* v_program_870_, lean_object* v_contract_871_, lean_object* v_scope_872_, lean_object* v_factor_873_, lean_object* v_actual_874_){
_start:
{
uint8_t v_sort_boxed_875_; lean_object* v_res_876_; 
v_sort_boxed_875_ = lean_unbox(v_sort_869_);
v_res_876_ = lp_llmlangLogosBinding_LLMLang_SourceQueryEnvelope_decodeSourceEnvelope(v_sort_boxed_875_, v_program_870_, v_contract_871_, v_scope_872_, v_factor_873_, v_actual_874_);
return v_res_876_;
}
}
lean_object* initialize_Init(uint8_t builtin);
lean_object* initialize_Init(uint8_t builtin);
lean_object* initialize_llmlangLogosBinding_SolverRelationalQuery(uint8_t builtin);
lean_object* initialize_llmlangLogosBinding_LLMLangLogosBinding(uint8_t builtin);
lean_object* initialize_llmlangLogosBinding_QuerySymbolRenaming(uint8_t builtin);
lean_object* initialize_llmlangLogosBinding_TypedQueryEquality(uint8_t builtin);
void lean_initialize();
static bool _G_initialized = false;
LEAN_EXPORT lean_object* initialize_llmlangLogosBinding_SourceQueryEnvelope(uint8_t builtin) {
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
res = initialize_llmlangLogosBinding_QuerySymbolRenaming(builtin);
if (lean_io_result_is_error(res)) return res;
lean_dec_ref(res);
res = initialize_llmlangLogosBinding_TypedQueryEquality(builtin);
if (lean_io_result_is_error(res)) return res;
lean_dec_ref(res);
return lean_io_result_mk_ok(lean_box(0));
}
#ifdef __cplusplus
}
#endif
