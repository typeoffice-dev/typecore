//! What the chart parts of the decks have in common: how a series, its error bars, its labels and the axes
//! are written.

use std::fmt::Display;

use serde_json::Value;

use crate::chart::rig::parts::{numbers as shares, points, solid, stated, states, stroke};

/// What stands beside an axis with a title.
pub(super) const TITLE: &str = r#"<c:title><c:tx><c:rich><a:bodyPr/><a:p><a:pPr><a:defRPr sz="1800" b="0"/></a:pPr><a:r><a:rPr lang="en-US" sz="1800" b="0"/><a:t>Title</a:t></a:r></a:p></c:rich></c:tx><c:overlay val="0"/></c:title>"#;
/// The box of a plot area that states one, in shares of the frame, where the slide holds none.
const BOX: [f64; 4] = [0.3, 0.2, 0.5, 0.6];
/// A marker element that draws none.
pub(super) const NO_MARKER: &str = r#"<c:marker><c:symbol val="none"/></c:marker>"#;
/// The shape of a series that draws no line.
pub(super) const NO_LINE: &str = "<c:spPr><a:ln><a:noFill/></a:ln></c:spPr>";
/// The colours of the lines and of the gridlines of the two axes of a chart that draws them.
const DRAWN: [(&str, &str); 2] = [("7F7F7F", "D0CECE"), ("808000", "E2F0D9")];

/// The shape of a part drawn with a line `width` pt wide in `rgb`.
pub(super) fn lined(rgb: &str, width: f64) -> String {
    format!("<c:spPr>{}</c:spPr>", stroke(rgb, width))
}

/// The shape of a part filled with `rgb`.
pub(super) fn filled(rgb: &str) -> String {
    format!("<c:spPr>{}</c:spPr>", solid(rgb))
}

/// The round marker of the decks, 14 pt in `rgb`.
pub(super) fn marker(rgb: &str) -> String {
    let look = filled(rgb);
    format!(r#"<c:marker><c:symbol val="circle"/><c:size val="14"/>{look}</c:marker>"#)
}

/// The labels of a series, each its value and the name of its category where they are `named`, at `place` where
/// one is stated.
pub(super) fn labels(place: Option<&str>, named: bool) -> String {
    let place = place.map_or_else(String::new, |at| format!(r#"<c:dLblPos val="{at}"/>"#));
    let named = u8::from(named);
    format!(
        r#"<c:dLbls>{place}<c:showLegendKey val="0"/><c:showVal val="1"/><c:showCatName val="{named}"/><c:showSerName val="0"/><c:showPercent val="0"/><c:showBubbleSize val="0"/></c:dLbls>"#
    )
}

/// The straight trendline of the decks, carried on past the points as `states` says.
pub(super) fn trendline(states: &[&str]) -> String {
    let look = lined("70AD47", 1.5);
    let past: String = ["forward", "backward"]
        .iter()
        .filter_map(|way| {
            let periods = stated(states, &format!("{way} "))?;
            Some(format!(r#"<c:{way} val="{periods}"/>"#))
        })
        .collect();
    format!(r#"<c:trendline>{look}<c:trendlineType val="linear"/>{past}</c:trendline>"#)
}

/// What one `c:errBars` states.
pub(super) struct ErrorBars<'a> {
    /// `x`, `y` or nothing.
    pub way: Option<&'a str>,
    pub side: &'a str,
    pub kind: &'a str,
    pub ended: bool,
    pub amounts: String,
    pub look: String,
}

impl ErrorBars<'_> {
    pub(super) fn xml(&self) -> String {
        let way = self
            .way
            .map_or_else(String::new, |way| format!(r#"<c:errDir val="{way}"/>"#));
        let Self {
            side,
            kind,
            amounts,
            look,
            ..
        } = self;
        let bare = u8::from(!self.ended);
        format!(
            r#"<c:errBars>{way}<c:errBarType val="{side}"/><c:errValType val="{kind}"/><c:noEndCap val="{bare}"/>{amounts}{look}</c:errBars>"#
        )
    }
}

/// The amount one `c:errBars` states as a number.
pub(super) fn amount<T: Display>(value: T) -> String {
    format!(r#"<c:val val="{value}"/>"#)
}

/// The names of the categories.
pub(super) fn categories() -> String {
    named(&["Q1", "Q2", "Q3", "Q4"])
}

/// Categories named `names`.
pub(super) fn named(names: &[&str]) -> String {
    let names = points(names);
    format!("<c:cat><c:strRef><c:f>A</c:f><c:strCache>{names}</c:strCache></c:strRef></c:cat>")
}

/// The numbers of the element `tag`, those that are `None` left out.
pub(super) fn numbers(tag: &str, values: &[Option<f64>]) -> String {
    let point = |(i, value): (usize, &Option<f64>)| {
        value.map_or_else(String::new, |value| {
            format!(r#"<c:pt idx="{i}"><c:v>{value}</c:v></c:pt>"#)
        })
    };
    let held: String = values.iter().enumerate().map(point).collect();
    let count = values.len();
    format!(
        r#"<c:{tag}><c:numRef><c:f>V</c:f><c:numCache><c:formatCode>General</c:formatCode><c:ptCount val="{count}"/>{held}</c:numCache></c:numRef></c:{tag}>"#
    )
}

/// A series: its number, its name, its shape and what stands after it, and its data.
pub(super) fn series(number: usize, name: &str, parts: &str, data: &str) -> String {
    let name = points(&[name]);
    format!(
        r#"<c:ser><c:idx val="{number}"/><c:order val="{number}"/><c:tx><c:strRef><c:f>N</c:f><c:strCache>{name}</c:strCache></c:strRef></c:tx>{parts}{data}</c:ser>"#
    )
}

/// What is drawn of an axis.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Drawn {
    Nothing,
    /// Its line, as an axis stating none has it, and its labels.
    Labels,
    /// Its line, its marks and its gridlines.
    Whole,
    /// Its gridlines alone, the axis deleted.
    Grid,
    /// Its marks and its gridlines, its line and the marks without paint.
    Unpainted,
}

/// Where an axis crosses the other one of its pair.
#[derive(Clone, Copy)]
pub(super) enum Crossing {
    Zero,
    Far,
    /// At a category, the first 1, or at a number.
    At(u8),
}

impl Crossing {
    fn xml(self) -> String {
        match self {
            Self::Zero => r#"<c:crosses val="autoZero"/>"#.to_owned(),
            Self::Far => r#"<c:crosses val="max"/>"#.to_owned(),
            Self::At(place) => format!(r#"<c:crossesAt val="{place}"/>"#),
        }
    }
}

/// The two axes of a chart, or of the half of it that stands over the second pair. What is held for each
/// is held for the names, or for the axis across, first.
#[derive(Clone, Copy)]
pub(super) struct Axes {
    /// Whether the axis across is one of values too.
    pub crossed: bool,
    /// Whether the bars run across the plot.
    pub lying: bool,
    /// What the value axis runs from and to, where it does not choose it.
    pub ends: Option<(f64, f64)>,
    /// The same of the axis across a chart over two value axes.
    pub across: Option<(f64, f64)>,
    /// Whether the value axis counts by powers of ten.
    pub logarithmic: bool,
    pub drawn: [Drawn; 2],
    /// Whether each runs from its far end.
    pub turned: [bool; 2],
    /// Whether each axis of values crosses the other `between` two of its places or on one, `midCat`, where it
    /// says so.
    pub between: [Option<&'static str>; 2],
    /// Where the labels of each stand.
    pub labels: [&'static str; 2],
    pub crosses: [Crossing; 2],
    /// The title of each, nothing for none.
    pub titles: [&'static str; 2],
    /// Whether both draw their marks outside the plot where they draw no gridlines.
    pub ticked: bool,
    /// How far the labels of the value axis are turned, degrees, where they state it.
    pub turn: Option<i32>,
    /// How many categories the marks, the gridlines and the labels of their axis are apart, where it says so.
    pub skip: Option<u8>,
    /// Whether the categories stand on an axis of days.
    pub dated: bool,
}

impl Axes {
    /// Those of a chart of categories from nothing to `most`, neither drawn.
    pub(super) const fn to(most: f64) -> Self {
        Self {
            crossed: false,
            lying: false,
            ends: Some((0.0, most)),
            across: Some((0.0, 5.0)),
            logarithmic: false,
            drawn: [Drawn::Nothing; 2],
            turned: [false; 2],
            between: [Some("between"); 2],
            labels: ["nextTo"; 2],
            crosses: [Crossing::Zero; 2],
            titles: [""; 2],
            ticked: false,
            turn: None,
            skip: None,
            dated: false,
        }
    }

    /// The first pair, numbered 1 and 2.
    pub(super) fn first(self) -> String {
        let (across, up) = if self.lying { ('l', 'b') } else { ('b', 'l') };
        self.names(1, across) + &self.values((2, 1), up, self.ends, 1)
    }

    /// The second pair, numbered 3 and 4, its value axis along the far side.
    pub(super) fn second(self) -> String {
        let far = Self {
            crosses: [Crossing::Zero, Crossing::Far],
            ..self
        };
        far.values((4, 3), 'r', self.ends, 1) + &self.names(3, 'b')
    }

    /// The axis of the categories, or the one across of a chart over two value axes, numbered `id`.
    fn names(self, id: u8, side: char) -> String {
        let crossing = id + 1;
        if self.crossed {
            return self.values((id, crossing), side, self.across, 0);
        }
        let (deleted, grid, marks) = self.look(0);
        let (way, title, crosses) = (self.way(0), self.titles[0], self.crosses[0].xml());
        let (tag, last) = if self.dated {
            (
                "dateAx",
                r#"<c:auto val="0"/><c:baseTimeUnit val="days"/>"#.to_owned(),
            )
        } else {
            let apart =
                |skip| format!(r#"<c:tickLblSkip val="{skip}"/><c:tickMarkSkip val="{skip}"/>"#);
            ("catAx", self.skip.map_or_else(String::new, apart))
        };
        format!(
            r#"<c:{tag}><c:axId val="{id}"/><c:scaling><c:orientation val="{way}"/></c:scaling><c:delete val="{deleted}"/><c:axPos val="{side}"/>{grid}{title}{marks}<c:crossAx val="{crossing}"/>{crosses}{last}</c:{tag}>"#
        )
    }

    fn values(
        self,
        (id, crossing): (u8, u8),
        side: char,
        ends: Option<(f64, f64)>,
        place: usize,
    ) -> String {
        let (deleted, grid, marks) = self.look(place);
        let base = if self.logarithmic {
            r#"<c:logBase val="10"/>"#
        } else {
            ""
        };
        let ends = ends.map_or_else(String::new, |(least, most)| {
            format!(r#"<c:max val="{most}"/><c:min val="{least}"/>"#)
        });
        let between = self.between[place].map_or_else(String::new, |between| {
            format!(r#"<c:crossBetween val="{between}"/>"#)
        });
        let (way, title, crosses) = (
            self.way(place),
            self.titles[place],
            self.crosses[place].xml(),
        );
        format!(
            r#"<c:valAx><c:axId val="{id}"/><c:scaling>{base}<c:orientation val="{way}"/>{ends}</c:scaling><c:delete val="{deleted}"/><c:axPos val="{side}"/>{grid}{title}<c:numFmt formatCode="General" sourceLinked="1"/>{marks}<c:crossAx val="{crossing}"/>{crosses}{between}</c:valAx>"#
        )
    }

    /// The way the axis at `place` runs.
    const fn way(self, place: usize) -> &'static str {
        if self.turned[place] {
            "maxMin"
        } else {
            "minMax"
        }
    }

    /// Whether the axis at `place` is deleted, its gridlines, and its marks and line.
    fn look(self, place: usize) -> (u8, String, String) {
        let drawn = self.drawn[place];
        if matches!(drawn, Drawn::Nothing | Drawn::Labels) {
            let labels = self.labels[place];
            let marks = if self.ticked { "out" } else { "none" };
            let turn = self.turn.filter(|_| place == 1);
            let text = turn.map_or_else(String::new, |turn| {
                let turn = turn * 60_000;
                format!(r#"<c:txPr><a:bodyPr rot="{turn}"/><a:p><a:pPr><a:defRPr sz="1800"><a:latin typeface="Calibri"/></a:defRPr></a:pPr></a:p></c:txPr>"#)
            });
            return (
                u8::from(drawn == Drawn::Nothing),
                String::new(),
                format!(
                    r#"<c:majorTickMark val="{marks}"/><c:minorTickMark val="none"/><c:tickLblPos val="{labels}"/>{text}"#
                ),
            );
        }
        let (line, grid) = DRAWN[place];
        let line = if drawn == Drawn::Unpainted {
            NO_LINE.to_owned()
        } else {
            lined(line, 2.0)
        };
        let grid = lined(grid, 1.0);
        (
            u8::from(drawn == Drawn::Grid),
            format!("<c:majorGridlines>{grid}</c:majorGridlines>"),
            format!(
                r#"<c:majorTickMark val="cross"/><c:minorTickMark val="none"/><c:tickLblPos val="none"/>{line}"#
            ),
        )
    }
}

/// The layout of the plot area of `slide`, which states `states`, where it has a box of its own.
fn plot_box(slide: &Value, states: &[&str]) -> String {
    let target = ["inner", "outer"]
        .into_iter()
        .find(|target| states.contains(&format!("{target} box").as_str()));
    let held = &slide["box"];
    let [x, y, w, h] = if held.is_array() { shares(held) } else { BOX };
    target.map_or_else(String::new, |target| {
        format!(r#"<c:layout><c:manualLayout><c:layoutTarget val="{target}"/><c:xMode val="edge"/><c:yMode val="edge"/><c:x val="{x}"/><c:y val="{y}"/><c:w val="{w}"/><c:h val="{h}"/></c:manualLayout></c:layout>"#)
    })
}

/// How the box of a solid chart in `states` is turned.
fn turned_box(states: &[&str]) -> String {
    if !states.contains(&"solid") {
        return String::new();
    }
    let angles = if states.contains(&"perspective") {
        r#"<c:rAngAx val="0"/><c:perspective val="30"/>"#
    } else {
        r#"<c:rAngAx val="1"/>"#
    };
    format!(r#"<c:view3D><c:rotX val="15"/><c:rotY val="20"/>{angles}</c:view3D>"#)
}

/// The chart part of `slide` that holds `plots` and `axes`.
pub(super) fn chart_space(slide: &Value, plots: &str, axes: &str) -> String {
    let size = slide["size"].as_f64().expect("a size") * 100.0;
    let states = states(slide);
    let blanks = if states.contains(&"zeros") {
        "zero"
    } else {
        "gap"
    };
    let table = if states.contains(&"table") {
        r#"<c:dTable><c:showHorzBorder val="1"/><c:showVertBorder val="1"/><c:showOutline val="1"/><c:showKeys val="1"/></c:dTable>"#
    } else {
        ""
    };
    let place = plot_box(slide, &states);
    let face = slide["face"].as_str().unwrap_or("Calibri");
    let text = format!(
        r#"<c:txPr><a:bodyPr/><a:p><a:pPr><a:defRPr sz="{size}"><a:latin typeface="{face}"/></a:defRPr></a:pPr></a:p></c:txPr>"#
    );
    let title = if states.contains(&"title") {
        r#"<c:title><c:tx><c:rich><a:bodyPr/><a:p><a:pPr><a:defRPr sz="1800"/></a:pPr><a:r><a:rPr lang="en-US" sz="1800"/><a:t>Title</a:t></a:r></a:p></c:rich></c:tx><c:overlay val="0"/></c:title><c:autoTitleDeleted val="0"/>"#
    } else {
        r#"<c:autoTitleDeleted val="1"/>"#
    };
    let legend = stated(&states, "legend ").map_or_else(String::new, |side| {
        format!(r#"<c:legend><c:legendPos val="{side}"/><c:overlay val="0"/>{text}</c:legend>"#)
    });
    let view = turned_box(&states);
    format!(
        r#"<c:chartSpace xmlns:c="http://schemas.openxmlformats.org/drawingml/2006/chart" xmlns:a="http://schemas.openxmlformats.org/drawingml/2006/main"><c:date1904 val="0"/><c:chart>{title}{view}<c:plotArea>{place}{plots}{axes}{table}</c:plotArea>{legend}<c:dispBlanksAs val="{blanks}"/></c:chart>{text}</c:chartSpace>"#
    )
}
