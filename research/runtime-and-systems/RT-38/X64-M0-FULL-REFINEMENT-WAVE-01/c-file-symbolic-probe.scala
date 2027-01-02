import isabelle.*
@main def probe(): Unit = {
  val root = Isabelle_System.getenv("RT38_PROBE_L4V_ROOT")
  val variable = Path.explode(root + "/spec/cspec/c/build/$L4V_ARCH/kernel_all.c_pp")
  val resolved = Path.explode(root + "/spec/cspec/c/build/X64/kernel_all.c_pp")
  val variableKey = File.symbolic_path(variable)
  val resolvedKey = File.symbolic_path(resolved)
  println("variable_key=" + variableKey)
  println("resolved_key=" + resolvedKey)
  println("same_key=" + (variableKey == resolvedKey))
  println("same_bytes=" + (Bytes.read(variable) == Bytes.read(resolved)))
}
