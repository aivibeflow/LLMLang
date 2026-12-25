import isabelle.*

@main def audit(original: String, overlay: String, additional: String*): Unit = {
  val cuts = (List("Cut", "Schedule", "Levity") ++ additional.toList :+ "Design").map("RT38_PC99_" + _)
  val target = "CBaseRefine"
  val options = Options.init()
  def inspect(dir: String): (Sessions.Structure, Sessions.Deps) = {
    val structure = Sessions.load_structure(options, dirs = List(Path.explode(dir)))
    val selected = structure.selection(Sessions.Selection(sessions = List("CRefine")))
    (selected, Sessions.deps(selected, inlined_files = true).check_errors)
  }
  val (before, a) = inspect(original)
  val (after, b) = inspect(overlay)
  require(before(target).parent.contains("CSpec"))
  for ((parent, child) <- ("CSpec" :: cuts).zip(cuts :+ target))
    require(after(child).parent.contains(parent))
  def used(d: Sessions.Deps, session: String) = {
    val info = d.sessions_structure(session)
    val active = info.theories.filter((o, _) =>
      o.string("condition").split(",").filter(_.nonEmpty).forall(
        name => Isabelle_System.getenv(name).nonEmpty))
    val bg = Sessions.Background(base = info.deps_base(d.session_bases),
      sessions_structure = d.sessions_structure)
    val theories = new Resources(bg).session_dependencies(info.copy(theories = active))
      .check_errors.theories_adjunct
    require(theories.map(_._1.theory).toSet ==
      d(session).used_theories.map(_._1.theory).toSet, session + " active coverage mismatch")
    theories.map((n, o) => n.theory -> (n, o)).toMap
  }
  val whole = used(a, target)
  val stages = cuts :+ target
  val parts = stages.map(used(b, _))
  require(parts.forall(_.nonEmpty) && parts.map(_.size).sum == whole.size)
  val joined = parts.reduce(_ ++ _)
  require(whole.keySet == joined.keySet)
  for ((name, (node, o)) <- joined) {
    val (baseline, originalOptions) = whole(name)
    require(node == baseline, "source node changed: " + name)
    for (flag <- List("skip_proofs", "quick_and_dirty")) {
      require(o.bool(flag) == originalOptions.bool(flag) && !o.bool(flag), name + " " + flag)
    }
  }
  require(used(a, "CRefine").keySet == used(b, "CRefine").keySet)
  val originalCRefine = used(a, "CRefine")
  for ((name, (node, o)) <- used(b, "CRefine")) {
    val (baseline, originalOptions) = originalCRefine(name)
    require(node == baseline, "CRefine source node changed: " + name)
    for (flag <- List("skip_proofs", "quick_and_dirty")) {
      require(o.bool(flag) == originalOptions.bool(flag) && !o.bool(flag), name + " " + flag)
    }
  }
  def graph(d: Sessions.Deps, session: String)(n: String) =
    d(session).loaded_theories.imm_preds(n)
  require(a(target).loaded_theories.keys.toSet == b(target).loaded_theories.keys.toSet)
  require(a("CRefine").loaded_theories.keys.toSet == b("CRefine").loaded_theories.keys.toSet)
  for (name <- b("CRefine").loaded_theories.keys)
    require(graph(a,"CRefine")(name) == graph(b,"CRefine")(name), "edges changed: " + name)
  def sources(d: Sessions.Deps, session: String) =
    d(session).all_sources.map((path, digest) => path -> digest).toSet
  require(sources(a,target) == stages.flatMap(sources(b,_)).toSet,
    "CBaseRefine source path or digest inventory changed")
  require(sources(a,"CRefine") == sources(b,"CRefine"), "CRefine source inventory changed")
  require(a.sources_shasum("CSpec") == b.sources_shasum("CSpec"), "CSpec build fingerprint changed")
  def emit(label: String, nodes: Set[String], d: Sessions.Deps, session: String): Unit = {
    val active = used(d,session)
    for (node <- nodes.toList.sorted) {
      val n = active(node)._1
      val sha = SHA1.digest(n.path.file)
      val edges = graph(d,session)(node).toList.sorted.mkString(",")
      println(List(label, node, sha.toString, edges).mkString("\t"))
    }
  }
  for (session <- stages :+ "CRefine")
    emit(session, used(b,session).keySet, b, session)
  // The resolver starts non-daemon workers. All checks and rows must finish first.
  System.out.flush()
  require(!System.out.checkError())
  System.exit(0)
}
