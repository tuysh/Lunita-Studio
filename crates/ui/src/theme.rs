//! Global theme definitions and typography shared by the shell and the page.
use gpui_kit::{
    App, AssetSource, Hsla, SharedString,
    assets::{Assets as KitAssets, icon_assets},
    component::{ActiveTheme, Theme, ThemeMode},
    px, rgb,
};
use lunita_application::{Preferences, Typeface};
use lunita_domain::Status;
use std::{borrow::Cow, time::Duration};

pub const UI: &str = "Inter";
pub const PROSE: &str = "Source Serif 4";
pub const MONO: &str = "DejaVu Sans Mono";

// The kit includes its own controls. Bundle only the extra glyphs used by
// Lunita, so the complete Lucide catalog stays out of our executable.
icon_assets!(
    StudioIcons,
    [
        TextAlignStart,
        TextAlignCenter,
        TextAlignEnd,
        ArchiveRestore,
        ArrowLeft,
        ArrowUpRight,
        Bold,
        BookOpenText,
        BookPlus,
        BookUp,
        ChartNoAxesColumn,
        Check,
        CheckCheck,
        ChevronsDownUp,
        ChevronsLeft,
        ChevronsRight,
        ChevronsUpDown,
        Clock,
        ClockPlus,
        Columns2,
        Compass,
        ContactRound,
        CornerDownLeft,
        DatabaseBackup,
        Ellipsis,
        Feather,
        FileCode,
        FileInput,
        FilePlus,
        Focus,
        FolderPlus,
        Hash,
        Highlighter,
        House,
        Image,
        Italic,
        Keyboard,
        LayoutGrid,
        LibraryBig,
        Link2,
        List,
        ListChevronsUpDown,
        ListIndentDecrease,
        ListIndentIncrease,
        ListTree,
        Map,
        Lock,
        LockOpen,
        MapPin,
        Maximize2,
        MessageCircle,
        MessageSquare,
        MessageSquarePlus,
        MessageSquareText,
        Minimize2,
        MoonStar,
        NotebookTabs,
        PanelsTopLeft,
        Pause,
        PenLine,
        PenTool,
        Pencil,
        Pilcrow,
        Play,
        Regex,
        RotateCcw,
        RotateCcwClock,
        Route,
        Save,
        Settings,
        ShieldCheck,
        Sparkles,
        SpellCheck,
        Square,
        SquarePen,
        StickyNote,
        Strikethrough,
        Table2,
        Tag,
        Target,
        TextAlignStart,
        Timer,
        Trash,
        Type,
        Underline,
        Unlink,
        UsersRound,
        Waypoints,
        WholeWord,
        X,
    ]
);

pub struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> gpui_kit::Result<Option<Cow<'static, [u8]>>> {
        match path {
            "lunita.svg" => Ok(Some(Cow::Borrowed(include_bytes!("../assets/lunita.svg")))),
            "marea.svg" => Ok(Some(Cow::Borrowed(include_bytes!("../assets/marea.svg")))),
            "nocturno-small.jpg" => Ok(Some(Cow::Borrowed(include_bytes!(concat!(
                env!("OUT_DIR"),
                "/nocturno-small.jpg"
            ))))),
            "nocturno.jpg" => Ok(Some(Cow::Borrowed(include_bytes!(
                "../assets/nocturno.jpg"
            )))),
            _ => match StudioIcons.load(path)? {
                Some(glyph) => Ok(Some(glyph)),
                None => KitAssets.load(path),
            },
        }
    }
    fn list(&self, path: &str) -> gpui_kit::Result<Vec<SharedString>> {
        let mut all = KitAssets.list(path)?;
        all.extend(StudioIcons.list(path)?);
        if path.is_empty() {
            all.extend([
                "lunita.svg".into(),
                "marea.svg".into(),
                "nocturno.jpg".into(),
                "nocturno-small.jpg".into(),
            ]);
        }
        Ok(all)
    }
}

pub fn load_fonts(cx: &mut App) {
    macro_rules! bundle {
        ($($path:literal),+) => {
            vec![$(Cow::Borrowed(include_bytes!(concat!("../assets/",$path)).as_slice())),+]
        }
    }
    if let Err(e) = cx.text_system().add_fonts(bundle![
        "inter/Inter-Regular.ttf",
        "inter/Inter-Medium.ttf",
        "inter/Inter-SemiBold.ttf",
        "inter/Inter-Bold.ttf",
        "source-serif/SourceSerif4-Regular.otf",
        "source-serif/SourceSerif4-Semibold.otf",
        "source-serif/SourceSerif4-Bold.otf",
        "source-serif/SourceSerif4-It.otf",
        "source-serif/SourceSerif4-BoldIt.otf"
    ]) {
        eprintln!("No se pudieron cargar las fuentes incluidas. {e}");
    }
}

pub fn family(face: Typeface) -> &'static str {
    match face {
        Typeface::Serif => PROSE,
        Typeface::Sans => UI,
        Typeface::Mono => MONO,
    }
}

pub fn apply(prefs: &Preferences, cx: &mut App) {
    let dark = prefs.dark;
    Theme::change(
        if dark {
            ThemeMode::Dark
        } else {
            ThemeMode::Light
        },
        None,
        cx,
    );
    let pair = |light, night| -> Hsla { rgb(if dark { night } else { light }).into() };
    Theme::update(cx, |t| {
        t.font_family = UI.into();
        t.font_size = px(16. * prefs.scale);
        t.radius = px(7. * prefs.scale);
        t.radius_lg = px(11. * prefs.scale);
        let c = &mut t.colors;
        c.background = pair(0xfdfbf8, 0x222124);
        c.foreground = pair(0x231f20, 0xf2ede7);
        c.overlay = pair(0x1e1939, 0x080712).opacity(if dark { 0.35 } else { 0.30 });
        c.sidebar = pair(0xf5f3f6, 0x1c1b20);
        c.sidebar_foreground = pair(0x302d34, 0xe2dfe8);
        c.sidebar_accent = pair(0xebe5f8, 0x413852);
        c.sidebar_accent_foreground = pair(0x53389f, 0xe2d7ff);
        c.primary = pair(0x6c4ac6, 0xc0a6ff);
        c.primary_foreground = pair(0xffffff, 0x21173a);
        c.primary_hover = pair(0x583aa8, 0xccbaff);
        c.primary_active = pair(0x4b3099, 0xa88def);
        c.button_primary = c.primary;
        c.button_primary_foreground = c.primary_foreground;
        c.button_primary_hover = c.primary_hover;
        c.button_primary_active = c.primary_active;
        c.danger = pair(0xad354b, 0xffaebb);
        c.danger_foreground = pair(0xffffff, 0x321822);
        c.button_danger = c.danger;
        c.button_danger_foreground = c.danger_foreground;
        c.button_danger_hover = pair(0x962a40, 0xffc4ce);
        c.button_danger_active = pair(0x812338, 0xf69aaa);
        c.caret = c.primary;
        c.ring = c.primary;
        c.switch = pair(0x888391, 0x767180);
        c.switch_thumb = c.primary_foreground;
        c.muted = pair(0xf3f0f2, 0x312f35);
        c.muted_foreground = pair(0x67636c, 0xbfbac5);
        c.secondary = c.muted;
        c.secondary_foreground = c.sidebar_foreground;
        c.secondary_hover = pair(0xedeaf0, 0x3b383f);
        c.secondary_active = c.sidebar_accent;
        c.accent = c.secondary_hover;
        c.accent_foreground = c.foreground;
        c.border = pair(0xe9e5e6, 0x3f3c44);
        c.input = pair(0xded9df, 0x504d56);
        c.sidebar_border = c.border;
        c.popover = pair(0xfffefd, 0x2c2a30);
        c.popover_foreground = c.foreground;
        c.list_active = c.sidebar_accent;
        c.list_hover = c.secondary_hover;
        c.selection = pair(0xada962, 0xc0a6ff).opacity(if dark { 0.32 } else { 0.28 });
        t.motion = Default::default();
        if prefs.reduced_motion {
            t.motion.spring_move = gpui_kit::base::Spring::new(Duration::ZERO);
            t.motion.duration_fast = Duration::ZERO;
            t.motion.duration_normal = Duration::ZERO;
            t.motion.duration_slow = Duration::ZERO;
        }
    });
}

pub fn status(status: Status, cx: &App) -> Hsla {
    let (day, night) = match status {
        Status::Idea => (0x858299, 0xb0acc6),
        Status::Draft => (0xc07e26, 0xf4bd71),
        Status::Review => (0x2e709f, 0x89cef6),
        Status::Finished => (0x34866a, 0x6cceab),
    };
    rgb(if cx.theme().is_dark() { night } else { day }).into()
}
/// Labels describe a subject, separate from workflow status or selection.
pub fn tag(cx: &App) -> Hsla {
    rgb(if cx.theme().is_dark() {
        0xc9d4df
    } else {
        0x4d6273
    })
    .into()
}

pub fn comment(cx: &App) -> Hsla {
    rgb(if cx.theme().is_dark() {
        0x81dacb
    } else {
        0x19736d
    })
    .into()
}

pub fn marker(cx: &App) -> Hsla {
    rgb(if cx.theme().is_dark() {
        0x68532d
    } else {
        0xffedac
    })
    .into()
}

/// Paired paper and ink colors for a passage and its key in the comparison.
pub fn revision(added: bool, cx: &App) -> (Hsla, Hsla) {
    let (paper, ink) = match (added, cx.theme().is_dark()) {
        (true, false) => (0xccefe5, 0x195c52),
        (false, false) => (0xfce3ca, 0x863d1b),
        (true, true) => (0x224e4d, 0xa2ecdb),
        (false, true) => (0x5a3a2a, 0xffd2ae),
    };
    (rgb(paper).into(), rgb(ink).into())
}
