//! Schema-bound types of the DrawingML family, one module per namespace prefix: the namespaces
//! of drawings, charts, diagrams, ink and equations, which a document of any product shares.
//!
//! `tools/model-gen` wrote the first version of these files from the Open XML SDK
//! schema descriptions and the ECMA-376 schemas. They are maintained by hand from
//! then on; a change goes into the type it concerns, and the coverage join in
//! `testing/coverage` checks that every schema row stays bound.

pub mod a;
pub mod a14;
pub mod a15;
pub mod a16;
pub mod a1611;
pub mod a3danim;
pub mod aanim;
pub mod aclsh;
pub mod adec;
pub mod ahyp;
pub mod aif;
pub mod aink;
pub mod alf;
pub mod am3d;
pub mod aoe;
pub mod ask;
pub mod asl;
pub mod asvg;
pub mod c;
pub mod c14;
pub mod c15;
pub mod c16;
pub mod c16r3;
pub mod cdr;
pub mod cdr14;
pub mod com14;
pub mod comp;
pub mod cs;
pub mod cx;
pub mod dgm;
pub mod dgm14;
pub mod dgm1611;
pub mod drawing;
pub mod dsp;
pub mod m;
pub mod oac;
pub mod pic;
pub mod sle;
pub mod thm15;
pub mod tsle;
