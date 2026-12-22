//! Desktop notifications: a plain look, and a click that brings the window back.
//!
//! The engine shows the notifications and tells the page about clicks, so WhatsApp Web
//! opens the right chat. But it does not raise a window that is hidden in the tray.
//! This listener learns the ids of our own notifications from the server's replies,
//! which hold a number and no text, and waits for a click on one of them.
use crate::{
    browser::{Cmd, post},
    util,
};
use std::{
    collections::{HashMap, VecDeque},
    ffi::{CStr, c_char, c_int, c_void},
    mem, ptr, slice, thread,
};
use zbus::{
    blocking::{Connection, MessageIterator},
    message::Type,
    zvariant::{
        NATIVE_ENDIAN, OwnedValue,
        serialized::{Context, Data},
    },
};

const SERVER: &str = "org.freedesktop.Notifications";
const REMEMBER: usize = 256;
const SHOW_MS: i32 = 3000;

pub fn start() {
    thread::spawn(|| {
        if let Err(e) = listen() {
            eprintln!("whatsapp: clicking a notification will not raise the window: {e}");
        }
    });
}

fn listen() -> zbus::Result<()> {
    let bus = Connection::session()?;
    let messages = MessageIterator::from(&bus);
    for rule in [
        // Replies are addressed to the engine's connection, hence eavesdrop. dbus-broker
        // ignores it; the click then still opens the chat but the window stays hidden.
        format!("type='method_return',sender='{SERVER}',eavesdrop='true'"),
        format!("type='signal',sender='{SERVER}',interface='{SERVER}',member='ActionInvoked'"),
    ] {
        dbus_call(&bus, "AddMatch", &rule)?;
    }

    let mut ours = VecDeque::new();
    let mut is_ours = HashMap::new();
    for msg in messages {
        let msg = msg?;
        let header = msg.header();
        match msg.message_type() {
            Type::MethodReturn => {
                let (Some(dest), Ok(id)) = (header.destination(), msg.body().deserialize::<u32>()) else {
                    continue;
                };
                let dest = dest.to_string();
                if bus.unique_name().is_some_and(|n| n.as_str() == dest) {
                    continue; // reply to one of our own calls below
                }
                if *is_ours
                    .entry(dest)
                    .or_insert_with_key(|d| owner_pid(&bus, d) == Some(std::process::id()))
                {
                    ours.push_back(id);
                    if ours.len() > REMEMBER {
                        ours.pop_front();
                    }
                }
            }
            Type::Signal if header.member().is_some_and(|m| m == "ActionInvoked") => {
                if let Ok((id, action)) = msg.body().deserialize::<(u32, String)>()
                    && action == "default"
                    && ours.contains(&id)
                {
                    post(Cmd::Show);
                }
            }
            _ => {}
        }
    }
    Ok(())
}

fn dbus_call(bus: &Connection, method: &str, arg: &str) -> zbus::Result<zbus::Message> {
    let dbus = "org.freedesktop.DBus";
    bus.call_method(Some(dbus), "/org/freedesktop/DBus", Some(dbus), method, &arg)
}

fn owner_pid(bus: &Connection, name: &str) -> Option<u32> {
    dbus_call(bus, "GetConnectionUnixProcessID", name)
        .ok()?
        .body()
        .deserialize()
        .ok()
}

// ---------------------------------------------------------------- plain look
//
// The engine labels every notification with its own name and logo, the site address
// and a "Settings" button. It sends them through libdbus, so this program exports the
// libdbus send function, rewrites those fields and passes everything on. The web page
// is not involved.

type Send = unsafe extern "C" fn(*mut c_void, *mut c_void, *mut *mut c_void, c_int) -> u32;
type Notification = (
    String,
    u32,
    String,
    String,
    String,
    Vec<String>,
    HashMap<String, OwnedValue>,
    i32,
);

unsafe extern "C" {
    fn dlsym(handle: *mut c_void, name: *const c_char) -> *mut c_void;
}

/// The next definition of a libdbus function after this program's own.
fn libdbus(name: &CStr) -> *mut c_void {
    const RTLD_NEXT: *mut c_void = -1isize as *mut c_void;
    // SAFETY: plain symbol lookup with a valid C string.
    let f = unsafe { dlsym(RTLD_NEXT, name.as_ptr()) };
    assert!(!f.is_null(), "libdbus has no {name:?}");
    f
}

/// # Safety
/// Called by the engine in place of libdbus, with libdbus's own contract.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn dbus_connection_send_with_reply(
    connection: *mut c_void,
    message: *mut c_void,
    pending: *mut *mut c_void,
    timeout: c_int,
) -> u32 {
    // SAFETY: signatures match libdbus; `message` is valid for the whole call and
    // the replacement is released after libdbus has taken its own reference.
    unsafe {
        let send: Send = mem::transmute(libdbus(c"dbus_connection_send_with_reply"));
        let unref: unsafe extern "C" fn(*mut c_void) = mem::transmute(libdbus(c"dbus_message_unref"));
        match rewrite(message) {
            Some(plain) => {
                let sent = send(connection, plain, pending, timeout);
                unref(plain);
                sent
            }
            None => send(connection, message, pending, timeout),
        }
    }
}

/// A plain copy of a `Notify` call, or `None` to send the original unchanged.
///
/// # Safety
/// `message` must be a valid libdbus message.
unsafe fn rewrite(message: *mut c_void) -> Option<*mut c_void> {
    // SAFETY: signatures match libdbus. Buffers and messages are freed where they are made.
    unsafe {
        let is_call: unsafe extern "C" fn(*mut c_void, *const c_char, *const c_char) -> u32 =
            mem::transmute(libdbus(c"dbus_message_is_method_call"));
        if is_call(
            message,
            c"org.freedesktop.Notifications".as_ptr(),
            c"Notify".as_ptr(),
        ) == 0
        {
            return None;
        }
        let copy: unsafe extern "C" fn(*mut c_void) -> *mut c_void =
            mem::transmute(libdbus(c"dbus_message_copy"));
        let unref: unsafe extern "C" fn(*mut c_void) = mem::transmute(libdbus(c"dbus_message_unref"));
        let set_serial: unsafe extern "C" fn(*mut c_void, u32) =
            mem::transmute(libdbus(c"dbus_message_set_serial"));
        let marshal: unsafe extern "C" fn(*mut c_void, *mut *mut u8, *mut c_int) -> u32 =
            mem::transmute(libdbus(c"dbus_message_marshal"));
        let demarshal: unsafe extern "C" fn(*const u8, c_int, *mut c_void) -> *mut c_void =
            mem::transmute(libdbus(c"dbus_message_demarshal"));
        let free: unsafe extern "C" fn(*mut c_void) = mem::transmute(libdbus(c"dbus_free"));

        // An unsent message has serial 0, which is invalid on the wire: number a copy.
        let numbered = copy(message);
        if numbered.is_null() {
            return None;
        }
        set_serial(numbered, 1);
        let (mut buf, mut len) = (ptr::null_mut(), 0);
        let ok = marshal(numbered, &mut buf, &mut len);
        unref(numbered);
        if ok == 0 {
            return None;
        }
        let bytes = slice::from_raw_parts(buf, len as usize).to_vec();
        free(buf.cast());

        let context = Context::new_dbus(NATIVE_ENDIAN, 0);
        let original = zbus::Message::from_bytes(Data::new(bytes, context)).ok()?;
        let plain = plain(original.body().deserialize().ok()?);
        let new = zbus::Message::method_call("/org/freedesktop/Notifications", "Notify")
            .and_then(|b| b.destination(SERVER))
            .and_then(|b| b.interface(SERVER))
            .and_then(|b| b.build(&plain))
            .ok()?;
        let parsed = demarshal(new.data().as_ptr(), new.data().len() as c_int, ptr::null_mut());
        if parsed.is_null() {
            return None;
        }
        // Copying resets the serial, so the connection assigns the real one.
        let out = copy(parsed);
        unref(parsed);
        (!out.is_null()).then_some(out)
    }
}

fn plain((_, replaces, _, title, body, _, hints, timeout): Notification) -> Notification {
    let actions = vec!["default".into(), "Open".into()];
    let body = strip_address(&body).to_string();
    // 0 means "until dismissed", which pages ask for on things like incoming calls.
    let timeout = if timeout == 0 { 0 } else { SHOW_MS };
    (
        "WhatsApp".into(),
        replaces,
        crate::config::APP_ID.into(),
        title,
        body,
        actions,
        hints,
        timeout,
    )
}

/// The engine puts the site address, as text or as a link, on the first line.
fn strip_address(body: &str) -> &str {
    let home = util::home_url();
    let host = home.split('/').nth(2).unwrap_or_default();
    let (first, rest) = body.split_once('\n').unwrap_or((body, ""));
    let text = first
        .split_once('>')
        .map_or(first, |(_, t)| t.trim_end_matches("</a>"));
    if text == host {
        rest.trim_start_matches('\n')
    } else {
        body
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn duration_is_short_unless_sticky() {
        let with = |t| {
            (
                String::new(),
                0,
                String::new(),
                String::new(),
                String::new(),
                vec![],
                HashMap::new(),
                t,
            )
        };
        assert_eq!(plain(with(-1)).7, SHOW_MS);
        assert_eq!(plain(with(25_000)).7, SHOW_MS);
        assert_eq!(plain(with(0)).7, 0);
    }

    #[test]
    fn address_line_is_removed() {
        let link = "<a href=\"https://web.whatsapp.com/\">web.whatsapp.com</a>\n\nHi\nthere";
        assert_eq!(strip_address(link), "Hi\nthere");
        assert_eq!(strip_address("web.whatsapp.com\n\nHi"), "Hi");
        assert_eq!(
            strip_address("see web.whatsapp.com\nok"),
            "see web.whatsapp.com\nok"
        );
        assert_eq!(strip_address("Hi"), "Hi");
    }
}
