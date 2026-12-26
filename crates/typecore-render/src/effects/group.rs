//! A group's effects (`a:effectLst` of its properties), cast from all of its children together.
//!
//! PowerPoint 16.114 for Mac draws a group as one element
//! (`testing/powerpoint-probes/reflections`, `reflections` and `grouped-effects`): the shadow, the
//! glow and the reflection of all the children lie under all of them, none of one child over
//! another; a copy is laid about the box round the children's outlines with their lines, those
//! that paint nothing among them, and round their words, which a shape's copy is not laid about;
//! and `@rotWithShape` goes by the turn of the group. A child's own
//! glow casts with it, its own shadow and reflection do not. An inner shadow of a group draws
//! nothing. Of a group in a group with effects, both draw theirs, the inner one's over the outer's.
//!
//! A group's effects are drawn over its words too: a glow goes round them. Under soft edges and
//! under a blur the words of all the children are drawn once more, plain, over what the effect
//! leaves of the group, those of a child under another among them
//! (`testing/powerpoint-probes/effects-and-words`).

use typecore_draw::{Affine, DisplayList, Group, Item, Path, Rect};
use typecore_model::element::ElementView;
use typecore_model::resolve::{Effects, group_effects};
use typecore_model::schema::a;

use super::extent::{Extent, Outline};
use super::spec::{EffectList, EffectsSpec};
use super::{Body, Cast, Casting, ElementEffects, Layers, filtered, layers};
use crate::copies::unkeyed;
use crate::error::RenderError;
use crate::fill::Notes;
use crate::renderer::{Part, Place, Renderer};
use crate::transform::Frame;

/// What a child gives the effects of the groups around it.
#[derive(Debug, Clone)]
struct Child {
    /// The map of the child's own space to the page.
    to_page: Affine,
    /// The child's face with its own glow and soft edges.
    face: Vec<Item>,
    words: Vec<Item>,
    outlines: Vec<Outline>,
    /// What the lines of its words cover.
    lines: Option<Rect>,
}

/// The children drawn so far of the groups whose effects are cast from them.
#[derive(Debug, Default)]
pub struct Gathered {
    children: Vec<Child>,
    /// How many children were there when each of the groups was entered, the outermost first.
    entered: Vec<usize>,
}

impl Gathered {
    fn is_wanted(&self) -> bool {
        !self.entered.is_empty()
    }

    /// The children of the group entered last.
    fn leave(&mut self) -> Vec<Child> {
        let Some(first) = self.entered.pop() else {
            return Vec::new();
        };
        if self.is_wanted() {
            self.children[first..].to_vec()
        } else {
            self.children.split_off(first)
        }
    }
}

/// The effects of a group its children are drawn for ([`Renderer::enter_group`]).
#[derive(Debug)]
pub struct GroupEffects(EffectList);

/// Where a group stands.
#[derive(Debug, Clone, Copy)]
pub struct GroupPlace<'f> {
    /// The group's box in the space it stands in.
    pub frame: &'f Frame,
    /// The map of the children's space to the box.
    pub inner: Affine,
    /// The map of the space the group stands in to the page.
    pub to_page: Affine,
}

/// Whether the children of `group`, which stands at `place`, leave the effects of the nearest group
/// stating some to it ([`Place::grouped`]). A group's effect container is drawn over each of its
/// children.
pub fn is_cast_together(group: &ElementView<'_>, place: &Place<'_>) -> bool {
    match stated(group) {
        Some(a::GroupShapePropertiesChoice2Choice::EffectLst(_)) => true,
        Some(a::GroupShapePropertiesChoice2Choice::EffectDag(_)) => false,
        None => place.grouped,
    }
}

fn stated<'a>(group: &ElementView<'a>) -> Option<&'a a::GroupShapePropertiesChoice2Choice> {
    group.group_properties?.choice_2.as_ref()
}

impl<'a> Renderer<'a> {
    /// Enters `group`, whose children are drawn next: its effects where it states a list of them,
    /// to be drawn by [`Renderer::leave_group`].
    pub fn enter_group(
        &mut self,
        part: &Part<'a>,
        group: &ElementView<'a>,
    ) -> Result<Option<GroupEffects>, RenderError> {
        let Some(a::GroupShapePropertiesChoice2Choice::EffectLst(list)) = stated(group) else {
            return Ok(None);
        };
        let list = self.paints(part).effect_list(list, None)?;
        self.gathered.entered.push(self.gathered.children.len());
        Ok(Some(GroupEffects(EffectList {
            inner_shadow: None,
            ..list
        })))
    }

    /// `children`, all that the group keyed `key` and entered last holds, with its `effects`.
    pub fn leave_group(
        &mut self,
        effects: GroupEffects,
        at: GroupPlace<'_>,
        key: &str,
        children: Vec<Item>,
    ) -> Result<Vec<Item>, RenderError> {
        let gathered = self.gathered.leave();
        let on_page = at.to_page.then(at.frame.affine());
        let (Some(from_page), Some(to_children)) = (on_page.inverse(), at.inner.inverse()) else {
            return Ok(children);
        };
        if effects.0.is_empty() {
            return Ok(children);
        }
        let laid = |at: Affine, items: Vec<Item>| {
            let mut group = Group::new(items);
            group.transform = at;
            Item::Group(group)
        };
        let mut extent = Extent::from(at.frame);
        let mut whole = Vec::with_capacity(2 * gathered.len());
        let mut wordless = Vec::with_capacity(gathered.len());
        let mut words = Vec::new();
        for child in gathered {
            let to_box = from_page.then(child.to_page);
            extent
                .outlines
                .extend(child.outlines.iter().map(|outline| outline.mapped(to_box)));
            if let Some(lines) = child.lines {
                extent.outlines.push(Outline {
                    path: Path::rect(to_box.covering(lines))?,
                    outside: 0.0,
                });
            }
            let face = laid(to_box, child.face);
            wordless.push(face.clone());
            whole.push(face);
            if !child.words.is_empty() {
                let over = laid(to_box, child.words);
                whole.push(over.clone());
                words.push(over);
            }
        }
        let mut notes = Notes::new();
        let Layers { under, over } = layers(
            &EffectsSpec::List(Box::new(effects.0)),
            Casting {
                face: &whole,
                wordless: &wordless,
                words: &[],
            },
            &extent,
            Some(on_page),
            &mut self.list,
            &mut notes,
            // What lies under the group is cast from what was gathered, not from the children as
            // they stand, whose own shadows and reflections cast none.
            Cast {
                scene: None,
                parts: true,
            },
        )?;
        self.notes(key, notes)?;
        let mut out = Vec::with_capacity(children.len() + 1);
        if !under.is_empty() {
            out.push(laid(to_children, under));
        }
        match over {
            Some(over) => {
                let children = laid(at.inner, children);
                let mut drawn = vec![filtered(vec![children], over.filter)];
                drawn.extend(unkeyed(&words));
                out.push(laid(to_children, drawn));
            }
            None => out.extend(children),
        }
        Ok(out)
    }

    /// The effects of the group around an element at `place` which the element draws itself: those
    /// that are not cast from the group's children together, and all of them for a `solid`, whose
    /// shadows lie in its scene.
    pub(crate) fn group_effects_on(&self, place: &Place<'a>, solid: bool) -> Option<Effects<'a>> {
        group_effects(&place.ancestors).filter(|_| solid || !place.grouped)
    }

    /// Whether an element drawn now casts the effects of a group around it.
    pub(crate) fn gathers(&self) -> bool {
        self.gathered.is_wanted()
    }

    /// Gives the effects of the groups around it the element that draws `body` with its own
    /// `effects`, which `to_page` maps to the page.
    pub(crate) fn gather(
        &mut self,
        effects: &ElementEffects,
        body: &Body,
        extent: &Extent<'_>,
        to_page: Affine,
    ) -> Result<(), RenderError> {
        if !self.gathers() {
            return Ok(());
        }
        let (face, words) = body.items.split_at(body.face);
        let face = effects.lit(face, extent, to_page, &mut self.list)?;
        self.gathered.children.push(Child {
            to_page,
            face,
            words: words.to_vec(),
            outlines: extent.outlines.clone(),
            lines: extent.words,
        });
        Ok(())
    }
}

impl ElementEffects {
    /// `face` with those of the element's own effects that cast the effects of a group around it.
    fn lit(
        &self,
        face: &[Item],
        extent: &Extent<'_>,
        to_page: Affine,
        list: &mut DisplayList,
    ) -> Result<Vec<Item>, RenderError> {
        let Some(EffectsSpec::List(own)) = &self.own else {
            return Ok(face.to_vec());
        };
        let lit = EffectList {
            outer_shadow: None,
            preset_shadow: None,
            reflection: None,
            ..(**own).clone()
        };
        if lit.is_empty() {
            return Ok(face.to_vec());
        }
        let laid = layers(
            &EffectsSpec::List(Box::new(lit)),
            Casting::faced(face),
            extent,
            Some(to_page),
            list,
            // The element's own drawing notes what it leaves out.
            &mut Notes::new(),
            Cast::default(),
        )?;
        Ok(laid.with(face.to_vec(), Vec::new()))
    }
}
