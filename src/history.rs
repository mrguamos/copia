use std::path::Path;
use std::sync::Arc;

use gpui_kit::{Image, ImageFormat};

use crate::store::{now_ms, Content, Item};
use crate::ui::Kind;

pub struct Entry {
    pub item: Item,
    pub kind: Kind,
    pub title: String,
    pub thumb: Option<Arc<Image>>,
    haystack: String,
}

impl AsRef<Item> for Entry {
    fn as_ref(&self) -> &Item {
        &self.item
    }
}

impl AsMut<Item> for Entry {
    fn as_mut(&mut self) -> &mut Item {
        &mut self.item
    }
}

fn file_name(path: &str) -> String {
    Path::new(path)
        .file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_else(|| path.to_string())
}

fn one_line(text: &str) -> String {
    let mut out = String::new();
    for word in text.split_whitespace() {
        if out.len() > 240 {
            out.push('…');
            break;
        }
        if !out.is_empty() {
            out.push(' ');
        }
        out.push_str(word);
    }
    out
}

impl Entry {
    pub fn new(item: Item) -> Self {
        let (kind, title, haystack, thumb) = match &item.content {
            Content::Text(s) => (Kind::Text, one_line(s), s.to_lowercase(), None),
            Content::Link(s) => (Kind::Link, s.clone(), s.to_lowercase(), None),
            Content::Image { thumb, width, height, .. } => (
                Kind::Image,
                format!("Image  {width} × {height}"),
                "image".to_string(),
                Some(Arc::new(Image::from_bytes(ImageFormat::Png, thumb.clone()))),
            ),
            Content::Files(paths) => {
                let first = paths.first().map(|p| file_name(p)).unwrap_or_default();
                let title = match paths.len() {
                    1 => first,
                    n => format!("{first} and {} more", n - 1),
                };
                (Kind::Files, title, paths.join("\n").to_lowercase(), None)
            }
        };
        let haystack = match &item.source {
            Some(source) => format!("{haystack}\n{}", source.to_lowercase()),
            None => haystack,
        };
        Entry { item, kind, title, thumb, haystack }
    }

    pub fn matches(&self, query: &str) -> bool {
        query.split_whitespace().all(|word| self.haystack.contains(&word.to_lowercase()))
    }

    pub fn detail(&self) -> String {
        let age = age(now_ms().saturating_sub(self.item.created_ms));
        match &self.item.source {
            Some(source) => format!("{source}  ·  {age}"),
            None => age,
        }
    }
}

fn age(ms: u64) -> String {
    let secs = ms / 1000;
    match secs {
        0..=59 => "just now".to_string(),
        60..=3599 => format!("{} min ago", secs / 60),
        3600..=86_399 => format!("{} h ago", secs / 3600),
        _ => format!("{} d ago", secs / 86_400),
    }
}
