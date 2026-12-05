use eframe::egui;

use crate::canvas2d::ColorMode;
use crate::i18n::Lang;
use crate::settings::ThemeMode;
use crate::RailbenchApp;

#[cfg_attr(not(any(target_os = "macos", test)), allow(dead_code))]
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum MenuCommand {
    About,
    Quit,
    NewLayout,
    OpenFile,
    OpenRecent(usize),
    ClearRecents,
    OpenDemo(&'static str),
    ShowDemoGallery,
    Save,
    SaveAs,
    BlueprintExport,
    ExportXml,
    ExportBomCsv,
    ImportCatalog,
    OpenCollab,
    ShowWelcome,
    Undo,
    Redo,
    Copy,
    Paste,
    Duplicate,
    SelectAll,
    SelectConnected,
    RotateCcw,
    RotateCw,
    FlipSelected,
    ToggleGroup,
    SplitOrReplaceTrack,
    TrackProperties,
    OpenHeightDialog,
    ApplyAutoRamp,
    DeleteSelected,
    FitView,
    Toggle3D,
    ToggleLabels,
    ToggleConnectors,
    ToggleRulers,
    ToggleSnapping,
    ToggleLayerProtection,
    ToggleWoodPlates,
    ToggleRightSidebar,
    TogglePowerSim,
    TogglePerfMonitor,
    ToggleBarsLocked,
    SetTheme(ThemeMode),
    SetColorMode(ColorMode),
    OpenPowerDialog,
    OpenSettingsGeneral,
    OpenSettingsShortcuts,
    ToggleCabWindow,
    OpenHelpTab(usize),
}

#[cfg_attr(not(any(target_os = "macos", test)), allow(dead_code))]
pub(super) const DEMO_PATHS: [(&str, &str); 6] = [
    ("Alpenland H0 Demo", "demotracks/alpenland-h0.railbench"),
    ("Mainline H0", "demotracks/mainline-h0.railbench"),
    ("Shunting 0", "demotracks/shunting-0.railbench"),
    ("Switching N", "demotracks/switching-n.railbench"),
    ("Garden G", "demotracks/garden-g.railbench"),
    ("Suitcase Z", "demotracks/suitcase-z.railbench"),
];

#[cfg_attr(not(any(target_os = "macos", test)), allow(dead_code))]
impl MenuCommand {
    pub(crate) fn id(&self) -> String {
        match self {
            Self::About => "app.about".into(),
            Self::Quit => "app.quit".into(),
            Self::NewLayout => "file.new".into(),
            Self::OpenFile => "file.open".into(),
            Self::OpenRecent(idx) => format!("file.recent.{idx}"),
            Self::ClearRecents => "file.recent.clear".into(),
            Self::OpenDemo(path) => format!("file.demo.{path}"),
            Self::ShowDemoGallery => "file.demo_gallery".into(),
            Self::Save => "file.save".into(),
            Self::SaveAs => "file.save_as".into(),
            Self::BlueprintExport => "file.blueprint_export".into(),
            Self::ExportXml => "file.export_xml".into(),
            Self::ExportBomCsv => "file.export_csv".into(),
            Self::ImportCatalog => "file.import_catalog".into(),
            Self::OpenCollab => "file.collab".into(),
            Self::ShowWelcome => "file.welcome".into(),
            Self::Undo => "edit.undo".into(),
            Self::Redo => "edit.redo".into(),
            Self::Copy => "edit.copy".into(),
            Self::Paste => "edit.paste".into(),
            Self::Duplicate => "edit.duplicate".into(),
            Self::SelectAll => "edit.select_all".into(),
            Self::SelectConnected => "edit.select_connected".into(),
            Self::RotateCcw => "edit.rotate_ccw".into(),
            Self::RotateCw => "edit.rotate_cw".into(),
            Self::FlipSelected => "edit.flip".into(),
            Self::ToggleGroup => "edit.group".into(),
            Self::SplitOrReplaceTrack => "edit.split_replace".into(),
            Self::TrackProperties => "edit.track_props".into(),
            Self::OpenHeightDialog => "edit.height_dialog".into(),
            Self::ApplyAutoRamp => "edit.auto_ramp".into(),
            Self::DeleteSelected => "edit.delete".into(),
            Self::FitView => "view.fit".into(),
            Self::Toggle3D => "view.toggle_3d".into(),
            Self::ToggleLabels => "view.labels".into(),
            Self::ToggleConnectors => "view.connectors".into(),
            Self::ToggleRulers => "view.rulers".into(),
            Self::ToggleSnapping => "view.snapping".into(),
            Self::ToggleLayerProtection => "view.layer_protection".into(),
            Self::ToggleWoodPlates => "view.wood_plates".into(),
            Self::ToggleRightSidebar => "view.layers_sidebar".into(),
            Self::TogglePowerSim => "view.power_sim".into(),
            Self::TogglePerfMonitor => "view.perf_monitor".into(),
            Self::ToggleBarsLocked => "view.bars_locked".into(),
            Self::SetTheme(ThemeMode::System) => "view.theme.system".into(),
            Self::SetTheme(ThemeMode::Dark) => "view.theme.dark".into(),
            Self::SetTheme(ThemeMode::Light) => "view.theme.light".into(),
            Self::SetColorMode(ColorMode::Types) => "view.color.types".into(),
            Self::SetColorMode(ColorMode::Layers) => "view.color.layers".into(),
            Self::SetColorMode(ColorMode::Off) => "view.color.off".into(),
            Self::OpenPowerDialog => "settings.power".into(),
            Self::OpenSettingsGeneral => "settings.general".into(),
            Self::OpenSettingsShortcuts => "settings.shortcuts".into(),
            Self::ToggleCabWindow => "window.cab_window".into(),
            Self::OpenHelpTab(tab) => format!("help.tab.{tab}"),
        }
    }

    pub(crate) fn from_id(id: &str) -> Option<Self> {
        if let Some(rest) = id.strip_prefix("file.recent.") {
            return if rest == "clear" {
                Some(Self::ClearRecents)
            } else {
                rest.parse::<usize>().ok().map(Self::OpenRecent)
            };
        }
        if let Some(path) = id.strip_prefix("file.demo.") {
            return DEMO_PATHS
                .iter()
                .find(|(_, p)| *p == path)
                .map(|(_, p)| Self::OpenDemo(p));
        }
        if let Some(tab) = id.strip_prefix("help.tab.") {
            return tab.parse::<usize>().ok().map(Self::OpenHelpTab);
        }
        Some(match id {
            "app.about" => Self::About,
            "app.quit" => Self::Quit,
            "file.new" => Self::NewLayout,
            "file.open" => Self::OpenFile,
            "file.demo_gallery" => Self::ShowDemoGallery,
            "file.save" => Self::Save,
            "file.save_as" => Self::SaveAs,
            "file.blueprint_export" => Self::BlueprintExport,
            "file.export_xml" => Self::ExportXml,
            "file.export_csv" => Self::ExportBomCsv,
            "file.import_catalog" => Self::ImportCatalog,
            "file.collab" => Self::OpenCollab,
            "file.welcome" => Self::ShowWelcome,
            "edit.undo" => Self::Undo,
            "edit.redo" => Self::Redo,
            "edit.copy" => Self::Copy,
            "edit.paste" => Self::Paste,
            "edit.duplicate" => Self::Duplicate,
            "edit.select_all" => Self::SelectAll,
            "edit.select_connected" => Self::SelectConnected,
            "edit.rotate_ccw" => Self::RotateCcw,
            "edit.rotate_cw" => Self::RotateCw,
            "edit.flip" => Self::FlipSelected,
            "edit.group" => Self::ToggleGroup,
            "edit.split_replace" => Self::SplitOrReplaceTrack,
            "edit.track_props" => Self::TrackProperties,
            "edit.height_dialog" => Self::OpenHeightDialog,
            "edit.auto_ramp" => Self::ApplyAutoRamp,
            "edit.delete" => Self::DeleteSelected,
            "view.fit" => Self::FitView,
            "view.toggle_3d" => Self::Toggle3D,
            "view.labels" => Self::ToggleLabels,
            "view.connectors" => Self::ToggleConnectors,
            "view.rulers" => Self::ToggleRulers,
            "view.snapping" => Self::ToggleSnapping,
            "view.layer_protection" => Self::ToggleLayerProtection,
            "view.wood_plates" => Self::ToggleWoodPlates,
            "view.layers_sidebar" => Self::ToggleRightSidebar,
            "view.power_sim" => Self::TogglePowerSim,
            "view.perf_monitor" => Self::TogglePerfMonitor,
            "view.bars_locked" => Self::ToggleBarsLocked,
            "view.theme.system" => Self::SetTheme(ThemeMode::System),
            "view.theme.dark" => Self::SetTheme(ThemeMode::Dark),
            "view.theme.light" => Self::SetTheme(ThemeMode::Light),
            "view.color.types" => Self::SetColorMode(ColorMode::Types),
            "view.color.layers" => Self::SetColorMode(ColorMode::Layers),
            "view.color.off" => Self::SetColorMode(ColorMode::Off),
            "settings.power" => Self::OpenPowerDialog,
            "settings.general" => Self::OpenSettingsGeneral,
            "settings.shortcuts" => Self::OpenSettingsShortcuts,
            "window.cab_window" => Self::ToggleCabWindow,
            _ => return None,
        })
    }
}

pub(crate) fn existing_recent_paths(app: &RailbenchApp) -> Vec<String> {
    app.app_settings
        .recent_files
        .iter()
        .filter(|p| std::path::Path::new(p).exists())
        .cloned()
        .collect()
}

#[cfg_attr(not(any(target_os = "macos", test)), allow(dead_code))]
pub(super) fn single_selected_piece_id(app: &RailbenchApp) -> Option<String> {
    if app.selected.len() == 1 {
        app.layout
            .pieces
            .iter()
            .find(|p| app.selected.contains(&p.id))
            .map(|p| p.id.clone())
    } else {
        None
    }
}

#[cfg_attr(not(any(target_os = "macos", test)), allow(dead_code))]
pub(crate) fn dispatch_menu_command(
    app: &mut RailbenchApp,
    ctx: &egui::Context,
    cmd: MenuCommand,
) {
    match cmd {
        MenuCommand::About => {
            app.help_tab = 10;
            app.show_help_dialog = true;
        }
        MenuCommand::Quit => ctx.send_viewport_cmd(egui::ViewportCommand::Close),
        MenuCommand::NewLayout => app.request_new_layout(),
        MenuCommand::OpenFile => app.request_open_layout_dialog(),
        MenuCommand::OpenRecent(idx) => {
            let recents = existing_recent_paths(app);
            if let Some(path) = recents.get(idx) {
                app.open_layout_path(path);
            }
        }
        MenuCommand::ClearRecents => {
            app.app_settings.recent_files.clear();
            app.save_current_settings();
        }
        MenuCommand::OpenDemo(path) => app.request_open_demo(path),
        MenuCommand::ShowDemoGallery => app.show_demo_dialog = true,
        MenuCommand::Save => {
            app.save_layout_dialog();
        }
        MenuCommand::SaveAs => {
            app.save_layout_as_dialog();
        }
        MenuCommand::BlueprintExport => app.show_export_dialog = true,
        MenuCommand::ExportXml => app.export_xml_dialog(),
        MenuCommand::ExportBomCsv => app.export_bom_csv_dialog(),
        MenuCommand::ImportCatalog => app.import_catalog_dialog(),
        MenuCommand::OpenCollab => app.show_collab_dialog = true,
        MenuCommand::ShowWelcome => app.show_welcome_dialog = true,
        MenuCommand::Undo => {
            if !app.undo_stack.is_empty() {
                app.undo();
            }
        }
        MenuCommand::Redo => {
            if !app.redo_stack.is_empty() {
                app.redo();
            }
        }
        MenuCommand::Copy => {
            if !app.selected.is_empty() {
                app.copy_selected();
            }
        }
        MenuCommand::Paste => {
            if app.clipboard.is_some() {
                app.paste_clipboard(None);
            }
        }
        MenuCommand::Duplicate => {
            if !app.selected.is_empty() {
                app.duplicate_selected();
            }
        }
        MenuCommand::SelectAll => {
            if !ctx.wants_keyboard_input() {
                app.select_all();
            }
        }
        MenuCommand::SelectConnected => {
            if !app.selected.is_empty() {
                app.select_connected_tracks();
            }
        }
        MenuCommand::RotateCcw => app.rotate_selected(-app.rotation_step),
        MenuCommand::RotateCw => app.rotate_selected(app.rotation_step),
        MenuCommand::FlipSelected => {
            if !app.selected.is_empty() {
                app.flip_selected();
            }
        }
        MenuCommand::ToggleGroup => {
            if !app.selected.is_empty() {
                app.toggle_group_selected();
            }
        }
        MenuCommand::SplitOrReplaceTrack => {
            if let Some(pid) = single_selected_piece_id(app) {
                app.replace_track_search.clear();
                app.show_replace_track_piece_id = Some(pid);
            }
        }
        MenuCommand::TrackProperties => {
            if let Some(pid) = single_selected_piece_id(app) {
                app.show_track_props_piece_id = Some(pid);
            }
        }
        MenuCommand::OpenHeightDialog => app.show_height_dialog = true,
        MenuCommand::ApplyAutoRamp => {
            if !app.selected.is_empty() {
                app.apply_auto_ramp_one_shot();
            }
        }
        MenuCommand::DeleteSelected => app.delete_selected(),
        MenuCommand::FitView => app.pending_fit_view = true,
        MenuCommand::Toggle3D => app.toggle_3d(),
        MenuCommand::ToggleLabels => {
            app.show_labels = !app.show_labels;
            app.save_current_settings();
        }
        MenuCommand::ToggleConnectors => {
            app.show_connectors = !app.show_connectors;
            app.save_current_settings();
        }
        MenuCommand::ToggleRulers => {
            app.show_rulers = !app.show_rulers;
            app.save_current_settings();
        }
        MenuCommand::ToggleSnapping => {
            app.snapping_enabled = !app.snapping_enabled;
            app.save_current_settings();
        }
        MenuCommand::ToggleLayerProtection => {
            app.layer_protection = !app.layer_protection;
            app.save_current_settings();
        }
        MenuCommand::ToggleWoodPlates => {
            app.show_wood_plates = !app.show_wood_plates;
            app.save_current_settings();
        }
        MenuCommand::ToggleRightSidebar => {
            app.show_right_sidebar = !app.show_right_sidebar;
            app.save_current_settings();
        }
        MenuCommand::TogglePowerSim => {
            app.power_sim_enabled = !app.power_sim_enabled;
        }
        MenuCommand::TogglePerfMonitor => {
            app.perf_monitor.toggle();
            app.save_current_settings();
        }
        MenuCommand::ToggleBarsLocked => {
            app.bars_locked = !app.bars_locked;
            app.save_current_settings();
        }
        MenuCommand::SetTheme(tm) => {
            app.app_settings.theme_mode = tm;
            match tm {
                ThemeMode::Dark => app.dark_mode = true,
                ThemeMode::Light => app.dark_mode = false,
                ThemeMode::System => {
                    if let Some(is_dark) =
                        crate::settings::resolve_system_dark_mode(Some(ctx), true)
                    {
                        app.dark_mode = is_dark;
                    }
                }
            }
            app.save_current_settings();
        }
        MenuCommand::SetColorMode(cm) => {
            app.color_mode = cm;
            app.save_current_settings();
        }
        MenuCommand::OpenPowerDialog => app.show_power_dialog = true,
        MenuCommand::OpenSettingsGeneral => {
            app.settings_tab = 0;
            app.show_settings_dialog = true;
        }
        MenuCommand::OpenSettingsShortcuts => {
            app.settings_tab = 1;
            app.show_settings_dialog = true;
        }
        MenuCommand::ToggleCabWindow => {
            app.cab_ui.show_window = !app.cab_ui.show_window;
        }
        MenuCommand::OpenHelpTab(tab) => {
            app.help_tab = (tab.min(u8::MAX as usize)) as u8;
            app.show_help_dialog = true;
        }
    }
}

#[cfg(target_os = "macos")]
mod muda_bar;

#[cfg(target_os = "macos")]
pub(crate) use muda_bar::NativeMacMenu;

#[cfg(not(target_os = "macos"))]
mod imp {
    use super::*;

    pub(crate) struct NativeMacMenu;

    impl NativeMacMenu {
        #[allow(dead_code)]
        pub(crate) fn new(_ctx: &egui::Context, _lang: Lang, _recents: &[String]) -> Self {
            Self
        }

        #[allow(dead_code)]
        pub(crate) fn sync_and_poll(&mut self, _app: &mut RailbenchApp, _ctx: &egui::Context) {}
    }
}

#[cfg(not(target_os = "macos"))]
pub(crate) use imp::NativeMacMenu;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn menu_command_id_roundtrips_all_variants() {
        let cmds = [
            MenuCommand::About,
            MenuCommand::Quit,
            MenuCommand::NewLayout,
            MenuCommand::OpenFile,
            MenuCommand::OpenRecent(0),
            MenuCommand::OpenRecent(4),
            MenuCommand::ClearRecents,
            MenuCommand::OpenDemo("demotracks/alpenland-h0.railbench"),
            MenuCommand::OpenDemo("demotracks/mainline-h0.railbench"),
            MenuCommand::ShowDemoGallery,
            MenuCommand::Save,
            MenuCommand::SaveAs,
            MenuCommand::BlueprintExport,
            MenuCommand::ExportXml,
            MenuCommand::ExportBomCsv,
            MenuCommand::ImportCatalog,
            MenuCommand::OpenCollab,
            MenuCommand::ShowWelcome,
            MenuCommand::Undo,
            MenuCommand::Redo,
            MenuCommand::Copy,
            MenuCommand::Paste,
            MenuCommand::Duplicate,
            MenuCommand::SelectAll,
            MenuCommand::SelectConnected,
            MenuCommand::RotateCcw,
            MenuCommand::RotateCw,
            MenuCommand::FlipSelected,
            MenuCommand::ToggleGroup,
            MenuCommand::SplitOrReplaceTrack,
            MenuCommand::TrackProperties,
            MenuCommand::OpenHeightDialog,
            MenuCommand::ApplyAutoRamp,
            MenuCommand::DeleteSelected,
            MenuCommand::FitView,
            MenuCommand::Toggle3D,
            MenuCommand::ToggleLabels,
            MenuCommand::ToggleConnectors,
            MenuCommand::ToggleRulers,
            MenuCommand::ToggleSnapping,
            MenuCommand::ToggleLayerProtection,
            MenuCommand::ToggleWoodPlates,
            MenuCommand::ToggleRightSidebar,
            MenuCommand::TogglePowerSim,
            MenuCommand::TogglePerfMonitor,
            MenuCommand::ToggleBarsLocked,
            MenuCommand::SetTheme(ThemeMode::System),
            MenuCommand::SetTheme(ThemeMode::Dark),
            MenuCommand::SetTheme(ThemeMode::Light),
            MenuCommand::SetColorMode(ColorMode::Types),
            MenuCommand::SetColorMode(ColorMode::Layers),
            MenuCommand::SetColorMode(ColorMode::Off),
            MenuCommand::OpenPowerDialog,
            MenuCommand::OpenSettingsGeneral,
            MenuCommand::OpenSettingsShortcuts,
            MenuCommand::ToggleCabWindow,
            MenuCommand::OpenHelpTab(0),
            MenuCommand::OpenHelpTab(10),
        ];
        for cmd in cmds {
            let encoded = cmd.id();
            assert_eq!(MenuCommand::from_id(&encoded), Some(cmd));
        }
        assert_eq!(MenuCommand::from_id("unknown.item"), None);
    }

    #[test]
    fn dispatch_menu_command_updates_app_state() {
        let mut app = RailbenchApp::default();
        app.persist_settings = false;
        let ctx = egui::Context::default();

        let prev_labels = app.show_labels;
        dispatch_menu_command(&mut app, &ctx, MenuCommand::ToggleLabels);
        assert_ne!(app.show_labels, prev_labels);

        dispatch_menu_command(&mut app, &ctx, MenuCommand::SetColorMode(ColorMode::Layers));
        assert_eq!(app.color_mode, ColorMode::Layers);

        dispatch_menu_command(&mut app, &ctx, MenuCommand::SetTheme(ThemeMode::Light));
        assert_eq!(app.app_settings.theme_mode, ThemeMode::Light);
        assert!(!app.dark_mode);

        dispatch_menu_command(&mut app, &ctx, MenuCommand::ToggleCabWindow);
        assert!(app.cab_ui.show_window);

        dispatch_menu_command(&mut app, &ctx, MenuCommand::OpenHelpTab(8));
        assert!(app.show_help_dialog);
        assert_eq!(app.help_tab, 8);
    }
}
