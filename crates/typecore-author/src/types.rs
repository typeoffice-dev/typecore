//! The props of a document's function component, read from the TypeScript annotation of its
//! parameter and the defaults its pattern gives, which say how a panel edits each one.

use oxc::ast::ast::{
    BindingPattern, Declaration, ExportDefaultDeclarationKind, Expression, FormalParameter,
    FormalParameters, ImportDeclarationSpecifier, Program, PropertyKey, Statement, TSLiteral,
    TSSignature, TSType, TSTypeName,
};
use oxc::span::GetSpan;
use schemars::JsonSchema;
use serde::Serialize;

use crate::edit::{EditError, parsed};
use crate::sources::is_component_source;
use typecore_registry::ProductComponents;

/// One prop of a function component.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
pub struct PropType {
    pub name: String,
    #[serde(rename = "type")]
    pub ty: TypeKind,
    /// Whether a call may leave it out: the annotation marks it optional or the pattern
    /// gives it a default.
    pub optional: bool,
    /// The default the parameter pattern gives, as written.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub default: Option<String>,
}

/// What a prop's annotation says it holds.
#[derive(Debug, Clone, PartialEq, Serialize, JsonSchema)]
#[serde(tag = "kind", rename_all = "kebab-case")]
pub enum TypeKind {
    String,
    Number,
    Boolean,
    /// One of string literals (`"left" | "right"`).
    Choice {
        values: Vec<String>,
    },
    Array {
        item: Box<TypeKind>,
    },
    Object {
        fields: Vec<PropType>,
    },
    /// A type the components package exports (`Length`, `S.Color`), by its name there.
    Registry {
        name: String,
    },
    /// No annotation, or one this reading does not follow.
    Unknown,
}

/// What a schema says of a [`TypeKind::Registry`] type.
pub const REGISTRY_TYPE_DESCRIPTION: &str =
    "A type the components package exports (`Length`, `S.Color`), by its name there.";

/// `schema` with each description of a [`TypeKind::Registry`] type naming `package`, the
/// product's components package.
pub fn registry_type_described(schema: &mut serde_json::Value, package: &str) {
    match schema {
        serde_json::Value::Object(map) => {
            if map.get("description").and_then(serde_json::Value::as_str)
                == Some(REGISTRY_TYPE_DESCRIPTION)
            {
                map.insert(
                    "description".to_owned(),
                    serde_json::Value::String(format!(
                        "A type `{package}` exports (`Length`, `S.Color`), by its name there."
                    )),
                );
            }
            for value in map.values_mut() {
                registry_type_described(value, package);
            }
        }
        serde_json::Value::Array(values) => {
            for value in values {
                registry_type_described(value, package);
            }
        }
        _ => {}
    }
}

/// How a module names the types of the product's components package.
struct Names<'p, 'a> {
    program: &'p Program<'a>,
    /// Local names of named imports from it, with their exported names.
    imported: Vec<(String, String)>,
    /// Local names of namespace imports of it.
    namespaces: Vec<String>,
}

impl<'a> Names<'_, 'a> {
    fn new<'p>(program: &'p Program<'a>, components: &ProductComponents) -> Names<'p, 'a> {
        let mut imported = Vec::new();
        let mut namespaces = Vec::new();
        for statement in &program.body {
            let Statement::ImportDeclaration(i) = statement else {
                continue;
            };
            if !is_component_source(components, &i.source.value) {
                continue;
            }
            for s in i.specifiers.iter().flatten() {
                match s {
                    ImportDeclarationSpecifier::ImportSpecifier(s) => {
                        imported.push((s.local.name.to_string(), s.imported.name().to_string()))
                    }
                    ImportDeclarationSpecifier::ImportNamespaceSpecifier(s) => {
                        namespaces.push(s.local.name.to_string())
                    }
                    ImportDeclarationSpecifier::ImportDefaultSpecifier(_) => {}
                }
            }
        }
        Names {
            program,
            imported,
            namespaces,
        }
    }

    /// The type literal members an interface or a type alias of the module declares.
    fn local(&self, name: &str, depth: usize) -> Option<Vec<PropType>> {
        for statement in &self.program.body {
            let declaration = match statement {
                Statement::ExportDeclaration(e) => Some(&e.declaration),
                s => s.as_declaration(),
            };
            match declaration {
                Some(Declaration::TSInterfaceDeclaration(i)) if i.id.name == name => {
                    return Some(self.members(&i.body.body, depth + 1));
                }
                Some(Declaration::TSTypeAliasDeclaration(t)) if t.id.name == name => {
                    return self.fields(&t.type_annotation, depth + 1);
                }
                _ => {}
            }
        }
        None
    }

    fn members(&self, members: &[TSSignature<'a>], depth: usize) -> Vec<PropType> {
        members
            .iter()
            .filter_map(|m| match m {
                TSSignature::TSPropertySignature(p) if !p.computed => Some(PropType {
                    name: key_name(&p.key)?,
                    ty: p
                        .type_annotation
                        .as_ref()
                        .map_or(TypeKind::Unknown, |t| self.kind(&t.type_annotation, depth)),
                    optional: p.optional,
                    default: None,
                }),
                _ => None,
            })
            .collect()
    }

    /// The fields an object type gives: a type literal, an interface or alias of the
    /// module, or an intersection of them.
    fn fields(&self, ty: &TSType<'a>, depth: usize) -> Option<Vec<PropType>> {
        if depth > 8 {
            return None;
        }
        match ty {
            TSType::TSTypeLiteral(l) => Some(self.members(&l.members, depth)),
            TSType::TSParenthesizedType(p) => self.fields(&p.type_annotation, depth),
            TSType::TSTypeReference(r) => match &r.type_name {
                TSTypeName::IdentifierReference(id) => self.local(&id.name, depth),
                _ => None,
            },
            TSType::TSIntersectionType(i) => {
                let parts: Vec<Vec<PropType>> = i
                    .types
                    .iter()
                    .filter_map(|t| self.fields(t, depth))
                    .collect();
                (!parts.is_empty()).then(|| parts.into_iter().flatten().collect())
            }
            _ => None,
        }
    }

    fn kind(&self, ty: &TSType<'a>, depth: usize) -> TypeKind {
        if depth > 8 {
            return TypeKind::Unknown;
        }
        match ty {
            TSType::TSStringKeyword(_) => TypeKind::String,
            TSType::TSNumberKeyword(_) => TypeKind::Number,
            TSType::TSBooleanKeyword(_) => TypeKind::Boolean,
            TSType::TSParenthesizedType(p) => self.kind(&p.type_annotation, depth),
            TSType::TSArrayType(a) => TypeKind::Array {
                item: Box::new(self.kind(&a.element_type, depth + 1)),
            },
            TSType::TSTypeOperatorType(o) => self.kind(&o.type_annotation, depth),
            TSType::TSLiteralType(l) => match &l.literal {
                TSLiteral::StringLiteral(s) => TypeKind::Choice {
                    values: vec![s.value.to_string()],
                },
                _ => TypeKind::Unknown,
            },
            TSType::TSUnionType(u) => {
                // `undefined` and `null` only make a prop optional.
                let kinds: Vec<TypeKind> = u
                    .types
                    .iter()
                    .filter(|t| {
                        !matches!(t, TSType::TSUndefinedKeyword(_) | TSType::TSNullKeyword(_))
                    })
                    .map(|t| self.kind(t, depth + 1))
                    .collect();
                let mut values = Vec::new();
                for k in &kinds {
                    match k {
                        TypeKind::Choice { values: v } => values.extend(v.iter().cloned()),
                        _ if kinds.len() == 1 => return k.clone(),
                        _ => return TypeKind::Unknown,
                    }
                }
                TypeKind::Choice { values }
            }
            TSType::TSTypeLiteral(_) | TSType::TSIntersectionType(_) => {
                match self.fields(ty, depth + 1) {
                    Some(fields) => TypeKind::Object { fields },
                    None => TypeKind::Unknown,
                }
            }
            TSType::TSTypeReference(r) => match &r.type_name {
                TSTypeName::IdentifierReference(id) => {
                    let name = id.name.as_str();
                    if let Some((_, exported)) = self.imported.iter().find(|(l, _)| l == name) {
                        return TypeKind::Registry {
                            name: exported.clone(),
                        };
                    }
                    if matches!(name, "Array" | "ReadonlyArray")
                        && let Some(args) = &r.type_arguments
                        && let Some(item) = args.params.first()
                    {
                        return TypeKind::Array {
                            item: Box::new(self.kind(item, depth + 1)),
                        };
                    }
                    match self.local(name, depth) {
                        Some(fields) => TypeKind::Object { fields },
                        None => self.alias(name, depth),
                    }
                }
                TSTypeName::QualifiedName(q) => match &q.left {
                    TSTypeName::IdentifierReference(ns)
                        if self.namespaces.iter().any(|n| n == ns.name.as_str()) =>
                    {
                        TypeKind::Registry {
                            name: q.right.name.to_string(),
                        }
                    }
                    _ => TypeKind::Unknown,
                },
                TSTypeName::ThisExpression(_) => TypeKind::Unknown,
            },
            _ => TypeKind::Unknown,
        }
    }

    /// The kind a non-object type alias of the module stands for.
    fn alias(&self, name: &str, depth: usize) -> TypeKind {
        for statement in &self.program.body {
            let declaration = match statement {
                Statement::ExportDeclaration(e) => Some(&e.declaration),
                s => s.as_declaration(),
            };
            if let Some(Declaration::TSTypeAliasDeclaration(t)) = declaration
                && t.id.name == name
            {
                return self.kind(&t.type_annotation, depth + 1);
            }
        }
        TypeKind::Unknown
    }
}

fn key_name(key: &PropertyKey<'_>) -> Option<String> {
    match key {
        PropertyKey::StaticIdentifier(k) => Some(k.name.to_string()),
        k => k.static_name().map(|s| s.to_string()),
    }
}

/// The parameters of the function component the module names `name`.
fn params_of<'p, 'a>(program: &'p Program<'a>, name: &str) -> Option<&'p FormalParameters<'a>> {
    let from_init = |e: &'p Expression<'a>| match e.get_inner_expression() {
        Expression::ArrowFunctionExpression(f) => Some(&*f.params),
        Expression::FunctionExpression(f) => Some(&*f.params),
        _ => None,
    };
    let from_declaration = |d: &'p Declaration<'a>| match d {
        Declaration::FunctionDeclaration(f) if f.id.as_ref().is_some_and(|i| i.name == name) => {
            Some(&*f.params)
        }
        Declaration::VariableDeclaration(list) => {
            list.declarations.iter().find_map(|d| match &d.id {
                BindingPattern::BindingIdentifier(id) if id.name == name => {
                    from_init(d.init.as_ref()?)
                }
                _ => None,
            })
        }
        _ => None,
    };
    program.body.iter().find_map(|statement| match statement {
        Statement::ExportDeclaration(e) => from_declaration(&e.declaration),
        Statement::ExportDefaultDeclaration(e) => match &e.declaration {
            ExportDefaultDeclarationKind::FunctionDeclaration(f)
                if f.id.as_ref().is_some_and(|i| i.name == name) =>
            {
                Some(&*f.params)
            }
            _ => None,
        },
        s => s.as_declaration().and_then(from_declaration),
    })
}

/// The props of the function component the module `path` (`source`) names `component`:
/// each field the annotation of its first parameter gives, with the kind the annotation
/// says, and each key its destructuring pattern names, with the default the pattern gives.
/// A key the annotation does not type is [`TypeKind::Unknown`]. A module with no function
/// component of that name answers none.
pub fn prop_types(
    path: &str,
    source: &str,
    component: &str,
    components: &ProductComponents,
) -> Result<Option<Vec<PropType>>, EditError> {
    parsed(path, source, |program, _| {
        let params = params_of(program, component)?;
        let names = Names::new(program, components);
        let Some(first) = params.items.first() else {
            return Some(Vec::new());
        };
        Some(props_of(&names, first, source))
    })
}

fn props_of<'a>(names: &Names<'_, 'a>, first: &FormalParameter<'a>, source: &str) -> Vec<PropType> {
    let mut props = first
        .type_annotation
        .as_ref()
        .and_then(|t| names.fields(&t.type_annotation, 0))
        .unwrap_or_default();
    let pattern = match &first.pattern {
        BindingPattern::AssignmentPattern(a) => &a.left,
        p => p,
    };
    if let BindingPattern::ObjectPattern(o) = pattern {
        for p in &o.properties {
            let Some(key) = (!p.computed).then(|| key_name(&p.key)).flatten() else {
                continue;
            };
            let default = match &p.value {
                BindingPattern::AssignmentPattern(a) => {
                    let s = a.right.span();
                    Some(source[s.start as usize..s.end as usize].to_string())
                }
                _ => None,
            };
            match props.iter_mut().find(|f| f.name == key) {
                Some(f) => {
                    f.optional |= default.is_some();
                    f.default = default;
                }
                None => props.push(PropType {
                    name: key,
                    ty: TypeKind::Unknown,
                    optional: default.is_some(),
                    default,
                }),
            }
        }
    }
    props
}
