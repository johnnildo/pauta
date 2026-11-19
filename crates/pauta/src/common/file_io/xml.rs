//! Port of `src/Common/FileIO/Xml.ts` (OSMD 1.9.7).
//!
//! OSMD wraps the browser DOM. Here the document is parsed with `roxmltree` into a small
//! owned tree, because `combinedElement` mutates the DOM (it appends the children of later
//! `<notations>` to the first one, and later reads see the merged node). Text and other
//! non-element nodes are kept as children so `value` and `hasElements` behave as in the
//! DOM: `value` is the text only when the element has exactly one child and it is text.
//! One difference: roxmltree turns CDATA into text, where the DOM keeps a CDATA node
//! (whose element would get an empty `value`).

use std::cell::RefCell;
use std::rc::Rc;

/// `IXmlAttribute` (a DOM `Attr`).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct IXmlAttribute {
    pub name: String,
    pub value: String,
}

#[derive(Debug)]
struct XmlNode {
    /// `nodeName`, case preserved.
    node_name: String,
    attrs: Vec<IXmlAttribute>,
    children: RefCell<Vec<XmlChild>>,
}

#[derive(Clone, Debug)]
enum XmlChild {
    Element(Rc<XmlNode>),
    Text(String),
    /// Comments and processing instructions.
    Other,
}

impl XmlChild {
    fn deep_clone(&self) -> XmlChild {
        match self {
            XmlChild::Element(n) => XmlChild::Element(Rc::new(XmlNode {
                node_name: n.node_name.clone(),
                attrs: n.attrs.clone(),
                children: RefCell::new(n.children.borrow().iter().map(XmlChild::deep_clone).collect()),
            })),
            other => other.clone(),
        }
    }
}

/// Wrapper of an XML element. The public fields are computed when the wrapper is created,
/// as in OSMD.
#[derive(Clone, Debug)]
pub struct IXmlElement {
    pub name: String,
    pub value: String,
    pub has_attributes: bool,
    pub first_attribute: Option<IXmlAttribute>,
    pub has_elements: bool,
    elem: Rc<XmlNode>,
}

impl IXmlElement {
    fn new(elem: Rc<XmlNode>) -> IXmlElement {
        let (value, has_elements) = {
            let children = elem.children.borrow();
            let value = match children.as_slice() {
                [XmlChild::Text(t)] => t.clone(),
                _ => String::new(),
            };
            (value, !children.is_empty())
        };
        IXmlElement {
            name: elem.node_name.to_lowercase(),
            value,
            has_attributes: !elem.attrs.is_empty(),
            first_attribute: elem.attrs.first().cloned(),
            has_elements,
            elem,
        }
    }

    /// Parses a document and returns its root element.
    pub fn parse_document(text: &str) -> Result<IXmlElement, String> {
        let options = roxmltree::ParsingOptions { allow_dtd: true, ..Default::default() };
        let doc = roxmltree::Document::parse_with_options(text, options).map_err(|e| e.to_string())?;
        Ok(IXmlElement::new(convert(doc.root_element())))
    }

    /// `attribute(name)`: the attribute's value, `None` when absent (DOM `null`).
    pub fn attribute(&self, attribute_name: &str) -> Option<&str> {
        self.elem.attrs.iter().find(|a| a.name == attribute_name).map(|a| a.value.as_str())
    }

    pub fn attributes(&self) -> &[IXmlAttribute] {
        &self.elem.attrs
    }

    /// First child element named `element_name` (compared lower-cased, as OSMD does).
    pub fn element(&self, element_name: &str) -> Option<IXmlElement> {
        let found = self.elem.children.borrow().iter().find_map(|c| match c {
            XmlChild::Element(n) if n.node_name.to_lowercase() == element_name => Some(n.clone()),
            _ => None,
        });
        found.map(IXmlElement::new)
    }

    /// `elements()`: all child elements.
    pub fn elements_all(&self) -> Vec<IXmlElement> {
        self.child_elements(None)
    }

    /// `elements(nodeName)`: child elements with that name.
    pub fn elements(&self, node_name: &str) -> Vec<IXmlElement> {
        if node_name.is_empty() {
            return self.child_elements(None);
        }
        self.child_elements(Some(&node_name.to_lowercase()))
    }

    fn child_elements(&self, name: Option<&str>) -> Vec<IXmlElement> {
        let nodes: Vec<Rc<XmlNode>> = self
            .elem
            .children
            .borrow()
            .iter()
            .filter_map(|c| match c {
                XmlChild::Element(n) if name.is_none_or(|nm| n.node_name.to_lowercase() == nm) => Some(n.clone()),
                _ => None,
            })
            .collect();
        nodes.into_iter().map(IXmlElement::new).collect()
    }

    /// The first child element named `element_name`, with deep copies of the children of
    /// all later same-named siblings appended to it. Mutates the tree, like OSMD.
    pub fn combined_element(&self, element_name: &str) -> Option<IXmlElement> {
        let matching: Vec<Rc<XmlNode>> = self
            .elem
            .children
            .borrow()
            .iter()
            .filter_map(|c| match c {
                XmlChild::Element(n) if n.node_name.to_lowercase() == element_name => Some(n.clone()),
                _ => None,
            })
            .collect();
        let first = matching.first()?.clone();
        for other in &matching[1..] {
            let copies: Vec<XmlChild> = other.children.borrow().iter().map(XmlChild::deep_clone).collect();
            first.children.borrow_mut().extend(copies);
        }
        Some(IXmlElement::new(first))
    }

    /// Reference identity of the wrapped DOM element.
    pub fn same_node(&self, other: &IXmlElement) -> bool {
        Rc::ptr_eq(&self.elem, &other.elem)
    }
}

fn convert(node: roxmltree::Node) -> Rc<XmlNode> {
    let attrs = node
        .attributes()
        .map(|a| IXmlAttribute { name: qualified_name(a.namespace(), a.name(), node), value: a.value().to_string() })
        .collect();
    let children = node
        .children()
        .map(|c| match c.node_type() {
            roxmltree::NodeType::Element => XmlChild::Element(convert(c)),
            roxmltree::NodeType::Text => XmlChild::Text(c.text().unwrap_or("").to_string()),
            _ => XmlChild::Other,
        })
        .collect();
    let tag = node.tag_name();
    Rc::new(XmlNode {
        node_name: qualified_name(tag.namespace(), tag.name(), node),
        attrs,
        children: RefCell::new(children),
    })
}

/// The DOM's `nodeName` keeps the prefix (`xlink:href`); roxmltree resolves it to a URI.
fn qualified_name(namespace: Option<&str>, local: &str, node: roxmltree::Node) -> String {
    match namespace.and_then(|uri| node.lookup_prefix(uri)) {
        Some(prefix) if !prefix.is_empty() => format!("{prefix}:{local}"),
        _ => local.to_string(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn value_only_for_single_text_child() {
        let root = IXmlElement::parse_document("<a><b> x </b><c>\n <d/>\n</c></a>").unwrap();
        assert_eq!(root.element("b").unwrap().value, " x ");
        let c = root.element("c").unwrap();
        assert_eq!(c.value, "");
        assert!(c.has_elements);
        assert!(root.element("missing").is_none());
        assert_eq!(root.elements_all().len(), 2);
    }

    #[test]
    fn combined_element_merges_and_mutates() {
        let root = IXmlElement::parse_document(
            "<note><notations><slur type=\"start\"/></notations><notations><tied type=\"stop\"/></notations></note>",
        )
        .unwrap();
        let combined = root.combined_element("notations").unwrap();
        assert_eq!(combined.elements_all().len(), 2);
        // later reads see the merged node
        assert!(root.element("notations").unwrap().element("tied").is_some());
    }

    #[test]
    fn names_lowercased_attributes_kept() {
        let root = IXmlElement::parse_document("<Score-Partwise version=\"3.1\"/>").unwrap();
        assert_eq!(root.name, "score-partwise");
        assert_eq!(root.attribute("version"), Some("3.1"));
        assert_eq!(root.first_attribute.as_ref().unwrap().name, "version");
    }
}
