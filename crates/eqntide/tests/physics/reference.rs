use crate::forms;
use std::{collections::BTreeSet, fmt::Write, process::Command};

#[test]
#[ignore = "uses the installed TeX distribution and trusted repository fixtures"]
fn package_references() {
    let providers: BTreeSet<_> = forms().map(|form| form.0).collect();
    for provider in providers {
        if std::env::var("EQNTIDE_PROVIDER").is_ok_and(|filter| filter != provider) {
            continue;
        }
        let dir = tempfile::tempdir().unwrap();
        let options = if provider == "mhchem" {
            "[version=4]"
        } else {
            ""
        };
        let mut tex = format!(
            r"\documentclass{{article}}
\listfiles
\usepackage{{amsmath,graphicx}}
\usepackage{options}{{{provider}}}
\begin{{document}}
"
        );
        for (index, (_, source, expected)) in
            forms().enumerate().filter(|(_, form)| form.0 == provider)
        {
            println!("{provider} {index} {source} => {expected}");
            writeln!(tex, r"\noindent {index}\quad $\displaystyle {source}$\quad").unwrap();
            let math = eqntide::latex::parse_latex_to_mathml(source).unwrap();
            let preview = eqntide::render_preview(&math, 24.0).unwrap();
            std::fs::write(dir.path().join(format!("{index}.png")), preview.png).unwrap();
            writeln!(
                tex,
                r"\includegraphics[height={}pt]{{{index}.png}}\par\medskip",
                preview.height_pt * 10.0 / 24.0
            )
            .unwrap();
        }
        tex.push_str(r"\end{document}");
        std::fs::write(dir.path().join("forms.tex"), tex).unwrap();
        let output = Command::new("pdflatex")
            .current_dir(dir.path())
            .args([
                "-no-shell-escape",
                "-halt-on-error",
                "-interaction=nonstopmode",
                "forms.tex",
            ])
            .output()
            .expect("reference comparison requires pdflatex on PATH");
        let log = String::from_utf8_lossy(&output.stdout);
        assert!(
            output.status.success() && !log.contains("Missing character:"),
            "{provider}\n{log}"
        );
        for line in log
            .lines()
            .filter(|line| line.trim_start().starts_with(&format!("{provider}.sty")))
        {
            println!("{line}");
        }
        if std::env::var_os("EQNTIDE_VIEW_REFERENCES").is_some() {
            println!(
                "Review {provider} in {}/forms.pdf, then press Enter to continue.",
                dir.path().display()
            );
            std::io::stdin().read_line(&mut String::new()).unwrap();
        }
    }
}
