//! A paragraph's column: where its bullet and first line start, and the room each paragraph takes.

use super::*;

/// Where a paragraph's column lies and where its bullet hangs, from the
/// body's insets and the paragraph's own margins, with a right-to-left
/// paragraph mirrored: its `marL` and `indent` come off the right inset
/// and its `marR` off the left.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ParagraphColumn {
    /// The column's left edge: where a left-to-right line starts.
    pub left: f64,
    /// The column's right edge: where a right-to-left line starts.
    pub right: f64,
    /// The bullet's anchor: its left edge for a left-to-right paragraph,
    /// its right edge for a right-to-left one. A negative `indent` hangs
    /// it that far out from the edge the text starts at, but never past
    /// the inset; a positive one leaves it at that edge.
    pub bullet_anchor: f64,
    /// How far in from the column's start edge the first line's text
    /// starts behind a bullet that fits, in px, in the paragraph's own
    /// direction. `PowerPoint` measures: `marL` 0 and `indent` +34 px
    /// puts the bullet at 0 and the text at 34; `marL` 24 and `indent`
    /// +34 puts them at 24 and 58; `marL` 24 and `indent` -34, whose
    /// bullet would stand 10 px outside the inset, puts them at 0 and 34.
    pub bullet_text_offset: f64,
    /// The inset the paragraph's tab stops are measured from: the body's
    /// left inset, or its right one for a right-to-left paragraph.
    pub inset_start: f64,
    /// The paragraph margin that lies on the right: `marR`, or `marL`
    /// for a right-to-left paragraph.
    pub margin_at_right: f64,
    /// `indent`, in px: how far the first line starts in from the
    /// column's start edge when no bullet is drawn, negative for the
    /// outdent of a hanging indent. With a bullet the first line starts
    /// at the edge and the bullet takes the indent instead.
    pub first_line_indent: f64,
}

impl ParagraphColumn {
    /// The column of `props` in a body `width` wide with `inset_left`
    /// and `inset_right`.
    #[must_use]
    pub fn new(props: &ParagraphProperties, width: f64, inset_left: f64, inset_right: f64) -> Self {
        let margin_left = props.margin_left.map_or(0.0, Emu::to_pixels);
        let margin_right = props.margin_right.map_or(0.0, Emu::to_pixels);
        let indent = props.indent.map_or(0.0, Emu::to_pixels);
        // In the paragraph's own direction: how far in from the start
        // inset the bullet stands, and how far past the column's edge the
        // text behind it starts.
        let bullet_in = if indent >= 0.0 {
            margin_left
        } else {
            (margin_left + indent).max(0.0)
        };
        let bullet_text_offset = if indent >= 0.0 {
            indent
        } else {
            bullet_in - indent - margin_left
        };
        if props.rtl {
            let right = width - inset_right - margin_left;
            Self {
                left: inset_left + margin_right,
                right,
                bullet_anchor: width - inset_right - bullet_in,
                bullet_text_offset,
                inset_start: width - inset_right,
                margin_at_right: margin_left,
                first_line_indent: indent,
            }
        } else {
            let left = inset_left + margin_left;
            Self {
                left,
                right: width - inset_right - margin_right,
                bullet_anchor: inset_left + bullet_in,
                bullet_text_offset,
                inset_start: inset_left,
                margin_at_right: margin_right,
                first_line_indent: indent,
            }
        }
    }

    /// How far the paragraph's first line starts in from the column's
    /// start edge, in the paragraph's own direction: the bullet's push
    /// (`shift`, from [`first_line_shift`]) when a bullet is drawn, the
    /// paragraph's `indent` when none is. `PowerPoint` applies `indent` to
    /// the first line whether or not a bullet is drawn: a hanging indent
    /// without a bullet outdents the first line to `marL + indent`, and a
    /// positive `indent` is a first-line indent.
    ///
    /// The first line's width shrinks by the amount either way.
    #[must_use]
    pub fn first_line_offset(&self, bullet_drawn: bool, shift: f64) -> f64 {
        if bullet_drawn {
            shift
        } else {
            self.first_line_indent
        }
    }

    /// How far from the bullet's start edge the first line's text starts, in px, in the
    /// paragraph's own direction, where `shift` is the first line's push from
    /// [`first_line_shift`]. A line that is not start-aligned has its text placed by its
    /// alignment and its bullet this far before the text: PowerPoint 16.114 draws a
    /// right-aligned or centred paragraph's bullet directly before its first line, the distance
    /// the hanging indent (or the bullet's own width, where wider) leaves between a bullet and
    /// its text at the margin, whatever `marL` is (`testing/powerpoint-probes/bullet-align`).
    #[must_use]
    pub fn bullet_to_text(&self, rtl: bool, shift: f64) -> f64 {
        if rtl {
            self.bullet_anchor - (self.right - shift)
        } else {
            self.left + shift - self.bullet_anchor
        }
    }

    /// How far in from the inset its tab stops count from its lines
    /// start, in px: `marL` from the inset the paragraph reads from.
    #[must_use]
    pub fn tab_origin(&self, rtl: bool) -> f64 {
        if rtl {
            self.inset_start - self.right
        } else {
            self.left - self.inset_start
        }
    }

    /// How wide the column is.
    #[must_use]
    pub fn width(&self) -> f64 {
        self.right - self.left
    }

    /// The right margin the alignment helpers take: the body's right
    /// inset plus the paragraph margin that lies on the right.
    #[must_use]
    pub fn margin_right_px(&self, inset_right: f64) -> f64 {
        inset_right + self.margin_at_right
    }
}

/// Where a first line's start moves for `offset`: the whole of it for a
/// start-aligned paragraph, half for a centred one (its line is centred
/// in the narrowed column), nothing for an end-aligned one (its line
/// ends where every line ends). Signed for the paragraph's direction:
/// positive moves a left-to-right line right and a right-to-left line
/// left.
#[must_use]
pub fn first_line_start_shift(props: &ParagraphProperties, offset: f64) -> f64 {
    let along = if start_aligned(props) {
        offset
    } else if matches!(props.alignment, Some(ParagraphAlignment::Ctr)) {
        offset / 2.0
    } else {
        0.0
    };
    if props.rtl { -along } else { along }
}

/// How far a bulleted paragraph's first line starts in from `marL`, in
/// the paragraph's own direction: zero unless the bullet is wider than
/// the hanging indent, in which case it is the distance to the bullet's
/// end.
#[must_use]
pub fn first_line_shift(
    para: &Paragraph,
    bullet_text: Option<&str>,
    column: ParagraphColumn,
    default_font_size: f64,
    font_scale: f64,
    measurer: &dyn TextMeasurer,
    chain: Option<&str>,
) -> f64 {
    let width = bullet_extent_px(
        para,
        bullet_text,
        default_font_size,
        font_scale,
        measurer,
        chain,
    );
    if width <= 0.0 {
        return 0.0;
    }
    // In the paragraph's own direction: a right-to-left paragraph is read
    // mirrored, every position negated, so the bullet's far end is its
    // left edge.
    let (edge, bullet_end) = if para.properties.rtl {
        (-column.right, -(column.bullet_anchor - width))
    } else {
        (column.left, column.bullet_anchor + width)
    };
    first_line_text_x(edge + column.bullet_text_offset, bullet_end) - edge
}

/// Whether `para` draws a bullet: a glyph bullet with text, or a picture.
#[must_use]
pub fn bullet_drawn(
    para: &Paragraph,
    bullet_text: Option<&str>,
    default_font_size: f64,
    font_scale: f64,
) -> bool {
    bullet_text.is_some()
        || picture_bullet_size_px(
            &para.properties,
            first_run_size_pt(para, default_font_size, font_scale),
        )
        .is_some()
}

/// What a paragraph's own margins, indent and bullet take from the
/// column its body offers, in px.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ParagraphRoom {
    /// `marL + marR`: what every line of the paragraph gives up.
    pub margins: f64,
    /// How much further in the first line starts, in the paragraph's own
    /// direction: the bullet's push, or `indent` when no bullet is drawn.
    /// Negative for a hanging indent's outdent, which gives the first
    /// line more room than the rest.
    pub first_line_offset: f64,
    /// How far in from the inset the lines after the first start: the
    /// origin the tab stops count from.
    pub tab_origin: f64,
}

impl ParagraphRoom {
    /// The column the paragraph wraps in, inside a body column `width`
    /// wide, breaking lines on `column`'s rules.
    #[must_use]
    pub fn wrap_column(
        &self,
        column: &crate::text_wrap::WrapColumn,
    ) -> crate::text_wrap::WrapColumn {
        let width = column.width - self.margins;
        crate::text_wrap::WrapColumn {
            width,
            first_line_width: width - self.first_line_offset,
            kinsoku: column.kinsoku.clone(),
            line_start: self.tab_origin,
            first_line_start: self.tab_origin + self.first_line_offset,
        }
    }

    /// The room a line of the paragraph takes beside its words: the
    /// margins, and for the first line its offset too.
    #[must_use]
    pub fn beside_line(&self, first_line: bool) -> f64 {
        if first_line {
            self.margins + self.first_line_offset
        } else {
            self.margins
        }
    }
}

/// Every paragraph's room, in order, numbering the auto-numbered ones as
/// the drawing numbers them.
///
/// The bullet is measured with no family chain, which is what a measurer
/// reading faces answers whatever chain it is handed.
#[must_use]
pub fn paragraph_rooms(
    paragraphs: &[Paragraph],
    default_font_size: f64,
    font_scale: f64,
    measurer: &dyn TextMeasurer,
) -> Vec<ParagraphRoom> {
    let mut counters = AutoNumCounters::new();
    paragraphs
        .iter()
        .map(|para| {
            let column = ParagraphColumn::new(&para.properties, 0.0, 0.0, 0.0);
            let bullet_text = counters.next_bullet(&para.properties, paragraph_has_text(para));
            let shift = first_line_shift(
                para,
                bullet_text.as_deref(),
                column,
                default_font_size,
                font_scale,
                measurer,
                None,
            );
            let drawn = bullet_drawn(para, bullet_text.as_deref(), default_font_size, font_scale);
            let margins = para.properties.margin_left.map_or(0.0, Emu::to_pixels)
                + para.properties.margin_right.map_or(0.0, Emu::to_pixels);
            ParagraphRoom {
                margins,
                first_line_offset: column.first_line_offset(drawn, shift),
                tab_origin: column.tab_origin(para.properties.rtl),
            }
        })
        .collect()
}
