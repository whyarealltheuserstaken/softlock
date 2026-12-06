//! Shared plain-language copy for the installer's service transparency page
//! and the App's "About the background service" page.
//!
//! Both surfaces render from the same JSON source and fill the product and
//! service display names from [`crate::PRODUCT_DISPLAY_NAME`] and
//! [`crate::SERVICE_DISPLAY_NAME`].

use serde::Deserialize;

use crate::{PRODUCT_DISPLAY_NAME, SERVICE_DISPLAY_NAME};

const SOURCE_JSON: &str = include_str!("../../softlock-app/src/strings/service-transparency.json");

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServiceTransparencySection {
    pub id: String,
    pub heading: String,
    pub body: String,
    #[serde(default)]
    pub items: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ServiceTransparencyDoc {
    pub title: String,
    pub intro: String,
    pub fail_closed: String,
    pub sections: Vec<ServiceTransparencySection>,
}

fn fill_names(text: &str) -> String {
    text.replace("{productName}", PRODUCT_DISPLAY_NAME)
        .replace("{serviceDisplayName}", SERVICE_DISPLAY_NAME)
}

/// Returns the structured service-transparency document with the current
/// product and service display names filled in.
pub fn service_transparency_doc() -> ServiceTransparencyDoc {
    let raw: ServiceTransparencyDoc =
        serde_json::from_str(SOURCE_JSON).expect("embedded service-transparency.json is valid");
    ServiceTransparencyDoc {
        title: fill_names(&raw.title),
        intro: fill_names(&raw.intro),
        fail_closed: fill_names(&raw.fail_closed),
        sections: raw
            .sections
            .into_iter()
            .map(|section| ServiceTransparencySection {
                id: section.id,
                heading: fill_names(&section.heading),
                body: fill_names(&section.body),
                items: section.items.into_iter().map(|i| fill_names(&i)).collect(),
            })
            .collect(),
    }
}

/// Plain-text rendering of the service-transparency document.
pub fn service_transparency_plain_text() -> String {
    let doc = service_transparency_doc();
    let mut out = String::new();
    out.push_str(&doc.title);
    out.push_str("\n\n");
    out.push_str(&doc.intro);
    out.push_str("\n\n");
    out.push_str(&doc.fail_closed);
    for section in &doc.sections {
        out.push_str("\n\n");
        out.push_str(&section.heading);
        out.push('\n');
        out.push_str(&section.body);
        for item in &section.items {
            out.push_str("\n- ");
            out.push_str(item);
        }
    }
    out.push('\n');
    out
}

/// Deterministic RTF rendering for the WiX MSI installer's service
/// transparency page, built from the exact same JSON source as the App's
/// "About the background service" page.
pub fn service_transparency_rtf() -> String {
    let doc = service_transparency_doc();
    let mut out = String::from(
        "{\\rtf1\\ansi\\ansicpg1252\\deff0{\\fonttbl{\\f0\\fswiss Segoe UI;}}\n\\viewkind4\\uc1\\pard\\f0\\fs20\n",
    );
    out.push_str("{\\b\\fs24 ");
    out.push_str(&rtf_escape(&doc.title));
    out.push_str("}\\par\\par\n");
    out.push_str(&rtf_escape(&doc.intro));
    out.push_str("\\par\\par\n");
    out.push_str("{\\b ");
    out.push_str(&rtf_escape(&doc.fail_closed));
    out.push_str("}\\par\n");
    for section in &doc.sections {
        out.push_str("\\par\n{\\b\\fs22 ");
        out.push_str(&rtf_escape(&section.heading));
        out.push_str("}\\par\n");
        out.push_str(&rtf_escape(&section.body));
        out.push_str("\\par\n");
        for item in &section.items {
            out.push_str("- ");
            out.push_str(&rtf_escape(item));
            out.push_str("\\par\n");
        }
    }
    out.push_str("}\n");
    out
}

fn rtf_escape(text: &str) -> String {
    let mut out = String::with_capacity(text.len());
    for ch in text.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '{' => out.push_str("\\{"),
            '}' => out.push_str("\\}"),
            '\n' => out.push_str("\\par "),
            c if c.is_ascii() => out.push(c),
            c => {
                let code = c as u32;
                if code <= 0x7fff {
                    out.push_str(&format!("\\u{code}?"));
                } else {
                    out.push('?');
                }
            }
        }
    }
    out
}
