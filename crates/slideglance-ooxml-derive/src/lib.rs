//! `#[derive(Ooxml)]`: turns per-field schema bindings into an OOXML codec and a binding table.
//!
//! On a struct: `#[ooxml(ct = "a:CT_Name")]`, and on each field one of
//! `#[ooxml(attr = "name")]`, `#[ooxml(child = "a:name")]`, `#[ooxml(child = "a:name", simple)]`,
//! `#[ooxml(choice)]`, `#[ooxml(text)]` (the element's own text content) or `#[ooxml(unknown)]`, with `required` added where the schema requires
//! the value. A field's type is `Option<T>` or `Vec<T>`, with `T` a `Box` for a child
//! element so a struct's size does not grow with the tree under it; a required value
//! is still an `Option`, so input that lacks it reads and `missing_required` reports it.
//! On an enum: `#[ooxml(choice)]`, and on each single-field variant `#[ooxml(child = "a:name")]`
//! or `#[ooxml(child = "a:name", simple)]`. Complex variants may share an element name
//! (`c16:filteredLitCache` is three types): such an element reads as the first of them
//! whose type declares every child element it holds. A variant
//! `#[ooxml(child = "p:oleObj", extension)]` holds a `ProductElement`: an element of a product's
//! schema at a position where any namespace's element may stand, read with the product's
//! codec the reader carries and bound through the product's `ExtensionSet`.
//!
//! A simple element takes `value_attr = "val"` where producers hold its value in that attribute
//! instead of text, as PowerPoint writes `<cx:binCount val="5"/>`: it reads either form and
//! writes the attribute.
//!
//! Both forms also implement `Eq` and assert it of every field's type, so a bound type never
//! holds a bare float (an `xsd:double` is `XsdDouble`, whose equality is total).

use proc_macro::TokenStream;
use proc_macro2::TokenStream as Ts;
use quote::{format_ident, quote, quote_spanned};
use syn::spanned::Spanned;
use syn::{
    Attribute, Data, DataEnum, DataStruct, DeriveInput, Error, Fields, GenericArgument, Ident,
    LitStr, PathArguments, Result, Type, parse_macro_input,
};

#[derive(Default)]
struct Spec {
    ct: Option<String>,
    attr: Option<String>,
    child: Option<String>,
    simple: bool,
    value_attr: Option<String>,
    choice: bool,
    unknown: bool,
    required: bool,
    text: bool,
    extension: bool,
    extension_point: Option<String>,
}

fn spec(attrs: &[Attribute]) -> Result<Spec> {
    let mut s = Spec::default();
    for a in attrs.iter().filter(|a| a.path().is_ident("ooxml")) {
        a.parse_nested_meta(|m| {
            if m.path.is_ident("ct") {
                s.ct = Some(m.value()?.parse::<LitStr>()?.value());
            } else if m.path.is_ident("attr") {
                s.attr = Some(m.value()?.parse::<LitStr>()?.value());
            } else if m.path.is_ident("child") {
                s.child = Some(m.value()?.parse::<LitStr>()?.value());
            } else if m.path.is_ident("simple") {
                s.simple = true;
            } else if m.path.is_ident("value_attr") {
                s.value_attr = Some(m.value()?.parse::<LitStr>()?.value());
            } else if m.path.is_ident("choice") {
                s.choice = true;
            } else if m.path.is_ident("unknown") {
                s.unknown = true;
            } else if m.path.is_ident("text") {
                s.text = true;
            } else if m.path.is_ident("required") {
                s.required = true;
            } else if m.path.is_ident("extension") {
                s.extension = true;
            } else if m.path.is_ident("extension_point") {
                s.extension_point = Some(m.value()?.parse::<LitStr>()?.value());
            } else {
                return Err(m.error("unknown ooxml key"));
            }
            Ok(())
        })?;
        if s.value_attr.is_some() && !s.simple {
            return Err(Error::new_spanned(a, "value_attr needs simple"));
        }
    }
    Ok(s)
}

/// `Some("name")` or `None`, as tokens, for a spec's value attribute.
fn value_attr_tokens(s: &Spec) -> Ts {
    match &s.value_attr {
        Some(v) => quote!(Some(#v)),
        None => quote!(None),
    }
}

#[derive(Clone, Copy, PartialEq)]
enum Card {
    Opt,
    Many,
}

fn card(ty: &Type) -> Result<(Card, Type)> {
    if let Type::Path(p) = ty
        && let Some(seg) = p.path.segments.last()
        && let PathArguments::AngleBracketed(args) = &seg.arguments
        && let Some(GenericArgument::Type(inner)) = args.args.first()
    {
        if seg.ident == "Option" {
            return Ok((Card::Opt, inner.clone()));
        }
        if seg.ident == "Vec" {
            return Ok((Card::Many, inner.clone()));
        }
    }
    Err(Error::new_spanned(
        ty,
        "a bound field is Option<T> or Vec<T>",
    ))
}

/// A type's name as the binding table records it: its path with the spacing
/// `quote` puts between tokens removed (`units::Emu`, `Box<Shape>`).
fn type_name(ty: &Type) -> String {
    quote!(#ty).to_string().replace(' ', "")
}

/// `uri == uri_of(prefix) && local == name` for an `"a:name"` or `"name"` literal.
fn name_test(qname: &str, uri: Ts, local: Ts) -> Ts {
    match qname.split_once(':') {
        Some((p, l)) => quote! { (::slideglance_ooxml::uri_of(#p) == Some(#uri) && #local == #l) },
        None => quote! { (#uri.is_empty() && #local == #qname) },
    }
}

/// `impl Eq for #name`, with an assertion that every field type is `Eq`: a bound type is
/// compared with `==` (a deck with itself, a build with the one before), which is total only
/// while no field holds a bare float, so a field typed `f64` fails to compile at that field.
fn total_eq(name: &Ident, types: &[&Type]) -> Ts {
    let asserts = types.iter().map(|ty| {
        quote_spanned! { ty.span()=> __field_is_eq::<#ty>(); }
    });
    quote! {
        impl ::core::cmp::Eq for #name {}
        const _: () = {
            fn __field_is_eq<T: ::core::cmp::Eq + ?Sized>() {}
            #[allow(dead_code)]
            fn __fields_are_eq() {
                #(#asserts)*
            }
        };
    }
}

#[proc_macro_derive(Ooxml, attributes(ooxml))]
pub fn derive(input: TokenStream) -> TokenStream {
    let input = parse_macro_input!(input as DeriveInput);
    let out = match &input.data {
        Data::Struct(s) => derive_struct(&input, s),
        Data::Enum(e) => derive_enum(&input, e),
        Data::Union(_) => Err(Error::new_spanned(&input.ident, "unions are not supported")),
    };
    out.unwrap_or_else(|e| e.to_compile_error()).into()
}

fn derive_struct(input: &DeriveInput, data: &DataStruct) -> Result<Ts> {
    let name = &input.ident;
    let rust = name.to_string();
    let ct = spec(&input.attrs)?
        .ct
        .ok_or_else(|| Error::new_spanned(name, "missing #[ooxml(ct = ...)]"))?;
    let Fields::Named(fields) = &data.fields else {
        return Err(Error::new_spanned(name, "named fields required"));
    };

    let mut decls = Vec::new();
    let mut attr_arms = Vec::new();
    let mut child_arms = Vec::new();
    let mut declares: Vec<Ts> = Vec::new();
    let mut writes_attr = Vec::new();
    let mut writes_child = Vec::new();
    let mut missing = Vec::new();
    let mut walks = Vec::new();
    let mut bindings = Vec::new();
    let mut unknown_field = None;
    let mut child_index: u16 = 0;
    let mut field_ids = Vec::new();
    let mut text_field: Option<Ident> = None;

    let field_types: Vec<&Type> = fields.named.iter().map(|f| &f.ty).collect();
    let eq = total_eq(name, &field_types);
    for f in &fields.named {
        let id = f
            .ident
            .clone()
            .ok_or_else(|| Error::new_spanned(f, "named field"))?;
        let field_name = id.to_string();
        let tmp = format_ident!("__{}", id);
        let s = spec(&f.attrs)?;
        if s.unknown {
            unknown_field = Some(id.clone());
            continue;
        }
        field_ids.push(id.clone());
        if s.text {
            text_field = Some(id.clone());
            decls.push(quote! { let mut #tmp: Option<String> = None; });
            bindings.push(quote! { ::slideglance_ooxml::FieldBinding { field: #field_name, kind: ::slideglance_ooxml::FieldKind::Text, xml: "", required: false, choice: None, element: None, value: "String", many: false, value_attr: None } });
            continue;
        }
        let (c, inner) = card(&f.ty)?;
        let required = s.required;
        let value_name = type_name(&inner);
        if let Some(an) = &s.attr {
            let test = name_test(an, quote!(a.uri.as_str()), quote!(a.local.as_str()));
            decls.push(quote! { let mut #tmp: Option<#inner> = None; });
            attr_arms.push(quote! {
                if #test {
                    match <#inner as ::slideglance_ooxml::Value>::parse(&a.value) {
                        Ok(v) => {
                            #tmp = Some(v);
                            continue;
                        }
                        Err(e) => unknown.rejected.push(format!("@{}={:?}: {}", #an, a.value, e)),
                    }
                }
            });
            writes_attr.push(quote! { if let Some(v) = &self.#id { w.attr(#an, &::slideglance_ooxml::Value::format(v)); } });
            if required {
                missing.push(
                    quote! { if self.#id.is_none() { out.push(format!("{}@{}", #ct, #an)); } },
                );
            }
            bindings.push(quote! { ::slideglance_ooxml::FieldBinding { field: #field_name, kind: ::slideglance_ooxml::FieldKind::Attribute, xml: #an, required: #required, choice: None, element: None, value: #value_name, many: false, value_attr: None } });
            continue;
        }
        let idx = child_index;
        child_index += 1;
        if let Some(cn) = &s.child {
            declares.push(name_test(cn, quote!(uri), quote!(local)));
        } else if s.choice {
            declares.push(quote! { <#inner as ::slideglance_ooxml::Choice>::matches(uri, local) });
        }
        let va = value_attr_tokens(&s);
        let (test, read_one, write_one, check_one, kind, xml_name, choice_binding, element, value) =
            if let Some(cn) = &s.child {
                let test = name_test(cn, quote!(s.uri.as_str()), quote!(s.local.as_str()));
                if s.simple {
                    let write = match &s.value_attr {
                        Some(va) => {
                            quote! { c.simple_attr(#cn, #va, &::slideglance_ooxml::Value::format(v)); }
                        }
                        None => quote! { c.simple(#cn, &::slideglance_ooxml::Value::format(v)); },
                    };
                    (
                        // A simple element has no attributes to read but its value attribute;
                        // one carrying another is kept whole as an opaque fragment so nothing
                        // is lost.
                        quote! { #test && ::slideglance_ooxml::simple_start(&s, #va) },
                        quote! { { let t = ::slideglance_ooxml::simple_text(r, &s, #cn, #va)?; <#inner as ::slideglance_ooxml::Value>::parse(&t).map_err(|e| ::slideglance_ooxml::bad_value(#cn, &t, &e))? } },
                        quote! { { let mut c = w.child(); #write c } },
                        quote! { let _ = v; },
                        quote!(::slideglance_ooxml::FieldKind::Child),
                        cn.clone(),
                        quote!(None),
                        quote!(None),
                        value_name.clone(),
                    )
                } else {
                    (
                        test,
                        quote! { <#inner as ::slideglance_ooxml::Element>::read(r, &s)? },
                        quote! { { let mut c = w.child(); ::slideglance_ooxml::Element::write(v, &mut c, #cn); c } },
                        quote! { ::slideglance_ooxml::Element::missing_required(v, out); },
                        quote!(::slideglance_ooxml::FieldKind::Child),
                        cn.clone(),
                        quote!(None),
                        quote!(Some(<#inner as ::slideglance_ooxml::Bound>::binding)),
                        String::new(),
                    )
                }
            } else if s.choice {
                (
                    quote! { <#inner as ::slideglance_ooxml::Choice>::matches_start(&s) },
                    quote! { <#inner as ::slideglance_ooxml::Choice>::read(r, &s)? },
                    quote! { { let mut c = w.child(); ::slideglance_ooxml::Choice::write(v, &mut c); c } },
                    quote! { ::slideglance_ooxml::Choice::missing_required(v, out); },
                    quote!(::slideglance_ooxml::FieldKind::Choice),
                    String::new(),
                    quote!(Some(<#inner as ::slideglance_ooxml::BoundChoice>::binding)),
                    quote!(None),
                    String::new(),
                )
            } else {
                return Err(Error::new_spanned(
                    f,
                    "field needs an #[ooxml(...)] declaration",
                ));
            };
        if !s.simple {
            let walk_one = if s.choice {
                quote! { ::slideglance_ooxml::Choice::walk(v, f); }
            } else {
                quote! { ::slideglance_ooxml::Element::walk(v, f); }
            };
            walks.push(quote! { for v in self.#id.iter() { #walk_one } });
        }
        match c {
            Card::Many => {
                decls.push(quote! { let mut #tmp: Vec<#inner> = Vec::new(); });
                child_arms
                    .push(quote! { if #test { #tmp.push(#read_one); seq.push(#idx); continue; } });
                writes_child
                    .push(quote! { items.push(self.#id.iter().map(|v| #write_one).collect()); });
                missing.push(quote! { for v in &self.#id { #check_one } });
                if required {
                    missing.push(quote! { if self.#id.is_empty() { out.push(format!("{}/{}", #ct, #field_name)); } });
                }
            }
            Card::Opt => {
                decls.push(quote! { let mut #tmp: Option<#inner> = None; });
                child_arms.push(quote! { if #test && #tmp.is_none() { #tmp = Some(#read_one); seq.push(#idx); continue; } });
                writes_child
                    .push(quote! { items.push(self.#id.iter().map(|v| #write_one).collect()); });
                missing.push(quote! { if let Some(v) = &self.#id { #check_one } });
                if required {
                    missing.push(quote! { if self.#id.is_none() { out.push(format!("{}/{}", #ct, #field_name)); } });
                }
            }
        }
        let many = c == Card::Many;
        bindings.push(quote! { ::slideglance_ooxml::FieldBinding { field: #field_name, kind: #kind, xml: #xml_name, required: #required, choice: #choice_binding, element: #element, value: #value, many: #many, value_attr: #va } });
    }
    let unknown =
        unknown_field.ok_or_else(|| Error::new_spanned(name, "missing #[ooxml(unknown)] field"))?;
    let (text_read, text_write, text_present) = match &text_field {
        Some(id) => {
            let tmp = format_ident!("__{}", id);
            (
                quote! { #tmp.get_or_insert_with(String::new).push_str(&t); },
                quote! { if let Some(t) = &self.#id { w.text(t); } },
                quote! { self.#id.as_deref().is_some_and(|t| !t.is_empty()) },
            )
        }
        None => (
            quote! { if !t.trim().is_empty() { return Err(::slideglance_ooxml::unexpected_text(#ct, &t)); } whitespace.push_str(&t); },
            quote! {},
            quote! { false },
        ),
    };
    let finals: Vec<Ts> = field_ids
        .iter()
        .map(|id| {
            let tmp = format_ident!("__{}", id);
            quote! { #id: #tmp }
        })
        .collect();

    Ok(quote! {
        impl ::slideglance_ooxml::Element for #name {
            #[allow(unused_mut, unused_variables)]
            fn read(r: &mut ::slideglance_ooxml::Reader<'_>, start: &::slideglance_ooxml::Start) -> Result<Self, ::slideglance_ooxml::ReadError> {
                #(#decls)*
                let mut unknown = ::slideglance_ooxml::Unknown::default();
                let mut whitespace = String::new();
                for a in &start.attrs {
                    #(#attr_arms)*
                    unknown.attrs.push(a.clone());
                }
                let mut seq: Vec<u16> = Vec::new();
                if !start.empty {
                    loop {
                        match r.next_item()? {
                            ::slideglance_ooxml::Item::End => break,
                            ::slideglance_ooxml::Item::Text(t) => {
                                #text_read
                            }
                            ::slideglance_ooxml::Item::Start(s) => {
                                if s.uri == ::slideglance_ooxml::MC && s.local == "AlternateContent" {
                                    let alt = r.alternate(&s)?;
                                    match alt.choose(|uri: &str, local: &str| false #(|| #declares)*) {
                                        Some(k) => {
                                            let xml = alt.branches[k].raw.xml.clone();
                                            let mut sub = r.branch(xml.as_bytes());
                                            let _ = sub.root()?;
                                            let at = seq.len();
                                            {
                                                let r = &mut sub;
                                                loop {
                                                    match r.next_item()? {
                                                        ::slideglance_ooxml::Item::End => break,
                                                        ::slideglance_ooxml::Item::Text(_) => {}
                                                        ::slideglance_ooxml::Item::Start(s) => {
                                                            #(#child_arms)*
                                                            unknown.children.push((seq.len(), r.capture(&s)?));
                                                        }
                                                    }
                                                }
                                            }
                                            unknown.alternates.push(::slideglance_ooxml::Alternate::new(&alt, k, at, seq.len() - at));
                                        }
                                        None => unknown.children.push((seq.len(), alt.whole)),
                                    }
                                    continue;
                                }
                                #(#child_arms)*
                                unknown.children.push((seq.len(), r.capture(&s)?));
                            }
                        }
                    }
                }
                if !whitespace.is_empty() && seq.is_empty() && unknown.children.is_empty() {
                    unknown.whitespace = Some(whitespace);
                }
                if !unknown.alternates.is_empty() || seq.windows(2).any(|w| w[0] > w[1]) {
                    unknown.order = seq;
                }
                Ok(#name { #(#finals,)* #unknown: unknown })
            }

            #[allow(unused_mut, unused_variables)]
            fn write(&self, w: &mut ::slideglance_ooxml::Writer, name: &str) {
                w.open(name);
                #(#writes_attr)*
                for a in &self.#unknown.attrs { w.unknown_attr(a); }
                let mut items: Vec<Vec<::slideglance_ooxml::Writer>> = Vec::new();
                #(#writes_child)*
                if items.iter().all(Vec::is_empty) && self.#unknown.children.is_empty() && !(#text_present) && self.#unknown.whitespace.is_none() {
                    w.close_empty();
                } else {
                    w.close_start();
                    #text_write
                    if items.iter().all(Vec::is_empty) && self.#unknown.children.is_empty() {
                        if let Some(ws) = &self.#unknown.whitespace { w.text(ws); }
                    }
                    ::slideglance_ooxml::assemble(w, items, &self.#unknown.order, &self.#unknown.children, &self.#unknown.alternates);
                    w.end(name);
                }
            }

            #[allow(unused_variables)]
            fn missing_required(&self, out: &mut Vec<String>) {
                #(#missing)*
            }

            fn walk(&self, f: &mut dyn FnMut(&'static str, &::slideglance_ooxml::Unknown)) {
                f(#ct, &self.#unknown);
                #(#walks)*
            }
        }

        impl ::slideglance_ooxml::Bound for #name {
            fn binding() -> ::slideglance_ooxml::TypeBinding {
                ::slideglance_ooxml::TypeBinding { rust: #rust, ct: #ct, fields: &[#(#bindings),*] }
            }
        }

        #eq
    })
}

fn derive_enum(input: &DeriveInput, data: &DataEnum) -> Result<Ts> {
    let name = &input.ident;
    let rust = name.to_string();
    let point = spec(&input.attrs)?.extension_point;
    let mut tests = Vec::new();
    let mut start_tests = Vec::new();
    let mut reads = Vec::new();
    let mut writes = Vec::new();
    let mut checks = Vec::new();
    let mut walks = Vec::new();
    let mut variants = Vec::new();
    let variant_types: Vec<&Type> = data
        .variants
        .iter()
        .flat_map(|v| v.fields.iter().map(|f| &f.ty))
        .collect();
    let eq = total_eq(name, &variant_types);
    // The complex variants of each element name: a name several variants share is read as
    // the variant whose type declares the element's children.
    let mut shared: Vec<(String, Vec<(Ident, Type)>)> = Vec::new();
    for v in &data.variants {
        let s = spec(&v.attrs)?;
        if let (Some(cn), false, false, Fields::Unnamed(u)) =
            (&s.child, s.simple, s.extension, &v.fields)
            && let Some(f) = u.unnamed.first()
        {
            let entry = (v.ident.clone(), f.ty.clone());
            match shared.iter_mut().find(|(n, _)| n == cn) {
                Some((_, list)) => list.push(entry),
                None => shared.push((cn.clone(), vec![entry])),
            }
        }
    }
    for v in &data.variants {
        let s = spec(&v.attrs)?;
        let cn = s
            .child
            .clone()
            .ok_or_else(|| Error::new_spanned(v, "variant needs #[ooxml(child = ...)]"))?;
        let Fields::Unnamed(u) = &v.fields else {
            return Err(Error::new_spanned(v, "one unnamed field"));
        };
        let ty = &u
            .unnamed
            .first()
            .ok_or_else(|| Error::new_spanned(v, "one unnamed field"))?
            .ty;
        let vid = &v.ident;
        tests.push(name_test(&cn, quote!(uri), quote!(local)));
        let test_s = name_test(&cn, quote!(s.uri.as_str()), quote!(s.local.as_str()));
        let va = value_attr_tokens(&s);
        if s.simple {
            start_tests.push(quote! { (#test_s && ::slideglance_ooxml::simple_start(s, #va)) });
        } else {
            start_tests.push(quote! { (#test_s) });
        }
        if s.extension {
            // A product's element at a position any namespace's element may stand at: read
            // with the product's codec the reader carries, else kept as read.
            if s.simple {
                return Err(Error::new_spanned(
                    v,
                    "an extension variant holds an element, not a value",
                ));
            }
            let Some(point) = &point else {
                return Err(Error::new_spanned(
                    v,
                    "an extension variant needs #[ooxml(choice, extension_point = ...)] on its enum",
                ));
            };
            reads.push(quote! { if #test_s { return Ok(#name::#vid(::slideglance_ooxml::read_extension(r, s, #point, #cn)?)); } });
            writes.push(quote! { #name::#vid(v) => v.write(w, #cn), });
            checks.push(quote! { #name::#vid(v) => v.missing_required(out), });
            walks.push(quote! { #name::#vid(v) => v.walk(f), });
            let vname = vid.to_string();
            variants.push(quote! { ::slideglance_ooxml::ChoiceVariant { variant: #vname, xml: #cn, holds: ::slideglance_ooxml::VariantElement::Extension { point: #point }, value: "", value_attr: None } });
            continue;
        }
        if s.simple {
            reads.push(quote! { if #test_s { let t = ::slideglance_ooxml::simple_text(r, s, #cn, #va)?; return Ok(#name::#vid(<#ty as ::slideglance_ooxml::Value>::parse(&t).map_err(|e| ::slideglance_ooxml::bad_value(#cn, &t, &e))?)); } });
            writes.push(match &s.value_attr {
                Some(a) => quote! { #name::#vid(v) => w.simple_attr(#cn, #a, &::slideglance_ooxml::Value::format(v)), },
                None => quote! { #name::#vid(v) => w.simple(#cn, &::slideglance_ooxml::Value::format(v)), },
            });
            checks.push(quote! { #name::#vid(_) => {} });
            walks.push(quote! { #name::#vid(_) => {} });
        } else {
            let group = shared
                .iter()
                .find(|(n, _)| *n == cn)
                .map(|(_, list)| list.as_slice())
                .unwrap_or_default();
            if group.len() > 1 {
                // Read once, by the first variant of the name.
                if group[0].0 == *vid {
                    let tys: Vec<&Type> = group.iter().map(|(_, t)| t).collect();
                    let arms = group.iter().enumerate().map(|(k, (gid, gty))| {
                        let read = quote! { Ok(#name::#gid(<#gty as ::slideglance_ooxml::Element>::read(&mut sub, &start)?)) };
                        if k + 1 == group.len() {
                            quote! { _ => #read, }
                        } else {
                            quote! { #k => #read, }
                        }
                    });
                    reads.push(quote! {
                        if #test_s {
                            let (k, raw) = ::slideglance_ooxml::capture_by_content(r, s, &[#(<#tys as ::slideglance_ooxml::Bound>::binding()),*])?;
                            let mut sub = r.branch(raw.xml.as_bytes());
                            let start = sub.root()?;
                            return match k { #(#arms)* };
                        }
                    });
                }
            } else {
                reads.push(quote! { if #test_s { return Ok(#name::#vid(<#ty as ::slideglance_ooxml::Element>::read(r, s)?)); } });
            }
            writes
                .push(quote! { #name::#vid(v) => ::slideglance_ooxml::Element::write(v, w, #cn), });
            checks.push(quote! { #name::#vid(v) => ::slideglance_ooxml::Element::missing_required(v, out), });
            walks.push(quote! { #name::#vid(v) => ::slideglance_ooxml::Element::walk(v, f), });
        }
        let vname = vid.to_string();
        let (holds, value) = if s.simple {
            (
                quote!(::slideglance_ooxml::VariantElement::Value),
                type_name(ty),
            )
        } else {
            (
                quote!(::slideglance_ooxml::VariantElement::Element(<#ty as ::slideglance_ooxml::Bound>::binding)),
                String::new(),
            )
        };
        variants.push(quote! { ::slideglance_ooxml::ChoiceVariant { variant: #vname, xml: #cn, holds: #holds, value: #value, value_attr: #va } });
    }
    Ok(quote! {
        impl ::slideglance_ooxml::Choice for #name {
            fn matches(uri: &str, local: &str) -> bool { #(#tests)||* }
            fn matches_start(s: &::slideglance_ooxml::Start) -> bool { #(#start_tests)||* }
            fn read(r: &mut ::slideglance_ooxml::Reader<'_>, s: &::slideglance_ooxml::Start) -> Result<Self, ::slideglance_ooxml::ReadError> {
                #(#reads)*
                Err(::slideglance_ooxml::ReadError(format!("<{}> is no variant of {}", s.local, #rust)))
            }
            fn write(&self, w: &mut ::slideglance_ooxml::Writer) {
                match self { #(#writes)* }
            }
            fn missing_required(&self, out: &mut Vec<String>) {
                match self { #(#checks)* }
            }
            fn walk(&self, f: &mut dyn FnMut(&'static str, &::slideglance_ooxml::Unknown)) {
                match self { #(#walks)* }
            }
        }
        impl ::slideglance_ooxml::BoundChoice for #name {
            fn binding() -> ::slideglance_ooxml::ChoiceBinding {
                ::slideglance_ooxml::ChoiceBinding { rust: #rust, variants: &[#(#variants),*] }
            }
        }

        #eq
    })
}
