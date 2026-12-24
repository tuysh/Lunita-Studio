//! The OS always gets plain text. GPUI can also return our private style
//! metadata if the clipboard still belongs to this process.
#[cfg(target_os = "linux")]
mod x11;
use gpui_kit::{App, ClipboardEntry, ClipboardItem};
use lunita_application::normalize_newlines;
use lunita_domain::{Document, Span, Style};
use std::ops::Range;

const FORMAT: &str = "lunita/styles/1";
type Marks = Vec<(usize, usize, u8)>;

pub(super) fn copy(doc: &Document, range: Range<usize>) -> ClipboardItem {
    let text = doc.slice(range.clone());
    let runs = doc.spans();
    let index = runs.partition_point(|span| span.range().end <= range.start);
    let marks = runs[index..]
        .iter()
        .take_while(|s| s.range().start < range.end)
        .map(|s| {
            (
                s.range().start.saturating_sub(range.start),
                s.range().end.min(range.end) - range.start,
                s.style().bits(),
            )
        })
        .collect::<Marks>();
    if marks.is_empty() {
        ClipboardItem::new_string(text)
    } else {
        ClipboardItem::new_string_with_json_metadata(text, (FORMAT, marks))
    }
}

// Never serialize the image into desktop clipboard metadata. A private
// token is available only while GPUI still owns this clipboard item.
#[derive(Default)]
struct IllustratedClip {
    generation: u64,
    fragment: Option<Document>,
}
impl gpui_kit::Global for IllustratedClip {}

pub(super) fn illustrated(cx: &App, item: &ClipboardItem) -> Option<Document> {
    let key = item.metadata()?;
    let clip = cx.try_global::<IllustratedClip>()?;
    if *key != format!("lunita/illustration/{}", clip.generation) {
        return None;
    }
    clip.fragment.clone()
}

pub(super) fn write(cx: &mut App, doc: &Document, range: Range<usize>) {
    let clip = cx.default_global::<IllustratedClip>();
    clip.generation += 1;
    clip.fragment = None;
    let item = if doc.pictures().range(range.clone()).next().is_none() {
        copy(doc, range)
    } else {
        let start = range.start;
        let spans = doc
            .runs(range.clone())
            .into_iter()
            .map(|run| {
                let r = run.range();
                Span::new(r.start - start..r.end - start, run.style())
            })
            .collect();
        let text = doc.slice(range.clone());
        let mut fragment = Document::from_parts(&text, spans).expect("clipped runs");
        for (&pos, image) in doc.pictures().range(range) {
            fragment
                .attach(pos - start, image.clone())
                .expect("copied object");
        }
        clip.fragment = Some(fragment);
        ClipboardItem::new_string_with_metadata(
            text.replace(lunita_domain::OBJECT, "[Imagen]"),
            format!("lunita/illustration/{}", clip.generation),
        )
    };
    cx.write_to_clipboard(item);
    #[cfg(target_os = "linux")]
    if cx.compositor_name() == "X11" {
        x11::remember_owner(cx);
    }
}

pub(super) fn read(cx: &App) -> Option<ClipboardItem> {
    #[cfg(target_os = "linux")]
    if cx.compositor_name() == "X11" {
        match x11::read_external(cx) {
            Ok(Some(text)) => return Some(ClipboardItem::new_string(text)),
            // No replay after a partial transfer. Keep the selection intact.
            Err(_) => return None,
            Ok(None) => {}
        }
    }
    cx.read_from_clipboard()
}

pub(super) fn paste(mut item: ClipboardItem, plain: bool) -> Option<(String, Option<Vec<Span>>)> {
    let styled = !plain && item.metadata().is_some();
    if matches!(item.entries(), [ClipboardEntry::String(_)])
        && let ClipboardEntry::String(entry) = item.entries.pop()?
    {
        if entry.text().is_empty() {
            return None;
        }
        let marks = if !styled || entry.text().contains('\r') {
            None
        } else {
            entry
                .metadata_json::<(String, Marks)>()
                .filter(|(format, _)| format == FORMAT)
                .and_then(|(_, marks)| {
                    marks
                        .into_iter()
                        .map(|(start, end, bits)| {
                            Some(Span::new(start..end, Style::from_bits(bits).ok()?))
                        })
                        .collect::<Option<Vec<_>>>()
                })
        };
        return Some((normalize_newlines(entry.into_text()), marks));
    }
    item.text().map(|s| (normalize_newlines(s), None))
}

#[cfg(test)]
mod tests {
    use super::*;
    use lunita_domain::Mark;

    #[test]
    fn owned_text_is_reused_when_pasting() {
        let text = "Horizonte 🌌\r\n".repeat(100_000);
        let ptr = text.as_ptr();
        let (plain, marks) = paste(ClipboardItem::new_string(text), false).unwrap();
        assert_eq!(plain.as_ptr(), ptr);
        assert!(plain.ends_with("🌌\n"));
        assert!(marks.is_none());
    }

    #[test]
    fn clipped_styles_are_relative_and_plain_paste_discards_them() {
        let mut doc = Document::from("La noche cae");
        doc.format(0..7, Mark::Italic, true);
        doc.format(9..12, Mark::Bold, true);
        let clip = copy(&doc, 3..10);
        assert_eq!(clip.text().unwrap(), "noche c");
        assert!(paste(clip.clone(), true).unwrap().1.is_none());
        let marks = paste(clip, false).unwrap().1.unwrap();
        assert_eq!(marks[0].range(), 0..4);
        assert_eq!(marks[1].range(), 6..7);
    }
}
