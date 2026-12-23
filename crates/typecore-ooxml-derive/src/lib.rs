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
//! Both forms also implement `Eq`, which every value and element a field holds must be, so a
//! bound type never holds a bare float (an `xsd:double` is `XsdDouble`, whose equality is total).
//!
//! What is written for a type is its binding table and where each field and variant is; reading,
//! writing and checking go over that in `typecore-ooxml`, once for every type.

use proc_macro::TokenStream;
use proc_macro2::TokenStream as Ts;
use quote::{quote, quote_spanned};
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

/// What a bound field holds, as `typecore_ooxml::Slot` names it.
struct Field<'a> {
    id: &'a Ident,
    ty: &'a Type,
    /// The variant of `Slot` and `SlotMut`.
    slot: Ident,
    /// The field with nothing in it.
    empty: Ts,
    /// Its row of the binding table.
    binding: Ts,
}

fn slot(name: &str) -> Ident {
    Ident::new(name, proc_macro2::Span::call_site())
}

fn field<'a>(id: &'a Ident, ty: &'a Type, attrs: &[Attribute], s: &Spec) -> Result<Field<'a>> {
    let name = id.to_string();
    if s.text {
        return Ok(Field {
            id,
            ty,
            slot: slot("Text"),
            empty: quote!(None),
            binding: quote! { ::typecore_ooxml::FieldBinding::text(#name) },
        });
    }
    let (c, inner) = card(ty)?;
    let required = s.required;
    let many = c == Card::Many;
    let empty = match c {
        Card::Opt => quote!(None),
        Card::Many => quote!(Vec::new()),
    };
    let value = type_name(&inner);
    let (kind, binding) = if let Some(xml) = &s.attr {
        if many {
            return Err(Error::new_spanned(ty, "an attribute's field is Option<T>"));
        }
        (
            "Value",
            quote! { ::typecore_ooxml::FieldBinding::attribute(#name, #xml, #required, #value) },
        )
    } else if let Some(xml) = &s.child {
        if s.simple {
            let value_attr = value_attr_tokens(s);
            (
                "Value",
                quote! { ::typecore_ooxml::FieldBinding::simple(#name, #xml, #required, #many, #value, #value_attr) },
            )
        } else {
            (
                "Element",
                quote! { ::typecore_ooxml::FieldBinding::element(#name, #xml, #required, #many, <#inner as ::typecore_ooxml::Bound>::binding) },
            )
        }
    } else if s.choice {
        (
            "Choice",
            quote! { ::typecore_ooxml::FieldBinding::choice(#name, #required, #many, <#inner as ::typecore_ooxml::BoundChoice>::binding) },
        )
    } else {
        let at = attrs.first().map_or_else(|| quote!(#id), |a| quote!(#a));
        return Err(Error::new_spanned(
            at,
            "field needs an #[ooxml(...)] declaration",
        ));
    };
    Ok(Field {
        id,
        ty,
        slot: slot(kind),
        empty,
        binding,
    })
}

fn derive_struct(input: &DeriveInput, data: &DataStruct) -> Result<Ts> {
    let name = &input.ident;
    let rust = name.to_string();
    let ct = spec(&input.attrs)?
        .ct
        .ok_or_else(|| Error::new_spanned(name, "missing #[ooxml(ct = ...)]"))?;
    let Fields::Named(named) = &data.fields else {
        return Err(Error::new_spanned(name, "named fields required"));
    };
    let mut fields = Vec::new();
    let mut unknown = None;
    for f in &named.named {
        let id = f
            .ident
            .as_ref()
            .ok_or_else(|| Error::new_spanned(f, "named field"))?;
        let s = spec(&f.attrs)?;
        if s.unknown {
            unknown = Some(id);
        } else {
            fields.push(field(id, &f.ty, &f.attrs, &s)?);
        }
    }
    let unknown =
        unknown.ok_or_else(|| Error::new_spanned(name, "missing #[ooxml(unknown)] field"))?;

    let empties = fields.iter().map(|f| {
        let (id, empty) = (f.id, &f.empty);
        quote! { #id: #empty, }
    });
    // An error about what a field holds is reported at the field's type.
    let arms = |mutable: bool| {
        fields.iter().enumerate().map(move |(index, f)| {
            let (id, slot) = (f.id, &f.slot);
            if mutable {
                quote_spanned! { f.ty.span()=> #index => ::typecore_ooxml::SlotMut::#slot(&mut self.#id), }
            } else {
                quote_spanned! { f.ty.span()=> #index => ::typecore_ooxml::Slot::#slot(&self.#id), }
            }
        })
    };
    let (slots, slots_mut) = (arms(false), arms(true));
    let bindings = fields.iter().map(|f| &f.binding);

    Ok(quote! {
        #[automatically_derived]
        impl ::typecore_ooxml::Element for #name {
            fn empty() -> Self {
                #name { #(#empties)* #unknown: ::typecore_ooxml::Unknown::default() }
            }
            fn fields(&self) -> (&dyn ::typecore_ooxml::Fields, ::typecore_ooxml::TypeBinding) {
                (self, <Self as ::typecore_ooxml::Bound>::binding())
            }
            fn fields_mut(&mut self) -> (&mut dyn ::typecore_ooxml::Fields, ::typecore_ooxml::TypeBinding) {
                (self, <Self as ::typecore_ooxml::Bound>::binding())
            }
        }

        #[automatically_derived]
        impl ::typecore_ooxml::Fields for #name {
            fn slot(&self, index: usize) -> Option<::typecore_ooxml::Slot<'_>> {
                Some(match index { #(#slots)* _ => return None })
            }
            fn slot_mut(&mut self, index: usize) -> Option<::typecore_ooxml::SlotMut<'_>> {
                Some(match index { #(#slots_mut)* _ => return None })
            }
            fn unknown(&self) -> &::typecore_ooxml::Unknown {
                &self.#unknown
            }
            fn unknown_mut(&mut self) -> &mut ::typecore_ooxml::Unknown {
                &mut self.#unknown
            }
        }

        #[automatically_derived]
        impl ::typecore_ooxml::Bound for #name {
            fn binding() -> ::typecore_ooxml::TypeBinding {
                const FIELDS: &[::typecore_ooxml::FieldBinding] = &[#(#bindings),*];
                ::typecore_ooxml::TypeBinding { rust: #rust, ct: #ct, fields: FIELDS }
            }
        }

        #[automatically_derived]
        impl ::core::cmp::Eq for #name {}
    })
}

fn derive_enum(input: &DeriveInput, data: &DataEnum) -> Result<Ts> {
    let name = &input.ident;
    let rust = name.to_string();
    let point = spec(&input.attrs)?.extension_point;
    let mut empties = Vec::new();
    let mut elements = Vec::new();
    let mut values = Vec::new();
    let mut products = Vec::new();
    let mut held = Vec::new();
    let mut variants = Vec::new();
    for (index, v) in data.variants.iter().enumerate() {
        let s = spec(&v.attrs)?;
        let xml = s
            .child
            .as_ref()
            .ok_or_else(|| Error::new_spanned(v, "variant needs #[ooxml(child = ...)]"))?;
        let ty = match &v.fields {
            Fields::Unnamed(u) if u.unnamed.len() == 1 => &u.unnamed[0].ty,
            _ => return Err(Error::new_spanned(v, "one unnamed field")),
        };
        let id = &v.ident;
        let variant = id.to_string();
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
            products.push(quote! { #index => Self::#id(element), });
            held.push(quote! { Self::#id(v) => (#index, ::typecore_ooxml::Held::Product(v)), });
            variants.push(
                quote! { ::typecore_ooxml::ChoiceVariant::of_extension(#variant, #xml, #point) },
            );
        } else if s.simple {
            let value = type_name(ty);
            let value_attr = value_attr_tokens(&s);
            values.push(quote_spanned! { ty.span()=> #index => <#ty as ::typecore_ooxml::Value>::parse(text).map(Self::#id), });
            held.push(quote_spanned! { ty.span()=> Self::#id(v) => (#index, ::typecore_ooxml::Held::value(v)), });
            variants.push(quote! { ::typecore_ooxml::ChoiceVariant::of_value(#variant, #xml, #value, #value_attr) });
        } else {
            empties.push(quote_spanned! { ty.span()=> #index => Self::#id(::typecore_ooxml::Element::empty()), });
            elements
                .push(quote! { Self::#id(v) => Some(::typecore_ooxml::Element::fields_mut(v)), });
            held.push(quote_spanned! { ty.span()=> Self::#id(v) => (#index, ::typecore_ooxml::Held::element(v)), });
            variants.push(quote! { ::typecore_ooxml::ChoiceVariant::of_element(#variant, #xml, <#ty as ::typecore_ooxml::Bound>::binding) });
        }
    }
    // Most choices hold elements alone: the other two readers are written where a variant
    // needs them.
    if elements.len() < data.variants.len() {
        elements.push(quote! { _ => None, });
    }
    let parse = (!values.is_empty()).then(|| {
        quote! {
            fn parse(index: usize, text: &str) -> Option<Result<Self, String>> {
                Some(match index { #(#values)* _ => return None })
            }
        }
    });
    let product = (!products.is_empty()).then(|| {
        quote! {
            fn product(index: usize, element: ::typecore_ooxml::ProductElement) -> Option<Self> {
                Some(match index { #(#products)* _ => return None })
            }
        }
    });
    Ok(quote! {
        #[automatically_derived]
        impl ::typecore_ooxml::Choice for #name {
            fn empty(index: usize) -> Option<Self> {
                Some(match index { #(#empties)* _ => return None })
            }
            fn fields_mut(&mut self) -> Option<(&mut dyn ::typecore_ooxml::Fields, ::typecore_ooxml::TypeBinding)> {
                match self { #(#elements)* }
            }
            #parse
            #product
            fn held(&self) -> (usize, ::typecore_ooxml::Held<'_>) {
                match self { #(#held)* }
            }
        }

        #[automatically_derived]
        impl ::typecore_ooxml::BoundChoice for #name {
            fn binding() -> ::typecore_ooxml::ChoiceBinding {
                const VARIANTS: &[::typecore_ooxml::ChoiceVariant] = &[#(#variants),*];
                ::typecore_ooxml::ChoiceBinding { rust: #rust, variants: VARIANTS }
            }
        }

        #[automatically_derived]
        impl ::core::cmp::Eq for #name {}
    })
}
