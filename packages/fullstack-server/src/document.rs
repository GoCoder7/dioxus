//! On the server, we collect any elements that should be rendered into the head in the first frame of SSR.
//! After the first frame, we have already sent down the head, so we can't modify it in place. The web client
//! will hydrate the head with the correct contents once it loads.

use std::cell::RefCell;

use dioxus_document::{
    Document, Eval, LinkProps, MetaProps, NoOpDocument, ScriptProps, StyleProps,
};
use dioxus_html::elements::prelude::*;
use dioxus_html::*;
use dioxus_ssr::Renderer;
use dioxus_vdom::Element;
use dioxus_vdom_macro::rsx;
use parking_lot::RwLock;
use std::sync::LazyLock;

static RENDERER: LazyLock<RwLock<Renderer>> = LazyLock::new(|| RwLock::new(Renderer::new()));

/// Reset the static renderer to a fresh state, clearing its cache.
pub(crate) fn reset_renderer() {
    RENDERER.write().clear();
}

enum HeadEntry {
    Element(Element),
    Keyed {
        key: String,
        tag: String,
        attributes: Vec<(String, String)>,
        contents: Option<String>,
    },
}

#[derive(Default)]
struct ServerDocumentInner {
    streaming: bool,
    title: Option<String>,
    meta: Vec<HeadEntry>,
    link: Vec<HeadEntry>,
    script: Vec<HeadEntry>,
}

fn write_escaped_html(to: &mut impl std::fmt::Write, value: &str) -> std::fmt::Result {
    for ch in value.chars() {
        match ch {
            '&' => to.write_str("&amp;")?,
            '"' => to.write_str("&quot;")?,
            '<' => to.write_str("&lt;")?,
            '>' => to.write_str("&gt;")?,
            _ => to.write_char(ch)?,
        }
    }
    Ok(())
}

fn render_keyed_head_entry(
    to: &mut impl std::fmt::Write,
    key: &str,
    tag: &str,
    attributes: &[(String, String)],
    contents: Option<&str>,
) -> std::fmt::Result {
    write!(to, "<{tag} {}=\"", dioxus_document::HEAD_KEY_ATTR)?;
    write_escaped_html(to, key)?;
    to.write_char('"')?;

    for (name, value) in attributes {
        if name == dioxus_document::HEAD_KEY_ATTR {
            continue;
        }
        write!(to, " {name}=\"")?;
        write_escaped_html(to, value)?;
        to.write_char('"')?;
    }

    if tag.eq_ignore_ascii_case("meta") || tag.eq_ignore_ascii_case("link") {
        to.write_char('>')
    } else {
        to.write_char('>')?;
        if let Some(contents) = contents {
            if tag.eq_ignore_ascii_case("style") || tag.eq_ignore_ascii_case("script") {
                to.write_str(contents)?;
            } else {
                write_escaped_html(to, contents)?;
            }
        }
        write!(to, "</{tag}>")
    }
}

/// A Document provider that collects all contents injected into the head for SSR rendering.
#[derive(Default)]
pub struct ServerDocument(RefCell<ServerDocumentInner>);

impl ServerDocument {
    pub(crate) fn title(&self) -> Option<String> {
        let myself = self.0.borrow();
        myself.title.as_ref().map(|title| {
            RENDERER
                .write()
                .render_element(rsx! { title { "{title}" } })
        })
    }

    pub(crate) fn render(&self, to: &mut impl std::fmt::Write) -> std::fmt::Result {
        let myself = self.0.borrow();
        let mut renderer = RENDERER.write();
        for entry in myself
            .meta
            .iter()
            .chain(myself.link.iter())
            .chain(myself.script.iter())
        {
            match entry {
                HeadEntry::Element(element) => {
                    renderer.render_element_to(to, rsx! { {element} })?;
                }
                HeadEntry::Keyed {
                    key,
                    tag,
                    attributes,
                    contents,
                } => {
                    render_keyed_head_entry(to, key, tag, attributes, contents.as_deref())?;
                }
            }
        }

        Ok(())
    }

    pub(crate) fn start_streaming(&self) {
        self.0.borrow_mut().streaming = true;
    }

    pub(crate) fn warn_if_streaming(&self) {
        if self.0.borrow().streaming {
            tracing::warn!(
                "Attempted to insert content into the head after the initial streaming frame. Inserting content into the head only works during the initial render of SSR outside before resolving any suspense boundaries."
            );
        }
    }

    /// Write the head element into the serialized context for hydration
    /// We write true if the head element was written to the DOM during server side rendering
    #[track_caller]
    pub(crate) fn serialize_for_hydration(&self) {
        // We only serialize the head elements if the web document feature is enabled
        #[cfg(feature = "document")]
        {
            dioxus_fullstack_core::head_element_hydration_entry()
                .insert(&!self.0.borrow().streaming, std::panic::Location::caller());
        }
    }
}

impl Document for ServerDocument {
    fn eval(&self, js: String) -> Eval {
        NoOpDocument.eval(js)
    }

    fn set_title(&self, title: String) {
        self.warn_if_streaming();
        self.0.borrow_mut().title = Some(title);
    }

    fn create_meta(&self, props: MetaProps) {
        self.0.borrow_mut().meta.push(HeadEntry::Element(rsx! {
            meta {
                name: props.name,
                charset: props.charset,
                http_equiv: props.http_equiv,
                content: props.content,
                property: props.property,
                "data": props.data,
                ..props.additional_attributes,
            }
        }));
    }

    fn create_script(&self, props: ScriptProps) {
        let children = props.script_contents().ok();
        self.0.borrow_mut().script.push(HeadEntry::Element(rsx! {
            script {
                src: props.src,
                defer: props.defer,
                crossorigin: props.crossorigin,
                fetchpriority: props.fetchpriority,
                integrity: props.integrity,
                nomodule: props.nomodule,
                nonce: props.nonce,
                referrerpolicy: props.referrerpolicy,
                r#type: props.r#type,
                ..props.additional_attributes,
                {children}
            }
        }));
    }

    fn create_style(&self, props: StyleProps) {
        let contents = props.style_contents().ok();
        self.0.borrow_mut().script.push(HeadEntry::Element(rsx! {
            style {
                media: props.media,
                nonce: props.nonce,
                title: props.title,
                ..props.additional_attributes,
                {contents}
            }
        }))
    }

    fn create_link(&self, props: LinkProps) {
        self.0.borrow_mut().link.push(HeadEntry::Element(rsx! {
            link {
                rel: props.rel,
                media: props.media,
                title: props.title,
                disabled: props.disabled,
                r#as: props.r#as,
                sizes: props.sizes,
                href: props.href,
                crossorigin: props.crossorigin,
                referrerpolicy: props.referrerpolicy,
                fetchpriority: props.fetchpriority,
                hreflang: props.hreflang,
                integrity: props.integrity,
                r#type: props.r#type,
                blocking: props.blocking,
                ..props.additional_attributes,
            }
        }))
    }

    fn upsert_head_element(
        &self,
        key: &str,
        tag: &str,
        attributes: &[(&str, String)],
        contents: Option<String>,
    ) {
        self.warn_if_streaming();
        let entry = HeadEntry::Keyed {
            key: key.to_string(),
            tag: tag.to_string(),
            attributes: attributes
                .iter()
                .map(|(k, v)| ((*k).to_string(), v.clone()))
                .collect(),
            contents,
        };

        let mut inner = self.0.borrow_mut();
        let bucket = match tag {
            "meta" => {
                inner
                    .link
                    .retain(|e| !matches!(e, HeadEntry::Keyed { key: k, .. } if k == key));
                inner
                    .script
                    .retain(|e| !matches!(e, HeadEntry::Keyed { key: k, .. } if k == key));
                &mut inner.meta
            }
            "link" => {
                inner
                    .meta
                    .retain(|e| !matches!(e, HeadEntry::Keyed { key: k, .. } if k == key));
                inner
                    .script
                    .retain(|e| !matches!(e, HeadEntry::Keyed { key: k, .. } if k == key));
                &mut inner.link
            }
            _ => {
                inner
                    .meta
                    .retain(|e| !matches!(e, HeadEntry::Keyed { key: k, .. } if k == key));
                inner
                    .link
                    .retain(|e| !matches!(e, HeadEntry::Keyed { key: k, .. } if k == key));
                &mut inner.script
            }
        };

        if let Some(existing) = bucket
            .iter_mut()
            .find(|e| matches!(e, HeadEntry::Keyed { key: k, .. } if k == key))
        {
            *existing = entry;
        } else {
            bucket.push(entry);
        }
    }

    fn remove_head_element(&self, key: &str) {
        let mut inner = self.0.borrow_mut();
        inner
            .meta
            .retain(|e| !matches!(e, HeadEntry::Keyed { key: k, .. } if k == key));
        inner
            .link
            .retain(|e| !matches!(e, HeadEntry::Keyed { key: k, .. } if k == key));
        inner
            .script
            .retain(|e| !matches!(e, HeadEntry::Keyed { key: k, .. } if k == key));
    }

    fn create_head_component(&self) -> bool {
        self.warn_if_streaming();
        self.serialize_for_hydration();
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn server_document_keyed_upsert_dedups_updates_and_removes() {
        let doc = ServerDocument::default();

        doc.upsert_head_element(
            "meta:name:description",
            "meta",
            &[
                ("name", "description".to_string()),
                ("content", "First \"desc\"".to_string()),
            ],
            None,
        );
        doc.upsert_head_element(
            "meta:name:description",
            "meta",
            &[
                ("name", "description".to_string()),
                ("content", "Updated & <desc>".to_string()),
            ],
            None,
        );
        doc.upsert_head_element(
            "link:rel:canonical",
            "link",
            &[
                ("rel", "canonical".to_string()),
                ("href", "https://example.com/a".to_string()),
            ],
            None,
        );
        doc.upsert_head_element(
            "style:id:theme",
            "style",
            &[("id", "theme".to_string())],
            Some("div > p { color: red; }".to_string()),
        );

        let mut html = String::new();
        doc.render(&mut html).unwrap();

        assert_eq!(
            html.matches("data-dioxus-head-key=\"meta:name:description\"")
                .count(),
            1
        );
        assert!(html.contains("content=\"Updated &amp; &lt;desc&gt;\""));
        assert!(!html.contains("First"));
        assert!(html.contains(
            "<link data-dioxus-head-key=\"link:rel:canonical\" rel=\"canonical\" href=\"https://example.com/a\">"
        ));
        assert!(html.contains(
            "<style data-dioxus-head-key=\"style:id:theme\" id=\"theme\">div > p { color: red; }</style>"
        ));

        doc.remove_head_element("meta:name:description");
        let mut after_remove = String::new();
        doc.render(&mut after_remove).unwrap();
        assert!(!after_remove.contains("meta:name:description"));
        assert!(after_remove.contains("link:rel:canonical"));
        assert!(after_remove.contains("style:id:theme"));
    }
}
