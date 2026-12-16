use crate::imports::{Session, antigravity::conversation_dir, sources::Contribution};
use rusqlite::{Connection, OpenFlags, config::DbConfig};
use std::{
    collections::HashMap,
    path::{Path, PathBuf},
};

type Targets<'a> = HashMap<&'a str, &'a mut Option<String>>;

pub(super) fn apply(brains: &[PathBuf], parts: &mut [Contribution]) {
    #[cfg(test)]
    tests::LOOKUPS.set(tests::LOOKUPS.get() + 1);
    let mut groups = HashMap::<&Path, Targets>::new();
    for part in parts {
        let ([file], [session]) = (part.files.as_slice(), part.sessions.as_mut_slice()) else {
            continue;
        };
        // Utiliser uniquement le nom du dossier découvert dans le profil autorisé.
        if let Some(conversation) = conversation_dir(&file.path)
            && let Some(brain) = conversation.parent()
            && brains.iter().any(|root| root == brain)
            && let Some(profile) = brain.parent()
            && let Some(id) = conversation.file_name().and_then(|s| s.to_str())
            && id == session.id
        {
            groups
                .entry(profile)
                .or_default()
                .insert(id, &mut session.title);
        }
    }
    for (profile, mut targets) in groups {
        let _ = summaries(&profile.join("conversation_summaries.db"), &mut targets);
        if targets.is_empty() {
            continue;
        }
        let annotations = profile.join("annotations");
        if annotations.symlink_metadata().is_ok_and(|m| m.is_dir()) {
            for (id, slot) in targets {
                *slot = annotation(&annotations.join(format!("{id}.pbtxt")));
            }
        }
    }
}

fn summaries(path: &Path, targets: &mut Targets<'_>) -> Option<()> {
    if !path.symlink_metadata().ok()?.is_file() {
        return None;
    }
    // Une connexion éphémère, sans création de journal ou de mémoire partagée.
    let path = path
        .to_str()?
        .replace('%', "%25")
        .replace('?', "%3F")
        .replace('#', "%23");
    let db = Connection::open_with_flags(
        format!("file:{path}?immutable=1"),
        OpenFlags::SQLITE_OPEN_READ_ONLY
            | OpenFlags::SQLITE_OPEN_URI
            | OpenFlags::SQLITE_OPEN_NOFOLLOW,
    )
    .ok()?;
    db.set_db_config(DbConfig::SQLITE_DBCONFIG_TRUSTED_SCHEMA, false)
        .ok()?;
    db.set_db_config(DbConfig::SQLITE_DBCONFIG_ENABLE_VIEW, false)
        .ok()?;
    // Un seul paramètre lié, même si le profil dépasse la limite de variables SQLite.
    let ids = serde_json::to_string(&targets.keys().collect::<Vec<_>>()).ok()?;
    let mut query = db
        .prepare(
            "SELECT conversation_id, title FROM conversation_summaries
             WHERE conversation_id IN (SELECT value FROM json_each(?1))
               AND typeof(title) = 'text' AND length(CAST(title AS BLOB)) BETWEEN 1 AND 1024",
        )
        .ok()?;
    #[cfg(test)]
    tests::QUERIES.set(tests::QUERIES.get() + 1);
    let mut rows = query.query([ids]).ok()?;
    while let Some(row) = rows.next().ok()? {
        if let Ok(id) = row.get::<_, String>(0)
            && let Ok(raw) = row.get::<_, String>(1)
            && let Some(title) = Session::valid_title(&raw)
            && let Some(slot) = targets.remove(id.as_str())
        {
            *slot = Some(title);
        }
    }
    Some(())
}

fn annotation(path: &Path) -> Option<String> {
    let content = super::metadata(path)?;
    let value = content
        .lines()
        .find_map(|line| line.strip_prefix("title:"))?;
    let title = serde_json::Deserializer::from_str(value)
        .into_iter::<String>()
        .next()?
        .ok()?;
    Session::valid_title(&title)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::imports::{CacheStatus, Fixtures, Harness, Sources, Systems};
    use std::{cell::Cell, env, fs, os::unix::fs::PermissionsExt, process::Command};

    thread_local! {
        pub(super) static LOOKUPS: Cell<usize> = const { Cell::new(0) };
        pub(super) static QUERIES: Cell<usize> = const { Cell::new(0) };
    }

    fn transcript(profile: &Path, id: &str) {
        let file = profile
            .join("brain")
            .join(id)
            .join(".system_generated/logs/transcript.jsonl");
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(file, r#"{"type":"USER_INPUT","text":"PROMPT_PRIVE"}"#).unwrap();
    }

    #[test]
    fn titles_require_detection_and_use_one_query_per_active_profile() {
        if env::var_os("AGENT_REPLAY_TEST_TITLES").is_none() {
            let dir = Fixtures::new();
            fs::create_dir_all(dir.0.join("mnt/c/Users")).unwrap();
            let status = Command::new(env::current_exe().unwrap())
                .args(["--exact", std::thread::current().name().unwrap()])
                .env_clear()
                .env("HOME", dir.0.join("linux #?%"))
                .env("USERPROFILE", dir.0.join("mnt/c/Users/Ada"))
                .env("WSL_INTEROP", "test")
                .env("AGENT_REPLAY_TEST_DRIVES", dir.0.join("mnt"))
                .env("AGENT_REPLAY_TEST_TITLES", "1")
                .status()
                .unwrap();
            assert!(status.success());
            return;
        }
        let home = PathBuf::from(env::var_os("HOME").unwrap());
        let windows = PathBuf::from(env::var_os("USERPROFILE").unwrap());
        fs::create_dir(&home).unwrap();
        fs::create_dir(&windows).unwrap();
        let cli = home.join(".gemini/antigravity-cli");
        let win = windows.join(".gemini/antigravity");
        for id in ["a", "b", "c"] {
            transcript(&cli, id);
        }
        transcript(&win, "windows");
        let db = cli.join("conversation_summaries.db");
        let connection = Connection::open(&db).unwrap();
        connection.execute_batch(
            "CREATE TABLE conversation_summaries(conversation_id TEXT PRIMARY KEY, title TEXT, preview TEXT);
             INSERT INTO conversation_summaries VALUES
             ('a', 'Panier', 'PRIVE'), ('b', 'Paiements', 'PRIVE'),
             ('c', ' ', 'PRIVE'), ('windows', 'Autre profil', ''), ('absent', 'Intrus', '');"
        ).unwrap();
        drop(connection);
        fs::copy(&db, win.join("conversation_summaries.db")).unwrap();
        let empty = home.join(".gemini/antigravity-ide");
        fs::create_dir_all(empty.join("brain")).unwrap();
        fs::copy(&db, empty.join("conversation_summaries.db")).unwrap();
        fs::create_dir(cli.join("annotations")).unwrap();
        fs::write(cli.join("annotations/c.pbtxt"), r#"title:"Commandes""#).unwrap();
        let open = || Sources::default().open(Harness::Antigravity);
        let before = open();
        assert_eq!(before.sessions.len(), 4);
        assert!(before.sessions.iter().all(|s| s.title.is_none()));
        assert_eq!((LOOKUPS.get(), QUERIES.get()), (0, 0));

        let exe = home.join(".local/bin/agy");
        fs::create_dir_all(exe.parent().unwrap()).unwrap();
        fs::write(&exe, "simulation").unwrap();
        fs::set_permissions(&exe, fs::Permissions::from_mode(0o700)).unwrap();
        let explicit =
            Sources::parse(["--antigravity".into(), cli.display().to_string()].into_iter())
                .unwrap()
                .load(Harness::Antigravity);
        assert_eq!(explicit.sessions.len(), 3);
        assert_eq!((LOOKUPS.get(), QUERIES.get()), (0, 0));

        let content = fs::read(&db).unwrap();
        let loaded = open();
        assert_eq!(loaded.installed, Some(Systems::WSL));
        assert_eq!(loaded.cache, CacheStatus::Restored);
        assert_eq!((LOOKUPS.get(), QUERIES.get()), (1, 1));
        assert_eq!(
            loaded
                .sessions
                .iter()
                .map(|s| (s.id.as_str(), s.title.as_deref()))
                .collect::<Vec<_>>(),
            [
                ("a", Some("Panier")),
                ("b", Some("Paiements")),
                ("c", Some("Commandes")),
                ("windows", None)
            ]
        );
        assert_eq!(fs::read(&db).unwrap(), content);
        assert_eq!(fs::read_dir(&cli).unwrap().count(), 3);
        Connection::open(&db)
            .unwrap()
            .execute(
                "UPDATE conversation_summaries SET title = 'Nouveau' WHERE conversation_id = 'a'",
                [],
            )
            .unwrap();
        assert_eq!(open().sessions[0].title.as_deref(), Some("Nouveau"));
        assert_eq!((LOOKUPS.get(), QUERIES.get()), (2, 2));
        fs::set_permissions(&exe, fs::Permissions::from_mode(0o600)).unwrap();
        assert!(open().sessions.iter().all(|s| s.title.is_none()));
        assert_eq!((LOOKUPS.get(), QUERIES.get()), (2, 2));
    }

    #[test]
    fn missing_invalid_or_linked_databases_are_ignored() {
        let dir = Fixtures::new();
        let db = dir.0.join("conversation_summaries.db");
        let mut title = None;
        let mut targets = Targets::from([("a", &mut title)]);
        assert!(summaries(&db, &mut targets).is_none());
        assert!(!db.exists());
        fs::write(&db, "illisible").unwrap();
        assert!(summaries(&db, &mut targets).is_none());
        let outside = dir.0.join("outside.db");
        Connection::open(&outside)
            .unwrap()
            .execute_batch(
                "CREATE TABLE conversation_summaries(conversation_id TEXT, title TEXT);
             INSERT INTO conversation_summaries VALUES ('a', 'Intrus');",
            )
            .unwrap();
        let link = dir.0.join("linked.db");
        std::os::unix::fs::symlink(outside, &link).unwrap();
        assert!(summaries(&link, &mut targets).is_none());
        assert_eq!(QUERIES.get(), 0);
    }
}
