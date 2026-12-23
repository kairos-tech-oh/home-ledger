//! Undo from the history, end to end: the edit goes through the outbox to
//! the source of truth, and is taken back from another machine.

use crate::commands::{apply_value, shown, sync};
use crate::state::AppState;
use crate::views::{history_of, history_undo};
use ledger_config::{Config, Places, Settings, StoreConfig};
use serde_json::json;
use std::path::{Path, PathBuf};
use std::sync::Arc;

fn machine(root: &Path, name: &str, primary: &Path) -> AppState {
    let places = Places {
        config_file: root.join(name).join("config.json"),
        data_dir: root.join(name).join("data"),
    };
    places
        .save_config(&Config {
            stores: vec![StoreConfig {
                id: "s".into(),
                label: "s".into(),
                settings: Settings::Local {
                    path: primary.to_path_buf(),
                },
                accept_risk: false,
            }],
            device: name.into(),
            setup_complete: true,
            ..Config::default()
        })
        .unwrap();
    AppState::open(
        places,
        Arc::new(ledger_config::secrets::InMemory::default()),
        false,
        || None,
    )
    .unwrap()
}

fn shared(root: &Path) -> PathBuf {
    let dir = root.join("shared");
    std::fs::create_dir_all(&dir).unwrap();
    dir.join("ledger.json")
}

async fn entry_for(state: &AppState, action: &str, name: &str) -> crate::views::HistoryEntry {
    history_of(state)
        .await
        .entries
        .into_iter()
        .find(|e| e.action == action && e.name == name && !e.undoes)
        .unwrap_or_else(|| panic!("no {action} of {name} in the history"))
}

#[tokio::test]
async fn a_goal_made_on_one_machine_is_undone_from_another() {
    let root = tempfile::tempdir().unwrap();
    let primary = shared(root.path());
    let laptop = machine(root.path(), "Laptop", &primary);
    let pc = machine(root.path(), "PC", &primary);

    apply_value(
        &laptop,
        json!({ "op": "set", "kind": "goal", "record": { "name": "Roof" } }),
    )
    .await
    .unwrap()
    .expect("made");
    sync(&laptop).await.unwrap();
    assert_eq!(shown(&pc).await.unwrap().ledger.goals.len(), 1);

    // The create kept its id through the outbox, so the other machine's
    // undo names the record that is really there.
    let made = entry_for(&pc, "Create", "Roof").await;
    assert_eq!(made.undo, "ready", "{}", made.undo_blocked);
    history_undo(&pc, made.id.clone()).await.expect("undone");
    sync(&pc).await.unwrap();
    assert!(shown(&laptop).await.unwrap().ledger.goals.is_empty());

    let made = entry_for(&pc, "Create", "Roof").await;
    assert_eq!(made.undo, "undone");
    let twice = history_undo(&pc, made.id)
        .await
        .err()
        .expect("refused")
        .to_string();
    assert!(twice.contains("undone already"), "{twice}");
    assert!(history_of(&pc).await.entries.iter().any(|e| e.undoes));
}

#[tokio::test]
async fn an_edit_overtaken_by_a_later_one_cannot_be_undone() {
    let root = tempfile::tempdir().unwrap();
    let primary = shared(root.path());
    let laptop = machine(root.path(), "Laptop", &primary);

    apply_value(
        &laptop,
        json!({ "op": "set", "kind": "goal", "record": { "name": "Roof" } }),
    )
    .await
    .unwrap();
    let id = shown(&laptop).await.unwrap().ledger.goals[0].id.clone();
    for notes in ["first", "second"] {
        apply_value(
            &laptop,
            json!({ "op": "set", "kind": "goal", "id": id, "record": { "notes": notes } }),
        )
        .await
        .unwrap();
    }

    // Picked by what each changed: edits in one second share a timestamp, so
    // their order in the history is not theirs to keep.
    let entries = history_of(&laptop).await.entries;
    let edit = |to: &str| {
        entries
            .iter()
            .find(|e| e.action == "Update" && e.changes.iter().any(|c| c.ends_with(to)))
            .unwrap_or_else(|| panic!("no edit to {to}"))
    };
    let (first, second) = (edit("→ first"), edit("→ second"));
    assert_eq!(second.undo, "ready", "{}", second.undo_blocked);
    assert_eq!(first.undo, "changed");
    assert!(first.undo_blocked.contains("changed since"));
    let refused = history_undo(&laptop, first.id.clone())
        .await
        .err()
        .expect("refused")
        .to_string();
    assert!(refused.contains("changed since"), "{refused}");

    history_undo(&laptop, second.id.clone())
        .await
        .expect("the newest undoes");
    assert_eq!(shown(&laptop).await.unwrap().ledger.goals[0].notes, "first");
}
