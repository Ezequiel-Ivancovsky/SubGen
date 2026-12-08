use crate::domain::*;
use anyhow::{bail, ensure, Context, Result};
use rusqlite::{params, Connection, OptionalExtension};
use std::io::Write;
use std::path::{Path, PathBuf};

pub struct Store {
    connection: Connection,
    pub root: PathBuf,
}
impl Store {
    fn idle_guard(&self) -> Result<std::fs::File> {
        use fs2::FileExt;
        let lock = std::fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(self.root.join("processing.lock"))?;
        lock.try_lock_exclusive()
            .context("Cancel the active processing job before changing its files")?;
        Ok(lock)
    }
    pub fn default_root() -> Result<PathBuf> {
        if let Some(p) = std::env::var_os("SUBSGEN_DATA_DIR") {
            return Ok(p.into());
        }
        Ok(directories::ProjectDirs::from("app", "SubsGen", "SubsGen")
            .context("Cannot locate application data directory")?
            .data_local_dir()
            .to_owned())
    }
    pub fn open(root: impl AsRef<Path>) -> Result<Self> {
        let root = root.as_ref().to_owned();
        std::fs::create_dir_all(root.join("cache"))?;
        std::fs::create_dir_all(root.join("models"))?;
        let connection = Connection::open(root.join("projects.sqlite3"))?;
        connection.busy_timeout(std::time::Duration::from_secs(5))?;
        connection.pragma_update(None, "journal_mode", "WAL")?;
        connection.pragma_update(None, "foreign_keys", "ON")?;
        let version: u32 = connection.pragma_query_value(None, "user_version", |r| r.get(0))?;
        ensure!(
            version <= 4,
            "Database was created by a newer SubsGen version"
        );
        if version == 0 {
            connection.execute_batch("BEGIN IMMEDIATE;
                CREATE TABLE projects(id TEXT PRIMARY KEY, title TEXT NOT NULL, updated_at TEXT NOT NULL, revision INTEGER NOT NULL, data TEXT NOT NULL);
                CREATE TABLE cues(id TEXT PRIMARY KEY, project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE, sort_order INTEGER NOT NULL, data TEXT NOT NULL);
                CREATE TABLE translations(project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE, cue_id TEXT NOT NULL REFERENCES cues(id) ON DELETE CASCADE, language TEXT NOT NULL, data TEXT NOT NULL, PRIMARY KEY(cue_id,language));
                CREATE TABLE jobs(id TEXT PRIMARY KEY, project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE, stage TEXT NOT NULL, state TEXT NOT NULL, revision INTEGER NOT NULL, progress REAL NOT NULL DEFAULT 0, error TEXT, updated_at TEXT NOT NULL);
                CREATE TABLE checkpoints(project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE, cache_key TEXT NOT NULL, artifact TEXT NOT NULL, PRIMARY KEY(project_id,cache_key));
                CREATE TABLE exports(id TEXT PRIMARY KEY, project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE, file_path TEXT NOT NULL, data TEXT NOT NULL, created_at TEXT NOT NULL);
                CREATE TABLE models(model_id TEXT PRIMARY KEY, data TEXT NOT NULL);
                CREATE TABLE edits(id INTEGER PRIMARY KEY, project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE, before_json TEXT NOT NULL, after_json TEXT NOT NULL, undone INTEGER NOT NULL DEFAULT 0);
                PRAGMA user_version=1; COMMIT;")?;
        }
        if version < 2 {
            if version == 1 {
                let backups = root.join("backups");
                std::fs::create_dir_all(&backups)?;
                let path = backups.join(format!(
                    "before-v2-{}.sqlite3",
                    chrono::Utc::now().format("%Y%m%d-%H%M%S-%f")
                ));
                connection.backup(rusqlite::DatabaseName::Main, &path, None)?;
                let mut files = std::fs::read_dir(&backups)?
                    .filter_map(|e| e.ok())
                    .map(|e| e.path())
                    .filter(|p| p.extension().is_some_and(|e| e == "sqlite3"))
                    .collect::<Vec<_>>();
                files.sort();
                let remove_count = files.len().saturating_sub(3);
                for file in files.into_iter().take(remove_count) {
                    std::fs::remove_file(file)?;
                }
            }
            connection.execute_batch("BEGIN IMMEDIATE; ALTER TABLE jobs ADD COLUMN options TEXT NOT NULL DEFAULT '{}'; PRAGMA user_version=2; COMMIT;")?;
        }
        if version < 3 {
            if version == 2 {
                let backups = root.join("backups");
                std::fs::create_dir_all(&backups)?;
                connection.backup(
                    rusqlite::DatabaseName::Main,
                    backups.join(format!("before-v3-{}.sqlite3", new_id())),
                    None,
                )?;
            }
            connection.execute_batch("BEGIN IMMEDIATE;
                CREATE TABLE speakers(project_id TEXT NOT NULL REFERENCES projects(id) ON DELETE CASCADE, id TEXT NOT NULL, label TEXT NOT NULL, PRIMARY KEY(project_id,id));
                CREATE TABLE speaker_analysis(project_id TEXT PRIMARY KEY REFERENCES projects(id) ON DELETE CASCADE, data TEXT NOT NULL);
                PRAGMA user_version=3; COMMIT;")?;
        }
        if version < 4 {
            connection.execute_batch(
                "BEGIN IMMEDIATE;
                ALTER TABLE speakers ADD COLUMN color TEXT;
                PRAGMA user_version=4; COMMIT;",
            )?;
        }
        let store = Self { connection, root };
        for model in crate::models::installed(&store.root.join("models"))? {
            store.connection.execute(
                "INSERT OR REPLACE INTO models VALUES(?1,?2)",
                params![model.id, serde_json::to_string(&model)?],
            )?;
        }
        Ok(store)
    }
    pub fn job_options(&self, id: &str, options: &ProcessingOptions) -> Result<()> {
        self.connection.execute(
            "UPDATE jobs SET options=?1 WHERE id=?2",
            params![serde_json::to_string(options)?, id],
        )?;
        Ok(())
    }
    pub fn job_progress(&self, id: &str, stage: &str, fraction: f64) -> Result<()> {
        self.connection.execute(
            "UPDATE jobs SET stage=?1,progress=?2,updated_at=?3 WHERE id=?4",
            params![stage, fraction.clamp(0., 1.), now(), id],
        )?;
        Ok(())
    }
    pub fn recover_jobs(&self) -> Result<()> {
        use fs2::FileExt;
        let lock = std::fs::OpenOptions::new()
            .create(true)
            .truncate(false)
            .write(true)
            .open(self.root.join("processing.lock"))?;
        if lock.try_lock_exclusive().is_err() {
            return Ok(());
        }
        self.connection.execute(
            "UPDATE jobs SET state='interrupted' WHERE state='running'",
            [],
        )?;
        Ok(())
    }
    pub fn record_processing_history(
        &self,
        before: &ProjectSnapshot,
        after: &ProjectSnapshot,
    ) -> Result<()> {
        self.connection
            .execute_batch("SAVEPOINT processing_history")?;
        let result = (|| -> Result<()> {
            self.connection.execute(
                "DELETE FROM edits WHERE project_id=?1",
                [&before.project.id],
            )?;
            self.connection.execute(
                "INSERT INTO edits(project_id,before_json,after_json) VALUES(?1,?2,?3)",
                params![
                    before.project.id,
                    serde_json::to_string(before)?,
                    serde_json::to_string(after)?
                ],
            )?;
            Ok(())
        })();
        match result {
            Ok(()) => self
                .connection
                .execute_batch("RELEASE processing_history")?,
            Err(e) => {
                self.connection
                    .execute_batch("ROLLBACK TO processing_history; RELEASE processing_history")?;
                return Err(e);
            }
        }
        Ok(())
    }
    pub fn cache(&self, id: &str) -> Result<PathBuf> {
        uuid::Uuid::parse_str(id).context("Invalid project ID")?;
        let p = self.root.join("cache").join(id);
        std::fs::create_dir_all(&p)?;
        Ok(p)
    }
    pub fn list(&self, search: &str) -> Result<Vec<Project>> {
        let mut q = self
            .connection
            .prepare("SELECT data FROM projects WHERE title LIKE ?1 ORDER BY updated_at DESC")?;
        let rows = q.query_map([format!("%{search}%")], |r| r.get::<_, String>(0))?;
        rows.map(|r| Ok(serde_json::from_str(&r?)?)).collect()
    }
    pub fn load(&self, id: &str) -> Result<ProjectSnapshot> {
        let json: String = self
            .connection
            .query_row("SELECT data FROM projects WHERE id=?1", [id], |r| r.get(0))
            .context("Project not found")?;
        let project: Project = serde_json::from_str(&json)?;
        let mut q = self
            .connection
            .prepare("SELECT data FROM cues WHERE project_id=?1 ORDER BY sort_order")?;
        let cues = q
            .query_map([id], |r| r.get::<_, String>(0))?
            .map(|r| Ok(serde_json::from_str(&r?)?))
            .collect::<Result<Vec<Cue>>>()?;
        let mut q = self
            .connection
            .prepare("SELECT language,data FROM translations WHERE project_id=?1")?;
        let mut tracks = std::collections::BTreeMap::<String, Vec<Translation>>::new();
        for row in q.query_map([id], |r| {
            Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))
        })? {
            let (language, data) = row?;
            tracks
                .entry(language)
                .or_default()
                .push(serde_json::from_str(&data)?);
        }
        let speakers = self
            .connection
            .prepare("SELECT id,label,color FROM speakers WHERE project_id=?1 ORDER BY id")?
            .query_map([id], |r| {
                Ok(Speaker {
                    id: r.get(0)?,
                    label: r.get(1)?,
                    color: r.get(2)?,
                })
            })?
            .collect::<rusqlite::Result<Vec<_>>>()?;
        let analysis: Option<String> = self
            .connection
            .query_row(
                "SELECT data FROM speaker_analysis WHERE project_id=?1",
                [id],
                |r| r.get(0),
            )
            .optional()?;
        let speaker_analysis = analysis.map(|s| serde_json::from_str(&s)).transpose()?;
        Ok(ProjectSnapshot {
            speakers,
            speaker_analysis,
            project,
            cues,
            tracks: tracks
                .into_iter()
                .map(|(language, cues)| TranslationTrack { language, cues })
                .collect(),
        })
    }
    pub fn save(
        &mut self,
        snapshot: &ProjectSnapshot,
        expected_revision: Option<u64>,
    ) -> Result<()> {
        let tx = self.connection.savepoint()?;
        let current: Option<u64> = tx
            .query_row(
                "SELECT revision FROM projects WHERE id=?1",
                [&snapshot.project.id],
                |r| r.get(0),
            )
            .optional()?;
        if let Some(expected) = expected_revision {
            ensure!(
                current == Some(expected),
                "Project changed while the job was running; stale results were not applied"
            );
        }
        let p = &snapshot.project;
        tx.execute("INSERT INTO projects VALUES(?1,?2,?3,?4,?5) ON CONFLICT(id) DO UPDATE SET title=excluded.title,updated_at=excluded.updated_at,revision=excluded.revision,data=excluded.data", params![p.id,p.title,p.updated_at,p.revision,serde_json::to_string(p)?])?;
        tx.execute("DELETE FROM speakers WHERE project_id=?1", [&p.id])?;
        for speaker in &snapshot.speakers {
            ensure!(
                !speaker.label.trim().is_empty()
                    && speaker.label.chars().count() <= 80
                    && !speaker.label.chars().any(char::is_control),
                "Speaker names must contain 1–80 printable characters"
            );
            let normalized_color = speaker
                .color
                .as_deref()
                .filter(|c| !c.trim().is_empty())
                .map(normalize_hex_color)
                .transpose()?;
            tx.execute(
                "INSERT INTO speakers(project_id,id,label,color) VALUES(?1,?2,?3,?4)",
                params![p.id, speaker.id, speaker.label, normalized_color],
            )?;
        }
        tx.execute("DELETE FROM speaker_analysis WHERE project_id=?1", [&p.id])?;
        if let Some(analysis) = &snapshot.speaker_analysis {
            for turn in &analysis.turns {
                ensure!(
                    turn.start_ms >= 0
                        && turn.end_ms > turn.start_ms
                        && turn.end_ms <= p.duration_ms
                        && snapshot.speakers.iter().any(|s| s.id == turn.speaker_id),
                    "Invalid speaker turn"
                );
            }
            tx.execute(
                "INSERT INTO speaker_analysis VALUES(?1,?2)",
                params![p.id, serde_json::to_string(analysis)?],
            )?;
        }
        tx.execute("DELETE FROM cues WHERE project_id=?1", [&p.id])?;
        for (i, c) in snapshot.cues.iter().enumerate() {
            c.validate(p.duration_ms)?;
            ensure!(
                c.speaker_ids
                    .iter()
                    .all(|id| snapshot.speakers.iter().any(|s| &s.id == id)),
                "Unknown speaker assigned to cue"
            );
            tx.execute(
                "INSERT INTO cues VALUES(?1,?2,?3,?4)",
                params![c.id, p.id, i, serde_json::to_string(c)?],
            )?;
        }
        for t in &snapshot.tracks {
            for c in &t.cues {
                tx.execute(
                    "INSERT INTO translations VALUES(?1,?2,?3,?4)",
                    params![p.id, c.cue_id, t.language, serde_json::to_string(c)?],
                )?;
            }
        }
        tx.commit()?;
        Ok(())
    }
    /// Commit only newly completed translations; preserve source cues and edits.
    pub fn save_translations(
        &mut self,
        project: &Project,
        language: &str,
        translations: &[Translation],
    ) -> Result<()> {
        let tx = self.connection.savepoint()?;
        let revision: u64 = tx.query_row(
            "SELECT revision FROM projects WHERE id=?1",
            [&project.id],
            |r| r.get(0),
        )?;
        ensure!(
            revision == project.revision,
            "Project changed while processing; stale translations rejected"
        );
        for translation in translations {
            let owner: String = tx.query_row(
                "SELECT project_id FROM cues WHERE id=?1",
                [&translation.cue_id],
                |r| r.get(0),
            )?;
            ensure!(
                owner == project.id,
                "Translation belongs to another project"
            );
            tx.execute("INSERT INTO translations VALUES(?1,?2,?3,?4) ON CONFLICT(cue_id,language) DO UPDATE SET data=excluded.data WHERE json_extract(translations.data,'$.edited')=0", params![project.id,translation.cue_id,language,serde_json::to_string(translation)?])?;
        }
        tx.execute(
            "UPDATE projects SET updated_at=?2,data=?3 WHERE id=?1",
            params![
                project.id,
                project.updated_at,
                serde_json::to_string(project)?
            ],
        )?;
        tx.commit()?;
        Ok(())
    }

    pub fn edit_cue(
        &mut self,
        id: &str,
        cue: Cue,
        language: Option<&str>,
        translated: Option<&str>,
    ) -> Result<ProjectSnapshot> {
        let before = self.load(id)?;
        let mut after = before.clone();
        cue.validate(after.project.duration_ms)?;
        let index = after
            .cues
            .iter()
            .position(|c| c.id == cue.id)
            .context("Cue not found")?;
        let source_changed = after.cues[index].source_text != cue.source_text
            || after.cues[index].source_language != cue.source_language;
        let cue_id = cue.id.clone();
        after.cues[index] = Cue {
            edited: true,
            ..cue
        };
        after.project.revision += 1;
        after.project.updated_at = now();
        if source_changed {
            // Translation uses sentence groups, so changing one cue also
            // invalidates neighboring cues translated with the same context.
            let mut affected = vec![cue_id.clone()];
            for cues in [&before.cues, &after.cues] {
                for group in crate::subtitles::translation_groups(cues) {
                    if group.iter().any(|i| cues[*i].id == cue_id) {
                        affected.extend(group.into_iter().map(|i| cues[i].id.clone()));
                    }
                }
            }
            for track in &mut after.tracks {
                for t in &mut track.cues {
                    if affected.contains(&t.cue_id) {
                        t.stale = true;
                    }
                }
            }
        }
        if let (Some(lang), Some(text)) = (language, translated) {
            validate_language(lang)?;
            let track_index = match after.tracks.iter().position(|t| t.language == lang) {
                Some(i) => i,
                None => {
                    after.tracks.push(TranslationTrack {
                        language: lang.into(),
                        cues: vec![],
                    });
                    after.tracks.len() - 1
                }
            };
            let track = &mut after.tracks[track_index];
            track.cues.retain(|t| t.cue_id != cue_id);
            track.cues.push(Translation {
                cue_id,
                text: text.into(),
                model_id: "manual".into(),
                source_revision: after.project.revision,
                edited: true,
                stale: false,
            });
        }
        crate::nemotron::assign_speakers(&mut after);
        // The edit history and snapshot commit are one transaction via a savepoint.
        self.connection.execute_batch("SAVEPOINT cue_edit")?;
        let result = (|| -> Result<()> {
            self.save(&after, Some(before.project.revision))?;
            self.connection
                .execute("DELETE FROM edits WHERE project_id=?1 AND undone=1", [id])?;
            self.connection.execute(
                "INSERT INTO edits(project_id,before_json,after_json) VALUES(?1,?2,?3)",
                params![
                    id,
                    serde_json::to_string(&before)?,
                    serde_json::to_string(&after)?
                ],
            )?;
            Ok(())
        })();
        match result {
            Ok(()) => self.connection.execute_batch("RELEASE cue_edit")?,
            Err(e) => {
                self.connection
                    .execute_batch("ROLLBACK TO cue_edit; RELEASE cue_edit")?;
                return Err(e);
            }
        }
        Ok(after)
    }
    pub fn rename_speaker(
        &mut self,
        id: &str,
        speaker_id: &str,
        label: &str,
    ) -> Result<ProjectSnapshot> {
        let _guard = self.idle_guard()?;
        let before = self.load(id)?;
        let mut after = before.clone();
        let speaker = after
            .speakers
            .iter_mut()
            .find(|s| s.id == speaker_id)
            .context("Speaker not found")?;
        speaker.label = label.trim().into();
        after.project.revision += 1;
        after.project.updated_at = now();
        self.connection.execute_batch("SAVEPOINT speaker_edit")?;
        let result = (|| -> Result<()> {
            self.save(&after, Some(before.project.revision))?;
            self.connection
                .execute("DELETE FROM edits WHERE project_id=?1 AND undone=1", [id])?;
            self.connection.execute(
                "INSERT INTO edits(project_id,before_json,after_json) VALUES(?1,?2,?3)",
                params![
                    id,
                    serde_json::to_string(&before)?,
                    serde_json::to_string(&after)?
                ],
            )?;
            Ok(())
        })();
        match result {
            Ok(()) => self.connection.execute_batch("RELEASE speaker_edit")?,
            Err(e) => {
                self.connection
                    .execute_batch("ROLLBACK TO speaker_edit; RELEASE speaker_edit")?;
                return Err(e);
            }
        }
        Ok(after)
    }
    pub fn set_speaker_color(
        &mut self,
        id: &str,
        speaker_id: &str,
        color: Option<&str>,
    ) -> Result<ProjectSnapshot> {
        let _guard = self.idle_guard()?;
        let before = self.load(id)?;
        let mut after = before.clone();
        let speaker = after
            .speakers
            .iter_mut()
            .find(|s| s.id == speaker_id)
            .context("Speaker not found")?;
        speaker.color = color
            .map(str::trim)
            .filter(|c| !c.is_empty())
            .map(normalize_hex_color)
            .transpose()?;
        after.project.revision += 1;
        after.project.updated_at = now();
        self.connection.execute_batch("SAVEPOINT speaker_color")?;
        let result = (|| -> Result<()> {
            self.save(&after, Some(before.project.revision))?;
            self.connection
                .execute("DELETE FROM edits WHERE project_id=?1 AND undone=1", [id])?;
            self.connection.execute(
                "INSERT INTO edits(project_id,before_json,after_json) VALUES(?1,?2,?3)",
                params![
                    id,
                    serde_json::to_string(&before)?,
                    serde_json::to_string(&after)?
                ],
            )?;
            Ok(())
        })();
        match result {
            Ok(()) => self.connection.execute_batch("RELEASE speaker_color")?,
            Err(e) => {
                self.connection
                    .execute_batch("ROLLBACK TO speaker_color; RELEASE speaker_color")?;
                return Err(e);
            }
        }
        Ok(after)
    }
    fn commit_snapshot_edit(
        &mut self,
        before: &ProjectSnapshot,
        after: &mut ProjectSnapshot,
    ) -> Result<()> {
        let id = before.project.id.clone();
        after.project.revision = before.project.revision + 1;
        after.project.updated_at = now();
        self.connection.execute_batch("SAVEPOINT studio_edit")?;
        let result = (|| -> Result<()> {
            self.save(after, Some(before.project.revision))?;
            self.connection
                .execute("DELETE FROM edits WHERE project_id=?1 AND undone=1", [&id])?;
            self.connection.execute(
                "INSERT INTO edits(project_id,before_json,after_json) VALUES(?1,?2,?3)",
                params![
                    &id,
                    serde_json::to_string(before)?,
                    serde_json::to_string(after)?
                ],
            )?;
            Ok(())
        })();
        match result {
            Ok(()) => self.connection.execute_batch("RELEASE studio_edit")?,
            Err(e) => {
                self.connection
                    .execute_batch("ROLLBACK TO studio_edit; RELEASE studio_edit")?;
                return Err(e);
            }
        }
        Ok(())
    }
    pub fn split_cue(
        &mut self,
        id: &str,
        cue_id: &str,
        split_ms: Option<i64>,
    ) -> Result<(ProjectSnapshot, String)> {
        let _guard = self.idle_guard()?;
        let before = self.load(id)?;
        let mut after = before.clone();
        let index = after
            .cues
            .iter()
            .position(|c| c.id == cue_id)
            .context("Cue not found")?;
        let orig = after.cues[index].clone();
        ensure!(
            orig.end_ms - orig.start_ms >= 200,
            "Cue is too short to split (minimum 200 ms)"
        );
        let pivot = split_ms
            .filter(|&t| t >= orig.start_ms + 100 && t <= orig.end_ms - 100)
            .unwrap_or((orig.start_ms + orig.end_ms) / 2);
        let mut first = orig.clone();
        first.end_ms = pivot;
        first.edited = true;
        let mut second = Cue {
            id: new_id(),
            start_ms: pivot,
            end_ms: orig.end_ms,
            source_text: String::new(),
            source_language: orig.source_language.clone(),
            confidence: orig.confidence,
            low_confidence_words: orig.low_confidence_words.clone(),
            warnings: vec![],
            edited: true,
            speaker_ids: orig.speaker_ids.clone(),
            speakers_edited: orig.speakers_edited,
        };
        let parts = crate::subtitles::distribute_translation(
            &orig.source_text.replace('\n', " "),
            &[&first, &second],
        );
        first.source_text = parts
            .first()
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| orig.source_text.clone());
        second.source_text = parts
            .get(1)
            .map(|s| s.trim().to_string())
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| orig.source_text.clone());
        crate::subtitles::annotate(&mut first);
        crate::subtitles::annotate(&mut second);
        let second_id = second.id.clone();
        after.cues[index] = first.clone();
        after.cues.insert(index + 1, second.clone());
        for track in &mut after.tracks {
            if let Some(pos) = track.cues.iter().position(|t| t.cue_id == orig.id) {
                let tr = track.cues[pos].clone();
                let tparts = crate::subtitles::distribute_translation(
                    &tr.text.replace('\n', " "),
                    &[&first, &second],
                );
                track.cues[pos].text = tparts
                    .first()
                    .map(|s| s.trim().to_string())
                    .filter(|s| !s.is_empty())
                    .unwrap_or_else(|| tr.text.clone());
                track.cues[pos].stale = true;
                track.cues.push(Translation {
                    cue_id: second_id.clone(),
                    text: tparts
                        .get(1)
                        .map(|s| s.trim().to_string())
                        .filter(|s| !s.is_empty())
                        .unwrap_or(tr.text),
                    model_id: tr.model_id,
                    source_revision: before.project.revision + 1,
                    edited: false,
                    stale: true,
                });
            }
        }
        self.commit_snapshot_edit(&before, &mut after)?;
        Ok((after, second_id))
    }
    pub fn merge_cues(&mut self, id: &str, cue_id: &str) -> Result<ProjectSnapshot> {
        let _guard = self.idle_guard()?;
        let before = self.load(id)?;
        let mut after = before.clone();
        let index = after
            .cues
            .iter()
            .position(|c| c.id == cue_id)
            .context("Cue not found")?;
        ensure!(
            index + 1 < after.cues.len(),
            "Select a cue that has a following cue to merge with"
        );
        let second = after.cues.remove(index + 1);
        let first = &mut after.cues[index];
        first.end_ms = first.end_ms.max(second.end_ms);
        let combined = format!(
            "{} {}",
            first.source_text.replace('\n', " ").trim(),
            second.source_text.replace('\n', " ").trim()
        );
        first.source_text = crate::subtitles::wrap_text(combined.trim(), 42);
        first.confidence = match (first.confidence, second.confidence) {
            (Some(a), Some(b)) => Some(a.min(b)),
            (a, b) => a.or(b),
        };
        for w in second.low_confidence_words {
            if !first.low_confidence_words.contains(&w) {
                first.low_confidence_words.push(w);
            }
        }
        for sid in second.speaker_ids {
            if !first.speaker_ids.contains(&sid) {
                first.speaker_ids.push(sid);
            }
        }
        first.speakers_edited = first.speakers_edited || second.speakers_edited;
        first.edited = true;
        crate::subtitles::annotate(first);
        let first_id = first.id.clone();
        for track in &mut after.tracks {
            let second_tr = track
                .cues
                .iter()
                .position(|t| t.cue_id == second.id)
                .map(|p| track.cues.remove(p));
            if let Some(first_tr) = track.cues.iter_mut().find(|t| t.cue_id == first_id) {
                if let Some(s_tr) = second_tr {
                    let joined = format!(
                        "{} {}",
                        first_tr.text.replace('\n', " ").trim(),
                        s_tr.text.replace('\n', " ").trim()
                    );
                    first_tr.text = crate::subtitles::wrap_text(joined.trim(), 42);
                }
                first_tr.stale = true;
            } else if let Some(mut s_tr) = second_tr {
                s_tr.cue_id = first_id.clone();
                s_tr.stale = true;
                track.cues.push(s_tr);
            }
        }
        self.commit_snapshot_edit(&before, &mut after)?;
        Ok(after)
    }
    pub fn insert_cue(
        &mut self,
        id: &str,
        start_ms: i64,
        end_ms: i64,
        text: &str,
    ) -> Result<(ProjectSnapshot, String)> {
        let _guard = self.idle_guard()?;
        let before = self.load(id)?;
        let mut after = before.clone();
        let dur = after.project.duration_ms;
        ensure!(dur >= 100, "Video duration is too short");
        let start = start_ms.clamp(0, (dur - 100).max(0));
        let end = end_ms.clamp((start + 100).min(dur), dur);
        ensure!(end > start, "Invalid cue timing");
        let body = if text.trim().is_empty() {
            "New subtitle"
        } else {
            text.trim()
        };
        let mut cue = Cue::new(start, end, body);
        cue.edited = true;
        crate::subtitles::annotate(&mut cue);
        let cue_id = cue.id.clone();
        let pos = after
            .cues
            .iter()
            .position(|c| c.start_ms > start)
            .unwrap_or(after.cues.len());
        after.cues.insert(pos, cue);
        if after.project.status == "imported" {
            after.project.status = "transcribed".into();
        }
        self.commit_snapshot_edit(&before, &mut after)?;
        Ok((after, cue_id))
    }
    pub fn delete_cue(&mut self, id: &str, cue_id: &str) -> Result<ProjectSnapshot> {
        let _guard = self.idle_guard()?;
        let before = self.load(id)?;
        let mut after = before.clone();
        let pos = after
            .cues
            .iter()
            .position(|c| c.id == cue_id)
            .context("Cue not found")?;
        after.cues.remove(pos);
        for track in &mut after.tracks {
            track.cues.retain(|t| t.cue_id != cue_id);
        }
        self.commit_snapshot_edit(&before, &mut after)?;
        Ok(after)
    }
    pub fn shift_cues(
        &mut self,
        id: &str,
        delta_ms: i64,
        from_ms: Option<i64>,
    ) -> Result<(ProjectSnapshot, usize)> {
        let _guard = self.idle_guard()?;
        ensure!(delta_ms != 0, "Shift offset must be non-zero");
        let before = self.load(id)?;
        let mut after = before.clone();
        let dur = after.project.duration_ms;
        let mut shifted = 0usize;
        for cue in &mut after.cues {
            if from_ms.is_some_and(|f| cue.start_ms < f) {
                continue;
            }
            let mut s = (cue.start_ms + delta_ms).clamp(0, (dur - 100).max(0));
            let mut e = (cue.end_ms + delta_ms).clamp(100.min(dur), dur);
            if e <= s {
                e = (s + 100).min(dur);
                if e <= s {
                    s = (e - 100).max(0);
                }
            }
            cue.start_ms = s;
            cue.end_ms = e;
            cue.edited = true;
            crate::subtitles::annotate(cue);
            shifted += 1;
        }
        if shifted == 0 {
            return Ok((before, 0));
        }
        after.cues.sort_by_key(|c| c.start_ms);
        if let Some(analysis) = after.speaker_analysis.as_mut() {
            analysis.turns.retain_mut(|turn| {
                if from_ms.is_some_and(|f| turn.start_ms < f) {
                    return true;
                }
                let s = (turn.start_ms + delta_ms).clamp(0, dur);
                let e = (turn.end_ms + delta_ms).clamp(0, dur);
                if e > s {
                    turn.start_ms = s;
                    turn.end_ms = e;
                    true
                } else {
                    false
                }
            });
        }
        self.commit_snapshot_edit(&before, &mut after)?;
        Ok((after, shifted))
    }
    pub fn find_replace(
        &mut self,
        id: &str,
        find: &str,
        replace: &str,
        language: Option<&str>,
        case_sensitive: bool,
    ) -> Result<(ProjectSnapshot, usize)> {
        let _guard = self.idle_guard()?;
        ensure!(!find.is_empty(), "Search text cannot be empty");
        let before = self.load(id)?;
        let mut after = before.clone();
        let mut total = 0usize;
        let target_lang = language.filter(|l| !l.is_empty() && *l != "source");
        if let Some(lang) = target_lang {
            let track = after
                .tracks
                .iter_mut()
                .find(|t| t.language == lang)
                .context("Translation track not found")?;
            for tr in &mut track.cues {
                let (next, count) = replace_text(&tr.text, find, replace, case_sensitive);
                if count > 0 {
                    tr.text = next;
                    tr.edited = true;
                    tr.stale = false;
                    total += count;
                }
            }
        } else {
            let mut modified_ids = Vec::new();
            for cue in &mut after.cues {
                let (next, count) = replace_text(&cue.source_text, find, replace, case_sensitive);
                if count > 0 {
                    cue.source_text = next;
                    cue.edited = true;
                    crate::subtitles::annotate(cue);
                    modified_ids.push(cue.id.clone());
                    total += count;
                }
            }
            if !modified_ids.is_empty() {
                for track in &mut after.tracks {
                    for tr in &mut track.cues {
                        if modified_ids.contains(&tr.cue_id) {
                            tr.stale = true;
                        }
                    }
                }
            }
        }
        if total == 0 {
            return Ok((before, 0));
        }
        self.commit_snapshot_edit(&before, &mut after)?;
        Ok((after, total))
    }
    pub fn import_subtitles(
        &mut self,
        id: &str,
        imported: Vec<crate::subtitles::Subtitle>,
        target_language: Option<&str>,
    ) -> Result<(ProjectSnapshot, usize)> {
        let _guard = self.idle_guard()?;
        ensure!(!imported.is_empty(), "No subtitles found to import");
        let before = self.load(id)?;
        let mut after = before.clone();
        let dur = after.project.duration_ms;
        let target_lang = target_language.filter(|l| !l.is_empty() && *l != "source");
        if let Some(lang) = target_lang {
            validate_language(lang)?;
            ensure!(
                !after.cues.is_empty(),
                "Import or transcribe original subtitles before importing a translation track"
            );
            let mut tr_cues = Vec::with_capacity(after.cues.len());
            for (i, cue) in after.cues.iter().enumerate() {
                // Match by greatest temporal overlap; fall back to same index when counts match.
                let matched = imported
                    .iter()
                    .filter_map(|sub| {
                        let overlap = cue.end_ms.min(sub.end_ms) - cue.start_ms.max(sub.start_ms);
                        (overlap > 0).then_some((overlap, sub))
                    })
                    .max_by_key(|(ov, _)| *ov)
                    .map(|(_, sub)| sub)
                    .or_else(|| (imported.len() == after.cues.len()).then(|| &imported[i]));
                if let Some(sub) = matched {
                    tr_cues.push(Translation {
                        cue_id: cue.id.clone(),
                        text: sub.text.trim().to_string(),
                        model_id: "imported".into(),
                        source_revision: before.project.revision + 1,
                        edited: true,
                        stale: false,
                    });
                }
            }
            let count = tr_cues.len();
            ensure!(
                count > 0,
                "Imported subtitles did not overlap any existing cue timings"
            );
            if !after.project.target_languages.iter().any(|l| l == lang) {
                after.project.target_languages.push(lang.to_string());
            }
            after.tracks.retain(|t| t.language != lang);
            after.tracks.push(TranslationTrack {
                language: lang.to_string(),
                cues: tr_cues,
            });
            after.project.status = "ready".into();
            self.commit_snapshot_edit(&before, &mut after)?;
            return Ok((after, count));
        }

        // Import as primary source subtitle track
        let mut new_cues = Vec::with_capacity(imported.len());
        let mut new_speakers: Vec<Speaker> = Vec::new();
        for sub in imported {
            let start = sub.start_ms.clamp(0, dur);
            let end = sub.end_ms.clamp(0, dur);
            if end <= start || sub.text.trim().is_empty() {
                continue;
            }
            let mut cue = Cue::new(start, end, sub.text.trim());
            cue.edited = true;
            if let Some(label) = sub
                .speaker
                .as_deref()
                .map(str::trim)
                .filter(|s| !s.is_empty())
            {
                let sp_id =
                    if let Some(existing) = new_speakers.iter_mut().find(|s| s.label == label) {
                        if existing.color.is_none() {
                            existing.color = sub.color.clone();
                        }
                        existing.id.clone()
                    } else {
                        let sid = format!("speaker-{}", new_speakers.len() + 1);
                        new_speakers.push(Speaker {
                            id: sid.clone(),
                            label: label.to_string(),
                            color: sub.color.clone(),
                        });
                        sid
                    };
                cue.speaker_ids.push(sp_id);
                cue.speakers_edited = true;
            }
            crate::subtitles::annotate(&mut cue);
            new_cues.push(cue);
        }
        ensure!(
            !new_cues.is_empty(),
            "No imported subtitles fell within the video duration"
        );
        new_cues.sort_by_key(|c| c.start_ms);
        let count = new_cues.len();
        after.cues = new_cues;
        after.tracks.clear();
        if !new_speakers.is_empty() {
            after.speakers = new_speakers;
            after.speaker_analysis = None;
        }
        after.project.status = "transcribed".into();
        self.commit_snapshot_edit(&before, &mut after)?;
        Ok((after, count))
    }
    pub fn undo_redo(&mut self, id: &str, redo: bool) -> Result<ProjectSnapshot> {
        let sql = if redo {
            "SELECT id,after_json FROM edits WHERE project_id=?1 AND undone=1 ORDER BY id ASC LIMIT 1"
        } else {
            "SELECT id,before_json FROM edits WHERE project_id=?1 AND undone=0 ORDER BY id DESC LIMIT 1"
        };
        let row: Option<(i64, String)> = self
            .connection
            .query_row(sql, [id], |r| Ok((r.get(0)?, r.get(1)?)))
            .optional()?;
        let Some((edit_id, json)) = row else {
            bail!("Nothing to {}", if redo { "redo" } else { "undo" })
        };
        let current = self.load(id)?;
        let mut snapshot: ProjectSnapshot = serde_json::from_str(&json)?;
        snapshot.project.revision = current.project.revision + 1;
        snapshot.project.updated_at = now();
        self.connection.execute_batch("SAVEPOINT history_edit")?;
        let result = (|| -> Result<()> {
            self.save(&snapshot, Some(current.project.revision))?;
            self.connection.execute(
                "UPDATE edits SET undone=?1 WHERE id=?2",
                params![!redo, edit_id],
            )?;
            Ok(())
        })();
        match result {
            Ok(()) => self.connection.execute_batch("RELEASE history_edit")?,
            Err(error) => {
                self.connection
                    .execute_batch("ROLLBACK TO history_edit; RELEASE history_edit")?;
                return Err(error);
            }
        }
        Ok(snapshot)
    }
    pub fn clear_edit_history(&self, id: &str) -> Result<()> {
        self.connection
            .execute("DELETE FROM edits WHERE project_id=?1", [id])?;
        Ok(())
    }
    pub fn checkpoint(&self, project: &str, key: &str) -> Result<Option<PathBuf>> {
        let p: Option<String> = self
            .connection
            .query_row(
                "SELECT artifact FROM checkpoints WHERE project_id=?1 AND cache_key=?2",
                params![project, key],
                |r| r.get(0),
            )
            .optional()?;
        Ok(p.map(PathBuf::from).filter(|p| p.is_file()))
    }
    pub fn set_checkpoint(&self, project: &str, key: &str, path: &Path) -> Result<()> {
        self.connection.execute(
            "INSERT OR REPLACE INTO checkpoints VALUES(?1,?2,?3)",
            params![project, key, path.to_string_lossy()],
        )?;
        Ok(())
    }
    pub fn set_checkpoints(&mut self, project: &str, entries: &[(&str, &Path)]) -> Result<()> {
        if entries.is_empty() {
            return Ok(());
        }
        let tx = self.connection.savepoint()?;
        for (key, path) in entries {
            tx.execute(
                "INSERT OR REPLACE INTO checkpoints VALUES(?1,?2,?3)",
                params![project, key, path.to_string_lossy()],
            )?;
        }
        tx.commit()?;
        Ok(())
    }
    pub fn job(
        &self,
        id: &str,
        project: &str,
        revision: u64,
        stage: &str,
        state: &str,
        error: Option<&str>,
    ) -> Result<()> {
        self.connection.execute("INSERT INTO jobs(id,project_id,stage,state,revision,error,updated_at) VALUES(?1,?2,?3,?4,?5,?6,?7) ON CONFLICT(id) DO UPDATE SET stage=excluded.stage,state=excluded.state,error=excluded.error,updated_at=excluded.updated_at", params![id,project,stage,state,revision,error,now()])?;
        // Diagnostics deliberately exclude native error text, media paths and
        // subtitle content. Logging failure must not lose completed work.
        let _ = (|| -> Result<()> {
            use fs2::FileExt;
            let guard = std::fs::OpenOptions::new()
                .create(true)
                .truncate(false)
                .write(true)
                .open(self.root.join("diagnostics.lock"))?;
            guard.lock_exclusive()?;
            let path = self.root.join("diagnostics.jsonl");
            if path.metadata().is_ok_and(|m| m.len() > 2_000_000) {
                let previous = self.root.join("diagnostics.previous.jsonl");
                if previous.exists() {
                    std::fs::remove_file(&previous)?;
                }
                std::fs::rename(&path, previous)?;
            }
            let mut output = std::fs::OpenOptions::new()
                .create(true)
                .append(true)
                .open(path)?;
            writeln!(
                output,
                "{}",
                serde_json::json!({"time":now(),"job":id,"stage":stage,"state":state,"failed":error.is_some()})
            )?;
            Ok(())
        })();
        Ok(())
    }
    pub fn record_export(&self, project: &str, path: &Path, data: &str) -> Result<()> {
        self.connection.execute(
            "INSERT INTO exports VALUES(?1,?2,?3,?4,?5)",
            params![new_id(), project, path.to_string_lossy(), data, now()],
        )?;
        Ok(())
    }
    pub fn backup(&self, path: &Path) -> Result<()> {
        ensure!(!path.exists(), "Backup destination already exists");
        self.connection
            .backup(rusqlite::DatabaseName::Main, path, None)?;
        Ok(())
    }
    pub fn clear_cache(&self, id: &str) -> Result<()> {
        let _guard = self.idle_guard()?;
        self.clear_cache_inner(id)
    }
    fn clear_cache_inner(&self, id: &str) -> Result<()> {
        let path = self.cache(id)?;
        if path.exists() {
            std::fs::remove_dir_all(path)?;
        }
        self.connection
            .execute("DELETE FROM checkpoints WHERE project_id=?1", [id])?;
        Ok(())
    }
    pub fn remove(&self, id: &str, cache: bool, exports: bool) -> Result<()> {
        let _guard = self.idle_guard()?;
        let snapshot = self.load(id)?;
        if exports {
            let mut q = self
                .connection
                .prepare("SELECT file_path FROM exports WHERE project_id=?1")?;
            for row in q.query_map([id], |r| r.get::<_, String>(0))? {
                let p = PathBuf::from(row?);
                // Refuse even accidentally recorded paths to the source media.
                if p.exists()
                    && p.canonicalize()?
                        != snapshot
                            .project
                            .media_path
                            .canonicalize()
                            .unwrap_or(snapshot.project.media_path.clone())
                {
                    std::fs::remove_file(p)?;
                }
            }
        }
        if cache {
            self.clear_cache_inner(id)?;
        }
        self.connection
            .execute("DELETE FROM projects WHERE id=?1", [id])?;
        Ok(())
    }
    pub fn relink(&mut self, id: &str, path: &Path, info: &MediaInfo) -> Result<ProjectSnapshot> {
        let _guard = self.idle_guard()?;
        let mut s = self.load(id)?;
        let revision = s.project.revision;
        ensure!(
            s.cues.iter().all(|c| c.end_ms <= info.duration_ms),
            "Replacement video is shorter than existing subtitles"
        );
        let audio = info
            .audio_streams
            .first()
            .context("Replacement video has no audio")?;
        if s.project.media_fingerprint != MediaFingerprint::read(path)? {
            s.speaker_analysis = None;
            s.speakers.clear();
            for cue in &mut s.cues {
                cue.speaker_ids.clear();
                cue.speakers_edited = false;
            }
        }
        s.project.media_path = path.canonicalize()?;
        s.project.media_fingerprint = MediaFingerprint::read(path)?;
        s.project.duration_ms = info.duration_ms;
        s.project.audio_stream = audio.index;
        s.project.audio_offset_ms = audio.start_ms;
        s.project.revision += 1;
        s.project.updated_at = now();
        s.project.status = "relinked_review_required".into();
        self.clear_cache_inner(id)?;
        self.save(&s, Some(revision))?;
        self.clear_edit_history(id)?;
        Ok(s)
    }
}

fn replace_text(haystack: &str, needle: &str, repl: &str, case_sensitive: bool) -> (String, usize) {
    if needle.is_empty() {
        return (haystack.to_string(), 0);
    }
    if case_sensitive {
        let count = haystack.matches(needle).count();
        if count == 0 {
            return (haystack.to_string(), 0);
        }
        return (haystack.replace(needle, repl), count);
    }
    // Unicode-safe case-insensitive replacement scanning char-by-char.
    let needle_lower: Vec<char> = needle.to_lowercase().chars().collect();
    if needle_lower.is_empty() {
        return (haystack.to_string(), 0);
    }
    let hay_chars: Vec<(usize, char)> = haystack.char_indices().collect();
    let mut out = String::with_capacity(haystack.len());
    let mut i = 0;
    let mut count = 0;
    while i < hay_chars.len() {
        let mut matched_len = None;
        let mut k = 0;
        let mut j = i;
        while k < needle_lower.len() && j < hay_chars.len() {
            let mut lc = hay_chars[j].1.to_lowercase();
            let mut ok = true;
            for ch in lc.by_ref() {
                if k >= needle_lower.len() || ch != needle_lower[k] {
                    ok = false;
                    break;
                }
                k += 1;
            }
            if !ok {
                break;
            }
            j += 1;
        }
        if k == needle_lower.len() {
            matched_len = Some(j - i);
        }
        if let Some(len) = matched_len {
            out.push_str(repl);
            i += len;
            count += 1;
        } else {
            out.push(hay_chars[i].1);
            i += 1;
        }
    }
    (out, count)
}
