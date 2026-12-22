//! Reads the web in the person's own browser. The model may only follow links that
//! are listed on the page, read on, go back or finish. It never types, signs in or buys.
use super::{
    flow::{Item, Worker, clean, inside, press, title},
    *,
};
use crate::control::spoken::{self, Intent, Reading, Risk};

const STEPS: usize = 14;
const LIMIT: Duration = Duration::from_secs(6 * 60);
const PART: usize = 3500;

struct Page {
    title: String,
    url: String,
    text: String,
    links: Vec<Item>,
}

impl Worker<'_> {
    /// The visible tab. Page text goes to the selected model only.
    pub(super) fn document(&self) -> Result<IUIAutomationElement> {
        let place = self.here()?;
        // SAFETY: the reference stays in this apartment.
        unsafe {
            let root = uia(self
                .client
                .ElementFromHandle(windows::Win32::Foundation::HWND(place.window())))?;
            let rule = uia(self.client.CreatePropertyCondition(
                UIA_ControlTypePropertyId,
                &UIA_DocumentControlTypeId.0.into(),
            ))?;
            uia(root.FindFirst(TreeScope_Descendants, &rule))
        }
    }
    fn page(&self) -> Result<Page> {
        let place = self.here()?;
        let page = self.document()?;
        // SAFETY: references stay in this apartment. Only the page itself is read here,
        // never a form field.
        let (document, text, url) = unsafe {
            let url = page
                .GetCurrentPatternAs::<IUIAutomationValuePattern>(UIA_ValuePatternId)
                .and_then(|v| v.CurrentValue())
                .map(|v| v.to_string())
                .unwrap_or_default();
            let text = page
                .GetCurrentPatternAs::<IUIAutomationTextPattern>(UIA_TextPatternId)
                .and_then(|t| t.DocumentRange())
                .and_then(|r| r.GetText(60_000))
                .map(|t| t.to_string())
                .unwrap_or_default();
            (page, text, url)
        };
        let mut links = inside(
            &self.client,
            &document,
            Some(UIA_HyperlinkControlTypeId),
            300,
        )?;
        let mut names = std::collections::HashSet::new();
        links.retain(|l| spoken::followable(&l.label) && names.insert(l.label.clone()));
        links.truncate(30);
        Ok(Page {
            title: title(place.window()),
            url: if url.starts_with("https://") || url.starts_with("http://") {
                clean(&url, 500)
            } else {
                String::new()
            },
            text: clean(&text, 40_000),
            links,
        })
    }
    pub(super) fn address(&self) -> Result<String> {
        Ok(self.page()?.url)
    }
    /// Wait until the page stops changing. Reading never needs the focus.
    fn loaded(&self, turn: u64, previous: &str) -> Result<Page> {
        let start = Instant::now();
        let mut size = usize::MAX;
        loop {
            for _ in 0..12 {
                self.session.current(turn)?;
                thread::sleep(Duration::from_millis(50));
            }
            let late = start.elapsed() > Duration::from_secs(10);
            match self.page() {
                Ok(page) => {
                    let fresh = page.text != previous && !page.text.is_empty();
                    if late || (fresh && page.text.len() == size) {
                        return Ok(page);
                    }
                    size = page.text.len();
                }
                Err(reason) if late => return Err(reason),
                Err(_) => {}
            }
        }
    }
    /// While the person uses this browser window, wait. Their input goes first.
    pub(super) fn yield_to_person(&self, turn: u64) -> Result<()> {
        let place = self.here()?;
        let mut stamp = input_stamp()?;
        let mut quiet = Instant::now();
        let mut told = false;
        loop {
            self.session.current(turn)?;
            // SAFETY: only compared.
            let theirs = unsafe { GetForegroundWindow() } == place.window();
            let latest = input_stamp()?;
            if latest != stamp {
                stamp = latest;
                quiet = Instant::now();
                if theirs && !told {
                    told = true;
                    (self.progress)(json!({"state":"yielding"}))?;
                }
            }
            if !theirs || quiet.elapsed() > Duration::from_millis(1200) {
                return Ok(());
            }
            thread::sleep(Duration::from_millis(25));
        }
    }

    pub(super) fn research(&mut self, turn: u64, topic: &str) -> Result<Value> {
        let what = json!({"action":"research","label":topic});
        self.look_up(turn, topic, what.clone())?;
        Ok(what)
    }
    /// Reads the web about one topic and returns the pages it opened. Without a model the
    /// search results stay open for the person and the list is empty.
    pub(super) fn look_up(&mut self, turn: u64, topic: &str, what: Value) -> Result<Vec<String>> {
        let intent = Intent::Research(topic.to_owned());
        self.consent(
            turn,
            self.policy.gate(&intent, Risk::Low, ""),
            Risk::Low,
            what,
        )?;
        // SAFETY: only compared later.
        let before = unsafe { GetForegroundWindow() };
        webbrowser::open(&self.policy.search(topic)?).map_err(|_| "browser")?;
        if !self.arrive(turn, before, Duration::from_secs(12), |p| {
            spoken::browser(&p.app)
        })? {
            return Err("browser");
        }
        let Some(brain) = self.brain.clone() else {
            // Without a model the results are open and the person reads them.
            return Ok(Vec::new());
        };
        self.session.reading(true)?;
        let result = self.read_on(turn, topic, &brain);
        self.session.reading(false)?;
        let (text, sources, visited) = result?;
        (self.progress)(json!({"state":"answer","text":text,"sources":sources}))?;
        self.answer = Some((topic.to_owned(), text, sources));
        if self.policy.notes {
            let mut event = match self.save_note() {
                Ok(what) => what,
                Err(reason) => json!({"state":"failed","reason":reason}),
            };
            if event["state"].is_null() {
                event["state"] = json!("done");
            }
            (self.progress)(event)?;
        }
        Ok(visited)
    }

    #[allow(clippy::type_complexity)]
    fn read_on(
        &self,
        turn: u64,
        topic: &str,
        brain: &Brain,
    ) -> Result<(String, Vec<Value>, Vec<String>)> {
        let start = Instant::now();
        let mut page = self.loaded(turn, "")?;
        let search = page.url.clone();
        let mut part = 0;
        let mut notes: Vec<String> = Vec::new();
        let mut opened: Vec<String> = Vec::new();
        let mut sources: Vec<Value> = Vec::new();
        let mut visited: Vec<String> = Vec::new();
        let mut mistakes = 0;
        for step in 1..=STEPS {
            self.session.current(turn)?;
            let last = step == STEPS || start.elapsed() > LIMIT;
            (self.progress)(
                json!({"state":"reading","step":step,"limit":STEPS,"title":page.title}),
            )?;
            if !page.url.is_empty() && !visited.contains(&page.url) {
                visited.push(page.url.clone());
            }
            let text: String = page.text.chars().skip(part * PART).take(PART).collect();
            let more = page.text.chars().count() > (part + 1) * PART;
            let links: Vec<_> = page
                .links
                .iter()
                .enumerate()
                .map(|(i, l)| json!({"id":i+1,"name":l.label}))
                .collect();
            let data = json!({"topic":topic,"notes":notes,"already_opened":opened,"page":{"title":page.title,"text":text,"has_more":more},"links":links,"pages_left":STEPS-step});
            let answer = brain.read_web(data, last, &|| self.session.current(turn));
            let (next, note) = match answer.and_then(|a| spoken::reading(&a, page.links.len())) {
                Ok(step) => step,
                // Small models sometimes break the form. Ask again, but not forever.
                Err("invalid" | "incomplete") if mistakes < 2 && !last => {
                    mistakes += 1;
                    continue;
                }
                Err(reason) => return Err(reason),
            };
            if !note.trim().is_empty() {
                notes.push(clean(&note, 400));
                let old = notes.len().saturating_sub(10);
                notes.drain(..old);
                if !page.url.is_empty()
                    && page.url != search
                    && !sources.iter().any(|s| s["url"] == page.url.as_str())
                {
                    sources.push(json!({"title":page.title,"url":page.url}));
                }
            }
            match next {
                Reading::Finish(text) => return Ok((text, sources, visited)),
                Reading::More if more => part += 1,
                Reading::More => {}
                Reading::Open(i) => {
                    let link = &page.links[i];
                    if protected(&link.element)? {
                        return Err("protected");
                    }
                    self.yield_to_person(turn)?;
                    opened.push(link.label.clone());
                    if press(link).is_ok() {
                        page = self.loaded(turn, &page.text)?;
                        part = 0;
                    }
                }
                Reading::Back => {
                    self.yield_to_person(turn)?;
                    self.go_back(turn)?;
                    page = self.loaded(turn, &page.text)?;
                    part = 0;
                }
            }
        }
        Err("limit")
    }
}

#[cfg(test)]
pub(super) fn test_follow(worker: &Worker<'_>, turn: u64) {
    let page = worker.loaded(turn, "").unwrap();
    eprintln!("{} | {} | {}", page.title, page.url, page.text);
    assert!(page.text.contains("Paneller 22 derece"), "{}", page.text);
    assert!(page.url.starts_with("http://127.0.0.1:"), "{}", page.url);
    let names: Vec<_> = page.links.iter().map(|l| l.label.as_str()).collect();
    assert_eq!(names, ["Kurulum rehberi"]);
    press(&page.links[0]).unwrap();
    let next = worker.loaded(turn, &page.text).unwrap();
    assert!(next.text.contains("İkinci sayfa"), "{}", next.text);
    assert!(next.url.ends_with("/next"), "{}", next.url);
    worker.go_back(turn).unwrap();
    let again = worker.loaded(turn, &next.text).unwrap();
    assert!(again.text.contains("Paneller 22 derece"), "{}", again.text);
    // The search box of the page, not the address bar, and its old words are gone.
    let what = worker
        .searching(turn, "Mehmet Berk Yaltırık", None)
        .unwrap();
    assert!(
        what["label"].as_str().unwrap().contains("marka ara"),
        "{what}"
    );
    let found = worker.loaded(turn, &again.text).unwrap();
    assert!(found.url.contains("/next?q=Mehmet"), "{}", found.url);
    worker.go_back(turn).unwrap();
    let again = worker.loaded(turn, &found.text).unwrap();
    // A tab with another page stays open, the visited one closes.
    worker
        .close_visited(turn, &["https://ornek.test/".into()])
        .unwrap();
    assert_eq!(worker.address().unwrap(), again.url);
    let _ = worker.close_visited(turn, std::slice::from_ref(&again.url));
    assert!(worker.address().is_err());
}
