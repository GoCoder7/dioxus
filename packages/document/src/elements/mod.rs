#![doc = include_str!("../../docs/head.md")]

use std::{
    cell::RefCell,
    collections::{HashMap, HashSet},
    rc::Rc,
};

use dioxus_html::extensions::*;
use dioxus_vdom::{
    Attribute, DynamicNode, Element, RenderError, Runtime, ScopeId, VNodeChild, use_drop, use_hook,
};
use dioxus_vdom_macro::*;
mod link;
pub use link::*;
mod stylesheet;
pub use stylesheet::*;
mod meta;
pub use meta::*;
mod script;
pub use script::*;
mod style;
pub use style::*;
mod title;
pub use title::*;

/// Warn the user if they try to change props on a element that is injected into the head
#[allow(unused)]
fn use_update_warning<T: PartialEq + Clone + 'static>(value: &T, name: &'static str) {
    use_update_warning_if(true, value, name);
}

/// Conditionally warn the user if they try to change props on an unkeyed head element
#[allow(unused)]
fn use_update_warning_if<T: PartialEq + Clone + 'static>(
    enabled: bool,
    value: &T,
    name: &'static str,
) {
    #[cfg(debug_assertions)]
    {
        let initial = use_hook(|| value.clone());

        if enabled && initial != *value {
            tracing::warn!("Changing the props of `{name}` is not supported ");
        }
    }
}

/// An error that can occur when extracting a single text node from a component
#[derive(Debug)]
pub enum ExtractSingleTextNodeError<'a> {
    /// The node contained an render error, so we can't extract the text node
    RenderError(&'a RenderError),
    /// There was only one child, but it wasn't a text node
    NonTextNode,
    /// There is multiple child nodes
    NonTemplate,
}

impl ExtractSingleTextNodeError<'_> {
    /// Log a warning depending on the error
    pub fn log(&self, component: &str) {
        match self {
            ExtractSingleTextNodeError::RenderError(err) => {
                tracing::error!("Error while rendering {component}: {err}");
            }
            ExtractSingleTextNodeError::NonTextNode => {
                tracing::error!(
                    "Error while rendering {component}: The children of {component} must be a single text node"
                );
            }
            ExtractSingleTextNodeError::NonTemplate => {
                tracing::error!(
                    "Error while rendering {component}: The children of {component} must be a single text node"
                );
            }
        }
    }
}

fn extract_single_text_node(children: &Element) -> Result<String, ExtractSingleTextNodeError<'_>> {
    let vnode = match children {
        Element::Ok(vnode) => vnode,
        Element::Err(err) => {
            return Err(ExtractSingleTextNodeError::RenderError(err));
        }
    };
    // The title's children must be in one of two forms:
    // 1. rsx! { "static text" }
    // 2. rsx! { "title: {dynamic_text}" }
    let mut children = vnode.children();
    let Some(child) = children.next() else {
        return Err(ExtractSingleTextNodeError::NonTemplate);
    };

    if children.next().is_some() {
        return Err(ExtractSingleTextNodeError::NonTemplate);
    }

    match child {
        // rsx! { "static text" }
        VNodeChild::Text(text) => Ok(text.text().to_string()),
        // rsx! { "title: {dynamic_text}" }
        VNodeChild::Dynamic(anchor) => {
            let mut dynamic_nodes = anchor.nodes();
            let dynamic_node = dynamic_nodes.next();
            if dynamic_nodes.next().is_some() {
                return Err(ExtractSingleTextNodeError::NonTemplate);
            }
            match dynamic_node {
                Some(slot) => match &*slot {
                    DynamicNode::Text(text) => Ok(text.value.clone()),
                    _ => Err(ExtractSingleTextNodeError::NonTextNode),
                },
                _ => Err(ExtractSingleTextNodeError::NonTemplate),
            }
        }
        _ => Err(ExtractSingleTextNodeError::NonTemplate),
    }
}

#[cfg(test)]
mod tests {
    use dioxus_vdom::{DynamicNode, DynamicValues, VNode, VText};
    use dioxus_vdom_template::{TemplateRawTree, TemplateStorage};

    use super::*;

    #[test]
    fn extracts_static_text() {
        static TREE: TemplateRawTree = TemplateRawTree::StaticText("static text");
        static STORAGE: TemplateStorage<2, 1, 1> = TemplateStorage::build_from_tree(&TREE);
        let children = Ok(VNode::new(
            STORAGE.as_template(),
            DynamicValues::from_parts(None, Box::new([]), Box::new([])),
        ));

        assert_eq!(
            extract_single_text_node(&children).expect("static text should extract"),
            "static text"
        );
    }

    #[test]
    fn extracts_formatted_text() {
        static TREE: TemplateRawTree = TemplateRawTree::DynamicNode;
        static STORAGE: TemplateStorage<1, 1, 1> = TemplateStorage::build_from_tree(&TREE);
        let children = Ok(VNode::new(
            STORAGE.as_template(),
            DynamicValues::from_parts(
                None,
                Box::new([DynamicNode::Text(VText::new("title: dynamic text"))]),
                Box::new([]),
            ),
        ));

        assert_eq!(
            extract_single_text_node(&children).expect("formatted text should extract"),
            "title: dynamic text"
        );
    }

    #[derive(Debug, Clone, PartialEq, Eq)]
    enum RecordedOp {
        Upsert {
            key: String,
            tag: String,
            attributes: Vec<(String, String)>,
            contents: Option<String>,
        },
        Remove(String),
        CreateLink(Option<String>),
        CreateHeadComponent,
    }

    type RecordedHeadNode = (String, Vec<(String, String)>, Option<String>);

    #[derive(Default)]
    struct RecordingDocument {
        ops: RefCell<Vec<RecordedOp>>,
        live: RefCell<HashMap<String, RecordedHeadNode>>,
    }

    impl crate::Document for RecordingDocument {
        fn eval(&self, js: String) -> crate::Eval {
            crate::NoOpDocument.eval(js)
        }

        fn create_link(&self, props: LinkProps) {
            self.ops
                .borrow_mut()
                .push(RecordedOp::CreateLink(props.href));
        }

        fn upsert_head_element(
            &self,
            key: &str,
            tag: &str,
            attributes: &[(&str, String)],
            contents: Option<String>,
        ) {
            let attrs: Vec<(String, String)> = attributes
                .iter()
                .map(|(k, v)| ((*k).to_string(), v.clone()))
                .collect();
            self.live.borrow_mut().insert(
                key.to_string(),
                (tag.to_string(), attrs.clone(), contents.clone()),
            );
            self.ops.borrow_mut().push(RecordedOp::Upsert {
                key: key.to_string(),
                tag: tag.to_string(),
                attributes: attrs,
                contents,
            });
        }

        fn remove_head_element(&self, key: &str) {
            self.live.borrow_mut().remove(key);
            self.ops
                .borrow_mut()
                .push(RecordedOp::Remove(key.to_string()));
        }

        fn create_head_component(&self) -> bool {
            self.ops.borrow_mut().push(RecordedOp::CreateHeadComponent);
            true
        }
    }

    #[test]
    fn keyed_head_registry_guards_spa_route_swap_and_removal() {
        let doc = Rc::new(RecordingDocument::default());
        let doc_trait: Rc<dyn crate::Document> = doc.clone();
        let registry = HeadKeyRegistry::default();

        // Route A mounts description + robots
        let route_a_desc = Rc::new(RefCell::new(KeyedHeadState::default()));
        let route_a_robots = Rc::new(RefCell::new(KeyedHeadState::default()));
        sync_keyed_head_element(
            &doc_trait,
            &registry,
            &route_a_desc,
            Some("meta:name:description".to_string()),
            "meta",
            vec![
                ("name", "description".to_string()),
                ("content", "Route A".to_string()),
            ],
            None,
        );
        sync_keyed_head_element(
            &doc_trait,
            &registry,
            &route_a_robots,
            Some("meta:name:robots".to_string()),
            "meta",
            vec![
                ("name", "robots".to_string()),
                ("content", "noindex".to_string()),
            ],
            None,
        );

        // Identical re-render is a no-op
        let ops_before = doc.ops.borrow().len();
        sync_keyed_head_element(
            &doc_trait,
            &registry,
            &route_a_desc,
            Some("meta:name:description".to_string()),
            "meta",
            vec![
                ("name", "description".to_string()),
                ("content", "Route A".to_string()),
            ],
            None,
        );
        assert_eq!(doc.ops.borrow().len(), ops_before);

        // Route B mounts description BEFORE Route A unmounts (and omits robots)
        let route_b_desc = Rc::new(RefCell::new(KeyedHeadState::default()));
        sync_keyed_head_element(
            &doc_trait,
            &registry,
            &route_b_desc,
            Some("meta:name:description".to_string()),
            "meta",
            vec![
                ("name", "description".to_string()),
                ("content", "Route B".to_string()),
            ],
            None,
        );
        let route_b_gen = route_b_desc.borrow().generation;
        assert!(registry.is_current("meta:name:description", route_b_gen));
        assert!(!registry.is_current("meta:name:description", route_a_desc.borrow().generation));

        // Route A unmounts: description must NOT be removed, robots MUST be removed
        sync_keyed_head_element(
            &doc_trait,
            &registry,
            &route_a_desc,
            None,
            "meta",
            vec![],
            None,
        );
        sync_keyed_head_element(
            &doc_trait,
            &registry,
            &route_a_robots,
            None,
            "meta",
            vec![],
            None,
        );

        let ops = doc.ops.borrow();
        assert!(!ops.contains(&RecordedOp::Remove("meta:name:description".to_string())));
        assert!(ops.contains(&RecordedOp::Remove("meta:name:robots".to_string())));
        assert!(registry.is_current("meta:name:description", route_b_gen));
    }

    #[test]
    fn keyed_components_update_reactively_without_hydration_slots() {
        use dioxus::prelude::dioxus_signals;
        use dioxus_vdom::{NoOpMutations, VirtualDom};

        #[derive(Clone, PartialEq, Props)]
        struct TestRoute {
            page: Rc<RefCell<u8>>,
        }

        fn app(props: TestRoute) -> Element {
            let page = *props.page.borrow();
            match page {
                0 => rsx! {
                    Meta { name: "description", content: "Home" }
                    Meta { name: "robots", content: "noindex" }
                    Link { rel: "canonical", href: "https://example.com/home" }
                    Link { rel: "stylesheet", href: "/app.css" }
                    Style { id: "theme", "body {{ color: red; }}" }
                },
                1 => rsx! {
                    Meta { name: "description", content: "About" }
                    Link { rel: "canonical", href: "https://example.com/about" }
                    Link { rel: "stylesheet", href: "/app.css" }
                    Style { id: "theme", "body {{ color: blue; }}" }
                },
                _ => rsx! {},
            }
        }

        let doc = Rc::new(RecordingDocument::default());
        let page = Rc::new(RefCell::new(0u8));
        let mut dom = VirtualDom::new_with_props(app, TestRoute { page: page.clone() });
        dom.provide_root_context(doc.clone() as Rc<dyn crate::Document>);
        dom.rebuild_in_place();

        {
            let ops = doc.ops.borrow();
            // Only the unkeyed stylesheet link should consume a head component slot
            assert_eq!(
                ops.iter()
                    .filter(|op| matches!(op, RecordedOp::CreateHeadComponent))
                    .count(),
                1
            );
            assert!(ops.contains(&RecordedOp::CreateLink(Some("/app.css".to_string()))));

            let live = doc.live.borrow();
            assert_eq!(live.len(), 4);
            assert!(live.contains_key("meta:name:description"));
            assert!(live.contains_key("meta:name:robots"));
            assert!(live.contains_key("link:rel:canonical"));
            assert_eq!(
                live.get("style:id:theme")
                    .and_then(|(_, _, c)| c.as_deref()),
                Some("body { color: red; }")
            );
        }

        doc.ops.borrow_mut().clear();
        *page.borrow_mut() = 1;
        dom.mark_dirty(ScopeId::APP);
        dom.render_immediate(&mut NoOpMutations);

        {
            let ops = doc.ops.borrow();
            assert!(ops.contains(&RecordedOp::Remove("meta:name:robots".to_string())));
            assert!(
                !ops.iter()
                    .any(|op| matches!(op, RecordedOp::Remove(k) if k.contains("stylesheet")))
            );

            let live = doc.live.borrow();
            assert_eq!(live.len(), 3);
            assert!(!live.contains_key("meta:name:robots"));
            assert!(
                live.get("meta:name:description")
                    .is_some_and(|(_, attrs, _)| attrs
                        .iter()
                        .any(|(k, v)| k == "content" && v == "About"))
            );
            assert!(live.get("link:rel:canonical").is_some_and(|(_, attrs, _)| {
                attrs
                    .iter()
                    .any(|(k, v)| k == "href" && v == "https://example.com/about")
            }));
            assert_eq!(
                live.get("style:id:theme")
                    .and_then(|(_, _, c)| c.as_deref()),
                Some("body { color: blue; }")
            );
        }
    }

    #[test]
    fn root_queued_head_removal_during_drop_drains_without_dropped_scope_panic() {
        use dioxus::prelude::dioxus_signals;
        use dioxus_vdom::{NoOpMutations, VirtualDom, queue_effect};

        #[derive(Default)]
        struct RootQueuedDocument {
            live: Rc<RefCell<HashMap<String, String>>>,
        }

        impl crate::Document for RootQueuedDocument {
            fn eval(&self, _js: String) -> crate::Eval {
                unreachable!("eval is not invoked by keyed head regression test")
            }

            fn upsert_head_element(
                &self,
                key: &str,
                _tag: &str,
                _attributes: &[(&str, String)],
                contents: Option<String>,
            ) {
                let live = self.live.clone();
                let key = key.to_string();
                let val = contents.unwrap_or_default();
                if let Some(rt) = Runtime::try_current() {
                    rt.in_scope(ScopeId::ROOT, || {
                        queue_effect(move || {
                            live.borrow_mut().insert(key, val);
                        });
                    });
                }
            }

            fn remove_head_element(&self, key: &str) {
                let live = self.live.clone();
                let key = key.to_string();
                if let Some(rt) = Runtime::try_current() {
                    rt.in_scope(ScopeId::ROOT, || {
                        queue_effect(move || {
                            live.borrow_mut().remove(&key);
                        });
                    });
                }
            }
        }

        #[derive(Clone, PartialEq)]
        struct ToggleProps {
            mounted: Rc<RefCell<bool>>,
        }

        fn app(props: ToggleProps) -> Element {
            if *props.mounted.borrow() {
                rsx! {
                    Style { id: "active-theme", ".theme {{ color: red; }}" }
                }
            } else {
                rsx! {}
            }
        }

        let doc = Rc::new(RootQueuedDocument::default());
        let mounted = Rc::new(RefCell::new(true));
        let mut dom = VirtualDom::new_with_props(
            app,
            ToggleProps {
                mounted: mounted.clone(),
            },
        );
        dom.provide_root_context(doc.clone() as Rc<dyn crate::Document>);
        dom.rebuild_in_place();
        dom.render_immediate(&mut NoOpMutations);
        assert_eq!(
            doc.live
                .borrow()
                .get("style:id:active-theme")
                .map(String::as_str),
            Some(".theme { color: red; }")
        );

        // Unmount the Style component so `use_drop` fires `remove_head_element`
        // while the child scope is being dropped; draining effects via `process_events`
        // must not panic on `self.scopes.contains(effect.order.id.index())` and must
        // remove the key.
        *mounted.borrow_mut() = false;
        dom.mark_dirty(ScopeId::APP);
        dom.render_immediate(&mut NoOpMutations);
        dom.process_events();
        assert!(
            !doc.live.borrow().contains_key("style:id:active-theme"),
            "root-queued remove_head_element must drain cleanly and remove the unmounted head key"
        );
    }
}

fn get_or_insert_root_context<T: Default + Clone + 'static>() -> T {
    let rt = Runtime::current();
    match rt.has_context::<T>(ScopeId::ROOT) {
        Some(context) => context,
        None => {
            let context = T::default();
            rt.provide_context(ScopeId::ROOT, context.clone());
            context
        }
    }
}

#[derive(Default, Clone)]
pub(crate) struct HeadKeyRegistry(Rc<RefCell<HashMap<String, u64>>>);

impl HeadKeyRegistry {
    pub(crate) fn current() -> Self {
        get_or_insert_root_context::<Self>()
    }

    pub(crate) fn claim(&self, key: &str) -> u64 {
        let mut map = self.0.borrow_mut();
        let next = map.get(key).copied().unwrap_or(0) + 1;
        map.insert(key.to_string(), next);
        next
    }

    #[cfg(test)]
    pub(crate) fn is_current(&self, key: &str, generation: u64) -> bool {
        self.0.borrow().get(key).copied() == Some(generation)
    }

    pub(crate) fn release_if_current(&self, key: &str, generation: u64) -> bool {
        let mut map = self.0.borrow_mut();
        if map.get(key).copied() == Some(generation) {
            map.remove(key);
            true
        } else {
            false
        }
    }
}

#[derive(Default)]
struct KeyedHeadState {
    key: Option<String>,
    generation: u64,
    attributes: Vec<(&'static str, String)>,
    contents: Option<String>,
}

fn sync_keyed_head_element(
    document: &Rc<dyn crate::Document>,
    registry: &HeadKeyRegistry,
    state: &Rc<RefCell<KeyedHeadState>>,
    key: Option<String>,
    tag: &'static str,
    attributes: Vec<(&'static str, String)>,
    contents: Option<String>,
) {
    let mut state = state.borrow_mut();
    match key {
        Some(new_key) => {
            let key_changed = state.key.as_deref() != Some(new_key.as_str());
            let payload_changed =
                key_changed || state.attributes != attributes || state.contents != contents;
            if !payload_changed {
                return;
            }
            if key_changed
                && let Some(old_key) = state.key.take()
                && registry.release_if_current(&old_key, state.generation)
            {
                document.remove_head_element(&old_key);
            }
            let generation = registry.claim(&new_key);
            document.upsert_head_element(&new_key, tag, &attributes, contents.clone());
            state.key = Some(new_key);
            state.generation = generation;
            state.attributes = attributes;
            state.contents = contents;
        }
        None => {
            if let Some(old_key) = state.key.take() {
                if registry.release_if_current(&old_key, state.generation) {
                    document.remove_head_element(&old_key);
                }
                state.generation = 0;
                state.attributes.clear();
                state.contents = None;
            }
        }
    }
}

pub(crate) fn use_keyed_head_element(
    key: Option<String>,
    tag: &'static str,
    attributes: Vec<(&'static str, String)>,
    contents: Option<String>,
) {
    let document = use_hook(crate::document);
    let registry = use_hook(HeadKeyRegistry::current);
    let state = use_hook(|| Rc::new(RefCell::new(KeyedHeadState::default())));

    {
        let document = document.clone();
        let registry = registry.clone();
        let state = state.clone();
        use_drop(move || {
            let mut state = state.borrow_mut();
            if let Some(key) = state.key.take()
                && registry.release_if_current(&key, state.generation)
            {
                document.remove_head_element(&key);
            }
        });
    }

    sync_keyed_head_element(&document, &registry, &state, key, tag, attributes, contents);
}

pub(crate) fn find_attr_value(attributes: &[(&str, String)], name: &str) -> Option<String> {
    attributes
        .iter()
        .rev()
        .find(|(k, _)| *k == name)
        .map(|(_, v)| v.clone())
}

#[derive(Default, Clone)]
struct DeduplicationContext(Rc<RefCell<HashSet<String>>>);

impl DeduplicationContext {
    fn should_insert(&self, href: &str) -> bool {
        let mut set = self.0.borrow_mut();
        let present = set.contains(href);
        if !present {
            set.insert(href.to_string());
            true
        } else {
            false
        }
    }
}

/// Extend a list of string attributes with a list of dioxus attribute
pub(crate) fn extend_attributes(
    attributes: &mut Vec<(&'static str, String)>,
    additional_attributes: &[Attribute],
) {
    for additional_attribute in additional_attributes {
        let attribute_value_as_string = match &additional_attribute.value {
            dioxus_vdom::AttributeValue::Text(v) => v.to_string(),
            dioxus_vdom::AttributeValue::Float(v) => v.to_string(),
            dioxus_vdom::AttributeValue::Int(v) => v.to_string(),
            dioxus_vdom::AttributeValue::Bool(v) => v.to_string(),
            dioxus_vdom::AttributeValue::Listener(_) | dioxus_vdom::AttributeValue::Any(_) => {
                tracing::error!(
                    "document::* elements do not support event listeners or any value attributes. Expected displayable attribute, found {:?}",
                    additional_attribute.value
                );
                continue;
            }
            dioxus_vdom::AttributeValue::None => {
                continue;
            }
        };
        attributes.push((additional_attribute.name, attribute_value_as_string));
    }
}
