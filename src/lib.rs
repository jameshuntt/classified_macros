//! `#[derive(Classified)]` for the [`classified`](https://crates.io/crates/classified) crate.
//!
//! Use it through `classified` with the `derive` feature; this crate is the
//! implementation and has no API of its own beyond the derive.
//!
//! Applied to a struct with named fields, the derive generates:
//!
//! * a `Drop` impl that zeroizes every field, so each field type must
//!   implement `zeroize::Zeroize`;
//! * a `Debug` impl that prints every field as `[REDACTED]`;
//! * a `<Name>View<'view>` struct with a `pub` reference to each field;
//! * an inherent `expose(&self, op)` that lends that view to a closure, and
//!   an impl of `classified::Expose` doing the same.
//!
//! A field marked `#[classified(public)]` is not a secret: it is printed as
//! usual, left alone on drop, and still present in the view.
//!
//! ```ignore
//! use classified::Classified;
//!
//! #[derive(Classified)]
//! pub struct Wallet {
//!     seed: [u8; 32],
//!     passphrase: String,
//!     #[classified(public)]
//!     label: String,
//! }
//! ```
//!
//! Generic structs are supported; put the `Zeroize` bound on the struct's own
//! generics, since a `Drop` impl cannot add bounds the struct does not have.
//!
//! The generated code names the `classified` crate. When your crate knows it
//! under another name, or through another crate that re-exports it, say where:
//! `#[classified(crate = other_name)]` on the struct.
//!
//! What cannot be derived is refused at the place it is written, and all
//! mistakes in one struct are reported together:
//!
//! ```text
//! error: expected `public`: a field is secret unless it is marked `#[classified(public)]`
//! ```

#![forbid(unsafe_code)]
#![deny(missing_docs)]

use proc_macro::TokenStream;
use proc_macro2::{Span, TokenStream as TokenStream2};
use quote::{format_ident, quote, quote_spanned};
use syn::ext::IdentExt;
use syn::meta::ParseNestedMeta;
use syn::spanned::Spanned;
use syn::{
    parse_macro_input, parse_quote, parse_quote_spanned, Attribute, Data, DeriveInput, Error, Fields, GenericParam, Ident, Lifetime,
    LifetimeParam, Meta, Path, Result, Type, WhereClause,
};

/// See the crate documentation.
///
/// Standard: none; `docs/STANDARDS.md`.
///
/// Test: `lib.rs::every_mistake_of_one_struct_is_reported`,
/// `lib.rs::an_attribute_that_does_nothing_is_a_warning`,
/// `lib.rs::only_a_struct_with_named_fields_is_accepted`,
/// `lib.rs::the_crate_path_replaces_the_name_everywhere`.
#[proc_macro_derive(Classified, attributes(classified))]
pub fn derive_classified(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    expand(input).unwrap_or_else(Error::into_compile_error).into()
}

struct Field {
    ident: Ident,
    ty: Type,
    public: bool,
}

/// The errors found so far, so that one compilation shows all of them.
#[derive(Default)]
struct Errors {
    all: Option<Error>,
    /// What is written and does nothing. 0.1.1 accepted it, so it is a warning and no error.
    idle: Vec<Error>,
}

impl Errors {
    fn push(&mut self, error: Error) {
        match &mut self.all {
            Some(all) => all.combine(error),
            None => self.all = Some(error),
        }
    }

    /// Hands every entry of every `#[classified(..)]` in `attrs` to `entry`. An attribute without
    /// an entry says nothing: `#[classified()]` is reported as idle with `expected`, and
    /// `#[classified]` is refused with it. What `idle` holds of an attribute that cannot be read
    /// is reported as idle too.
    fn read(
        &mut self,
        attrs: &[Attribute],
        expected: &str,
        idle: impl Fn(&Attribute) -> bool,
        mut entry: impl FnMut(&ParseNestedMeta) -> Result<()>,
    ) {
        for attr in attrs.iter().filter(|a| a.path().is_ident("classified")) {
            let read = match &attr.meta {
                Meta::List(list) if !list.tokens.is_empty() => attr.parse_nested_meta(|meta| entry(&meta)),
                _ => Err(Error::new_spanned(attr, expected)),
            };
            match read {
                Ok(()) => {}
                Err(error) if idle(attr) => self.idle.push(error),
                Err(error) => self.push(error),
            }
        }
    }

    /// One warning for each idle attribute, at its place. A derive cannot write a warning on stable
    /// Rust; the use of something deprecated is one.
    fn warnings(&self) -> TokenStream2 {
        let each = self.idle.iter().flat_map(|errors| errors.clone()).map(|error| {
            let note = error.to_string();
            // With the span of the caller: the compiler leaves this lint out in what a derive wrote.
            quote_spanned! { error.span() =>
                const _: () = {
                    #[deprecated(note = #note)]
                    #[allow(non_upper_case_globals)]
                    const classified_attribute: () = ();
                    classified_attribute
                };
            }
        });
        quote! { #(#each)* }
    }
}

/// Whether an attribute was accepted by 0.1.1, which looked at none on the struct and took an empty
/// list on a field. `crate` is a word of this version, so a mistake after it is refused.
fn idle_on_the_struct(attr: &Attribute) -> bool {
    match &attr.meta {
        Meta::List(list) => list.tokens.clone().into_iter().next().map_or(true, |first| first.to_string() != "crate"),
        _ => true,
    }
}

fn idle_on_a_field(attr: &Attribute) -> bool {
    matches!(&attr.meta, Meta::List(list) if list.tokens.is_empty())
}

const ON_A_FIELD: &str = "expected `public`: a field is secret unless it is marked `#[classified(public)]`";
const ON_THE_STRUCT: &str = "expected `crate = path`; `public` goes on a field";

fn expand(input: DeriveInput) -> Result<TokenStream2> {
    let name = &input.ident;
    let vis = &input.vis;
    let named = match &input.data {
        Data::Struct(data) => match &data.fields {
            Fields::Named(fields) => &fields.named,
            _ => return Err(Error::new_spanned(name, "`Classified` needs a struct with named fields")),
        },
        _ => return Err(Error::new_spanned(name, "`Classified` can only be derived for a struct")),
    };

    let mut errors = Errors::default();
    let mut root: Option<Path> = None;
    errors.read(&input.attrs, ON_THE_STRUCT, idle_on_the_struct, |meta| {
        if !meta.path.is_ident("crate") {
            return Err(meta.error(ON_THE_STRUCT));
        }
        if root.replace(meta.value()?.parse()?).is_some() {
            return Err(meta.error("`crate` is given twice"));
        }
        Ok(())
    });

    let mut fields = Vec::new();
    for field in named {
        let mut public = false;
        let mut twice = Vec::new();
        errors.read(&field.attrs, ON_A_FIELD, idle_on_a_field, |meta| {
            if !meta.path.is_ident("public") {
                return Err(meta.error(ON_A_FIELD));
            }
            if std::mem::replace(&mut public, true) {
                twice.push(meta.error("`public` is given twice"));
            }
            Ok(())
        });
        errors.idle.append(&mut twice);
        fields.push(Field { ident: field.ident.clone().expect("named field"), ty: field.ty.clone(), public });
    }
    if fields.is_empty() {
        errors.push(Error::new_spanned(name, "`Classified` needs at least one field"));
    }
    let warnings = errors.warnings();
    if let Some(errors) = errors.all {
        return Err(errors);
    }

    let root = root.unwrap_or_else(|| parse_quote!(::classified));
    // `r#type` is the field `type`: a raw name prints without its `r#`, as `derive(Debug)` does.
    let name_str = name.unraw().to_string();
    let view_name = format_ident!("{name}View");
    // Any name that the struct's own lifetimes do not have.
    let mut view_lt = Lifetime::new("'view", Span::call_site());
    while input.generics.lifetimes().any(|l| l.lifetime.ident == view_lt.ident) {
        view_lt = Lifetime::new(&format!("'_{}", view_lt.ident), Span::call_site());
    }

    let (impl_generics, ty_generics, where_clause) = input.generics.split_for_impl();

    let mut view_generics = input.generics.clone();
    view_generics.params.insert(0, GenericParam::Lifetime(LifetimeParam::new(view_lt.clone())));
    let (view_impl_generics, view_ty_generics, view_where) = view_generics.split_for_impl();

    // Debug may ask more of the public field types than the struct does.
    let mut debug_where: WhereClause = where_clause.cloned().unwrap_or_else(|| parse_quote!(where));
    for field in fields.iter().filter(|f| f.public) {
        let ty = &field.ty;
        // At the type, so that a type without `Debug` is what the compiler points at.
        debug_where.predicates.push(parse_quote_spanned!(ty.span() => #ty: ::core::fmt::Debug));
    }

    let idents: Vec<&Ident> = fields.iter().map(|f| &f.ident).collect();
    let tys: Vec<&Type> = fields.iter().map(|f| &f.ty).collect();
    let field_docs: Vec<String> = idents.iter().map(|i| format!("A borrow of `{i}`.")).collect();
    let view_doc = format!("A borrow of every field of [`{name_str}`], lent to an `expose` closure.");

    let debug_fields = fields.iter().map(|f| {
        let ident = &f.ident;
        let label = ident.unraw().to_string();
        if f.public {
            quote! { .field(#label, &self.#ident) }
        } else {
            quote! { .field(#label, &::core::format_args!("[REDACTED]")) }
        }
    });
    let zeroize_fields = fields.iter().filter(|f| !f.public).map(|f| {
        let ident = &f.ident;
        // At the type, so that a type without `Zeroize` is what the compiler points at.
        // Only the place: `self` is this method's, also when a macro of the caller wrote the type.
        quote_spanned! { f.ty.span().resolved_at(Span::call_site()) => #root::zeroize::Zeroize::zeroize(&mut self.#ident); }
    });

    Ok(quote! {
        #warnings

        #[doc = #view_doc]
        #vis struct #view_name #view_impl_generics #view_where {
            #( #[doc = #field_docs] pub #idents: &#view_lt #tys, )*
        }

        impl #impl_generics #name #ty_generics #where_clause {
            /// Lend a view of every field to `op` for the duration of the call.
            #vis fn expose<__R>(
                &self,
                op: impl for<#view_lt> ::core::ops::FnOnce(#view_name #view_ty_generics) -> __R,
            ) -> __R {
                op(#view_name { #( #idents: &self.#idents, )* })
            }
        }

        impl #impl_generics #root::Expose for #name #ty_generics #where_clause {
            type View<#view_lt> = #view_name #view_ty_generics where Self: #view_lt;

            fn expose<'__s, __R>(&'__s self, op: impl ::core::ops::FnOnce(Self::View<'__s>) -> __R) -> __R {
                op(#view_name { #( #idents: &self.#idents, )* })
            }
        }

        impl #impl_generics ::core::fmt::Debug for #name #ty_generics #debug_where {
            fn fmt(&self, f: &mut ::core::fmt::Formatter<'_>) -> ::core::fmt::Result {
                f.debug_struct(#name_str) #(#debug_fields)* .finish()
            }
        }

        impl #impl_generics ::core::ops::Drop for #name #ty_generics #where_clause {
            fn drop(&mut self) {
                #(#zeroize_fields)*
            }
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn messages(input: DeriveInput) -> Vec<String> {
        expand(input).unwrap_err().into_iter().map(|e| e.to_string()).collect()
    }

    #[test]
    fn every_mistake_of_one_struct_is_reported() {
        let found = messages(parse_quote! {
            #[classified(public)]
            struct Wallet {
                #[classified(secret)]
                seed: [u8; 32],
                #[classified(public)]
                label: String,
                #[classified]
                one: String,
                #[classified(shown)]
                two: String,
            }
        });
        assert_eq!(found, [ON_A_FIELD, ON_A_FIELD, ON_A_FIELD]);
    }

    /// 0.1.1 accepted these, so a struct that has one goes on compiling, and the compiler says so.
    #[test]
    fn an_attribute_that_does_nothing_is_a_warning() {
        let written = expand(parse_quote! {
            #[classified(public)]
            #[classified("anything")]
            struct Wallet {
                #[classified(public, public)]
                label: String,
                #[classified()]
                seed: String,
            }
        });
        let written = written.unwrap().to_string();
        assert_eq!(written.matches("deprecated").count(), 4, "{written}");
        assert_eq!(written.matches(ON_THE_STRUCT).count(), 1, "{written}");
        assert!(written.contains(ON_A_FIELD) && written.contains("`public` is given twice"), "{written}");
        assert!(written.contains("\"[REDACTED]\""), "`seed` is a secret as before: {written}");
    }

    #[test]
    fn only_a_struct_with_named_fields_is_accepted() {
        let named = "`Classified` needs a struct with named fields";
        assert_eq!(messages(parse_quote! { struct Key([u8; 32]); }), [named]);
        assert_eq!(messages(parse_quote! { struct Key; }), [named]);
        assert_eq!(messages(parse_quote! { struct Key {} }), ["`Classified` needs at least one field"]);
        assert_eq!(messages(parse_quote! { enum Key { A } }), ["`Classified` can only be derived for a struct"]);
        assert_eq!(messages(parse_quote! { union Key { a: u8 } }), ["`Classified` can only be derived for a struct"]);
    }

    #[test]
    fn the_crate_path_replaces_the_name_everywhere() {
        let input: DeriveInput = parse_quote! { #[classified(crate = crate::vault)] struct Key { a: u8 } };
        let written = expand(input).unwrap().to_string();
        assert!(written.contains("crate :: vault :: Expose") && written.contains("crate :: vault :: zeroize"));
        assert!(!written.contains(":: classified"), "{written}");
        let twice: DeriveInput = parse_quote! { #[classified(crate = a, crate = b)] struct Key { a: u8 } };
        assert_eq!(messages(twice), ["`crate` is given twice"]);
    }
}

/// The guide's examples, compiled and run.
#[cfg(doctest)]
#[doc = include_str!("../GUIDE.md")]
struct Guide;
