//! One seat. Never retain surrounding text or send it to a remote.
use super::*;
use serde_json::{Value, json};
use wayland_protocols::wp::text_input::zv3::server::{
    zwp_text_input_manager_v3::{self as manager, ZwpTextInputManagerV3 as Manager},
    zwp_text_input_v3::{self as ti, ZwpTextInputV3 as Input},
};
use wayland_server::{DataInit, Dispatch, DisplayHandle, GlobalDispatch, New};
#[derive(Default)]
pub struct Fields {
    surface: Option<WlSurface>,
    objects: Vec<Field>,
    epoch: u64,
    sdk: Value,
}
struct Field {
    input: Input,
    serial: u32,
    active: bool,
    pending: Option<bool>,
    kind: &'static str,
    next: Option<&'static str>,
}
fn owns(i: &Input, s: &WlSurface) -> bool {
    i.id().same_client_as(&s.id())
}
impl GlobalDispatch<Manager, ()> for App {
    fn bind(
        _: &mut Self,
        _: &DisplayHandle,
        _: &Client,
        id: New<Manager>,
        _: &(),
        init: &mut DataInit<'_, Self>,
    ) {
        init.init(id, ());
    }
}
impl Dispatch<Manager, ()> for App {
    fn request(
        s: &mut Self,
        _: &Client,
        _: &Manager,
        q: manager::Request,
        _: &(),
        _: &DisplayHandle,
        init: &mut DataInit<'_, Self>,
    ) {
        if let manager::Request::GetTextInput { id, .. } = q {
            let i = init.init(id, ());
            if let Some(w) = s.fields.surface.as_ref().filter(|w| owns(&i, w)) {
                i.enter(w)
            }
            s.fields.objects.push(Field {
                input: i,
                serial: 0,
                active: false,
                pending: None,
                kind: "text",
                next: None,
            });
        }
    }
}
impl Dispatch<Input, ()> for App {
    fn request(
        s: &mut Self,
        _: &Client,
        i: &Input,
        q: ti::Request,
        _: &(),
        _: &DisplayHandle,
        _: &mut DataInit<'_, Self>,
    ) {
        let f = &mut s.fields;
        let Some(obj) = f.objects.iter_mut().find(|o| o.input == *i) else {
            return;
        };
        if matches!(q, ti::Request::Commit) {
            obj.serial = obj.serial.wrapping_add(1)
        }
        if !f.surface.as_ref().is_some_and(|w| owns(i, w)) {
            return;
        }
        match q {
            ti::Request::Enable => {
                obj.pending = Some(true);
                obj.next = Some("text")
            }
            ti::Request::Disable => {
                obj.pending = Some(false);
                obj.next = None
            }
            ti::Request::SetContentType { hint, purpose } => {
                let sensitive = hint.into_result().map_or(true, |h| {
                    h.intersects(ti::ContentHint::HiddenText | ti::ContentHint::SensitiveData)
                });
                obj.next = Some(if sensitive {
                    "password"
                } else {
                    match purpose.into_result() {
                        Ok(ti::ContentPurpose::Password | ti::ContentPurpose::Pin) | Err(_) => {
                            "password"
                        }
                        Ok(ti::ContentPurpose::Digits | ti::ContentPurpose::Number) => "number",
                        Ok(ti::ContentPurpose::Email) => "email",
                        _ => "text",
                    }
                });
            }
            ti::Request::Commit => {
                if let Some(on) = obj.pending.take() {
                    obj.active = on;
                    f.epoch += 1;
                }
                if let Some(k) = obj.next.take() {
                    if k != obj.kind {
                        obj.kind = k;
                        f.epoch += 1;
                    }
                }
            }
            _ => {}
        }
    }
    fn destroyed(s: &mut Self, _: ClientId, i: &Input, _: &()) {
        if s.fields.objects.iter().any(|o| o.input == *i && o.active) {
            s.fields.epoch += 1;
        }
        s.fields.objects.retain(|o| o.input != *i)
    }
}
pub fn register(d: &DisplayHandle) {
    d.create_global::<App, Manager, _>(1, ());
}
impl Fields {
    pub fn focus(&mut self, w: Option<WlSurface>) {
        self.epoch += 1;
        for o in &mut self.objects {
            if let Some(old) = self
                .surface
                .as_ref()
                .filter(|old| old.is_alive() && owns(&o.input, old))
            {
                o.input.leave(old)
            }
            o.active = false;
            o.pending = None;
            o.next = None;
            if let Some(now) = w.as_ref().filter(|w| owns(&o.input, w)) {
                o.input.enter(now)
            }
        }
        self.surface = w;
    }
    pub fn sdk(&mut self, v: Value) {
        self.sdk = v;
        self.epoch += 1;
    }
    fn active(&self) -> Option<&Field> {
        self.objects
            .iter()
            .rev()
            .find(|o| o.active && o.input.is_alive())
    }
    pub fn handle(
        s: &mut App,
        native: bool,
        requested: Option<Slot>,
        q: &Value,
        control: &UnixDatagram,
        dir: &std::path::Path,
    ) -> Value {
        let f = &s.fields;
        let Some(Slot::App(serial, _)) = s.visible.filter(|slot| Some(*slot) == requested) else {
            return Value::Null;
        };
        let session = format!("{}-{serial}", std::process::id());
        let focus = f.epoch.to_string();
        let v3 = f.active();
        let sdk = &f.sdk;
        let (route, kind, label) = if !native && sdk.is_object() {
            (
                "sdk",
                sdk["kind"].as_str().unwrap_or("text"),
                sdk["label"].as_str().unwrap_or("文字"),
            )
        } else if let Some(o) = v3 {
            ("v3", o.kind, "应用输入框")
        } else if native
            && !f
                .objects
                .iter()
                .any(|o| f.surface.as_ref().is_some_and(|w| owns(&o.input, w)))
        {
            ("keys", "manual", "普通键盘")
        } else {
            return Value::Null;
        };
        if q["op"] == "focus" {
            return json!({"session":session,"focus":focus,"kind":kind,"label":label,"route":route,"action":if route=="sdk"{sdk["action"].as_str().unwrap_or("确认")}else{"回车"}});
        }
        if q["session"] != session || q["focus"] != focus {
            return Value::Null;
        }
        let Some(text) = q["text"]
            .as_str()
            .filter(|t| t.len() <= 4000 && !t.contains('\0'))
        else {
            return Value::Null;
        };
        let done = q["done"] == true;
        let mut keys = vec![];
        match route {
            "sdk" => {
                let event = json!({"op":"text","target":sdk["target"],"text":text,"done":done});
                if control
                    .send_to(
                        event.to_string().as_bytes(),
                        dir.parent().unwrap().join("shell.sock.keys"),
                    )
                    .is_err()
                {
                    return Value::Null;
                }
            }
            "v3" => {
                let o = v3.unwrap();
                o.input.commit_string(Some(text.to_owned()));
                o.input.done(o.serial);
            }
            _ => {
                if text.len() > 128 || q["manual"] != true {
                    return Value::Null;
                }
                for b in text.bytes() {
                    let Some(code) = b"1234567890-=..qwertyuiop[]..asdfghjkl;'`..zxcvbnm,./"
                        .iter()
                        .position(|&c| c == b && c != b'.')
                        .map(|n| n as u32 + 10)
                        .or(match b {
                            b' ' => Some(65),
                            b'.' => Some(60),
                            _ => None,
                        })
                    else {
                        return Value::Null;
                    };
                    keys.push(code)
                }
            }
        }
        if route != "sdk" && done {
            keys.push(36)
        }
        if let Some(k) = s.seat.get_keyboard() {
            for code in keys {
                for state in [KeyState::Pressed, KeyState::Released] {
                    k.input::<(), _>(
                        s,
                        code.into(),
                        state,
                        SERIAL_COUNTER.next_serial(),
                        0,
                        |_, _, _| FilterResult::Forward,
                    );
                }
            }
        }
        if route == "sdk" {
            s.fields.sdk = Value::Null;
        }
        s.fields.epoch += 1;
        json!(true)
    }
}
