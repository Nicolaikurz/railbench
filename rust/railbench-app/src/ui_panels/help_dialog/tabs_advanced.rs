use super::widgets::*;
use super::*;

#[allow(unused_variables)]
pub(super) fn render_tab_advanced(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    app: &mut RailbenchApp,
    p: RailbenchPalette,
    is_de: bool,
    dark: bool,
    open_keymap: &mut bool,
) {
    match app.help_tab {
        // 7: Multi-User & Server
        7 => {
            render_section_header(
                ui,
                p,
                if is_de { "Multi-User Zusammenarbeit & Server-Autostart" } else { "Multi-User Collaboration & Server Auto-Start" },
                if is_de {
                    "Arbeiten Sie mit mehreren Personen gleichzeitig ueber LAN oder Internet per WebSocket an einem gemeinsamen Gleisplan ueber den eingebetteten WebSocket-Server (`--server`)."
                } else {
                    "Collaborate simultaneously over LAN or Internet via WebSocket on the same layout using the built-in Rust WebSocket server (`--server`)."
                },
            );
            let cards = if is_de {
                vec![
                    HelpCard {
                        title: "1. Echtzeit-Synchronisation",
                        body: "Gleisplatzierungen, Verschieben, Drehungen, Hoehenrampen und Grundplatten werden sofort an alle verbundenen Planer synchronisiert.",
                    },
                    HelpCard {
                        title: "2. Live-Auswahl, Benutzer & Chat",
                        body: "Jeder Teilnehmer besitzt Name & Farbe; aktuelle Teilnehmerliste, Markierungen und Raum-Chat stehen direkt im Sync-Dialog zur Verfuegung.",
                    },
                    HelpCard {
                        title: "3. Passwort-Schutz & Raeume",
                        body: "Raeume koennen optional mit einem Passwort gesichert werden; unbefugte Clients ohne Kennwort werden abgewiesen.",
                    },
                    HelpCard {
                        title: "4. Automatisches Speichern",
                        body: "Der integrierte Server sichert Raumstaende automatisch im Verzeichnis `~/.railbench/saved_plans/<raum>.railbench`.",
                    },
                ]
            } else {
                vec![
                    HelpCard {
                        title: "1. Real-Time Synchronization",
                        body: "Track placements, drags, rotations, gradient ramps, and baseboard edits sync immediately across all connected peers.",
                    },
                    HelpCard {
                        title: "2. Live Presence, Selections & Chat",
                        body: "Each participant picks a display name and color; active peer selections and live room chat update without blocking your canvas.",
                    },
                    HelpCard {
                        title: "3. Room Passwords & Multi-Room Hosting",
                        body: "Secure rooms with an optional password so only authorized collaborators can join and edit the layout.",
                    },
                    HelpCard {
                        title: "4. Automatic Persistence",
                        body: "The embedded server persists room layouts automatically to `~/.railbench/saved_plans/<room>.railbench`.",
                    },
                ]
            };
            render_card_grid(ui, p, dark, &cards);

            ui.add_space(4.0);
            ui.label(
                RichText::new(if is_de {
                    "Startvariablen fuer Server-Autostart (Kommandozeile)"
                } else {
                    "CLI Flags for Collaboration Server & Auto-Connect"
                })
                .strong()
                .size(14.0)
                .color(p.text_main),
            );
            ui.add_space(6.0);
            let cli_rows = if is_de {
                vec![
                    ("--server / --collab-server".into(), "aus".into(), "Startet den eingebetteten WebSocket-Server beim Programmstart.".into()),
                    ("--port <Port>".into(), "3000".into(), "Legt den TCP-Port fest (z. B. `--port 8080`, Auto-Fallback +20).".into()),
                    ("--password <PW>".into(), "keines".into(), "Passwort fuer den Standardraum festlegen.".into()),
                    ("--room <Name>".into(), "default".into(), "Namen des Startraums festlegen.".into()),
                    ("--connect <URL>".into(), "aus".into(), "Verbindet den Client beim Start direkt mit einem WebSocket-Server.".into()),
                ]
            } else {
                vec![
                    ("--server / --collab-server".into(), "off".into(), "Automatically starts the embedded WebSocket server on launch.".into()),
                    ("--port <Port>".into(), "3000".into(), "Sets server TCP port (e.g. `--port 8080`, auto-fallback up to +20).".into()),
                    ("--password <PW>".into(), "none".into(), "Sets room password requirement.".into()),
                    ("--room <Name>".into(), "default".into(), "Sets active collaborative room name.".into()),
                    ("--connect <URL>".into(), "off".into(), "Auto-connects the client to the given `ws://...` server on startup.".into()),
                ]
            };
            render_three_col_table(
                ui,
                p,
                dark,
                if is_de {
                    ["Startflag", "Standard", "Bedeutung / Funktion"]
                } else {
                    ["CLI Flag", "Default", "Description"]
                },
                &cli_rows,
                [0.34, 0.18, 0.48],
                false,
            );

            ui.add_space(12.0);
            ui.label(
                RichText::new(if is_de { "Umgebungsvariablen" } else { "Environment Variables" })
                    .strong()
                    .size(13.5)
                    .color(p.text_main),
            );
            ui.add_space(6.0);
            let env_rows = if is_de {
                vec![
                    ("`RAILBENCH_SERVER`".into(), "`1` / `true`".into(), "Aktiviert Server-Autostart.".into()),
                    ("`RAILBENCH_PORT`".into(), "`3000`".into(), "Konfiguriert den Server-Port.".into()),
                    ("`RAILBENCH_PASSWORD`".into(), "`geheim123`".into(), "Passwort fuer den Raumschutz.".into()),
                    ("`RAILBENCH_ROOM`".into(), "`bergstrecke`".into(), "Standard-Raumnamen setzen.".into()),
                    ("`RAILBENCH_CONNECT`".into(), "`1`".into(), "Automatische Verbindung beim Start.".into()),
                ]
            } else {
                vec![
                    ("`RAILBENCH_SERVER`".into(), "`1` / `true`".into(), "Auto-starts embedded server on launch.".into()),
                    ("`RAILBENCH_PORT`".into(), "`3000`".into(), "Configures the WebSocket server port.".into()),
                    ("`RAILBENCH_PASSWORD`".into(), "`secret123`".into(), "Sets the room password.".into()),
                    ("`RAILBENCH_ROOM`".into(), "`staging-yard`".into(), "Configures default room name.".into()),
                    ("`RAILBENCH_CONNECT`".into(), "`1`".into(), "Auto-connects local client on start.".into()),
                ]
            };
            render_three_col_table(
                ui,
                p,
                dark,
                if is_de {
                    ["Variable", "Beispiel", "Wirkung"]
                } else {
                    ["Variable", "Example", "Effect"]
                },
                &env_rows,
                [0.34, 0.24, 0.42],
                false,
            );
            ui.add_space(10.0);
            render_callout(
                ui,
                p,
                dark,
                if is_de {
                    "**Start-Beispiele:**\n- Native App als Host + Auto-Connect: `railbench-app --server --port 3000 --password geheim --room anlage1 --connect`\n- Client direkt verbinden: `railbench-app --connect ws://192.168.1.10:3000 --room anlage1`"
                } else {
                    "**Quickstart Examples:**\n- Native App Hosting + Connect: `railbench-app --server --port 3000 --password secret --room yard1 --connect`\n- Auto-Connect as Client: `railbench-app --connect ws://192.168.1.10:3000 --room yard1`"
                },
            );
        }

        // 8: Keyboard Shortcuts
        8 => {
            ui.horizontal_top(|ui| {
                let avail = ui.available_width();
                let btn_w = 172.0_f32;
                let left_w = (avail - btn_w - 10.0).max(160.0);
                ui.spacing_mut().item_spacing.x = 10.0;
                ui.allocate_ui_with_layout(
                    egui::vec2(left_w, 0.0),
                    egui::Layout::top_down(egui::Align::Min),
                    |ui| {
                        ui.set_width(left_w);
                        ui.label(
                            RichText::new(if is_de { "Tastaturkuerzel-Referenz" } else { "Keyboard Shortcuts Reference" })
                                .strong()
                                .size(18.0)
                                .color(p.text_main),
                        );
                        ui.add(
                            egui::Label::new(
                                RichText::new(if is_de {
                                    "Nutzen Sie diese Kurzbefehle fuer schnelles und fluessiges Arbeiten:"
                                } else {
                                    "Master these shortcuts for rapid layout design and editing:"
                                })
                                .size(12.5)
                                .color(p.text_sub),
                            )
                            .wrap(),
                        );
                    },
                );
                let btn = egui::Button::new(
                    RichText::new(if is_de {
                        "Tastaturkuerzel anpassen..."
                    } else {
                        "Customize Shortcuts..."
                    })
                    .strong()
                    .size(12.0)
                    .color(Color32::WHITE),
                )
                .fill(p.primary_hover)
                .corner_radius(CornerRadius::same(6))
                .min_size(egui::vec2(btn_w, 28.0));
                if ui.add(btn).clicked() {
                    *open_keymap = true;
                }
            });
            ui.add_space(6.0);
            let (line_r, _) = ui.allocate_exact_size(egui::vec2(ui.available_width(), 2.0), egui::Sense::hover());
            ui.painter().rect_filled(line_r, 0.0, p.border_main);
            ui.add_space(10.0);

            let mut sc_rows: Vec<(String, String, String)> = KEY_ACTION_DEFS
                .iter()
                .map(|def| {
                    let key = app.app_settings.effective_key(def.action);
                    let lbl = if is_de { def.label_de } else { def.label_en };
                    let cat = match def.category {
                        KeyCategory::File => if is_de { "Datei" } else { "File" },
                        KeyCategory::Edit => if is_de { "Bearbeiten" } else { "Edit" },
                        KeyCategory::View => if is_de { "Ansicht" } else { "View" },
                        KeyCategory::Tools => if is_de { "Werkzeuge" } else { "Tools" },
                    };
                    (key, format!("**{lbl}**"), cat.to_string())
                })
                .collect();

            if is_de {
                sc_rows.push(("Shift+Mausrad".into(), "Gleis unter Cursor stufenlos drehen".into(), "Bearbeiten".into()));
                sc_rows.push(("Rechts / Mittel + Ziehen".into(), "Arbeitsflaeche verschieben (Pan)".into(), "Navigation".into()));
                sc_rows.push(("Strg / Shift + Klick".into(), "Auswahl erweitern / umschalten".into(), "Auswahl".into()));
            } else {
                sc_rows.push(("Shift+Wheel".into(), "Rotate track smoothly with scroll wheel".into(), "Editing".into()));
                sc_rows.push(("Right / Middle + Drag".into(), "Pan canvas or 3D viewport".into(), "Navigation".into()));
                sc_rows.push(("Ctrl / Shift + Click".into(), "Add or toggle item in selection".into(), "Selection".into()));
            }

            render_three_col_table(
                ui,
                p,
                dark,
                if is_de {
                    ["Kuerzel", "Aktion", "Kategorie"]
                } else {
                    ["Shortcut", "Action", "Category"]
                },
                &sc_rows,
                [0.27, 0.48, 0.25],
                true,
            );
        }

        // 9: Track Catalog JSON
        9 => {
            render_section_header(
                ui,
                p,
                if is_de { "Gleiskatalog-Format & JSON-Beispiel (Spur H0)" } else { "Track Catalog Format & JSON Example (H0 Scale)" },
                if is_de {
                    "Railbench unterstuetzt das Importieren eigener Gleisbibliotheken ueber **Anlage -> Gleiskatalog importieren (.json)...**. Eigene Kataloge bleiben dauerhaft getrennt vom eingebauten Katalog gespeichert."
                } else {
                    "Import custom track libraries via **Layout -> Import Track Catalog (.json)...**. Custom catalogs persist cleanly as user overrides without overwriting built-in data."
                },
            );
            let cards = if is_de {
                vec![
                    HelpCard {
                        title: "Katalog-Kopfdaten",
                        body: "- `scale`: Nenngroesse (`\"H0\"`, `\"TT\"`, `\"N\"`, `\"Z\"`, `\"1\"`, `\"G\"`, `\"0\"`)\n- `gauge`: Spurweite in mm (`16.5`, `12.0`, `9.0`, `6.5`, `45.0`, `32.0`)\n- `hasRoadbed`: `true` fuer Bettungsgleis\n- `conductors`: `2` (Zweileiter) oder `3` (Dreileiter)",
                    },
                    HelpCard {
                        title: "Unterstuetzte Gleistypen (17 Typen)",
                        body: "`straight`, `curve`, `turnout-left`, `turnout-right`, `curved-turnout-left`, `curved-turnout-right`, `three-way`, `double-slip`, `crossing`, `uncoupler`, `buffer-stop`, `feeder`, `isolating`, `flex`, `turntable`, `transfer-table`, `accessory`.",
                    },
                ]
            } else {
                vec![
                    HelpCard {
                        title: "Catalog Header Properties",
                        body: "- `scale`: Scale name (`\"H0\"`, `\"TT\"`, `\"N\"`, `\"Z\"`, `\"1\"`, `\"G\"`, `\"0\"`)\n- `gauge`: Track gauge in mm (`16.5`, `12.0`, `9.0`, `6.5`, `45.0`, `32.0`)\n- `hasRoadbed`: `true` for roadbed ballast\n- `conductors`: `2` (2-rail DC) or `3` (3-rail AC)",
                    },
                    HelpCard {
                        title: "Supported Track Types (17 Kinds)",
                        body: "`straight`, `curve`, `turnout-left`, `turnout-right`, `curved-turnout-left`, `curved-turnout-right`, `three-way`, `double-slip`, `crossing`, `uncoupler`, `buffer-stop`, `feeder`, `isolating`, `flex`, `turntable`, `transfer-table`, `accessory`.",
                    },
                ]
            };
            render_card_grid(ui, p, dark, &cards);

            ui.horizontal_wrapped(|ui| {
                let copy_btn = egui::Button::new(
                    RichText::new(if is_de { "JSON kopieren" } else { "Copy JSON" })
                        .strong()
                        .size(12.0)
                        .color(Color32::WHITE),
                )
                .fill(p.primary_hover)
                .corner_radius(CornerRadius::same(6));
                if ui.add(copy_btn).clicked() {
                    ui.ctx().copy_text(EXAMPLE_H0_CATALOG_JSON.to_string());
                    app.show_toast(if is_de {
                        "In Zwischenablage kopiert!"
                    } else {
                        "Copied to clipboard!"
                    });
                }

                let dl_btn = egui::Button::new(
                    RichText::new(if is_de {
                        "JSON herunterladen (railbench-catalog-h0-example.json)"
                    } else {
                        "Download JSON (railbench-catalog-h0-example.json)"
                    })
                    .strong()
                    .size(12.0)
                    .color(p.text_main),
                )
                .fill(surface_color(dark))
                .stroke(Stroke::new(1.0_f32, p.border_main))
                .corner_radius(CornerRadius::same(6));
                if ui.add(dl_btn).clicked() {
                    if let Some(path) = rfd::FileDialog::new()
                        .set_file_name("railbench-catalog-h0-example.json")
                        .add_filter("Catalog JSON", &["json"])
                        .save_file()
                    {
                        if std::fs::write(&path, EXAMPLE_H0_CATALOG_JSON).is_ok() {
                            app.show_toast(if is_de {
                                "Beispiel-Katalog gespeichert"
                            } else {
                                "Example catalog saved"
                            });
                        }
                    }
                }

                ui.label(
                    RichText::new(if is_de {
                        "Spur H0 · 16,5 mm · 17 Gleistypen"
                    } else {
                        "Scale H0 · 16.5 mm Gauge · 17 Track Kinds"
                    })
                    .size(11.5)
                    .color(p.text_muted),
                );
            });
            ui.add_space(8.0);

            Frame::new()
                .fill(Color32::from_rgb(15, 23, 42))
                .corner_radius(CornerRadius::same(8))
                .inner_margin(Margin::same(12))
                .stroke(Stroke::new(1.0_f32, Color32::from_rgb(51, 65, 85)))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    egui::ScrollArea::both()
                        .id_salt("help_catalog_json_scroll")
                        .max_height(270.0)
                        .show(ui, |ui| {
                            ui.add(
                                egui::Label::new(
                                    RichText::new(EXAMPLE_H0_CATALOG_JSON)
                                        .monospace()
                                        .size(11.0)
                                        .color(Color32::from_rgb(226, 232, 240)),
                                )
                                .extend(),
                            );
                        });
                });
        }

        // 10: About & Track Systems
        10 => {
            let about_title = if is_de {
                "Ueber Railbench & Gleissysteme"
            } else {
                "About Railbench & Track Libraries"
            };
            let about_desc = if is_de {
                format!(
                    "**Railbench {}** ist eine Open-Source-Modellbahn-CAD-Anwendung fuer die Planung, 3D-Visualisierung, Zugsimulation und elektrische Netzanalyse (Native Rust + `egui` / `wgpu`).",
                    crate::version::APP_VERSION_TAG
                )
            } else {
                format!(
                    "**Railbench {}** is an open-source model railway layout design, 3D visualization, train simulation, and electrical analysis CAD application (Native Rust + `egui` / `wgpu`).",
                    crate::version::APP_VERSION_TAG
                )
            };
            Frame::new()
                .fill(surface_color(dark))
                .corner_radius(CornerRadius::same(10))
                .inner_margin(Margin::same(14))
                .stroke(Stroke::new(1.0_f32, p.border_main))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        if let Some(tex) = get_or_load_guide_texture(ctx, GuideImage::BrandEmblem) {
                            ui.image((tex.id(), egui::vec2(88.0, 88.0)));
                            ui.add_space(12.0);
                        }
                        ui.vertical(|ui| {
                            ui.label(RichText::new(about_title).strong().size(17.0).color(p.text_main));
                            ui.add_space(4.0);
                            rich_label(ui, p, &about_desc, 12.5);
                        });
                    });
                });
            ui.add_space(12.0);

            ui.label(
                RichText::new(if is_de {
                    "Unterstuetzte Nenngroessen & Gleisbibliotheken:"
                } else {
                    "Supported Scale Systems & Catalogs:"
                })
                .strong()
                .size(13.5)
                .color(p.text_main),
            );
            ui.add_space(6.0);

            let systems: [&str; 6] = if is_de {
                [
                    "**H0 (1:87)**: Maerklin C-Gleis, Maerklin K-Gleis, Maerklin M-Gleis, Trix C-Gleis",
                    "**H0 (1:87)**: Piko A-Gleis, Roco Line, Tillig Elite, Peco Streamline Code 100, Kato Unitrack H0, Bachmann E-Z Track H0",
                    "**TT (1:120)**: Tillig TT Modellgleis, Tillig TT Bettungsgleis, Kuehn TT Gleis",
                    "**N (1:160)**: Fleischmann Piccolo, Minitrix, Kato Unitrack N, Peco Streamline N Code 55, Bachmann E-Z Track N",
                    "**Z (1:220)**: Maerklin mini-club, Rokuhan Z",
                    "**0 / 1 / G**: Lenz Spur 0, Maerklin Spur 1, LGB Spur G + 7 Strassensysteme (H0-G)",
                ]
            } else {
                [
                    "**H0 (1:87)**: Maerklin C-Track, Maerklin K-Track, Maerklin M-Track, Trix C-Track",
                    "**H0 (1:87)**: Piko A-Track, Roco Line, Tillig Elite, Peco Streamline Code 100, Kato Unitrack HO, Bachmann E-Z Track H0",
                    "**TT (1:120)**: Tillig TT Model Track, Tillig TT Roadbed Track, Kuehn TT Track",
                    "**N (1:160)**: Fleischmann Piccolo, Minitrix, Kato Unitrack N, Peco Streamline N Code 55, Bachmann E-Z Track N",
                    "**Z (1:220)**: Maerklin mini-club, Rokuhan Z",
                    "**0 / 1 / G**: Lenz Scale 0, Maerklin Scale 1, LGB Scale G + 7 Street Systems (H0-G)",
                ]
            };
            for sys in systems {
                ui.horizontal_top(|ui| {
                    ui.add_space(6.0);
                    ui.label(RichText::new("•").strong().color(p.primary));
                    rich_label(ui, p, sys, 12.2);
                });
            }

            ui.add_space(10.0);
            render_callout(
                ui,
                p,
                dark,
                if is_de {
                    "**Plattform-Unterstuetzung:** Native Rust Desktop-Builds (`egui` + `wgpu`) fuer **Linux (`x86_64` / `aarch64`: Native, AppImage, Flatpak, Snap)**, **Windows (`x86_64` / `arm64`: Portables ZIP)** und **macOS (`arm64` Apple Silicon & `x64` Intel: `.dmg` / `.zip`)**."
                } else {
                    "**Platform Support:** Native Rust desktop builds (`egui` + `wgpu`) for **Linux (`x86_64` / `aarch64`: Native, AppImage, Flatpak, Snap)**, **Windows (`x86_64` / `arm64`: Portable ZIP)**, and **macOS (`arm64` Apple Silicon & `x64` Intel: `.dmg` / `.zip`)**."
                },
            );

            ui.label(
                RichText::new(if is_de {
                    "Lizenziert unter der GNU General Public License v3 (GPLv3). Alle eingebauten prozeduralen 3D-Modelle sind quelloffen und frei nutzbar. Alle Gleismarken (Maerklin, Trix, Piko, Roco, Fleischmann, Tillig, Kato, Lenz, LGB) sind Warenzeichen der jeweiligen Hersteller."
                } else {
                    "Licensed under the GNU General Public License v3 (GPLv3). All built-in procedural 3D models are open source and royalty-free. Track product names and brands are trademarks of their respective manufacturers."
                })
                .size(11.0)
                .color(p.text_muted),
            );
        }

        // 11: GNU GPLv3 License (embedded verbatim from repository LICENSE)
        _ => {
            render_section_header(
                ui,
                p,
                if is_de {
                    "Lizenz — GNU General Public License v3 (GPLv3)"
                } else {
                    "License — GNU General Public License v3 (GPLv3)"
                },
                if is_de {
                    "RAILbench ist freie Software unter der **GNU General Public License Version 3** (oder neuer). Der vollstaendige, unveraenderte Lizenztext ist direkt in der Anwendung eingebettet:"
                } else {
                    "RAILbench is free software licensed under the **GNU General Public License Version 3** (or later). The complete verbatim license text is built directly into the application:"
                },
            );

            ui.horizontal(|ui| {
                let copy_lbl = if is_de {
                    "Lizenztext kopieren"
                } else {
                    "Copy License Text"
                };
                if ui
                    .add(
                        egui::Button::new(
                            RichText::new(copy_lbl)
                                .strong()
                                .size(11.5)
                                .color(Color32::WHITE),
                        )
                        .fill(p.primary_hover)
                        .corner_radius(CornerRadius::same(6)),
                    )
                    .clicked()
                {
                    ui.ctx().copy_text(GNU_GPL_V3_LICENSE.to_string());
                }
            });
            ui.add_space(8.0);

            Frame::new()
                .fill(p.bg_input)
                .corner_radius(CornerRadius::same(8))
                .inner_margin(Margin::same(12))
                .stroke(Stroke::new(1.0_f32, p.border_main))
                .show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    egui::ScrollArea::vertical()
                        .id_salt("help_gpl_license_scroll")
                        .max_height(340.0)
                        .show(ui, |ui| {
                            ui.add(
                                egui::Label::new(
                                    RichText::new(GNU_GPL_V3_LICENSE)
                                        .monospace()
                                        .size(10.5)
                                        .color(p.text_main),
                                )
                                .wrap(),
                            );
                        });
                });
        }
    }
}
