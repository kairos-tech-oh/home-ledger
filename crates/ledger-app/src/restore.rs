//! Restore points: earlier copies of the ledger that the source of truth
//! kept, listed and put back.
//!
//! S3 keeps object versions when the bucket has versioning on, Drive keeps a
//! file's revisions for about 30 days, and a file on this computer keeps its
//! last saves beside it (`ledger_store::local::VERSIONS_KEPT`). A NAS share
//! keeps none of its own. Putting one back is an import of that copy: it is
//! cleaned the same way, previewed first, and refused while edits are queued,
//! since those were made against the ledger it replaces.

use crate::commands::{Answer, CommandError, ImportPreview, adopt_document, preview_document};
use crate::state::AppState;
use ledger_store::Saved;
use ledger_writer::import::ImportReport;
use serde::Serialize;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RestorePoints {
    /// The store they come from: the source of truth.
    pub store: String,
    /// Newest first. The copy the store holds now is marked `current`.
    pub points: Vec<Saved>,
    /// Said plainly when the store keeps none, and why.
    pub note: String,
}

/// The earlier copies the source of truth holds.
pub async fn restore_points(state: &AppState) -> Answer<RestorePoints> {
    let (primary, _) = state.primary_and_install().await;
    let store = label_of(state, &primary.id().0).await;
    let points = primary
        .versions()
        .await
        .map_err(|e| CommandError::Message(listing_failed(primary.kind(), &e)))?;
    let note = if points.iter().any(|p| !p.current) {
        String::new()
    } else {
        match primary.kind() {
            ledger_store::StoreKind::S3 => {
                "This bucket keeps no earlier versions. Turn on versioning for it in S3 to have them."
            }
            ledger_store::StoreKind::GoogleDrive => "Drive holds no earlier revisions of this file yet.",
            ledger_store::StoreKind::Nas => {
                "A network share keeps no earlier copies of its own. Use the share's own snapshots, if it has them."
            }
            ledger_store::StoreKind::Local => "No earlier copies yet: one is kept each time the ledger is saved.",
        }
        .to_string()
    };
    Ok(RestorePoints {
        store,
        points,
        note,
    })
}

/// Why the earlier copies could not be listed, said so it can be fixed. S3
/// refuses listing versions to credentials without `s3:ListBucketVersions`,
/// a permission separate from reading and writing the ledger itself.
fn listing_failed(kind: ledger_store::StoreKind, e: &ledger_store::StoreError) -> String {
    if kind == ledger_store::StoreKind::S3 && matches!(e, ledger_store::StoreError::Denied(_)) {
        format!(
            "Could not list earlier copies: S3 refused ({e}). Listing them needs the \
             s3:ListBucketVersions permission on the bucket, and putting one back needs \
             s3:GetObjectVersion on the ledger's key; reading and writing the ledger \
             does not include them. docs/STORAGE.md has the policy."
        )
    } else {
        format!("Could not list earlier copies: {e}")
    }
}

async fn label_of(state: &AppState, id: &str) -> String {
    state
        .config()
        .await
        .stores
        .iter()
        .find(|s| s.id == id)
        .map(|s| s.label.clone())
        .unwrap_or_else(|| id.to_string())
}

async fn copy(state: &AppState, id: &str) -> Answer<Vec<u8>> {
    let (primary, _) = state.primary_and_install().await;
    primary
        .load_version(id)
        .await
        .map_err(|e| CommandError::Message(format!("Could not read that copy: {e}")))?
        .ok_or_else(|| CommandError::Message("The store no longer holds that copy.".into()))
}

/// What putting this copy back would bring, and how much it replaces.
pub async fn restore_preview(state: &AppState, id: String) -> Answer<ImportPreview> {
    preview_document(state, &copy(state, &id).await?).await
}

/// Makes this earlier copy the ledger again.
pub async fn restore_apply(state: &AppState, id: String) -> Answer<ImportReport> {
    state.not_in_demo("restore an earlier copy")?;
    let raw = copy(state, &id).await?;
    adopt_document(state, &raw, true).await
}

#[cfg(test)]
mod tests {
    use super::*;
    use ledger_store::{StoreError, StoreKind};

    #[test]
    fn an_s3_refusal_names_the_permissions_it_needs_and_reads_as_a_sentence() {
        let said = listing_failed(
            StoreKind::S3,
            &StoreError::Denied("the credentials were refused (AccessDenied)".into()),
        );
        assert!(said.starts_with("Could not list earlier copies"), "{said}");
        assert!(said.contains("s3:ListBucketVersions") && said.contains("s3:GetObjectVersion"));

        let other = listing_failed(StoreKind::Local, &StoreError::Unreachable("gone".into()));
        assert!(other.starts_with("Could not list earlier copies"));
        assert!(!other.contains("s3:"));
    }
}
