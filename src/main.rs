//! BOS Settings. Pages are built in `pagedata.rs` and drawn by `ui/`. Their
//! values are read from BOS configuration and from services.

mod apps;
mod backup;
mod bluetooth;
mod bread;
mod breadbar;
mod breadbox;
mod breadbug;
mod breadpad;
mod breadram;
mod breadsearch;
mod breadshot;
mod config;
mod crash;
mod data;
mod desktop;
mod display_rescue;
mod displays;
mod extra_icons;
mod firewall;
mod icons;
mod ime;
mod knead_theme;
mod lock;
mod network;
mod nightlight;
mod notifications;
mod nvidia;
mod pagedata;
mod power_settings;
mod prefs;
mod search;
mod secureboot;
mod service;
mod shell_preview;
mod shortcuts;
mod sound;
mod startup;
mod theme;
mod updates;
mod users;
mod util;

use slint::Model;
use std::rc::Rc;

slint::include_modules!();

#[cfg(test)]
mod tests {
    #[test]
    fn modules_link() {
        let _ = super::data::Appearance::default();
    }

    #[test]
    fn operation_stage_covers_stacked_and_standalone_update_rows() {
        // Every long-running row id on the update pages must begin an
        // update (busy lock plus stage), standalone and stacked alike:
        // missing ids ran unlocked with no progress state at all.
        for id in [
            "upd-fw-foot",
            "firmware-foot",
            "upd-channel-update",
            "channel-update",
            "nvidia-setup",
            "secureboot-enable",
            "upd:bakery:bos-settings",
            "upd-one-pacman",
            "upd-one-bakery",
        ] {
            assert_eq!(
                super::operation_stage("updates", id, "action"),
                Some("Working…"),
                "{id} on updates"
            );
        }
        assert_eq!(
            super::operation_stage("firmware", "firmware-foot", "secondary"),
            Some("Working…")
        );
        assert_eq!(
            super::operation_stage("updates", "upd-one-firmware", "action"),
            None,
            "navigation to the Firmware section is not a long operation"
        );
    }

    #[test]
    fn attention_rows_pending_match_svelte_preload_home() {
        // Home.svelte with every read still pending: cache null, updates
        // null, backup null.
        let rows = super::attention_rows(None, 0, false, true, false, true);
        let got: Vec<(String, String, String)> = rows
            .iter()
            .map(|row| {
                (
                    row.label.to_string(),
                    row.action.to_string(),
                    row.destination.to_string(),
                )
            })
            .collect();
        assert_eq!(
            got,
            vec![
                (
                    "Review disk space".into(),
                    "Manage".into(),
                    "storage".into()
                ),
                ("Updates".into(), "Review".into(), "updates".into()),
                ("Backup & restore".into(), "Set up".into(), "restore".into()),
            ]
        );
        assert!(rows[1].primary);
        assert_eq!(
            rows[1].hint.as_str(),
            "System packages, bread apps and firmware."
        );
    }

    #[test]
    fn attention_rows_loaded_carry_real_values() {
        let rows = super::attention_rows(Some(5 * 1024_u64.pow(3)), 7, false, false, false, false);
        assert_eq!(rows[0].label.as_str(), "5.0 GiB in caches and Trash");
        assert_eq!(rows[1].label.as_str(), "7 updates ready");
        assert_eq!(rows[2].label.as_str(), "Set up a file backup");
        assert_eq!(rows[2].action.as_str(), "Set up");

        let rows = super::attention_rows(None, 0, true, false, true, false);
        assert_eq!(rows[0].label.as_str(), "Review disk space");
        assert_eq!(rows[1].label.as_str(), "No package updates found");
        assert_eq!(
            rows[1].hint.as_str(),
            "Some update checks failed. Open Updates for details."
        );
        assert_eq!(rows[2].label.as_str(), "Your file backup");
        assert_eq!(rows[2].action.as_str(), "Review");
    }

    #[test]
    fn updates_badge_hidden_until_count_loads() {
        // Sidebar.svelte renders the badge only when the pending total
        // is non-zero, and updateCounts(null) is 0, so the pre-load
        // badge is empty.
        let pending = super::nav_items(0);
        let updates = pending
            .iter()
            .find(|item| item.id.as_str() == "updates")
            .unwrap();
        assert_eq!(updates.badge.as_str(), "");

        let loaded = super::nav_items(12);
        let updates = loaded
            .iter()
            .find(|item| item.id.as_str() == "updates")
            .unwrap();
        assert_eq!(updates.badge.as_str(), "12");
    }

    #[test]
    fn known_pages_accept_aliases_and_their_sections() {
        assert!(super::known_page("home"));
        assert!(super::known_page("network"));
        assert!(super::known_page("vpn"));
        assert!(super::known_page("nightlight"));
        assert!(!super::known_page("not-a-page"));
    }
}

fn main() -> anyhow::Result<()> {
    let _ = process_start();
    let args: Vec<String> = std::env::args().collect();
    if let Some(position) = args
        .iter()
        .position(|arg| arg == "--dump-page" || arg == "--dump-pages")
    {
        let all = args[position] == "--dump-pages";
        let requested = if all {
            None
        } else {
            Some(
                args.get(position + 1)
                    .ok_or_else(|| anyhow::anyhow!("--dump-page needs a page id"))?
                    .as_str(),
            )
        };
        let ids: Vec<String> = match requested {
            Some(id) => vec![page_destination(id).to_string()],
            None => nav_items(0)
                .iter()
                .map(|item| item.id.to_string())
                .collect(),
        };
        let mut pages = serde_json::Map::new();
        for id in ids {
            pages.insert(id.clone(), serde_json::to_value(pagedata::load(&id))?);
        }
        println!("{}", serde_json::to_string_pretty(&pages)?);
        return Ok(());
    }
    if args.iter().any(|arg| arg == "--scheduled-backup") {
        return backup::scheduled_backup().map_err(anyhow::Error::msg);
    }
    if args.iter().any(|arg| arg == "--display-watchdog") {
        display_rescue::run_watchdog(&args);
        return Ok(());
    }
    crash::enable(
        "settings",
        crash::options(env!("CARGO_PKG_VERSION")),
        "BOS_SETTINGS_TEST_PANIC_AFTER_TICKS",
    );
    let mut instance = None;
    if !args
        .iter()
        .any(|arg| arg == "--screenshot" || arg == "--output")
    {
        let target = args.windows(2).rfind(|pair| pair[0] == "--page");
        match single_instance(target.map_or("", |pair| pair[1].as_str()))? {
            Instance::Primary(lock, listener) => instance = Some((lock, listener)),
            Instance::Forwarded => return Ok(()),
            Instance::Standalone => {}
        }
    }
    display_rescue::recover_at_start();
    display_rescue::revert_on_signal();
    let window = AppWindow::new()?;
    // Wayland app_id so class-based Hyprland window rules written for the
    // old app match this window too (BSET-184). Set before the window
    // is shown; the winit adapter reads it when creating the surface.
    let _ = slint::set_xdg_app_id("bos-settings");
    let _instance_lock = instance.map(|(lock, listener)| {
        let weak = window.as_weak();
        std::thread::spawn(move || {
            use std::io::Read;
            for client in listener.incoming().map_while(Result::ok) {
                let _ = client.set_read_timeout(Some(std::time::Duration::from_secs(1)));
                let mut target = String::new();
                if client.take(512).read_to_string(&mut target).is_ok() {
                    let _ = weak.upgrade_in_event_loop(move |window| {
                        if !target.is_empty() {
                            let target = page_destination(&target).to_string();
                            window.set_page(target.as_str().into());
                            remember_page(&target);
                        }
                        let _ = window.show();
                    });
                }
            }
        });
        lock
    });
    if let Some(all) = bread_ui::look::palette_path().and_then(|p| bread_ui::look::read_palette(&p))
    {
        apply_palette_from(&window, &all, false);
    }
    apply_metrics(&window);
    window.set_search_icon(icons::SEARCH.into());
    set_nav(&window, 0);
    window.set_tasks(slint::ModelRc::new(slint::VecModel::from(home_tasks())));

    // First painted frame is the full shell: sidebar plus the Home
    // skeleton (greeting, lede, placeholder tiles and attention rows in
    // their old pre-data states). The skeleton only reads local
    // files, so it lands before the event loop starts instead of leaving
    // the main pane empty while the slow reads run.
    apply_home_data(&window, &data::home_skeleton(), true, true);
    startup_marker("shell applied");

    // Reading the system state shells out to nmcli, upower and pacman, and
    // decoding wallpapers takes seconds, so none of it runs before first
    // paint. Each group applies as soon as its data lands: Home's fast
    // half (tiles, lede, summaries) first, then its slow half (update
    // count and cache sizes) with the sidebar badge, and Appearance and
    // About on their own threads so neither waits behind Home.
    let home_state = std::sync::Arc::new(std::sync::Mutex::new(HomeState::default()));
    let load_weak = window.as_weak();
    let load_state = home_state.clone();
    std::thread::spawn(move || {
        // The slow phase runs beside the fast phase instead of after it:
        // both touch disjoint fields, and the fast half still applies the
        // moment it lands while the bakery dry run continues behind it.
        let slow = std::thread::scope(|scope| {
            let slow = scope.spawn(data::load_home_slow);
            let first = data::load_home_fast();
            let weak = load_weak.clone();
            let state = load_state.clone();
            let _ = slint::invoke_from_event_loop(move || {
                if let Some(window) = weak.upgrade() {
                    let mut state = state.lock().unwrap();
                    // A tile clicked during startup already has newer data.
                    if state.fast.is_none() {
                        state.fast = Some(first);
                    }
                    state.show(&window);
                }
            });
            slow.join().unwrap_or(data::HomeSlow {
                cache_bytes: None,
                update_count: 0,
                update_error: true,
                note: Some("Updates: update check failed.".into()),
            })
        });
        let _ = slint::invoke_from_event_loop(move || {
            let Some(window) = load_weak.upgrade() else {
                return;
            };
            set_nav(&window, slow.update_count);
            let mut state = load_state.lock().unwrap();
            state.slow = Some(slow);
            state.show(&window);
            startup_marker("home ready");
        });
    });

    let appearance_weak = window.as_weak();
    std::thread::spawn(move || {
        let appearance = data::load_appearance();
        let bar = desktop::load_bar();
        let _ = slint::invoke_from_event_loop(move || {
            if let Some(window) = appearance_weak.upgrade() {
                apply_appearance(&window, &appearance);
                apply_bar_settings(&window, &bar);
            }
        });
    });

    let about_weak = window.as_weak();
    std::thread::spawn(move || {
        let about = data::load_about();
        let _ = slint::invoke_from_event_loop(move || {
            if let Some(window) = about_weak.upgrade() {
                apply_about(&window, &about);
            }
        });
    });

    let extra_weak = window.as_weak();
    std::thread::spawn(move || {
        let extra = data::load_extra();
        let wallpaper = extra.wallpaper.clone();
        let paths: Vec<(String, String)> = extra
            .library
            .iter()
            .map(|item| (item.name.clone(), item.path.clone()))
            .collect();
        let meta_weak = extra_weak.clone();
        let _ = slint::invoke_from_event_loop(move || {
            if let Some(window) = meta_weak.upgrade() {
                apply_extra(&window, &extra);
            }
        });
        // Slint image handles are not Send, so decode to pixels here and
        // build the images back on the event loop.
        if let Some(rgba) = wallpaper
            .as_deref()
            .and_then(|path| decode_image(path, 1400, 800))
            .map(|mut rgba| {
                rgba.round_corners(HERO_RADIUS);
                rgba
            })
        {
            let weak = extra_weak.clone();
            let _ = slint::invoke_from_event_loop(move || {
                if let Some(window) = weak.upgrade() {
                    window.set_wallpaper(image_from_rgba(rgba));
                }
            });
        }
        let thumbs: Vec<(String, String, Option<Rgba>)> = paths
            .into_iter()
            .map(|(name, path)| {
                let rgba = decode_image(&path, 320, 200).map(|mut rgba| {
                    rgba.round_corners(THUMB_RADIUS);
                    rgba
                });
                (name, path, rgba)
            })
            .collect();
        let _ = slint::invoke_from_event_loop(move || {
            let Some(window) = extra_weak.upgrade() else {
                return;
            };
            let items: Vec<WallpaperThumb> = thumbs
                .into_iter()
                .filter_map(|(name, path, rgba)| {
                    Some(WallpaperThumb {
                        name: name.into(),
                        path: path.into(),
                        image: image_from_rgba(rgba?),
                    })
                })
                .collect();
            window.set_library(slint::ModelRc::new(slint::VecModel::from(items)));
        });
    });

    let window_weak = window.as_weak();
    window.on_tile_clicked(move |id| {
        let Some(window) = window_weak.upgrade() else {
            return;
        };
        if id.as_str() == "appearance" {
            window.set_page("appearance".into());
            return;
        }
        let action = id.to_string();
        // Dim the tile until the change lands; that also stops a second
        // click from undoing the first.
        let tiles = window.get_tiles();
        for index in 0..tiles.row_count() {
            if let Some(mut tile) = tiles.row_data(index).filter(|tile| tile.id == id) {
                tile.enabled = false;
                tiles.set_row_data(index, tile);
            }
        }
        let weak = window.as_weak();
        let state = home_state.clone();
        std::thread::spawn(move || {
            let mut navigate: Option<String> = None;
            let result = match action.as_str() {
                "wifi" => {
                    let on = data::wifi_on();
                    data::set_wifi_radio(!on)
                }
                "bluetooth" => {
                    let on = data::bluetooth_on();
                    data::set_bluetooth_power(!on)
                }
                "night" => {
                    let mut cfg = crate::nightlight::load();
                    cfg.enabled = !cfg.enabled;
                    crate::nightlight::save(&cfg)
                }
                "dnd" => data::toggle_dnd(),
                "power" => {
                    let (automatic, current, profiles) = data::power_choice();
                    if automatic {
                        Err("Automatic power mode is on".into())
                    } else if profiles.is_empty() {
                        // Home.svelte opens Power when TLP profiles can be set
                        // up instead of cycling an empty list.
                        navigate = Some("power".into());
                        Ok(())
                    } else {
                        let index = profiles.iter().position(|profile| profile == &current);
                        let next_index = match index {
                            Some(index) => (index + 1) % profiles.len(),
                            None => 0,
                        };
                        data::set_power_mode(&profiles[next_index])
                    }
                }
                "plane" => data::set_airplane(!data::airplane_on()),
                _ => Ok(()),
            };
            // No tile changes the update count or the cache size, so only
            // the fast half is read again.
            let home = data::load_home_fast();
            let _ = slint::invoke_from_event_loop(move || {
                let Some(window) = weak.upgrade() else {
                    return;
                };
                {
                    let mut state = state.lock().unwrap();
                    state.fast = Some(home);
                    state.show(&window);
                }
                if let Some(page) = navigate {
                    window.set_page(page.into());
                    return;
                }
                if let Err(error) = result {
                    window.set_home_status(format!("Could not apply that change: {error}").into());
                }
            });
        });
    });

    let window_weak = window.as_weak();
    window.on_appearance_changed(move || {
        let Some(window) = window_weak.upgrade() else {
            return;
        };
        let appearance = read_appearance(&window);
        match data::save_appearance(&appearance) {
            Ok(()) => window.set_appearance_status("".into()),
            Err(err) => window.set_appearance_status(err.into()),
        }
    });

    let window_weak = window.as_weak();
    window.on_bar_position_changed(move |index| {
        let Some(window) = window_weak.upgrade() else {
            return;
        };
        let position = desktop::position_name(index.max(0) as usize);
        match desktop::save_bar_position(position) {
            Ok(()) => window.set_appearance_status("".into()),
            Err(err) => {
                window.set_appearance_status(
                    format!("Could not save the bar position: {err}").into(),
                );
                apply_bar_settings(&window, &desktop::load_bar());
            }
        }
    });

    let window_weak = window.as_weak();
    window.on_bar_item_changed(move |id, shown| {
        let Some(window) = window_weak.upgrade() else {
            return;
        };
        match desktop::save_bar_item(id.as_str(), shown) {
            Ok(()) => window.set_appearance_status("".into()),
            Err(err) => {
                window.set_appearance_status(format!("Could not save the bar item: {err}").into());
                apply_bar_settings(&window, &desktop::load_bar());
            }
        }
    });

    // Keep the Svelte screenshot invocation while accepting the original
    // Slint shorthand `--page VIEW --screenshot FILE`.
    let mut page = None;
    let mut screenshot = None;
    let mut output = None;
    let mut width: Option<u32> = None;
    let mut height: Option<u32> = None;
    let mut args = std::env::args().skip(1);
    while let Some(arg) = args.next() {
        match arg.as_str() {
            "--page" => page = args.next(),
            "--screenshot" => screenshot = args.next(),
            "--output" => output = args.next(),
            "--width" => width = args.next().and_then(|value| value.parse::<u32>().ok()),
            "--height" => height = args.next().and_then(|value| value.parse::<u32>().ok()),
            _ => {}
        }
    }

    if output.is_some() {
        page = Some(
            screenshot
                .take()
                .ok_or_else(|| anyhow::anyhow!("--output requires --screenshot VIEW"))?,
        );
        screenshot = output;
        width = Some(width.unwrap_or(1920));
        height = Some(height.unwrap_or(1200));
    }
    if page.is_none() && screenshot.is_none() {
        page = saved_page();
    }
    let keep_session = screenshot.is_none();
    if let Some(page) = page {
        window.set_page(page_destination(&page).into());
    }
    if keep_session {
        remember_page(window.get_page().as_str());
    }
    let height = height.unwrap_or_else(|| {
        width
            .map(|w| (f64::from(w) * 840.0 / 1280.0).round() as u32)
            .unwrap_or(840)
    });
    window
        .window()
        .set_size(slint::PhysicalSize::new(width.unwrap_or(1280), height));

    // Kept alive past this block: a dropped Slint timer stops itself, and the
    // app would then run forever without ever taking the picture.
    let mut _screenshot_timer: Option<slint::Timer> = None;
    let screenshot_error = Rc::new(std::cell::RefCell::new(None));
    if let Some(path) = screenshot {
        // Let the page load (it shells out to nmcli, upower and pacman) and
        // the first frames render before taking the picture.
        let weak = window.as_weak();
        let error_slot = screenshot_error.clone();
        let shot = slint::Timer::default();
        shot.start(
            slint::TimerMode::SingleShot,
            std::time::Duration::from_millis(5000),
            move || {
                if let Some(window) = weak.upgrade() {
                    match window
                        .window()
                        .take_snapshot()
                        .map_err(|error| error.to_string())
                        .and_then(|frame| save_png(&path, &frame))
                    {
                        Ok(()) => println!("wrote {path}"),
                        Err(error) => *error_slot.borrow_mut() = Some(error),
                    }
                }
                let _ = slint::quit_event_loop();
            },
        );
        _screenshot_timer = Some(shot);
    }

    // Responsive metrics follow window resizes via the changed width /
    // height handlers in app.slint. apply_metrics reads the real window
    // size and only writes properties when a value actually changes, so
    // this needs no polling timer (the old 50ms poll cost 20 idle
    // wakeups per second).
    {
        let metrics_weak = window.as_weak();
        window.on_metrics_changed(move || {
            if let Some(window) = metrics_weak.upgrade() {
                apply_metrics(&window);
            }
        });
    }

    let _look = {
        let look_weak = window.as_weak();
        let (knead_tx, knead_rx) = std::sync::mpsc::channel::<()>();
        if desktop::is_knead() {
            let worker_weak = window.as_weak();
            std::thread::spawn(move || {
                while knead_rx.recv().is_ok() {
                    while knead_rx.try_recv().is_ok() {}
                    let listing = knead_theme::load();
                    let _ = worker_weak.upgrade_in_event_loop(move |window| {
                        apply_knead_cards(&window, &listing);
                    });
                }
            });
        }
        desktop::follow_look(move || {
            let appearance = data::load_appearance();
            let bar = desktop::load_bar();
            let _ = look_weak.upgrade_in_event_loop(move |window| {
                apply_appearance(&window, &appearance);
                apply_bar_settings(&window, &bar);
            });
            let _ = knead_tx.send(());
        });
        let knead_weak = window.as_weak();
        let wall_weak = window.as_weak();
        bread_ui::follow!(
            move |all| {
                let w = knead_weak.clone();
                let _ = w.upgrade_in_event_loop(move |w| {
                    apply_palette_from(&w, &all, true);
                    apply_theme_cards(&w, &data::shell_themes());
                });
            },
            move |all| {
                if let Some(w) = wall_weak.upgrade() {
                    apply_palette_from(&w, &all, false);
                    apply_theme_cards(&w, &data::shell_themes());
                }
            }
        )
    };

    let weak = window.as_weak();
    window.on_theme_selected(move |id| {
        let Some(window) = weak.upgrade() else {
            return;
        };
        match data::set_theme(id.as_str()) {
            Ok(()) => {
                window.set_active_theme(id);
                window.set_appearance_status("".into());
            }
            Err(err) => window.set_appearance_status(err.into()),
        }
    });

    let weak = window.as_weak();
    window.on_wallpaper_selected(move |path| {
        if let Some(window) = weak.upgrade() {
            let output = wallpaper_output(&window);
            apply_wallpaper(&window, path.as_str(), output.as_deref());
        }
    });

    let weak = window.as_weak();
    window.on_choose_wallpaper(move || {
        let Some(window) = weak.upgrade() else {
            return;
        };
        if let Some(path) = data::choose_wallpaper() {
            let output = wallpaper_output(&window);
            apply_wallpaper(&window, &path, output.as_deref());
        }
    });

    let weak = window.as_weak();
    window.on_monitor_selected(move |name| {
        let Some(window) = weak.upgrade() else {
            return;
        };
        window.set_selected_monitor(name.clone());
        show_output_wallpaper(&window, name.as_str());
    });

    let weak = window.as_weak();
    window.on_same_all_changed(move |same| {
        let Some(window) = weak.upgrade() else {
            return;
        };
        window.set_same_on_all(same);
        if same {
            if let Some(path) = data::current_wallpaper().0 {
                show_wallpaper_path(&window, &path);
            }
        } else {
            let selected = window.get_selected_monitor().to_string();
            show_output_wallpaper(&window, &selected);
        }
    });

    let weak = window.as_weak();
    window.on_restart_shell(move || {
        let Some(window) = weak.upgrade() else {
            return;
        };
        let status = match data::restart_shell() {
            Ok(()) => "".to_string(),
            Err(err) => err,
        };
        window.set_appearance_status(status.into());
    });

    let weak = window.as_weak();
    window.on_text_changed(move || {
        let Some(window) = weak.upgrade() else {
            return;
        };
        let sizes = [12, 14, 16, 18];
        let fonts = ["Varela Round", "Inter", "Noto Sans"];
        let size = sizes[(window.get_text_size_index().max(0) as usize).min(3)];
        let font = fonts[(window.get_font_index().max(0) as usize).min(2)];
        let status = match data::save_text(size, font) {
            Ok(()) => String::new(),
            Err(err) => err,
        };
        window.set_appearance_status(status.into());
    });

    let weak = window.as_weak();
    window.on_copy_info(move || {
        let Some(window) = weak.upgrade() else {
            return;
        };
        let text = format!(
            "{} {}\nKernel: {}\nCPU: {}\nGPU: {}\nMemory: {}\nChannel: {}",
            window.get_about_os(),
            window.get_about_version(),
            window.get_about_kernel(),
            window.get_about_cpu(),
            window.get_about_gpu(),
            window.get_about_memory(),
            window.get_about_channel()
        );
        let status = match data::copy_to_clipboard(&text) {
            Ok(()) => "System info copied.".to_string(),
            Err(err) => err,
        };
        window.set_about_status(status.into());
    });

    let weak = window.as_weak();
    window.on_run_checks(move || {
        let Some(window) = weak.upgrade() else {
            return;
        };
        window.set_about_status("Checking…".into());
        let check_weak = window.as_weak();
        std::thread::spawn(move || {
            let checks = data::health_checks();
            let _ = slint::invoke_from_event_loop(move || {
                let Some(window) = check_weak.upgrade() else {
                    return;
                };
                let rows: Vec<AboutCheck> = checks
                    .iter()
                    .map(|check| AboutCheck {
                        name: check.name.clone().into(),
                        ok: check.ok,
                        output: check.output.clone().into(),
                    })
                    .collect();
                window.set_about_checks(slint::ModelRc::new(slint::VecModel::from(rows)));
                window.set_about_status("".into());
            });
        });
    });

    // ---- Pages built from the shared Group/Row pieces -------------------
    // The sidebar owns `page`. app.slint's changed-page handler calls
    // page-changed on every navigation (sidebar clicks, search jumps, tile
    // actions, second-instance forwards), and PageLoader::check loads the
    // page off the UI thread. Sound events poke sound-changed from the
    // pactl watcher thread. The only timer left is the progress ticker,
    // which runs solely while an update operation streams progress onto a
    // visible progress page. Nothing polls at idle any more.
    let pending_focus =
        std::sync::Arc::new(std::sync::Mutex::new(Option::<(String, String)>::None));
    let last_page = std::sync::Arc::new(std::sync::Mutex::new(
        Option::<(String, pagedata::Page)>::None,
    ));
    let loader = Rc::new(PageLoader {
        state: std::sync::Arc::new(PageState {
            loaded: std::sync::Arc::new(std::sync::Mutex::new(String::new())),
            shown: std::sync::Arc::new(std::sync::Mutex::new(String::new())),
            busy: std::sync::Arc::new(std::sync::Mutex::new(String::new())),
            pending_focus: pending_focus.clone(),
            last_page: last_page.clone(),
        }),
        weak: window.as_weak(),
        update_revision: std::cell::Cell::new(0),
        progress_timer: slint::Timer::default(),
        progress_running: std::cell::Cell::new(false),
        patience: slint::Timer::default(),
    });
    {
        let loader = loader.clone();
        let weak = window.as_weak();
        window.on_page_changed(move || {
            if let Some(window) = weak.upgrade() {
                if keep_session {
                    remember_page(window.get_page().as_str());
                }
                apply_place(&window);
            }
            loader.check();
        });
    }
    {
        let loader = loader.clone();
        window.on_sound_changed(move || loader.sound_changed());
    }
    crate::sound::watch_sound({
        let weak = window.as_weak();
        move || {
            let _ = weak.upgrade_in_event_loop(|window| {
                window.invoke_sound_changed();
            });
        }
    });
    // Covers the initial page (including --page for screenshots), which no
    // changed-page event fires for.
    apply_place(&window);
    loader.check();

    let writes = std::sync::Arc::new(std::sync::Mutex::new(()));
    let act_weak = window.as_weak();
    let row_writes = writes.clone();
    let act_last_page = last_page.clone();
    let act_loader = loader.clone();
    window.on_page_act(move |block, row, action| {
        let Some(window) = act_weak.upgrade() else {
            return;
        };
        let action = action.to_string();
        if let Some(target) = action.strip_prefix("open:") {
            window.set_page(target.into());
            return;
        }
        let page = window.get_page().to_string();
        let expected_id = window
            .get_page_blocks()
            .row_data(block as usize)
            .and_then(|block| block.rows.row_data(row as usize))
            .map(|row| row.id.to_string());
        let stage_line = expected_id
            .as_deref()
            .and_then(|id| operation_stage(&page, id, &action));
        let updating = stage_line.is_some();
        if is_progress_page(&page) && window.get_update_busy() {
            return;
        }
        if let Some(stage_line) = stage_line {
            begin_update(&window, stage_line);
            // Start the progress ticker now that update-busy is set; it
            // stops itself once the operation ends.
            act_loader.check();
        }
        let weak = window.as_weak();
        let writes = row_writes.clone();
        let last_page = act_last_page.clone();
        std::thread::spawn(move || {
            let _write = writes.lock().unwrap();
            let data = pagedata::apply_action(
                &page,
                block as usize,
                row as usize,
                expected_id.as_deref(),
                &action,
            );
            let _ = slint::invoke_from_event_loop(move || {
                if let Some(window) = weak.upgrade() {
                    if updating {
                        end_update(&window);
                    }
                    if window.get_page().as_str() == page {
                        *last_page.lock().unwrap() = Some((page.clone(), data.clone()));
                        apply_page(&window, data);
                    }
                }
            });
        });
    });

    let block_weak = window.as_weak();
    let block_writes = writes.clone();
    let block_last_page = last_page.clone();
    let block_loader = loader.clone();
    window.on_page_block_act(move |block, action| {
        let Some(window) = block_weak.upgrade() else {
            return;
        };
        let page = window.get_page().to_string();
        let action = action.to_string();
        let updating = page == "updates" && matches!(action.as_str(), "action" | "again");
        if updating {
            if window.get_update_busy() {
                return;
            }
            begin_update(
                &window,
                if action == "again" {
                    "Checking for updates…"
                } else {
                    "Preparing updates…"
                },
            );
            // Start the progress ticker now that update-busy is set.
            block_loader.check();
        }
        let weak = window.as_weak();
        let writes = block_writes.clone();
        let last_page = block_last_page.clone();
        std::thread::spawn(move || {
            let _write = writes.lock().unwrap();
            let data = pagedata::apply_block_action(&page, block as usize, &action);
            let _ = slint::invoke_from_event_loop(move || {
                if let Some(window) = weak.upgrade() {
                    if updating {
                        end_update(&window);
                    }
                    if window.get_page().as_str() == page {
                        *last_page.lock().unwrap() = Some((page.clone(), data.clone()));
                        apply_page(&window, data);
                    }
                }
            });
        });
    });

    let chip_weak = window.as_weak();
    let chip_last_page = last_page.clone();
    window.on_page_chip(move |block, chip| {
        let Some(window) = chip_weak.upgrade() else {
            return;
        };
        let page = window.get_page().to_string();
        let weak = window.as_weak();
        let writes = writes.clone();
        let last_page = chip_last_page.clone();
        std::thread::spawn(move || {
            let _write = writes.lock().unwrap();
            let data = pagedata::select_chip(&page, block as usize, chip as usize);
            let _ = slint::invoke_from_event_loop(move || {
                if let Some(window) = weak.upgrade().filter(|w| w.get_page().as_str() == page) {
                    *last_page.lock().unwrap() = Some((page.clone(), data.clone()));
                    apply_page(&window, data);
                }
            });
        });
    });

    window.set_show_advanced(advanced_flag().exists());
    window.set_knead(desktop::is_knead());
    let advanced_weak = window.as_weak();
    window.on_advanced_picked(move |on| {
        let Some(window) = advanced_weak.upgrade() else {
            return;
        };
        window.set_show_advanced(on);
        if let Err(error) = save_advanced(on) {
            eprintln!("could not remember the advanced settings switch: {error}");
        }
    });

    let answer_weak = window.as_weak();
    window.on_display_answer(move |keep| {
        if let Some(window) = answer_weak.upgrade() {
            answer_display(&window, keep);
        }
    });

    // ---- Settings search palette (BSET-137) ---------------------------
    let search_weak = window.as_weak();
    window.on_search_requested(move || {
        let Some(window) = search_weak.upgrade() else {
            return;
        };
        window.set_search_query("".into());
        apply_search_results(&window, "");
        window.set_search_selected(0);
    });
    let search_weak = window.as_weak();
    window.on_search_changed(move |query| {
        let Some(window) = search_weak.upgrade() else {
            return;
        };
        apply_search_results(&window, &query);
        window.set_search_selected(0);
    });
    let search_weak = window.as_weak();
    let choose_pending = pending_focus.clone();
    let choose_last_page = last_page.clone();
    window.on_search_choose(move |index| {
        let Some(window) = search_weak.upgrade() else {
            return;
        };
        let Some(hit) = window.get_search_results().row_data(index as usize) else {
            return;
        };
        window.set_search_open(false);
        let target_page = hit.page.to_string();
        let target_label = hit.target.to_string();
        window.set_page_focus_block(-1);
        window.set_page_focus_label("".into());
        // Native pages have no spec blocks to focus into; just open them.
        if matches!(target_page.as_str(), "home" | "appearance" | "about") {
            *choose_pending.lock().unwrap() = None;
            window.set_page_scroll(0.0);
            window.set_page(target_page.into());
            return;
        }
        if window.get_page().as_str() == target_page.as_str() {
            // Already on the page: resolve against the cached copy and
            // land on the section without reloading the page.
            let cached = choose_last_page
                .lock()
                .unwrap()
                .clone()
                .filter(|(id, _)| id == &target_page)
                .map(|(_, page)| page);
            match cached
                .as_ref()
                .and_then(|page| search::focus_in_page(page, &target_label))
            {
                Some((block, label)) => {
                    let scroll = search::estimate_scroll(cached.as_ref().unwrap(), block);
                    settle_page_focus(&window, Some((block, label, scroll)));
                }
                None => window.set_page_scroll(0.0),
            }
            return;
        }
        *choose_pending.lock().unwrap() = Some((target_page.clone(), target_label));
        window.set_page(target_page.into());
    });

    let weak = window.as_weak();
    window.window().on_close_requested(move || {
        let _ = weak.upgrade();
        displays::revert_on_exit();
        // Closing must quit. Slint only offers hide-or-keep here, and hiding
        // the only window left the process running with no way back, so stop
        // the event loop as well.
        let _ = slint::quit_event_loop();
        slint::CloseRequestResponse::HideWindow
    });
    // Tells breadd that the window has not frozen.
    let alive = slint::Timer::default();
    let every = std::time::Duration::from_secs(2);
    alive.start(slint::TimerMode::Repeated, every, crash::tick);
    window.run()?;
    if let Some(error) = screenshot_error.borrow_mut().take() {
        anyhow::bail!("screenshot failed: {error}");
    }
    Ok(())
}

/// Loader state shared with worker threads. Everything here is
/// Arc/Mutex/Atomic so the load-completion closure can cross to the
/// worker thread and back; the progress timer is not Send, so it stays
/// in PageLoader, which lives on the event-loop thread only.
struct PageState {
    /// Page whose data is loaded (or being applied from the thread).
    loaded: std::sync::Arc<std::sync::Mutex<String>>,
    /// Page whose real data is mounted right now. A navigation to a
    /// different page applies that page's shell immediately; a reload of
    /// the page already showing, like Sound after a volume change, keeps
    /// its mounted data instead of flashing the shell.
    shown: std::sync::Arc<std::sync::Mutex<String>>,
    /// Page that is being loaded, or nothing.
    busy: std::sync::Arc<std::sync::Mutex<String>>,
    pending_focus: std::sync::Arc<std::sync::Mutex<Option<(String, String)>>>,
    last_page: std::sync::Arc<std::sync::Mutex<Option<(String, pagedata::Page)>>>,
}

/// Loads spec pages on navigation, driven by events instead of a poll:
/// `page-changed` from app.slint for navigations, `sound-changed` from the
/// pactl watcher for Sound reloads, and a progress ticker that only runs
/// while an update operation is busy on a progress page.
struct PageLoader {
    state: std::sync::Arc<PageState>,
    weak: slint::Weak<AppWindow>,
    update_revision: std::cell::Cell<u64>,
    progress_timer: slint::Timer,
    progress_running: std::cell::Cell<bool>,
    /// Until a slow page says that it is loading.
    patience: slint::Timer,
}

impl PageLoader {
    fn check(self: &Rc<Self>) {
        let Some(window) = self.weak.upgrade() else {
            return;
        };
        let page = window.get_page().to_string();
        self.progress_tick(&window, &page);
        let state = &self.state;
        if page == *state.loaded.lock().unwrap() {
            show(&window, &page);
            return;
        }
        if page == "home" || page == "appearance" || page == "about" {
            leave_page(&window);
            show(&window, &page);
            *state.loaded.lock().unwrap() = page.clone();
            *state.shown.lock().unwrap() = page.clone();
            return;
        }
        if page == *state.busy.lock().unwrap() {
            return;
        }
        *state.busy.lock().unwrap() = page.clone();
        // Most pages load too quickly to notice, and the last one stays until
        // then. Only a slow one shows that it is loading.
        if page != *state.shown.lock().unwrap() {
            leave_page(&window);
            let (weak, waiting) = (self.weak.clone(), page.clone());
            let wait = std::time::Duration::from_millis(250);
            self.patience
                .start(slint::TimerMode::SingleShot, wait, move || {
                    let Some(window) = weak.upgrade() else { return };
                    let late = window.get_page() == waiting && window.get_shown_page() != waiting;
                    if late && !window.get_update_busy() {
                        apply_page(&window, pagedata::shell(&waiting));
                    }
                });
        }
        let state = self.state.clone();
        let weak = self.weak.clone();
        std::thread::spawn(move || {
            let data = pagedata::load(&page);
            let _ = slint::invoke_from_event_loop(move || {
                let Some(window) = weak.upgrade() else {
                    return;
                };
                // Another page may have been opened, and be loading by now.
                if *state.busy.lock().unwrap() == page {
                    state.busy.lock().unwrap().clear();
                }
                if window.get_page().as_str() == page.as_str() {
                    let focus_target = take_pending_focus(&state.pending_focus, &page);
                    let focus = focus_target
                        .as_deref()
                        .filter(|target| !target.is_empty())
                        .and_then(|target| {
                            search::focus_in_page(&data, target).map(|(block, label)| {
                                (block, label, search::estimate_scroll(&data, block))
                            })
                        });
                    *state.last_page.lock().unwrap() = Some((page.clone(), data.clone()));
                    apply_page(&window, data);
                    *state.shown.lock().unwrap() = page.clone();
                    if focus_target.is_some() {
                        settle_page_focus(&window, focus);
                    }
                    *state.loaded.lock().unwrap() = page.clone();
                }
                if window.get_page().as_str() == "sound" && crate::sound::take_changed() {
                    *state.loaded.lock().unwrap() = String::new();
                }
                // Re-enter check on the event loop: covers a navigation
                // (or sound change) that landed while this load ran, and
                // manages the progress ticker. This is where the old
                // 80ms poll spotted those changes on its next tick.
                window.invoke_page_changed();
            });
        });
    }

    fn sound_changed(self: &Rc<Self>) {
        let Some(window) = self.weak.upgrade() else {
            return;
        };
        let state = &self.state;
        if window.get_page().as_str() != "sound" {
            // Navigating to Sound loads fresh data anyway; just clear the
            // mark so it cannot trigger a redundant reload later.
            let _ = crate::sound::take_changed();
            return;
        }
        if *state.busy.lock().unwrap() == "sound" {
            // The in-flight load's completion re-check consumes the mark.
            return;
        }
        if crate::sound::take_changed() {
            *state.loaded.lock().unwrap() = String::new();
            self.check();
        }
    }

    /// Applies any new streamed progress for a progress page and keeps the
    /// 80ms ticker running only while an operation is busy there. Called
    /// from check() and from the ticker itself; stopping is sticky until a
    /// later check() sees update-busy again, so idle progress pages cost
    /// no wakeups.
    fn progress_tick(self: &Rc<Self>, window: &AppWindow, page: &str) {
        if is_progress_page(page) {
            if let Some(progress) = updates::progress_since(self.update_revision.get()) {
                self.update_revision.set(progress.revision);
                window.set_update_stage(progress.stage.into());
                window.set_update_steps(slint::ModelRc::new(slint::VecModel::from(
                    progress
                        .steps
                        .iter()
                        .map(|(label, state)| crate::UpdateStep {
                            label: label.clone().into(),
                            state: state.clone().into(),
                        })
                        .collect::<Vec<_>>(),
                )));
                window.set_update_log(
                    progress
                        .log
                        .into_iter()
                        .collect::<Vec<_>>()
                        .join("\n")
                        .into(),
                );
            }
        }
        let want_ticker = is_progress_page(page) && window.get_update_busy();
        if want_ticker && !self.progress_running.get() {
            self.progress_running.set(true);
            let loader = self.clone();
            self.progress_timer.start(
                slint::TimerMode::Repeated,
                std::time::Duration::from_millis(80),
                move || {
                    let Some(window) = loader.weak.upgrade() else {
                        loader.progress_timer.stop();
                        loader.progress_running.set(false);
                        return;
                    };
                    let page = window.get_page().to_string();
                    loader.progress_tick(&window, &page);
                },
            );
        } else if !want_ticker && self.progress_running.get() {
            self.progress_running.set(false);
            self.progress_timer.stop();
        }
    }
}

fn is_update_page(page: &str) -> bool {
    matches!(page, "updates" | "firmware" | "channel")
}

/// Pages whose long operations stream into the shared progress log
/// (BSET-136): the update pages plus Backup & restore, whose restic runs
/// stream through the same progress state. Unlike is_update_page this does
/// not drive the "Checking for updates" loading placeholder.
fn is_progress_page(page: &str) -> bool {
    is_update_page(page) || page == "restore"
}

/// The stage line shown while a long operation runs, by page and row id.
fn operation_stage(page: &str, id: &str, action: &str) -> Option<&'static str> {
    if is_update_page(page) {
        // Every long-running row id on the update pages, standalone and
        // stacked: the firmware foot row exists under both its standalone
        // id and the stacked upd- prefix, as do the channel update
        // buttons, and the NVIDIA setup streams like an update. Missing
        // any of them left that action running unlocked and unstaged.
        let known = id.starts_with("upd:bakery:")
            || matches!(
                id,
                "upd-one-pacman"
                    | "upd-one-bakery"
                    | "update-without-snapshot"
                    | "firmware-check"
                    | "firmware-install"
                    | "firmware-foot"
                    | "upd-fw-foot"
                    | "secureboot-enable"
                    | "channel"
                    | "channel-update"
                    | "upd-channel"
                    | "upd-channel-update"
                    | "nvidia-setup"
            );
        return known.then_some("Working…");
    }
    if page == "restore" {
        return Some(match (id, action) {
            ("backup-install", "action") => "Installing restic…",
            ("backup-now", "action") => "Backing up…",
            ("restic-actions", "action") => "Previewing restore…",
            ("restic-actions", "confirmed") => "Restoring…",
            ("snap-create", "action") => "Taking a snapshot…",
            (id, "restore") if id.starts_with("snap-actions:") => "Restoring snapshot…",
            (id, "action") if id.starts_with("snap-delete:") => "Deleting snapshot…",
            _ => return None,
        });
    }
    None
}

fn begin_update(window: &AppWindow, stage: &str) {
    updates::clear_progress(stage);
    window.set_update_busy(true);
    window.set_update_stage(stage.into());
    window.set_update_log("".into());
    window.set_page_status("".into());
}

fn end_update(window: &AppWindow) {
    updates::stage("");
    window.set_update_busy(false);
    window.set_update_stage("".into());
}

fn process_start() -> std::time::Instant {
    static START: std::sync::OnceLock<std::time::Instant> = std::sync::OnceLock::new();
    *START.get_or_init(std::time::Instant::now)
}

/// Startup phase timings, only with BOS_SETTINGS_STARTUP_TIMES set so
/// normal runs stay quiet. The shell marker fires when the skeleton is
/// applied (before the event loop, so the first frame paints it); the
/// home marker fires when the slow phase lands the full Home data.
fn startup_marker(phase: &str) {
    if std::env::var_os("BOS_SETTINGS_STARTUP_TIMES").is_some() {
        eprintln!(
            "STARTUP {phase} after {} ms",
            process_start().elapsed().as_millis()
        );
    }
}

fn page_destination(page: &str) -> &str {
    match page {
        "vpn" | "breadcrumbs" => "network",
        "hyprland" | "breadmon" => "displays",
        "breadpaper" => "appearance",
        "breadbar" | "breadbox" | "breadshot" | "breadclip" | "breadpad" | "breadsearch"
        | "breadhelp" | "more" => "desktop",
        "input" | "keybinds" => "keyboard",
        "breadlock" => "lock",
        "accessibility" => "a11y",
        "printing" => "printers",
        "apps" => "defaults",
        "optional" => "getapps",
        "breadbug" | "bugreports" | "firewall" => "privacy",
        "autostart" => "startup",
        "system" => "updates",
        other => other,
    }
}

fn resumed() -> bool {
    std::env::var_os("KNEAD_RESUME").is_some_and(|value| value == "1")
}

#[derive(serde::Serialize, serde::Deserialize)]
struct Session {
    page: String,
}

fn session_path() -> Option<std::path::PathBuf> {
    let absolute = |name| {
        std::env::var_os(name)
            .map(std::path::PathBuf::from)
            .filter(|path| path.is_absolute())
    };
    let base =
        absolute("XDG_STATE_HOME").or_else(|| Some(absolute("HOME")?.join(".local/state")))?;
    Some(base.join("bos-settings/session.json"))
}

fn known_page(page: &str) -> bool {
    let page = page_destination(page);
    PAGES.iter().any(|(id, ..)| *id == page) || INNER.iter().any(|(id, ..)| *id == page)
}

/// The page that was open before a crash, if this is a crash recovery.
fn saved_page() -> Option<String> {
    if !resumed() {
        return None;
    }
    let text = std::fs::read_to_string(session_path()?).ok()?;
    let session: Session = serde_json::from_str(&text).ok()?;
    let page = page_destination(&session.page);
    known_page(page).then(|| page.to_owned())
}

fn remember_page(page: &str) {
    let page = page_destination(page);
    if !known_page(page) {
        return;
    }
    let Some(path) = session_path() else {
        return;
    };
    let Some(parent) = path.parent() else {
        return;
    };
    let session = Session {
        page: page.to_owned(),
    };
    let done = (|| -> std::io::Result<()> {
        std::fs::create_dir_all(parent)?;
        let bytes = serde_json::to_vec(&session).map_err(std::io::Error::other)?;
        let temporary = parent.join(format!("session-{}.tmp", std::process::id()));
        std::fs::write(&temporary, bytes)?;
        if let Err(error) = std::fs::rename(&temporary, &path) {
            let _ = std::fs::remove_file(&temporary);
            return Err(error);
        }
        Ok(())
    })();
    if let Err(error) = done {
        eprintln!("bos-settings: could not save the page: {error}");
    }
}

enum Instance {
    Primary(std::fs::File, std::os::unix::net::UnixListener),
    Forwarded,
    Standalone,
}

fn single_instance(page: &str) -> anyhow::Result<Instance> {
    use std::io::{ErrorKind, Write};
    use std::os::unix::net::{UnixListener, UnixStream};

    let Some(runtime) = std::env::var_os("XDG_RUNTIME_DIR") else {
        return Ok(Instance::Standalone);
    };
    // Binding the listener after acquiring the lock allows a stale socket
    // from a crash to be removed without racing another primary instance.
    let dir = std::path::PathBuf::from(runtime).join("bos-settings");
    std::fs::create_dir_all(&dir)?;
    let lock = std::fs::File::options()
        .create(true)
        .read(true)
        .write(true)
        .truncate(false)
        .open(dir.join("instance.lock"))?;
    let socket = dir.join("instance.sock");
    match lock.try_lock() {
        Ok(()) => {
            match std::fs::remove_file(&socket) {
                Ok(()) => {}
                Err(error) if error.kind() == ErrorKind::NotFound => {}
                Err(error) => return Err(error.into()),
            }
            Ok(Instance::Primary(lock, UnixListener::bind(socket)?))
        }
        Err(std::fs::TryLockError::WouldBlock) => {
            // The primary can still be between acquiring the lock and bind.
            for attempt in 0..20 {
                match UnixStream::connect(&socket) {
                    Ok(mut stream) => {
                        stream.write_all(page.as_bytes())?;
                        return Ok(Instance::Forwarded);
                    }
                    Err(error)
                        if attempt < 19
                            && matches!(
                                error.kind(),
                                ErrorKind::NotFound | ErrorKind::ConnectionRefused
                            ) =>
                    {
                        std::thread::sleep(std::time::Duration::from_millis(25));
                    }
                    Err(error) => return Err(error.into()),
                }
            }
            unreachable!("the last connection attempt returns a result")
        }
        Err(std::fs::TryLockError::Error(error)) => Err(error.into()),
    }
}

/// Take the pending search focus target when it belongs to the page that
/// just loaded. A target stored for another page is stale and dropped.
fn take_pending_focus(
    pending: &std::sync::Mutex<Option<(String, String)>>,
    page: &str,
) -> Option<String> {
    pending
        .lock()
        .unwrap()
        .take()
        .and_then(|(target_page, target)| {
            if target_page == page {
                Some(target)
            } else {
                None
            }
        })
}

/// Land on a search destination section: mark its block and row, and put
/// the scroller at the estimated offset for that block.
fn settle_page_focus(window: &AppWindow, focus: Option<(usize, String, f32)>) {
    match focus {
        Some((block, label, scroll)) => {
            window.set_page_focus_block(block as i32);
            window.set_page_focus_label(label.into());
            window.set_page_scroll(scroll);
        }
        None => {
            window.set_page_focus_block(-1);
            window.set_page_focus_label("".into());
            window.set_page_scroll(0.0);
        }
    }
}

fn apply_search_results(window: &AppWindow, query: &str) {
    let hits: Vec<SearchHit> = search::search(query, 12)
        .into_iter()
        .map(|hit| SearchHit {
            label: hit.label.into(),
            context: hit.context.into(),
            page: hit.page.into(),
            target: hit.target.into(),
        })
        .collect();
    window.set_search_results(slint::ModelRc::new(slint::VecModel::from(hits)));
}

/// Where a page keeps its settings, shown with the advanced ones.
const SOURCES: [(&str, &str); 14] = [
    ("network", "Saved in ~/.config/breadcrumbs (networks.toml and breadcrumbs.toml). Connections go through NetworkManager (nmcli)."),
    ("displays", "Saved in ~/.config/knead/monitors.json."),
    ("mouse", "Saved in ~/.config/knead/bos-settings-v2.json."),
    ("keyboard", "Shortcuts are saved in ~/.config/knead/binds.json."),
    ("lock", "Saved in ~/.config/breadlock/breadlock.toml."),
    ("desktop", "The bar is saved in ~/.config/breadbar/style.css, the launcher in ~/.config/breadbox/config.toml."),
    ("startup", "Saved in ~/.config/autostart."),
    ("power", "Screen and sleep times are saved in ~/.config/hypr/hypridle.conf."),
    ("memory", "Saved in ~/.config/breadram/breadram.toml."),
    ("privacy", "Bug reports are saved in ~/.config/bread/breadbug.toml. The firewall is ufw."),
    ("nightlight", "Saved in ~/.config/bos-settings/nightlight.toml."),
    ("ime", "Saved in ~/.config/environment.d/90-fcitx5.conf."),
    ("bread", "Saved in ~/.config/bread/breadd.toml."),
    ("restore", "Snapshots are made by snapper. The backup plan is saved in ~/.config/bos-settings/backup.toml."),
];

/// Nothing from the last page follows along: no open question, no outline.
fn leave_page(window: &AppWindow) {
    pagedata::close_questions();
    window.set_page_focus_block(-1);
    window.set_page_focus_label("".into());
}

fn good_news(status: &str) -> bool {
    status.starts_with("Updates complete")
}

/// Say what went wrong and what to do, keeping the technical part for searching.
fn plain_status(status: &str) -> String {
    let lower = status.to_lowercase();
    let plain = if lower.contains("snapper did not") || lower.contains("creating a safety snapshot")
    {
        "The safety copy could not be made, so nothing was updated. Try again."
    } else if lower.contains("not authorized") || lower.contains("dismissed") {
        "Nothing was changed, because the password was not entered."
    } else if lower.contains("no such file or directory") {
        "A program this needs is not installed."
    } else if lower.contains("could not resolve") || lower.contains("network is unreachable") {
        "There is no internet connection. Connect and try again."
    } else {
        return status.to_string();
    };
    format!("{plain}\nDetails: {status}")
}

fn advanced_flag() -> std::path::PathBuf {
    util::bos_settings_dir().join("show-advanced")
}

fn save_advanced(on: bool) -> std::io::Result<()> {
    let path = advanced_flag();
    if on {
        std::fs::create_dir_all(util::bos_settings_dir())?;
        return std::fs::write(path, "");
    }
    match std::fs::remove_file(path) {
        Err(error) if error.kind() != std::io::ErrorKind::NotFound => Err(error),
        _ => Ok(()),
    }
}

/// Put a page in place of the last one, from its top.
fn show(window: &AppWindow, page: &str) {
    if window.get_shown_page() != page {
        window.set_page_scroll(0.0);
        window.set_shown_page(page.into());
    }
}

fn apply_page(window: &AppWindow, page: pagedata::Page) {
    let pagedata::Page {
        crumb,
        title,
        lede,
        status,
        blocks,
        ..
    } = page;
    window.set_page_crumb(crumb.into());
    // Called the same here as in the tabs.
    let open = window.get_page();
    let known = PAGES.iter().find(|(id, ..)| *id == open.as_str());
    let title = known.map_or(title, |(_, label, _)| (*label).to_string());
    window.set_page_title(title.into());
    window.set_page_lede(lede.into());
    window.set_page_status_good(good_news(&status));
    window.set_page_status(plain_status(&status).into());
    let source = SOURCES.iter().find(|(id, _)| *id == open.as_str());
    window.set_page_source(source.map_or("", |(_, text)| text).into());
    show(window, &open);
    let mut blocks = pagedata::spec_blocks(blocks);
    for block in &mut blocks {
        let title = block.title.as_str();
        block.advanced = ADVANCED.contains(&(open.as_str(), title));
    }
    window.set_page_advanced(blocks.iter().any(|b| b.advanced));
    window.set_page_blocks(slint::ModelRc::new(slint::VecModel::from(blocks)));
    ask_to_keep(window);
}

/// While a display change waits to be kept, ask about it above every page, with
/// the seconds that are left. Then show what the screens went back to.
fn ask_to_keep(window: &AppWindow) {
    thread_local! {
        static EACH_SECOND: slint::Timer = slint::Timer::default();
    }
    let left = displays::status().seconds_left as i32;
    if left == window.get_display_left() {
        return;
    }
    if window.get_display_left() == 0 {
        window.set_search_open(false);
        window.set_display_total(left);
        window.invoke_display_asked();
    }
    window.set_display_left(left);
    if left == 0 {
        EACH_SECOND.with(slint::Timer::stop);
        window.invoke_display_answered();
        return reload_displays(window, None);
    }
    let weak = window.as_weak();
    EACH_SECOND.with(|timer| {
        if timer.running() {
            return;
        }
        let every = std::time::Duration::from_millis(250);
        timer.start(slint::TimerMode::Repeated, every, move || {
            if let Some(window) = weak.upgrade() {
                ask_to_keep(&window);
            }
        });
    });
}

fn reload_displays(window: &AppWindow, trouble: Option<String>) {
    let weak = window.as_weak();
    std::thread::spawn(move || {
        let mut data = pagedata::load("displays");
        if let Some(trouble) = trouble {
            data.status = trouble;
        }
        let _ = weak.upgrade_in_event_loop(move |window| {
            if window.get_page() == "displays" {
                apply_page(&window, data);
            }
        });
    });
}

fn answer_display(window: &AppWindow, keep: bool) {
    let id = displays::status().id;
    let weak = window.as_weak();
    // Changing screens takes a moment, and must not hold up the window.
    std::thread::spawn(move || {
        let done = if keep {
            displays::keep(id)
        } else {
            displays::revert(id)
        };
        let _ = weak.upgrade_in_event_loop(move |window| {
            ask_to_keep(&window);
            if let Err(trouble) = done {
                reload_displays(&window, Some(trouble));
            }
        });
    });
}

fn save_png(path: &str, frame: &slint::SharedPixelBuffer<slint::Rgba8Pixel>) -> Result<(), String> {
    let image =
        image::RgbaImage::from_raw(frame.width(), frame.height(), frame.as_bytes().to_vec())
            .ok_or_else(|| "the rendered frame could not be read".to_string())?;
    image.save(path).map_err(|error| error.to_string())
}

fn apply_palette_from(window: &AppWindow, all: &bread_ui::serde_json::Value, from_knead: bool) {
    if from_knead {
        bread_ui::apply_knead!(window.global::<Theme>(), all);
    } else {
        bread_ui::apply_wallpaper!(window.global::<Theme>(), all);
    }
    let theme = window.global::<Theme>();
    let reduce = prefs::load().reduce_motion;
    theme.set_reduced_motion(reduce);
    theme.set_motion(if reduce { 0 } else { 250 });
    theme.set_fade(if reduce { 0 } else { 125 });
    if font_installed("Varela Round") {
        theme.set_font("Varela Round".into());
    }
    let accent = theme.get_accent();
    let rgba = theme::Rgba {
        r: accent.red(),
        g: accent.green(),
        b: accent.blue(),
    };
    window
        .global::<Brand>()
        .set_avatar(theme::avatar_image(rgba));
}

/// Match app.css's responsive rules: a 64px rail and 32px page gutters under
/// 900px, a 716px content cap above it.
fn apply_metrics(window: &AppWindow) {
    let slint_window = window.window();
    let size = slint_window.size();
    let scale = slint_window.scale_factor();
    let width = size.width as f32 / scale;
    if width < 100.0 {
        // Before the compositor has mapped us there is no useful size.
        return;
    }
    let rail = width <= 960.0;
    let sidebar = if rail { 92.0 } else { 290.0 };
    let content = (width - sidebar - 1.0 - 64.0).clamp(0.0, 760.0);
    if window.get_sidebar_width() != sidebar {
        window.set_sidebar_width(sidebar);
    }
    if window.get_content_width() != content {
        window.set_content_width(content);
    }
    if window.get_rail() != rail {
        window.set_rail(rail);
    }
}

fn font_installed(family: &str) -> bool {
    std::process::Command::new("fc-list")
        .arg(family)
        .output()
        .ok()
        .map(|o| o.status.success() && !o.stdout.is_empty())
        .unwrap_or(false)
}

const TEXT_SIZES: [i64; 4] = [12, 14, 16, 18];
const FONTS: [&str; 3] = ["Varela Round", "Inter", "Noto Sans"];

fn apply_about(window: &AppWindow, about: &data::About) {
    window.set_about_os(about.os.clone().into());
    window.set_about_version(about.version.clone().unwrap_or_default().into());
    window.set_about_kernel(about.kernel.clone().into());
    window.set_about_cpu(about.cpu.clone().into());
    window.set_about_gpu(about.gpu.clone().into());
    window.set_about_gpu_full(about.gpu_full.clone().into());
    window.set_about_memory(about.memory.clone().into());
    window.set_about_disk(about.disk.clone().into());
    window.set_about_uptime(about.uptime.clone().into());
    window.set_about_hostname(about.hostname.clone().into());
    window.set_about_channel(capitalize(&about.channel).into());
}

fn capitalize(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().collect::<String>() + chars.as_str(),
        None => String::new(),
    }
}

fn slint_color(hex: &str) -> slint::Color {
    let h = hex.trim_start_matches('#');
    let ch = |i: usize| u8::from_str_radix(h.get(i..i + 2).unwrap_or("00"), 16).unwrap_or(0);
    slint::Color::from_rgb_u8(ch(0), ch(2), ch(4))
}

fn apply_theme_cards(window: &AppWindow, themes: &[data::shell_preview::ThemeInfo]) {
    let cards: Vec<ThemeCard> = themes
        .iter()
        .map(|theme| ThemeCard {
            id: theme.id.clone().into(),
            name: theme.name.clone().into(),
            sub: if theme.source == "builtin" {
                "".into()
            } else {
                "Custom Theme".into()
            },
            has_preview: theme.preview.is_some(),
            preview: theme
                .preview
                .as_ref()
                .map_or_else(ThemePreviewTokens::default, |t| ThemePreviewTokens {
                    bar_bg: slint_color(&t.bar_bg),
                    panel_bg: slint_color(&t.panel_bg),
                    wash: slint_color(&t.wash),
                    bar_alpha: t.bar_alpha as f32,
                    panel_alpha: t.panel_alpha as f32,
                    accent: slint_color(&t.accent),
                    accent_to: slint_color(&t.accent_to),
                    selected: slint_color(&t.selected),
                    selected_alpha: t.selected_alpha as f32,
                    fg: slint_color(&t.fg),
                    bar_ink: slint_color(&t.bar_ink),
                    line_alpha: t.line_alpha as f32,
                    bar_radius: t.bar_radius as f32,
                    panel_radius: t.panel_radius as f32,
                    search_radius: t.search_radius as f32,
                    row_radius: t.row_radius as f32,
                    row_inset: t.row_inset as f32,
                    bar_border: t.bar_border.clone().into(),
                    bar_height: t.bar_height as f32,
                    bar_width: t.bar_width as f32,
                    bar_x: t.bar_x as f32,
                    bar_y: t.bar_y as f32,
                    bar_offset_x: t.bar_offset_x as f32,
                    bar_offset_y: t.bar_offset_y as f32,
                    bar_trim: t.bar_trim as f32,
                    vertical: t.vertical,
                    panel_width: t.panel_width as f32,
                    panel_top: t.panel_top as f32,
                    launcher_rule: t.launcher_rule.clone().into(),
                    stage: t.stage,
                }),
        })
        .collect();
    window.set_themes(slint::ModelRc::new(slint::VecModel::from(cards)));
}

fn slint_colour(rgba: [u8; 4]) -> slint::Color {
    slint::Color::from_argb_u8(rgba[3], rgba[0], rgba[1], rgba[2])
}

fn apply_knead_cards(window: &AppWindow, listing: &knead_theme::Listing) {
    let mut images: std::collections::HashMap<String, slint::Image> =
        std::collections::HashMap::new();
    let cards: Vec<KneadThemeCard> = listing
        .themes
        .iter()
        .map(|theme| {
            let sketches: Vec<KneadSketch> = theme
                .sketches
                .iter()
                .map(|sketch| {
                    let wallpaper = if sketch.wallpaper.is_empty() {
                        slint::Image::default()
                    } else {
                        images
                            .entry(sketch.wallpaper.clone())
                            .or_insert_with(|| {
                                load_image(&sketch.wallpaper, 360, 220)
                                    .map(image_from_rgba)
                                    .unwrap_or_default()
                            })
                            .clone()
                    };
                    KneadSketch {
                        caption: sketch.caption.clone().into(),
                        has_wallpaper: wallpaper.size().width > 0,
                        wallpaper,
                        backdrop: slint_colour(sketch.backdrop),
                        panel: slint_colour(sketch.panel),
                        text: slint_colour(sketch.text),
                        active_border: slint_colour(sketch.active_border),
                        inactive_border: slint_colour(sketch.inactive_border),
                        raise: slint_colour(sketch.raise),
                        raise2: slint_colour(sketch.raise2),
                        on_accent: slint_colour(sketch.on_accent),
                        line: slint_colour(sketch.line),
                        shadow: slint_colour(sketch.shadow),
                        rounding: sketch.rounding,
                        panel_radius: sketch.panel_radius,
                        bar_radius: sketch.bar_radius,
                        card_radius: sketch.card_radius,
                        gaps_in: sketch.gaps_in,
                        gaps_out: sketch.gaps_out,
                        border_size: sketch.border_size,
                        shadow_enabled: sketch.shadow_enabled,
                        bar_position: sketch.bar_position.clone().into(),
                        bar_height: sketch.bar_height,
                        bar_width: sketch.bar_width,
                        font: sketch.font.clone().into(),
                        font_size: sketch.font_size,
                    }
                })
                .collect();
            KneadThemeCard {
                id: theme.id.clone().into(),
                name: theme.name.clone().into(),
                error: theme.error.clone().unwrap_or_default().into(),
                chosen: theme.chosen,
                sketches: slint::ModelRc::new(slint::VecModel::from(sketches)),
            }
        })
        .collect();
    window.set_knead_themes(slint::ModelRc::new(slint::VecModel::from(cards)));
    window.set_knead_theme_error(listing.error.clone().unwrap_or_default().into());
    window.set_active_theme(listing.chosen.clone().unwrap_or_default().into());
}

fn apply_extra(window: &AppWindow, extra: &data::Extra) {
    apply_theme_cards(window, &extra.themes);
    apply_knead_cards(window, &extra.knead);
    window.set_active_theme(extra.active_theme.clone().into());
    window.set_wallpaper_name(extra.wallpaper_name.clone().into());
    window.set_wallpaper_path(extra.wallpaper.clone().unwrap_or_default().into());
    window.set_library_dir(extra.library_dir.clone().into());
    let monitors: Vec<MonitorOption> = extra
        .monitors
        .iter()
        .map(|monitor| MonitorOption {
            name: monitor.name.clone().into(),
            mode: monitor.mode.clone().into(),
        })
        .collect();
    let selected = extra
        .monitors
        .first()
        .map(|monitor| monitor.name.clone())
        .unwrap_or_default();
    let distinct: std::collections::HashSet<&str> = extra
        .wallpapers
        .iter()
        .map(|(_, path)| path.as_str())
        .collect();
    window.set_same_on_all(distinct.len() <= 1);
    window.set_selected_monitor(selected.clone().into());
    window.set_monitors(slint::ModelRc::new(slint::VecModel::from(monitors)));
    // Filled in once the thumbnails have decoded; empty cells would just
    // flicker transparent.
    window.set_library(slint::ModelRc::new(slint::VecModel::from(Vec::<
        WallpaperThumb,
    >::new())));
    window.set_text_size_index(
        TEXT_SIZES
            .iter()
            .position(|size| *size == extra.text_size)
            .unwrap_or(1) as i32,
    );
    window.set_font_index(
        FONTS
            .iter()
            .position(|font| *font == extra.font)
            .unwrap_or(0) as i32,
    );
}

struct Rgba {
    pixels: Vec<u8>,
    width: u32,
    height: u32,
}

impl Rgba {
    /// Zero the alpha outside a rounded rectangle, since Slint clips to the
    /// bounding box and would otherwise square off a rounded Image.
    fn round_corners(&mut self, radius: f32) {
        let w = self.width as f32;
        let h = self.height as f32;
        let r = radius.max(0.0).min(w / 2.0).min(h / 2.0);
        if r <= 0.0 {
            return;
        }
        for y in 0..self.height {
            for x in 0..self.width {
                let px = x as f32 + 0.5;
                let py = y as f32 + 0.5;
                let cx = if px < r {
                    r
                } else if px > w - r {
                    w - r
                } else {
                    px
                };
                let cy = if py < r {
                    r
                } else if py > h - r {
                    h - r
                } else {
                    py
                };
                let dx = px - cx;
                let dy = py - cy;
                if dx * dx + dy * dy > r * r {
                    let i = ((y * self.width + x) * 4 + 3) as usize;
                    self.pixels[i] = 0;
                }
            }
        }
    }
}

fn decode_image(path: &str, max_width: u32, max_height: u32) -> Option<Rgba> {
    let image = image::open(path).ok()?;
    let image = image.thumbnail(max_width, max_height);
    let rgba = image.to_rgba8();
    Some(Rgba {
        width: rgba.width(),
        height: rgba.height(),
        pixels: rgba.into_raw(),
    })
}

/// Radii are in source pixels: the hero shows 1400px at about 684 wide
/// (12px on screen) and a thumb shows 320 at about 130 (8px on screen).
const HERO_RADIUS: f32 = 24.0;
const THUMB_RADIUS: f32 = 20.0;

fn image_from_rgba(rgba: Rgba) -> slint::Image {
    let buffer = slint::SharedPixelBuffer::<slint::Rgba8Pixel>::clone_from_slice(
        &rgba.pixels,
        rgba.width,
        rgba.height,
    );
    slint::Image::from_rgba8(buffer)
}

fn wallpaper_output(window: &AppWindow) -> Option<String> {
    let monitors = window.get_monitors();
    let selected = window.get_selected_monitor().to_string();
    (!window.get_same_on_all() && monitors.row_count() > 1 && !selected.is_empty())
        .then_some(selected)
}

fn apply_wallpaper(window: &AppWindow, path: &str, output: Option<&str>) {
    let result = match output {
        Some(output) => data::set_wallpaper_on(output, path),
        None => data::set_wallpaper(path),
    };
    match result {
        Ok(()) => {
            show_wallpaper_path(window, path);
            window.set_appearance_status("".into());
        }
        Err(err) => window.set_appearance_status(err.into()),
    }
}

fn show_wallpaper_path(window: &AppWindow, path: &str) {
    let name = path.rsplit('/').next().unwrap_or("").to_string();
    window.set_wallpaper_path(path.into());
    window.set_wallpaper_name(name.into());
    window.set_wallpaper(
        load_image(path, 1400, 800)
            .map(|mut rgba| {
                rgba.round_corners(HERO_RADIUS);
                image_from_rgba(rgba)
            })
            .unwrap_or_default(),
    );
}

fn show_output_wallpaper(window: &AppWindow, output: &str) {
    let path = data::wallpapers_by_output()
        .into_iter()
        .find(|(name, _)| name == output)
        .map(|(_, path)| path)
        .or_else(|| data::current_wallpaper().0);
    if let Some(path) = path {
        show_wallpaper_path(window, &path);
    }
}

/// Decode a wallpaper and downscale it before handing it to Slint; full-size
/// 4K images are tens of megabytes each and the page shows a dozen of them.
fn load_image(path: &str, max_width: u32, max_height: u32) -> Option<Rgba> {
    decode_image(path, max_width, max_height)
}

/// The Needs your attention rows. While the update check or the backup
/// config is still pending they carry Home.svelte's pre-data labels
/// ("Updates", "Backup & restore"); once loaded they carry the real
/// count, cache total and backup state.
fn attention_rows(
    cache_bytes: Option<u64>,
    update_count: usize,
    update_error: bool,
    updates_pending: bool,
    backup_ready: bool,
    backup_pending: bool,
) -> Vec<AttentionRow> {
    vec![
        AttentionRow {
            label: match cache_bytes {
                Some(bytes) => {
                    format!("{:.1} GiB in caches and Trash", bytes as f64 / 1024_f64.powi(3))
                }
                None => "Review disk space".into(),
            }
            .into(),
            hint: "Package cleanup keeps the newest versions. Review totals before deleting."
                .into(),
            action: "Manage".into(),
            destination: "storage".into(),
            primary: false,
        },
        AttentionRow {
            label: if updates_pending {
                "Updates".into()
            } else if update_count > 0 {
                format!("{update_count} updates ready").into()
            } else {
                "No package updates found".into()
            },
            hint: if update_error && !updates_pending {
                "Some update checks failed. Open Updates for details.".into()
            } else {
                "System packages, bread apps and firmware.".into()
            },
            action: "Review".into(),
            destination: "updates".into(),
            primary: true,
        },
        AttentionRow {
            label: if backup_pending {
                "Backup & restore".into()
            } else if backup_ready {
                "Your file backup".into()
            } else {
                "Set up a file backup".into()
            },
            hint: "System snapshots protect the system. A separate backup protects your personal files."
                .into(),
            action: if backup_pending || !backup_ready {
                "Set up".into()
            } else {
                "Review".into()
            },
            destination: "restore".into(),
            primary: false,
        },
    ]
}

/// The latest result of each half of the Home load. They land and refresh
/// independently, so neither can overwrite the other with older data.
#[derive(Default)]
struct HomeState {
    fast: Option<data::Home>,
    slow: Option<data::HomeSlow>,
}

impl HomeState {
    fn show(&self, window: &AppWindow) {
        let Some(mut home) = self.fast.clone() else {
            return;
        };
        let pending = self.slow.is_none();
        if let Some(slow) = self.slow.clone() {
            home.merge_slow(slow);
        }
        apply_home_data(window, &home, pending, false);
    }
}

/// Apply Home with its still-pending halves marked: the update check
/// and the backup config each swap from their placeholder row to the
/// real one when their load lands, so the first frame already shows the
/// full page geometry.
fn apply_home_data(
    window: &AppWindow,
    home: &data::Home,
    updates_pending: bool,
    backup_pending: bool,
) {
    let initial = home
        .account_name
        .chars()
        .next()
        .map(|c| c.to_uppercase().to_string())
        .unwrap_or_else(|| "?".into());
    window.set_account_name(home.account_name.clone().into());
    window.set_account_initial(initial.into());
    window.set_account_host(home.hostname.clone().into());
    window.set_greeting(home.greeting.clone().into());
    window.set_lede(home.lede.clone().into());
    let tiles: Vec<QuickTile> = home
        .tiles
        .iter()
        .map(|tile| QuickTile {
            id: tile.id.into(),
            title: tile.title.clone().into(),
            detail: tile.detail.clone().into(),
            icon: icons::name(tile.glyph).into(),
            on: tile.on,
            enabled: tile.enabled,
        })
        .collect();
    window.set_tiles(slint::ModelRc::new(slint::VecModel::from(tiles)));
    let attention = attention_rows(
        home.cache_bytes,
        home.update_count,
        home.update_error,
        updates_pending,
        home.backup_ready,
        backup_pending,
    );
    window.set_attention(slint::ModelRc::new(slint::VecModel::from(attention)));
    window.set_summaries(slint::ModelRc::new(slint::VecModel::from(summary_models(
        &home.summaries,
    ))));
    window.set_home_status(data::home_status_text(home).into());
}

fn summary_models(summaries: &[data::Summary]) -> Vec<HomeSummary> {
    summaries
        .iter()
        .map(|summary| match summary {
            data::Summary::Battery { label, detail } => HomeSummary {
                kind: "battery".into(),
                title: "Battery".into(),
                detail: detail.clone().into(),
                label: label.clone().into(),
                fraction: 0.0,
                icon: "".into(),
            },
            data::Summary::Device { name, detail } => HomeSummary {
                kind: "device".into(),
                title: name.clone().into(),
                detail: detail.clone().into(),
                label: "".into(),
                fraction: 0.0,
                icon: icons::name("bluetooth").into(),
            },
            data::Summary::Storage { detail, fraction } => HomeSummary {
                kind: "storage".into(),
                title: "Storage".into(),
                detail: detail.clone().into(),
                label: "".into(),
                fraction: *fraction,
                icon: "".into(),
            },
        })
        .collect()
}

fn apply_appearance(window: &AppWindow, appearance: &data::Appearance) {
    let (active, active_alpha) = split_border(&appearance.active_border);
    let (inactive, inactive_alpha) = split_border(&appearance.inactive_border);
    window.set_active_border(active);
    window.set_active_border_alpha(active_alpha);
    window.set_inactive_border(inactive);
    window.set_inactive_border_alpha(inactive_alpha);
    window.set_gaps_in(appearance.gaps_in as f32);
    window.set_gaps_out(appearance.gaps_out as f32);
    window.set_border_size(appearance.border_size as f32);
    window.set_rounding(appearance.rounding as f32);
    window.set_blur(appearance.blur_enabled);
    window.set_blur_size(appearance.blur_size as f32);
    window.set_blur_passes(appearance.blur_passes as f32);
    window.set_shadows(appearance.shadow_enabled);
    window.set_shadow_range(appearance.shadow_range as f32);
    window.set_resize_on_border(appearance.resize_on_border);
    window.set_layout_index(if appearance.layout == "master" { 1 } else { 0 });
}

fn apply_bar_settings(window: &AppWindow, bar: &desktop::BarSettings) {
    window.set_bar_position_index(desktop::position_index(&bar.position) as i32);
    window.set_bar_workspaces(bar.item_shown("workspaces"));
    window.set_bar_search(bar.item_shown("search"));
    window.set_bar_media(bar.item_shown("media"));
    window.set_bar_clock(bar.item_shown("clock"));
    window.set_bar_automations(bar.item_shown("automations"));
    window.set_bar_system(bar.item_shown("system"));
    window.set_bar_bluetooth(bar.item_shown("bluetooth"));
    window.set_bar_wifi(bar.item_shown("wifi"));
    window.set_bar_battery(bar.item_shown("battery"));
    window.set_bar_control(bar.item_shown("control"));
    window.set_bar_widgets(bar.item_shown("widgets"));
}

fn read_appearance(window: &AppWindow) -> data::Appearance {
    data::Appearance {
        gaps_in: window.get_gaps_in() as i64,
        gaps_out: window.get_gaps_out() as i64,
        border_size: window.get_border_size() as i64,
        active_border: join_border(window.get_active_border(), window.get_active_border_alpha()),
        inactive_border: join_border(
            window.get_inactive_border(),
            window.get_inactive_border_alpha(),
        ),
        rounding: window.get_rounding() as i64,
        blur_enabled: window.get_blur(),
        blur_size: window.get_blur_size() as i64,
        blur_passes: window.get_blur_passes() as i64,
        shadow_enabled: window.get_shadows(),
        shadow_range: window.get_shadow_range() as i64,
        resize_on_border: window.get_resize_on_border(),
        layout: if window.get_layout_index() == 1 {
            "master".into()
        } else {
            "dwindle".into()
        },
    }
}

/// Hyprland stores borders as "rgba(RRGGBBAA)"; the alpha slider edits only
/// the last byte.
fn split_border(text: &str) -> (slint::Color, f32) {
    let inner = text
        .trim()
        .strip_prefix("rgba(")
        .and_then(|s| s.strip_suffix(')'))
        .filter(|s| s.len() == 8);
    let Some(inner) = inner else {
        return (slint::Color::from_rgb_u8(0x80, 0x80, 0x80), 255.0);
    };
    let byte = |i: usize| u8::from_str_radix(&inner[i..i + 2], 16).unwrap_or(0x80);
    (
        slint::Color::from_rgb_u8(byte(0), byte(2), byte(4)),
        byte(6) as f32,
    )
}

fn join_border(color: slint::Color, alpha: f32) -> String {
    format!(
        "rgba({:02x}{:02x}{:02x}{:02x})",
        color.red(),
        color.green(),
        color.blue(),
        alpha.clamp(0.0, 255.0) as u8
    )
}

/// Groups in the sidebar: id, name, what is inside, icon.
const GROUPS: [(&str, &str, &str, &str); 9] = [
    ("home", "Home", "", "home"),
    (
        "connect",
        "Internet & devices",
        "Wi-Fi, Bluetooth, printers",
        "wifi",
    ),
    (
        "look",
        "Look & feel",
        "Wallpaper, bar, lock screen",
        "palette",
    ),
    ("screen", "Screen & sound", "Displays, volume", "monitor"),
    (
        "input",
        "Mouse & keyboard",
        "Speed, layout, shortcuts",
        "keyboard",
    ),
    ("apps", "Apps", "Install, default apps", "grid"),
    ("care", "Updates & backup", "Keep things safe", "download"),
    ("people", "Privacy & people", "Users, security", "shield"),
    (
        "computer",
        "This computer",
        "Battery, storage, time",
        "info",
    ),
];

/// Pages: id, name, group. Each group lists its most used page first.
const PAGES: [(&str, &str, &str); 26] = [
    ("home", "Home", "home"),
    ("network", "Wi-Fi & network", "connect"),
    ("bluetooth", "Bluetooth", "connect"),
    ("printers", "Printers", "connect"),
    ("sharing", "Sharing", "connect"),
    ("appearance", "Wallpaper & theme", "look"),
    ("desktop", "Desktop & bar", "look"),
    ("lock", "Lock screen", "look"),
    ("notifications", "Notifications", "look"),
    ("displays", "Displays", "screen"),
    ("sound", "Sound", "screen"),
    ("mouse", "Mouse & touchpad", "input"),
    ("keyboard", "Keyboard", "input"),
    ("a11y", "Accessibility", "input"),
    ("getapps", "Get apps", "apps"),
    ("defaults", "Default apps", "apps"),
    ("startup", "Open at login", "apps"),
    ("updates", "Updates", "care"),
    ("restore", "Backup & restore", "care"),
    ("users", "Users", "people"),
    ("privacy", "Privacy & security", "people"),
    ("power", "Battery & power", "computer"),
    ("storage", "Storage", "computer"),
    ("memory", "Memory", "computer"),
    ("datetime", "Date & language", "computer"),
    ("about", "About", "computer"),
];

/// Sections most people never need: the page, and the title.
const ADVANCED: [(&str, &str); 15] = [
    ("updates", "Secure boot"),
    ("updates", "Secure Boot"),
    ("updates", "Bread apps channel"),
    ("privacy", "Apps included in reports"),
    ("privacy", "What a report contains"),
    ("privacy", "On this computer"),
    ("memory", "Automation"),
    ("memory", "Model backends"),
    ("memory", "Background jobs"),
    ("memory", "What the daemon thinks"),
    ("memory", "What this host can do"),
    ("memory", "Recent changes"),
    ("desktop", "Bar style sheet"),
    ("keyboard", "fcitx5"),
    ("keyboard", "Packages"),
];

/// Pages that are reached from another page, and that page.
const INNER: [(&str, &str); 10] = [
    ("nightlight", "displays"),
    ("ime", "keyboard"),
    ("bread", "desktop"),
    ("firmware", "updates"),
    ("channel", "updates"),
    ("packages", "updates"),
    ("aur", "updates"),
    ("snapshots", "restore"),
    ("backup", "restore"),
    ("power-menu", "power"),
];

fn update_badge(count: usize) -> String {
    match count {
        0 => String::new(),
        1..=99 => count.to_string(),
        _ => "99+".into(),
    }
}

fn nav_items(update_count: usize) -> Vec<NavItem> {
    PAGES
        .iter()
        .map(|(id, label, group)| NavItem {
            id: (*id).into(),
            label: (*label).into(),
            group: (*group).into(),
            icon: "".into(),
            badge: match *id {
                "updates" => update_badge(update_count).into(),
                _ => "".into(),
            },
        })
        .collect()
}

fn nav_groups(update_count: usize) -> Vec<NavGroup> {
    let group = |(id, label, hint, icon): &(&str, &str, &str, &str)| NavGroup {
        id: (*id).into(),
        label: (*label).into(),
        short: match *id {
            "computer" => "Computer",
            _ => label.split(' ').next().unwrap_or(label),
        }
        .into(),
        hint: (*hint).into(),
        icon: icons::name(icon).into(),
        page: PAGES
            .iter()
            .find(|(_, _, group)| group == id)
            .map_or("home", |(page, ..)| page)
            .into(),
        badge: match *id {
            "care" => update_badge(update_count).into(),
            _ => "".into(),
        },
    };
    GROUPS.iter().map(group).collect()
}

fn set_nav(window: &AppWindow, update_count: usize) {
    let groups = slint::VecModel::from(nav_groups(update_count));
    window.set_nav_groups(slint::ModelRc::new(groups));
}

/// Tell the window which group the open page is in, and where Back goes.
fn apply_place(window: &AppWindow) {
    let page = window.get_page();
    let inner = INNER.iter().find(|(id, _)| *id == page.as_str());
    let shown = inner.map_or(page.as_str(), |(_, parent)| parent);
    let found = PAGES.iter().find(|(id, ..)| *id == shown);
    let (label, group) = found.map_or(("Home", "home"), |(_, label, group)| (label, group));
    let size = PAGES.iter().filter(|(_, _, g)| *g == group).count();
    let mut pages = nav_items(0);
    pages.retain(|p| p.group.as_str() == group);
    window.set_nav_items(slint::ModelRc::new(slint::VecModel::from(pages)));
    window.set_group(group.into());
    window.set_group_size(size as i32);
    let index = GROUPS.iter().position(|(id, ..)| *id == group);
    window.set_group_index(index.unwrap_or(0) as i32);
    window.set_parent_page(inner.map_or("", |(_, parent)| parent).into());
    window.set_parent_label(label.into());
}

/// What people most often come here for, in their own words.
fn home_tasks() -> Vec<HomeTask> {
    [
        (
            "Change the wallpaper",
            "Colours follow the picture",
            "palette",
            "appearance",
        ),
        ("Install an app", "Browse and search", "package", "getapps"),
        ("Connect to Wi-Fi", "Networks and VPN", "wifi", "network"),
        (
            "Pair headphones or a mouse",
            "Bluetooth devices",
            "bluetooth",
            "bluetooth",
        ),
        (
            "Learn the shortcuts",
            "And change them",
            "keyboard",
            "keyboard",
        ),
        (
            "Set up a second screen",
            "Position, size and mirroring",
            "monitor",
            "displays",
        ),
    ]
    .into_iter()
    .map(|(label, hint, icon, page)| HomeTask {
        label: label.into(),
        hint: hint.into(),
        icon: icons::name(icon).into(),
        page: page.into(),
    })
    .collect()
}
