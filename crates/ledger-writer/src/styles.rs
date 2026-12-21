//! Saving and removing styles, which are kept in the ledger like colour themes.

use crate::{WriteError, Writer};
use ledger_domain::Ledger;
use ledger_domain::records::AuditEntry;
use ledger_domain::styles::{MAX_STYLES, STYLES_KEY, Style, clean_style};
use ledger_domain::text::new_id;
use serde_json::Value;

fn store(ledger: &mut Ledger, styles: &[Style]) -> Result<(), WriteError> {
    if styles.is_empty() {
        ledger.unknown.remove(STYLES_KEY);
    } else {
        let value = serde_json::to_value(styles).map_err(|e| WriteError::Refused(e.to_string()))?;
        ledger.unknown.insert(STYLES_KEY.into(), value);
    }
    Ok(())
}

impl Writer {
    /// Adds a style, or replaces the one with the same id.
    pub(crate) fn style_set(
        &self,
        ledger: &mut Ledger,
        raw: &Value,
    ) -> Result<AuditEntry, WriteError> {
        let Some(style) = clean_style(raw, new_id) else {
            return Err(WriteError::Refused("a style needs a name".into()));
        };
        let mut styles = ledger.styles();
        let action = match styles.iter().position(|s| s.id == style.id) {
            Some(at) => {
                if styles[at] == style {
                    return Err(WriteError::Unchanged("that style is already saved".into()));
                }
                styles[at] = style.clone();
                "Update"
            }
            None => {
                if styles.len() >= MAX_STYLES {
                    return Err(WriteError::Refused(format!(
                        "a ledger keeps at most {MAX_STYLES} styles"
                    )));
                }
                styles.push(style.clone());
                "Create"
            }
        };
        store(ledger, &styles)?;
        Ok(self.finish(
            AuditEntry {
                action: action.into(),
                subject: "style".into(),
                name: style.name,
                ..Default::default()
            },
            "style-set",
        ))
    }

    pub(crate) fn style_delete(
        &self,
        ledger: &mut Ledger,
        id: &str,
    ) -> Result<AuditEntry, WriteError> {
        let mut styles = ledger.styles();
        let Some(at) = styles.iter().position(|s| s.id == id) else {
            return Err(WriteError::Missing("that style is not there".into()));
        };
        let gone = styles.remove(at);
        store(ledger, &styles)?;
        Ok(self.finish(
            AuditEntry {
                action: "Delete".into(),
                subject: "style".into(),
                name: gone.name,
                ..Default::default()
            },
            "style-delete",
        ))
    }
}

#[cfg(test)]
mod tests {
    use crate::{Op, WriteError, Writer};
    use ledger_domain::Ledger;
    use serde_json::json;

    fn apply(
        ledger: &mut Ledger,
        op: serde_json::Value,
    ) -> Result<ledger_domain::records::AuditEntry, WriteError> {
        let op: Op = serde_json::from_value(op).unwrap();
        Writer::new("test").apply(ledger, &op)
    }

    #[test]
    fn a_style_is_added_updated_and_removed() {
        let mut ledger = Ledger::default();
        let style = json!({ "name": "Ledger", "base": "finance", "shape": { "corners": 0 } });
        let made = apply(&mut ledger, json!({ "op": "style-set", "style": style })).unwrap();
        assert_eq!(
            (made.action.as_str(), made.subject.as_str()),
            ("Create", "style")
        );
        let id = ledger.styles()[0].id.clone();

        let same =
            json!({ "id": id, "name": "Ledger", "base": "finance", "shape": { "corners": 0 } });
        assert!(matches!(
            apply(&mut ledger, json!({ "op": "style-set", "style": same })),
            Err(WriteError::Unchanged(_))
        ));
        let changed =
            json!({ "id": id, "name": "Ledger", "base": "finance", "shape": { "corners": 200 } });
        let updated = apply(&mut ledger, json!({ "op": "style-set", "style": changed })).unwrap();
        assert_eq!(updated.action, "Update");
        assert_eq!(ledger.styles()[0].shape.corners, Some(200));

        apply(&mut ledger, json!({ "op": "style-delete", "id": id })).unwrap();
        assert!(!ledger.unknown.contains_key("styles"));
    }

    #[test]
    fn a_nameless_style_is_refused_and_changes_nothing() {
        let mut ledger = Ledger::default();
        let refused = apply(
            &mut ledger,
            json!({ "op": "style-set", "style": { "name": "" } }),
        );
        assert!(matches!(refused, Err(WriteError::Refused(_))));
        assert!(!ledger.unknown.contains_key("styles"));
    }
}
