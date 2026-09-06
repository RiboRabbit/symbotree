//! Craft atlas distilled from outstanding UI repos.
//!
//! Method, not source: Higgsfield websites skill (recipe / wow / ledger /
//! review gate), plus the ingredient registries those pipelines actually
//! reach for (Radix, shadcn, Aceternity, Magic UI, React Bits, 21st.dev,
//! Motion, GSAP). We do not import those packages and we do not register
//! a new MCP tool. Agents get a compile-time atlas + mechanical checks.

use crate::ui::{Archetype, Theme, UiBrief};
use serde::{Deserialize, Serialize};

/// Public ingredient map. Agents may fetch these; the toolset never vendors them.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct IngredientRepo {
    pub id: String,
    pub role: String,
    pub url: String,
    pub absorb: String,
}

pub fn ingredient_atlas() -> Vec<IngredientRepo> {
    vec![
        IngredientRepo {
            id: "higgsfield-websites".into(),
            role: "pipeline".into(),
            url: "https://github.com/higgsfield-ai/skills/tree/HEAD/higgsfield-websites".into(),
            absorb: "Phased brief: recipe floor, one Tier-1 wow, anti-convergence ledger, mechanical review gate. Independent brand on marketing sites. Locked system on product consoles.".into(),
        },
        IngredientRepo {
            id: "radix-themes".into(),
            role: "primitives".into(),
            url: "https://github.com/radix-ui/themes".into(),
            absorb: "Accessible primitives and tokens. Own the code; do not restyle a locked system.".into(),
        },
        IngredientRepo {
            id: "shadcn-ui".into(),
            role: "owned-components".into(),
            url: "https://ui.shadcn.com".into(),
            absorb: "Copy-paste components you own. Never ship the default theme unchanged.".into(),
        },
        IngredientRepo {
            id: "aceternity-ui".into(),
            role: "cinematic-marketing".into(),
            url: "https://ui.aceternity.com".into(),
            absorb: "One cinematic beat, not a page of glow cards. Heavy Three.js only when the spine needs it.".into(),
        },
        IngredientRepo {
            id: "magic-ui".into(),
            role: "polished-blocks".into(),
            url: "https://magicui.design".into(),
            absorb: "Reusable motion blocks. Seasoning, never the whole identity.".into(),
        },
        IngredientRepo {
            id: "react-bits".into(),
            role: "customizable-effects".into(),
            url: "https://github.com/DavidHDev/react-bits".into(),
            absorb: "Text and background effects you can reshape. Prefer CSS/transform over layout animation.".into(),
        },
        IngredientRepo {
            id: "21st-dev".into(),
            role: "registry".into(),
            url: "https://21st.dev".into(),
            absorb: "Community registry for agent-pulled components. Pick one, adapt tokens, do not collage five aesthetics.".into(),
        },
        IngredientRepo {
            id: "motion".into(),
            role: "engine".into(),
            url: "https://motion.dev".into(),
            absorb: "Spring physics, scroll progress, reduced-motion fallback. Animate transform and opacity only.".into(),
        },
        IngredientRepo {
            id: "gsap".into(),
            role: "scroll-cinema".into(),
            url: "https://github.com/greensock/GSAP".into(),
            absorb: "Pin/scrub timelines for marketing cinema. Static fallback when the timeline cannot finish.".into(),
        },
    ]
}

/// CSS-safe Tier-1 techniques we can emit without a video/3D pipeline.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WowId {
    D2StickyStack,
    D3KineticType,
    C3MaskReveal,
    D1CinemaRail,
    B2GradeShift,
}

impl WowId {
    pub fn as_str(self) -> &'static str {
        match self {
            Self::D2StickyStack => "d2_sticky_stack",
            Self::D3KineticType => "d3_kinetic_type",
            Self::C3MaskReveal => "c3_mask_reveal",
            Self::D1CinemaRail => "d1_cinema_rail",
            Self::B2GradeShift => "b2_grade_shift",
        }
    }

    pub fn family(self) -> &'static str {
        match self {
            Self::D2StickyStack | Self::D3KineticType | Self::D1CinemaRail => "spatial",
            Self::C3MaskReveal => "canvas_lite",
            Self::B2GradeShift => "layered_depth",
        }
    }

    pub fn why(self, spine: &str) -> String {
        match self {
            Self::D2StickyStack => {
                format!("Sticky-stack chapters enact '{spine}' as stacked rooms the visitor peels.")
            }
            Self::D3KineticType => {
                format!("Kinetic type enacts '{spine}' when the voice is the product.")
            }
            Self::C3MaskReveal => {
                format!("Mask reveal enacts '{spine}' by opening the page through the headline.")
            }
            Self::D1CinemaRail => {
                format!("Horizontal rail enacts '{spine}' by rotating the scroll axis.")
            }
            Self::B2GradeShift => {
                format!("Grade-shift enacts '{spine}' because the surface notices the cursor.")
            }
        }
    }

    pub fn all() -> [WowId; 5] {
        [
            Self::D2StickyStack,
            Self::D3KineticType,
            Self::C3MaskReveal,
            Self::D1CinemaRail,
            Self::B2GradeShift,
        ]
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct IdentityAxes {
    pub palette_family: String,
    pub type_pairing: String,
    pub hero_architecture: String,
    pub wow: WowId,
    pub cta_garment: String,
    pub corner_language: String,
}

impl IdentityAxes {
    pub fn from_brief(brief: &UiBrief, wow: WowId) -> Self {
        Self {
            palette_family: palette_family(brief.theme),
            type_pairing: type_pairing(brief.theme, brief.archetype),
            hero_architecture: hero_architecture(brief.archetype),
            wow,
            cta_garment: cta_garment(wow),
            corner_language: corner_language(brief.theme),
        }
    }

    pub fn differ_count(&self, other: &IdentityAxes) -> usize {
        let mut n = 0;
        if self.palette_family != other.palette_family {
            n += 1;
        }
        if self.type_pairing != other.type_pairing {
            n += 1;
        }
        if self.hero_architecture != other.hero_architecture {
            n += 1;
        }
        if self.wow != other.wow {
            n += 1;
        }
        if self.cta_garment != other.cta_garment {
            n += 1;
        }
        if self.corner_language != other.corner_language {
            n += 1;
        }
        n
    }
}

fn palette_family(theme: Theme) -> String {
    match theme {
        Theme::Nocturne => "cold_luxury".into(),
        Theme::Linen => "cobalt_cream".into(),
        Theme::Glacier => "stone_teal".into(),
        Theme::Inkwell => "paper_brick".into(),
        Theme::Atelier => "forest_bone".into(),
    }
}

fn type_pairing(theme: Theme, archetype: Archetype) -> String {
    if archetype == Archetype::Editorial {
        return "newsreader_source_sans".into();
    }
    match theme {
        Theme::Nocturne => "outfit_plex_mono".into(),
        Theme::Linen => "instrument_plex".into(),
        Theme::Glacier => "instrument_plex_mono".into(),
        Theme::Inkwell => "plex_sans_serif_body".into(),
        Theme::Atelier => "figtree_plex_mono".into(),
    }
}

fn hero_architecture(archetype: Archetype) -> String {
    match archetype {
        Archetype::Landing => "asymmetric_split".into(),
        Archetype::Editorial => "masthead_deck".into(),
        Archetype::Product => "spec_rail".into(),
        Archetype::Portfolio => "index_list".into(),
        Archetype::Console => "two_pane".into(),
    }
}

fn cta_garment(wow: WowId) -> String {
    match wow {
        WowId::D2StickyStack => "hairline_underline".into(),
        WowId::D3KineticType => "weight_shift".into(),
        WowId::C3MaskReveal => "cutout_frame".into(),
        WowId::D1CinemaRail => "rail_chip".into(),
        WowId::B2GradeShift => "flood_fill".into(),
    }
}

fn corner_language(theme: Theme) -> String {
    match theme {
        Theme::Nocturne | Theme::Inkwell => "hairline_ruled".into(),
        Theme::Linen | Theme::Glacier => "sharp".into(),
        Theme::Atelier => "soft_12".into(),
    }
}

pub fn select_wow(brief: &UiBrief, previous: Option<&IdentityAxes>) -> WowId {
    let preferred = match brief.archetype {
        Archetype::Landing => WowId::C3MaskReveal,
        Archetype::Editorial => WowId::D2StickyStack,
        Archetype::Product => WowId::B2GradeShift,
        Archetype::Portfolio => WowId::D1CinemaRail,
        Archetype::Console => WowId::D3KineticType,
    };
    if let Some(prev) = previous {
        if prev.wow != preferred {
            return preferred;
        }
        return WowId::all()
            .into_iter()
            .find(|w| *w != prev.wow)
            .unwrap_or(preferred);
    }
    preferred
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DesignRecipe {
    pub spine: String,
    pub wow: WowId,
    pub wow_why: String,
    pub axes: IdentityAxes,
    pub ledger_ok: bool,
    pub differ_count: usize,
    pub rules: Vec<String>,
    pub ingredients: Vec<IngredientRepo>,
    pub mcp_tools_new: u32,
}

pub fn compile_recipe(brief: &UiBrief, previous: Option<&IdentityAxes>) -> DesignRecipe {
    let wow = select_wow(brief, previous);
    let axes = IdentityAxes::from_brief(brief, wow);
    let differ = previous.map(|p| axes.differ_count(p)).unwrap_or(6);
    DesignRecipe {
        spine: brief.title.clone(),
        wow,
        wow_why: wow.why(&brief.title),
        axes,
        ledger_ok: previous.is_none() || differ >= 4,
        differ_count: differ,
        rules: vec![
            "One accent. Neutral base. No purple glow, no graphite-plus-orange, no beige-brass default.".into(),
            "Sans as default. Serif only for a named editorial brief.".into(),
            "Hero: one headline, one lede, one CTA. No kicker strip.".into(),
            "One Tier-1 wow. Banned as the wow: fade-in, particles, marquee, tilt cards.".into(),
            "No em-dash in visible copy. CTA label reused page-wide. Primary CTA at most three words.".into(),
            "prefers-reduced-motion must kill the wow and leave a composed static page.".into(),
        ],
        ingredients: ingredient_atlas(),
        mcp_tools_new: 0,
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct GateHit {
    pub id: String,
    pub pass: bool,
    pub note: String,
}

pub fn mechanical_gate(html: &str) -> Vec<GateHit> {
    let lower = html.to_ascii_lowercase();
    let visible = strip_style_and_script(html);
    vec![
        GateHit {
            id: "em_dash".into(),
            pass: !visible.contains('—') && !visible.contains('–'),
            note: "Visible copy must not use em or en dashes.".into(),
        },
        GateHit {
            id: "filler_verbs".into(),
            pass: !contains_any(
                &visible.to_ascii_lowercase(),
                &[
                    "elevate your",
                    "seamless experience",
                    "unleash",
                    "next-gen",
                    "revolutionize",
                ],
            ),
            note: "No filler-verb marketing.".into(),
        },
        GateHit {
            id: "three_card_row".into(),
            pass: lower.matches("class=\"card\"").count() < 3 && !lower.contains("repeat(3"),
            note: "No equal three-card feature row.".into(),
        },
        GateHit {
            id: "banned_purple".into(),
            pass: !contains_any(&lower, &["#667eea", "#764ba2", "#8b5cf6", "#a855f7"]),
            note: "No AI purple glow palette.".into(),
        },
        GateHit {
            id: "banned_ember".into(),
            pass: !contains_any(&lower, &["#ff5c1a", "#ff6b35", "#f97316", "#ea580c"]),
            note: "No graphite-plus-ember default.".into(),
        },
        GateHit {
            id: "eyebrow_ration".into(),
            pass: visible.matches("kicker").count() <= 1,
            note: "At most one eyebrow-class kicker.".into(),
        },
        GateHit {
            id: "reduced_motion".into(),
            pass: lower.contains("prefers-reduced-motion"),
            note: "Wow must die under reduced motion.".into(),
        },
        GateHit {
            id: "token_root".into(),
            pass: lower.contains(":root") && lower.contains("--bg"),
            note: "Page is tokenised.".into(),
        },
    ]
}

fn strip_style_and_script(html: &str) -> String {
    let mut out = String::with_capacity(html.len());
    let mut rest = html;
    while let Some(start) = rest.find("<style") {
        out.push_str(&rest[..start]);
        if let Some(end) = rest[start..].find("</style>") {
            rest = &rest[start + end + 8..];
        } else {
            rest = "";
            break;
        }
    }
    out.push_str(rest);
    out
}

fn contains_any(hay: &str, needles: &[&str]) -> bool {
    needles.iter().any(|n| hay.contains(n))
}

pub fn wow_css(wow: WowId) -> &'static str {
    match wow {
        WowId::D2StickyStack => {
            r#"
.wow-stack { display: block; }
.wow-stack article { position: sticky; top: 0; min-height: 70vh; padding: clamp(2rem, 6vw, 5rem) clamp(1.25rem, 4vw, 4rem); background: var(--elev); border-top: 1px solid var(--line); }
"#
        }
        WowId::D3KineticType => {
            r#"
.wow-kinetic .display { display: inline-block; animation: kinetic-shift 7s ease-in-out infinite alternate; }
@keyframes kinetic-shift { from { letter-spacing: -0.04em; transform: translateY(0); } to { letter-spacing: 0.01em; transform: translateY(-0.04em); } }
@media (prefers-reduced-motion: reduce) { .wow-kinetic .display { animation: none; } }
"#
        }
        WowId::C3MaskReveal => {
            r#"
.wow-mask .display { -webkit-background-clip: text; background-clip: text; color: transparent; background-image: linear-gradient(180deg, var(--fg) 40%, var(--accent)); }
.hero { position: relative; }
.hero::after { content: ""; position: absolute; inset: 0; pointer-events: none; background: radial-gradient(circle at 20% 20%, transparent 40%, var(--bg) 78%); mix-blend-mode: multiply; opacity: 0.35; }
@media (prefers-reduced-motion: reduce) { .hero::after { display: none; } .wow-mask .display { color: var(--fg); background: none; } }
"#
        }
        WowId::D1CinemaRail => {
            r#"
.wow-rail { display: flex; gap: var(--space-6); overflow-x: auto; scroll-snap-type: x mandatory; padding: var(--space-6) clamp(1.25rem, 4vw, 4rem) var(--space-8); }
.wow-rail figure { flex: 0 0 min(78vw, 36rem); scroll-snap-align: start; min-height: 16rem; margin: 0; padding: var(--space-6); background: var(--elev); border: 1px solid var(--line); }
"#
        }
        WowId::B2GradeShift => {
            r#"
.wow-grade { transition: background-color 240ms ease, color 240ms ease; }
.wow-grade:hover { background: var(--elev); }
.wow-grade .cta a { box-shadow: inset 0 0 0 1px var(--accent); padding: 0.35em 0.7em; text-decoration: none; border-bottom: 0; }
.wow-grade:hover .cta a { background: var(--accent); color: var(--bg); }
@media (prefers-reduced-motion: reduce) { .wow-grade { transition: none; } }
"#
        }
    }
}

pub fn wow_markup(wow: WowId, title: &str) -> String {
    match wow {
        WowId::D2StickyStack => format!(
            r#"<section class="wow-stack" aria-label="chapters">
  <article><h2>Room one</h2><p>{title} starts as a single measure.</p></article>
  <article><h2>Room two</h2><p>The next chapter peels over the last. Nothing fades in from nowhere.</p></article>
</section>"#
        ),
        WowId::D1CinemaRail => r#"<section class="wow-rail" aria-label="rail">
  <figure><figcaption>Plate 01</figcaption><p>A wide beat. Scroll sideways, not down.</p></figure>
  <figure><figcaption>Plate 02</figcaption><p>The axis rotation is the surprise.</p></figure>
  <figure><figcaption>Plate 03</figcaption><p>Stop when the copy has said the thing.</p></figure>
</section>"#
            .into(),
        _ => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn atlas_names_higgsfield_and_owned_registries() {
        let ids: Vec<_> = ingredient_atlas().into_iter().map(|r| r.id).collect();
        assert!(ids.contains(&"higgsfield-websites".into()));
        assert!(ids.contains(&"shadcn-ui".into()));
        assert!(ids.contains(&"aceternity-ui".into()));
        assert!(ids.contains(&"react-bits".into()));
    }

    #[test]
    fn consecutive_builds_differ_on_four_axes() {
        let a = UiBrief {
            theme: Theme::Nocturne,
            archetype: Archetype::Landing,
            ..Default::default()
        };
        let r1 = compile_recipe(&a, None);
        let b = UiBrief {
            theme: Theme::Glacier,
            archetype: Archetype::Product,
            ..a.clone()
        };
        let r2 = compile_recipe(&b, Some(&r1.axes));
        assert!(r2.ledger_ok);
        assert!(r2.differ_count >= 4);
        assert_eq!(r2.mcp_tools_new, 0);
    }
}
