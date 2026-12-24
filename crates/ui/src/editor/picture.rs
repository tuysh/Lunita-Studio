//! Decode only visible figures off the paint thread. Keep a bounded set of
//! screen-sized textures independent of the full-resolution publication data.
use gpui_kit::{
    App, Asset, Bounds, Global, Pixels, RenderImage, Window, component::ActiveTheme, fill,
};
use lunita_domain::{Illustration, PictureAlignment};
use std::{
    collections::VecDeque,
    hash::{Hash, Hasher},
    sync::Arc,
};

pub(super) const ALIGNMENTS: [(PictureAlignment, &str, &str); 3] = [
    (
        PictureAlignment::Left,
        "text-align-start",
        "Alinear a la izquierda",
    ),
    (
        PictureAlignment::Center,
        "text-align-center",
        "Centrar imagen",
    ),
    (
        PictureAlignment::Right,
        "text-align-end",
        "Alinear a la derecha",
    ),
];

#[derive(Clone)]
struct Preview {
    key: [u8; 32],
    source: Option<Illustration>,
}
impl Hash for Preview {
    fn hash<H: Hasher>(&self, state: &mut H) {
        self.key.hash(state);
    }
}
impl Asset for Preview {
    type Source = Self;
    type Output = Option<Arc<RenderImage>>;
    fn load(source: Self, _: &mut App) -> impl Future<Output = Self::Output> + Send + 'static {
        decode(source)
    }
}
async fn decode(source: Preview) -> Option<Arc<RenderImage>> {
    let picture = source.source?;
    let mut image = image::load_from_memory(picture.bytes()).ok()?;
    if image.width().max(image.height()) > 1440 {
        image = image.thumbnail(1440, 1440);
    }
    let mut pixels = image.into_rgba8();
    for p in pixels.pixels_mut() {
        p.0.swap(0, 2);
    }
    Some(Arc::new(RenderImage::new([image::Frame::new(pixels)])))
}

#[derive(Default)]
struct Recent {
    keys: VecDeque<[u8; 32]>,
    visible: usize,
}
impl Global for Recent {}

pub(super) fn paint(picture: &Illustration, bounds: Bounds<Pixels>, w: &mut Window, cx: &mut App) {
    let key = *picture.key();
    let cache = cx.default_global::<Recent>();
    let first = cache.visible == 0;
    let previous = cache.keys.len() - cache.visible;
    let found = cache.keys.iter().position(|k| *k == key);
    if let Some(i) = found {
        cache.keys.remove(i);
    }
    cache.keys.push_back(key);
    if found.is_none_or(|i| i < previous) {
        cache.visible += 1;
    }
    // A screenful of tiny pictures can exceed the usual cache size. Evict
    // only after every pane has painted, or redraws would cancel each other.
    if first {
        cx.defer(|cx| {
            let cache = cx.default_global::<Recent>();
            let drop_count = cache.keys.len().saturating_sub(cache.visible.max(12));
            cache.visible = 0;
            let expired: Vec<_> = cache.keys.drain(..drop_count).collect();
            for key in expired {
                let old = Preview { key, source: None };
                if let Some(Some(data)) = cx.fetch_asset::<Preview>(&old) {
                    cx.drop_image(data, None);
                }
                cx.remove_asset::<Preview>(&old);
            }
        });
    }
    let source = Preview {
        key,
        source: Some(picture.clone()),
    };
    if let Some(Some(data)) = w.use_asset::<Preview>(&source, cx) {
        let _ = w.paint_image(bounds, bounds, Default::default(), data, 0, false);
    } else {
        w.paint_quad(fill(bounds, cx.theme().muted));
    }
}
