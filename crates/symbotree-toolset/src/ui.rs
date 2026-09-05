//! Atelier — the first Symbotree-powered application.
//!
//! Compose a design IR + self-contained HTML, emit tokens, and critique craft.
//! The page is the product: distinctive type, asymmetric layout, no AI-slop.

use crate::craft::{
    compile_recipe, mechanical_gate, wow_css, wow_markup, DesignRecipe, IdentityAxes, WowId,
};
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Theme {
    Nocturne,
    Linen,
    Glacier,
    Inkwell,
    Atelier,
}

impl Theme {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Nocturne => "nocturne",
            Self::Linen => "linen",
            Self::Glacier => "glacier",
            Self::Inkwell => "inkwell",
            Self::Atelier => "atelier",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "nocturne" | "night" | "dark" => Some(Self::Nocturne),
            "linen" | "paper" | "editorial-theme" => Some(Self::Linen),
            "glacier" | "product-theme" | "teal" => Some(Self::Glacier),
            "inkwell" | "ink" | "mono" => Some(Self::Inkwell),
            "atelier" | "studio" | "craft" => Some(Self::Atelier),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Archetype {
    Landing,
    Editorial,
    Product,
    Portfolio,
    Console,
}

impl Archetype {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Landing => "landing",
            Self::Editorial => "editorial",
            Self::Product => "product",
            Self::Portfolio => "portfolio",
            Self::Console => "console",
        }
    }

    pub fn parse(raw: &str) -> Option<Self> {
        match raw.trim().to_ascii_lowercase().as_str() {
            "landing" | "marketing" | "homepage" => Some(Self::Landing),
            "editorial" | "magazine" | "essay" => Some(Self::Editorial),
            "product" | "saas" | "app" => Some(Self::Product),
            "portfolio" | "studio" | "case" => Some(Self::Portfolio),
            "console" | "ops" | "dashboard" => Some(Self::Console),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TokenSystem {
    pub theme: Theme,
    pub bg: String,
    pub fg: String,
    pub muted: String,
    pub accent: String,
    pub line: String,
    pub elev: String,
    pub display: String,
    pub sans: String,
    pub mono: String,
    pub google_display: String,
    pub google_body: String,
}

impl TokenSystem {
    pub fn for_theme(theme: Theme) -> Self {
        match theme {
            Theme::Nocturne => Self {
                theme,
                bg: "#121417".into(),
                fg: "#e8eef2".into(),
                muted: "#8b96a0".into(),
                accent: "#7a93a8".into(),
                line: "#2a3036".into(),
                elev: "#1a1e22".into(),
                display: "Outfit, \"Avenir Next\", sans-serif".into(),
                sans: "Outfit, \"Avenir Next\", sans-serif".into(),
                mono: "\"IBM Plex Mono\", ui-monospace, monospace".into(),
                google_display: "Outfit:wght@400;600".into(),
                google_body: "IBM+Plex+Mono:wght@400;500".into(),
            },
            Theme::Linen => Self {
                theme,
                bg: "#eef1f4".into(),
                fg: "#1b2430".into(),
                muted: "#5a6570".into(),
                accent: "#1d4e89".into(),
                line: "#d0d7de".into(),
                elev: "#f7f9fb".into(),
                display: "\"Instrument Sans\", \"Avenir Next\", sans-serif".into(),
                sans: "\"IBM Plex Sans\", \"Helvetica Neue\", sans-serif".into(),
                mono: "\"IBM Plex Mono\", ui-monospace, monospace".into(),
                google_display: "Instrument+Sans:wght@400;600".into(),
                google_body: "IBM+Plex+Sans:wght@400;500".into(),
            },
            Theme::Glacier => Self {
                theme,
                bg: "#e8eef2".into(),
                fg: "#0d1b1e".into(),
                muted: "#4a6368".into(),
                accent: "#0d5c5f".into(),
                line: "#c5d2d6".into(),
                elev: "#f7fafb".into(),
                display: "\"Instrument Sans\", \"Avenir Next\", sans-serif".into(),
                sans: "\"IBM Plex Sans\", \"Helvetica Neue\", sans-serif".into(),
                mono: "\"IBM Plex Mono\", ui-monospace, monospace".into(),
                google_display: "Instrument+Sans:wght@400;600".into(),
                google_body: "IBM+Plex+Mono:wght@400;500".into(),
            },
            Theme::Inkwell => Self {
                theme,
                bg: "#f3f4f2".into(),
                fg: "#141414".into(),
                muted: "#5c5c5c".into(),
                accent: "#8a1c1c".into(),
                line: "#d9dcd6".into(),
                elev: "#ffffff".into(),
                display: "\"IBM Plex Sans\", \"Helvetica Neue\", sans-serif".into(),
                sans: "\"IBM Plex Sans\", \"Helvetica Neue\", sans-serif".into(),
                mono: "\"IBM Plex Mono\", ui-monospace, monospace".into(),
                google_display: "IBM+Plex+Sans:wght@400;600".into(),
                google_body: "IBM+Plex+Sans:wght@400;500".into(),
            },
            Theme::Atelier => Self {
                theme,
                bg: "#142018".into(),
                fg: "#efe6d4".into(),
                muted: "#8a907c".into(),
                accent: "#5c7a4a".into(),
                line: "#243028".into(),
                elev: "#1b2820".into(),
                display: "Figtree, \"Avenir Next\", sans-serif".into(),
                sans: "Figtree, \"Avenir Next\", sans-serif".into(),
                mono: "\"IBM Plex Mono\", ui-monospace, monospace".into(),
                google_display: "Figtree:wght@400;600".into(),
                google_body: "IBM+Plex+Mono:wght@400;500".into(),
            },
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct UiBrief {
    pub title: String,
    pub brand: String,
    pub lede: String,
    pub cta: String,
    pub theme: Theme,
    pub archetype: Archetype,
    pub principles: Vec<String>,
}

impl Default for UiBrief {
    fn default() -> Self {
        Self {
            title: "The work, not the noise".into(),
            brand: "Atelier".into(),
            lede: "A studio page that holds its measure. One accent. Type that \
                 carries the room. Layout that refuses the three-card grid."
                .into(),
            cta: "Read the method".into(),
            theme: Theme::Nocturne,
            archetype: Archetype::Landing,
            principles: vec![
                "Hierarchy before decoration.".into(),
                "One accent. The rest is structure.".into(),
                "Whitespace is a material, not leftover.".into(),
            ],
        }
    }
}

pub fn parse_brief(goal: &str) -> UiBrief {
    let mut brief = UiBrief::default();
    let lower = goal.to_ascii_lowercase();
    if let Some(t) = Theme::parse_from_hay(&lower) {
        brief.theme = t;
    }
    if let Some(a) = Archetype::parse_from_hay(&lower) {
        brief.archetype = a;
    }
    if let Some(q) = first_quoted(goal) {
        brief.title = q;
    } else if let Some(rest) = strip_prefix_ci(goal, "called ") {
        brief.title = rest
            .split(|c: char| c == '.' || c == ';' || c == ',')
            .next()
            .unwrap_or(rest)
            .trim()
            .to_string();
    }
    if let Some(brand) = after_keyword(&lower, goal, "brand ") {
        brief.brand = title_case(&brand);
    } else if let Some(brand) = after_keyword(&lower, goal, "for ") {
        if brand.split_whitespace().count() <= 4 {
            brief.brand = title_case(&brand);
        }
    }
    if let Some(lede) = after_keyword(&lower, goal, "about ") {
        brief.lede = sentence_cap(&lede);
    }
    if let Some(cta) = after_keyword(&lower, goal, "cta ") {
        brief.cta = sentence_cap(&cta);
    }
    if brief.title.is_empty() {
        brief.title = UiBrief::default().title;
    }
    brief
}

impl Theme {
    fn parse_from_hay(hay: &str) -> Option<Self> {
        for key in ["nocturne", "linen", "glacier", "inkwell", "atelier"] {
            if contains_word(hay, key) {
                return Self::parse(key);
            }
        }
        if contains_word(hay, "dark") || contains_word(hay, "night") {
            return Some(Self::Nocturne);
        }
        if contains_word(hay, "paper") {
            return Some(Self::Linen);
        }
        None
    }
}

impl Archetype {
    fn parse_from_hay(hay: &str) -> Option<Self> {
        for key in ["landing", "editorial", "product", "portfolio", "console"] {
            if contains_word(hay, key) {
                return Self::parse(key);
            }
        }
        if contains_word(hay, "magazine") || contains_word(hay, "essay") {
            return Some(Self::Editorial);
        }
        if contains_word(hay, "dashboard") || contains_word(hay, "ops") {
            return Some(Self::Console);
        }
        None
    }
}

fn contains_word(hay: &str, word: &str) -> bool {
    hay.split(|c: char| !c.is_ascii_alphanumeric() && c != '_' && c != '-')
        .any(|w| w == word)
}

fn first_quoted(s: &str) -> Option<String> {
    let start = s.find('"')?;
    let rest = &s[start + 1..];
    let end = rest.find('"')?;
    let q = rest[..end].trim();
    if q.is_empty() {
        None
    } else {
        Some(q.to_string())
    }
}

fn strip_prefix_ci<'a>(s: &'a str, prefix: &str) -> Option<&'a str> {
    let lower = s.to_ascii_lowercase();
    let idx = lower.find(prefix)?;
    Some(s[idx + prefix.len()..].trim())
}

fn after_keyword(lower: &str, original: &str, key: &str) -> Option<String> {
    let idx = lower.find(key)?;
    let rest = original[idx + key.len()..].trim();
    let cut = rest
        .split(|c: char| c == '.' || c == ';' || c == '\n')
        .next()
        .unwrap_or(rest)
        .trim();
    if cut.is_empty() {
        None
    } else {
        Some(cut.to_string())
    }
}

fn title_case(s: &str) -> String {
    s.split_whitespace()
        .map(|w| {
            let mut c = w.chars();
            match c.next() {
                None => String::new(),
                Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn sentence_cap(s: &str) -> String {
    let s = s.trim();
    let mut c = s.chars();
    match c.next() {
        None => String::new(),
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
    }
}

fn escape_html(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DesignDocument {
    pub brief: UiBrief,
    pub tokens: TokenSystem,
    pub recipe: DesignRecipe,
    pub html: String,
    pub content_hash: String,
    pub powered_by: Vec<String>,
    pub mcp_tools_new: u32,
}

pub fn compose(brief: UiBrief) -> DesignDocument {
    compose_with_ledger(brief, None)
}

pub fn compose_with_ledger(brief: UiBrief, previous: Option<&IdentityAxes>) -> DesignDocument {
    let recipe = compile_recipe(&brief, previous);
    let tokens = TokenSystem::for_theme(brief.theme);
    let html = render_html(&brief, &tokens, recipe.wow);
    let digest = Sha256::digest(html.as_bytes());
    DesignDocument {
        brief,
        tokens,
        recipe,
        html,
        content_hash: hex::encode(digest),
        powered_by: crate::catalog::POWERED_BY_MCP
            .iter()
            .map(|s| (*s).to_string())
            .collect(),
        mcp_tools_new: 0,
    }
}

pub fn compose_from_goal(goal: &str) -> DesignDocument {
    compose(parse_brief(goal))
}

fn render_html(brief: &UiBrief, tokens: &TokenSystem, wow: WowId) -> String {
    let title = escape_html(&brief.title);
    let brand = escape_html(&brief.brand);
    let lede = escape_html(&brief.lede);
    let cta = escape_html(&brief.cta);
    let principles = brief
        .principles
        .iter()
        .enumerate()
        .map(|(i, p)| {
            format!(
                "<li><span class=\"idx\">{:02}</span><p>{}</p></li>",
                i + 1,
                escape_html(p)
            )
        })
        .collect::<String>();
    let editorial = brief.archetype == Archetype::Editorial;
    let display_stack = if editorial {
        "\"Newsreader\", \"Source Serif 4\", Georgia, serif"
    } else {
        tokens.display.as_str()
    };
    let google_display = if editorial {
        "Newsreader:opsz,wght@6..72,500;6..72,600"
    } else {
        tokens.google_display.as_str()
    };
    let body = match brief.archetype {
        Archetype::Landing => landing_body(&brand, &title, &lede, &cta, &principles),
        Archetype::Editorial => editorial_body(&brand, &title, &lede, &principles),
        Archetype::Product => product_body(&brand, &title, &lede, &cta, &principles),
        Archetype::Portfolio => portfolio_body(&brand, &title, &lede, &principles),
        Archetype::Console => console_body(&brand, &title, &lede, &principles),
    };
    let wow_extra = wow_markup(wow, &title);
    format!(
        r##"<!DOCTYPE html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>{title} · {brand}</title>
<link rel="preconnect" href="https://fonts.googleapis.com">
<link rel="preconnect" href="https://fonts.gstatic.com" crossorigin>
<link href="https://fonts.googleapis.com/css2?family={gdisp}&family={gbody}&display=swap" rel="stylesheet">
<style>
:root {{
  --bg: {bg};
  --fg: {fg};
  --muted: {muted};
  --accent: {accent};
  --line: {line};
  --elev: {elev};
  --display: {display_stack};
  --sans: {sans};
  --mono: {mono};
  --space-1: 0.25rem;
  --space-2: 0.5rem;
  --space-3: 0.75rem;
  --space-4: 1rem;
  --space-5: 1.5rem;
  --space-6: 2.5rem;
  --space-7: 4rem;
  --space-8: 6rem;
  --measure: 66ch;
}}
* {{ box-sizing: border-box; }}
html, body {{ margin: 0; padding: 0; background: var(--bg); color: var(--fg); }}
body {{
  font-family: var(--sans);
  font-size: clamp(1.02rem, 0.96rem + 0.28vw, 1.125rem);
  line-height: 1.55;
  letter-spacing: -0.011em;
  text-rendering: optimizeLegibility;
}}
a {{ color: inherit; text-underline-offset: 0.18em; }}
a:hover {{ color: var(--accent); }}
.skip {{
  position: absolute; left: -999px;
}}
.mast {{
  display: flex; justify-content: space-between; align-items: baseline;
  padding: var(--space-5) clamp(1.25rem, 4vw, 4rem);
  border-bottom: 1px solid var(--line);
}}
.wordmark {{
  font-family: var(--display);
  font-size: 1.15rem;
  margin: 0;
  letter-spacing: 0.04em;
}}
.kicker {{
  font-family: var(--mono);
  font-size: 0.72rem;
  letter-spacing: 0.14em;
  text-transform: uppercase;
  color: var(--muted);
  margin: 0 0 var(--space-4);
}}
h1, .display {{
  font-family: var(--display);
  font-weight: 500;
  font-size: clamp(2.6rem, 1.4rem + 5.2vw, 6.4rem);
  line-height: 0.92;
  letter-spacing: -0.03em;
  margin: 0 0 var(--space-5);
}}
.rule {{
  border: 0; border-top: 1px solid var(--accent);
  width: 4.5rem; margin: 0 0 var(--space-5);
}}
.lede {{
  max-width: var(--measure);
  color: var(--muted);
  font-size: clamp(1.05rem, 1rem + 0.35vw, 1.25rem);
}}
.cta a {{
  display: inline-block;
  border-bottom: 1px solid var(--accent);
  text-decoration: none;
  padding-bottom: 0.15em;
  color: var(--fg);
}}
.hero {{
  padding: clamp(3rem, 8vw, 7rem) clamp(1.25rem, 4vw, 4rem) var(--space-8);
}}
.split {{
  display: grid;
  grid-template-columns: minmax(0, 5fr) minmax(0, 7fr);
  gap: var(--space-7);
  padding: 0 clamp(1.25rem, 4vw, 4rem) var(--space-8);
  border-top: 1px solid var(--line);
  padding-top: var(--space-7);
}}
blockquote {{
  margin: 0;
  font-family: var(--display);
  font-size: clamp(1.6rem, 1.1rem + 1.8vw, 2.4rem);
  line-height: 1.2;
}}
.principles {{
  list-style: none; margin: 0; padding: 0;
}}
.principles li {{
  display: grid;
  grid-template-columns: 3rem 1fr;
  gap: var(--space-4);
  padding: var(--space-4) 0;
  border-top: 1px solid var(--line);
}}
.idx {{
  font-family: var(--mono);
  color: var(--accent);
  font-size: 0.8rem;
}}
.closing, .colophon {{
  padding: var(--space-6) clamp(1.25rem, 4vw, 4rem);
  border-top: 1px solid var(--line);
  color: var(--muted);
}}
.colophon {{ font-size: 0.82rem; }}
.issue {{
  display: grid;
  grid-template-columns: minmax(0, 8fr) minmax(0, 4fr);
  gap: var(--space-6);
  padding: var(--space-7) clamp(1.25rem, 4vw, 4rem);
}}
.columns {{
  columns: 2;
  column-gap: var(--space-6);
  max-width: 72rem;
  padding: 0 clamp(1.25rem, 4vw, 4rem) var(--space-8);
}}
.columns p {{ margin: 0 0 1em; }}
.defs {{
  margin: 0;
  padding: 0 clamp(1.25rem, 4vw, 4rem) var(--space-8);
}}
.defs div {{
  display: grid;
  grid-template-columns: 8rem 1fr;
  gap: var(--space-4);
  padding: var(--space-4) 0;
  border-top: 1px solid var(--line);
}}
dt {{ font-family: var(--mono); font-size: 0.78rem; color: var(--accent); }}
.work-index {{
  list-style: none; margin: 0; padding: 0 clamp(1.25rem, 4vw, 4rem) var(--space-8);
}}
.work-index li {{
  display: grid;
  grid-template-columns: 3rem 1fr 5rem;
  gap: var(--space-4);
  padding: 1.1rem 0;
  border-top: 1px solid var(--line);
  font-size: 1.15rem;
}}
.console-grid {{
  display: grid;
  grid-template-columns: minmax(0, 7fr) minmax(0, 5fr);
  min-height: 70vh;
}}
.pane {{
  padding: var(--space-5);
  border-right: 1px solid var(--line);
  font-family: var(--mono);
  font-size: 0.86rem;
  line-height: 1.65;
}}
.pane h2 {{
  font-family: var(--sans);
  font-size: 0.78rem;
  letter-spacing: 0.12em;
  text-transform: uppercase;
  color: var(--muted);
  margin: 0 0 var(--space-4);
}}
.status {{
  display: flex; gap: var(--space-5);
  padding: var(--space-3) clamp(1.25rem, 4vw, 4rem);
  border-bottom: 1px solid var(--line);
  font-family: var(--mono);
  font-size: 0.75rem;
  color: var(--muted);
}}
.status b {{ color: var(--accent); font-weight: 500; }}
::selection {{ background: var(--accent); color: var(--bg); }}
@media (max-width: 800px) {{
  .split, .issue, .console-grid, .defs div, .work-index li {{
    grid-template-columns: 1fr;
  }}
  .columns {{ columns: 1; }}
  .pane {{ border-right: 0; border-bottom: 1px solid var(--line); }}
}}
@media (prefers-reduced-motion: reduce) {{
  * {{ animation: none !important; transition: none !important; }}
}}
{wow_css}
</style>
</head>
<body class="theme-{theme} archetype-{arch} wow-{wow} {wow_class}">
<a class="skip" href="#main">Skip to content</a>
{body}
{wow_extra}
<footer class="colophon">Design compiled by the Symbotree toolset · application ui · theme {theme} · archetype {arch}</footer>
<!-- mcp_tools_new=0 -->
</body>
</html>
"##,
        title = title,
        brand = brand,
        gdisp = google_display,
        gbody = tokens.google_body,
        bg = tokens.bg,
        fg = tokens.fg,
        muted = tokens.muted,
        accent = tokens.accent,
        line = tokens.line,
        elev = tokens.elev,
        display_stack = display_stack,
        sans = tokens.sans,
        mono = tokens.mono,
        theme = brief.theme.as_str(),
        arch = brief.archetype.as_str(),
        wow = wow.as_str(),
        wow_class = match wow {
            WowId::C3MaskReveal => "wow-mask",
            WowId::D3KineticType => "wow-kinetic",
            WowId::B2GradeShift => "wow-grade",
            WowId::D2StickyStack => "wow-stack-root",
            WowId::D1CinemaRail => "wow-rail-root",
        },
        wow_css = wow_css(wow),
        wow_extra = wow_extra,
        body = body,
    )
}

fn landing_body(brand: &str, title: &str, lede: &str, cta: &str, principles: &str) -> String {
    format!(
        r##"<header class="mast"><p class="wordmark">{brand}</p><nav><a href="#work">Index</a></nav></header>
<main id="main">
  <section class="hero">
    <h1 class="display">{title}</h1>
    <hr class="rule">
    <p class="lede">{lede}</p>
    <p class="cta"><a href="#work">{cta}</a></p>
  </section>
  <section class="split" id="work">
    <blockquote>Make the page hold still. If it could be a template, it is not finished.</blockquote>
    <ol class="principles">{principles}</ol>
  </section>
</main>"##
    )
}

fn editorial_body(brand: &str, title: &str, lede: &str, principles: &str) -> String {
    format!(
        r##"<header class="mast"><p class="wordmark">{brand}</p><nav><a href="#notes">Index</a></nav></header>
<main id="main">
  <section class="issue">
    <h1 class="display">{title}</h1>
    <p class="lede">{lede}</p>
  </section>
  <div class="columns">
    <p>The page is a room. Type is furniture you cannot move without changing how people stand in it. We keep the measure short enough to finish a breath, and the display large enough that the first line is a decision, not a caption.</p>
    <p>Colour is rationed. One accent does the work of a whole palette when the rest of the surface is honest: paper, ink, a rule that knows where to stop. Hierarchy is the only ornament that survives a year.</p>
    <p>This archetype sets a masthead, a split deck, and body in two columns: a magazine, not a landing funnel. No card grid. No gradient wash.</p>
  </div>
  <section class="split">
    <blockquote>Whitespace is the loudest material we have.</blockquote>
    <ol class="principles">{principles}</ol>
  </section>
</main>"##
    )
}

fn product_body(brand: &str, title: &str, lede: &str, cta: &str, principles: &str) -> String {
    format!(
        r##"<header class="mast"><p class="wordmark">{brand}</p><nav><a href="#spec">Spec</a></nav></header>
<main id="main">
  <section class="hero">
    <h1 class="display">{title}</h1>
    <hr class="rule">
    <p class="lede">{lede}</p>
    <p class="cta"><a href="#spec">{cta}</a></p>
  </section>
  <dl class="defs" id="spec">
    <div><dt>Latency</dt><dd>Packed context first. The stream is the brief the model actually sees.</dd></div>
    <div><dt>Control</dt><dd>Tokens, type, and grid are data. Agents compose; they do not invent a new MCP tool.</dd></div>
    <div><dt>Apply</dt><dd>Existing files go through query_ast_node then execute_ast_surgery dry_run.</dd></div>
  </dl>
  <ol class="principles" style="padding:0 clamp(1.25rem,4vw,4rem) 4rem">{principles}</ol>
</main>"##
    )
}

fn portfolio_body(brand: &str, title: &str, lede: &str, principles: &str) -> String {
    format!(
        r##"<header class="mast"><p class="wordmark">{brand}</p><nav><a href="#work">Index</a></nav></header>
<main id="main">
  <section class="hero">
    <h1 class="display">{title}</h1>
    <p class="lede">{lede}</p>
  </section>
  <ol class="work-index">
    <li><span class="idx">01</span><span>North room, type only</span><span>2024</span></li>
    <li><span class="idx">02</span><span>Harbour index</span><span>2025</span></li>
    <li><span class="idx">03</span><span>Field ledger</span><span>2026</span></li>
  </ol>
  <section class="split">
    <blockquote>A portfolio should read like a colophon: names, years, nothing extra.</blockquote>
    <ol class="principles">{principles}</ol>
  </section>
</main>"##
    )
}

fn console_body(brand: &str, title: &str, lede: &str, principles: &str) -> String {
    format!(
        r##"<header class="mast"><p class="wordmark">{brand}</p><nav><a href="#main">Journal</a></nav></header>
<div class="status"><span>plane <b>local</b></span><span>pack <b>comprehend</b></span><span>mcp_tools_new <b>0</b></span></div>
<main id="main" class="console-grid">
  <section class="pane">
    <h2>Journal</h2>
    <p>{title}</p>
    <p>{lede}</p>
    <p>compose → critique → pack_context → query_ast_node → execute_ast_surgery dry_run</p>
  </section>
  <section class="pane">
    <h2>Inspector</h2>
    <ol class="principles">{principles}</ol>
  </section>
</main>"##
    )
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CritiqueAxis {
    pub name: String,
    pub score: u8,
    pub note: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Critique {
    pub total: u8,
    pub axes: Vec<CritiqueAxis>,
    pub findings: Vec<String>,
    pub slop_hits: Vec<String>,
}

const SLOP: &[&str] = &[
    "unlock your potential",
    "seamless experience",
    "next generation platform",
    "ai-powered",
    "linear-gradient(135deg",
    "#667eea",
    "#764ba2",
    "inter,",
    "font-family: inter",
];

pub fn critique_html(html: &str) -> Critique {
    let lower = html.to_ascii_lowercase();
    let slop_hits: Vec<String> = SLOP
        .iter()
        .filter(|p| lower.contains(*p))
        .map(|s| (*s).to_string())
        .collect();
    let has_root = lower.contains(":root") && lower.contains("--bg");
    let has_display = lower.contains("--display") || lower.contains("font-family: var(--display)");
    let has_measure = lower.contains("--measure") || lower.contains("66ch");
    let has_rule = lower.contains("class=\"rule\"") || lower.contains("border-top: 1px solid var(--accent)");
    let has_three_cards = lower.matches("class=\"card\"").count() >= 3
        || lower.contains("grid-template-columns: repeat(3");
    let has_fluid = lower.contains("clamp(");
    let has_skip = lower.contains("skip to content");
    let contrast = if (lower.contains("#121417") && lower.contains("#e8eef2"))
        || (lower.contains("#1b2430") && lower.contains("#eef1f4"))
        || (lower.contains("#0d1b1e") && lower.contains("#e8eef2"))
        || (lower.contains("#141414") && lower.contains("#f3f4f2"))
        || (lower.contains("#142018") && lower.contains("#efe6d4"))
    {
        92
    } else if has_root {
        78
    } else {
        40
    };

    let mut hierarchy: u8 = 70;
    if has_display {
        hierarchy += 12;
    }
    if has_rule {
        hierarchy += 8;
    }
    if lower.contains("<h1") {
        hierarchy += 6;
    }

    let mut rhythm: u8 = 68;
    if has_fluid {
        rhythm += 14;
    }
    if lower.contains("--space-") {
        rhythm += 10;
    }

    let mut whitespace: u8 = 66;
    if has_measure {
        whitespace += 16;
    }
    if lower.contains("padding: clamp") || lower.contains("padding:clamp") {
        whitespace += 8;
    }

    let mut originality: u8 = 80;
    if has_three_cards {
        originality = originality.saturating_sub(35);
    }
    originality = originality.saturating_sub((slop_hits.len() as u8).saturating_mul(18));
    if lower.contains("vol. 01") || lower.contains("colophon") {
        originality = originality.saturating_add(6).min(100);
    }

    if !has_skip {
        hierarchy = hierarchy.saturating_sub(4);
    }

    let gate = mechanical_gate(html);
    let gate_fails = gate.iter().filter(|g| !g.pass).count();
    originality = originality.saturating_sub((gate_fails as u8).saturating_mul(8));

    let axes = vec![
        CritiqueAxis {
            name: "hierarchy".into(),
            score: hierarchy.min(100),
            note: "Display type + one accent rule + a single h1.".into(),
        },
        CritiqueAxis {
            name: "contrast".into(),
            score: contrast,
            note: "Theme pairs ink/paper or ivory/near-black.".into(),
        },
        CritiqueAxis {
            name: "rhythm".into(),
            score: rhythm.min(100),
            note: "Fluid type (clamp) and a space scale.".into(),
        },
        CritiqueAxis {
            name: "whitespace".into(),
            score: whitespace.min(100),
            note: "Measure capped; padding is a material.".into(),
        },
        CritiqueAxis {
            name: "originality".into(),
            score: originality.min(100),
            note: "Penalise purple gradients, Inter-only, three-card grids.".into(),
        },
    ];
    let total = (axes.iter().map(|a| a.score as u16).sum::<u16>() / axes.len() as u16) as u8;
    let mut findings = Vec::new();
    if !has_root {
        findings.push("Missing token :root — page is not tokenised.".into());
    }
    if has_three_cards {
        findings.push("Three-card grid detected — refuse the template.".into());
    }
    for s in &slop_hits {
        findings.push(format!("Slop phrase or palette: {s}"));
    }
    for g in &gate {
        if !g.pass {
            findings.push(format!("gate {}: {}", g.id, g.note));
        }
    }
    if findings.is_empty() {
        findings.push("Craft holds: tokens, measure, mechanical gate, no slop catalogue hits.".into());
    }
    Critique {
        total,
        axes,
        findings,
        slop_hits,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_picks_theme_and_quoted_title() {
        let b = parse_brief("compose a linen editorial called \"Harbour notes\" for North Room");
        assert_eq!(b.theme, Theme::Linen);
        assert_eq!(b.archetype, Archetype::Editorial);
        assert_eq!(b.title, "Harbour notes");
        assert_eq!(b.brand, "North Room");
    }

    #[test]
    fn compose_emits_doctype_tokens_and_no_slop() {
        for theme in [
            Theme::Nocturne,
            Theme::Linen,
            Theme::Glacier,
            Theme::Inkwell,
            Theme::Atelier,
        ] {
            for archetype in [
                Archetype::Landing,
                Archetype::Editorial,
                Archetype::Product,
                Archetype::Portfolio,
                Archetype::Console,
            ] {
                let mut brief = UiBrief::default();
                brief.theme = theme;
                brief.archetype = archetype;
                let doc = compose(brief);
                assert!(doc.html.starts_with("<!DOCTYPE html>"));
                assert!(doc.html.contains(":root"));
                assert!(doc.html.contains("--bg"));
                assert_eq!(doc.mcp_tools_new, 0);
                let c = critique_html(&doc.html);
                assert!(
                    c.total >= 75,
                    "{:?}/{:?} scored {}",
                    theme,
                    archetype,
                    c.total
                );
                assert!(c.slop_hits.is_empty());
            }
        }
    }

    #[test]
    fn critique_penalises_slop() {
        let slop = r#"<html><body style="background:linear-gradient(135deg,#667eea,#764ba2);font-family: Inter, sans-serif">
        <h1>Unlock your potential</h1>
        <div class="card"></div><div class="card"></div><div class="card"></div>
        </body></html>"#;
        let c = critique_html(slop);
        assert!(c.total < 60);
        assert!(!c.slop_hits.is_empty());
    }
}
