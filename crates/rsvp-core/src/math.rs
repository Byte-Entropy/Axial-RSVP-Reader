/// Lightweight, dependency-free Unicode renderer for short inline LaTeX math expressions
/// (e.g. `\alpha` -> `α`, `O(n^2)` -> `O(n²)`, `x_i` -> `xᵢ`, `d_{model}` -> `d_model`).
pub fn render_inline_latex_unicode(expr: &str) -> String {
    let mut s = expr.trim().to_string();

    // Blackboard bold sets
    for (pat, rep) in [
        ("\\mathbb{R}", "ℝ"),
        ("\\mathbb{N}", "ℕ"),
        ("\\mathbb{Z}", "ℤ"),
        ("\\mathbb{Q}", "ℚ"),
        ("\\mathbb{C}", "ℂ"),
    ] {
        s = s.replace(pat, rep);
    }

    // Greek letters & common math symbols (longest commands first to avoid prefix collisions)
    const SYMBOLS: &[(&str, &str)] = &[
        ("\\rightarrow", "→"),
        ("\\leftarrow", "←"),
        ("\\Rightarrow", "⇒"),
        ("\\Leftarrow", "⇐"),
        ("\\varepsilon", "ε"),
        ("\\vartheta", "θ"),
        ("\\varphi", "φ"),
        ("\\partial", "∂"),
        ("\\epsilon", "ε"),
        ("\\approx", "≈"),
        ("\\lambda", "λ"),
        ("\\Lambda", "Λ"),
        ("\\forall", "∀"),
        ("\\exists", "∃"),
        ("\\subset", "⊂"),
        ("\\otimes", "⊗"),
        ("\\oplus", "⊕"),
        ("\\infty", "∞"),
        ("\\alpha", "α"),
        ("\\gamma", "γ"),
        ("\\Gamma", "Γ"),
        ("\\delta", "δ"),
        ("\\Delta", "Δ"),
        ("\\theta", "θ"),
        ("\\Theta", "Θ"),
        ("\\kappa", "κ"),
        ("\\sigma", "σ"),
        ("\\Sigma", "Σ"),
        ("\\omega", "ω"),
        ("\\Omega", "Ω"),
        ("\\nabla", "∇"),
        ("\\times", "×"),
        ("\\equiv", "≡"),
        ("\\notin", "∉"),
        ("\\beta", "β"),
        ("\\zeta", "ζ"),
        ("\\iota", "ι"),
        ("\\prod", "∏"),
        ("\\cdot", "·"),
        ("\\sqrt", "√"),
        ("\\leq", "≤"),
        ("\\geq", "≥"),
        ("\\neq", "≠"),
        ("\\sim", "∼"),
        ("\\sum", "∑"),
        ("\\int", "∫"),
        ("\\eta", "η"),
        ("\\rho", "ρ"),
        ("\\tau", "τ"),
        ("\\phi", "φ"),
        ("\\Phi", "Φ"),
        ("\\chi", "χ"),
        ("\\psi", "ψ"),
        ("\\Psi", "Ψ"),
        ("\\pm", "±"),
        ("\\mp", "∓"),
        ("\\to", "→"),
        ("\\in", "∈"),
        ("\\mu", "μ"),
        ("\\nu", "ν"),
        ("\\xi", "ξ"),
        ("\\pi", "π"),
        ("\\Pi", "Π"),
        ("\\le", "≤"),
        ("\\ge", "≥"),
        ("\\ne", "≠"),
    ];

    for &(cmd, sym) in SYMBOLS {
        s = replace_latex_command(&s, cmd, sym);
    }

    // Strip \text{...}, \mathrm{...}, \mathbf{...} wrappers
    for wrap in ["\\text", "\\mathrm", "\\mathbf", "\\mathit", "\\mathcal"] {
        while let Some(pos) = s.find(wrap) {
            let rest = &s[pos + wrap.len()..];
            if let Some(open) = rest.find('{') {
                if let Some(close) = rest[open + 1..].find('}') {
                    let inner = rest[open + 1..open + 1 + close].to_string();
                    let end = pos + wrap.len() + open + 1 + close + 1;
                    s.replace_range(pos..end, &inner);
                    continue;
                }
            }
            break;
        }
    }

    // Convert simple superscripts ^x / ^{...} and subscripts _x / _{...}
    s = convert_scripts(&s);

    // Clean up extra spaces
    s.split_whitespace().collect::<Vec<_>>().join(" ")
}

fn replace_latex_command(input: &str, cmd: &str, replacement: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut rest = input;
    while let Some(pos) = rest.find(cmd) {
        let after_idx = pos + cmd.len();
        let next_is_alpha = rest[after_idx..]
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_alphabetic());
        if next_is_alpha {
            out.push_str(&rest[..after_idx]);
            rest = &rest[after_idx..];
        } else {
            out.push_str(&rest[..pos]);
            out.push_str(replacement);
            rest = &rest[after_idx..];
        }
    }
    out.push_str(rest);
    out
}

fn to_superscript(c: char) -> Option<char> {
    Some(match c {
        '0' => '⁰',
        '1' => '¹',
        '2' => '²',
        '3' => '³',
        '4' => '⁴',
        '5' => '⁵',
        '6' => '⁶',
        '7' => '⁷',
        '8' => '⁸',
        '9' => '⁹',
        '+' => '⁺',
        '-' => '⁻',
        '=' => '⁼',
        '(' => '⁽',
        ')' => '⁾',
        'n' => 'ⁿ',
        'i' => 'ⁱ',
        'T' => 'ᵀ',
        _ => return None,
    })
}

fn to_subscript(c: char) -> Option<char> {
    Some(match c {
        '0' => '₀',
        '1' => '₁',
        '2' => '₂',
        '3' => '₃',
        '4' => '₄',
        '5' => '₅',
        '6' => '₆',
        '7' => '₇',
        '8' => '₈',
        '9' => '₉',
        '+' => '₊',
        '-' => '₋',
        '=' => '₌',
        '(' => '₍',
        ')' => '₎',
        'a' => 'ₐ',
        'e' => 'ₑ',
        'h' => 'ₕ',
        'i' => 'ᵢ',
        'j' => 'ⱼ',
        'k' => 'ₖ',
        'l' => 'ₗ',
        'm' => 'ₘ',
        'n' => 'ₙ',
        'o' => 'ₒ',
        'p' => 'ₚ',
        'r' => 'ᵣ',
        's' => 'ₛ',
        't' => 'ₜ',
        'u' => 'ᵤ',
        'v' => 'ᵥ',
        'x' => 'ₓ',
        _ => return None,
    })
}

fn convert_scripts(input: &str) -> String {
    let chars: Vec<char> = input.chars().collect();
    let mut out = String::with_capacity(input.len());
    let mut i = 0;

    while i < chars.len() {
        let ch = chars[i];
        if (ch == '^' || ch == '_') && i + 1 < chars.len() {
            let is_sup = ch == '^';
            let mapper: fn(char) -> Option<char> = if is_sup { to_superscript } else { to_subscript };

            if chars[i + 1] == '{' {
                if let Some(close_rel) = chars[i + 2..].iter().position(|&c| c == '}') {
                    let inner: Vec<char> = chars[i + 2..i + 2 + close_rel].to_vec();
                    let mapped: Option<String> = inner.iter().map(|&c| mapper(c)).collect();
                    if let Some(m) = mapped {
                        out.push_str(&m);
                    } else {
                        // Fall back cleanly without ugly braces: d_{model} -> d_model
                        out.push(ch);
                        for c in inner {
                            out.push(c);
                        }
                    }
                    i = i + 2 + close_rel + 1;
                    continue;
                }
            } else if let Some(m) = mapper(chars[i + 1]) {
                out.push(m);
                i += 2;
                continue;
            }
        }
        out.push(ch);
        i += 1;
    }

    out
}

/// Returns true if an inline `$...$` expression should be quarantined into a MathCard
/// rather than rendered inline as Unicode.
pub fn should_quarantine_inline_math(expr: &str) -> bool {
    let trimmed = expr.trim();
    trimmed.chars().count() > 20
        || trimmed.contains("\\frac")
        || trimmed.contains("\\int")
        || trimmed.contains("\\sum")
        || trimmed.contains("\\prod")
        || trimmed.contains("\\begin")
}
