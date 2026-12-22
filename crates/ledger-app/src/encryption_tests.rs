//! Encryption end to end: two machines sharing one store, one turning it on.

use crate::commands::apply_value;
use crate::encryption::{change_passphrase, disable, enable, new_recovery_code, status, unlock};
use crate::state::AppState;
use ledger_config::{Config, Places, Settings, StoreConfig};
use ledger_store::sealed::{Kdf, is_sealed};
use serde_json::json;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// Cheap enough for tests; the app uses [`Kdf::STANDARD`].
const QUICK: Kdf = Kdf {
    memory_kib: 64,
    passes: 1,
    lanes: 1,
};
const PASSPHRASE: &str = "correct horse battery";

fn machine(root: &Path, name: &str, shared: &Path) -> AppState {
    let places = Places {
        config_file: root.join(name).join("config.json"),
        data_dir: root.join(name).join("data"),
    };
    places
        .save_config(&Config {
            stores: vec![StoreConfig {
                id: "shared".into(),
                label: "shared".into(),
                settings: Settings::Local {
                    path: shared.to_path_buf(),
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
        true,
        || None,
    )
    .unwrap()
}

fn shared(root: &Path) -> PathBuf {
    let dir = root.join("shared");
    std::fs::create_dir_all(&dir).unwrap();
    dir.join("ledger.json")
}

async fn add_type(state: &AppState, name: &str) {
    apply_value(
        state,
        json!({"op": "type-add", "list": "budget", "name": name}),
    )
    .await
    .unwrap()
    .expect("the edit applied");
}

async fn types(state: &AppState) -> Vec<String> {
    let loaded = state.live().await.engine.load().await.unwrap();
    ledger_writer::read(&loaded.snapshot.unwrap().body)
        .unwrap()
        .budget_types
}

fn bytes(path: &Path) -> Vec<u8> {
    std::fs::read(path).unwrap()
}

fn holds(path: &Path, text: &str) -> bool {
    bytes(path)
        .windows(text.len())
        .any(|w| w == text.as_bytes())
}

#[tokio::test]
async fn once_on_nothing_is_readable_on_disk_and_another_machine_needs_the_passphrase() {
    let root = tempfile::tempdir().unwrap();
    let ledger = shared(root.path());
    let desk = machine(root.path(), "desk", &ledger);
    add_type(&desk, "Vacation fund").await;
    assert!(holds(&ledger, "Vacation fund"), "plain before");

    let on = enable(&desk, PASSPHRASE.into(), QUICK).await.unwrap();
    assert!(!on.recovery_code.is_empty());

    // The shared ledger, and this machine's history, are sealed.
    assert!(is_sealed(&bytes(&ledger)));
    assert!(!holds(&ledger, "Vacation fund"));
    let audit = root.path().join("desk/data/audit.json");
    assert!(is_sealed(&bytes(&audit)), "local history sealed");
    // This machine still reads it, and its edits land sealed.
    add_type(&desk, "Car repairs").await;
    assert!(types(&desk).await.contains(&"Car repairs".to_string()));
    assert!(!holds(&ledger, "Car repairs"));

    // A second machine sees a locked ledger until it is given the passphrase.
    let laptop = machine(root.path(), "laptop", &ledger);
    assert!(laptop.live().await.engine.load().await.is_err());
    assert!(status(&laptop).await.unwrap().needs_unlock);
    assert!(unlock(&laptop, "not the passphrase".into()).await.is_err());
    unlock(&laptop, PASSPHRASE.into()).await.unwrap();
    assert!(types(&laptop).await.contains(&"Vacation fund".to_string()));
    let s = status(&laptop).await.unwrap();
    assert!(s.enabled && s.unlocked && !s.needs_unlock);

    // Its edits are sealed too, and the first machine reads them.
    add_type(&laptop, "Gifts").await;
    assert!(!holds(&ledger, "Gifts"));
    assert!(types(&desk).await.contains(&"Gifts".to_string()));

    // A third, with only the recovery code.
    let spare = machine(root.path(), "spare", &ledger);
    unlock(&spare, on.recovery_code.to_lowercase())
        .await
        .unwrap();
    assert!(types(&spare).await.contains(&"Gifts".to_string()));
}

#[tokio::test]
async fn a_machine_that_kept_its_key_opens_at_the_next_launch_without_asking() {
    let root = tempfile::tempdir().unwrap();
    let ledger = shared(root.path());
    let secrets = Arc::new(ledger_config::secrets::InMemory::default());
    let places = Places {
        config_file: root.path().join("desk/config.json"),
        data_dir: root.path().join("desk/data"),
    };
    places
        .save_config(&Config {
            stores: vec![StoreConfig {
                id: "shared".into(),
                label: "shared".into(),
                settings: Settings::Local {
                    path: ledger.clone(),
                },
                accept_risk: false,
            }],
            device: "desk".into(),
            setup_complete: true,
            ..Config::default()
        })
        .unwrap();
    let first = AppState::open(places.clone(), secrets.clone(), true, || None).unwrap();
    add_type(&first, "Vacation fund").await;
    enable(&first, PASSPHRASE.into(), QUICK).await.unwrap();
    drop(first);

    let again = AppState::open(places, secrets, true, || None).unwrap();
    assert!(again.vault.unlocked(), "the kept key was found");
    assert!(types(&again).await.contains(&"Vacation fund".to_string()));
}

#[tokio::test]
async fn turning_it_off_needs_the_passphrase_and_leaves_everything_plain() {
    let root = tempfile::tempdir().unwrap();
    let ledger = shared(root.path());
    let desk = machine(root.path(), "desk", &ledger);
    add_type(&desk, "Vacation fund").await;
    enable(&desk, PASSPHRASE.into(), QUICK).await.unwrap();

    assert!(disable(&desk, "wrong passphrase!".into()).await.is_err());
    assert!(
        is_sealed(&bytes(&ledger)),
        "a wrong passphrase changed nothing"
    );

    disable(&desk, PASSPHRASE.into()).await.unwrap();
    assert!(holds(&ledger, "Vacation fund"));
    assert!(!is_sealed(&bytes(
        &root.path().join("desk/data/audit.json")
    )));
    let s = status(&desk).await.unwrap();
    assert!(!s.enabled && !s.needs_unlock);
    add_type(&desk, "Plain again").await;
    assert!(holds(&ledger, "Plain again"));
}

#[tokio::test]
async fn a_second_enable_is_refused() {
    let root = tempfile::tempdir().unwrap();
    let ledger = shared(root.path());
    let desk = machine(root.path(), "desk", &ledger);
    add_type(&desk, "x").await;
    enable(&desk, PASSPHRASE.into(), QUICK).await.unwrap();
    assert!(enable(&desk, PASSPHRASE.into(), QUICK).await.is_err());
}

#[tokio::test]
async fn a_plain_ledger_put_in_place_of_the_sealed_one_is_refused_not_believed() {
    let root = tempfile::tempdir().unwrap();
    let ledger = shared(root.path());
    let desk = machine(root.path(), "desk", &ledger);
    add_type(&desk, "Vacation fund").await;
    enable(&desk, PASSPHRASE.into(), QUICK).await.unwrap();

    // Someone who can write to the store but has no passphrase swaps in a
    // plain ledger of their own.
    let forged = ledger_domain::Ledger {
        budget_types: vec!["Forged".into()],
        ..ledger_domain::Ledger::default()
    };
    std::fs::write(&ledger, forged.to_bytes().unwrap()).unwrap();

    let read = desk.live().await.engine.load().await;
    assert!(
        matches!(
            read,
            Err(ledger_store::EngineError::Store(
                ledger_store::StoreError::Unsealed
            ))
        ),
        "{read:?}"
    );
    // An edit does not adopt it either, so it is never sealed as genuine.
    let _ = apply_value(
        &desk,
        json!({"op": "type-add", "list": "budget", "name": "Car repairs"}),
    )
    .await;
    let _ = desk.live().await.engine.flush().await;
    assert!(!is_sealed(&bytes(&ledger)), "the forgery was not sealed");
    assert!(!holds(&ledger, "Car repairs"));
}

#[tokio::test]
async fn a_machine_that_published_plain_history_before_is_unlocked_and_its_history_resealed() {
    let root = tempfile::tempdir().unwrap();
    let ledger = shared(root.path());
    let desk = machine(root.path(), "desk", &ledger);
    let laptop = machine(root.path(), "laptop", &ledger);
    add_type(&desk, "Vacation fund").await;
    add_type(&laptop, "Gifts").await;
    let (primary, install) = laptop.primary_and_install().await;
    crate::audit::share(
        primary.clone(),
        install.clone(),
        laptop.places.data_dir.clone(),
        laptop.vault.clone(),
    )
    .await;
    let published = ledger
        .parent()
        .unwrap()
        .join("history")
        .join(format!("{install}.json"));
    assert!(holds(&published, "Gifts"), "plain before");

    enable(&desk, PASSPHRASE.into(), QUICK).await.unwrap();

    // Plain local files from before do not stop the laptop being unlocked.
    unlock(&laptop, PASSPHRASE.into()).await.unwrap();
    assert!(types(&laptop).await.contains(&"Gifts".to_string()));

    // Its plain published history is not trusted, and is replaced, sealed,
    // from what the laptop itself holds.
    let (primary, _) = laptop.primary_and_install().await;
    crate::audit::share(
        primary,
        install,
        laptop.places.data_dir.clone(),
        laptop.vault.clone(),
    )
    .await;
    assert!(is_sealed(&bytes(&published)));
    let history = crate::views::history(&desk).await.unwrap();
    let text = serde_json::to_string(&history).unwrap();
    assert!(text.contains("Gifts"), "the laptop's history reads back");
}

#[tokio::test]
async fn a_changed_passphrase_retires_the_old_one_everywhere_and_asks_no_one_again() {
    let root = tempfile::tempdir().unwrap();
    let ledger = shared(root.path());
    let desk = machine(root.path(), "desk", &ledger);
    add_type(&desk, "Vacation fund").await;
    let on = enable(&desk, PASSPHRASE.into(), QUICK).await.unwrap();
    let laptop = machine(root.path(), "laptop", &ledger);
    unlock(&laptop, PASSPHRASE.into()).await.unwrap();

    assert!(
        change_passphrase(
            &desk,
            "not the passphrase".into(),
            "a brand new one!".into()
        )
        .await
        .is_err()
    );
    change_passphrase(&desk, PASSPHRASE.into(), "a brand new one!".into())
        .await
        .unwrap();

    // The laptop holds the same data key: it keeps reading and writing, and
    // what it writes carries the new envelope, not the retired passphrase.
    add_type(&laptop, "Gifts").await;
    let envelope = ledger_store::sealed::envelope_of(&bytes(&ledger)).unwrap();
    assert!(ledger_store::sealed::unlock_with_passphrase(&envelope, PASSPHRASE).is_err());
    assert!(ledger_store::sealed::unlock_with_passphrase(&envelope, "a brand new one!").is_ok());
    assert!(types(&desk).await.contains(&"Gifts".to_string()));

    // A new machine opens with the new passphrase, or the unchanged recovery
    // code, and not with the old passphrase.
    let spare = machine(root.path(), "spare", &ledger);
    assert!(unlock(&spare, PASSPHRASE.into()).await.is_err());
    unlock(&spare, on.recovery_code.clone()).await.unwrap();
    let other = machine(root.path(), "other", &ledger);
    unlock(&other, "a brand new one!".into()).await.unwrap();
}

#[tokio::test]
async fn a_new_recovery_code_retires_the_old_one() {
    let root = tempfile::tempdir().unwrap();
    let ledger = shared(root.path());
    let desk = machine(root.path(), "desk", &ledger);
    add_type(&desk, "Vacation fund").await;
    let on = enable(&desk, PASSPHRASE.into(), QUICK).await.unwrap();

    assert!(
        new_recovery_code(&desk, "not the passphrase".into())
            .await
            .is_err()
    );
    let done = new_recovery_code(&desk, PASSPHRASE.into()).await.unwrap();
    let fresh = done.recovery_code.expect("shown once");
    assert_ne!(fresh, on.recovery_code);

    let spare = machine(root.path(), "spare", &ledger);
    assert!(unlock(&spare, on.recovery_code).await.is_err());
    unlock(&spare, fresh).await.unwrap();
    assert!(types(&spare).await.contains(&"Vacation fund".to_string()));
}

#[tokio::test]
async fn an_earlier_copy_can_be_put_back_and_none_is_left_readable_once_encrypted() {
    let root = tempfile::tempdir().unwrap();
    let ledger = shared(root.path());
    let desk = machine(root.path(), "desk", &ledger);
    apply_value(
        &desk,
        json!({"op": "set", "kind": "account", "id": "", "record": {"name": "Checking", "type": "checking", "total": 100}}),
    )
    .await
    .unwrap();
    add_type(&desk, "Vacation fund").await;
    add_type(&desk, "Mistake").await;
    assert!(types(&desk).await.contains(&"Mistake".to_string()));

    // The copy saved just before the mistake is the newest earlier one.
    let found = crate::restore::restore_points(&desk).await.unwrap();
    let before = found
        .points
        .iter()
        .find(|p| !p.current)
        .expect("an earlier copy")
        .id
        .clone();
    let preview = crate::restore::restore_preview(&desk, before.clone())
        .await
        .unwrap();
    assert!(preview.replaces > 0);
    crate::restore::restore_apply(&desk, before).await.unwrap();
    let now = types(&desk).await;
    assert!(now.contains(&"Vacation fund".to_string()));
    assert!(!now.contains(&"Mistake".to_string()));

    // Turning encryption on leaves no readable copy behind, and what is kept
    // from then on is sealed and still restores.
    enable(&desk, PASSPHRASE.into(), QUICK).await.unwrap();
    let kept = ledger.parent().unwrap().join(".versions/ledger");
    for entry in std::fs::read_dir(&kept).unwrap() {
        assert!(
            is_sealed(&bytes(&entry.unwrap().path())),
            "a readable copy was left"
        );
    }
    add_type(&desk, "After encryption").await;
    let found = crate::restore::restore_points(&desk).await.unwrap();
    let sealed_copy = found.points[0].id.clone();
    crate::restore::restore_preview(&desk, sealed_copy)
        .await
        .unwrap();
}

#[tokio::test]
async fn another_machines_plain_history_is_named_and_can_be_overridden_on_purpose() {
    let root = tempfile::tempdir().unwrap();
    let ledger = shared(root.path());
    let desk = machine(root.path(), "desk", &ledger);
    let laptop = machine(root.path(), "laptop", &ledger);
    add_type(&desk, "Vacation fund").await;
    add_type(&laptop, "Gifts").await;
    let (primary, install) = laptop.primary_and_install().await;
    crate::audit::share(
        primary,
        install.clone(),
        laptop.places.data_dir.clone(),
        laptop.vault.clone(),
    )
    .await;
    enable(&desk, PASSPHRASE.into(), QUICK).await.unwrap();

    // Left out, and named by machine and install, not believed.
    let view = crate::views::history(&desk).await.unwrap();
    assert_eq!(
        view.untrusted,
        [crate::audit::Untrusted {
            install: install.clone(),
            machine: "laptop".into()
        }]
    );
    assert!(
        !serde_json::to_string(&view.entries)
            .unwrap()
            .contains("Gifts")
    );

    // Overridden on purpose: read as it is, encrypted in place, then read like
    // any other machine's.
    let held = crate::views::history_trust(&desk, install.clone())
        .await
        .unwrap();
    assert!(held > 0);
    let published = ledger
        .parent()
        .unwrap()
        .join("history")
        .join(format!("{install}.json"));
    assert!(is_sealed(&bytes(&published)));
    let view = crate::views::history(&desk).await.unwrap();
    assert!(view.untrusted.is_empty());
    assert!(
        serde_json::to_string(&view.entries)
            .unwrap()
            .contains("Gifts")
    );
    assert!(
        crate::views::history_trust(&desk, "../x".into())
            .await
            .is_err()
    );
}
