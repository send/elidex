//! Live SVG string reflection (SVG 2 §4.6.7).

use elidex_ecs::{EcsDom, Entity};
use elidex_plugin::DomString;

/// The reflected attribute stays fixed even when the deprecated XLink
/// spelling is the one currently present.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SvgString {
    /// SVGElement.className.
    Class,
    /// SVGURIReference.href.
    Href,
    /// SVGAElement.target.
    Target,
}

impl SvgString {
    /// Stable local name for `[SameObject]` identity.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::Class => "class",
            Self::Href => "href",
            Self::Target => "target",
        }
    }

    /// SVG 2 §4.6.7 setter steps 3–4. Choose after argument conversion.
    #[must_use]
    pub fn attribute(self, dom: &EcsDom, owner: Entity) -> &'static str {
        if self == Self::Href {
            dom.href_reference_name(owner)
        } else {
            self.name()
        }
    }

    /// Both getters return the non-animated value. Only target has a
    /// nonempty initial value (SVG 2 §16.2).
    #[must_use]
    pub fn value(self, dom: &EcsDom, owner: Entity) -> DomString {
        dom.get_attribute(owner, self.attribute(dom, owner))
            .unwrap_or_else(|| {
                if self == Self::Target {
                    "_self".into()
                } else {
                    DomString::default()
                }
            })
    }
}
