//! Single-writer lifecycle. Only the broker supplies identities, timestamps,
//! compositor events and release evidence. None are application JSON fields.
use std::{
    collections::HashSet,
    num::NonZeroU32,
    time::{Duration, Instant},
};

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct Entry {
    pub package: String,
    pub entry: String,
    pub uid: NonZeroU32,
    pub connection: u64,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Session {
    pub entry: Entry,
    pub id: u128,
}
#[derive(Debug, PartialEq, Eq)]
pub enum Effect {
    Activate(Session),
    Confirm(u64),
    Focus(Session),
    Revoke(Session),
    Home,
    Quarantine(Session),
}
#[derive(Default)]
enum Phase {
    #[default]
    Home,
    Starting(Session, Instant, bool, bool),
    Running(Session),
    Pending(Session, Entry, u64, Instant),
    Exiting(Session, Option<Entry>, Instant),
}
#[derive(Default)]
pub struct Broker {
    phase: Phase,
    blocked: HashSet<String>,
    serial: u64,
}
impl Broker {
    pub fn input(&self) -> Option<&Session> {
        if let Phase::Running(s) = &self.phase {
            Some(s)
        } else {
            None
        }
    }
    fn start(&mut self, entry: Entry, now: Instant) -> Effect {
        let session = Session {
            entry,
            id: rand_id(),
        };
        self.phase = Phase::Starting(session.clone(), now + Duration::from_secs(10), false, false);
        Effect::Activate(session)
    }
    pub fn launch(&mut self, target: Entry, now: Instant) -> Option<Effect> {
        if self.blocked.contains(&target.package) {
            return None;
        }
        match &self.phase {
            Phase::Home => Some(self.start(target, now)),
            Phase::Running(old) if old.entry != target => {
                self.serial = self.serial.checked_add(1)?;
                self.phase = Phase::Pending(
                    old.clone(),
                    target,
                    self.serial,
                    now + Duration::from_secs(5),
                );
                Some(Effect::Confirm(self.serial))
            }
            _ => None,
        }
    }
    pub fn ready(&mut self, peer: &Session, now: Instant) -> Option<Effect> {
        self.observe(peer, false, now)
    }
    pub fn first_frame(&mut self, owner: &Session, now: Instant) -> Option<Effect> {
        self.observe(owner, true, now)
    }
    fn observe(&mut self, owner: &Session, frame: bool, now: Instant) -> Option<Effect> {
        let Phase::Starting(s, deadline, ready, shown) = &mut self.phase else {
            return None;
        };
        if s != owner || now >= *deadline {
            return None;
        }
        if frame {
            *shown = true
        } else {
            *ready = true
        }
        if !(*ready && *shown) {
            return None;
        }
        let s = s.clone();
        self.phase = Phase::Running(s.clone());
        Some(Effect::Focus(s))
    }
    pub fn confirm(&mut self, id: u64, yes: bool, now: Instant) -> Option<Effect> {
        let Phase::Pending(old, next, token, end) = &self.phase else {
            return None;
        };
        if id != *token {
            return None;
        }
        let old = old.clone();
        if yes && now < *end {
            self.phase = Phase::Exiting(
                old.clone(),
                Some(next.clone()),
                now + Duration::from_secs(3),
            );
            Some(Effect::Revoke(old))
        } else {
            self.phase = Phase::Running(old.clone());
            Some(Effect::Focus(old))
        }
    }
    pub fn home(&mut self, now: Instant) -> Option<Effect> {
        let s = match &mut self.phase {
            Phase::Home => return None,
            Phase::Exiting(_, next, _) => {
                *next = None;
                return None;
            }
            Phase::Starting(s, ..) | Phase::Running(s) | Phase::Pending(s, ..) => s.clone(),
        };
        self.phase = Phase::Exiting(s.clone(), None, now + Duration::from_secs(3));
        Some(Effect::Revoke(s))
    }
    pub fn disconnected(&mut self, connection: u64, now: Instant) -> Option<Effect> {
        match &mut self.phase {
            Phase::Pending(s, next, id, _)
                if s.entry.connection != connection && next.connection == connection =>
            {
                let id = *id;
                self.confirm(id, false, now)
            }
            Phase::Exiting(_, next, _) => {
                if next.as_ref().is_some_and(|e| e.connection == connection) {
                    *next = None
                }
                None
            }
            Phase::Starting(s, ..) | Phase::Running(s) | Phase::Pending(s, ..)
                if s.entry.connection == connection =>
            {
                self.home(now)
            }
            _ => None,
        }
    }
    /// Called only by the supervisor after checking process, surface, audio and Kodi.
    pub fn released(&mut self, owner: &Session, proof: Release, now: Instant) -> Option<Effect> {
        let Phase::Exiting(s, next, end) = &mut self.phase else {
            return None;
        };
        if owner != s || now >= *end || !proof.complete() {
            return None;
        }
        let next = next.take();
        self.phase = Phase::Home;
        Some(next.map_or(Effect::Home, |e| self.start(e, now)))
    }
    pub fn tick(&mut self, now: Instant) -> Option<Effect> {
        match &self.phase {
            Phase::Starting(_, end, ..) if now >= *end => self.home(now),
            Phase::Pending(_, _, id, end) if now >= *end => self.confirm(*id, false, now),
            Phase::Exiting(s, _, end) if now >= *end => {
                let s = s.clone();
                self.blocked.insert(s.entry.package.clone());
                self.phase = Phase::Home;
                Some(Effect::Quarantine(s))
            }
            _ => None,
        }
    }
}
fn rand_id() -> u128 {
    use std::io::Read;
    let mut buf = [0; 16];
    std::fs::File::open("/dev/urandom")
        .and_then(|mut f| f.read_exact(&mut buf))
        .expect("session entropy");
    u128::from_ne_bytes(buf)
}
#[derive(Default)]
pub struct Release {
    pub process_gone: bool,
    pub surface_gone: bool,
    pub audio_gone: bool,
    pub player_stopped: bool,
}
impl Release {
    fn complete(&self) -> bool {
        self.process_gone && self.surface_gone && self.audio_gone && self.player_stopped
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn app(n: u32) -> Entry {
        Entry {
            package: n.to_string(),
            entry: "home".into(),
            uid: n.try_into().unwrap(),
            connection: n.into(),
        }
    }
    fn active(b: &mut Broker, t: Instant) -> Session {
        let Some(Effect::Activate(s)) = b.launch(app(1), t) else {
            panic!()
        };
        assert_eq!(b.ready(&s, t), None);
        assert!(b.input().is_none());
        assert_eq!(b.first_frame(&s, t), Some(Effect::Focus(s.clone())));
        s
    }
    #[test]
    fn switch_requires_teardown() {
        let mut b = Broker::default();
        let t = Instant::now();
        let s = active(&mut b, t);
        assert_eq!(b.launch(app(2), t), Some(Effect::Confirm(1)));
        assert!(b.input().is_none());
        assert_eq!(b.confirm(2, true, t), None);
        assert_eq!(b.confirm(1, true, t), Some(Effect::Revoke(s.clone())));
        assert_eq!(b.released(&s, Release::default(), t), None);
        assert_eq!(b.launch(app(3), t), None);
        let Some(Effect::Activate(next)) = b.released(
            &s,
            Release {
                process_gone: true,
                surface_gone: true,
                audio_gone: true,
                player_stopped: true,
            },
            t,
        ) else {
            panic!()
        };
        assert_eq!(next.entry, app(2));
        assert_eq!(b.ready(&s, t), None);
        assert_eq!(b.first_frame(&next, t), None);
        assert_eq!(b.ready(&next, t), Some(Effect::Focus(next.clone())));
    }
    #[test]
    fn timeout_and_disconnect() {
        let mut b = Broker::default();
        let t = Instant::now();
        let s = active(&mut b, t);
        b.launch(app(2), t);
        let t = t + Duration::from_secs(5);
        assert_eq!(b.confirm(1, true, t), Some(Effect::Focus(s.clone())));
        b.launch(app(2), t);
        b.disconnected(2, t);
        assert_eq!(b.input(), Some(&s));
        assert_eq!(b.disconnected(1, t), Some(Effect::Revoke(s.clone())));
        let t = t + Duration::from_secs(3);
        assert_eq!(b.tick(t), Some(Effect::Quarantine(s)));
        assert_eq!(b.launch(app(1), t), None)
    }
    #[test]
    fn expired_start_never_gets_input() {
        let mut b = Broker::default();
        let t = Instant::now();
        let Some(Effect::Activate(s)) = b.launch(app(1), t) else {
            panic!()
        };
        b.ready(&s, t);
        let t = t + Duration::from_secs(10);
        assert_eq!(b.first_frame(&s, t), None);
        assert_eq!(b.tick(t), Some(Effect::Revoke(s)));
    }
}
