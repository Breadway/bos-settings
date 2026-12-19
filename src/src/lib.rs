mod breadbug;
mod commands;
#[cfg(test)]
mod frontend_error_store_test;
mod page;
mod screenshot;

use tauri::{Emitter, Manager};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    breadbug::enable(
        "settings",
        breadbug::options(env!("CARGO_PKG_VERSION")),
        "BOS_SETTINGS_TEST_PANIC_AFTER_TICKS",
    );
    let args: Vec<String> = std::env::args().collect();
    if args.iter().any(|a| a == "--scheduled-backup") {
        let runtime = tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()
            .expect("backup runtime");
        if let Err(e) = runtime.block_on(commands::backup::scheduled_backup()) {
            eprintln!("{e}");
            std::process::exit(1)
        }
        return;
    }
    if args.iter().any(|a| a == "--display-watchdog") {
        commands::display_rescue::run_watchdog(&args);
        return;
    }
    // A display change left pending by a run that crashed or was killed.
    commands::display_rescue::recover_at_start();
    let screenshot_req = screenshot::parse(&args);
    let initial_page = page::parse(&args);

    let mut builder = tauri::Builder::default();
    // Registered first, per the plugin's own docs: it needs to own the
    // "second launch" hand-off before anything else observes argv. Desktop
    // only, same gate the plugin's upstream example uses (it has no mobile
    // implementation, and `mobile_entry_point` above is this crate's own
    // generic Tauri scaffolding, not evidence this app ships on mobile).
    #[cfg(desktop)]
    {
        builder = builder.plugin(tauri_plugin_single_instance::init(|app, argv, _cwd| {
            let Some(window) = app.get_webview_window("main") else {
                return;
            };
            let _ = window.show();
            let _ = window.unminimize();
            let _ = window.set_focus();
            if let Some(target_page) = page::parse(&argv) {
                // The existing window's frontend is already mounted and
                // listening, so this can emit straight away: no first-paint
                // race like the initial-launch case (see
                // `commands::navigation`).
                let _ = app.emit("navigate-to-page", target_page);
            }
        }));
    }

    builder
        .plugin(tauri_plugin_opener::init())
        .plugin(tauri_plugin_dialog::init())
        .manage(commands::navigation::InitialPage(std::sync::Mutex::new(
            initial_page,
        )))
        .setup(move |app| {
            let handle = app.handle().clone();
            app.manage(commands::display_guard::DisplayGuard::production(
                move |outcome| {
                    let _ = handle.emit("display-guard-outcome", outcome);
                },
            ));
            commands::display_guard::revert_on_signal(app.handle().clone());
            commands::theme::watch_and_emit(app.handle());
            if let Some(req) = screenshot_req {
                screenshot::dispatch(req, app.handle().clone());
            }
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::backup::get_backup_schedule,
            commands::backup::set_backup_schedule,
            commands::about::run_health_checks,
            commands::locale_settings::get_clock_format,
            commands::locale_settings::set_clock_format,
            commands::locale_settings::get_locale_info,
            commands::locale_settings::save_locale_choice,
            commands::dashboard::get_current_account,
            commands::dashboard::get_radio_states,
            commands::dashboard::set_airplane_mode,
            commands::dashboard::restore_radio_states,
            commands::notification_settings::get_notification_preferences,
            commands::notification_settings::save_notification_preferences,
            commands::power_settings::get_automatic_power_mode,
            commands::power_settings::set_automatic_power_mode,
            commands::power_settings::get_power_settings,
            commands::power_settings::run_power_action,
            commands::power_settings::save_power_settings,
            commands::power_settings::get_power_modes,
            commands::power_settings::enable_tlp_power_profiles,
            commands::power_settings::set_power_mode,
            commands::app_store::search_apps,
            commands::app_store::install_store_app,
            commands::defaults::list_startup_apps,
            commands::desktop_preferences::get_desktop_preferences,
            commands::desktop_preferences::save_desktop_preferences,
            commands::sharing::get_sharing_status,
            commands::sharing::set_remote_login,
            commands::sharing::open_sharing_app,
            commands::sharing::open_notification_history,
            commands::storage::get_storage_info,
            commands::storage::get_storage_breakdown,
            commands::storage::get_unused_dependencies,
            commands::storage::remove_unused_dependencies,
            commands::storage::get_cache_entries,
            commands::storage::clean_storage,
            commands::storage::open_storage_folder,
            commands::navigation::get_initial_page,
            commands::theme::get_theme_css,
            commands::about::get_system_info,
            commands::about::set_hostname,
            commands::service::get_service_status,
            commands::service::service_action,
            commands::service::open_logs,
            commands::breadclip::open_breadclip,
            commands::bread::get_bread_config,
            commands::bread::save_bread_config,
            commands::bread::list_bread_modules,
            commands::breadbug::get_breadbug_settings,
            commands::breadbug::save_breadbug_settings,
            commands::breadbug::breadbug_history,
            commands::breadbug::breadbug_delete_report,
            commands::breadbug::breadbug_clear_queue,
            commands::breadbug::breadbug_wipe_local,
            commands::breadbug::open_breadbug,
            commands::breadbug::open_breadbug_privacy,
            commands::breadbug::report_frontend_error,
            commands::breadpad::get_breadpad_config,
            commands::breadpad::save_breadpad_config,
            commands::breadsearch::get_breadsearch_config,
            commands::breadsearch::save_breadsearch_config,
            commands::breadram::get_breadram_config,
            commands::breadram::save_breadram_config,
            commands::breadram::apply_breadram_profile,
            commands::breadram::breadram_installed,
            commands::breadram::breadram_status,
            commands::breadram::breadram_actions,
            commands::breadram::set_breadram_mode,
            commands::breadram::set_breadram_protection,
            commands::breadbar::get_breadbar_css,
            commands::breadbar::save_breadbar_css,
            commands::breadbar::get_breadbar_style,
            commands::breadbar::save_breadbar_style,
            commands::breadbox::get_breadbox_contexts,
            commands::breadbox::save_breadbox_contexts,
            commands::breadcrumbs::get_breadcrumbs_config,
            commands::breadcrumbs::get_current_place,
            commands::breadcrumbs::set_current_place,
            commands::breadcrumbs::save_breadcrumbs_config,
            commands::breadpaper::get_current_wallpaper,
            commands::breadpaper::set_wallpaper,
            commands::breadpaper::get_wallpapers_by_output,
            commands::breadpaper::set_wallpaper_on,
            commands::breadpaper::list_wallpaper_library,
            commands::breadpaper::wallpaper_library_dir_display,
            commands::shell_theme::list_shell_themes,
            commands::shell_theme::get_active_shell_theme,
            commands::shell_theme::set_active_shell_theme,
            commands::shell_theme::restart_shell_apps,
            commands::appearance::get_appearance,
            commands::appearance::save_appearance,
            commands::autostart::get_autostart_entries,
            commands::autostart::save_autostart_entries,
            commands::hyprland::get_live_monitors,
            commands::hyprland::get_monitor_rules,
            commands::hyprland::save_monitor_rules,
            commands::display_guard::apply_display_layout,
            commands::display_guard::keep_display_layout,
            commands::display_guard::revert_display_layout,
            commands::display_guard::display_guard_status,
            commands::hyprland::open_hyprland_conf,
            commands::hyprland::open_keybinds_viewer,
            commands::keybinds::get_keybinds,
            commands::keybinds::save_keybinds,
            commands::sound::get_sound_section,
            commands::sound::set_default_sound_device,
            commands::sound::set_sound_volume,
            commands::sound::set_sound_mute,
            commands::sound::open_mixer,
            commands::sound::get_app_streams,
            commands::sound::set_app_stream_volume,
            commands::sound::set_app_stream_mute,
            commands::sound::watch_sound,
            commands::datetime::get_datetime_info,
            commands::datetime::set_timezone,
            commands::datetime::set_ntp_enabled,
            commands::power::get_power_info,
            commands::power::get_battery_history,
            commands::power::get_brightness,
            commands::power::set_brightness,
            commands::power::set_charge_threshold,
            commands::power::set_battery_protection,
            commands::network::get_network_info,
            commands::network::set_wifi_radio,
            commands::network::scan_wifi,
            commands::network::connect_wifi,
            commands::network::open_connection_editor,
            commands::bluetooth::get_adapter_powered,
            commands::bluetooth::get_bluetooth_state,
            commands::bluetooth::start_bluetooth_service,
            commands::bluetooth::set_adapter_powered,
            commands::bluetooth::get_paired_devices,
            commands::bluetooth::scan_bluetooth,
            commands::bluetooth::bt_connect,
            commands::bluetooth::bt_disconnect,
            commands::bluetooth::bt_forget,
            commands::bluetooth::bt_pair,
            commands::firewall::get_firewall_service_active,
            commands::firewall::get_firewall_status,
            commands::firewall::set_firewall_enabled,
            commands::firewall::add_firewall_rule,
            commands::firewall::remove_firewall_rule,
            commands::firewall::remove_firewall_allow,
            commands::users::get_users_info,
            commands::users::change_password,
            commands::users::remove_user,
            commands::users::add_user,
            commands::streaming::bakery_update,
            commands::streaming::bakery_list,
            commands::streaming::bakery_update_all,
            commands::streaming::bakery_install,
            commands::streaming::pacman_system_update,
            commands::streaming::pacman_install,
            commands::streaming::fwupd_refresh,
            commands::streaming::fwupd_update,
            commands::packages::get_installed_packages,
            commands::aur::search_aur,
            commands::aur::install_aur_package,
            commands::firmware::get_updatable_firmware,
            commands::secureboot::get_secure_boot_status,
            commands::secureboot::enable_secure_boot,
            commands::snapshots::get_snapshot_availability,
            commands::snapshots::get_snapshots,
            commands::snapshots::create_update_snapshot,
            commands::snapshots::create_manual_snapshot,
            commands::snapshots::delete_snapshot,
            commands::snapshots::restore_snapshot,
            commands::snapshots::reboot_system,
            commands::breadlock::get_breadlock_config,
            commands::breadlock::save_breadlock_config,
            commands::breadlock::breadlock_example_path,
            commands::breadlock::open_breadlock_config,
            commands::breadlock::open_breadlock_example,
            commands::breadlock::lock_session,
            commands::breadshot::get_breadshot_config,
            commands::breadshot::save_breadshot_config,
            commands::breadshot::get_breadshot_binds,
            commands::breadshot::breadshot_region_clipboard,
            commands::breadhelp::open_breadhelp,
            commands::updates::get_updates_status,
            commands::nvidia::get_nvidia_offer,
            commands::nvidia::nvidia_setup,
            commands::printing::get_printers,
            commands::printing::set_default_printer,
            commands::printing::add_ipp_printer,
            commands::printing::open_printer_settings,
            commands::vpn::get_vpn_connections,
            commands::vpn::vpn_connect,
            commands::vpn::vpn_disconnect,
            commands::vpn::vpn_import,
            commands::nightlight::get_nightlight,
            commands::nightlight::set_nightlight,
            commands::ime::get_ime_status,
            commands::ime::set_ime_enabled,
            commands::ime::open_fcitx_config,
            commands::a11y::get_a11y_status,
            commands::a11y::set_cursor_zoom,
            commands::a11y::set_orca_running,
            commands::a11y::open_kmag,
            commands::defaults::get_default_apps,
            commands::defaults::save_default_apps,
            commands::channel::get_bakery_track,
            commands::channel::set_bakery_track,
            commands::backup::get_backup_config,
            commands::backup::save_backup_config,
            commands::backup::restic_init,
            commands::backup::restic_backup,
            commands::backup::restic_restore_dry_run,
            commands::backup::restic_restore,
            commands::backup::list_restic_snapshots,
            commands::optional::get_optional_software,
            commands::optional::enable_flathub,
        ])
        .build(tauri::generate_context!())
        .expect("error while building tauri application")
        .run(|app, event| match event {
            tauri::RunEvent::MainEventsCleared => breadbug::tick(),
            // A display change nobody confirmed is undone before the process
            // goes away, however the window was closed.
            tauri::RunEvent::Exit => {
                if let Some(guard) = app.try_state::<commands::display_guard::DisplayGuard>() {
                    guard.revert_on_exit();
                }
            }
            _ => {}
        });
}
