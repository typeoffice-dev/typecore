//! The DrawingML family: the namespaces of drawings, charts, diagrams, ink and equations,
//! which a document of any product shares. A product's tables follow these
//! ([`super::bindings`]).

use slideglance_ooxml::{TokenBinding, TypeBinding, UnionBinding};

use super::{
    a, a3danim, a14, a15, a16, a1611, aanim, aclsh, adec, ahyp, aif, aink, alf, am3d, aoe, ask,
    asl, asvg, c, c14, c15, c16, c16r3, cdr, cdr14, com14, comp, cs, cx, dgm, dgm14, dgm1611, dsp,
    m, oac, pic, sle, thm15, tsle,
};

/// The namespace prefixes the family models.
pub const PREFIXES: &[&str] = &[
    "a", "a14", "a15", "a16", "a1611", "a3danim", "aanim", "aclsh", "adec", "ahyp", "aif", "aink",
    "alf", "am3d", "aoe", "ask", "asl", "asvg", "c", "c14", "c15", "c16", "c16ac", "c16r3", "cdr",
    "cdr14", "com14", "comp", "cs", "cx", "dgm", "dgm14", "dgm1611", "dgm1612", "dsp", "lc", "m",
    "oac", "pic", "pic14", "sle", "thm15", "tsle",
];

/// Every struct's binding table of the family's namespaces.
pub fn bindings() -> Vec<TypeBinding> {
    let mut out = Vec::new();
    out.extend(a::bindings());
    out.extend(a14::bindings());
    out.extend(a15::bindings());
    out.extend(a16::bindings());
    out.extend(a1611::bindings());
    out.extend(a3danim::bindings());
    out.extend(aanim::bindings());
    out.extend(aclsh::bindings());
    out.extend(adec::bindings());
    out.extend(ahyp::bindings());
    out.extend(aif::bindings());
    out.extend(aink::bindings());
    out.extend(alf::bindings());
    out.extend(am3d::bindings());
    out.extend(aoe::bindings());
    out.extend(ask::bindings());
    out.extend(asl::bindings());
    out.extend(asvg::bindings());
    out.extend(c::bindings());
    out.extend(c14::bindings());
    out.extend(c15::bindings());
    out.extend(c16::bindings());
    out.extend(c16r3::bindings());
    out.extend(cdr::bindings());
    out.extend(cdr14::bindings());
    out.extend(com14::bindings());
    out.extend(comp::bindings());
    out.extend(cs::bindings());
    out.extend(cx::bindings());
    out.extend(dgm::bindings());
    out.extend(dgm14::bindings());
    out.extend(dgm1611::bindings());
    out.extend(dsp::bindings());
    out.extend(m::bindings());
    out.extend(oac::bindings());
    out.extend(pic::bindings());
    out.extend(sle::bindings());
    out.extend(thm15::bindings());
    out.extend(tsle::bindings());
    out
}

/// Every token enum's binding table of the family's namespaces.
pub fn token_bindings() -> Vec<TokenBinding> {
    let mut out = Vec::new();
    out.extend(a::token_bindings());
    out.extend(a14::token_bindings());
    out.extend(a15::token_bindings());
    out.extend(a16::token_bindings());
    out.extend(a1611::token_bindings());
    out.extend(a3danim::token_bindings());
    out.extend(aanim::token_bindings());
    out.extend(aclsh::token_bindings());
    out.extend(adec::token_bindings());
    out.extend(ahyp::token_bindings());
    out.extend(aif::token_bindings());
    out.extend(aink::token_bindings());
    out.extend(alf::token_bindings());
    out.extend(am3d::token_bindings());
    out.extend(aoe::token_bindings());
    out.extend(ask::token_bindings());
    out.extend(asl::token_bindings());
    out.extend(asvg::token_bindings());
    out.extend(c::token_bindings());
    out.extend(c14::token_bindings());
    out.extend(c15::token_bindings());
    out.extend(c16::token_bindings());
    out.extend(c16r3::token_bindings());
    out.extend(cdr::token_bindings());
    out.extend(cdr14::token_bindings());
    out.extend(com14::token_bindings());
    out.extend(comp::token_bindings());
    out.extend(cs::token_bindings());
    out.extend(cx::token_bindings());
    out.extend(dgm::token_bindings());
    out.extend(dgm14::token_bindings());
    out.extend(dgm1611::token_bindings());
    out.extend(dsp::token_bindings());
    out.extend(m::token_bindings());
    out.extend(oac::token_bindings());
    out.extend(pic::token_bindings());
    out.extend(sle::token_bindings());
    out.extend(thm15::token_bindings());
    out.extend(tsle::token_bindings());
    out
}

/// Every union's binding table of the family's namespaces.
pub fn union_bindings() -> Vec<UnionBinding> {
    let mut out = Vec::new();
    out.extend(a::union_bindings());
    out.extend(a14::union_bindings());
    out.extend(a15::union_bindings());
    out.extend(a16::union_bindings());
    out.extend(a1611::union_bindings());
    out.extend(a3danim::union_bindings());
    out.extend(aanim::union_bindings());
    out.extend(aclsh::union_bindings());
    out.extend(adec::union_bindings());
    out.extend(ahyp::union_bindings());
    out.extend(aif::union_bindings());
    out.extend(aink::union_bindings());
    out.extend(alf::union_bindings());
    out.extend(am3d::union_bindings());
    out.extend(aoe::union_bindings());
    out.extend(ask::union_bindings());
    out.extend(asl::union_bindings());
    out.extend(asvg::union_bindings());
    out.extend(c::union_bindings());
    out.extend(c14::union_bindings());
    out.extend(c15::union_bindings());
    out.extend(c16::union_bindings());
    out.extend(c16r3::union_bindings());
    out.extend(cdr::union_bindings());
    out.extend(cdr14::union_bindings());
    out.extend(com14::union_bindings());
    out.extend(comp::union_bindings());
    out.extend(cs::union_bindings());
    out.extend(cx::union_bindings());
    out.extend(dgm::union_bindings());
    out.extend(dgm14::union_bindings());
    out.extend(dgm1611::union_bindings());
    out.extend(dsp::union_bindings());
    out.extend(m::union_bindings());
    out.extend(oac::union_bindings());
    out.extend(pic::union_bindings());
    out.extend(sle::union_bindings());
    out.extend(thm15::union_bindings());
    out.extend(tsle::union_bindings());
    out
}
