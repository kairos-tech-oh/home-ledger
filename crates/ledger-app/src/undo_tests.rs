//! Undo from the history, end to end: the edit goes through the outbox to
//! the source of truth, and is taken back from another machine.

use crate::commands::{apply_value, shown, sync};
use crate::state::AppState;
use crate::views::{history_of, history_undo};
use ledger_config::{Config, Places, Settings, StoreConfig};
use ledger_domain::Money;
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

/// What the one bucket and the one account hold.
async fn held(state: &AppState) -> (Money, Money) {
    let doc = shown(state).await.unwrap().ledger;
    (
        doc.buckets[0].current_total,
        doc.accounts[0].total.unwrap_or_default(),
    )
}

/// The undo state of each entry named, in that order.
async fn states(state: &AppState, ids: &[&str]) -> Vec<&'static str> {
    let entries = history_of(state).await.entries;
    ids.iter()
        .map(|id| {
            entries
                .iter()
                .find(|e| e.id == *id)
                .map(|e| e.undo)
                .unwrap_or("missing")
        })
        .collect()
}

async fn undo(state: &AppState, id: &str) -> String {
    history_undo(state, id.to_string())
        .await
        .unwrap_or_else(|e| panic!("undo of {id} refused: {e}"))
        .entry
        .id
}

#[tokio::test]
async fn undoing_an_undo_of_money_never_takes_it_back_twice() {
    let root = tempfile::tempdir().unwrap();
    let laptop = machine(root.path(), "Laptop", &shared(root.path()));
    apply_value(
        &laptop,
        json!({ "op": "set", "kind": "account", "record": { "name": "Savings", "type": "savings" } }),
    )
    .await
    .unwrap();
    let account = shown(&laptop).await.unwrap().ledger.accounts[0].id.clone();
    apply_value(
        &laptop,
        json!({ "op": "set", "kind": "bucket", "record": { "name": "Travel", "linkedAccountId": account } }),
    )
    .await
    .unwrap();
    let bucket = shown(&laptop).await.unwrap().ledger.buckets[0].id.clone();
    let zero = (Money::ZERO, Money::ZERO);
    let paid = (Money::from(250), Money::from(250));

    let x = apply_value(
        &laptop,
        json!({ "op": "bucket-deposit", "label": "Payday",
                "adjustments": [{ "id": bucket, "delta": 250 }] }),
    )
    .await
    .unwrap()
    .unwrap()
    .entry
    .id;
    assert_eq!(held(&laptop).await, paid);

    let y = undo(&laptop, &x).await;
    assert_eq!(held(&laptop).await, zero);
    assert_eq!(states(&laptop, &[&x, &y]).await, ["undone", "ready"]);

    // Undoing the undo puts the money back, and only that newest step can be
    // taken back now: the deposit itself is closed, or the 250 would come out
    // twice.
    let z = undo(&laptop, &y).await;
    assert_eq!(held(&laptop).await, paid);
    assert_eq!(
        states(&laptop, &[&x, &y, &z]).await,
        ["redone", "undone", "ready"]
    );
    let refused = history_undo(&laptop, x.clone())
        .await
        .err()
        .expect("refused")
        .to_string();
    assert!(refused.contains("undo the newest"), "{refused}");
    assert_eq!(held(&laptop).await, paid);

    let w = undo(&laptop, &z).await;
    assert_eq!(held(&laptop).await, zero);
    assert_eq!(
        states(&laptop, &[&x, &y, &z, &w]).await,
        ["undone", "redone", "undone", "ready"]
    );
    let v = undo(&laptop, &w).await;
    assert_eq!(held(&laptop).await, paid);
    assert_eq!(states(&laptop, &[&w, &v]).await, ["undone", "ready"]);
}

#[tokio::test]
async fn a_goal_made_undone_and_redone_again_and_again_keeps_its_id() {
    let root = tempfile::tempdir().unwrap();
    let laptop = machine(root.path(), "Laptop", &shared(root.path()));
    let made = apply_value(
        &laptop,
        json!({ "op": "set", "kind": "goal", "record": { "name": "Roof", "targetAmount": 9000 } }),
    )
    .await
    .unwrap()
    .unwrap()
    .entry
    .id;
    let id = shown(&laptop).await.unwrap().ledger.goals[0].id.clone();
    let original = serde_json::to_value(&shown(&laptop).await.unwrap().ledger.goals[0]).unwrap();

    let mut head = made;
    for round in 0..6 {
        head = undo(&laptop, &head).await;
        let goals = shown(&laptop).await.unwrap().ledger.goals;
        if round % 2 == 0 {
            assert!(goals.is_empty(), "round {round}: the goal should be gone");
        } else {
            assert_eq!(goals.len(), 1, "round {round}: the goal should be back");
            assert_eq!(goals[0].id, id);
            assert_eq!(serde_json::to_value(&goals[0]).unwrap(), original);
        }
        let ready = history_of(&laptop)
            .await
            .entries
            .iter()
            .filter(|e| e.undo == "ready")
            .count();
        assert_eq!(
            ready, 1,
            "round {round}: only the newest step can be undone"
        );
    }
}

#[tokio::test]
async fn an_edit_undone_and_redone_lands_on_each_side_exactly() {
    let root = tempfile::tempdir().unwrap();
    let laptop = machine(root.path(), "Laptop", &shared(root.path()));
    apply_value(
        &laptop,
        json!({ "op": "set", "kind": "goal", "record": { "name": "Roof", "notes": "before" } }),
    )
    .await
    .unwrap();
    let id = shown(&laptop).await.unwrap().ledger.goals[0].id.clone();
    let edit = apply_value(
        &laptop,
        json!({ "op": "set", "kind": "goal", "id": id,
                "record": { "notes": "after", "targetAmount": 500, "targetDate": "2030-01-01" } }),
    )
    .await
    .unwrap()
    .unwrap()
    .entry
    .id;

    let back = undo(&laptop, &edit).await;
    let g = shown(&laptop).await.unwrap().ledger.goals[0].clone();
    assert_eq!(
        (g.notes.as_str(), g.target_amount, g.target_date.as_str()),
        ("before", None, "")
    );

    let again = undo(&laptop, &back).await;
    let g = shown(&laptop).await.unwrap().ledger.goals[0].clone();
    assert_eq!(
        (g.notes.as_str(), g.target_amount, g.target_date.as_str()),
        ("after", Some(Money::from(500)), "2030-01-01")
    );

    // An edit made after the redo closes it: undoing it would lose that edit.
    apply_value(
        &laptop,
        json!({ "op": "set", "kind": "goal", "id": id, "record": { "notes": "later" } }),
    )
    .await
    .unwrap();
    assert_eq!(states(&laptop, &[&again]).await, ["changed"]);
}
