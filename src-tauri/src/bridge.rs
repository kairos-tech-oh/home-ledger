//! The window's commands. Each forwards to `ledger_app`, which does the work
//! for the desktop app, the `hl` command line and the phone app alike; this
//! file is the only place that knows the work is reached through Tauri.

use ledger_app::ai_review as ai;
use ledger_app::bank as bk;
use ledger_app::sponsor_themes as sth;
use ledger_app::{Answer, AppState};
use ledger_app::{
    bucket_detail as bd, cashflow as cf, commands as cmd, dashboard as dash, encryption as enc,
    planning as plan, quotes as q, restore as rp, snapshots as snap, spending as spend,
    storage as st, transactions as tx, views as v, wishlist as wl,
};
use ledger_config::{Secret, StoreConfig};
use ledger_store::{StoreStatus, SyncState};
use ledger_writer::bank_csv::Mapping;
use ledger_writer::import::ImportReport;
use serde_json::Value;
use tauri::State;

/// One command: its name, its arguments, what it returns, and the function in
/// `ledger_app` it forwards to with the app's state first.
macro_rules! forward {
    ($( $name:ident ( $($arg:ident : $ty:ty),* ) -> $ret:ty => $target:path; )*) => {
        $(
            #[tauri::command]
            pub async fn $name(state: State<'_, AppState> $(, $arg: $ty)*) -> Answer<$ret> {
                $target(state.inner() $(, $arg)*).await
            }
        )*
    };
}

forward! {
    overview() -> cmd::Overview => cmd::overview;
    apply(op: Value) -> Option<cmd::Applied> => cmd::apply;
    import_preview(path: String) -> cmd::ImportPreview => cmd::import_preview;
    import_apply(path: String, replace: bool) -> ImportReport => cmd::import_apply;
    stores() -> Vec<StoreStatus> => cmd::stores;
    sync_state() -> SyncState => cmd::sync_state;
    flush() -> SyncState => cmd::flush;
    demo_set(seed: Option<String>) -> bool => cmd::demo_set;

    dashboard(today: String, offset_minutes: i64) -> dash::DashboardView => dash::dashboard;
    planning(from: String, to: String) -> plan::PlanningView => plan::planning;
    cash_flow(from: String, to: String, floor: String) -> cf::CashFlowView => cf::cash_flow;
    spending(
        period: String,
        from: String,
        to: String,
        status: String,
        today: String,
        offset_minutes: i64
    ) -> spend::SpendingView => spend::spending;
    set_family_members(names: Vec<String>) -> Vec<String> => spend::set_family_members;
    transactions_preview(id: String, text: String, mapping: Option<Mapping>)
        -> tx::ImportPreview => tx::transactions_preview;

    encryption_status() -> enc::Status => enc::encryption_status;
    encryption_enable(passphrase: String) -> enc::Enabled => enc::encryption_enable;
    encryption_unlock(secret: String) -> bool => enc::encryption_unlock;
    encryption_disable(passphrase: String) -> Vec<String> => enc::encryption_disable;
    encryption_change_passphrase(current: String, passphrase: String)
        -> enc::Rewrapped => enc::encryption_change_passphrase;
    encryption_new_recovery_code(passphrase: String)
        -> enc::Rewrapped => enc::encryption_new_recovery_code;

    save_api_key(key: String) -> bool => q::save_api_key;
    forget_api_key() -> bool => q::forget_api_key;
    has_api_key() -> bool => q::has_api_key;

    ai_status() -> ai::Status => ai::ai_status;
    ai_save_settings(provider_id: String, model: String, endpoint: String, base_prompt: String)
        -> ai::Status => ai::ai_save_settings;
    ai_save_key(provider_id: String, key: String) -> ai::Status => ai::ai_save_key;
    ai_forget_key(provider_id: String) -> ai::Status => ai::ai_forget_key;
    ai_models(provider_id: String, endpoint: String) -> Vec<String> => ai::ai_models;
    ai_preview(today: String, offset_minutes: i64) -> ai::Preview => ai::ai_preview;
    ai_accept_preview() -> ai::Status => ai::ai_accept_preview;
    ai_run(today: String, offset_minutes: i64)
        -> ledger_domain::reviews::Review => ai::ai_run;
    ai_reviews() -> Vec<ledger_domain::reviews::Review> => ai::ai_reviews;
    refresh_prices() -> q::Refreshed => q::refresh_prices;

    sponsor_themes_status() -> sth::Status => sth::sponsor_themes_status;
    sponsor_themes_sign_in() -> sth::SignIn => sth::sponsor_themes_sign_in;
    sponsor_themes_sign_in_check(device_code: String)
        -> sth::SignInCheck => sth::sponsor_themes_sign_in_check;
    sponsor_themes_sign_out() -> bool => sth::sponsor_themes_sign_out;
    sponsor_themes_check() -> sth::Checked => sth::sponsor_themes_check;

    bank_status() -> bk::BankStatus => bk::bank_status;
    bank_save_keys(client_id: String, secret: String, environment: String)
        -> bk::BankStatus => bk::bank_save_keys;
    bank_forget_keys() -> bk::BankStatus => bk::bank_forget_keys;
    bank_connect(item: Option<String>) -> bk::plaid::LinkToken => bk::bank_connect;
    bank_connect_check(token: String, item: Option<String>)
        -> bk::Connecting => bk::bank_connect_check;
    bank_link(item: String, account: String, ledger_account: String)
        -> bk::BankStatus => bk::bank_link;
    bank_disconnect(item: String) -> bk::BankStatus => bk::bank_disconnect;
    bank_fetch(only: Option<String>) -> bk::Fetched => bk::bank_fetch;
    bank_preview(id: String, fetch: bool) -> tx::ImportPreview => bk::bank_preview;
    bank_import(id: String, lines: Vec<Value>) -> Option<cmd::Applied> => bk::bank_import;
    bank_balances() -> Vec<bk::Proposal> => bk::bank_balances;
    bank_apply_balances(accounts: Vec<String>) -> usize => bk::bank_apply_balances;

    restore_points() -> rp::RestorePoints => rp::restore_points;
    restore_preview(id: String) -> cmd::ImportPreview => rp::restore_preview;
    restore_apply(id: String) -> ImportReport => rp::restore_apply;

    take_snapshot(today: String) -> bool => snap::take_snapshot;
    snapshot_import_preview(path: String) -> snap::SnapshotImport => snap::snapshot_import_preview;
    snapshot_import(path: String) -> usize => snap::snapshot_import;

    setup() -> st::Setup => st::setup;
    save_store(store: StoreConfig, secret: Option<Secret>) -> st::Setup => st::save_store;
    promote_store(id: String, force: bool) -> st::PromoteReport => st::promote_store;
    remove_store(id: String) -> st::Setup => st::remove_store;
    rename_device(name: String) -> st::Setup => st::rename_device;
    set_retirement_target_year(year: Option<i32>) -> st::Setup => st::set_retirement_target_year;
    set_opacity(value: f64) -> st::Setup => st::set_opacity;
    finish_setup() -> st::Setup => st::finish_setup;
    connect_drive(client_id: String, file_name: String, label: String)
        -> st::Connected => st::connect_drive;

    ledger() -> v::LedgerView => v::ledger;
    goal_paces(today: String) -> Vec<v::GoalPaceView> => v::goal_paces;
    wishlist(today: String) -> wl::WishlistView => wl::wishlist;
    wish_open(id: String) -> bool => wl::wish_open;
    bucket_detail(id: String, today: String, offset_minutes: i64)
        -> bd::BucketDetail => bd::bucket_detail;
    history() -> v::HistoryView => v::history;
    history_trust(install: String) -> usize => v::history_trust;
    history_undo(id: String) -> cmd::Applied => v::history_undo;
    projection() -> v::ProjectionView => v::projection;
}

// The two that need no state.

#[tauri::command]
pub async fn test_store(store: StoreConfig, secret: Option<Secret>) -> Answer<String> {
    st::test_store(store, secret).await
}

#[tauri::command]
pub async fn plugin_snapshots_path() -> Answer<Option<String>> {
    snap::plugin_snapshots_path().await
}
