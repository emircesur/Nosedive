//! A deliberately small line protocol. There is no shell or implicit verb.
use std::str::FromStr;

pub const MAX_LINE: usize = 4096;
pub type Result<T> = std::result::Result<T, &'static str>;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Target {
    Pixel(u16, u16),
    Element(u32),
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Gesture {
    Move,
    Click,
    Double,
    Point,
    Circle,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum KeyAction {
    Press,
    Hold,
    Release,
}
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Message {
    Say,
    Task,
    Note,
    Done,
}
#[derive(Clone, Debug, Eq, PartialEq)]
pub enum Command {
    Aim(Gesture, Target),
    Drag(Target, Target),
    Arrow(Target, Target),
    Highlight(Target, Target),
    Scroll(i16, i16),
    Type(Option<Target>, String),
    Key(KeyAction, String),
    Wait(u32),
    Inspect(Option<Target>),
    Text(Message, String),
    Open(String),
    Visit(String),
    Clear,
}

impl Command {
    pub fn verb(&self) -> &'static str {
        use Command::*;
        match self {
            Aim(g, _) => match g {
                Gesture::Click => "click",
                Gesture::Double => "double",
                Gesture::Move => "move",
                Gesture::Circle => "circle",
                Gesture::Point => "point",
            },
            Drag(..) => "drag",
            Arrow(..) => "arrow",
            Highlight(..) => "highlight",
            Scroll(..) => "scroll",
            Type(..) => "type",
            Key(k, _) => match k {
                KeyAction::Press => "press",
                KeyAction::Hold => "hold",
                KeyAction::Release => "release",
            },
            Wait(_) => "wait",
            Inspect(_) => "inspect",
            Text(m, _) => match m {
                Message::Say => "say",
                Message::Task => "task",
                Message::Done => "done",
                Message::Note => "note",
            },
            Open(_) => "open",
            Visit(_) => "visit",
            Clear => "clear",
        }
    }
    pub fn targets(&self) -> [Option<Target>; 2] {
        match *self {
            Self::Aim(_, t) => [Some(t), None],
            Self::Arrow(t, u) | Self::Drag(t, u) | Self::Highlight(t, u) => [Some(t), Some(u)],
            Self::Type(t, _) | Self::Inspect(t) => [t, None],
            _ => [None, None],
        }
    }
}

fn target(s: &mut &str) -> Result<Target> {
    let first = take(s)?;
    if let Some(rest) = first.strip_prefix('#') {
        return rest
            .parse::<u32>()
            .ok()
            .filter(|&n| n > 0)
            .map(Target::Element)
            .ok_or("invalid reference");
    }
    let x = first.parse().map_err(|_| "invalid x")?;
    let y = take(s)?.parse().map_err(|_| "invalid y")?;
    Ok(Target::Pixel(x, y))
}
fn take<'a>(s: &mut &'a str) -> Result<&'a str> {
    let (v, rest) = s.split_once(' ').unwrap_or((s, ""));
    *s = rest.trim_start();
    if v.is_empty() {
        Err("missing argument")
    } else {
        Ok(v)
    }
}
fn exact<T>(value: T, rest: &str) -> Result<T> {
    if rest.is_empty() {
        Ok(value)
    } else {
        Err("unexpected argument")
    }
}
fn payload(s: &str) -> Result<String> {
    let s = if s.starts_with('"') {
        s.strip_prefix('"')
            .and_then(|v| v.strip_suffix('"'))
            .ok_or("unterminated text")?
    } else {
        s
    };
    if s.trim().is_empty() {
        Err("missing text")
    } else {
        Ok(s.into())
    }
}

pub fn validate(line: &str) -> Result<()> {
    if line.len()>MAX_LINE || line.chars().any(|c| c.is_control() || matches!(c,'\u{200b}'..='\u{200f}'|'\u{2028}'..='\u{202e}'|'\u{2066}'..='\u{2069}'|'\u{feff}')){
        return Err("unsafe or oversized line")
    }
    Ok(())
}

impl FromStr for Command {
    type Err = &'static str;
    fn from_str(line: &str) -> Result<Self> {
        validate(line)?;
        let mut s = line.trim();
        let verb = take(&mut s)?;
        match verb {
            "move" | "click" | "double" | "point" | "circle" => {
                let g = match verb {
                    "click" => Gesture::Click,
                    "double" => Gesture::Double,
                    "move" => Gesture::Move,
                    "point" => Gesture::Point,
                    _ => Gesture::Circle,
                };
                exact(Self::Aim(g, target(&mut s)?), s)
            }
            "drag" | "arrow" | "highlight" => {
                let (a, b) = (target(&mut s)?, target(&mut s)?);
                exact(
                    match verb {
                        "drag" => Self::Drag(a, b),
                        "arrow" => Self::Arrow(a, b),
                        _ => Self::Highlight(a, b),
                    },
                    s,
                )
            }
            "scroll" => {
                let x: i16 = take(&mut s)?
                    .parse()
                    .map_err(|_| "invalid horizontal scroll")?;
                let y: i16 = s.parse().map_err(|_| "invalid vertical scroll")?;
                if x.unsigned_abs() > 120 || y.unsigned_abs() > 120 || (x, y) == (0, 0) {
                    return Err("scroll out of range");
                }
                Ok(Self::Scroll(x, y))
            }
            "type" => {
                let t = if s.starts_with('#') {
                    Some(target(&mut s)?)
                } else {
                    None
                };
                Ok(Self::Type(t, payload(s)?))
            }
            "press" if s.starts_with('#') => exact(Self::Aim(Gesture::Click, target(&mut s)?), s),
            "press" | "hold" | "release" => {
                if s.len() > 48
                    || s.split('+').count() > 5
                    || s.split('+').any(|k| {
                        k.is_empty()
                            || !k
                                .chars()
                                .all(|c| c.is_ascii_alphanumeric() || "=-_".contains(c))
                    })
                {
                    return Err("invalid key chord");
                }
                let k = match verb {
                    "hold" => KeyAction::Hold,
                    "release" => KeyAction::Release,
                    _ => KeyAction::Press,
                };
                Ok(Self::Key(k, s.to_ascii_lowercase()))
            }
            "wait" => s
                .parse::<u32>()
                .ok()
                .filter(|&ms| ms <= 10000)
                .map(Self::Wait)
                .ok_or("expected 0..10000 milliseconds"),
            "inspect" if s.is_empty() => Ok(Self::Inspect(None)),
            "inspect" => exact(Self::Inspect(Some(target(&mut s)?)), s),
            "say" | "task" | "note" | "done" => {
                let m = match verb {
                    "say" => Message::Say,
                    "task" => Message::Task,
                    "note" => Message::Note,
                    _ => Message::Done,
                };
                Ok(Self::Text(
                    m,
                    if m == Message::Done && s.is_empty() {
                        String::new()
                    } else {
                        payload(s)?
                    },
                ))
            }
            "open" => {
                let name = payload(s)?;
                if name.len() > 80
                    || !name.starts_with(char::is_alphanumeric)
                    || !name
                        .chars()
                        .all(|c| c.is_alphanumeric() || " -_".contains(c))
                {
                    return Err("expected a simple application name");
                }
                Ok(Self::Open(name))
            }
            "visit" => {
                let bad = "expected an absolute HTTPS URL without credentials";
                let authority = s
                    .strip_prefix("https://")
                    .ok_or(bad)?
                    .split(['/', '?', '#'])
                    .next()
                    .ok_or(bad)?;
                if authority.is_empty()
                    || authority.contains('@')
                    || s.contains(['\\', '"', '<', '>'])
                    || s.contains(char::is_whitespace)
                {
                    return Err(bad);
                }
                let url = url::Url::parse(s).map_err(|_| bad)?;
                if !url.has_host() || !url.username().is_empty() || url.password().is_some() {
                    return Err(bad);
                }
                Ok(Self::Visit(url.to_string()))
            }
            "clear" => exact(Self::Clear, s),
            _ => Err("unknown command"),
        }
    }
}

/// A failed stream cannot resume. Only finish() commits an unterminated final line.
#[derive(Default)]
pub struct Lines {
    buffer: Vec<u8>,
    closed: bool,
}
impl Lines {
    pub fn feed(
        &mut self,
        chunk: &[u8],
        mut dispatch: impl FnMut(Command) -> Result<()>,
    ) -> Result<()> {
        if self.closed {
            return Err("stream closed");
        }
        self.closed = true;
        for &byte in chunk {
            if byte == b'\n' {
                let line = std::str::from_utf8(&self.buffer).map_err(|_| "invalid UTF-8")?;
                let line = line.strip_suffix('\r').unwrap_or(line);
                if !line.trim().is_empty() {
                    dispatch(line.parse()?)?
                }
                self.buffer.clear();
            } else {
                if self.buffer.len() >= MAX_LINE {
                    return Err("line too long");
                }
                self.buffer.push(byte)
            }
        }
        self.closed = false;
        Ok(())
    }
    pub fn finish(&mut self, dispatch: impl FnMut(Command) -> Result<()>) -> Result<()> {
        self.feed(b"\n", dispatch)?;
        self.closed = true;
        Ok(())
    }
}
