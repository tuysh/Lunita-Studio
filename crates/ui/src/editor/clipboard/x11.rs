//! Read external text on the first request. GPUI abandons an INCR transfer
//! after a 10 ms pause between blocks. A single-transfer owner such as xclip
//! can still be waiting for the original requestor when a retry arrives.
use gpui_kit::{App, Global};
use rustix::event::{PollFd, PollFlags, poll};
use std::time::{Duration, Instant};
use x11rb::{
    connection::Connection,
    protocol::{Event, xproto::*},
    rust_connection::RustConnection,
};

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

x11rb::atom_manager! {
    Atoms: Cookies {
        CLIPBOARD,
        UTF8_STRING,
        UTF8_MIME: b"text/plain;charset=utf-8",
        UTF8_MIME_UPPER: b"text/plain;charset=UTF-8",
        TEXT_MIME: b"text/plain",
        TEXT,
        STRING,
        INCR,
    }
}

// GPUI owns the private formatting metadata. Remember only its window ID,
// never another copy of the manuscript or a long-lived X11 connection.
// GPUI checks ownership again before returning its cached item.
struct LocalOwner(Window);
impl Global for LocalOwner {}

pub(super) fn remember_owner(cx: &mut App) {
    fn current() -> Result<Window> {
        let (conn, _) = RustConnection::connect(None)?;
        let atom = conn.intern_atom(false, b"CLIPBOARD")?.reply()?.atom;
        Ok(conn.get_selection_owner(atom)?.reply()?.owner)
    }
    cx.set_global(LocalOwner(current().unwrap_or(x11rb::NONE)));
}

/// None delegates local copies to GPUI. Once the owner
/// starts sending text, finish this transfer or fail without inserting a prefix.
pub(super) fn read_external(cx: &App) -> Result<Option<String>> {
    let end = Instant::now() + Duration::from_secs(4);
    let (conn, screen) = RustConnection::connect(None)?;
    let atoms = Atoms::new(&conn)?.reply()?;
    let owner = conn.get_selection_owner(atoms.CLIPBOARD)?.reply()?.owner;
    if owner == x11rb::NONE
        || cx
            .try_global::<LocalOwner>()
            .is_some_and(|id| id.0 == owner)
    {
        return Ok(None);
    }
    let window = conn.generate_id()?;
    let root = &conn.setup().roots[screen];
    conn.create_window(
        x11rb::COPY_DEPTH_FROM_PARENT,
        window,
        root.root,
        0,
        0,
        1,
        1,
        0,
        WindowClass::INPUT_OUTPUT,
        root.root_visual,
        &CreateWindowAux::new().event_mask(EventMask::PROPERTY_CHANGE),
    )?
    .check()?;
    for target in atoms.text_formats() {
        conn.convert_selection(window, atoms.CLIPBOARD, target, target, x11rb::CURRENT_TIME)?;
        conn.flush()?;
        if let Some(text) = receive(&conn, &atoms, window, target, end)? {
            return Ok(Some(text));
        }
        if conn.get_selection_owner(atoms.CLIPBOARD)?.reply()?.owner != owner {
            return Err("clipboard owner changed".into());
        }
    }
    Err("no compatible clipboard text".into())
}

impl Atoms {
    fn text_formats(&self) -> [Atom; 6] {
        [
            self.UTF8_STRING,
            self.UTF8_MIME,
            self.UTF8_MIME_UPPER,
            self.TEXT_MIME,
            self.TEXT,
            self.STRING,
        ]
    }
}

// Some owners reply with their actual text type rather than the requested
// one. X11 STRING is Latin-1. Validate UTF-8 only after joining the blocks,
// since a character can straddle a block boundary.
fn decode(bytes: Vec<u8>, latin1: bool) -> Result<String> {
    if latin1 && !bytes.is_ascii() {
        Ok(bytes.into_iter().map(char::from).collect())
    } else {
        Ok(String::from_utf8(bytes)?)
    }
}

fn receive(
    conn: &RustConnection,
    atoms: &Atoms,
    window: Window,
    target: Atom,
    end: Instant,
) -> Result<Option<String>> {
    let mut stream = None;
    let mut data_type = None;
    let mut text = Vec::new();
    // SQLite's maximum text length. Never allocate based on an owner's hint.
    const LIMIT: usize = 1_000_000_000;
    // Bound an unresponsive owner as well as the whole transfer. Renew the
    // shorter deadline only after actual progress, never on unrelated events.
    let deadline = || end.min(Instant::now() + Duration::from_millis(750));
    let mut until = deadline();
    while let Some(left) = until.checked_duration_since(Instant::now()) {
        let Some(event) = conn.poll_for_event()? else {
            let mut fds = [PollFd::new(conn.stream(), PollFlags::IN)];
            if poll(&mut fds, Some(&left.try_into()?))? == 0 {
                break;
            }
            continue;
        };
        match event {
            Event::SelectionNotify(e)
                if stream.is_none()
                    && e.requestor == window
                    && e.selection == atoms.CLIPBOARD
                    && e.target == target =>
            {
                if e.property != target {
                    return Ok(None);
                }
            }
            Event::PropertyNotify(e)
                if stream.is_some()
                    && e.window == window
                    && e.atom == target
                    && e.state == Property::NEW_VALUE => {}
            _ => continue,
        }
        // Deleting the property acknowledges the block. Only an empty
        // terminal block commits an incremental transfer to the editor.
        let part = conn
            .get_property(
                true,
                window,
                target,
                AtomEnum::ANY,
                0,
                (LIMIT - text.len()).div_ceil(4) as u32,
            )?
            .reply()?;
        if part.bytes_after != 0 || part.value.len() > LIMIT - text.len() {
            return Err("clipboard too large".into());
        }
        until = deadline();
        if stream.is_none() && part.type_ == atoms.INCR {
            stream = Some(part.value32().and_then(|mut it| it.next()).unwrap_or(0) as usize);
            continue;
        }
        if part.format != 8
            || !atoms.text_formats().contains(&part.type_)
            || *data_type.get_or_insert(part.type_) != part.type_
        {
            return Err("unexpected clipboard format".into());
        }
        let latin1 = part.type_ == atoms.STRING;
        let Some(minimum) = stream else {
            return decode(part.value, latin1).map(Some);
        };
        if part.value.is_empty() {
            if text.len() < minimum {
                return Err("incomplete clipboard transfer".into());
            }
            return decode(text, latin1).map(Some);
        }
        text.try_reserve(part.value.len())?;
        text.extend_from_slice(&part.value);
    }
    Err("clipboard timeout".into())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn decode_by_returned_type_and_reject_incomplete_utf8() {
        assert_eq!(decode(b"Adi\xf3s".to_vec(), true).unwrap(), "Adiós");
        assert_eq!(
            decode("Luna 🌒".as_bytes().to_vec(), false).unwrap(),
            "Luna 🌒"
        );
        assert!(decode(vec![b'a', 0xc3], false).is_err());
        assert!(decode(vec![0xff], false).is_err());
    }
}
