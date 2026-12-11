use specta_typescript::Typescript;
use tauri_specta::{Builder, collect_commands};

#[tauri::command]
fn greet(name: String) -> String {
    sammy_deck_core::greet(&name)
}

/// Every command exposed to the frontend. Register new commands here.
fn specta_builder() -> Builder<tauri::Wry> {
    Builder::<tauri::Wry>::new().commands(collect_commands![greet])
}

/// Writes the typed TypeScript client for the commands to `src/bindings.ts`.
fn export_bindings(builder: &Builder<tauri::Wry>) {
    builder
        .export(
            Typescript::default(),
            concat!(env!("CARGO_MANIFEST_DIR"), "/../src/bindings.ts"),
        )
        .expect("failed to export TypeScript bindings");
}

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    let builder = specta_builder();

    #[cfg(debug_assertions)]
    export_bindings(&builder);

    tauri::Builder::default()
        .plugin(tauri_plugin_opener::init())
        .invoke_handler(builder.invoke_handler())
        .setup(move |app| {
            builder.mount_events(app)?;
            Ok(())
        })
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `pnpm bindings` runs this to regenerate `src/bindings.ts` without starting the app.
    #[test]
    fn export_typescript_bindings() {
        export_bindings(&specta_builder());
    }
}
