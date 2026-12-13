use std::marker::PhantomData;

use dioxus_core::dioxus_vdom::{
    AttributeValue, BorrowedAttributeValue, ElementId, StaticElement, VNode, VNodeChild,
    WriteMutations,
};
use dioxus_core::prelude::*;

#[derive(Debug, Clone)]
struct ElementSnapshot {
    tag: &'static str,
    depth: usize,
    static_attrs: Vec<(&'static str, &'static str, Option<&'static str>)>,
    dynamic_attrs: Vec<(&'static str, String, Option<&'static str>)>,
}

impl ElementSnapshot {
    #[cfg(feature = "source-locations")]
    fn static_attr_entries(&self, name: &str) -> Vec<(&'static str, Option<&'static str>)> {
        self.static_attrs
            .iter()
            .filter(|(attr_name, _, _)| *attr_name == name)
            .map(|(_, value, ns)| (*value, *ns))
            .collect()
    }

    fn all_attr_values(&self, name: &str) -> Vec<String> {
        let mut out = Vec::new();
        for (attr_name, value, _) in &self.static_attrs {
            if *attr_name == name {
                out.push((*value).to_string());
            }
        }
        for (attr_name, value, _) in &self.dynamic_attrs {
            if *attr_name == name {
                out.push(value.clone());
            }
        }
        out
    }

    #[cfg(feature = "source-locations")]
    fn all_attr_entries(&self, name: &str) -> Vec<(String, Option<&'static str>)> {
        let mut out = Vec::new();
        for (attr_name, value, ns) in &self.static_attrs {
            if *attr_name == name {
                out.push(((*value).to_string(), *ns));
            }
        }
        for (attr_name, value, ns) in &self.dynamic_attrs {
            if *attr_name == name {
                out.push((value.clone(), *ns));
            }
        }
        out
    }
}

fn collect_elements(vnode: &VNode) -> Vec<ElementSnapshot> {
    let mut out = Vec::new();
    for child in vnode.children() {
        if let VNodeChild::Element(el) = child {
            collect_element_recursive(el, 0, &mut out);
        }
    }
    out
}

fn collect_element_recursive(el: StaticElement<'_>, depth: usize, out: &mut Vec<ElementSnapshot>) {
    let static_attrs = el.static_attributes().collect();
    let mut dynamic_attrs = Vec::new();
    for anchor in el.dynamic_anchors() {
        for slot in anchor.attrs() {
            for attr in slot.attrs() {
                if let AttributeValue::Text(text) = &attr.value {
                    dynamic_attrs.push((attr.name, text.clone(), attr.namespace));
                }
            }
        }
    }
    out.push(ElementSnapshot {
        tag: el.tag(),
        depth,
        static_attrs,
        dynamic_attrs,
    });
    for child in el.children() {
        if let VNodeChild::Element(child_el) = child {
            collect_element_recursive(child_el, depth + 1, out);
        }
    }
}

#[derive(Default)]
struct RecordingMutations {
    recorded_attrs: Vec<(String, Option<String>, String)>,
}

impl WriteMutations for RecordingMutations {
    fn can_cache_template_roots(&mut self) -> bool {
        false
    }
    fn push_id(&mut self, _id: ElementId) {}
    fn child(&mut self, _index: usize) {}
    fn pop(&mut self) {}
    fn create_element(&mut self, _tag: &str, _ns: Option<&str>) {}
    fn create_text(&mut self, _value: &str) {}
    fn clone(&mut self) {}
    fn append_children(&mut self, _m: usize) {}
    fn replace_with(&mut self, _m: usize) {}
    fn insert_after(&mut self, _m: usize) {}
    fn insert_before(&mut self, _m: usize) {}
    fn set_attribute(&mut self, name: &str, ns: Option<&str>, value: BorrowedAttributeValue<'_>) {
        if let BorrowedAttributeValue::Text(text) = value {
            self.recorded_attrs.push((
                name.to_string(),
                ns.map(ToString::to_string),
                text.to_string(),
            ));
        }
    }
    fn set_text(&mut self, _value: &str) {}
    fn add_event_listener(&mut self, _name: &str) {}
    fn remove_event_listener(&mut self, _name: &str) {}
    fn remove(&mut self) {}
    fn set_id(&mut self, _id: ElementId) {}
}

#[cfg(feature = "source-locations")]
fn parse_source_location(raw: &str) -> (&str, u32, u32) {
    let (file_and_line, col_str) = raw
        .rsplit_once(':')
        .expect("data-dx-source must contain trailing :column");
    let (file, line_str) = file_and_line
        .rsplit_once(':')
        .expect("data-dx-source must contain :line:column");
    let line: u32 = line_str
        .parse()
        .expect("data-dx-source line must be numeric");
    let col: u32 = col_str
        .parse()
        .expect("data-dx-source column must be numeric");
    (file, line, col)
}

#[component]
fn NestedSample() -> Element {
    rsx! {
        div {
            class: "outer",
            section {
                span { "leaf" }
            }
            p { "sibling-child" }
        }
    }
}

#[component]
fn SiblingRootsSample() -> Element {
    rsx! {
        header {
            h1 { "title" }
        }
        footer {
            small { "note" }
        }
    }
}

#[cfg(feature = "source-locations")]
#[component]
fn ExplicitOverridesSample() -> Element {
    rsx! {
        div {
            "data-dx-source": "custom.rs:1:1",
            "data-dx-component": "CustomComp",
            span {
                "data-dx-source": "child_custom.rs:2:3",
            }
        }
    }
}

#[cfg(feature = "source-locations")]
#[component]
fn PartialOverridesSample() -> Element {
    rsx! {
        div {
            "data-dx-source": "only_source.rs:10:2",
        }
        p {
            "data-dx-component": "OnlyCustomComp",
        }
    }
}

#[component]
fn SpreadAttrsSample() -> Element {
    let root_attrs: Vec<Attribute> = vec![Attribute::new("data-extra", "root", None, false)];
    let child_attrs: Vec<Attribute> = vec![Attribute::new("data-extra", "child", None, false)];
    rsx! {
        div {
            class: "spread-host",
            ..root_attrs,
            span {
                ..child_attrs,
                "spread-child"
            }
        }
    }
}

#[component]
fn GenericBox<T: PartialEq + Clone + 'static>(
    label: String,
    _phantom: PhantomData<T>,
) -> Element {
    rsx! {
        article {
            class: "generic-box",
            span { "{label}" }
        }
    }
}

#[component]
fn FragmentAndControlFlowSample(show_extra: bool) -> Element {
    let items = ["a", "b"];
    let spread_attrs: Vec<Attribute> = Vec::new();
    rsx! {
        Fragment {
            div {
                id: "frag-root",
                ..spread_attrs,
                if show_extra {
                    aside {
                        em { "extra" }
                    }
                }
                ul {
                    for item in items {
                        li { key: "{item}", "{item}" }
                    }
                }
            }
        }
    }
}

#[cfg(not(feature = "source-locations"))]
#[test]
fn disabled_by_default_emits_zero_dx_source_or_component_attributes() {
    let samples = [
        NestedSample(),
        SiblingRootsSample(),
        SpreadAttrsSample(),
        GenericBox(GenericBoxProps {
            label: "hello".to_string(),
            _phantom: PhantomData::<u32>,
        }),
    ];

    for element in samples {
        let vnode = element.expect("component should render VNode");
        let elements = collect_elements(&vnode);
        assert!(!elements.is_empty(), "expected static elements in template");
        for el in elements {
            assert!(
                el.all_attr_values("data-dx-source").is_empty(),
                "data-dx-source must not be emitted when feature is disabled on <{}> at depth {}",
                el.tag,
                el.depth
            );
            assert!(
                el.all_attr_values("data-dx-component").is_empty(),
                "data-dx-component must not be emitted when feature is disabled on <{}> at depth {}",
                el.tag,
                el.depth
            );
        }
    }
}

#[cfg(not(feature = "source-locations"))]
#[test]
fn generic_and_fragment_vdom_render_emits_zero_dx_attrs_without_feature() {
    #[allow(non_snake_case)]
    fn GenericHost() -> Element {
        rsx! {
            GenericBox::<u32> {
                label: "mounted".to_string(),
                _phantom: PhantomData,
            }
            FragmentAndControlFlowSample { show_extra: true }
        }
    }

    let mut dom = VirtualDom::new(GenericHost);
    let mut mutations = RecordingMutations::default();
    dom.rebuild(&mut mutations);

    assert!(
        mutations
            .recorded_attrs
            .iter()
            .all(|(name, _, _)| name != "data-dx-source" && name != "data-dx-component"),
        "VirtualDom must emit zero data-dx-* attributes when feature is disabled"
    );
}

#[cfg(feature = "source-locations")]
#[test]
fn nested_elements_emit_static_monotonic_sources_and_root_only_component() {
    let vnode = NestedSample().expect("NestedSample should render");
    let elements = collect_elements(&vnode);
    assert_eq!(elements.len(), 4);
    assert_eq!(
        elements.iter().map(|e| (e.tag, e.depth)).collect::<Vec<_>>(),
        vec![("div", 0), ("section", 1), ("span", 2), ("p", 1)]
    );

    let mut prev_line = 0u32;
    for el in &elements {
        let sources = el.static_attr_entries("data-dx-source");
        assert_eq!(
            sources.len(),
            1,
            "expected 1 static data-dx-source on <{}>",
            el.tag
        );
        let (raw_src, ns) = sources[0];
        assert_eq!(ns, None, "data-dx-source must have None namespace");

        let (file, line, col) = parse_source_location(raw_src);
        assert!(
            file.ends_with("source_locations.rs"),
            "unexpected source file: {file}"
        );
        assert!(
            line > prev_line,
            "expected strictly monotonic line numbers ({line} > {prev_line}) for <{}>",
            el.tag
        );
        assert!(col > 0, "expected 1-based column > 0 for <{}>", el.tag);
        prev_line = line;

        let components = el.all_attr_entries("data-dx-component");
        if el.depth == 0 {
            assert_eq!(components.len(), 1, "root must carry 1 data-dx-component");
            let (comp_val, comp_ns) = &components[0];
            assert_eq!(*comp_ns, None, "data-dx-component must have None namespace");
            assert!(
                comp_val.contains("NestedSample"),
                "expected NestedSample in data-dx-component, got: {comp_val}"
            );
        } else {
            assert!(
                components.is_empty(),
                "nested <{}> at depth {} must not duplicate data-dx-component",
                el.tag,
                el.depth
            );
        }
    }
}

#[cfg(feature = "source-locations")]
#[test]
fn sibling_roots_each_emit_component_and_distinct_sources() {
    let vnode = SiblingRootsSample().expect("SiblingRootsSample should render");
    let elements = collect_elements(&vnode);
    assert_eq!(
        elements.iter().map(|e| (e.tag, e.depth)).collect::<Vec<_>>(),
        vec![("header", 0), ("h1", 1), ("footer", 0), ("small", 1)]
    );

    let mut prev_line = 0u32;
    for el in &elements {
        let sources = el.static_attr_entries("data-dx-source");
        assert_eq!(sources.len(), 1);
        let (file, line, col) = parse_source_location(sources[0].0);
        assert!(file.ends_with("source_locations.rs"));
        assert!(line > prev_line);
        assert!(col > 0);
        prev_line = line;

        let components = el.all_attr_values("data-dx-component");
        if el.depth == 0 {
            assert_eq!(components.len(), 1);
            assert!(
                components[0].contains("SiblingRootsSample"),
                "expected SiblingRootsSample in {}, got {}",
                el.tag,
                components[0]
            );
        } else {
            assert!(components.is_empty());
        }
    }
}

#[cfg(feature = "source-locations")]
#[test]
fn explicit_user_dx_attributes_are_preserved_without_duplication() {
    let vnode = ExplicitOverridesSample().expect("ExplicitOverridesSample should render");
    let elements = collect_elements(&vnode);
    assert_eq!(elements.len(), 2);

    assert_eq!(
        elements[0].all_attr_values("data-dx-source"),
        vec!["custom.rs:1:1".to_string()]
    );
    assert_eq!(
        elements[0].all_attr_values("data-dx-component"),
        vec!["CustomComp".to_string()]
    );
    assert_eq!(
        elements[1].all_attr_values("data-dx-source"),
        vec!["child_custom.rs:2:3".to_string()]
    );
    assert!(elements[1].all_attr_values("data-dx-component").is_empty());

    let partial = PartialOverridesSample().expect("PartialOverridesSample should render");
    let partial_els = collect_elements(&partial);
    assert_eq!(partial_els.len(), 2);

    assert_eq!(
        partial_els[0].all_attr_values("data-dx-source"),
        vec!["only_source.rs:10:2".to_string()]
    );
    assert_eq!(partial_els[0].all_attr_values("data-dx-component").len(), 1);
    assert!(partial_els[0].all_attr_values("data-dx-component")[0].contains("PartialOverridesSample"));

    assert_eq!(partial_els[1].static_attr_entries("data-dx-source").len(), 1);
    let (file, _, _) =
        parse_source_location(partial_els[1].static_attr_entries("data-dx-source")[0].0);
    assert!(file.ends_with("source_locations.rs"));
    assert_eq!(
        partial_els[1].all_attr_values("data-dx-component"),
        vec!["OnlyCustomComp".to_string()]
    );
}

#[cfg(feature = "source-locations")]
#[test]
fn spread_attributes_compile_and_emit_source_locations_cleanly() {
    let vnode = SpreadAttrsSample().expect("SpreadAttrsSample should render");
    let elements = collect_elements(&vnode);
    assert_eq!(elements.len(), 2);

    let root = &elements[0];
    let child = &elements[1];
    assert_eq!(root.tag, "div");
    assert_eq!(child.tag, "span");

    assert_eq!(root.static_attr_entries("data-dx-source").len(), 1);
    assert_eq!(root.all_attr_values("data-dx-component").len(), 1);
    assert!(root.all_attr_values("data-dx-component")[0].contains("SpreadAttrsSample"));
    assert_eq!(root.all_attr_values("data-extra"), vec!["root".to_string()]);

    assert_eq!(child.static_attr_entries("data-dx-source").len(), 1);
    assert!(child.all_attr_values("data-dx-component").is_empty());
    assert_eq!(
        child.all_attr_values("data-extra"),
        vec!["child".to_string()]
    );

    let (_, root_line, _) = parse_source_location(root.static_attr_entries("data-dx-source")[0].0);
    let (_, child_line, _) = parse_source_location(child.static_attr_entries("data-dx-source")[0].0);
    assert!(child_line > root_line);
}

#[cfg(feature = "source-locations")]
#[test]
fn generic_component_and_vdom_render_emit_sources_and_components() {
    let vnode_u32 = GenericBox(GenericBoxProps {
        label: "numeric".to_string(),
        _phantom: PhantomData::<u32>,
    })
    .expect("GenericBox<u32> should render");

    let vnode_str = GenericBox(GenericBoxProps {
        label: "text".to_string(),
        _phantom: PhantomData::<String>,
    })
    .expect("GenericBox<String> should render");

    for vnode in [vnode_u32, vnode_str] {
        let elements = collect_elements(&vnode);
        assert_eq!(elements.len(), 2);

        let root = &elements[0];
        let child = &elements[1];
        assert_eq!(root.tag, "article");
        assert_eq!(child.tag, "span");

        let (root_file, root_line, root_col) =
            parse_source_location(root.static_attr_entries("data-dx-source")[0].0);
        let (child_file, child_line, child_col) =
            parse_source_location(child.static_attr_entries("data-dx-source")[0].0);
        assert!(root_file.ends_with("source_locations.rs"));
        assert!(child_file.ends_with("source_locations.rs"));
        assert!(root_col > 0 && child_col > 0);
        assert!(child_line > root_line);

        let root_comps = root.all_attr_values("data-dx-component");
        assert_eq!(root_comps.len(), 1);
        assert!(
            root_comps[0].contains("GenericBox"),
            "expected GenericBox in data-dx-component, got: {}",
            root_comps[0]
        );
        assert!(child.all_attr_values("data-dx-component").is_empty());
    }

    #[allow(non_snake_case)]
    fn GenericHost() -> Element {
        rsx! {
            GenericBox::<u32> {
                label: "mounted".to_string(),
                _phantom: PhantomData,
            }
            FragmentAndControlFlowSample { show_extra: true }
        }
    }

    let mut dom = VirtualDom::new(GenericHost);
    let mut mutations = RecordingMutations::default();
    dom.rebuild(&mut mutations);

    let emitted_sources: Vec<&str> = mutations
        .recorded_attrs
        .iter()
        .filter(|(name, ns, _)| name == "data-dx-source" && ns.is_none())
        .map(|(_, _, val)| val.as_str())
        .collect();
    let emitted_components: Vec<&str> = mutations
        .recorded_attrs
        .iter()
        .filter(|(name, ns, _)| name == "data-dx-component" && ns.is_none())
        .map(|(_, _, val)| val.as_str())
        .collect();

    assert!(
        emitted_sources.len() >= 7,
        "expected data-dx-source mutations across GenericBox + FragmentAndControlFlowSample, got: {emitted_sources:?}"
    );
    for src in &emitted_sources {
        let (file, line, col) = parse_source_location(src);
        assert!(file.ends_with("source_locations.rs"));
        assert!(line > 0 && col > 0);
    }

    assert!(
        emitted_components.iter().any(|c| c.contains("GenericBox")),
        "expected GenericBox in VirtualDom mutations, got: {emitted_components:?}"
    );
    assert!(
        emitted_components
            .iter()
            .any(|c| c.contains("FragmentAndControlFlowSample")),
        "expected FragmentAndControlFlowSample in VirtualDom mutations, got: {emitted_components:?}"
    );
}
