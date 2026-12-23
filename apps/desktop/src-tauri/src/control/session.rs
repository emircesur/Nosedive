//! Consent for one live session, shared by the window and the worker. The worker owns
//! every desktop call and asks here before each one.
use super::spoken::{Gate, Intent, Result, approval, control_word, names};
use std::{
    sync::{Condvar, Mutex},
    time::{Duration, Instant},
};

/// An unanswered question lapses. It never turns into a yes.
pub const ASK: Duration = Duration::from_secs(20);
/// Talking pauses a countdown for this long at most, then the action is dropped.
pub const HOLD: Duration = Duration::from_secs(12);

#[derive(Default)]
struct State {
    stopped: bool,
    heard: Option<String>,
    /// Changes with every sentence, so older work cannot act on newer intent.
    turn: u64,
    held: bool,
    waiting: Option<Offer>,
    /// The current speech began after the question was shown.
    answering: bool,
    approved: bool,
    dropped: bool,
    reading: bool,
    /// A task is running. New sentences steer it instead of replacing it.
    working: bool,
    advice: Vec<String>,
    /// Set by advice, so a waiting step is planned again.
    replan: bool,
}
impl State {
    /// Whether these words answer the question on screen, and how.
    fn answer(&mut self, text: &str, spoken: bool, by_voice: bool) -> Option<Result<()>> {
        let name = approval(text)?;
        let Some(offer) = &self.waiting else {
            return name.is_empty().then_some(Err("noask"));
        };
        let named = names(&name, &offer.name);
        // "Onayla düğmesine bas" is a new command, not an answer.
        if !(named || name.is_empty() || offer.critical) {
            return None;
        }
        Some(if spoken && !by_voice {
            Err("byhand")
        } else if spoken && !self.answering {
            // Words that were already on their way cannot answer.
            Err("early")
        } else if offer.critical && !named {
            Err("sayname")
        } else {
            self.approved = true;
            Ok(())
        })
    }
}
/// The announced action. A critical one has to be named by a spoken or typed approval.
struct Offer {
    token: String,
    name: String,
    critical: bool,
}
#[derive(Default)]
pub struct Session {
    state: Mutex<State>,
    wake: Condvar,
}

/// What the person's own mouse and keyboard did since the action was announced.
/// Moving the pointer, clicking or typing hands control back.
pub struct Hands {
    from: (i32, i32),
    stamp: u32,
    settled: Instant,
}
/// Hand tremor and a nudged desk stay below this.
const NUDGE: i32 = 24;
/// Releasing the key or button that gave the command is not a new input.
const SETTLE: Duration = Duration::from_millis(350);
impl Hands {
    pub fn new(at: (i32, i32), stamp: u32, now: Instant) -> Self {
        Self {
            from: at,
            stamp,
            settled: now + SETTLE,
        }
    }
    pub fn took_over(&mut self, at: (i32, i32), stamp: u32, now: Instant) -> bool {
        let moved = (at.0 - self.from.0).abs().max((at.1 - self.from.1).abs());
        if moved > NUDGE {
            return true;
        }
        // Without pointer movement, a newer stamp means a key, a click or the wheel.
        let pressed = stamp != self.stamp && moved == 0 && now >= self.settled;
        self.stamp = stamp;
        pressed
    }
}

/// Counts only the time in which nobody is speaking.
pub struct Countdown {
    gate: Gate,
    left: Duration,
    held: Duration,
    last: Instant,
}
impl Countdown {
    pub fn new(gate: Gate, now: Instant) -> Self {
        Self {
            gate,
            left: match gate {
                Gate::Now => Duration::ZERO,
                Gate::Countdown(time) => time,
                Gate::Ask => ASK,
            },
            held: Duration::ZERO,
            last: now,
        }
    }
    /// `None` while waiting. A countdown ends in consent, a question in a refusal.
    pub fn tick(&mut self, now: Instant, talking: bool) -> Option<Result<()>> {
        let passed = now.saturating_duration_since(self.last);
        self.last = now;
        if talking && self.gate != Gate::Now {
            self.held += passed;
            return (self.held >= HOLD).then_some(Err("cancelled"));
        }
        self.left = self.left.saturating_sub(passed);
        self.left.is_zero().then_some(match self.gate {
            Gate::Ask => Err("expired"),
            _ => Ok(()),
        })
    }
}

impl Session {
    fn with<T>(&self, change: impl FnOnce(&mut State) -> T) -> Result<T> {
        let mut state = self.state.lock().map_err(|_| "busy")?;
        let out = change(&mut state);
        self.wake.notify_all();
        Ok(out)
    }
    pub fn stop(&self) {
        // A poisoned lock means the worker died, so nothing is left to stop.
        let _ = self.with(|s| {
            s.stopped = true;
            s.turn += 1;
        });
    }
    /// A new sentence replaces a waiting action. "Stop" and "cancel" act at once.
    /// `by_voice` is off for typed text and for people who turned spoken approval off.
    pub fn say(&self, text: &str, spoken: bool, by_voice: bool) -> Result<()> {
        let word = control_word(text);
        self.with(|s| {
            if s.stopped {
                return Err("stopped");
            }
            s.held = false;
            if let Some(answer) = s.answer(text, spoken, by_voice) {
                return answer;
            }
            match word {
                Some(Intent::Stop) => {
                    s.stopped = true;
                    s.turn += 1;
                }
                Some(_) => {
                    s.dropped = true;
                    s.heard = None;
                    s.turn += 1;
                }
                None if s.working => {
                    if s.advice.len() < 8 {
                        s.advice.push(text.to_owned());
                    }
                    s.replan = true;
                }
                // Background talk must not end a long read.
                None if s.reading => return Err("reading"),
                None => {
                    s.heard = Some(text.to_owned());
                    s.turn += 1;
                }
            }
            Ok(())
        })?
    }
    /// What a voice service heard. Only an answer to the question on screen or a word that
    /// ends something counts here. Requests reach `say` on their own way.
    pub fn answer(&self, text: &str, by_voice: bool) -> Result<bool> {
        if control_word(text).is_some() {
            return self.say(text, true, by_voice).map(|()| true);
        }
        self.with(|s| {
            if s.stopped {
                return Err("stopped");
            }
            if s.waiting.is_none() {
                return Ok(false);
            }
            s.answer(text, true, by_voice)
                .map_or(Ok(false), |a| a.map(|()| true))
        })?
    }
    pub fn hold(&self, talking: bool) -> Result<()> {
        self.with(|s| {
            s.held = talking;
            if talking {
                s.answering = s.waiting.is_some();
            }
        })
    }
    pub fn cancel(&self) -> Result<()> {
        self.with(|s| {
            s.dropped = true;
            s.turn += 1;
        })
    }
    pub fn approve(&self, token: &str) -> Result<()> {
        self.with(|s| {
            if s.stopped || s.waiting.as_ref().is_none_or(|w| w.token != token) {
                return Err("cancelled");
            }
            s.approved = true;
            Ok(())
        })?
    }
    /// Starting or ending a task forgets advice for the previous one.
    pub fn working(&self, on: bool) -> Result<()> {
        self.with(|s| {
            s.working = on;
            s.replan = false;
            s.advice.clear();
        })
    }
    /// What was said since the last step.
    pub fn advice(&self) -> Result<Vec<String>> {
        self.with(|s| {
            s.replan = false;
            std::mem::take(&mut s.advice)
        })
    }
    /// Something was said that the plan does not know yet.
    pub fn waiting(&self) -> bool {
        self.with(|s| s.replan || s.held).unwrap_or(true)
    }
    pub fn reading(&self, on: bool) -> Result<()> {
        self.with(|s| s.reading = on)
    }

    // Worker side
    /// The next sentence and its turn, or `None` once stopped.
    pub fn next(&self, patience: Duration) -> Option<Option<(String, u64)>> {
        let mut state = self.state.lock().ok()?;
        if state.heard.is_none() && !state.stopped {
            state = self.wake.wait_timeout(state, patience).ok()?.0;
        }
        if state.stopped {
            return None;
        }
        state.dropped = false;
        let turn = state.turn;
        Some(state.heard.take().map(|text| (text, turn)))
    }
    /// Checked right before every desktop call.
    pub fn current(&self, turn: u64) -> Result<()> {
        let state = self.state.lock().map_err(|_| "busy")?;
        if state.stopped {
            Err("stopped")
        } else if state.turn != turn {
            Err(if state.heard.is_some() {
                "replaced"
            } else {
                "cancelled"
            })
        } else {
            Ok(())
        }
    }
    pub fn offer(&self, turn: u64, name: &str, critical: bool) -> Result<String> {
        self.current(turn)?;
        let token = uuid::Uuid::new_v4().to_string();
        self.with(|s| {
            s.approved = false;
            s.answering = false;
            s.waiting = Some(Offer {
                token: token.clone(),
                name: name.to_owned(),
                critical,
            });
        })?;
        Ok(token)
    }
    /// One look at the pending action. The caller sleeps between looks.
    pub fn poll(&self, turn: u64, count: &mut Countdown, now: Instant) -> Option<Result<()>> {
        if let Err(reason) = self.current(turn) {
            return Some(Err(reason));
        }
        let Ok((dropped, approved, held, replan)) =
            self.with(|s| (s.dropped, s.approved, s.held, s.replan))
        else {
            return Some(Err("busy"));
        };
        if replan {
            return Some(Err("steered"));
        }
        if dropped {
            return Some(Err("cancelled"));
        }
        if approved {
            return Some(Ok(()));
        }
        count.tick(now, held)
    }
    pub fn settle(&self) {
        let _ = self.with(|s| {
            s.waiting = None;
            s.approved = false;
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    const TWO: Gate = Gate::Countdown(Duration::from_secs(2));
    fn at(start: Instant, ms: u64) -> Instant {
        start + Duration::from_millis(ms)
    }
    fn typed(s: &Session, text: &str) -> Result<()> {
        s.say(text, false, true)
    }
    /// A spoken sentence that starts now.
    fn speak(s: &Session, text: &str) -> Result<()> {
        s.hold(true).unwrap();
        s.say(text, true, true)
    }
    fn heard(s: &Session, text: &str) -> u64 {
        typed(s, text).unwrap();
        s.next(Duration::ZERO).unwrap().unwrap().1
    }
    #[test]
    fn countdown_waits_while_someone_talks() {
        let t = Instant::now();
        let mut c = Countdown::new(TWO, t);
        assert_eq!(c.tick(at(t, 1500), false), None);
        assert_eq!(c.tick(at(t, 6000), true), None);
        assert_eq!(c.tick(at(t, 6400), false), None);
        assert_eq!(c.tick(at(t, 6500), false), Some(Ok(())));
        let mut c = Countdown::new(TWO, t);
        assert_eq!(c.tick(t + HOLD, true), Some(Err("cancelled")));
        assert_eq!(Countdown::new(Gate::Now, t).tick(t, true), Some(Ok(())));
    }
    #[test]
    fn the_person_always_wins() {
        let t = Instant::now();
        let hands = || Hands::new((500, 500), 10, t);
        let mut h = hands();
        assert!(!h.took_over((500, 500), 10, at(t, 900)));
        assert!(h.took_over((540, 500), 11, at(t, 10)));
        // Letting go of Enter or the mouse button right after the command.
        let mut h = hands();
        assert!(!h.took_over((500, 500), 11, at(t, 90)));
        assert!(!h.took_over((500, 500), 11, at(t, 900)));
        assert!(h.took_over((500, 500), 12, at(t, 901)));
        // A nudge is ignored, but it cannot hide a later key press.
        let mut h = hands();
        assert!(!h.took_over((503, 500), 12, at(t, 900)));
        assert!(h.took_over((503, 500), 13, at(t, 910)) || h.took_over((500, 500), 14, at(t, 920)));
    }
    #[test]
    fn silence_never_approves_a_question() {
        let t = Instant::now();
        let mut c = Countdown::new(Gate::Ask, t);
        assert_eq!(c.tick(at(t, 19_000), false), None);
        assert_eq!(c.tick(at(t, 20_000), false), Some(Err("expired")));
    }
    #[test]
    fn approval_belongs_to_one_action() {
        let s = Session::default();
        let t = Instant::now();
        let turn = heard(&s, "bas Sil");
        let mut c = Countdown::new(Gate::Ask, t);
        let token = s.offer(turn, "Sil", true).unwrap();
        assert_eq!(s.approve("other"), Err("cancelled"));
        assert_eq!(s.poll(turn, &mut c, t), None);
        s.approve(&token).unwrap();
        assert_eq!(s.poll(turn, &mut c, t), Some(Ok(())));
        s.settle();
        assert_eq!(s.approve(&token), Err("cancelled"));
        // The next question starts without consent.
        s.offer(turn, "Sil", true).unwrap();
        assert_eq!(s.poll(turn, &mut Countdown::new(Gate::Ask, t), t), None);
    }
    #[test]
    fn a_voice_can_answer_only_the_question_it_heard() {
        let t = Instant::now();
        let ask = |s: &Session, name: &str, critical| {
            let turn = heard(s, "bir şeye bas");
            s.offer(turn, name, critical).unwrap();
            turn
        };
        let allowed = |s: &Session, turn| s.poll(turn, &mut Countdown::new(Gate::Ask, t), t);
        let s = Session::default();
        assert_eq!(speak(&s, "izin ver"), Err("noask"));
        let turn = ask(&s, "Gönder", false);
        // This sentence began before the question.
        assert_eq!(s.say("izin ver", true, true), Err("early"));
        s.hold(true).unwrap();
        assert_eq!(s.say("izin ver", true, false), Err("byhand"));
        assert_eq!(allowed(&s, turn), None);
        speak(&s, "İzin ver.").unwrap();
        assert_eq!(allowed(&s, turn), Some(Ok(())));
        // Deleting and paying have to be named.
        let turn = ask(&s, "Dosyayı sil", true);
        for text in ["izin ver", "izin ver gönder", "onayla düğmesine bas"] {
            assert_eq!(speak(&s, text), Err("sayname"), "{text}");
        }
        assert_eq!(allowed(&s, turn), None);
        speak(&s, "izin ver sil").unwrap();
        assert_eq!(allowed(&s, turn), Some(Ok(())));
        // The yes does not carry over.
        s.settle();
        let turn = ask(&s, "Dosyayı sil", true);
        assert_eq!(allowed(&s, turn), None);
        speak(&s, "izin verme").unwrap();
        assert_eq!(allowed(&s, turn), Some(Err("cancelled")));
        // During a long task only answers get through.
        let turn = ask(&s, "Gönder", false);
        s.reading(true).unwrap();
        assert_eq!(speak(&s, "bugün hava güzel"), Err("reading"));
        speak(&s, "onaylıyorum").unwrap();
        assert_eq!(allowed(&s, turn), Some(Ok(())));
    }
    #[test]
    fn a_voice_service_cannot_approve_for_the_person() {
        let t = Instant::now();
        let s = Session::default();
        let turn = heard(&s, "bir şeye bas");
        assert_eq!(s.answer("izin ver", true), Ok(false));
        s.offer(turn, "Dosyayı sil", true).unwrap();
        let allowed = || s.poll(turn, &mut Countdown::new(Gate::Ask, t), t);
        s.hold(true).unwrap();
        // Its own request for the action carries no consent.
        assert_eq!(s.say("izin ver dosyayı sil", true, false), Err("byhand"));
        // The person's words do, by the same rules as always.
        assert_eq!(s.answer("bugün hava güzel", true), Ok(false));
        assert_eq!(s.answer("izin ver", true), Err("sayname"));
        assert_eq!(s.answer("izin ver sil", false), Err("byhand"));
        assert_eq!(allowed(), None);
        assert_eq!(s.answer("izin ver sil", true), Ok(true));
        assert_eq!(allowed(), Some(Ok(())));
        assert_eq!(s.answer("vazgeç", true), Ok(true));
        assert_eq!(allowed(), Some(Err("cancelled")));
    }
    #[test]
    fn talking_steers_a_running_task() {
        let t = Instant::now();
        let s = Session::default();
        let turn = heard(&s, "dosyaları düzenle");
        s.working(true).unwrap();
        s.offer(turn, "Yeni klasör", false).unwrap();
        let mut c = Countdown::new(TWO, t);
        assert_eq!(s.poll(turn, &mut c, t), None);
        speak(&s, "hayır onu değil").unwrap();
        // The waiting step is dropped, the task goes on.
        assert_eq!(s.poll(turn, &mut c, t), Some(Err("steered")));
        assert_eq!(s.current(turn), Ok(()));
        assert_eq!(s.advice().unwrap(), ["hayır onu değil"]);
        s.offer(turn, "Sil", true).unwrap();
        assert_eq!(speak(&s, "izin ver"), Err("sayname"));
        assert_eq!(s.poll(turn, &mut Countdown::new(Gate::Ask, t), t), None);
        speak(&s, "vazgeç").unwrap();
        assert_eq!(s.current(turn), Err("cancelled"));
    }
    #[test]
    fn newer_words_win() {
        let s = Session::default();
        let t = Instant::now();
        let turn = heard(&s, "Kaydet'e bas");
        let mut c = Countdown::new(TWO, t);
        s.offer(turn, "Kaydet", false).unwrap();
        typed(&s, "Hayır, Ara'ya bas").unwrap();
        assert_eq!(s.poll(turn, &mut c, at(t, 9000)), Some(Err("replaced")));
        let turn = s.next(Duration::ZERO).unwrap().unwrap().1;
        typed(&s, "vazgeç").unwrap();
        assert_eq!(s.current(turn), Err("cancelled"));
        // Cancelling keeps the session open for the next sentence.
        let turn = heard(&s, "aşağı in");
        assert_eq!(s.current(turn), Ok(()));
        assert_eq!(
            s.poll(turn, &mut Countdown::new(Gate::Now, t), t),
            Some(Ok(()))
        );
    }
    #[test]
    fn stop_is_final() {
        let s = Session::default();
        let turn = heard(&s, "Elif yaz");
        let token = s.offer(turn, "", false).unwrap();
        typed(&s, "Dur!").unwrap();
        assert_eq!(s.current(turn), Err("stopped"));
        assert_eq!(s.approve(&token), Err("cancelled"));
        assert_eq!(typed(&s, "aşağı in"), Err("stopped"));
        assert!(s.next(Duration::ZERO).is_none());
    }
    #[test]
    fn background_talk_does_not_end_research() {
        let s = Session::default();
        let turn = heard(&s, "araştır güneş panelleri");
        s.reading(true).unwrap();
        assert_eq!(typed(&s, "bugün hava güzel"), Err("reading"));
        assert_eq!(s.current(turn), Ok(()));
        typed(&s, "vazgeç").unwrap();
        assert_eq!(s.current(turn), Err("cancelled"));
    }
}
