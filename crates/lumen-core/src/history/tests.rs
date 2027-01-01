use super::*;
use crate::Kind;

fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for item in fs::read_dir(from).unwrap() {
        let file = item.unwrap();
        let dest = to.join(file.file_name());
        if file.path().is_dir() {
            copy(&file.path(), &dest);
        } else {
            fs::copy(file.path(), dest).unwrap();
        }
    }
}
pub(super) fn book(root: &Path) -> Project {
    let mut p = Project::create(root, "Book", Kind::Book, "First\nSecond", None).unwrap();
    p.enable_history(&root.join("local")).unwrap();
    p
}
pub(super) fn write(p: &mut Project, i: usize, text: &str) {
    assert!(matches!(p.save_draft(i, text).unwrap(), SaveOutcome::Saved));
    p.checkpoint(i, "Session").unwrap();
}

#[test]
fn divergent_devices_reconcile_after_overwrite_and_resume_review() {
    let t = tempfile::tempdir().unwrap();
    let root = t.path();
    let mut a = book(root);
    write(&mut a, 0, "Shared");
    let folder = root.join("Mac");
    copy(a.root(), &folder);
    let mut b = Project::open_with_history(&folder, &root.join("other")).unwrap();
    write(&mut a, 0, "Windows 🌊");
    write(&mut b, 0, "Mac **text**");
    write(&mut b, 1, "Only on Mac");
    copy(&folder, a.root());
    let mut a = Project::open_with_history(a.root(), &root.join("local")).unwrap();
    assert!(a.needs_review(0));
    assert!(!a.needs_review(1));
    assert_eq!(a.drafts[1].text, "Only on Mac");
    assert!(a.save_draft(0, "Oops").is_err());
    let r = a.review(0, &a.versions(0).unwrap()[0]).unwrap();
    assert_eq!(r.current, "Mac **text**");
    assert_eq!(r.other, "Windows 🌊");
    a.remember_review(&r, "Together").unwrap();
    let mut a = Project::open_with_history(a.root(), &root.join("local")).unwrap();
    let r = a.review(0, &r.revision).unwrap();
    assert_eq!(r.result, "Together");
    a.resolve(0, &r, &r.result, false).unwrap();
    assert!(!a.needs_review(0));
    copy(a.root(), &folder);
    b.check_draft(0).unwrap();
    assert!(!b.needs_review(0));
    assert_eq!(b.drafts[0].text, "Together");
    assert!(!b.publication(None).unwrap().contains("Windows"));
    let previous = b
        .versions(0)
        .unwrap()
        .into_iter()
        .find(|v| v.id == r.revision.id)
        .unwrap();
    let review = b.review(0, &previous).unwrap();
    b.resolve(0, &review, &review.other, false).unwrap();
    assert_eq!(b.drafts[0].text, "Windows 🌊");
}

#[test]
fn interrupted_save_and_missing_sheet_are_recoverable_without_blank_replacement() {
    let t = tempfile::tempdir().unwrap();
    let mut p = book(t.path());
    p.save_draft(0, "Unsynced").unwrap();
    let file = p.drafts[0].path.clone();
    fs::remove_file(&file).unwrap();
    let mut p = Project::open_with_history(p.root(), &t.path().join("local")).unwrap();
    assert!(p.needs_review(0));
    assert!(!file.exists());
    let review = p.review(0, &p.versions(0).unwrap()[0]).unwrap();
    p.resolve(0, &review, "Unsynced", true).unwrap();
    assert_eq!(read(&file).unwrap(), "Unsynced");
    assert!(!p.needs_review(0));
}

#[test]
fn external_write_during_resolution_preserves_all_text() {
    let t = tempfile::tempdir().unwrap();
    let mut p = book(t.path());
    let file = p.drafts[0].path.clone();
    fs::write(&file, "External").unwrap();
    assert!(matches!(
        p.save_draft(0, "My edit").unwrap(),
        SaveOutcome::Conflict
    ));
    assert!(p.writable() && p.needs_review(0));
    write(&mut p, 1, "Still editable");
    let review = p.review(0, &p.versions(0).unwrap()[0]).unwrap();
    fs::write(&file, "Another edit").unwrap();
    assert!(p.resolve(0, &review, "Combined", false).is_err());
    assert_eq!(read(&file).unwrap(), "Another edit");
    let mut p = Project::open_with_history(p.root(), &t.path().join("local")).unwrap();
    p.check_draft(0).unwrap();
    let texts: Vec<_> = p
        .versions(0)
        .unwrap()
        .iter()
        .map(|v| p.review(0, v).unwrap().other)
        .collect();
    for text in ["Combined", "My edit", "External"] {
        assert!(texts.contains(&text.into()));
    }
}

#[test]
fn retention_keeps_both_branches_and_the_latest_local_snapshot() {
    let t = tempfile::tempdir().unwrap();
    let mut p = book(t.path());
    write(&mut p, 0, "Old");
    write(&mut p, 0, "Recent");
    fs::write(&p.drafts[0].path, "Incoming").unwrap();
    p.check_draft(0).unwrap();
    let h = p.history().unwrap();
    h.prune(now() + 90 * DAY, 0).unwrap();
    let versions = p.versions(0).unwrap();
    assert!(
        versions
            .iter()
            .any(|v| p.review(0, v).unwrap().other == "Old")
    );
    let r = p.review(0, &versions[0]).unwrap();
    p.resolve(0, &r, "Combined", true).unwrap();
    p.history().unwrap().prune(now() + 90 * DAY, 0).unwrap();
    let versions = p.versions(0).unwrap();
    assert!(
        versions
            .iter()
            .any(|v| p.review(0, v).unwrap().other == "Recent")
    );
    assert!(
        !versions
            .iter()
            .any(|v| p.review(0, v).unwrap().other == "Old")
    );
}

#[test]
fn metadata_before_body_and_conflict_copy_are_safe() {
    let t = tempfile::tempdir().unwrap();
    let mut a = book(t.path());
    let folder = t.path().join("Other");
    copy(a.root(), &folder);
    let mut b = Project::open_with_history(&folder, &t.path().join("second")).unwrap();
    write(&mut a, 0, "Incoming");
    let sheet = a.drafts[0].id;
    let rev = a.history().unwrap().records(sheet).unwrap().remove(0);
    let shared = PathBuf::from("Revisions").join(sheet.to_string());
    let meta = shared.join(format!("{}.json", rev.id));
    fs::copy(a.root().join(&meta), folder.join(meta)).unwrap();
    b.scan(None).unwrap();
    assert!(b.review_message(0).unwrap().contains("downloading"));
    assert!(b.save_draft(0, "Do not overwrite").is_err());
    write(&mut b, 1, "Unaffected");
    let body = shared.join(format!("{}.txt", rev.id));
    fs::copy(a.root().join(&body), folder.join(body)).unwrap();
    fs::copy(&a.drafts[0].path, &b.drafts[0].path).unwrap();
    b.scan(None).unwrap();
    assert_eq!(b.drafts[0].text, "Incoming");
    assert!(!b.needs_review(0));
    let copy_path = b.drafts[0]
        .path
        .with_file_name(format!("{} (conflicted copy).md", b.drafts[0].file));
    fs::write(&copy_path, "Other device").unwrap();
    b.scan(None).unwrap();
    assert!(b.needs_review(0));
    let review = b.review(0, &b.versions(0).unwrap()[0]).unwrap();
    assert_eq!(review.other, "Other device");
    b.resolve(0, &review, &review.current, true).unwrap();
    b.scan(None).unwrap();
    assert!(!b.needs_review(0));
    assert_eq!(read(&copy_path).unwrap(), "Other device");
}

#[test]
fn journal_failure_leaves_markdown_untouched_and_retries() {
    let t = tempfile::tempdir().unwrap();
    let mut p = book(t.path());
    p.history()
        .unwrap()
        .db
        .execute_batch("PRAGMA query_only=ON")
        .unwrap();
    assert!(p.save_draft(0, "Retry").is_err());
    assert_eq!(read(&p.drafts[0].path).unwrap(), "");
    p.history()
        .unwrap()
        .db
        .execute_batch("PRAGMA query_only=OFF")
        .unwrap();
    write(&mut p, 0, "Retry");
    assert_eq!(read(&p.drafts[0].path).unwrap(), "Retry");
}

#[test]
fn autosave_rolls_forward_and_crash_recovery_keeps_the_latest_edit() {
    let t = tempfile::tempdir().unwrap();
    let mut p = book(t.path());
    p.save_draft(0, "First").unwrap();
    p.save_draft(0, "Latest 🌊").unwrap();
    assert_eq!(
        p.history().unwrap().records(p.drafts[0].id).unwrap().len(),
        1
    );
    fs::write(&p.drafts[0].path, "Replacement").unwrap();
    let reopened = Project::open_with_history(p.root(), &t.path().join("local")).unwrap();
    let r = reopened
        .review(0, &reopened.versions(0).unwrap()[0])
        .unwrap();
    assert_eq!(r.other, "Latest 🌊");
    assert_eq!(r.current, "Replacement");
}

#[test]
fn short_projects_keep_kept_copies_out_of_exports() {
    let t = tempfile::tempdir().unwrap();
    for kind in [Kind::BlogPost, Kind::YoutubeScript] {
        let mut p =
            Project::create(t.path(), &format!("{kind:?}"), kind, "One\nTwo", None).unwrap();
        p.enable_history(&t.path().join("local")).unwrap();
        write(&mut p, 0, "Private 🌊");
        fs::write(&p.drafts[0].path, "Visible").unwrap();
        p.scan(None).unwrap();
        let review = p.review(0, &p.versions(0).unwrap()[0]).unwrap();
        p.resolve(0, &review, &review.current, true).unwrap();
        assert!(
            read(
                &p.root
                    .join(format!("Recovered draft - {}.md", review.revision.id))
            )
            .unwrap()
            .contains("Private")
        );
        assert!(!p.publication(None).unwrap().contains("Private"));
        assert_eq!(p.drafts[0].text, "Visible");
        assert!(!p.needs_review(0));
    }
}

#[test]
fn read_only_fixture_has_no_revision_side_effects() {
    let t = tempfile::tempdir().unwrap();
    let folder = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../fixtures/Book");
    let p = Project::open_with_history(&folder, t.path()).unwrap();
    assert!(!p.writable());
    assert!(fs::read_dir(t.path()).unwrap().next().is_none());
    assert!(!folder.join("Revisions").exists());
}

#[test]
fn checkpoint_arriving_before_markdown_cannot_be_overwritten_by_a_dirty_editor() {
    let t = tempfile::tempdir().unwrap();
    let mut a = book(t.path());
    let folder = t.path().join("Other");
    copy(a.root(), &folder);
    let mut b = Project::open_with_history(&folder, &t.path().join("second")).unwrap();
    write(&mut a, 0, "Incoming");
    copy(&a.root().join("Revisions"), &folder.join("Revisions"));
    assert!(matches!(
        b.save_draft(0, "Local").unwrap(),
        SaveOutcome::Conflict
    ));
    assert_eq!(read(&b.drafts[0].path).unwrap(), "");
    fs::copy(&a.drafts[0].path, &b.drafts[0].path).unwrap();
    b.scan(None).unwrap();
    let r = b.review(0, &b.versions(0).unwrap()[0]).unwrap();
    assert_eq!(r.other, "Local");
    assert_eq!(r.current, "Incoming");
    assert!(r.conflict);
}

#[test]
fn structure_recovery_preserves_additions_and_independent_edits_on_both_devices() {
    use crate::{DraftEdit, OutlineTarget};
    let tmp = tempfile::tempdir().unwrap();
    let root = tmp.path();
    let mut a = book(root);
    a.save_outline(0, OutlineTarget::Premise, "Original")
        .unwrap();
    let other = root.join("Mac");
    copy(a.root(), &other);
    let mut b = Project::open_with_history(&other, &root.join("b")).unwrap();
    a.edit_draft(0, DraftEdit::Rename("Windows")).unwrap();
    a.update_goal(None, Some(250), Some("2028-02-29")).unwrap();
    a.import_draft("Left", "Left draft").unwrap();
    a.save_outline(0, OutlineTarget::Premise, "Left premise")
        .unwrap();
    a.save_outline(0, OutlineTarget::Sheet, "Private synopsis")
        .unwrap();
    b.edit_draft(0, DraftEdit::Rename("Mac")).unwrap();
    b.edit_draft(1, DraftEdit::Rename("Remote change")).unwrap();
    b.import_draft("Right", "Right draft").unwrap();
    b.save_outline(0, OutlineTarget::Premise, "Right premise")
        .unwrap();
    copy(&other, a.root());
    let mut a = Project::open_with_history(a.root(), &root.join("local")).unwrap();
    let review = a.structure_review().unwrap().clone();
    assert!(review.description(&a, true).contains("Windows"));
    assert!(a.add_draft("Blocked").is_err());
    write(&mut a, 0, "Still writing");
    a.resolve_structure(&review, true).unwrap();
    assert_eq!(a.drafts[0].chapter, "Windows");
    assert_eq!(a.drafts[1].chapter, "Remote change");
    assert_eq!(a.goal.deadline().as_deref(), Some("2028-02-29"));
    assert_eq!(a.drafts.len(), 4);
    assert_eq!(a.drafts[2].text, "Left draft");
    assert_eq!(a.drafts[3].text, "Right draft");
    assert_eq!(a.drafts[0].text, "Still writing");
    let outline = a.structure_review().unwrap().clone();
    assert_eq!(outline.filename(), "Outline.json");
    a.resolve_structure(&outline, false).unwrap();
    assert_eq!(a.outline["premise"], "Right premise");
    assert_eq!(
        a.outline[&OutlineTarget::Sheet.key(&a.drafts[0])],
        "Private synopsis"
    );
    assert!(a.structure_review().is_none());
    copy(a.root(), &other);
    let b = Project::open_with_history(&other, &root.join("b")).unwrap();
    assert!(b.structure_review().is_none());
    assert_eq!(b.drafts[0].chapter, "Windows");
    assert_eq!(b.drafts.len(), 4);
}

#[test]
fn structure_review_rejects_changes_during_comparison_and_recognizes_provider_copies() {
    let tmp = tempfile::tempdir().unwrap();
    let mut p = book(tmp.path());
    let file = p.root().join("Manuscript.json");
    let mut book: serde_json::Value = serde_json::from_str(&read(&file).unwrap()).unwrap();
    book["title"] = "Conflict".into();
    fs::write(
        p.root().join("Manuscript (conflicted copy).json"),
        book.to_string(),
    )
    .unwrap();
    p.scan(None).unwrap();
    let review = p.structure_review().unwrap().clone();
    book["title"] = "New change".into();
    fs::write(&file, book.to_string()).unwrap();
    assert!(p.resolve_structure(&review, true).is_err());
    assert_eq!(read(&file).unwrap(), book.to_string());
    p.scan(None).unwrap();
    for _ in 0..2 {
        let r = p.structure_review().unwrap().clone();
        p.resolve_structure(&r, false).unwrap();
    }
    p.scan(None).unwrap();
    assert!(p.structure_review().is_none());
}

#[test]
fn incomplete_structure_checkpoint_blocks_metadata_writes_but_allows_drafting() {
    let tmp = tempfile::tempdir().unwrap();
    let mut a = book(tmp.path());
    let other = tmp.path().join("Other");
    copy(a.root(), &other);
    let mut b = Project::open_with_history(&other, &tmp.path().join("other-local")).unwrap();
    a.edit_draft(0, crate::DraftEdit::Rename("New chapter"))
        .unwrap();
    let key = Uuid::nil();
    let records = a.history().unwrap().records(key).unwrap();
    let latest = tips(&records)[0];
    let dir = PathBuf::from("Revisions").join(key.to_string());
    let meta = dir.join(format!("{}.json", latest.id));
    fs::copy(a.root().join(&meta), b.root().join(&meta)).unwrap();
    b.scan(None).unwrap();
    let review = b.structure_review().unwrap().clone();
    assert!(review.waiting);
    assert!(b.resolve_structure(&review, false).is_err());
    assert!(b.set_word_goal(None, Some(99)).is_err());
    write(&mut b, 0, "Draft while downloading");
    copy(&a.root().join(&dir), &other.join(&dir));
    b.scan(None).unwrap();
    let review = b.structure_review().unwrap().clone();
    assert!(!review.waiting);
    b.resolve_structure(&review, true).unwrap();
    assert_eq!(b.drafts[0].chapter, "New chapter");
    assert_eq!(b.drafts[0].text, "Draft while downloading");
}

#[test]
fn moved_sheet_keeps_concurrent_goal_and_displays_disputed_status() {
    use crate::DraftEdit;
    let tmp = tempfile::tempdir().unwrap();
    let mut a = book(tmp.path());
    write(&mut a, 0, "one two");
    let index = a.split_sheet(0, 4, "Part two").unwrap();
    let id = a.drafts[index].id;
    let other = tmp.path().join("second");
    copy(a.root(), &other);
    let mut b = Project::open_with_history(&other, &tmp.path().join("b")).unwrap();
    let at = a.edit_draft(index, DraftEdit::MoveSheet(2)).unwrap();
    a.edit_draft(at, DraftEdit::Status(Some("Revised")))
        .unwrap();
    b.edit_draft(index, DraftEdit::Status(Some("Draft")))
        .unwrap();
    b.set_word_goal(Some(index), Some(345)).unwrap();
    copy(&other, a.root());
    let mut a = Project::open_with_history(a.root(), &tmp.path().join("local")).unwrap();
    let review = a.structure_review().unwrap().clone();
    assert!(
        review
            .description(&a, false)
            .contains("Part two · Draft · 345 words")
    );
    assert!(
        review
            .description(&a, true)
            .contains("Part two · Revised · 345 words")
    );
    a.resolve_structure(&review, true).unwrap();
    assert_eq!(a.drafts[at].id, id);
    assert_eq!(a.drafts[at].goal.words(), Some(345));
    assert_eq!(a.drafts[at].chapter, "Second");
}
