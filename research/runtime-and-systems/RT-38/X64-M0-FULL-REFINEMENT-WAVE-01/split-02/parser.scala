import isabelle.*
@main def probe(): Unit = {
  val root = Isabelle_System.getenv("RT38_PROBE_L4V_ROOT")
  val variable = Path.explode(root + "/tools/c-parser/umm_heap/$L4V_ARCH/TargetNumbers.ML")
  val resolved = Path.explode(root + "/tools/c-parser/umm_heap/X64/TargetNumbers.ML")
  val variableKey = File.symbolic_path(variable)
  val resolvedKey = File.symbolic_path(resolved)
  println("variable_key=" + variableKey)
  println("resolved_key=" + resolvedKey)
  println("same_key=" + (variableKey == resolvedKey))
  println("same_bytes=" + (Bytes.read(variable) == Bytes.read(resolved)))
  require(variableKey == resolvedKey && Bytes.read(variable) == Bytes.read(resolved))
}
