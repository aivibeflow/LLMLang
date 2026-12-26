theory RT38_Refinement_Witness
  imports "Refine.Refine" "CRefine.Refine_C"
begin

ML \<open>
val theorem_names =
  ["Refine.refinement", "Refine_C.refinement2",
   "Refine_C.seL4_refinement", "Refine_C.true_refinement"];

val initialization_names =
  ["KernelInit_AI.akernel_init_invs", "KernelInit_R.init_refinement", "Init_C.init_refinement_C"];

fun report_refinement name =
  let
    val context = @{context};
    val theorem = Proof_Context.get_thm context name;
    val proposition = Syntax.string_of_term context (Thm.prop_of theorem);
    val thy = Proof_Context.theory_of context;
    val oracles = Thm_Deps.all_oracles [theorem];
    val axiom_names = map fst (Theory.all_axioms_of thy);
    val bodies = Thm.proof_bodies_of [theorem];
    val named_nodes = Proofterm.fold_body_thms
      (fn {thm_name = (fact, _), ...} => fn found =>
        if member (op =) initialization_names fact then insert (op =) fact found else found)
      bodies [];
    val rows =
      ["theorem=" ^ name, "proposition=" ^ proposition,
       "oracle_count=" ^ string_of_int (length oracles),
       "proof_detail_level=" ^ string_of_int (Proofterm.get_proofs_level ()),
       "declared_initialization_axioms=" ^
         commas (filter (member (op =) axiom_names) initialization_names),
       "initialization_names_in_retained_theorem_nodes=" ^ commas (sort_strings named_nodes),
       "skip_proof=" ^ Bool.toString (Thm_Deps.has_skip_proof [theorem]),
       Pretty.string_of (Thm_Deps.pretty_thm_oracles context [theorem]),
       Pretty.string_of (Thm_Deps.pretty_thm_deps context [theorem])];
    val _ = Export.export thy
      (Path.explode_binding0 ("rt38/" ^ name ^ ".txt"))
      [XML.Text (cat_lines rows ^ "\n")];
    val _ = if Thm_Deps.has_skip_proof [theorem] then error ("Skip proof: " ^ name) else ();
    val _ = if null oracles then () else error ("Unexpected proof oracle: " ^ name);
  in () end;

val _ = List.app report_refinement theorem_names;
\<close>

end
