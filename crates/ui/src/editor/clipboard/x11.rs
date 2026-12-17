//! A slow X11 owner can pause for more than the 10 ms GPUI allows between
//! INCR blocks. Only retry an unsuccessful paste, in a private request window.
//! No clipboard listeners, extra connection or text cache while writing.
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
        INCR,
    }
}

/// Keep following keystrokes in order with Ctrl+V. Bound the entire retry,
/// even if the other application stops responding halfway through.
pub(super) fn retry() -> Result<Option<String>> {
    let end = Instant::now() + Duration::from_millis(750);
    let (conn, screen) = RustConnection::connect(None)?;
    let atoms = Atoms::new(&conn)?.reply()?;
    let owner = conn.get_selection_owner(atoms.CLIPBOARD)?.reply()?.owner;
    if owner == x11rb::NONE {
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
    for target in [atoms.UTF8_STRING, atoms.UTF8_MIME, atoms.UTF8_MIME_UPPER] {
        conn.convert_selection(window, atoms.CLIPBOARD, target, target, x11rb::CURRENT_TIME)?;
        conn.flush()?;
        if let Some(text) = receive(&conn, &atoms, window, target, end)? {
            return Ok(Some(text));
        }
        if conn.get_selection_owner(atoms.CLIPBOARD)?.reply()?.owner != owner {
            break;
        }
    }
    Ok(None)
}

fn receive(
    conn: &RustConnection,
    atoms: &Atoms,
    window: Window,
    target: Atom,
    end: Instant,
) -> Result<Option<String>> {
    let mut stream = None;
    let mut text = Vec::new();
    // SQLite's maximum text length. Never allocate based on an owner's hint.
    const LIMIT: usize = 1_000_000_000;
    while let Some(left) = end.checked_duration_since(Instant::now()) {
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
        if stream.is_none() && part.type_ == atoms.INCR {
            stream = Some(part.value32().and_then(|mut it| it.next()).unwrap_or(0) as usize);
            continue;
        }
        if part.type_ != target || part.format != 8 {
            return Err("expected UTF-8 clipboard content".into());
        }
        let Some(minimum) = stream else {
            return Ok(Some(String::from_utf8(part.value)?));
        };
        if part.value.is_empty() {
            if text.len() < minimum {
                return Err("incomplete clipboard transfer".into());
            }
            return Ok(Some(String::from_utf8(text)?));
        }
        text.try_reserve(part.value.len())?;
        text.extend_from_slice(&part.value);
    }
    Err("clipboard timeout".into())
}
