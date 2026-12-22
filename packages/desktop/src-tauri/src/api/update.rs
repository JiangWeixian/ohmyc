use tauri::{AppHandle, State};

use crate::updater::{CheckReason, UpdateChannel, UpdateCommandError, UpdateEnvelope, UpdateManager};

#[tauri::command]
pub fn update_get_state(manager: State<'_, UpdateManager>) -> UpdateEnvelope {
    manager.get_state()
}

#[tauri::command]
pub async fn update_check(
    app: AppHandle,
    manager: State<'_, UpdateManager>,
) -> Result<UpdateEnvelope, UpdateCommandError> {
    manager.check(app, CheckReason::Manual).await
}

#[tauri::command]
pub async fn update_set_channel(
    app: AppHandle,
    manager: State<'_, UpdateManager>,
    channel: UpdateChannel,
) -> Result<UpdateEnvelope, UpdateCommandError> {
    manager.set_channel(app, channel).await
}

#[tauri::command]
pub async fn update_install_and_restart(
    app: AppHandle,
    manager: State<'_, UpdateManager>,
) -> Result<(), UpdateCommandError> {
    manager.install_and_restart(app).await
}
