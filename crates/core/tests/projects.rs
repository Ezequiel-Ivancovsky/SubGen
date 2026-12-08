use subsgen_core::*;

#[test]
fn original_language_track_needs_no_translation_model() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = Store::open(dir.path()).unwrap();
    let mut s = fixture(&mut store);
    s.project.target_languages = vec!["en".into()];
    assert!(pipeline::preflight(dir.path(), &s, &ProcessingOptions::default()).ready());
    s.cues[0].source_language = Some("es".into());
    assert!(!pipeline::preflight(dir.path(), &s, &ProcessingOptions::default()).ready());
}

#[test]
fn incremental_translation_preserves_cues_manual_edits_and_revision() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = Store::open(dir.path()).unwrap();
    let s = fixture(&mut store);
    let edited = store
        .edit_cue(&s.project.id, s.cues[0].clone(), Some("es"), Some("Manual"))
        .unwrap();
    let mut incoming = edited.tracks[0].cues[0].clone();
    incoming.text = "Automatic".into();
    incoming.edited = false;
    assert!(store
        .save_translations(&s.project, "es", &[incoming.clone()])
        .is_err());
    store
        .save_translations(&edited.project, "es", &[incoming.clone()])
        .unwrap();
    let loaded = store.load(&s.project.id).unwrap();
    assert_eq!(loaded.cues, edited.cues);
    assert_eq!(loaded.tracks[0].cues[0].text, "Manual");
    store
        .save_translations(&edited.project, "zh", &[incoming])
        .unwrap();
    assert_eq!(store.load(&s.project.id).unwrap().tracks.len(), 2);
}

#[tokio::test]
async fn missing_models_block_before_extraction_or_job_creation() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = Store::open(dir.path()).unwrap();
    let mut s = fixture(&mut store);
    s.cues.clear();
    s.tracks.clear();
    store.save(&s, Some(0)).unwrap();
    let options = ProcessingOptions::default();
    let report = pipeline::preflight(dir.path(), &s, &options);
    assert!(report.missing_models.contains(&options.asr_model));
    assert!(report.missing_models.contains(&options.translation_model));
    let result = pipeline::process(
        dir.path(),
        &s.project.id,
        options,
        tokio_util::sync::CancellationToken::new(),
        &|_, _, _| {},
    )
    .await;
    assert!(result
        .unwrap_err()
        .to_string()
        .contains("Processing cannot start"));
    let db = rusqlite::Connection::open(dir.path().join("projects.sqlite3")).unwrap();
    let jobs: i64 = db
        .query_row("SELECT count(*) FROM jobs", [], |r| r.get(0))
        .unwrap();
    assert_eq!(jobs, 0);
    assert_eq!(store.load(&s.project.id).unwrap().project.status, "ready");
}

#[test]
fn speech_bounds_and_audio_offset_preserve_silent_gaps() {
    let mut first = Cue::new(0, 9000, "First speech");
    let mut second = Cue::new(9000, 20000, "Next speech");
    assert!(subtitles::bound_to_speech(&mut first, 3000, 7000));
    assert!(subtitles::bound_to_speech(&mut second, 11000, 14000));
    let mut cues = vec![];
    subtitles::reconcile(&mut cues, vec![first, second], 28250, 56000, 60000);
    assert_eq!((cues[0].start_ms, cues[0].end_ms), (31250, 35250));
    assert_eq!((cues[1].start_ms, cues[1].end_ms), (39250, 42250));
    let mut outside = Cue::new(0, 1000, "Hallucination before speech");
    assert!(!subtitles::bound_to_speech(&mut outside, 3000, 7000));
}

fn fixture(store: &mut Store) -> ProjectSnapshot {
    let media = store.root.join("source.mp4");
    std::fs::write(&media, b"fixture").unwrap();
    let project = Project {
        id: new_id(),
        title: "Unicode 中文 العربية".into(),
        media_path: media.clone(),
        media_fingerprint: MediaFingerprint::read(&media).unwrap(),
        duration_ms: 10000,
        audio_stream: 1,
        audio_offset_ms: 250,
        source_language: "en".into(),
        target_languages: vec!["es".into()],
        revision: 0,
        created_at: now(),
        updated_at: now(),
        status: "ready".into(),
        output_folder: store.root.clone(),
    };
    let cue = Cue::new(1000, 4000, "Hello world");
    let track = TranslationTrack {
        language: "es".into(),
        cues: vec![Translation {
            cue_id: cue.id.clone(),
            text: "Hola mundo".into(),
            model_id: "m2m100-418m".into(),
            source_revision: 0,
            edited: false,
            stale: false,
        }],
    };
    let snapshot = ProjectSnapshot {
        speakers: vec![],
        speaker_analysis: None,
        project,
        cues: vec![cue],
        tracks: vec![track],
    };
    store.save(&snapshot, None).unwrap();
    snapshot
}

#[test]
fn edit_invalidates_translation_and_rejects_stale_worker() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = Store::open(dir.path()).unwrap();
    let snapshot = fixture(&mut store);
    let mut cue = snapshot.cues[0].clone();
    cue.source_text = "Goodbye world".into();
    let edited = store
        .edit_cue(&snapshot.project.id, cue, None, None)
        .unwrap();
    assert_eq!(edited.project.revision, 1);
    assert!(edited.tracks[0].cues[0].stale);
    assert!(store.save(&snapshot, Some(0)).is_err());
    assert_eq!(
        store.load(&snapshot.project.id).unwrap().cues[0].source_text,
        "Goodbye world"
    );
}
#[test]
fn grouped_translation_is_invalidated_and_active_cache_is_protected() {
    use fs2::FileExt;
    let dir = tempfile::tempdir().unwrap();
    let mut store = Store::open(dir.path()).unwrap();
    let mut s = fixture(&mut store);
    let second = Cue::new(4100, 6000, "and welcome.");
    s.tracks[0].cues.push(Translation {
        cue_id: second.id.clone(),
        text: "bienvenidos".into(),
        model_id: "m2m100-418m".into(),
        source_revision: 0,
        edited: false,
        stale: false,
    });
    s.cues.push(second);
    store.save(&s, Some(0)).unwrap();
    let mut cue = s.cues[0].clone();
    cue.source_text = "Good evening".into();
    let edited = store.edit_cue(&s.project.id, cue, None, None).unwrap();
    assert!(edited.tracks[0].cues.iter().all(|t| t.stale));
    let lock = std::fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(dir.path().join("processing.lock"))
        .unwrap();
    lock.lock_exclusive().unwrap();
    assert!(store.clear_cache(&s.project.id).is_err());
    assert!(store.remove(&s.project.id, true, false).is_err());
    drop(lock);
    store.clear_cache(&s.project.id).unwrap();
    store
        .job(
            "test-job",
            &s.project.id,
            1,
            "finished",
            "failed",
            Some("private subtitle text"),
        )
        .unwrap();
    let log = std::fs::read_to_string(dir.path().join("diagnostics.jsonl")).unwrap();
    assert!(log.contains("test-job") && !log.contains("private subtitle text"));
}
#[test]
fn undo_redo_survives_reopen_and_new_edit_clears_redo() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = Store::open(dir.path()).unwrap();
    let snapshot = fixture(&mut store);
    let mut cue = snapshot.cues[0].clone();
    cue.source_text = "Edited".into();
    store
        .edit_cue(&snapshot.project.id, cue, None, None)
        .unwrap();
    drop(store);
    let mut store = Store::open(dir.path()).unwrap();
    let undone = store.undo_redo(&snapshot.project.id, false).unwrap();
    assert_eq!(undone.cues[0].source_text, "Hello world");
    assert!(!undone.tracks[0].cues[0].stale);
    assert_eq!(
        store.undo_redo(&snapshot.project.id, true).unwrap().cues[0].source_text,
        "Edited"
    );
    let mut undone = store.undo_redo(&snapshot.project.id, false).unwrap();
    undone.cues[0].source_text = "Different edit".into();
    store
        .edit_cue(&snapshot.project.id, undone.cues.remove(0), None, None)
        .unwrap();
    assert!(store.undo_redo(&snapshot.project.id, true).is_err());
}
#[test]
fn failed_edit_is_atomic_and_manual_translation_is_independent() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = Store::open(dir.path()).unwrap();
    let s = fixture(&mut store);
    let mut invalid = s.cues[0].clone();
    invalid.end_ms = 20000;
    assert!(store.edit_cue(&s.project.id, invalid, None, None).is_err());
    assert_eq!(store.load(&s.project.id).unwrap().project.revision, 0);
    let edited = store
        .edit_cue(
            &s.project.id,
            s.cues[0].clone(),
            Some("es"),
            Some("Mi traducción"),
        )
        .unwrap();
    assert_eq!(edited.cues[0].source_text, "Hello world");
    assert!(edited.tracks[0].cues[0].edited);
    assert!(!edited.tracks[0].cues[0].stale);
}
#[test]
fn cache_removal_keeps_edits_and_project_removal_keeps_source() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = Store::open(dir.path()).unwrap();
    let s = fixture(&mut store);
    let artifact = store.cache(&s.project.id).unwrap().join("audio.wav");
    std::fs::write(&artifact, b"audio").unwrap();
    store
        .set_checkpoint(&s.project.id, "audio", &artifact)
        .unwrap();
    store.clear_cache(&s.project.id).unwrap();
    assert!(!artifact.exists());
    assert_eq!(store.load(&s.project.id).unwrap().cues.len(), 1);
    store.remove(&s.project.id, true, false).unwrap();
    assert!(s.project.media_path.exists());
    assert!(store.list("").unwrap().is_empty());
}
#[test]
fn backup_is_consistent_with_wal() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = Store::open(dir.path()).unwrap();
    let s = fixture(&mut store);
    let backup = dir.path().join("backup.sqlite3");
    store.backup(&backup).unwrap();
    let conn = rusqlite::Connection::open(&backup).unwrap();
    let title: String = conn
        .query_row(
            "SELECT title FROM projects WHERE id=?1",
            [&s.project.id],
            |r| r.get(0),
        )
        .unwrap();
    assert_eq!(title, s.project.title);
    assert!(store.backup(&backup).is_err());
}
#[test]
fn protocol_rejects_other_job_and_revision() {
    use subsgen_core::protocol::*;
    let r = JobRequest {
        version: PROTOCOL_VERSION,
        job_id: new_id(),
        project_id: new_id(),
        revision: 3,
        task: WorkerTask::Capabilities,
    };
    let mut e = r.event(EventPayload::Cancelled);
    assert!(r.accepts(&e));
    e.revision = 4;
    assert!(!r.accepts(&e));
    e.revision = 3;
    e.job_id = new_id();
    assert!(!r.accepts(&e));
}

#[test]
fn migration_keeps_project_and_creates_consistent_backup() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = Store::open(dir.path()).unwrap();
    let snapshot = fixture(&mut store);
    drop(store);
    let db = rusqlite::Connection::open(dir.path().join("projects.sqlite3")).unwrap();
    db.execute_batch("ALTER TABLE jobs DROP COLUMN options; DROP TABLE speakers; DROP TABLE speaker_analysis; PRAGMA user_version=1;")
        .unwrap();
    drop(db);
    let upgraded = Store::open(dir.path()).unwrap();
    assert_eq!(
        upgraded.load(&snapshot.project.id).unwrap().cues,
        snapshot.cues
    );
    let files = std::fs::read_dir(dir.path().join("backups"))
        .unwrap()
        .collect::<Vec<_>>();
    assert_eq!(files.len(), 1);
    let backup = rusqlite::Connection::open(files[0].as_ref().unwrap().path()).unwrap();
    let version: u32 = backup
        .pragma_query_value(None, "user_version", |r| r.get(0))
        .unwrap();
    assert_eq!(version, 1);
}

#[test]
fn speakers_persist_rename_undo_and_manual_overlap_assignment() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = Store::open(dir.path()).unwrap();
    let mut s = fixture(&mut store);
    let id = s.project.id.clone();
    let c = &s.cues[0];
    s.speaker_analysis = Some(SpeakerAnalysis {
        model_id: "nemotron-3-diarization".into(),
        cache_key: "fixture".into(),
        turns: vec![
            SpeakerTurn {
                speaker_id: "speaker-1".into(),
                start_ms: c.start_ms,
                end_ms: c.end_ms,
            },
            SpeakerTurn {
                speaker_id: "speaker-2".into(),
                start_ms: c.start_ms,
                end_ms: c.end_ms,
            },
        ],
    });
    subsgen_core::nemotron::assign_speakers(&mut s);
    assert_eq!(s.cues[0].speaker_ids.len(), 2);
    store.save(&s, Some(s.project.revision)).unwrap();
    let renamed = store
        .rename_speaker(&id, "speaker-1", "María — مريم")
        .unwrap();
    assert_eq!(renamed.speakers[0].label, "María — مريم");
    assert!(!renamed.tracks[0].cues[0].stale);
    assert_eq!(
        store.undo_redo(&id, false).unwrap().speakers[0].label,
        "Speaker 1"
    );
    assert_eq!(
        store.undo_redo(&id, true).unwrap().speakers[0].label,
        "María — مريم"
    );
    let mut cue = renamed.cues[0].clone();
    cue.speaker_ids = vec!["speaker-2".into()];
    cue.speakers_edited = true;
    let mut edited = store.edit_cue(&id, cue, None, None).unwrap();
    subsgen_core::nemotron::assign_speakers(&mut edited);
    assert_eq!(edited.cues[0].speaker_ids, vec!["speaker-2"]);
    assert!(!edited.tracks[0].cues[0].stale);
    drop(store);
    let mut store = Store::open(dir.path()).unwrap();
    let reopened = store.load(&id).unwrap();
    assert_eq!(reopened.speakers[0].label, "María — مريم");
    assert_eq!(reopened.speaker_analysis.unwrap().turns.len(), 2);
    assert!(store.rename_speaker(&id, "speaker-1", "\n").is_err());
    assert_eq!(store.load(&id).unwrap().speakers[0].label, "María — مريم");
    let mut bad = store.load(&id).unwrap().cues[0].clone();
    bad.speaker_ids = vec!["other-project".into()];
    assert!(store.edit_cue(&id, bad, None, None).is_err());
}

#[test]
fn legacy_snapshot_defaults_and_v2_database_migrate() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = Store::open(dir.path()).unwrap();
    let s = fixture(&mut store);
    let id = s.project.id.clone();
    let mut legacy = serde_json::to_value(&s).unwrap();
    legacy.as_object_mut().unwrap().remove("speakers");
    legacy.as_object_mut().unwrap().remove("speaker_analysis");
    for cue in legacy["cues"].as_array_mut().unwrap() {
        cue.as_object_mut().unwrap().remove("speaker_ids");
        cue.as_object_mut().unwrap().remove("speakers_edited");
    }
    let old: ProjectSnapshot = serde_json::from_value(legacy).unwrap();
    assert!(old.speakers.is_empty());
    assert!(!old.cues[0].speakers_edited);
    drop(store);
    let db = rusqlite::Connection::open(dir.path().join("projects.sqlite3")).unwrap();
    db.execute_batch("DROP TABLE speakers; DROP TABLE speaker_analysis; PRAGMA user_version=2;")
        .unwrap();
    drop(db);
    let store = Store::open(dir.path()).unwrap();
    assert_eq!(store.load(&id).unwrap().cues, s.cues);
    assert!(std::fs::read_dir(dir.path().join("backups"))
        .unwrap()
        .next()
        .is_some());
}

#[test]
fn nemotron_language_ranges_respect_video_offset_and_merge_equal_languages() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = Store::open(dir.path()).unwrap();
    let mut s = fixture(&mut store);
    s.project.audio_offset_ms = 500;
    s.cues = vec![Cue::new(1500, 2500, "Hola"), Cue::new(2500, 3500, "Hola")];
    for cue in &mut s.cues {
        cue.source_language = Some("es".into());
    }
    assert_eq!(
        nemotron::language_ranges(&s, 0, 4000),
        vec![
            (0, 1000, "en".into()),
            (1000, 3000, "es".into()),
            (3000, 4000, "en".into())
        ]
    );
    assert_eq!(
        nemotron::language_ranges(&s, 1500, 2800),
        vec![(1500, 2800, "es".into())]
    );
}

#[test]
fn parakeet_preflight_validates_languages_without_requiring_vad() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = Store::open(dir.path()).unwrap();
    let mut s = fixture(&mut store);
    s.cues.clear();
    s.tracks.clear();
    s.project.target_languages = vec![];
    // Register fake Parakeet TDT & CTC files matching manifest sizes is heavy,
    // so create minimal local manifests with matching tiny weights in models/.
    for (id, langs) in [
        ("parakeet-tdt-0-6b-v3", vec!["en", "es", "fr"]),
        ("parakeet-ctc-1-1b", vec!["en"]),
    ] {
        let folder = dir.path().join("models").join(id);
        std::fs::create_dir_all(&folder).unwrap();
        let file = format!("{id}.gguf");
        std::fs::write(folder.join(&file), b"gguf").unwrap();
        let desc = models::ModelDescriptor {
            id: id.into(),
            name: id.into(),
            family: "nemotron".into(),
            revision: "rev".into(),
            license: "CC-BY-4.0".into(),
            languages: langs.into_iter().map(String::from).collect(),
            min_memory_bytes: 100,
            files: vec![models::ModelFile {
                path: file,
                url: "https://example.com/model.gguf".into(),
                size_bytes: 4,
                sha256: "0".repeat(64),
            }],
        };
        models::write_json(&folder.join("manifest.json"), &desc).unwrap();
    }
    // Parakeet TDT allows auto when not translating, rejects unsupported language,
    // and never lists silero-vad as missing.
    s.project.source_language = "auto".into();
    let tdt_opts = ProcessingOptions {
        asr_model: "parakeet-tdt-0-6b-v3".into(),
        ..Default::default()
    };
    let report = pipeline::preflight(dir.path(), &s, &tdt_opts);
    assert!(!report.missing_models.contains(&"silero-vad".to_owned()));
    assert!(!report.errors.iter().any(|e| e.contains("spoken language")));

    s.project.source_language = "he".into();
    let report_he = pipeline::preflight(dir.path(), &s, &tdt_opts);
    assert!(report_he.errors.iter().any(|e| e.contains("he")));

    // Parakeet CTC allows auto and en, rejects es.
    let ctc_opts = ProcessingOptions {
        asr_model: "parakeet-ctc-1-1b".into(),
        ..Default::default()
    };
    s.project.source_language = "auto".into();
    let report_ctc_auto = pipeline::preflight(dir.path(), &s, &ctc_opts);
    assert!(!report_ctc_auto.errors.iter().any(|e| e.contains("English")));

    s.project.source_language = "es".into();
    let report_ctc_es = pipeline::preflight(dir.path(), &s, &ctc_opts);
    assert!(report_ctc_es.errors.iter().any(|e| e.contains("English")));
}

#[test]
fn studio_cue_ops_find_replace_import_and_model_remove() {
    let dir = tempfile::tempdir().unwrap();
    let mut store = Store::open(dir.path()).unwrap();
    let mut s = fixture(&mut store);
    s.project.duration_ms = 60_000;
    s.cues = vec![
        Cue::new(1000, 5000, "Dude I cane straight here"),
        Cue::new(6000, 9000, "Cane back later"),
    ];
    s.tracks.clear();
    store.save(&s, Some(s.project.revision)).unwrap();
    let id = s.project.id.clone();

    // Split cue 0 at 3000ms
    let (s, second_id) = store.split_cue(&id, &s.cues[0].id, Some(3000)).unwrap();
    assert_eq!(s.cues.len(), 3);
    assert_eq!(s.cues[0].end_ms, 3000);
    assert_eq!(s.cues[1].start_ms, 3000);
    assert_eq!(s.cues[1].id, second_id);

    // Merge cues 0 and 1 back together
    let s = store.merge_cues(&id, &s.cues[0].id).unwrap();
    assert_eq!(s.cues.len(), 2);
    assert_eq!(s.cues[0].start_ms, 1000);
    assert_eq!(s.cues[0].end_ms, 5000);

    // Insert and delete cue
    let (s, new_id) = store.insert_cue(&id, 5100, 5800, "Inserted line").unwrap();
    assert_eq!(s.cues.len(), 3);
    assert_eq!(s.cues[1].id, new_id);
    let s = store.delete_cue(&id, &new_id).unwrap();
    assert_eq!(s.cues.len(), 2);

    // Shift cues by +500ms
    let (s, shifted) = store.shift_cues(&id, 500, None).unwrap();
    assert_eq!(shifted, 2);
    assert_eq!(s.cues[0].start_ms, 1500);
    assert_eq!(s.cues[1].end_ms, 9500);

    // Case-insensitive Find & Replace ("cane" -> "came")
    let (s, replaced) = store
        .find_replace(&id, "cane", "came", Some("source"), false)
        .unwrap();
    assert_eq!(replaced, 2);
    assert!(s.cues[0].source_text.contains("came"));
    assert!(s.cues[1].source_text.contains("came"));

    // Undo restores previous text
    let undone = store.undo_redo(&id, false).unwrap();
    assert!(undone.cues[0].source_text.contains("cane"));

    // Import subtitles with ASS speaker colors
    let imported = vec![subtitles::Subtitle {
        start_ms: 2000,
        end_ms: 4500,
        text: "Imported dialogue".into(),
        speaker: Some("Alice".into()),
        color: Some("#FFE066".into()),
    }];
    let (s, count) = store.import_subtitles(&id, imported, None).unwrap();
    assert_eq!(count, 1);
    assert_eq!(s.cues.len(), 1);
    assert_eq!(s.speakers.len(), 1);
    assert_eq!(s.speakers[0].color.as_deref(), Some("#FFE066"));

    // Model disk usage & remove
    let mdir = dir.path().join("models").join("demo-model");
    std::fs::create_dir_all(&mdir).unwrap();
    std::fs::write(mdir.join("weights.bin"), vec![0u8; 4096]).unwrap();
    assert_eq!(
        models::disk_usage(&dir.path().join("models"), "demo-model"),
        4096
    );
    models::remove(&dir.path().join("models"), "demo-model").unwrap();
    assert_eq!(
        models::disk_usage(&dir.path().join("models"), "demo-model"),
        0
    );
}
