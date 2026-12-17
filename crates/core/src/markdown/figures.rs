//! Formulas (RaTeX) and diagrams (Merman), drawn as SVG and kept in a small cache.

use std::{
    num::NonZeroUsize,
    panic::{AssertUnwindSafe, catch_unwind},
    sync::{Arc, LazyLock, Mutex, MutexGuard},
};

use base64::{Engine, engine::general_purpose::STANDARD};
use lru::LruCache;

use super::theme::Theme;

type Figure = Result<Arc<str>, Arc<str>>;

#[derive(PartialEq, Eq, Hash)]
enum Source {
    Math(String, bool),
    Diagram(String, Theme),
}

static CACHE: LazyLock<Mutex<LruCache<Source, Figure>>> =
    LazyLock::new(|| Mutex::new(LruCache::new(NonZeroUsize::new(300).expect("not zero"))));

fn cache() -> MutexGuard<'static, LruCache<Source, Figure>> {
    CACHE.lock().unwrap_or_else(|e| e.into_inner())
}

/// Sources and drawings can come from protected notes, so locking them empties the cache.
pub fn clear_cache() {
    cache().clear();
}

/// Both libraries read text typed by hand: a panic inside them becomes an error in the preview.
fn cached(source: Source, draw: impl FnOnce() -> Result<String, String>) -> Figure {
    if let Some(hit) = cache().get(&source) {
        return hit.clone();
    }
    let figure = catch_unwind(AssertUnwindSafe(draw)).unwrap_or_else(|_| Err("internal error".into())).map(Arc::from).map_err(Arc::from);
    cache().put(source, figure.clone());
    figure
}

const MAX_SOURCE: usize = 50_000;

/// An inline SVG that follows the colour and the size of the surrounding text.
pub fn math(tex: &str, display: bool) -> Figure {
    let tex = tex.trim();
    cached(Source::Math(tex.to_owned(), display), || draw_math(tex, display))
}

fn draw_math(tex: &str, display: bool) -> Result<String, String> {
    use ratex_layout::{LayoutOptions, layout, to_display_list};
    use ratex_types::math_style::MathStyle;

    if tex.is_empty() || tex.len() > MAX_SOURCE {
        return Err("empty or too long".into());
    }
    let nodes = ratex_parser::parser::Parser::new(tex).parse().map_err(|e| e.to_string())?;
    let style = if display { MathStyle::Display } else { MathStyle::Text };
    let list = to_display_list(&layout(&nodes, &LayoutOptions::default().with_style(style)));
    // Room for strokes that touch the edge, in em.
    const PAD: f64 = 0.06;
    let svg = ratex_svg::render_to_svg(
        &list,
        &ratex_svg::SvgOptions { font_size: 100.0, padding: PAD * 100.0, stroke_width: 4.0, embed_glyphs: true, font_dir: String::new() },
    );
    let body = svg.find('>').map(|i| &svg[i + 1..]).ok_or("no drawing")?;
    let (w, h) = (list.width + 2.0 * PAD, list.height + list.depth + 2.0 * PAD);
    Ok(format!(
        "<svg viewBox=\"0 0 {:.2} {:.2}\" style=\"width:{w:.3}em;height:{h:.3}em;vertical-align:{:.3}em\" aria-hidden=\"true\">{}",
        w * 100.0,
        h * 100.0,
        -(list.depth + PAD),
        body.replace("rgba(0,0,0,1)", "currentColor")
    ))
}

/// A diagram as an `<img>` source with its size. As an image the SVG cannot run scripts, load anything, or
/// style the page around it, whatever the note contains.
pub struct Diagram {
    pub src: String,
    pub width: f64,
    pub height: f64,
}

pub fn diagram(source: &str, theme: Theme) -> Result<Diagram, Arc<str>> {
    let svg = diagram_svg(source, theme)?;
    let numbers: Vec<f64> = svg
        .split_once("viewBox=\"")
        .and_then(|(_, rest)| rest.split_once('"'))
        .map(|(size, _)| size.split_whitespace().filter_map(|n| n.parse().ok()).collect())
        .unwrap_or_default();
    let (width, height) = match numbers[..] {
        [_, _, w, h] if w > 0.0 && h > 0.0 => (w, h),
        _ => (600.0, 400.0),
    };
    Ok(Diagram { src: format!("data:image/svg+xml;base64,{}", STANDARD.encode(svg.as_bytes())), width, height })
}

pub fn diagram_svg(source: &str, theme: Theme) -> Figure {
    cached(Source::Diagram(source.to_owned(), theme), || draw_diagram(source, theme))
}

fn draw_diagram(source: &str, theme: Theme) -> Result<String, String> {
    use merman::{
        MermaidEngine, OperationControl, ParseOptions, RenderOutput, RenderRequest, Renderer, SourcePresentationConfig, SvgRequest,
        svg::SvgRenderOptions,
    };

    if source.len() > MAX_SOURCE {
        return Err("too long".into());
    }
    let p = theme.palette();
    let config = SourcePresentationConfig::from_value(serde_json::json!({
        "theme": "base",
        "look": "classic",
        "htmlLabels": false,
        "flowchart": { "htmlLabels": false },
        // Fonts of the two systems: an image cannot use the ones bundled with the app.
        "fontFamily": "'Segoe UI', Roboto, sans-serif",
        "themeVariables": {
            "darkMode": theme.dark,
            "background": p.paper,
            "primaryColor": p.wash,
            "primaryBorderColor": p.accent,
            "primaryTextColor": p.ink,
            "lineColor": p.soft,
            "textColor": p.ink,
            "edgeLabelBackground": p.paper,
            "noteBkgColor": p.ground,
            "noteBorderColor": p.line,
            "noteTextColor": p.ink
        }
    }));
    let request = SvgRequest { options: SvgRenderOptions { diagram_id: Some("mkii".into()), ..Default::default() }, ..Default::default() };
    let output = Renderer::new()
        .with_presentation_engine(MermaidEngine::new().with_site_config(config))
        .with_parse_options(ParseOptions::strict())
        .render(RenderRequest::svg(source, OperationControl::new(), request))
        .map_err(|e| e.to_string())?;
    match output {
        RenderOutput::Svg(Some(svg)) => Ok(svg.svg().to_owned()),
        _ => Err("no Mermaid diagram type detected".into()),
    }
}

#[cfg(test)]
mod tests {
    use super::{super::theme::Accent, *};

    const THEME: Theme = Theme { accent: Accent::Petrolio, dark: false };

    #[test]
    fn formulas_follow_the_text_colour() {
        let svg = math("e^{i\\pi}+1=0", false).unwrap();
        assert!(svg.starts_with("<svg ") && svg.ends_with("</svg>"));
        assert!(svg.contains("currentColor") && !svg.contains("<text"));
    }

    #[test]
    fn mistakes_are_reported_not_drawn() {
        assert!(math("\\frac{", true).is_err());
        assert!(diagram("flowchart LR\n A -->", THEME).is_err());
        assert!(diagram("testo qualsiasi", THEME).is_err());
    }

    #[test]
    fn diagrams_become_images_with_a_size() {
        let d = diagram("flowchart LR\n A[Uno] --> B[Due]", THEME).unwrap();
        assert!(d.src.starts_with("data:image/svg+xml;base64,"));
        assert!(d.width > 50.0 && d.height > 20.0);
    }

    #[test]
    fn deep_nesting_does_not_crash() {
        let _ = math(&"{".repeat(20_000), true);
        let _ = math(&format!("{}x{}", "\\sqrt{".repeat(3_000), "}".repeat(3_000)), true);
    }
}
