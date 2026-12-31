//! The element interface of a name in the HTML namespace (HTML §3.2.2
//! "Elements in the DOM").

use elidex_ecs::is_valid_custom_element_name;

/// The interfaces that HTML defines for its elements.  The set is closed: a
/// script engine chooses a prototype by a `match` over all of them.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum HtmlElementInterface {
    /// `HTMLElement`
    Element,
    /// `HTMLUnknownElement`
    Unknown,
    /// `HTMLAnchorElement`
    Anchor,
    /// `HTMLAreaElement`
    Area,
    /// `HTMLAudioElement`
    Audio,
    /// `HTMLBaseElement`
    Base,
    /// `HTMLBodyElement`
    Body,
    /// `HTMLBRElement`
    Br,
    /// `HTMLButtonElement`
    Button,
    /// `HTMLCanvasElement`
    Canvas,
    /// `HTMLTableCaptionElement`
    TableCaption,
    /// `HTMLQuoteElement`
    Quote,
    /// `HTMLTableColElement`
    TableCol,
    /// `HTMLDataElement`
    Data,
    /// `HTMLDataListElement`
    DataList,
    /// `HTMLModElement`
    Mod,
    /// `HTMLDetailsElement`
    Details,
    /// `HTMLDialogElement`
    Dialog,
    /// `HTMLDivElement`
    Div,
    /// `HTMLDListElement`
    DList,
    /// `HTMLEmbedElement`
    Embed,
    /// `HTMLFieldSetElement`
    FieldSet,
    /// `HTMLFormElement`
    Form,
    /// `HTMLHeadingElement`
    Heading,
    /// `HTMLHeadElement`
    Head,
    /// `HTMLHRElement`
    Hr,
    /// `HTMLHtmlElement`
    Html,
    /// `HTMLIFrameElement`
    IFrame,
    /// `HTMLImageElement`
    Image,
    /// `HTMLInputElement`
    Input,
    /// `HTMLLabelElement`
    Label,
    /// `HTMLLegendElement`
    Legend,
    /// `HTMLLIElement`
    Li,
    /// `HTMLLinkElement`
    Link,
    /// `HTMLMapElement`
    Map,
    /// `HTMLMenuElement`
    Menu,
    /// `HTMLMetaElement`
    Meta,
    /// `HTMLMeterElement`
    Meter,
    /// `HTMLObjectElement`
    Object,
    /// `HTMLOListElement`
    OList,
    /// `HTMLOptGroupElement`
    OptGroup,
    /// `HTMLOptionElement`
    Option,
    /// `HTMLOutputElement`
    Output,
    /// `HTMLParagraphElement`
    Paragraph,
    /// `HTMLPictureElement`
    Picture,
    /// `HTMLPreElement`
    Pre,
    /// `HTMLProgressElement`
    Progress,
    /// `HTMLScriptElement`
    Script,
    /// `HTMLSelectElement`
    Select,
    /// `HTMLSelectedContentElement`
    SelectedContent,
    /// `HTMLSlotElement`
    Slot,
    /// `HTMLSourceElement`
    Source,
    /// `HTMLSpanElement`
    Span,
    /// `HTMLStyleElement`
    Style,
    /// `HTMLTableElement`
    Table,
    /// `HTMLTableSectionElement`
    TableSection,
    /// `HTMLTableCellElement`
    TableCell,
    /// `HTMLTemplateElement`
    Template,
    /// `HTMLTextAreaElement`
    TextArea,
    /// `HTMLTimeElement`
    Time,
    /// `HTMLTitleElement`
    Title,
    /// `HTMLTableRowElement`
    TableRow,
    /// `HTMLTrackElement`
    Track,
    /// `HTMLUListElement`
    UList,
    /// `HTMLVideoElement`
    Video,
    /// `HTMLDirectoryElement`
    Directory,
    /// `HTMLFontElement`
    Font,
    /// `HTMLFrameElement`
    Frame,
    /// `HTMLFrameSetElement`
    FrameSet,
    /// `HTMLMarqueeElement`
    Marquee,
    /// `HTMLParamElement`
    Param,
}

/// The element interface of the element in the HTML namespace whose local name
/// is `local_name` (HTML §3.2.2), in the order of the steps there.
///
/// The name is compared as it is: `DIV` is not `div`.
///
/// Step 5, the elements that another specification defines in the HTML
/// namespace, has no name here: elidex takes no such specification.
#[must_use]
#[allow(clippy::match_same_arms, clippy::too_many_lines)] // one arm per step of §3.2.2
pub fn html_element_interface(local_name: &str) -> HtmlElementInterface {
    use HtmlElementInterface as I;

    match local_name {
        // Step 1.
        "applet" | "bgsound" | "blink" | "isindex" | "keygen" | "multicol" | "nextid"
        | "spacer" => I::Unknown,
        // Step 2.
        "acronym" | "basefont" | "big" | "center" | "nobr" | "noembed" | "noframes"
        | "plaintext" | "rb" | "rtc" | "strike" | "tt" => I::Element,
        // Step 3.
        "listing" | "xmp" => I::Pre,
        // Step 4.
        "abbr" | "address" | "article" | "aside" | "b" | "bdi" | "bdo" | "cite" | "code" | "dd"
        | "dfn" | "dt" | "em" | "figcaption" | "figure" | "footer" | "header" | "hgroup" | "i"
        | "kbd" | "main" | "mark" | "nav" | "noscript" | "rp" | "rt" | "ruby" | "s" | "samp"
        | "search" | "section" | "small" | "strong" | "sub" | "summary" | "sup" | "u" | "var"
        | "wbr" => I::Element,
        "a" => I::Anchor,
        "area" => I::Area,
        "audio" => I::Audio,
        "base" => I::Base,
        "body" => I::Body,
        "br" => I::Br,
        "button" => I::Button,
        "canvas" => I::Canvas,
        "caption" => I::TableCaption,
        "blockquote" | "q" => I::Quote,
        "col" | "colgroup" => I::TableCol,
        "data" => I::Data,
        "datalist" => I::DataList,
        "del" | "ins" => I::Mod,
        "details" => I::Details,
        "dialog" => I::Dialog,
        "div" => I::Div,
        "dl" => I::DList,
        "embed" => I::Embed,
        "fieldset" => I::FieldSet,
        "form" => I::Form,
        "h1" | "h2" | "h3" | "h4" | "h5" | "h6" => I::Heading,
        "head" => I::Head,
        "hr" => I::Hr,
        "html" => I::Html,
        "iframe" => I::IFrame,
        "img" => I::Image,
        "input" => I::Input,
        "label" => I::Label,
        "legend" => I::Legend,
        "li" => I::Li,
        "link" => I::Link,
        "map" => I::Map,
        "menu" => I::Menu,
        "meta" => I::Meta,
        "meter" => I::Meter,
        "object" => I::Object,
        "ol" => I::OList,
        "optgroup" => I::OptGroup,
        "option" => I::Option,
        "output" => I::Output,
        "p" => I::Paragraph,
        "picture" => I::Picture,
        "pre" => I::Pre,
        "progress" => I::Progress,
        "script" => I::Script,
        "select" => I::Select,
        "selectedcontent" => I::SelectedContent,
        "slot" => I::Slot,
        "source" => I::Source,
        "span" => I::Span,
        "style" => I::Style,
        "table" => I::Table,
        "tbody" | "tfoot" | "thead" => I::TableSection,
        "td" | "th" => I::TableCell,
        "template" => I::Template,
        "textarea" => I::TextArea,
        "time" => I::Time,
        "title" => I::Title,
        "tr" => I::TableRow,
        "track" => I::Track,
        "ul" => I::UList,
        "video" => I::Video,
        "dir" => I::Directory,
        "font" => I::Font,
        "frame" => I::Frame,
        "frameset" => I::FrameSet,
        "marquee" => I::Marquee,
        "param" => I::Param,
        // Step 6.
        _ if is_valid_custom_element_name(local_name) => I::Element,
        // Step 7.
        _ => I::Unknown,
    }
}

#[cfg(test)]
mod tests {
    use super::{html_element_interface, HtmlElementInterface as I};

    /// Every row of the step 1 to step 4 names, with its interface.
    const ROWS: &[(&str, I)] = &[
        ("applet bgsound blink isindex keygen multicol nextid spacer", I::Unknown),
        ("acronym basefont big center nobr noembed noframes plaintext rb rtc strike tt", I::Element),
        ("listing xmp", I::Pre),
        ("abbr address article aside b bdi bdo cite code dd dfn dt em figcaption figure footer header hgroup i kbd main mark nav noscript rp rt ruby s samp search section small strong sub summary sup u var wbr", I::Element),
        ("a", I::Anchor),
        ("area", I::Area),
        ("audio", I::Audio),
        ("base", I::Base),
        ("body", I::Body),
        ("br", I::Br),
        ("button", I::Button),
        ("canvas", I::Canvas),
        ("caption", I::TableCaption),
        ("blockquote q", I::Quote),
        ("col colgroup", I::TableCol),
        ("data", I::Data),
        ("datalist", I::DataList),
        ("del ins", I::Mod),
        ("details", I::Details),
        ("dialog", I::Dialog),
        ("div", I::Div),
        ("dl", I::DList),
        ("embed", I::Embed),
        ("fieldset", I::FieldSet),
        ("form", I::Form),
        ("h1 h2 h3 h4 h5 h6", I::Heading),
        ("head", I::Head),
        ("hr", I::Hr),
        ("html", I::Html),
        ("iframe", I::IFrame),
        ("img", I::Image),
        ("input", I::Input),
        ("label", I::Label),
        ("legend", I::Legend),
        ("li", I::Li),
        ("link", I::Link),
        ("map", I::Map),
        ("menu", I::Menu),
        ("meta", I::Meta),
        ("meter", I::Meter),
        ("object", I::Object),
        ("ol", I::OList),
        ("optgroup", I::OptGroup),
        ("option", I::Option),
        ("output", I::Output),
        ("p", I::Paragraph),
        ("picture", I::Picture),
        ("pre", I::Pre),
        ("progress", I::Progress),
        ("script", I::Script),
        ("select", I::Select),
        ("selectedcontent", I::SelectedContent),
        ("slot", I::Slot),
        ("source", I::Source),
        ("span", I::Span),
        ("style", I::Style),
        ("table", I::Table),
        ("tbody tfoot thead", I::TableSection),
        ("td th", I::TableCell),
        ("template", I::Template),
        ("textarea", I::TextArea),
        ("time", I::Time),
        ("title", I::Title),
        ("tr", I::TableRow),
        ("track", I::Track),
        ("ul", I::UList),
        ("video", I::Video),
        ("dir", I::Directory),
        ("font", I::Font),
        ("frame", I::Frame),
        ("frameset", I::FrameSet),
        ("marquee", I::Marquee),
        ("param", I::Param),
    ];

    #[test]
    fn every_row() {
        for &(names, interface) in ROWS {
            for name in names.split(' ') {
                assert_eq!(html_element_interface(name), interface, "{name}");
            }
        }
    }

    #[test]
    fn a_valid_custom_element_name_is_an_html_element() {
        for name in ["my-element", "xml-a", "x-é"] {
            assert_eq!(html_element_interface(name), I::Element, "{name}");
        }
    }

    #[test]
    fn every_other_name_is_unknown() {
        for name in [
            "foo",
            "DIV",
            "Div",
            "x-A",
            "annotation-xml",
            "svg",
            "math",
            "",
        ] {
            assert_eq!(html_element_interface(name), I::Unknown, "{name}");
        }
    }
}
