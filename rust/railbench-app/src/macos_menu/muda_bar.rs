use std::sync::{Arc, Mutex};

use muda::accelerator::{Accelerator, Code, Modifiers};
use muda::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu};

use super::*;
use crate::i18n::{DE, EN};

struct DynamicMenuHandles {
    undo: MenuItem,
    redo: MenuItem,
    copy: MenuItem,
    paste: MenuItem,
    duplicate: MenuItem,
    sel_connected: MenuItem,
    flip: MenuItem,
    group: MenuItem,
    split_replace: MenuItem,
    track_props: MenuItem,
    auto_ramp: MenuItem,
    delete_sel: MenuItem,
    labels: CheckMenuItem,
    connectors: CheckMenuItem,
    rulers: CheckMenuItem,
    snapping: CheckMenuItem,
    layer_prot: CheckMenuItem,
    wood_plates: CheckMenuItem,
    right_sidebar: CheckMenuItem,
    power_sim: CheckMenuItem,
    perf_monitor: CheckMenuItem,
    bars_locked: CheckMenuItem,
    theme_system: CheckMenuItem,
    theme_dark: CheckMenuItem,
    theme_light: CheckMenuItem,
    color_types: CheckMenuItem,
    color_layers: CheckMenuItem,
    color_off: CheckMenuItem,
    cab_window: CheckMenuItem,
}

pub(crate) struct NativeMacMenu {
    menu: Menu,
    handles: DynamicMenuHandles,
    last_lang: Lang,
    last_recents: Vec<String>,
    pending_ids: Arc<Mutex<Vec<String>>>,
}

fn cmd_item(cmd: MenuCommand, label: &str, accel: Option<Accelerator>) -> MenuItem {
    MenuItem::with_id(cmd.id(), label, true, accel)
}

fn chk_item(
    cmd: MenuCommand,
    label: &str,
    checked: bool,
    accel: Option<Accelerator>,
) -> CheckMenuItem {
    CheckMenuItem::with_id(cmd.id(), label, true, checked, accel)
}

fn acc(mods: Modifiers, code: Code) -> Option<Accelerator> {
    Some(Accelerator::new(Some(mods), code))
}

fn build_muda_menu(lang: Lang, recents: &[String]) -> (Menu, DynamicMenuHandles) {
    let is_de = lang == Lang::De;
    let t = if is_de { &DE } else { &EN };
    let menu = Menu::new();

    // 1. RAILbench App Menu
    let app_menu = Submenu::new("RAILbench", true);
    let _ = app_menu.append(&cmd_item(
        MenuCommand::About,
        if is_de { "Über RAILbench..." } else { "About RAILbench..." },
        None,
    ));
    let _ = app_menu.append(&PredefinedMenuItem::separator());
    let _ = app_menu.append(&cmd_item(
        MenuCommand::OpenSettingsGeneral,
        if is_de { "Einstellungen..." } else { "Settings..." },
        acc(Modifiers::SUPER, Code::Comma),
    ));
    let _ = app_menu.append(&PredefinedMenuItem::separator());
    let _ = app_menu.append(&PredefinedMenuItem::services(None));
    let _ = app_menu.append(&PredefinedMenuItem::separator());
    let _ = app_menu.append(&PredefinedMenuItem::hide(None));
    let _ = app_menu.append(&PredefinedMenuItem::hide_others(None));
    let _ = app_menu.append(&PredefinedMenuItem::show_all(None));
    let _ = app_menu.append(&PredefinedMenuItem::separator());
    let _ = app_menu.append(&cmd_item(
        MenuCommand::Quit,
        if is_de { "RAILbench beenden" } else { "Quit RAILbench" },
        acc(Modifiers::SUPER, Code::KeyQ),
    ));
    let _ = menu.append(&app_menu);

    // 2. Gleisplan / Layout
    let file_menu = Submenu::new(t.menu_file, true);
    let _ = file_menu.append(&cmd_item(
        MenuCommand::NewLayout,
        t.new_layout,
        acc(Modifiers::SUPER, Code::KeyN),
    ));
    let _ = file_menu.append(&cmd_item(
        MenuCommand::OpenFile,
        t.open_file,
        acc(Modifiers::SUPER, Code::KeyO),
    ));
    let recent_sub = Submenu::new(if is_de { "Zuletzt geöffnet" } else { "Open Recent" }, true);
    if recents.is_empty() {
        let empty_item = MenuItem::new(
            if is_de {
                "(Keine aktuellen Dateien)"
            } else {
                "(No recent files)"
            },
            false,
            None,
        );
        let _ = recent_sub.append(&empty_item);
    } else {
        for (idx, path) in recents.iter().enumerate() {
            let fname = std::path::Path::new(path)
                .file_name()
                .and_then(|n| n.to_str())
                .unwrap_or(path);
            let _ = recent_sub.append(&cmd_item(MenuCommand::OpenRecent(idx), fname, None));
        }
        let _ = recent_sub.append(&PredefinedMenuItem::separator());
        let _ = recent_sub.append(&cmd_item(
            MenuCommand::ClearRecents,
            if is_de { "Liste leeren" } else { "Clear Recent" },
            None,
        ));
    }
    let _ = file_menu.append(&recent_sub);
    let demo_sub = Submenu::new(t.open_demo, true);
    for (lbl, path) in DEMO_PATHS {
        let _ = demo_sub.append(&cmd_item(MenuCommand::OpenDemo(path), lbl, None));
    }
    let _ = demo_sub.append(&PredefinedMenuItem::separator());
    let _ = demo_sub.append(&cmd_item(
        MenuCommand::ShowDemoGallery,
        if is_de {
            "Alle Demo-Anlagen..."
        } else {
            "Demo Gallery..."
        },
        None,
    ));
    let _ = file_menu.append(&demo_sub);
    let _ = file_menu.append(&cmd_item(
        MenuCommand::Save,
        if is_de { "Speichern" } else { "Save" },
        acc(Modifiers::SUPER, Code::KeyS),
    ));
    let _ = file_menu.append(&cmd_item(
        MenuCommand::SaveAs,
        if is_de {
            "Speichern unter..."
        } else {
            "Save As..."
        },
        acc(Modifiers::SUPER | Modifiers::SHIFT, Code::KeyS),
    ));
    let _ = file_menu.append(&PredefinedMenuItem::separator());
    let _ = file_menu.append(&cmd_item(
        MenuCommand::BlueprintExport,
        if is_de {
            "Bauplan-Export & Drucken..."
        } else {
            "Blueprint Export & Print..."
        },
        acc(Modifiers::SUPER, Code::KeyP),
    ));
    let _ = file_menu.append(&cmd_item(
        MenuCommand::ExportXml,
        if is_de {
            "XML exportieren (.xml)..."
        } else {
            "Export XML (.xml)..."
        },
        None,
    ));
    let _ = file_menu.append(&cmd_item(
        MenuCommand::ExportBomCsv,
        if is_de {
            "Teileliste exportieren (CSV)..."
        } else {
            "Export Part List (CSV)..."
        },
        acc(Modifiers::SUPER, Code::KeyE),
    ));
    let _ = file_menu.append(&cmd_item(
        MenuCommand::ImportCatalog,
        if is_de {
            "Gleiskatalog importieren (.json)..."
        } else {
            "Import Track Catalog (.json)..."
        },
        None,
    ));
    let _ = file_menu.append(&PredefinedMenuItem::separator());
    let _ = file_menu.append(&cmd_item(
        MenuCommand::OpenCollab,
        "Collaborate (WebSocket)...",
        None,
    ));
    let _ = file_menu.append(&cmd_item(
        MenuCommand::ShowWelcome,
        if is_de {
            "Startbildschirm..."
        } else {
            "Welcome Screen..."
        },
        None,
    ));
    let _ = menu.append(&file_menu);

    // 3. Bearbeiten / Edit
    let edit_menu = Submenu::new(t.menu_edit, true);
    let undo = cmd_item(MenuCommand::Undo, t.undo, acc(Modifiers::SUPER, Code::KeyZ));
    let redo = cmd_item(MenuCommand::Redo, t.redo, acc(Modifiers::SUPER, Code::KeyY));
    let copy = cmd_item(
        MenuCommand::Copy,
        if is_de { "Kopieren" } else { "Copy" },
        acc(Modifiers::SUPER, Code::KeyC),
    );
    let paste = cmd_item(
        MenuCommand::Paste,
        if is_de { "Einfügen" } else { "Paste" },
        acc(Modifiers::SUPER, Code::KeyV),
    );
    let duplicate = cmd_item(
        MenuCommand::Duplicate,
        if is_de { "Duplizieren" } else { "Duplicate" },
        acc(Modifiers::SUPER, Code::KeyD),
    );
    let sel_all = cmd_item(
        MenuCommand::SelectAll,
        if is_de {
            "Alles auswählen"
        } else {
            "Select All"
        },
        acc(Modifiers::SUPER, Code::KeyA),
    );
    let sel_connected = cmd_item(
        MenuCommand::SelectConnected,
        if is_de {
            "Verbundene Gleise auswählen"
        } else {
            "Select Connected Tracks"
        },
        None,
    );
    let flip = cmd_item(
        MenuCommand::FlipSelected,
        if is_de {
            "Spiegeln / Wenden"
        } else {
            "Flip Selected"
        },
        acc(Modifiers::ALT, Code::KeyF),
    );
    let group = cmd_item(
        MenuCommand::ToggleGroup,
        if is_de {
            "Gruppieren / Entgruppieren"
        } else {
            "Group / Ungroup"
        },
        None,
    );
    let split_replace = cmd_item(
        MenuCommand::SplitOrReplaceTrack,
        if is_de {
            "Gleis teilen / ersetzen..."
        } else {
            "Split / Replace Track..."
        },
        acc(Modifiers::SUPER | Modifiers::SHIFT, Code::KeyT),
    );
    let track_props = cmd_item(
        MenuCommand::TrackProperties,
        if is_de {
            "Gleis-Eigenschaften..."
        } else {
            "Track Properties..."
        },
        acc(Modifiers::ALT, Code::Enter),
    );
    let auto_ramp = cmd_item(
        MenuCommand::ApplyAutoRamp,
        if is_de {
            "Auto-Rampe anwenden"
        } else {
            "Apply Auto-Ramp"
        },
        None,
    );
    let delete_sel = cmd_item(MenuCommand::DeleteSelected, t.delete_sel, None);

    let _ = edit_menu.append(&undo);
    let _ = edit_menu.append(&redo);
    let _ = edit_menu.append(&PredefinedMenuItem::separator());
    let _ = edit_menu.append(&copy);
    let _ = edit_menu.append(&paste);
    let _ = edit_menu.append(&duplicate);
    let _ = edit_menu.append(&PredefinedMenuItem::separator());
    let _ = edit_menu.append(&sel_all);
    let _ = edit_menu.append(&sel_connected);
    let _ = edit_menu.append(&PredefinedMenuItem::separator());
    let _ = edit_menu.append(&cmd_item(MenuCommand::RotateCcw, t.rotate_ccw, None));
    let _ = edit_menu.append(&cmd_item(MenuCommand::RotateCw, t.rotate_cw, None));
    let _ = edit_menu.append(&flip);
    let _ = edit_menu.append(&group);
    let _ = edit_menu.append(&split_replace);
    let _ = edit_menu.append(&track_props);
    let _ = edit_menu.append(&PredefinedMenuItem::separator());
    let _ = edit_menu.append(&cmd_item(
        MenuCommand::OpenHeightDialog,
        if is_de {
            "Höhe & Rampe..."
        } else {
            "Height & Ramp..."
        },
        None,
    ));
    let _ = edit_menu.append(&auto_ramp);
    let _ = edit_menu.append(&PredefinedMenuItem::separator());
    let _ = edit_menu.append(&delete_sel);
    let _ = menu.append(&edit_menu);

    // 4. Ansicht / View
    let view_menu = Submenu::new(t.menu_view, true);
    let labels = chk_item(MenuCommand::ToggleLabels, t.labels, false, None);
    let connectors = chk_item(MenuCommand::ToggleConnectors, t.connectors, false, None);
    let rulers = chk_item(
        MenuCommand::ToggleRulers,
        if is_de { "Lineale & Raster" } else { "Rulers & Grid" },
        false,
        None,
    );
    let snapping = chk_item(MenuCommand::ToggleSnapping, t.snapping, false, None);
    let layer_prot = chk_item(
        MenuCommand::ToggleLayerProtection,
        if is_de { "Ebenenschutz" } else { "Layer Protection" },
        false,
        acc(Modifiers::ALT, Code::KeyL),
    );
    let wood_plates = chk_item(
        MenuCommand::ToggleWoodPlates,
        if is_de {
            "Holzplatten anzeigen"
        } else {
            "Show Wood Plates"
        },
        true,
        None,
    );
    let right_sidebar = chk_item(MenuCommand::ToggleRightSidebar, t.layers_title, true, None);
    let power_sim = chk_item(MenuCommand::TogglePowerSim, t.volt_btn, false, None);
    let perf_monitor = chk_item(
        MenuCommand::TogglePerfMonitor,
        "Hardware Monitor",
        false,
        Some(Accelerator::new(None, Code::F3)),
    );
    let bars_locked = chk_item(
        MenuCommand::ToggleBarsLocked,
        if is_de {
            "Seitenleisten sperren"
        } else {
            "Lock Sidebars & Panels"
        },
        false,
        None,
    );

    let _ = view_menu.append(&cmd_item(
        MenuCommand::FitView,
        t.reset_view,
        acc(Modifiers::SUPER, Code::Digit0),
    ));
    let _ = view_menu.append(&cmd_item(
        MenuCommand::Toggle3D,
        if is_de {
            "3D-Ansicht umschalten"
        } else {
            "Toggle 3D View"
        },
        None,
    ));
    let _ = view_menu.append(&PredefinedMenuItem::separator());
    let _ = view_menu.append(&labels);
    let _ = view_menu.append(&connectors);
    let _ = view_menu.append(&rulers);
    let _ = view_menu.append(&snapping);
    let _ = view_menu.append(&layer_prot);
    let _ = view_menu.append(&wood_plates);
    let _ = view_menu.append(&right_sidebar);
    let _ = view_menu.append(&power_sim);
    let _ = view_menu.append(&perf_monitor);
    let _ = view_menu.append(&bars_locked);
    let _ = view_menu.append(&PredefinedMenuItem::fullscreen(None));
    let _ = view_menu.append(&PredefinedMenuItem::separator());

    let theme_sub = Submenu::new(if is_de { "Design / Theme" } else { "Theme" }, true);
    let theme_system = chk_item(
        MenuCommand::SetTheme(ThemeMode::System),
        ThemeMode::System.label(is_de),
        true,
        None,
    );
    let theme_dark = chk_item(
        MenuCommand::SetTheme(ThemeMode::Dark),
        ThemeMode::Dark.label(is_de),
        false,
        None,
    );
    let theme_light = chk_item(
        MenuCommand::SetTheme(ThemeMode::Light),
        ThemeMode::Light.label(is_de),
        false,
        None,
    );
    let _ = theme_sub.append(&theme_system);
    let _ = theme_sub.append(&theme_dark);
    let _ = theme_sub.append(&theme_light);
    let _ = view_menu.append(&theme_sub);

    let color_types = chk_item(MenuCommand::SetColorMode(ColorMode::Types), t.color_types, true, None);
    let color_layers = chk_item(MenuCommand::SetColorMode(ColorMode::Layers), t.color_layers, false, None);
    let color_off = chk_item(MenuCommand::SetColorMode(ColorMode::Off), t.color_off, false, None);
    let _ = view_menu.append(&PredefinedMenuItem::separator());
    let _ = view_menu.append(&color_types);
    let _ = view_menu.append(&color_layers);
    let _ = view_menu.append(&color_off);
    let _ = menu.append(&view_menu);

    // 5. Einstellungen / Settings
    let settings_menu = Submenu::new(t.menu_settings, true);
    let _ = settings_menu.append(&cmd_item(MenuCommand::OpenPowerDialog, t.power_dialog, None));
    let _ = settings_menu.append(&cmd_item(MenuCommand::OpenHeightDialog, t.height_dialog, None));
    let _ = settings_menu.append(&PredefinedMenuItem::separator());
    let _ = settings_menu.append(&cmd_item(
        MenuCommand::OpenSettingsGeneral,
        if is_de {
            "Einstellungen & Tastenkürzel..."
        } else {
            "Settings & Shortcuts..."
        },
        None,
    ));
    let _ = settings_menu.append(&cmd_item(
        MenuCommand::OpenSettingsShortcuts,
        if is_de {
            "Tastaturkürzel anpassen..."
        } else {
            "Customize Shortcuts..."
        },
        None,
    ));
    let _ = settings_menu.append(&cmd_item(
        MenuCommand::BlueprintExport,
        if is_de {
            "Bauplan-Druck & Export..."
        } else {
            "Blueprint Print & Export..."
        },
        None,
    ));
    let _ = menu.append(&settings_menu);

    // 6. Window
    let window_menu = Submenu::new("Window", true);
    let cab_window = chk_item(
        MenuCommand::ToggleCabWindow,
        if is_de {
            "Fahren & Stellwerk"
        } else {
            "Drive & Signal Box"
        },
        false,
        None,
    );
    let _ = window_menu.append(&PredefinedMenuItem::minimize(None));
    let _ = window_menu.append(&PredefinedMenuItem::maximize(None));
    let _ = window_menu.append(&PredefinedMenuItem::separator());
    let _ = window_menu.append(&cab_window);
    let _ = window_menu.append(&PredefinedMenuItem::separator());
    let _ = window_menu.append(&PredefinedMenuItem::close_window(None));
    window_menu.set_as_windows_menu_for_nsapp();
    let _ = menu.append(&window_menu);

    // 7. Hilfe / Help
    let help_menu = Submenu::new(t.menu_help, true);
    let _ = help_menu.append(&cmd_item(
        MenuCommand::OpenHelpTab(0),
        if is_de {
            "Anleitung & Funktionen..."
        } else {
            "Help & Feature Guide..."
        },
        Some(Accelerator::new(None, Code::F1)),
    ));
    let _ = help_menu.append(&cmd_item(
        MenuCommand::OpenHelpTab(1),
        if is_de {
            "Bildanleitung: Menüs & Oberfläche"
        } else {
            "Visual Guide: Menus & UI"
        },
        None,
    ));
    let _ = help_menu.append(&cmd_item(
        MenuCommand::OpenHelpTab(8),
        if is_de {
            "Tastaturkürzel"
        } else {
            "Keyboard Shortcuts"
        },
        None,
    ));
    let _ = help_menu.append(&PredefinedMenuItem::separator());
    let _ = help_menu.append(&cmd_item(
        MenuCommand::ShowWelcome,
        if is_de {
            "Willkommens-Bildschirm..."
        } else {
            "Welcome Screen..."
        },
        None,
    ));
    let _ = help_menu.append(&cmd_item(
        MenuCommand::ShowDemoGallery,
        if is_de {
            "Demo-Anlagen..."
        } else {
            "Demo Layouts..."
        },
        None,
    ));
    let _ = help_menu.append(&PredefinedMenuItem::separator());
    let _ = help_menu.append(&cmd_item(
        MenuCommand::OpenHelpTab(2),
        if is_de {
            "Ebenen-Handbuch..."
        } else {
            "Layers & Heights Guide..."
        },
        None,
    ));
    let _ = help_menu.append(&cmd_item(
        MenuCommand::OpenHelpTab(4),
        if is_de {
            "Spannungs-Handbuch..."
        } else {
            "Voltage Simulation Guide..."
        },
        None,
    ));
    let _ = help_menu.append(&cmd_item(
        MenuCommand::OpenHelpTab(3),
        if is_de {
            "Druck-Handbuch..."
        } else {
            "Layer Printing Guide..."
        },
        None,
    ));
    let _ = help_menu.append(&cmd_item(
        MenuCommand::OpenHelpTab(9),
        if is_de {
            "Gleiskatalog (JSON)..."
        } else {
            "Track Catalog (JSON)..."
        },
        None,
    ));
    let _ = help_menu.append(&cmd_item(
        MenuCommand::OpenHelpTab(7),
        if is_de {
            "Mehrbenutzer & Server..."
        } else {
            "Multi-User & Server..."
        },
        None,
    ));
    let _ = help_menu.append(&PredefinedMenuItem::separator());
    let _ = help_menu.append(&cmd_item(
        MenuCommand::OpenHelpTab(10),
        if is_de {
            "Über RAILbench..."
        } else {
            "About RAILbench..."
        },
        None,
    ));
    help_menu.set_as_help_menu_for_nsapp();
    let _ = menu.append(&help_menu);

    let handles = DynamicMenuHandles {
        undo,
        redo,
        copy,
        paste,
        duplicate,
        sel_connected,
        flip,
        group,
        split_replace,
        track_props,
        auto_ramp,
        delete_sel,
        labels,
        connectors,
        rulers,
        snapping,
        layer_prot,
        wood_plates,
        right_sidebar,
        power_sim,
        perf_monitor,
        bars_locked,
        theme_system,
        theme_dark,
        theme_light,
        color_types,
        color_layers,
        color_off,
        cab_window,
    };
    (menu, handles)
}

impl NativeMacMenu {
    pub(crate) fn new(ctx: &egui::Context, lang: Lang, recents: &[String]) -> Self {
        let pending_ids = Arc::new(Mutex::new(Vec::<String>::new()));
        let pending_cb = Arc::clone(&pending_ids);
        let ctx_cb = ctx.clone();
        MenuEvent::set_event_handler(Some(move |ev: MenuEvent| {
            if let Ok(mut q) = pending_cb.lock() {
                q.push(ev.id.0);
            }
            ctx_cb.request_repaint();
        }));
        let (menu, handles) = build_muda_menu(lang, recents);
        menu.init_for_nsapp();
        Self {
            menu,
            handles,
            last_lang: lang,
            last_recents: recents.to_vec(),
            pending_ids,
        }
    }

    pub(crate) fn sync_and_poll(&mut self, app: &mut RailbenchApp, ctx: &egui::Context) {
        let drained: Vec<String> = self
            .pending_ids
            .lock()
            .map(|mut q| q.drain(..).collect())
            .unwrap_or_default();
        for id in drained {
            if let Some(cmd) = MenuCommand::from_id(&id) {
                dispatch_menu_command(app, ctx, cmd);
            }
        }

        let cur_recents = existing_recent_paths(app);
        if app.lang != self.last_lang || cur_recents != self.last_recents {
            let (menu, handles) = build_muda_menu(app.lang, &cur_recents);
            menu.init_for_nsapp();
            self.menu = menu;
            self.handles = handles;
            self.last_lang = app.lang;
            self.last_recents = cur_recents;
        }

        let has_sel = !app.selected.is_empty();
        let one_piece = single_selected_piece_id(app).is_some();
        self.handles.undo.set_enabled(!app.undo_stack.is_empty());
        self.handles.redo.set_enabled(!app.redo_stack.is_empty());
        self.handles.copy.set_enabled(has_sel);
        self.handles.paste.set_enabled(app.clipboard.is_some());
        self.handles.duplicate.set_enabled(has_sel);
        self.handles.sel_connected.set_enabled(has_sel);
        self.handles.flip.set_enabled(has_sel);
        self.handles.group.set_enabled(has_sel);
        self.handles.split_replace.set_enabled(one_piece);
        self.handles.track_props.set_enabled(one_piece);
        self.handles.auto_ramp.set_enabled(has_sel);
        self.handles.delete_sel.set_enabled(has_sel);

        self.handles.labels.set_checked(app.show_labels);
        self.handles.connectors.set_checked(app.show_connectors);
        self.handles.rulers.set_checked(app.show_rulers);
        self.handles.snapping.set_checked(app.snapping_enabled);
        self.handles.layer_prot.set_checked(app.layer_protection);
        self.handles.wood_plates.set_checked(app.show_wood_plates);
        self.handles.right_sidebar.set_checked(app.show_right_sidebar);
        self.handles.power_sim.set_checked(app.power_sim_enabled);
        self.handles.perf_monitor.set_checked(app.perf_monitor.visible);
        self.handles.bars_locked.set_checked(app.bars_locked);

        self.handles
            .theme_system
            .set_checked(app.app_settings.theme_mode == ThemeMode::System);
        self.handles
            .theme_dark
            .set_checked(app.app_settings.theme_mode == ThemeMode::Dark);
        self.handles
            .theme_light
            .set_checked(app.app_settings.theme_mode == ThemeMode::Light);

        self.handles.color_types.set_checked(app.color_mode == ColorMode::Types);
        self.handles.color_layers.set_checked(app.color_mode == ColorMode::Layers);
        self.handles.color_off.set_checked(app.color_mode == ColorMode::Off);
        self.handles.cab_window.set_checked(app.cab_ui.show_window);
    }
}
