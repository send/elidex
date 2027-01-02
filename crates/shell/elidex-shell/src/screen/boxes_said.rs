//! Lines about the boxes of a page, by tag names, CSS names and numbers only.
//! For measurement. Reads the document and writes nothing of it. Elements of
//! shadow trees are not looked at.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::sync::{Arc, Mutex, OnceLock, PoisonError};
use std::time::{Duration, Instant};

use elidex_css::{Selector, SelectorComponent, Stylesheet};
use elidex_css_anim::engine::{ActiveAnimations, AnimationEngine};
use elidex_ecs::{EcsDom, Entity, LinkStylesheet, PseudoElementMarker, TagType, TextContent};
use elidex_plugin::{ComputedStyle, CssColor, Display, LayoutBox, Overflow, Position, Rect};

use elidex_style::sheets::OwnerSheet;

use super::{screen_sheets, Screen};

const FLOOR: usize = 300;
const MOST_TIMES: u32 = 6;
const APART: Duration = Duration::from_secs(5);
/// From the first pass on, so that the lines cost nothing while the first page opens.
const QUIET_START: Duration = Duration::from_secs(90);
const MOST_BOXES: usize = 6;
const MOST_INSIDE: usize = 40;
const MOST_NAMES: usize = 12;
const MOST_GROUPS: usize = 15;
const MOST_MOVING: usize = 12;

static SAID: Mutex<(u32, Option<Instant>)> = Mutex::new((0, None));

pub(super) fn say(dom: &mut EcsDom, screen: &Screen) {
    static FIRST: OnceLock<Instant> = OnceLock::new();
    if FIRST.get_or_init(Instant::now).elapsed() < QUIET_START {
        return;
    }
    let begun = Instant::now();
    let elements = dom.world().query::<&TagType>().iter().count();
    {
        let mut said = SAID.lock().unwrap_or_else(PoisonError::into_inner);
        if !due(elements, *said, Instant::now()) {
            return;
        }
        *said = (said.0 + 1, Some(Instant::now()));
    }
    for line in lines(dom, screen) {
        elidex_plugin::tally::stage(&line);
    }
    let took = begun.elapsed().as_secs_f32();
    elidex_plugin::tally::stage(&format!("lines about boxes took {took:.3} seconds"));
}

pub(crate) fn due(elements: usize, said: (u32, Option<Instant>), now: Instant) -> bool {
    elements > FLOOR
        && said.0 < MOST_TIMES
        && said
            .1
            .is_none_or(|last| now.saturating_duration_since(last) >= APART)
}

pub(crate) fn lines(dom: &mut EcsDom, screen: &Screen) -> Vec<String> {
    let owned = screen_sheets(dom, screen.document, &screen.registry);
    let applied = (0..owned.len()).filter(|&at| owned[at].applies(&screen.media));
    let places: Vec<usize> = applied.collect();
    let mut elements = Vec::new();
    dom.traverse_descendants(screen.document, |entity| {
        if dom.is_element(entity) {
            elements.push(entity);
        }
        true
    });
    let dropped = elidex_css::dropped_rules()
        .into_iter()
        .filter_map(|rule| {
            let selectors = elidex_css::parse_selector_from_str(&rule.selector).ok()?;
            Some((selectors, rule.kind, rule.names))
        })
        .collect();
    let mut page = Page {
        dom,
        screen,
        sheets: places.iter().map(|&at| owned[at].parsed.clone()).collect(),
        places,
        dropped,
        lost: HashMap::new(),
    };
    let mut out = Vec::new();
    page.top_boxes(&elements, &mut out);
    page.colours(&elements, owned.len(), "colour", &mut out);
    page.nesting(&elements, &mut out);
    page.moving(&elements, &owned, &mut out);
    if page.sheets.len() < owned.len() {
        page.places = (0..owned.len()).collect();
        page.sheets = owned.iter().map(|sheet| sheet.parsed.clone()).collect();
        page.lost.clear();
        page.colours(
            &elements,
            owned.len(),
            "colour if every sheet applied",
            &mut out,
        );
    }
    out
}

struct Page<'a> {
    dom: &'a EcsDom,
    screen: &'a Screen,
    sheets: Vec<Arc<Stylesheet>>,
    /// Which of all sheets of the document each of them is.
    places: Vec<usize>,
    /// Selectors, kind and names of the rules dropped whole.
    dropped: Vec<(Vec<Selector>, String, Vec<String>)>,
    /// The lost names of a rule, by sheet and rule.
    lost: HashMap<(usize, usize), Vec<String>>,
}

/// The winning `color` declaration of an element: what orders it, and where it is.
struct Winner {
    order: (bool, bool, (u16, u16, u16), usize, u32),
    /// Sheet and rule; `None` for the style attribute.
    rule: Option<(usize, usize)>,
    selector: &'static str,
}

impl Page<'_> {
    fn tag(&self, entity: Entity) -> String {
        let tag = self.dom.get_tag_name(entity).unwrap_or_default();
        if tag.contains('-') {
            "custom".to_owned()
        } else {
            tag.chars()
                .filter(char::is_ascii_alphanumeric)
                .take(20)
                .collect()
        }
    }

    fn style(&self, entity: Entity) -> Option<ComputedStyle> {
        let style = self.dom.world().get::<&ComputedStyle>(entity).ok()?;
        Some((*style).clone())
    }

    fn rect(&self, entity: Entity) -> Option<Rect> {
        let layout = self.dom.world().get::<&LayoutBox>(entity).ok()?;
        Some(layout.border_box())
    }

    fn has_text(&self, entity: Entity) -> bool {
        self.dom.children_iter(entity).any(|child| {
            !self.dom.is_element(child)
                && self.dom.world().get::<&PseudoElementMarker>(child).is_err()
                && self
                    .dom
                    .world()
                    .get::<&TextContent>(child)
                    .is_ok_and(|text| {
                        !text
                            .0
                            .to_scalar()
                            .trim_matches([' ', '\t', '\r', '\n', '\x0c'])
                            .is_empty()
                    })
        })
    }

    fn heading(&self, entity: Entity, style: &ComputedStyle) -> String {
        format!(
            "{} {:?} {:?}",
            self.tag(entity),
            style.display,
            style.position
        )
    }

    fn top_boxes(&mut self, elements: &[Entity], out: &mut Vec<String>) {
        let mut tops: Vec<(usize, Entity)> = elements
            .iter()
            .filter(|&&entity| {
                let (Some(rect), Some(style)) = (self.rect(entity), self.style(entity)) else {
                    return false;
                };
                (rect.origin.y <= 10.0
                    || matches!(style.position, Position::Fixed | Position::Sticky))
                    && rect.size.width >= 500.0
                    && (150.0..=600.0).contains(&rect.size.height)
            })
            .map(|&entity| (self.above(entity).count(), entity))
            .collect();
        tops.sort_by_key(|top| top.0);
        for (_, top) in tops.into_iter().take(MOST_BOXES) {
            let (Some(rect), Some(style)) = (self.rect(top), self.style(top)) else {
                continue;
            };
            let mut inside = 0;
            self.dom.traverse_descendants(top, |entity| {
                inside += usize::from(self.dom.is_element(entity));
                true
            });
            let lost = self.lost_of(top);
            out.push(format!(
                "top box: {}, {}, background {}, {inside} elements inside{lost}",
                self.heading(top, &style),
                place(rect),
                shade(style.background_color),
            ));
            let mut left = MOST_INSIDE;
            self.inside(top, 1, &mut left, out);
        }
    }

    fn inside(&mut self, parent: Entity, depth: usize, left: &mut usize, out: &mut Vec<String>) {
        let children: Vec<_> = self.dom.children_iter(parent).collect();
        for entity in children {
            if *left == 0 {
                return;
            }
            if !self.dom.is_element(entity) {
                continue;
            }
            *left -= 1;
            let lost = self.lost_of(entity);
            let (Some(rect), Some(style)) = (self.rect(entity), self.style(entity)) else {
                let named = self
                    .style(entity)
                    .map_or_else(|| self.tag(entity), |style| self.heading(entity, &style));
                out.push(format!("  inside: depth {depth} {named}, no box{lost}"));
                continue;
            };
            let text = if self.has_text(entity) {
                shade(style.color)
            } else {
                "none"
            };
            out.push(format!(
                "  inside: depth {depth} {}, {}, visibility {:?}, opacity {}, background {}, text {text}{lost}",
                self.heading(entity, &style),
                place(rect),
                style.visibility,
                style.opacity,
                shade(style.background_color),
            ));
            if depth < 64 {
                self.inside(entity, depth + 1, left, out);
            }
        }
    }

    /// The rules of the sheets whose conditions hold and that match, with the
    /// most specific selector that does.
    fn matching(&self, entity: Entity) -> Vec<(usize, usize, &Selector)> {
        let mut found = Vec::new();
        for (at, sheet) in self.sheets.iter().enumerate() {
            let rules = sheet.rules();
            sheet.visit_candidates(entity, self.dom, |position| {
                let rule = &rules[position];
                if !sheet.tree.active(rule.parent, &self.screen.media) {
                    return;
                }
                let selector = rule
                    .selectors
                    .iter()
                    .filter(|selector| applies(selector, entity, self.dom))
                    .max_by_key(|selector| order_of(selector));
                if let Some(selector) = selector {
                    found.push((at, position, selector));
                }
            });
        }
        found
    }

    fn lost_in(&mut self, sheet: usize, rule: usize) -> &[String] {
        let sheets = &self.sheets;
        self.lost.entry((sheet, rule)).or_insert_with(|| {
            let found = &sheets[sheet].rules()[rule];
            let body = found
                .source_text
                .strip_prefix(&found.selector_text)
                .map_or("", str::trim);
            let body = body.strip_prefix('{').unwrap_or(body);
            let body = body.strip_suffix('}').unwrap_or(body);
            elidex_css::lost_names(body, sheets[sheet].grammar_registry.as_deref())
        })
    }

    fn lost_of(&mut self, entity: Entity) -> String {
        let rules: Vec<_> = self
            .matching(entity)
            .into_iter()
            .map(|found| (found.0, found.1))
            .collect();
        let mut lost = BTreeSet::new();
        for (sheet, rule) in rules {
            lost.extend(self.lost_in(sheet, rule).iter().cloned());
        }
        let mut whole: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
        for (selectors, kind, names) in &self.dropped {
            if selectors.iter().any(|s| applies(s, entity, self.dom)) {
                let all = whole.entry(kind).or_default();
                all.extend(names.iter().map(String::as_str));
            }
        }
        let mut out = String::new();
        if !lost.is_empty() {
            let names = capped(lost.iter().map(String::as_str));
            out = format!("; lost: {names}");
        }
        if !whole.is_empty() {
            let kinds: Vec<_> = whole
                .into_iter()
                .map(|(kind, names)| format!("{kind}{{{}}}", capped(names.into_iter())))
                .collect();
            out = format!("{out}; lost rules: {}", kinds.join(", "));
        }
        out
    }

    fn inline_style(&self, entity: Entity) -> Option<String> {
        let attribute = self.dom.get_attribute(entity, "style")?;
        Some(attribute.to_scalar().to_string())
    }

    fn winner(&self, entity: Entity) -> Option<Winner> {
        let mut best: Option<Winner> = None;
        let mut offer = |winner: Winner| {
            if best.as_ref().is_none_or(|b| winner.order >= b.order) {
                best = Some(winner);
            }
        };
        for (sheet, rule, selector) in self.matching(entity) {
            let found = &self.sheets[sheet].rules()[rule];
            for declaration in found.declarations.iter().filter(|d| d.property == "color") {
                offer(Winner {
                    order: (
                        declaration.important,
                        false,
                        order_of(selector),
                        sheet,
                        found.source_order,
                    ),
                    rule: Some((sheet, rule)),
                    selector: subject(selector),
                });
            }
        }
        if let Some(style) = self.inline_style(entity) {
            let declarations = elidex_css::quietly(|| {
                elidex_css::parse_declaration_block_with_registry(
                    &style,
                    Some(&self.screen.registry),
                )
            });
            for declaration in declarations.iter().filter(|d| d.property == "color") {
                offer(Winner {
                    order: (declaration.important, true, (0, 0, 0), 0, 0),
                    rule: None,
                    selector: "inline",
                });
            }
        }
        best
    }

    /// Whether `entity` lost a `color` declaration, and the kinds of the rules
    /// dropped whole that had one.
    fn lost_colour(&mut self, entity: Entity) -> (bool, BTreeSet<String>) {
        let rules: Vec<_> = self
            .matching(entity)
            .into_iter()
            .map(|found| (found.0, found.1))
            .collect();
        let mut lost = rules
            .into_iter()
            .any(|(sheet, rule)| self.lost_in(sheet, rule).iter().any(|n| n == "color"));
        lost |= self.inline_style(entity).is_some_and(|style| {
            elidex_css::lost_names(&style, Some(&self.screen.registry))
                .iter()
                .any(|n| n == "color")
        });
        let kinds: BTreeSet<String> = self
            .dropped
            .iter()
            .filter(|(_, _, names)| names.iter().any(|n| n == "color"))
            .filter(|(selectors, _, _)| selectors.iter().any(|s| applies(s, entity, self.dom)))
            .map(|rule| rule.1.clone())
            .collect();
        (lost || !kinds.is_empty(), kinds)
    }

    /// `entity` and its ancestors that are elements.
    fn above(&self, entity: Entity) -> impl Iterator<Item = Entity> + '_ {
        std::iter::successors(Some(entity), |&node| self.dom.get_parent(node))
            .filter(|&node| self.dom.is_element(node))
    }

    /// The elements that own the sheets, in the order of the sheets.
    fn owners(&self) -> Vec<Entity> {
        let mut owners = Vec::new();
        self.dom
            .traverse_descendants(self.screen.document, |entity| {
                if self.tag(entity).eq_ignore_ascii_case("style")
                    || self.dom.world().get::<&LinkStylesheet>(entity).is_ok()
                {
                    owners.push(entity);
                }
                true
            });
        owners
    }

    fn media_attribute(&self, owner: Entity) -> &'static str {
        let Some(media) = self.dom.get_attribute(owner, "media") else {
            return "none";
        };
        match media.to_scalar().trim().to_ascii_lowercase().as_str() {
            "all" => "all",
            "screen" => "screen",
            "print" => "print",
            _ => "other",
        }
    }

    fn colours(&mut self, elements: &[Entity], all: usize, label: &str, out: &mut Vec<String>) {
        let owners = self.owners();
        let mapped = owners.len() == all;
        let mut winners: HashMap<Entity, Option<Winner>> = HashMap::new();
        let mut dropped: HashMap<Entity, (bool, BTreeSet<String>)> = HashMap::new();
        let mut groups: BTreeMap<String, usize> = BTreeMap::new();
        let (mut lost, mut whole) = (0, 0);
        let mut kinds: BTreeMap<String, usize> = BTreeMap::new();
        for &entity in elements {
            let tag = self.tag(entity);
            if self.rect(entity).is_none()
                || ["style", "script"].contains(&tag.as_str())
                || !self.has_text(entity)
            {
                continue;
            }
            let Some(style) = self.style(entity) else {
                continue;
            };
            let chain: Vec<_> = self.above(entity).collect();
            let (mut gone, mut of_kinds) = (false, BTreeSet::new());
            let mut from = None;
            for node in chain {
                let (any, of) = dropped
                    .entry(node)
                    .or_insert_with(|| self.lost_colour(node));
                gone |= *any;
                of_kinds.extend(of.iter().cloned());
                let winner = winners.entry(node).or_insert_with(|| self.winner(node));
                if winner.is_some() {
                    from = Some(node);
                    break;
                }
            }
            lost += usize::from(gone);
            whole += usize::from(!of_kinds.is_empty());
            for kind in of_kinds {
                *kinds.entry(kind).or_default() += 1;
            }
            let text = shade(style.color);
            let group = match from.and_then(|node| Some((node, winners[&node].as_ref()?))) {
                None => format!("text {text}, from none"),
                Some((node, winner)) => {
                    let own = if node == entity { "own" } else { "ancestor" };
                    let important = if winner.order.0 { "yes" } else { "no" };
                    match winner.rule {
                        None => {
                            format!("text {text}, from {own}, inline style, important {important}")
                        }
                        Some((sheet, rule)) => {
                            let found = &self.sheets[sheet];
                            let named = found.tree.media_named(found.rules()[rule].parent);
                            let named = if named.is_empty() {
                                "none".to_owned()
                            } else {
                                named.join("+")
                            };
                            let media = if mapped {
                                self.media_attribute(owners[self.places[sheet]])
                            } else {
                                "unknown"
                            };
                            format!(
                                "text {text}, from {own}, sheet {} of {}, link media {media}, in @media {named}, important {important}, selector {}",
                                self.places[sheet] + 1,
                                all,
                                winner.selector,
                            )
                        }
                    }
                }
            };
            *groups.entry(group).or_default() += 1;
        }
        let mut groups: Vec<_> = groups.into_iter().collect();
        groups.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        for (group, count) in groups.into_iter().take(MOST_GROUPS) {
            out.push(format!("{label}: {count} elements, {group}"));
        }
        if !mapped {
            let mut attributes: BTreeMap<&str, usize> = BTreeMap::new();
            for owner in owners {
                if self.tag(owner).eq_ignore_ascii_case("link") {
                    *attributes.entry(self.media_attribute(owner)).or_default() += 1;
                }
            }
            out.push(format!("{label}: stylesheet links by media {attributes:?}"));
        }
        let kinds: Vec<_> = kinds.iter().map(|(k, n)| format!("{k} {n}")).collect();
        out.push(format!(
            "{label} lost: {lost} elements with a dropped color declaration nearer than or equal to the winner ({whole} of them in a rule dropped whole, by kind {})",
            if kinds.is_empty() { "none".to_owned() } else { kinds.join(", ") }
        ));
    }

    /// The elements of which an animation or a transition of `transform` runs.
    fn moving(&self, elements: &[Entity], owned: &[OwnerSheet], out: &mut Vec<String>) {
        let mut keyframes = AnimationEngine::new();
        elidex_css::quietly(|| {
            crate::animation::sync_animation_sheets(&mut keyframes, owned, &self.screen.media);
        });
        let moves = |entity: Entity| {
            let Ok(effects) = self.dom.world().get::<&ActiveAnimations>(entity) else {
                return false;
            };
            effects.active_transitions().iter().any(|transition| {
                transition.state_name() == "running" && transition.property == "transform"
            }) || effects.active_animations().iter().any(|animation| {
                animation.state_name() == "running"
                    && keyframes
                        .get_keyframes(animation.name())
                        .into_iter()
                        .flat_map(|rule| &rule.keyframes)
                        .flat_map(|keyframe| &keyframe.declarations)
                        .any(|declaration| declaration.property == "transform")
            })
        };
        let moving = elements.iter().copied().filter(|&entity| moves(entity));
        for entity in moving.take(MOST_MOVING) {
            out.push(self.moving_line(entity));
        }
    }

    fn moving_line(&self, entity: Entity) -> String {
        let named = self
            .style(entity)
            .map_or_else(|| self.tag(entity), |style| self.heading(entity, &style));
        let placed = self.rect(entity).map_or_else(|| "no box".to_owned(), place);
        let children = self
            .dom
            .children_iter(entity)
            .filter(|&child| self.dom.is_element(child))
            .count();
        let (mut descendants, mut text_inside) = (0, false);
        let (mut fixed, mut absolute, mut sticky) = (0, 0, 0);
        self.dom.traverse_descendants(entity, |node| {
            if self.dom.is_element(node) {
                descendants += 1;
                text_inside |= self.has_text(node);
                match self.style(node).map(|style| style.position) {
                    Some(Position::Fixed) => fixed += 1,
                    Some(Position::Absolute) => absolute += 1,
                    Some(Position::Sticky) => sticky += 1,
                    _ => {}
                }
            }
            true
        });
        let generated = |before: bool| {
            self.dom.children_iter(entity).any(|child| {
                self.dom
                    .world()
                    .get::<&PseudoElementMarker>(child)
                    .is_ok_and(|marker| matches!(*marker, PseudoElementMarker::Before) == before)
            })
        };
        let clips: Vec<_> = self
            .above(entity)
            .skip(1)
            .filter_map(|node| {
                let style = self.style(node)?;
                (style.overflow_x != Overflow::Visible || style.overflow_y != Overflow::Visible)
                    .then(|| {
                        let axes = format!("{:?}/{:?}", style.overflow_x, style.overflow_y);
                        format!("{} {}", self.tag(node), axes.to_ascii_lowercase())
                    })
            })
            .collect();
        let clips = clips.first().map_or_else(
            || "none".to_owned(),
            |nearest| format!("{nearest} and {} such ancestors", clips.len()),
        );
        let yes = |is: bool| if is { "yes" } else { "no" };
        format!(
            "moving: {named}, {placed}, {children} child elements ({descendants} descendants), text own {} inside {}, before {} after {}, ancestor clips: {clips}, inside: {fixed} fixed {absolute} absolute {sticky} sticky",
            yes(self.has_text(entity)),
            yes(text_inside),
            yes(generated(true)),
            yes(generated(false)),
        )
    }

    fn nesting(&self, elements: &[Entity], out: &mut Vec<String>) {
        let mut chains = BTreeSet::new();
        let mut most = [0_usize; 5];
        for &entity in elements {
            if self.rect(entity).is_none() {
                continue;
            }
            let mut chain: Vec<Display> = self
                .above(entity)
                .filter(|&node| self.rect(node).is_some())
                .filter_map(|node| Some(self.style(node)?.display))
                .collect();
            chain.reverse();
            let mut counts = [0_usize; 5];
            for display in &chain {
                let kind = match display {
                    Display::Flex | Display::InlineFlex => 0,
                    Display::Grid | Display::InlineGrid => 1,
                    Display::Table | Display::InlineTable => 2,
                    Display::Block => 3,
                    Display::InlineBlock => 4,
                    _ => continue,
                };
                counts[kind] += 1;
            }
            for (most, count) in most.iter_mut().zip(counts) {
                *most = (*most).max(count);
            }
            let names: Vec<_> = chain.iter().map(|d| format!("{d:?}")).collect();
            chains.insert((std::cmp::Reverse(names.len()), names.join(">")));
        }
        for (boxes, chain) in chains.into_iter().take(3) {
            out.push(format!("deepest: {} boxes, {chain}", boxes.0));
        }
        let [flex, grid, table, block, inline_block] = most;
        out.push(format!(
            "nesting: most flex {flex}, grid {grid}, table {table}, block {block}, inline-block {inline_block} on one chain"
        ));
    }
}

/// A selector of the document matches the element itself.
fn applies(selector: &Selector, entity: Entity, dom: &EcsDom) -> bool {
    selector.pseudo_element.is_none()
        && !selector.has_host()
        && !selector.has_slotted()
        && selector.matches(entity, dom)
}

fn order_of(selector: &Selector) -> (u16, u16, u16) {
    let s = selector.specificity;
    (s.id, s.class, s.tag)
}

/// What the subject compound of a selector names.
fn subject(selector: &Selector) -> &'static str {
    use SelectorComponent as C;
    let compound: Vec<_> = selector
        .components
        .iter()
        .take_while(|c| {
            !matches!(
                c,
                C::Descendant | C::Child | C::AdjacentSibling | C::GeneralSibling
            )
        })
        .collect();
    if compound.iter().any(|c| matches!(c, C::Id(_))) {
        "id"
    } else if compound.iter().any(|c| matches!(c, C::Class(_))) {
        "class"
    } else if compound.iter().any(|c| matches!(c, C::Tag(_))) {
        "tag"
    } else if compound
        .iter()
        .all(|c| matches!(c, C::Universal | C::HtmlNamespace))
    {
        "universal"
    } else {
        "other"
    }
}

/// `none` for a clear colour, else by its relative luminance.
fn shade(colour: CssColor) -> &'static str {
    let linear = |channel: u8| {
        let c = f32::from(channel) / 255.0;
        if c <= 0.04045 {
            c / 12.92
        } else {
            ((c + 0.055) / 1.055).powf(2.4)
        }
    };
    if colour.a == 0 {
        "none"
    } else if 0.2126 * linear(colour.r) + 0.7152 * linear(colour.g) + 0.0722 * linear(colour.b)
        < 0.5
    {
        "dark"
    } else {
        "light"
    }
}

fn place(rect: Rect) -> String {
    format!(
        "X {:.0} Y {:.0} W {:.0} H {:.0}",
        rect.origin.x, rect.origin.y, rect.size.width, rect.size.height
    )
}

fn capped<'a>(mut names: impl Iterator<Item = &'a str>) -> String {
    let mut out: Vec<_> = names.by_ref().take(MOST_NAMES).collect();
    if names.next().is_some() {
        out.push("…");
    }
    out.join(", ")
}
