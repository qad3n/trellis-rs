use crate::error::RenderError;
use ab_glyph_rasterizer::{Point, Rasterizer, point};
use skrifa::instance::{LocationRef, Size};
use skrifa::metrics::{BoundingBox, Metrics};
use skrifa::outline::{DrawSettings, HintingInstance, HintingOptions, OutlineGlyph, OutlinePen, Target};
use skrifa::{FontRef, GlyphId, MetadataProvider};
use trellis_core::{FxHashMap, Vec2};

const OPAQUE: f32 = 255.0;
// bold stems break up under it
const HINTED: u32 = 9;

// one glyph ready for atlas
#[derive(Clone, Debug, Default)]
pub(crate) struct Drawn {
    pub(crate) m_width: u32,
    pub(crate) m_height: u32,
    // top left from pen on baseline
    pub(crate) m_offset: Vec2,
    // whole pixels
    pub(crate) m_advance: f32,
    pub(crate) m_coverage: Vec<u8>,
}

#[derive(Clone, Copy, Debug)]
enum Stroke {
    Line([Point; 2]),
    Quad([Point; 3]),
    Cubic([Point; 4]),
}

impl Stroke {
    fn points(&self) -> &[Point] {
        match self {
            Self::Line(points) => points,
            Self::Quad(points) => points,
            Self::Cubic(points) => points,
        }
    }
}

// outline with y down
#[derive(Default)]
struct Path {
    m_strokes: Vec<Stroke>,
    m_start: Point,
    m_pen: Point,
}

impl OutlinePen for Path {
    fn move_to(&mut self, x: f32, y: f32) {
        self.m_start = point(x, -y);
        self.m_pen = self.m_start;
    }

    fn line_to(&mut self, x: f32, y: f32) {
        let end: Point = point(x, -y);
        self.m_strokes.push(Stroke::Line([self.m_pen, end]));

        self.m_pen = end;
    }

    fn quad_to(&mut self, bendX: f32, bendY: f32, x: f32, y: f32) {
        let end: Point = point(x, -y);
        self.m_strokes.push(Stroke::Quad([self.m_pen, point(bendX, -bendY), end]));

        self.m_pen = end;
    }

    fn curve_to(&mut self, bendX: f32, bendY: f32, turnX: f32, turnY: f32, x: f32, y: f32) {
        let end: Point = point(x, -y);
        self.m_strokes.push(Stroke::Cubic([self.m_pen, point(bendX, -bendY), point(turnX, -turnY), end]));

        self.m_pen = end;
    }

    fn close(&mut self) {
        self.m_strokes.push(Stroke::Line([self.m_pen, self.m_start]));

        self.m_pen = self.m_start;
    }
}

impl Path {
    // least and largest whole pixels around it
    fn bounds(&self) -> Option<(Vec2, Vec2)> {
        self.m_strokes
            .iter()
            .flat_map(Stroke::points)
            .map(|at| Vec2::new(at.x, at.y))
            .fold(None, |bounds: Option<(Vec2, Vec2)>, at| {
                let (least, most): (Vec2, Vec2) = bounds.unwrap_or((at, at));
                Some((least.min(at), most.max(at)))
            })
            .map(|(least, most)| (least.floor(), most.ceil()))
    }

    fn cover(&self, advance: f32) -> Drawn {
        let (least, most): (Vec2, Vec2) = self.bounds().unwrap_or_default();
        let size: Vec2 = most - least;
        let (width, height): (usize, usize) = (size.x as usize, size.y as usize);
        let mut coverage: Vec<u8> = vec![0; width * height];
        if !coverage.is_empty() {
            let mut rasterizer: Rasterizer = Rasterizer::new(width, height);
            let shift = |at: Point| point(at.x - least.x, at.y - least.y);
            for stroke in &self.m_strokes {
                match stroke.to_owned() {
                    Stroke::Line([start, end]) => rasterizer.draw_line(shift(start), shift(end)),
                    Stroke::Quad([start, bend, end]) => rasterizer.draw_quad(shift(start), shift(bend), shift(end)),

                    Stroke::Cubic([start, bend, turn, end]) => {
                        rasterizer.draw_cubic(shift(start), shift(bend), shift(turn), shift(end));
                    }
                }
            }
            rasterizer.for_each_pixel(|index, share| {
                if let Some(texel) = coverage.get_mut(index) {
                    *texel = (share.abs().min(1.0) * OPAQUE).round() as u8;
                }
            });
        }

        Drawn {
            m_width: width as u32,
            m_height: height as u32,
            m_offset: least,
            m_advance: advance,
            m_coverage: coverage,
        }
    }
}

// one font file and its hints per size
pub(crate) struct Face {
    m_bytes: Vec<u8>,
    m_hints: FxHashMap<u32, Option<HintingInstance>>,
}

impl Face {
    pub(crate) fn load(bytes: &[u8]) -> Result<Self, RenderError> {
        let font: FontRef<'_> = FontRef::from_index(bytes, 0).map_err(|error| RenderError::Font(error.to_string()))?;
        if font.outline_glyphs().format().is_none() {
            return Err(RenderError::Font("no outlines".to_string()));
        }

        Ok(Self { m_bytes: bytes.to_vec(), m_hints: FxHashMap::default() })
    }

    // checked on load
    fn font(&self) -> Option<FontRef<'_>> { FontRef::from_index(&self.m_bytes, 0).ok() }

    pub(crate) fn has(&self, character: char) -> bool {
        self.font().is_some_and(|font| known(&font, character).is_some())
    }

    // ascent and line height
    pub(crate) fn line(&self, size: u32) -> (f32, f32) {
        let size: f32 = size as f32;
        self.font().map_or((size, size), |font| {
            let metrics: Metrics = font.metrics(Size::new(size), LocationRef::default());
            (metrics.ascent, metrics.ascent - metrics.descent + metrics.leading)
        })
    }

    // height of capital letter
    pub(crate) fn capital(&self, size: u32) -> f32 {
        let top = |font: FontRef<'_>| {
            let glyph: GlyphId = known(&font, 'H')?;
            let bounds: BoundingBox =
                font.glyph_metrics(Size::new(size as f32), LocationRef::default()).bounds(glyph)?;
            Some(bounds.y_max)
        };
        self.font().and_then(top).unwrap_or_else(|| self.line(size).0)
    }

    // stems on whole pixels, box of font for unknown character
    pub(crate) fn hinted(&mut self, character: char, size: u32) -> Option<Drawn> {
        let font: FontRef<'_> = FontRef::from_index(&self.m_bytes, 0).ok()?;
        let hints: &Option<HintingInstance> = self.m_hints.entry(size).or_insert_with(|| hints(&font, size));
        let glyph: GlyphId = known(&font, character).unwrap_or(GlyphId::NOTDEF);
        draw(&font, glyph, size as f32, hints.as_ref())
    }

    pub(crate) fn plain(&self, character: char, size: u32) -> Option<Drawn> {
        outlined(&self.font()?, character, size as f32)
    }
}

fn known(font: &FontRef<'_>, character: char) -> Option<GlyphId> {
    font.charmap().map(character).filter(|glyph| *glyph != GlyphId::NOTDEF)
}

fn hints(font: &FontRef<'_>, size: u32) -> Option<HintingInstance> {
    let target: Target = if size < HINTED {
        Target::default()
    } else {
        Target::Mono
    };
    let options: HintingOptions = HintingOptions::from(target);
    HintingInstance::new(&font.outline_glyphs(), Size::new(size as f32), LocationRef::default(), options)
        .inspect_err(|error| tracing::warn!(%error, size, "font hints do not run"))
        .ok()
}

// none when font lacks an outline for it
pub(crate) fn outlined(font: &FontRef<'_>, character: char, size: f32) -> Option<Drawn> {
    let drawn: Drawn = draw(font, known(font, character)?, size, None)?;
    (drawn.m_width > 0 || character.is_whitespace()).then_some(drawn)
}

fn draw(font: &FontRef<'_>, glyph: GlyphId, size: f32, hints: Option<&HintingInstance>) -> Option<Drawn> {
    let (size, place): (Size, LocationRef<'_>) = (Size::new(size), LocationRef::default());
    let outline: OutlineGlyph<'_> = font.outline_glyphs().get(glyph)?;
    let settings: DrawSettings<'_> =
        hints.map_or_else(|| DrawSettings::unhinted(size, place), |hints| DrawSettings::hinted(hints, false));
    let mut path: Path = Path::default();
    let moved: Option<f32> = outline
        .draw(settings, &mut path)
        .inspect_err(|error| tracing::warn!(%error, %glyph, "glyph does not draw"))
        .ok()?
        .advance_width;
    let advance: f32 = moved.or_else(|| font.glyph_metrics(size, place).advance_width(glyph))?;
    Some(path.cover(advance.round()))
}
