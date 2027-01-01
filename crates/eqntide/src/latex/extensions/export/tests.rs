use crate::latex::{is_verified_latex, parse_latex_to_mathml, verified_export_source};

#[test]
fn verified_export_canonicalizes_aliases_only_in_math() {
    for (source, expected) in [
        (r"\leq\left(x\right)\le y", r"\leq\left(x\right)\leq y"),
        (r"\text{\le \vb{F}}+\vb{F}", r"\text{\le \vb{F}}+\mathbf{F}"),
        (
            r"\begin{matrix}a\to b\\c\ne d\end{matrix}",
            r"\begin{matrix}a\rightarrow b\\c\neq d\end{matrix}",
        ),
        (
            r"\grad{x}+\divergence\vb{E}",
            r"\nabla\left(x\right)+\nabla\cdot\mathbf{E}",
        ),
        (
            r"\quantity(\abs{\vb*{v}})",
            r"\left(\left|\boldsymbol{v}\right|\right)",
        ),
        (r"\ket{x}y", r"\left|x\right\rangle y"),
        (
            r"\bm{\alpha}+\vb*{\omega}",
            r"\boldsymbol{\alpha}+\boldsymbol{\omega}",
        ),
        (r"\expval{\hat{H}}{\psi}", r"\expval{\widehat{H}}{\psi}"),
        (
            r"\comm{\hat{x}}{\hat{p}}",
            r"\comm{\widehat{x}}{\widehat{p}}",
        ),
        (
            r"\dv{\vb{v}}{t}+\pdv{f}{x}",
            r"\dv{\mathbf{v}}{t}+\pdv{f}{x}",
        ),
        (
            r"\SI[per-mode=symbol]{5}{\meter\per\second}",
            r"\qty[per-mode=symbol]{5}{\metre\per\second}",
        ),
        (
            r"\bar{x}+\tilde{y}+90\degree",
            r"\overline{x}+\widetilde{y}+90^\circ",
        ),
        (
            r"\doubleoverline{x}+\atopfrac{a}{b}",
            r"\overline{\overline{x}}+{a \atop b}",
        ),
        (
            r"\xrightarrow[x\to y]{a}",
            r"\overset{a}{\underset{x\rightarrow y}{\rightarrow}}",
        ),
    ] {
        let math = parse_latex_to_mathml(source).expect(source);
        assert_eq!(
            verified_export_source(source, &math).as_deref(),
            Some(expected),
            "{source}"
        );
        assert_eq!(
            verified_export_source(expected, &math).as_deref(),
            Some(expected),
            "{source}"
        );
    }
}

#[test]
fn export_distinguishes_parallel_from_a_norm_fence() {
    let parallel = parse_latex_to_mathml(r"a\parallel b").unwrap();
    assert!(!is_verified_latex(r"a\Vert b", &parallel));
}
