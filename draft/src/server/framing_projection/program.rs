//! Complete structural projection for the seven archived framing programs.
//! A flat postorder node table bounds JSON nesting independently of the
//! depth of the command dispatcher's conditional tree. Child indices retain
//! operand order. Binding IDs are independent of the authored identifiers.
use super::{emitted, native, validation, Bootstrap, Result, CONTRACT};
use crate::{bootstrap_path, bootstrap_projector_equivalence::historical_body, named_catalog};
use llmlang_spg::{canonical_ast::{decode_body, encode_body}, semantic_identity::body_hash};
use quote::ToTokens;
use serde_json::{json, Value};
use std::collections::BTreeMap;
use syn::{parse_quote, visit_mut::{self, VisitMut}, Block, Expr, Lit, Pat, Stmt};

type Node = usize;

#[derive(Default)]
struct Projector {
    nodes: Vec<Value>,
    locals: Vec<String>,
    next_binding: usize,
    bindings: Vec<usize>,
}

fn literal(lit: &Lit) -> Result<Value> {
    Ok(match lit {
        Lit::Int(n) => json!(["integer", n.base10_digits(), n.suffix()]),
        Lit::Bool(b) => json!(["bool", b.value]),
        Lit::Byte(b) if b.suffix().is_empty() => json!(["byte", b.value()]),
        Lit::ByteStr(bytes) if bytes.suffix().is_empty() => json!(["bytes", bytes.value()]),
        Lit::Str(s) if s.suffix().is_empty() => json!(["string", s.value()]),
        _ => return Err(validation("unsupported framing literal")),
    })
}

fn path(path: &syn::Path) -> Result<String> {
    if path.leading_colon.is_some() || path.segments.iter().any(|part| !part.arguments.is_empty()) {
        return Err(validation("unexpected qualified framing path"));
    }
    Ok(path.segments.iter().map(|s| s.ident.to_string()).collect::<Vec<_>>().join("::"))
}

impl Projector {
    fn bind(&mut self, name: &syn::Ident) -> usize {
        self.locals.push(name.to_string());
        let id = self.next_binding;
        self.next_binding += 1;
        self.bindings.push(id);
        id
    }

    fn restore(&mut self, depth: usize) {
        self.locals.truncate(depth);
        self.bindings.truncate(depth);
    }

    fn pattern(&mut self, pattern: &Pat) -> Result<Value> {
        Ok(match pattern {
            Pat::Type(p) => json!(["typed", p.ty.to_token_stream().to_string(), self.pattern(&p.pat)?]),
            Pat::Ident(p) if p.by_ref.is_none() && p.subpat.is_none() =>
                json!(["bind", self.bind(&p.ident), p.mutability.is_some()]),
            Pat::Wild(_) => json!(["discard"]),
            Pat::Lit(p) => literal(&p.lit)?,
            Pat::Path(p) if p.qself.is_none() => json!(["variant", path(&p.path)?]),
            Pat::Tuple(p) if p.elems.is_empty() => json!(["unit"]),
            Pat::TupleStruct(p) if p.qself.is_none() => {
                let fields = p.elems.iter().map(|p| self.pattern(p)).collect::<Result<Vec<_>>>()?;
                json!(["destructure", path(&p.path)?, fields])
            }
            _ => return Err(validation("unsupported framing pattern")),
        })
    }

    fn block(&mut self, block: &Block) -> Result<Node> {
        let depth = self.locals.len();
        let mut statements = Vec::new();
        for statement in &block.stmts {
            statements.push(match statement {
                Stmt::Local(local) => {
                    let init = local.init.as_ref().filter(|v| v.diverge.is_none())
                        .ok_or_else(|| validation("missing framing initializer"))?;
                    // A shadowing initializer still reads the previous binding.
                    let value = self.expr(&init.expr)?;
                    json!(["let", self.pattern(&local.pat)?, value])
                }
                Stmt::Expr(expr, semi) => json!(["evaluate", self.expr(expr)?, semi.is_some()]),
                _ => return Err(validation("unexpected framing statement")),
            });
        }
        self.restore(depth);
        self.nodes.push(json!(["block", statements]));
        Ok(self.nodes.len() - 1)
    }

    fn expr(&mut self, expr: &Expr) -> Result<Node> {
        let node = match expr {
            Expr::Paren(p) => return self.expr(&p.expr),
            Expr::Lit(lit) => literal(&lit.lit)?,
            Expr::Path(p) if p.qself.is_none() => {
                let name = path(&p.path)?;
                if let Some(index) = self.locals.iter().rposition(|local| local == &name) {
                    json!(["binding", self.bindings[index]])
                } else if name.starts_with("Constant_") {
                    json!(["constant", name])
                } else {
                    return Err(validation(format!("unresolved framing value {name}")));
                }
            }
            Expr::Struct(record) if record.qself.is_none() && record.rest.is_none() => {
                let mut fields = Vec::new();
                for field in &record.fields {
                    fields.push(json!([field.member.to_token_stream().to_string(), self.expr(&field.expr)?]));
                }
                json!(["record", path(&record.path)?, fields])
            }
            Expr::Call(call) => {
                let Expr::Path(name) = &*call.func else { return Err(validation("indirect framing call")); };
                let args = call.args.iter().map(|a| self.expr(a)).collect::<Result<Vec<_>>>()?;
                json!(["invoke", path(&name.path)?, args])
            }
            Expr::Binary(b) => json!(["binary", b.op.to_token_stream().to_string(), self.expr(&b.left)?, self.expr(&b.right)?]),
            Expr::Assign(a) => json!(["assign", self.expr(&a.left)?, self.expr(&a.right)?]),
            Expr::Unary(u) => json!(["unary", u.op.to_token_stream().to_string(), self.expr(&u.expr)?]),
            Expr::Cast(c) => json!(["cast", self.expr(&c.expr)?, c.ty.to_token_stream().to_string()]),
            Expr::Reference(r) => json!(["borrow", r.mutability.is_some(), self.expr(&r.expr)?]),
            Expr::Index(i) => json!(["index", self.expr(&i.expr)?, self.expr(&i.index)?]),
            Expr::Range(r) if matches!(r.limits, syn::RangeLimits::HalfOpen(_)) =>
                json!(["range", r.start.as_ref().map(|e| self.expr(e)).transpose()?,
                    r.end.as_ref().map(|e| self.expr(e)).transpose()?]),
            Expr::Array(a) => json!(["array", a.elems.iter().map(|e| self.expr(e)).collect::<Result<Vec<_>>>()?]),
            Expr::Repeat(r) => json!(["repeat", self.expr(&r.expr)?, self.expr(&r.len)?]),
            Expr::If(i) => json!(["if", self.expr(&i.cond)?, self.block(&i.then_branch)?,
                i.else_branch.as_ref().map(|(_, branch)| self.expr(branch)).transpose()?]),
            Expr::Block(b) if b.label.is_none() => return self.block(&b.block),
            Expr::Match(m) => {
                let selector = self.expr(&m.expr)?;
                let mut arms = Vec::new();
                for arm in &m.arms {
                    let depth = self.locals.len();
                    let pattern = self.pattern(&arm.pat)?;
                    let guard = arm.guard.as_ref().map(|(_, guard)| self.expr(guard)).transpose()?;
                    arms.push(json!([pattern, guard, self.expr(&arm.body)?]));
                    self.restore(depth);
                }
                json!(["match", selector, arms])
            }
            Expr::While(w) if w.label.is_none() => json!(["while", self.expr(&w.cond)?, self.block(&w.body)?]),
            Expr::Loop(l) if l.label.is_none() => json!(["loop", self.block(&l.body)?]),
            Expr::Continue(c) if c.label.is_none() => json!(["continue"]),
            Expr::Break(b) if b.label.is_none() && b.expr.is_none() => json!(["break"]),
            Expr::Return(r) => json!(["return", r.expr.as_ref().map(|e| self.expr(e)).transpose()?]),
            _ => return Err(validation(format!("unsupported framing expression {}", expr.to_token_stream()))),
        };
        self.nodes.push(node);
        Ok(self.nodes.len() - 1)
    }
}

fn project(block: &Block, signature: &Value, calls: &BTreeMap<String, Value>) -> Result<Value> {
    let mut projector = Projector::default();
    let mut parameters = Vec::new();
    for parameter in signature["parameters"].as_array().unwrap() {
        let ident = syn::parse_str(parameter["name"].as_str().unwrap()).map_err(validation)?;
        projector.bind(&ident);
        parameters.push(parameter["type"].clone());
    }
    let root = projector.block(block)?;
    Ok(json!({"encoding_version":1,"body":{
        "kind":"framing_program_archive_comparison","parameters":parameters,
        "result":signature["result"],"calls":calls,"nodes":projector.nodes,"root":root
    }}))
}

#[derive(Default)]
struct Restore(BTreeMap<String, Expr>);

impl VisitMut for Restore {
    fn visit_expr_call_mut(&mut self, call: &mut syn::ExprCall) {
        visit_mut::visit_expr_call_mut(self, call);
        if let Some(path) = self.0.get(&call.func.to_token_stream().to_string()) {
            *call.func = path.clone();
        }
    }

    fn visit_type_mut(&mut self, ty: &mut syn::Type) {
        // Only standalone scalar annotations and casts change spelling.
        match ty.to_token_stream().to_string().as_str() {
            "u8" => *ty = parse_quote!(U8),
            "u32" => *ty = parse_quote!(U32),
            "u64" => *ty = parse_quote!(U64),
            _ => {}
        }
    }
}

pub(super) fn compare(
    bootstrap: &Bootstrap, file: &syn::File, id: &str,
    signature: &Value, source: &str, printed: &str,
) -> Result<Block> {
    let symbol = native::source_symbol(id);
    let (head, digest): (syn::Signature, &str) = match id {
        "22859e6a9267a081c41faca9d6fa8d8fe66e7e8a5a9770a4d2cbf691f768f47d" => (
            parse_quote!(fn llmlang_main(args: LaunchArgs) -> ExitStatus),
            "d9ab20b102826a3fa9aa705c5d6aa95aa27ff3a2f0b8bb2bb6ae75521a6a9b34",
        ),
        "4ed2e20c22700e7f68553dc7c4360d8fc218a4fb8ff84046a30732d891db97bc" => (
            parse_quote!(fn #symbol(arg_count: Usize, command: &[u8], first: &[u8], second: &[u8],
                third: &[u8], fourth: &[u8], fifth: &[u8], sixth: &[u8]) -> I32),
            "7b1561967bf1eec9be61cb9e3f5afacf943f4e705673690d3e64b66c1af81c7d",
        ),
        "b137446b62f21a9bb3cc3685db4ca68ac279238d0839abf611e5cf5e8ec929e9" => (
            parse_quote!(fn #symbol(input: &[u8], output: &mut [u8]) -> bool),
            "6178c2cd149c28f35d49be87d0b531f1bcf8d325fd455306522a191af1b46451",
        ),
        "b287925062b745c4d4f740d8f0e40c9a8d2299cfa66fd24a1ceb0371e59851d8" => (
            parse_quote!(fn #symbol(record: &[u8], fields: &[u8], stdlib_enum: bool) -> Vec<u8>),
            "82c2d274761f068beb51b7d863937c9e10cecdf9bb31664b82fdfc8138a870df",
        ),
        "b8c5dde532656b215296d3a723dc23e79da411f3a7c0120250274e8c43185498" => (
            parse_quote!(fn #symbol(record: &[u8]) -> Vec<u8>),
            "185a88364dc4c977582c208889ff3da8443be13acad1f592591dedcf96574717",
        ),
        "dcba8f545356617dc53d8d631976fdd9ccb253e58e0bc81ba1e3c11504fd0e34" => (
            parse_quote!(fn #symbol(record: &[u8], declaration: bool) -> Vec<u8>),
            "cc910d8aa579bc28b1e6a58dfa57c4af589db696b1286bdfd7b1a4991e562c74",
        ),
        "fec6b6e4fc4d076f9e72daa5041ebb57e326df4a528ab3c55953ac160fcf7aef" => (
            parse_quote!(fn #symbol(input: &[u8], type_hash: &[u8]) -> Vec<u8>),
            "ec42f14a2a926ce1d37bfebaddbeeb947c41e7342959fafbbe4e3d8875d48677",
        ),
        _ => return Err(validation("unrecognized archived program")),
    };
    let mut item = emitted(file, head.ident.clone())?.clone();
    assert_eq!(item.sig.to_token_stream().to_string(), head.to_token_stream().to_string());
    let mut restore = Restore::default();
    let mut direct = Vec::new();
    let mut calls = BTreeMap::new();
    for edge in &bootstrap.output.calls[id] {
        let pin = edge.callee_impl_hash.as_str();
        let row = &bootstrap.linked.tables["functions"][pin];
        let typed = bootstrap.linked.function_signature(row).map_err(validation)?.typed;
        let (key, value) = if let Some(binding) = &edge.binding {
            let name = &binding.interface.name;
            let target = native::LINUX_X86_64;
            let catalog = &bootstrap.bindings.interfaces[id][name];
            let scope = (binding.binding_arch.as_str(), binding.binding_os.as_str());
            assert_eq!(binding.interface, catalog.pin);
            assert_eq!((binding.target_arch.as_str(), binding.target_os.as_str()), target);
            assert_eq!(catalog.select(target, &bootstrap.linked.tables["functions"])?, (scope, pin));
            assert_eq!(scope, llmlang_spg::target_scope(row).map_err(validation)?);
            assert_eq!(row["provided_contract_hash"], edge.required_contract_hash);
            assert_eq!(binding.interface.required_contract_hash, edge.required_contract_hash);
            assert_eq!(crate::changes::function_identity(
                &typed, &row["canonical_body"], &edge.required_contract_hash, scope,
            )?, pin);
            let hash = row["function_signature_hash"].as_str().unwrap();
            let reference = llmlang_spg::canonical_ast::PackageCall {
                package_slot: "stdlib".into(),
                qualified_interface: name.clone(),
                required_interface_hash: llmlang_spg::semantic_identity::interface_hash(
                    name, &edge.required_contract_hash, hash,
                ).map_err(validation)?,
                required_contract_hash: edge.required_contract_hash.clone(),
                function_signature_hash: hash.into(),
            };
            reference.validate().map_err(validation)?;
            if name.starts_with("stdlib.io.") {
                let path = syn::parse_str(&name.replace(".", "::")).map_err(validation)?;
                assert!(restore.0.insert(native::source_symbol(pin).to_string(), path).is_none());
            }
            (name.clone(), json!(reference))
        } else {
            assert!(bootstrap_path::direct(bootstrap, id, pin));
            direct.push((pin, typed["parameters"].as_array().unwrap().len()));
            (pin.to_owned(), json!({"required_contract_hash":CONTRACT,
                "function_signature_hash":row["function_signature_hash"]}))
        };
        assert!(calls.insert(key, value).is_none());
    }
    restore.visit_block_mut(&mut item.block);
    let archive = historical_body(&item, &direct)?;
    let original = syn::parse_str::<Block>(source).map_err(validation)?;
    let replay = syn::parse_str::<Block>(printed).map_err(validation)?;
    let expected = project(&archive, signature, &calls)?;
    assert_eq!(body_hash(&expected).map_err(validation)?, digest);
    let bytes = encode_body(&expected).map_err(validation)?;
    assert_eq!(decode_body(&bytes).map_err(validation)?, expected);
    for body in [original, replay] {
        assert_eq!(named_catalog::normalized(archive.clone()), named_catalog::normalized(body.clone()), "{id}");
        let candidate = project(&body, signature, &calls)?;
        assert_eq!(candidate, expected, "{id}");
        assert_eq!(body_hash(&candidate).map_err(validation)?, digest);
    }
    let mut changed = expected.clone();
    changed["body"]["nodes"].as_array_mut().unwrap().swap(0, 1);
    assert!(body_hash(&changed).is_err());
    let mut changed = expected.clone();
    changed["body"]["calls"][id] = json!({"required_contract_hash":CONTRACT});
    assert!(body_hash(&changed).is_err());
    let function = &bootstrap.linked.tables["functions"][id];
    crate::libc_archive_comparison::require_archive_refusal(
        function["function_signature_hash"].as_str().unwrap(), &expected,
        "archived framing program is available only for comparison",
    )?;
    println!("archived framing {id} native {digest} named {digest}");
    Ok(archive)
}


#[test]
fn framing_program_binding_numbers_preserve_shadowing_and_operand_order() -> Result<()> {
    let signature = json!({"parameters":[{"name":"input","type":"U32"}],"result":"U32"});
    let check = |block| project(&block, &signature, &BTreeMap::new());
    let original = check(parse_quote!({ let x = input; let x = x + 1; x - input }))?;
    let renamed = check(parse_quote!({ let a = input; let b = a + 1; b - input }))?;
    assert_eq!(original, renamed);
    assert_ne!(original, check(parse_quote!({ let a = input; let b = a + 1; a - input }))?);
    assert_ne!(original, check(parse_quote!({ let x = input; let x = x + 1; input - x }))?);
    assert!(body_hash(&original).is_err());
    Ok(())
}
