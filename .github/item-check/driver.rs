//! Records every use of an outside package in one crate, from the compiler's own data after it has worked out all types.
//! Trial for the item check of ADR 0045. It builds nothing that ships.
#![feature(rustc_private)]
extern crate rustc_driver;
extern crate rustc_hir;
extern crate rustc_interface;
extern crate rustc_middle;
extern crate rustc_span;

use std::collections::BTreeSet;
use std::process::ExitCode;

use rustc_driver::{Callbacks, Compilation};
use rustc_hir::def::{DefKind, Res};
use rustc_hir::def_id::{CRATE_DEF_ID, DefId, LocalDefId};
use rustc_hir::intravisit::{self, Visitor as HirVisitor};
use rustc_interface::interface::{Compiler, Config};
use rustc_middle::hir::nested_filter;
use rustc_middle::thir::{self, ExprKind, visit::Visitor as ThirVisitor};
use rustc_middle::ty::print::PrintTraitRefExt as _;
use rustc_middle::ty::{self, Ty, TyCtxt, TypeSuperVisitable, TypeVisitable, TypeVisitor};
use rustc_span::ExpnKind;
use rustc_span::hygiene::LocalExpnId;

/// Crates of the toolchain. Every other crate that is not Kexat's own counts as an outside package.
const TOOLCHAIN: [&str; 3] = ["core", "alloc", "std"];

struct Record;

impl Callbacks for Record {
    fn config(&mut self, config: &mut Config) {
        // The typed bodies stay readable after the analysis has used them.
        config.opts.unstable_opts.no_steal_thir = true;
    }

    fn after_analysis<'tcx>(&mut self, _: &Compiler, tcx: TyCtxt<'tcx>) -> Compilation {
        let mut uses = Uses { tcx, own: own_crates(), found: BTreeSet::new() };
        uses.macros();
        tcx.hir_walk_toplevel_module(&mut Names { uses: &mut uses });
        uses.signatures();
        uses.bodies();
        let name = tcx.crate_name(rustc_hir::def_id::LOCAL_CRATE);
        let mut text = String::new();
        for (place, kind, item) in &uses.found {
            text.push_str(&format!("{place}\t{kind}\t{item}\n"));
        }
        let folder = std::env::var("ITEM_CHECK_OUT").expect("ITEM_CHECK_OUT names the folder for the records");
        std::fs::write(format!("{folder}/{name}.txt"), text).expect("the records can be written");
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
    found: BTreeSet<(String, &'static str, String)>,
}

impl<'tcx> Uses<'tcx> {
    fn outside(&self, id: DefId) -> bool {
        let name = self.tcx.crate_name(id.krate);
        !id.is_local() && !TOOLCHAIN.contains(&name.as_str()) && !self.own.iter().any(|own| own == name.as_str())
    }

    /// The function or item that holds a definition. A closure counts as part of its function.
    fn place(&self, id: LocalDefId) -> String {
        self.path(self.tcx.typeck_root_def_id(id.to_def_id()))
    }

    /// The path of a definition where it is defined, with its crate, whatever name an import gives it.
    fn path(&self, id: DefId) -> String {
        ty::print::with_no_visible_paths!(ty::print::with_resolve_crate_name!(self.tcx.def_path_str(id)))
    }

    fn text(&self, value: impl std::fmt::Display) -> String {
        ty::print::with_no_visible_paths!(ty::print::with_resolve_crate_name!(value.to_string()))
    }

    fn add(&mut self, at: LocalDefId, kind: &'static str, item: String) {
        let place = self.place(at);
        self.found.insert((place, kind, item));
    }

    /// Records a definition when an outside package holds it.
    fn definition(&mut self, at: LocalDefId, kind: &'static str, id: DefId) {
        if self.outside(id) {
            let item = self.path(id);
            self.add(at, kind, item);
        }
    }

    fn mentions(&self, value: impl TypeVisitable<TyCtxt<'tcx>>) -> bool {
        let mut search = Search { uses: self, found: false, opened: Vec::new() };
        value.visit_with(&mut search);
        search.found
    }

    fn ty(&mut self, at: LocalDefId, kind: &'static str, ty: Ty<'tcx>) {
        if self.mentions(ty) {
            let item = self.text(ty);
            self.add(at, kind, item);
        }
    }

    /// Every started macro, also one that leaves nothing behind or that another macro starts.
    fn macros(&mut self) {
        let end = LocalExpnId::fresh_empty().as_u32();
        for number in 1..end {
            let data = LocalExpnId::from_u32(number).expn_data();
            if let (ExpnKind::Macro(..), Some(id)) = (data.kind, data.macro_def_id) {
                let module = data.parent_module.and_then(|module| module.to_def_id().as_local());
                self.definition(module.unwrap_or(CRATE_DEF_ID), "macro", id);
            }
        }
    }

    /// The types of every item, alias and field, and the header of every implementation.
    fn signatures(&mut self) {
        let tcx = self.tcx;
        for id in tcx.iter_local_def_id() {
            match tcx.def_kind(id) {
                DefKind::Fn | DefKind::AssocFn | DefKind::Ctor(..) => {
                    let signature = tcx.fn_sig(id).instantiate_identity().skip_norm_wip().skip_binder();
                    for ty in signature.inputs_and_output { self.ty(id, "type", ty); }
                }
                DefKind::Field | DefKind::TyAlias | DefKind::Const { .. } | DefKind::AssocConst { .. } | DefKind::Static { .. } => {
                    self.ty(id, "type", tcx.type_of(id).instantiate_identity().skip_norm_wip());
                }
                DefKind::Impl { of_trait } => {
                    self.ty(id, "impl for", tcx.type_of(id).instantiate_identity().skip_norm_wip());
                    if of_trait {
                        let header = tcx.impl_trait_ref(id).instantiate_identity().skip_norm_wip();
                        if self.outside(header.def_id) || self.mentions(header.args) {
                            let item = self.text(header.print_only_trait_path());
                            self.add(id, "impl of", item);
                        }
                    }
                }
                DefKind::ForeignMod => self.add(id, "extern block", String::new()),
                _ => {}
            }
        }
    }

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
                Err(_) => self.add(owner, "unreadable", String::new()),
            }
        }
    }
}

/// Looks for an outside definition anywhere inside a type, a constant or a list of type arguments.
struct Search<'a, 'tcx> {
    uses: &'a Uses<'tcx>,
    found: bool,
    opened: Vec<DefId>,
}

impl<'tcx> TypeVisitor<TyCtxt<'tcx>> for Search<'_, 'tcx> {
    fn visit_ty(&mut self, ty: Ty<'tcx>) {
        let tcx = self.uses.tcx;
        let id: Option<DefId> = match *ty.kind() {
            ty::Adt(adt, _) => Some(adt.did()),
            ty::FnDef(id, _) | ty::Foreign(id) => Some(id),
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
                    tcx.type_of(id).instantiate(tcx, alias.args).skip_norm_wip().visit_with(self);
                }
                Some(id)
            }
            ty::Dynamic(bounds, _) => {
                self.found |= bounds.iter().any(|bound| match bound.skip_binder() {
                    ty::ExistentialPredicate::Trait(bound) => self.uses.outside(bound.def_id),
                    ty::ExistentialPredicate::Projection(bound) => self.uses.outside(bound.def_id),
                    ty::ExistentialPredicate::AutoTrait(id) => self.uses.outside(id),
                });
                None
            }
            _ => None,
        };
        self.found |= id.is_some_and(|id| self.uses.outside(id));
        ty.super_visit_with(self);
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
        if let Res::Def(_, item) = path.res {
            self.uses.definition(id.owner.def_id, "name", item);
        }
        intravisit::walk_path(self, path);
    }

    fn visit_item(&mut self, item: &'tcx rustc_hir::Item<'tcx>) {
        if let rustc_hir::ItemKind::ExternCrate(..) = item.kind {
            if let Some(krate) = self.uses.tcx.extern_mod_stmt_cnum(item.owner_id.def_id) {
                self.uses.definition(item.owner_id.def_id, "name", krate.as_def_id());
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
        let (at, tcx) = (self.owner, self.uses.tcx);
        let kind = if matches!(expr.ty.kind(), ty::FnDef(..)) { "call" } else { "type" };
        self.uses.ty(at, kind, expr.ty);
        match &expr.kind {
            ExprKind::NamedConst { def_id, args, .. } => {
                self.uses.definition(at, "constant", *def_id);
                if self.uses.mentions(*args) {
                    let item = self.uses.text(tcx.def_path_str_with_args(*def_id, args));
                    self.uses.add(at, "constant", item);
                }
            }
            ExprKind::StaticRef { def_id, .. } | ExprKind::ThreadLocalRef(def_id) => self.uses.definition(at, "static", *def_id),
            ExprKind::Adt(value) => {
                let variant = value.adt_def.variant(value.variant_index);
                self.uses.definition(at, "built", variant.def_id);
            }
            ExprKind::Field { lhs, variant_index, name } => {
                if let ty::Adt(adt, _) = self.thir[*lhs].ty.kind() {
                    let field = adt.variant(*variant_index).fields[*name].did;
                    self.uses.definition(at, "field", field);
                }
            }
            ExprKind::PointerCoercion { source, .. } | ExprKind::Cast { source } => {
                let from = self.thir[*source].ty;
                if self.uses.mentions(from) || self.uses.mentions(expr.ty) {
                    let item = format!("{} as {}", self.uses.text(from), self.uses.text(expr.ty));
                    self.uses.add(at, "cast", item);
                }
            }
            ExprKind::InlineAsm(_) => self.uses.add(at, "assembly", String::new()),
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
