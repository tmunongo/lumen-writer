use super::*;

impl Project {
    pub fn branches(&self, index: usize) -> io::Result<Vec<(String, bool)>> {
        let mut query = sql(self
            .history()?
            .db
            .prepare("SELECT name,active FROM branches WHERE sheet=? ORDER BY name"))?;
        let rows = sql(query.query_map([self.drafts[index].id.to_string()], |r| {
            Ok((r.get(0)?, r.get(1)?))
        }))?;
        sql(rows.collect())
    }

    pub fn switch_branch(&mut self, index: usize, name: &str, create: bool) -> io::Result<()> {
        let name = name.trim();
        if name.is_empty() || name.chars().count() > 60 || name.chars().any(char::is_control) {
            return Err(invalid("Use a branch name of 1–60 characters."));
        }
        let _guard = self.lock()?;
        self.preflight(index)?;
        let sheet = self.drafts[index].id.to_string();
        let current = self.drafts[index].text.clone();
        let db = &self.history()?.db;
        let tx = sql(db.unchecked_transaction())?;
        sql(tx.execute(
            "INSERT OR IGNORE INTO branches VALUES(?,'Main',?,1)",
            params![sheet, current],
        ))?;
        let other: Option<(String, bool)> = sql(tx
            .query_row(
                "SELECT text,active FROM branches WHERE sheet=? AND name=?",
                params![sheet, name],
                |r| Ok((r.get(0)?, r.get(1)?)),
            )
            .optional())?;
        if create == other.is_some() || matches!(other, Some((_, true))) {
            return Err(invalid(if create {
                "That branch already exists."
            } else {
                "Branch unavailable."
            }));
        }
        sql(tx.execute(
            "UPDATE branches SET text=? WHERE sheet=? AND active=1",
            params![current, sheet],
        ))?;
        if create {
            sql(tx.execute(
                "INSERT INTO branches VALUES(?,?,?,0)",
                params![sheet, name, current],
            ))?;
        }
        sql(tx.commit())?;
        if let Some((text, _)) = other
            && !matches!(self.save_locked(index, &text)?, SaveOutcome::Saved)
        {
            return Err(invalid("Review the draft before switching branches."));
        }
        if let Err(error) = sql(self.history()?.db.execute(
            "UPDATE branches SET active=(name=?) WHERE sheet=?",
            params![name, sheet],
        )) {
            // Keep the active branch paired with its own Markdown on a failed switch.
            if !matches!(self.save_locked(index, &current)?, SaveOutcome::Saved) {
                return Err(invalid(format!(
                    "Branch activation failed. Review conflicting edits. {error}"
                )));
            }
            return Err(error);
        }
        self.checkpoint(index, "Switch branch")?;
        Ok(())
    }

    fn preflight(&mut self, index: usize) -> io::Result<()> {
        self.history()?;
        let d = &self.drafts[index];
        if self.needs_review(index) || read(&d.path)? != d.text {
            return Err(invalid("Review changed drafts before continuing."));
        }
        self.checkpoint(index, "Before edit")
    }

    pub fn record_words(&self, delta: i64) -> io::Result<()> {
        let date = jiff::Zoned::now().date().to_string();
        sql(self.history()?.db.execute("INSERT INTO writing VALUES(?,?) ON CONFLICT(day) DO UPDATE SET words=words+excluded.words",params![date,delta]))?;
        Ok(())
    }
    pub fn writing_days(&self) -> io::Result<Vec<(String, i64)>> {
        let mut q = sql(self
            .history()?
            .db
            .prepare("SELECT day,words FROM writing ORDER BY day DESC LIMIT 7"))?;
        let rows = sql(q.query_map([], |r| Ok((r.get(0)?, r.get(1)?))))?;
        sql(rows.collect())
    }

    pub fn replace_all(
        &mut self,
        search: &str,
        replacement: &str,
        regex: bool,
        apply: bool,
    ) -> io::Result<(usize, usize)> {
        if search.is_empty() {
            return Err(invalid("Enter a search term."));
        }
        let pattern = crate::prose::search_pattern(search, regex)?;
        let mut edits = vec![];
        let mut count = 0;
        for (i, d) in self.drafts.iter().enumerate() {
            let before = count;
            let mut text = String::new();
            let mut end = 0;
            for captures in pattern.captures_iter(&d.text) {
                let m = captures.get(0).unwrap();
                text.push_str(&d.text[end..m.start()]);
                if regex {
                    captures.expand(replacement, &mut text)
                } else {
                    text.push_str(replacement)
                }
                if text.len() > d.text.len() + 16 * 1024 * 1024 {
                    return Err(invalid("Replacement is too large."));
                }
                end = m.end();
                count += 1;
            }
            if count == before {
                continue;
            }
            text.push_str(&d.text[end..]);
            if text != d.text {
                edits.push((i, text))
            }
        }
        if apply {
            let _guard = self.lock()?;
            self.checked_outline()?;
            for (i, _) in &edits {
                self.preflight(*i)?
            }
            for (done, (i, text)) in edits.iter().enumerate() {
                let error = match self.save_locked(*i, text) {
                    Ok(SaveOutcome::Saved) => {
                        if let Err(e) = self.checkpoint(*i, "Replace all") {
                            return Err(invalid(format!(
                                "Saved {} of {} drafts. The last draft was saved but its checkpoint failed. Check Version History. {e}",
                                done + 1,
                                edits.len()
                            )));
                        }
                        continue;
                    }
                    Ok(_) => invalid("Review conflicting edits."),
                    Err(e) => e,
                };
                return Err(invalid(format!(
                    "Stopped after {done} drafts. Check Version History. {error}"
                )));
            }
        }
        Ok((count, edits.len()))
    }
}

#[test]
fn writing_tools() {
    let tmp = tempfile::tempdir().unwrap();
    let mut p = super::tests::book(tmp.path());
    super::tests::write(&mut p, 0, "A 12");
    super::tests::write(&mut p, 1, "B 34");
    assert_eq!(p.replace_all("A", "X", false, false).unwrap(), (1, 1));
    assert_eq!(p.replace_all("^", "X", true, false).unwrap(), (2, 2));
    assert_eq!(p.replace_all("A", "A", false, false).unwrap(), (1, 0));
    p.switch_branch(0, "Short", true).unwrap();
    assert_eq!(
        p.replace_all(r"(\d+)", "[$1]", true, false).unwrap(),
        (2, 2)
    );
    assert_eq!(p.drafts[0].text, "A 12");
    p.replace_all(r"(\d+)", "[$1]", true, true).unwrap();
    p.switch_branch(0, "Main", false).unwrap();
    assert_eq!(p.drafts[0].text, "A 12");
    p.switch_branch(0, "Short", false).unwrap();
    assert_eq!(p.drafts[0].text, "A [12]");
    p.record_words(8).unwrap();
    p.record_words(-2).unwrap();
    assert_eq!(p.writing_days().unwrap()[0].1, 6);
    p.edit_draft(0, crate::DraftEdit::Status(Some("Revised")))
        .unwrap();
    p.edit_draft(0, crate::DraftEdit::MoveTo(1)).unwrap();
    let reopened = Project::open(p.root()).unwrap();
    assert_eq!(reopened.drafts[1].status.as_deref(), Some("Revised"));
    assert_eq!(reopened.drafts[0].text, "B [34]");
}

#[test]
fn replace_checks_every_draft_before_writing() {
    let tmp = tempfile::tempdir().unwrap();
    let mut p = super::tests::book(tmp.path());
    for i in 0..2 {
        super::tests::write(&mut p, i, "old");
    }
    fs::write(&p.drafts[1].path, "external").unwrap();
    assert!(p.replace_all("old", "new", false, true).is_err());
    assert_eq!(read(&p.drafts[0].path).unwrap(), "old");
    assert_eq!(read(&p.drafts[1].path).unwrap(), "external");
    assert!(p.replace_all("(", "", true, true).is_err());
}

#[test]
fn failed_activation_restores_the_active_branch() {
    let tmp = tempfile::tempdir().unwrap();
    let mut p = super::tests::book(tmp.path());
    super::tests::write(&mut p, 0, "original");
    p.switch_branch(0, "Short", true).unwrap();
    super::tests::write(&mut p, 0, "short");
    p.history().unwrap().db.execute_batch("CREATE TEMP TRIGGER fail_activation BEFORE UPDATE OF active ON branches BEGIN SELECT RAISE(ABORT,'activation failed'); END").unwrap();
    assert!(p.switch_branch(0, "Main", false).is_err());
    assert_eq!(read(&p.drafts[0].path).unwrap(), "short");
    assert_eq!(p.drafts[0].text, "short");
    assert!(p.branches(0).unwrap().contains(&("Short".into(), true)));
    p.history()
        .unwrap()
        .db
        .execute_batch("DROP TRIGGER fail_activation")
        .unwrap();
    p.switch_branch(0, "Main", false).unwrap();
    assert_eq!(p.drafts[0].text, "original");
    p.switch_branch(0, "Short", false).unwrap();
    assert_eq!(p.drafts[0].text, "short");
}

#[test]
fn replacement_counts_saved_text_when_checkpoint_fails() {
    let tmp = tempfile::tempdir().unwrap();
    let mut p = super::tests::book(tmp.path());
    for i in 0..2 {
        super::tests::write(&mut p, i, "old");
    }
    p.history().unwrap().db.execute_batch("CREATE TEMP TRIGGER fail_checkpoint BEFORE INSERT ON revisions WHEN NEW.meta LIKE '%Replace all%' BEGIN SELECT RAISE(ABORT,'checkpoint unavailable'); END").unwrap();
    let error = p
        .replace_all("old", "new", false, true)
        .unwrap_err()
        .to_string();
    assert!(
        error.contains("Saved 1 of 2 drafts") && error.contains("checkpoint failed"),
        "{error}"
    );
    assert_eq!(read(&p.drafts[0].path).unwrap(), "new");
    assert_eq!(read(&p.drafts[1].path).unwrap(), "old");
}
