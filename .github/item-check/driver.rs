//! Records every use of an outside package in one crate, from the compiler's own data after it has worked out all types.
//! The reader of the item check of ADR 0045. It builds nothing that ships.
#![feature(rustc_private)]
extern crate rustc_driver;
extern crate rustc_hir;
extern crate rustc_interface;
extern crate rustc_middle;
extern crate rustc_structures;
extern crate rustc_span;

use std::collections::{BTreeMap, BTreeSet};
use std::process::ExitCode;

use rustc_driver::{Callbacks, Compilation};
use rustc_hir::def::{DefKind, Res};
use rustc_hir::def_id::{CRATE_DEF_ID, DefId, LOCAL_CRATE, LocalDefId};
use rustc_hir::intravisit::{self, Visitor as HirVisitor};
use rustc_interface::interface::{Compiler, Config};
use rustc_middle::hir::nested_filter;
use rustc_middle::thir::{self, ExprKind, visit::Visitor as ThirVisitor};
use rustc_middle::ty::print::PrintTraitRefExt as _;
use rustc_middle::ty::{self, Ty, TyCtxt, TypeSuperVisitable, TypeVisitable, TypeVisitableExt as _, TypeVisitor};
use rustc_structures::CrateType;
use rustc_span::{ExpnKind, Span};
use rustc_span::hygiene::LocalExpnId;

/// Crates of the toolchain. Every other crate that is not Kexat's own counts as an outside package.
const TOOLCHAIN: [&str; 4] = ["core", "alloc", "std", "std_detect"];

struct Record;

impl Callbacks for Record {
    fn config(&mut self, config: &mut Config) {
        // The typed bodies stay readable after the analysis has used them.
        config.opts.unstable_opts.no_steal_thir = true;
    }

    fn after_analysis<'tcx>(&mut self, _: &Compiler, tcx: TyCtxt<'tcx>) -> Compilation {
        let mut uses = Uses { tcx, own: own_crates(), found: BTreeSet::new(), places: BTreeMap::new() };
        uses.macros();
        tcx.hir_walk_toplevel_module(&mut Names { uses: &mut uses });
        uses.signatures();
        uses.libraries();
        uses.bodies();
        let name = tcx.crate_name(LOCAL_CRATE);
        let mut text = String::new();
        for (place, kind, item, packages) in &uses.found {
            text.push_str(&format!("{place}\t{kind}\t{item}\t{packages}\n"));
        }
        text.push_str("end\n");
        let folder = std::env::var("ITEM_CHECK_OUT").expect("ITEM_CHECK_OUT names the folder for the records");
        // A package can hold a library and a program of one name.
        let kind = if tcx.crate_types().contains(&CrateType::Executable) { "bin" } else { "lib" };
        // Cargo gives each build of a crate a mark of its own, so two builds with different features leave two files.
        let mark = &tcx.sess.opts.cg.extra_filename;
        std::fs::write(format!("{folder}/{name}.{kind}{mark}.txt"), text).expect("the records can be written");
        Compilation::Continue
    }
}

/// The names of Kexat's own crates, which the check reads one by one.
fn own_crates() -> Vec<String> {
    std::env::var("ITEM_CHECK_OWN").unwrap_or_default().split_whitespace().map(str::to_owned).collect()
}

struct Uses<'tcx> {
    tcx: TyCtxt<'tcx>,
    own: Vec<String>,
    /// Where, what kind of use, what, and the outside packages that it reaches.
    found: BTreeSet<(String, &'static str, String, String)>,
    /// The first definition with code of each path.
    places: BTreeMap<String, DefId>,
}

impl<'tcx> Uses<'tcx> {
    fn outside(&self, id: DefId) -> bool {
        let name = self.tcx.crate_name(id.krate);
        !id.is_local() && !TOOLCHAIN.contains(&name.as_str()) && !self.own.iter().any(|own| own == name.as_str())
    }

    /// The function or item that holds a definition. A closure counts as part of its function, and an `extern` block as part of what it stands in.
    /// The compiler writes `f::g` for a function in the module `f` and also for one inside the function `f`. So a place is marked, and fits no row, when it stands in anything but modules, types, traits and implementations, or when another definition with code has the same path. An import keeps its place: no row names one.
    fn place(&mut self, id: LocalDefId) -> String {
        let tcx = self.tcx;
        let mut id = tcx.typeck_root_def_id(id.to_def_id());
        if tcx.def_kind(id) == DefKind::ForeignMod { id = tcx.parent(id); }
        let path = self.path(id);
        if tcx.def_kind(id) == DefKind::Use { return path; }
        let plain = |id| matches!(tcx.def_kind(id), DefKind::Mod | DefKind::Struct | DefKind::Enum | DefKind::Union | DefKind::Trait | DefKind::Impl { .. });
        if !std::iter::successors(tcx.opt_parent(id), |id| tcx.opt_parent(*id)).all(plain) { return format!("{path} (inside other code)"); }
        let has_code = id.as_local().is_some_and(|id| tcx.hir_maybe_body_owned_by(id).is_some());
        if has_code && *self.places.entry(path.clone()).or_insert(id) != id { return format!("{path} (a second one of this path)"); }
        path
    }

    /// The path of a definition where it is defined, with its crate, whatever name an import gives it.
    fn path(&self, id: DefId) -> String {
        ty::print::with_no_visible_paths!(ty::print::with_resolve_crate_name!(self.tcx.def_path_str(id)))
    }

    fn text(&self, value: impl std::fmt::Display) -> String {
        ty::print::with_no_visible_paths!(ty::print::with_resolve_crate_name!(value.to_string()))
    }

    fn add(&mut self, at: LocalDefId, kind: &'static str, item: String, packages: &BTreeSet<String>) {
        let place = self.place(at);
        let packages = packages.iter().map(String::as_str).collect::<Vec<_>>().join(" ");
        // Such a character would end the record early. The name of a library is free text.
        let (kind, item) = if item.contains(char::is_control) { ("unreadable", item.escape_debug().to_string()) } else { (kind, item) };
        self.found.insert((place, kind, item, packages));
    }

    /// Records a definition when an outside package holds it.
    fn definition(&mut self, at: LocalDefId, kind: &'static str, id: DefId) {
        if self.outside(id) {
            let package = self.tcx.crate_name(id.krate).to_string();
            self.add(at, kind, self.path(id), &BTreeSet::from([package]));
        }
    }

    /// The outside types inside a value, and the outside packages that these and everything else in it reach.
    fn search(&self, value: impl TypeVisitable<TyCtxt<'tcx>>) -> Search<'_, 'tcx> { self.search_apart(value, Vec::new()) }

    /// The same without looking into some types.
    fn search_apart(&self, value: impl TypeVisitable<TyCtxt<'tcx>>, closed: Vec<Ty<'tcx>>) -> Search<'_, 'tcx> {
        let mut search = Search { uses: self, types: BTreeSet::new(), packages: BTreeSet::new(), opened: Vec::new(), closed };
        value.visit_with(&mut search);
        search
    }

    /// Records each outside type inside a type: `Result<(), E>` counts as the use of `E`.
    /// A function that stands for a value has a type of its own, so every call comes through here.
    fn ty(&mut self, at: LocalDefId, kind: &'static str, ty: Ty<'tcx>) {
        if let ty::FnDef(id, args) = *ty.kind() {
            self.call(at, id, args.skip_binder());
            return;
        }
        let Search { types, packages, .. } = self.search(ty);
        for item in types {
            self.add(at, kind, item, &packages);
        }
    }

    /// A function with its type arguments. One of the toolchain or of Kexat reaches an outside package only through its arguments.
    fn call(&mut self, at: LocalDefId, id: DefId, args: ty::GenericArgsRef<'tcx>) {
        let tcx = self.tcx;
        self.foreign(at, id);
        let callbacks = self.bounds(at, id, args);
        let mut packages = self.search_apart(args, callbacks).packages;
        if self.outside(id) { packages.insert(tcx.crate_name(id.krate).to_string()); }
        // The start of a closure says nothing that its body does not say.
        let started = tcx.trait_of_assoc(id).is_some_and(|name| self.callback(ty::TraitRef::from_assoc(tcx, name, args)));
        if !packages.is_empty() && !started {
            // A method of a trait can be the code of an outside package, so its type counts in full.
            if self.outside(id) || tcx.trait_of_assoc(id).is_some() {
                let mut item = self.with_args(id, args);
                if self.outside(id) && args.has_param() { item.push_str(" with a type parameter"); }
                self.add(at, "call", item, &packages);
            } else {
                self.add(at, "through", self.path(id), &packages);
            }
        }
        // The arguments of a function of the toolchain or of Kexat can name further outside types.
        if !self.outside(id) {
            let Search { types, packages, .. } = self.search(args);
            for item in types { self.add(at, "type", item, &packages); }
        }
    }

    /// What a generic item asks of its types. Returns the closures and functions that it only starts.
    fn bounds(&mut self, at: LocalDefId, id: DefId, args: ty::GenericArgsRef<'tcx>) -> Vec<Ty<'tcx>> {
        let tcx = self.tcx;
        let mut callbacks = Vec::new();
        // What a generic function may do with a type, its bounds say.
        for clause in tcx.clauses_of(id).instantiate(tcx, args).clauses {
            let Some(bound) = clause.skip_norm_wip().as_trait_clause() else { continue };
            let bound = bound.skip_binder().trait_ref;
            let env = ty::TypingEnv::post_analysis(tcx, at);
            let bound = tcx.try_normalize_erasing_regions(env, ty::Unnormalized::new_wip(bound)).unwrap_or(bound);
            if self.callback(bound) {
                callbacks.push(bound.self_ty());
                continue;
            }
            // The bound that a method has from its own trait says the same as the call.
            let own_trait = Some(bound.def_id) == tcx.trait_of_assoc(id) && args[..].starts_with(&bound.args[..]);
            if !own_trait { self.bound(at, bound); }
        }
        callbacks
    }

    /// A type that has to have a trait, when an outside package has a part in it.
    fn bound(&mut self, at: LocalDefId, bound: ty::TraitRef<'tcx>) {
        let mut packages = self.search(bound.args).packages;
        if self.outside(bound.def_id) { packages.insert(self.tcx.crate_name(bound.def_id.krate).to_string()); }
        if packages.is_empty() || self.marker(bound.def_id) { return; }
        self.add(at, "bound", self.text(bound), &packages);
    }

    fn with_args(&self, id: DefId, args: ty::GenericArgsRef<'tcx>) -> String {
        ty::print::with_no_visible_paths!(ty::print::with_resolve_crate_name!(self.tcx.def_path_str_with_args(id, args)))
    }

    /// `Sized`, `Send` and the like, which run no code. `Copy` counts: whoever may ask for it can copy a secret.
    fn marker(&self, id: DefId) -> bool {
        self.tcx.trait_is_auto(id) || self.path(id).starts_with("core::marker::") && self.path(id) != "core::marker::Copy"
    }

    /// A closure or function that is only started. The body of a closure is read like every other, and a function counts as a use where the source names it.
    fn callback(&self, bound: ty::TraitRef<'tcx>) -> bool {
        self.path(bound.def_id).starts_with("core::ops::function::") && matches!(bound.self_ty().kind(), ty::Closure(..) | ty::FnPtr(..) | ty::FnDef(..))
    }

    /// Every started macro, also one that leaves nothing behind or that another macro starts, with the function whose text holds it.
    fn macros(&mut self) {
        let tcx = self.tcx;
        let functions: Vec<(Span, LocalDefId)> = tcx
            .hir_body_owners()
            .filter(|id| matches!(tcx.def_kind(*id), DefKind::Fn | DefKind::AssocFn))
            .map(|id| (tcx.hir_span_with_body(tcx.local_def_id_to_hir_id(id)), id))
            .collect();
        let end = LocalExpnId::fresh_empty().as_u32();
        for number in 1..end {
            let data = LocalExpnId::from_u32(number).expn_data();
            let (ExpnKind::Macro(..), Some(id)) = (data.kind, data.macro_def_id) else { continue };
            // A macro of Kexat can hide the call. Then the place is where that one stands.
            let call = data.call_site.source_callsite();
            let line = tcx.sess.source_map().span_to_diagnostic_string(call);
            // What `include!` reads can hang on the environment, and then this run and the release build read two texts.
            if self.path(id).ends_with("::include") && tcx.crate_name(id.krate).as_str() == "core" {
                self.add(CRATE_DEF_ID, "include", line.clone(), &BTreeSet::new());
            }
            if !self.outside(id) { continue; }
            let packages = BTreeSet::from([tcx.crate_name(id.krate).to_string()]);
            // The innermost function counts. One macro of Kexat can write several, and then all of them have the same place.
            // A function that the macro itself writes, as a derive does, does not hold the call.
            let started = LocalExpnId::from_u32(number).to_expn_id();
            let around: Vec<_> = functions
                .iter()
                .filter(|(span, _)| !span.ctxt().outer_expn().is_descendant_of(started))
                .map(|(span, function)| (span.source_callsite(), function))
                .filter(|(span, _)| span.contains(call))
                .collect();
            let size = |span: Span| span.hi() - span.lo();
            let least = around.iter().map(|(span, _)| size(*span)).min();
            for (_, function) in around.iter().filter(|(span, _)| Some(size(*span)) == least) {
                self.add(**function, "macro", self.path(id), &packages);
            }
            if around.is_empty() { self.add(CRATE_DEF_ID, "loose macro", format!("{} at {line}", self.path(id)), &packages); }
        }
    }

    /// The types of every item, alias and field, and the header of every implementation.
    fn signatures(&mut self) {
        let tcx = self.tcx;
        for id in tcx.iter_local_def_id() {
            if let Some(block) = tcx.opt_local_parent(id) { self.foreign(block, id.to_def_id()); }
            self.open_bounds(id);
            match tcx.def_kind(id) {
                DefKind::Fn | DefKind::AssocFn | DefKind::Ctor(..) => {
                    let signature = tcx.fn_sig(id).instantiate_identity().skip_norm_wip().skip_binder();
                    for ty in signature.inputs_and_output { self.ty(id, self.open(id), ty); }
                }
                DefKind::AssocTy if !self.has_type(id) => {}
                DefKind::Field | DefKind::TyAlias | DefKind::AssocTy | DefKind::Const { .. } | DefKind::AssocConst { .. } | DefKind::Static { .. } => {
                    self.ty(id, self.open(id), tcx.type_of(id).instantiate_identity().skip_norm_wip());
                }
                DefKind::Impl { of_trait } => {
                    self.ty(id, "impl for", tcx.type_of(id).instantiate_identity().skip_norm_wip());
                    if of_trait {
                        let header = tcx.impl_trait_ref(id).instantiate_identity().skip_norm_wip();
                        let mut packages = self.search(header.args).packages;
                        if self.outside(header.def_id) { packages.insert(tcx.crate_name(header.def_id.krate).to_string()); }
                        if !packages.is_empty() {
                            self.add(id, "impl of", self.text(header.print_only_trait_path()), &packages);
                        }
                    }
                }
                // Whoever gets an `impl Trait` sees the trait and not the type behind it, so the two are written down here.
                // A method that a trait only declares has none yet.
                DefKind::OpaqueTy if std::iter::successors(Some(id), |id| tcx.opt_local_parent(*id)).all(|id| tcx.def_kind(id) != DefKind::AssocFn || self.has_type(id)) => {
                    let hidden = tcx.type_of(id).instantiate_identity().skip_norm_wip();
                    for clause in tcx.item_bounds(id).instantiate_identity().skip_norm_wip() {
                        let Some(bound) = clause.as_trait_clause() else { continue };
                        let bound = bound.skip_binder().trait_ref.with_replaced_self_ty(tcx, hidden);
                        if !self.callback(bound) { self.bound(id, bound); }
                    }
                }
                _ => {}
            }
        }
    }

    /// What an own `extern` block declares, a function of C most of all, under the name that the linker looks for and with its signature: the compiler cannot compare a declaration with the real function. It counts where it is declared and wherever it is used.
    fn foreign(&mut self, at: LocalDefId, id: DefId) {
        if self.outside(id) || !self.tcx.is_foreign_item(id) { return; }
        let symbol = || self.tcx.symbol_name(ty::Instance::mono(self.tcx, id)).name;
        // The source gives this name as free text, so it could look like a signature too.
        let readable = |name: &str| name.chars().all(|c| c.is_ascii_alphanumeric() || "_$.".contains(c));
        if matches!(self.tcx.def_kind(id), DefKind::Fn | DefKind::Static { .. }) && !readable(symbol()) {
            self.add(at, "unreadable", format!("the linker name {:?}", symbol()), &BTreeSet::new());
            return;
        }
        let item = match self.tcx.def_kind(id) {
            DefKind::Fn => {
                let signature = self.tcx.fn_sig(id).instantiate_identity().skip_norm_wip();
                format!("{}: {}", symbol(), self.text(Ty::new_fn_ptr(self.tcx, signature)))
            }
            DefKind::Static { mutability, .. } => {
                let ty = self.tcx.type_of(id).instantiate_identity().skip_norm_wip();
                format!("{}: static {}{}", symbol(), mutability.prefix_str(), self.text(ty))
            }
            _ => self.path(id),
        };
        self.add(at, "extern", item, &BTreeSet::new());
    }

    /// A listed type in a public signature leaves the crate.
    fn open(&self, id: LocalDefId) -> &'static str {
        if self.tcx.visibility(id).is_public() { "public type" } else { "type" }
    }

    /// A listed trait that a public item asks for leaves the crate as a listed type does: in a bound, as a trait above its own, or behind `impl Trait`.
    fn open_bounds(&mut self, id: LocalDefId) {
        let tcx = self.tcx;
        // Whoever can call the function sees the `impl Trait` that it gives back.
        let item = if tcx.def_kind(id) == DefKind::OpaqueTy { tcx.local_parent(id) } else { id };
        let asked = match tcx.def_kind(id) {
            DefKind::Fn | DefKind::AssocFn | DefKind::Struct | DefKind::Enum | DefKind::Union | DefKind::Trait | DefKind::TyAlias => tcx.clauses_of(id).instantiate_identity(tcx).clauses,
            // An associated type has bounds where a trait declares it.
            DefKind::AssocTy if tcx.trait_of_assoc(id.to_def_id()).is_none() => return,
            DefKind::AssocTy | DefKind::OpaqueTy => tcx.item_bounds(id).instantiate_identity().skip_norm_wip().iter().map(ty::Unnormalized::new_wip).collect(),
            _ => return,
        };
        if self.open(item) != "public type" { return; }
        for clause in asked {
            let Some(bound) = clause.skip_norm_wip().as_trait_clause() else { continue };
            let bound = bound.skip_binder().trait_ref;
            self.definition(id, "public type", bound.def_id);
            let Search { types, packages, .. } = self.search(bound.args);
            for item in types { self.add(id, "public type", item, &packages); }
        }
    }

    /// Each library that a `#[link]` line names. It is loaded with the program and can run code then, also when no declaration stands in the block.
    fn libraries(&mut self) {
        for library in self.tcx.native_libraries(LOCAL_CRATE) {
            let block = library.foreign_module.and_then(|block| block.as_local()).unwrap_or(CRATE_DEF_ID);
            self.add(block, "link", library.name.to_string(), &BTreeSet::new());
        }
    }

    /// An associated type of a trait can stand without a type of its own.
    fn has_type(&self, id: LocalDefId) -> bool { self.tcx.trait_of_assoc(id.to_def_id()).is_none() || self.tcx.defaultness(id).has_value() }

    /// Every typed body: functions, closures, constants, statics and array lengths.
    fn bodies(&mut self) {
        for owner in self.tcx.hir_body_owners() {
            match self.tcx.thir_body(owner) {
                Ok((body, root)) => {
                    let body = body.borrow();
                    let mut reader = Body { uses: self, owner, thir: &body };
                    for parameter in reader.thir.params.iter() {
                        reader.uses.ty(owner, "type", parameter.ty);
                        if let Some(pattern) = &parameter.pat { reader.visit_pat(pattern); }
                    }
                    let root = &reader.thir[root];
                    reader.visit_expr(root);
                }
                Err(_) => self.add(owner, "unreadable", "-".to_owned(), &BTreeSet::new()),
            }
        }
    }
}

/// Collects what a type, a constant or a list of type arguments holds of outside packages.
struct Search<'a, 'tcx> {
    uses: &'a Uses<'tcx>,
    types: BTreeSet<String>,
    packages: BTreeSet<String>,
    opened: Vec<DefId>,
    closed: Vec<Ty<'tcx>>,
}

impl Search<'_, '_> {
    fn reach(&mut self, id: DefId) -> bool {
        let outside = self.uses.outside(id);
        if outside { self.packages.insert(self.uses.tcx.crate_name(id.krate).to_string()); }
        outside
    }
}

impl<'tcx> TypeVisitor<TyCtxt<'tcx>> for Search<'_, 'tcx> {
    fn visit_ty(&mut self, ty: Ty<'tcx>) {
        if self.closed.contains(&ty) { return; }
        let outside = match *ty.kind() {
            ty::Adt(adt, _) => self.reach(adt.did()),
            ty::FnDef(id, _) | ty::Foreign(id) => self.reach(id),
            ty::Alias(_, alias) => {
                let id = match alias.kind {
                    ty::AliasTyKind::Projection { def_id } => def_id.into(),
                    ty::AliasTyKind::Inherent { def_id } => def_id.into(),
                    ty::AliasTyKind::Opaque { def_id } => def_id.into(),
                    ty::AliasTyKind::Free { def_id } => def_id.into(),
                };
                // `impl Trait` hides a type: look at what stands behind it.
                if matches!(alias.kind, ty::AliasTyKind::Opaque { .. }) && !self.opened.contains(&id) {
                    self.opened.push(id);
                    self.uses.tcx.type_of(id).instantiate(self.uses.tcx, alias.args).skip_norm_wip().visit_with(self);
                }
                self.reach(id)
            }
            ty::Dynamic(bounds, _) => {
                let mut outside = false;
                for bound in bounds.iter() {
                    outside |= match bound.skip_binder() {
                        ty::ExistentialPredicate::Trait(bound) => self.reach(bound.def_id),
                        ty::ExistentialPredicate::Projection(bound) => self.reach(bound.def_id),
                        ty::ExistentialPredicate::AutoTrait(id) => self.reach(id),
                    };
                }
                outside
            }
            _ => false,
        };
        // A function that stands for a value gives its result to whoever starts it.
        if let ty::FnDef(id, args) = *ty.kind() && !outside && !self.opened.contains(&id) {
            self.opened.push(id);
            self.uses.tcx.fn_sig(id).instantiate(self.uses.tcx, args.skip_binder()).skip_norm_wip().skip_binder().visit_with(self);
        }
        if outside { self.types.insert(self.uses.text(ty)); }
        // The printed form of an outside type holds its arguments already.
        let types = outside.then(|| self.types.clone());
        ty.super_visit_with(self);
        if let Some(types) = types { self.types = types; }
    }

    fn visit_const(&mut self, value: ty::Const<'tcx>) {
        if let ty::ConstKind::Alias(_, constant) = value.kind() {
            let id = match constant.kind {
                ty::AliasConstKind::Projection { def_id } => def_id.into(),
                ty::AliasConstKind::InherentSelf { def_id } | ty::AliasConstKind::InherentImpl { def_id } => def_id.into(),
                ty::AliasConstKind::Free { def_id } => def_id.into(),
                ty::AliasConstKind::Anon { def_id } => def_id.into(),
            };
            self.reach(id);
        }
        value.super_visit_with(self);
    }
}

/// Every path that the source or a macro writes: imports, types, traits, constants, functions.
struct Names<'a, 'tcx> {
    uses: &'a mut Uses<'tcx>,
}

impl<'tcx> HirVisitor<'tcx> for Names<'_, 'tcx> {
    type NestedFilter = nested_filter::All;

    fn maybe_tcx(&mut self) -> TyCtxt<'tcx> { self.uses.tcx }

    fn visit_path(&mut self, path: &rustc_hir::Path<'tcx>, id: rustc_hir::HirId) {
        let owner = id.owner.def_id;
        let exported = self.uses.tcx.def_kind(owner) == DefKind::Use && self.uses.tcx.visibility(owner).is_public();
        if let Res::Def(_, item) = path.res {
            self.uses.definition(owner, if exported { "public name" } else { "name" }, item);
        }
        intravisit::walk_path(self, path);
    }

    fn visit_item(&mut self, item: &'tcx rustc_hir::Item<'tcx>) {
        if let rustc_hir::ItemKind::ExternCrate(..) = item.kind {
            if let Some(krate) = self.uses.tcx.extern_mod_stmt_cnum(item.owner_id.def_id) {
                let exported = self.uses.tcx.visibility(item.owner_id.def_id).is_public();
                self.uses.definition(item.owner_id.def_id, if exported { "public name" } else { "name" }, krate.as_def_id());
            }
        }
        intravisit::walk_item(self, item);
    }
}

struct Body<'a, 'thir, 'tcx> {
    uses: &'a mut Uses<'tcx>,
    owner: LocalDefId,
    thir: &'thir thir::Thir<'tcx>,
}

impl<'thir, 'tcx: 'thir> ThirVisitor<'thir, 'tcx> for Body<'_, 'thir, 'tcx> {
    fn thir(&self) -> &'thir thir::Thir<'tcx> { self.thir }

    fn visit_expr(&mut self, expr: &'thir thir::Expr<'tcx>) {
        let at = self.owner;
        self.uses.ty(at, "type", expr.ty);
        match &expr.kind {
            ExprKind::NamedConst { def_id, args, .. } => {
                self.uses.definition(at, "constant", *def_id);
                let packages = self.uses.search(*args).packages;
                if !packages.is_empty() {
                    let item = self.uses.with_args(*def_id, args);
                    self.uses.add(at, "constant", item, &packages);
                }
            }
            ExprKind::StaticRef { def_id, .. } | ExprKind::ThreadLocalRef(def_id) => {
                self.uses.foreign(at, *def_id);
                self.uses.definition(at, "static", *def_id);
            }
            ExprKind::Adt(value) => {
                let variant = value.adt_def.variant(value.variant_index);
                self.uses.definition(at, "built", variant.def_id);
                self.uses.bounds(at, value.adt_def.did(), value.args);
            }
            ExprKind::Field { lhs, variant_index, name } => {
                if let ty::Adt(adt, _) = self.thir[*lhs].ty.kind() {
                    let field = adt.variant(*variant_index).fields[*name].did;
                    self.uses.definition(at, "field", field);
                }
            }
            ExprKind::PointerCoercion { source, .. } | ExprKind::Cast { source } => {
                // An array that becomes a slice runs no code. Everything else, `&dyn Trait` above all, counts.
                let from = self.thir[*source].ty;
                let mut packages = self.uses.search(from).packages;
                packages.append(&mut self.uses.search(expr.ty).packages);
                if !packages.is_empty() && !matches!(expr.ty.peel_refs().kind(), ty::Slice(_)) {
                    let mut item = format!("{} as {}", self.uses.text(from), self.uses.text(expr.ty));
                    if from.has_param() { item.push_str(" with a type parameter"); }
                    self.uses.add(at, "cast", item, &packages);
                }
            }
            ExprKind::InlineAsm(_) => self.uses.add(at, "assembly", "-".to_owned(), &BTreeSet::new()),
            _ => {}
        }
        thir::visit::walk_expr(self, expr);
    }

    fn visit_pat(&mut self, pattern: &'thir thir::Pat<'tcx>) {
        self.uses.ty(self.owner, "type", pattern.ty);
        let fields = match &pattern.kind {
            thir::PatKind::Variant { adt_def, variant_index, subpatterns, .. } => {
                let variant = adt_def.variant(*variant_index);
                self.uses.definition(self.owner, "variant", variant.def_id);
                Some((variant, subpatterns))
            }
            thir::PatKind::Leaf { subpatterns } => match pattern.ty.kind() {
                ty::Adt(adt, _) if !adt.is_enum() => Some((adt.non_enum_variant(), subpatterns)),
                _ => None,
            },
            _ => None,
        };
        if let Some((variant, parts)) = fields {
            for part in parts { self.uses.definition(self.owner, "field", variant.fields[part.field].did); }
        }
        thir::visit::walk_pat(self, pattern);
    }
}

fn main() -> ExitCode {
    let mut arguments: Vec<String> = std::env::args().collect();
    // Cargo calls a wrapper as `<wrapper> <rustc> <arguments>`.
    if arguments.get(1).is_some_and(|first| first.ends_with("rustc")) { arguments.remove(1); }
    // Cargo's question for the version and the target settings: no crate to read.
    let reads = arguments.iter().any(|argument| argument.ends_with(".rs"));
    rustc_driver::catch_with_exit_code(move || {
        if reads { rustc_driver::run_compiler(&arguments, &mut Record); }
        else { rustc_driver::run_compiler(&arguments, &mut rustc_driver::TimePassesCallbacks::default()); }
    })
}
