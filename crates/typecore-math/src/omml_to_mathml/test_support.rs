//! What the converter's tests share: the conversion that panics with its input, a
//! matrix built around its properties, and the equations the round trip covers.

use super::*;

pub(super) fn mathml(omml: &str) -> String {
    convert(omml).unwrap_or_else(|err| panic!("{omml}: {err}"))
}

/// A one-cell matrix whose `m:mPr` holds `pr`, as MathML.
pub(super) fn matrix(pr: &str) -> String {
    mathml(&format!(
        "<m:oMath xmlns:m=\"http://schemas.openxmlformats.org/officeDocument/2006/math\"><m:m><m:mPr>{pr}</m:mPr><m:mr><m:e><m:r><m:t>1</m:t></m:r></m:e></m:mr></m:m></m:oMath>"
    ))
}

/// Every equation `tests/equations.rs` converts, plus the constructs
/// the unit tests of `mathml_to_omml` cover.
pub(super) const ROUND_TRIP: &[&str] = &[
    r"x = \frac{-b \pm \sqrt{b^2 - 4ac}}{2a}",
    r"e^{i\pi} + 1 = 0",
    r"\sum_{n=1}^{\infty} \frac{1}{n^2} = \frac{\pi^2}{6}",
    r"A = \pi r^2",
    r"r",
    r"E = mc^2",
    r"a = 5",
    r"b = 3",
    r"a^2 + b^2 = 34",
    r"\int_0^1 x^2 \, dx = \frac{1}{3}",
    r"A = \begin{pmatrix} 1 & 2 \\ 3 & 4 \end{pmatrix}",
    r"\int_{0}^{\infty} e^{-x^2} \, dx = \frac{\sqrt{\pi}}{2}",
    r"a^2 = 25",
    r"x^2 + 3x - 7",
    r"\frac{a}{b}",
    r"\sqrt[3]{x}",
    r"\hat{x}",
    r"\bar{y}",
    r"\vec{v}",
    r"\overbrace{a+b}",
    r"\underbrace{c+d}",
    r"\left( x + y \right)",
    r"(x + y)",
    r"\widehat{xy}",
    r"x_i^2",
    r"\lim_{x\to 0} f(x)",
    r"\alpha \beta \Gamma \pi \infty",
    r"a \leq b \neq c \times d \cdot e \pm f",
    r"\begin{pmatrix} 1 & 2 & 3 \\ 4 & 5 & 6 \end{pmatrix}",
    r"\frac{\partial f}{\partial x}",
    r"\text{hello world}",
    r"\binom{n}{k}",
    r"\left\{ x \right\}",
    r"\frac{\frac{a}{b}}{c}",
    r"\mathbb{R}",
    r"\mathcal{L}",
    r"\mathfrak{g}",
    r"\sin(x) + \cos(y)",
    r"f'(x)",
    r"\prod_{i=1}^{n} a_i",
    r"\oint_C \vec{F} \cdot d\vec{r}",
    r"\underline{x}",
    r"\begin{cases} 1 & x>0 \\ 0 & x\le 0 \end{cases}",
    r"x \to \infty",
    r"\|v\|_2",
    r"\overline{AB}",
    r"3.14159",
    r"a_{i,j}^{k}",
    r"\sqrt{\sqrt{x}}",
];
