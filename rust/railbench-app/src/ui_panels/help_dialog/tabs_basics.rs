use super::widgets::*;
use super::*;

#[allow(unused_variables)]
pub(super) fn render_tab_basics(
    ui: &mut egui::Ui,
    ctx: &egui::Context,
    app: &mut RailbenchApp,
    p: RailbenchPalette,
    is_de: bool,
    dark: bool,
    open_keymap: &mut bool,
) {
    match app.help_tab {
        0 => {
            render_section_header(
                ui,
                p,
                if is_de { "Erste Schritte mit Railbench" } else { "Getting Started with Railbench" },
                if is_de {
                    "**Railbench** ist eine moderne, hochpraezise CAD-Gleisplanungssoftware fuer den Modellbahn-Bereich. Sie verbindet millimetergenaue CAD-Geometrien mit elektrischer Traktionssimulation, flexibler Mehrebenen-Verwaltung und druckfertigen Bauplaenen."
                } else {
                    "**Railbench** is a high-precision track planning CAD application engineered for model railway hobbyists. It combines millimetric CAD geometry with electrical simulation, multi-level layout design, and print-ready schematics."
                },
            );
            let cards = if is_de {
                vec![
                    HelpCard {
                        title: "1. Gleise hinzufuegen",
                        body: "Waehlen Sie Gleise aus dem **linken Katalog** (`Gleise` / `Strassen`). Klicken Sie auf ein Gleis oder ziehen Sie es per **Drag & Drop** direkt auf die Arbeitsflaeche.",
                    },
                    HelpCard {
                        title: "2. Intelligentes Einrasten (Snapping)",
                        body: "Das automatische magnetische Einrasten (`S`) verbindet Gleisenden nahtlos, berechnet exakte Winkel und schliesst Verbindungen im Millimeterbereich.",
                    },
                    HelpCard {
                        title: "3. Drehen & Verschieben",
                        body: "Gleise mit der Maus ziehen zum Verschieben. Drehen um den gewaehlten Winkelschritt mit `R` (bzw. `Shift+R` gegen den Uhrzeigersinn). `Shift + Mausrad` dreht fein unter dem Cursor!",
                    },
                    HelpCard {
                        title: "4. Mehrfachauswahl & Modus-Filter",
                        body: "Linksklick oder Rechteck-Aufziehrahmen im freien Bereich markiert Elemente. Der aktive linke Reiter steuert die Bearbeitung (`Gleise`, `Strassen`, `3D`-Gebaeude, `Gelaende` oder `Platte`).",
                    },
                ]
            } else {
                vec![
                    HelpCard {
                        title: "1. Adding Tracks",
                        body: "Browse track pieces in the **left catalog sidebar**. Click any piece to append it, or **drag and drop** it directly onto the canvas.",
                    },
                    HelpCard {
                        title: "2. Smart Snapping",
                        body: "Automatic magnetic snapping (`S` key) seamlessly aligns track ends, calculates exact angles, and connects track geometry within millimetric tolerances.",
                    },
                    HelpCard {
                        title: "3. Rotating & Moving",
                        body: "Drag tracks with the mouse to move them. Rotate by your active step using `R` (`Shift+R` counter-clockwise). Hold `Shift + Mouse Wheel` or edit exact angles in the bottom selection bar.",
                    },
                    HelpCard {
                        title: "4. Multi-Selection & Tab Scope",
                        body: "Click items or drag with the **Left Mouse Button in an empty area** for marquee selection (`Ctrl`/`Shift` extends). Selection/dragging automatically follows the active sidebar tab (`Tracks`, `Streets`, `3D`, `Terrain`, `Table`).",
                    },
                ]
            };
            render_card_grid(ui, p, dark, &cards);
            render_callout(
                ui,
                p,
                dark,
                if is_de {
                    "**Navigationstipp:** Halten Sie die **rechte Maustaste** oder das **Mausrad (Mittelklick)** gedrueckt, um den Plan frei zu verschieben (Pan). Drehen Sie das **Mausrad** zum stufenlosen Zoomen und druecken Sie `Strg+0` zum Zentrieren."
                } else {
                    "**Navigation Pro-Tip:** Hold **Right Mouse Button** or **Middle Click** to pan the canvas. Use the **Mouse Wheel** (or `+` / `-`) to zoom smoothly, and press `Ctrl+0` anytime to re-center the layout."
                },
            );
        }

        // 1: Visual Guide
        1 => {
            render_section_header(
                ui,
                p,
                if is_de { "Bildanleitung: Menues & Oberflaeche" } else { "Visual Guide: Menus & Interface" },
                if is_de {
                    "Ein kurzer Rundgang durch das Railbench-Fenster. Jedes Bild erklaert die Bereiche und die wichtigsten Schaltflaechen der Oberflaeche."
                } else {
                    "A quick tour of the Railbench window. Each picture highlights where to find the tools and explains what the controls do."
                },
            );
            let steps: [(&str, GuideImage, &str, &str); 5] = if is_de {
                [
                    (
                        "1. Das Hauptfenster",
                        GuideImage::Layout,
                        "Bereiche des Hauptfensters",
                        "- **Obere Werkzeugleiste**: Enthaelt Hauptmenues, Katalog-Reiter, Schnellaktionen und Modus-Schalter.\n- **Linke Katalog-Seitenleiste**: Gleiskatalog mit Suche & Filtern, Strassen, 3D-Modelle, Gelaende, Platte und Stueckliste (nur verbaute Artikel + Artikelnummern inkl. PDF/CSV).\n- **2D-Zeichenflaeche / 3D-Ansicht (`3`)**: Arbeitsflaeche mit Millimeter-Linealen. Rechts/Mittel-Ziehen zum Verschieben, Mausrad zum Zoomen, `Strg+0` zum Zentrieren.\n- **Rechtes Ebenen-Panel (`Shift+B`)**: Listet alle Hoehenebenen mit Sichtbarkeits-, Sperr- und Loesch-Schaltern sowie **+ Ebene** und **Hoehen / Rampe...**.\n- **Untere Auswahlleiste**: Erscheint automatisch, sobald ein oder mehrere Gleise bzw. Modelle markiert sind.",
                    ),
                    (
                        "2. Die Werkzeugleiste & alle Schaltflaechen",
                        GuideImage::Toolbar,
                        "Menues und Schnellschalter der Werkzeugleiste",
                        "- **Obere Zeile (Menues)**: Anlage (Neu, Oeffnen, Zuletzt geoeffnet, Demo-Anlagen, Speichern, Bauplan-Export & Drucken, XML, Teileliste CSV, Gleiskatalog importieren, Collaborate, Startbildschirm), Bearbeiten, Ansicht, Einstellungen & Hilfe.\n- **Zweite Zeile (v.l.n.r.)**: Reiter (`Gleise`, `Strassen`, `3D`, `Gelaende`, `Platte`, `Liste`) · Neu/Oeffnen/Speichern · `Snap (S)` · `Ebenenschutz (Alt+L)` · `Messen (M)` · `CAD-Tools` · Drehen `R` / `Shift+R` + Winkelschritt · `Farben (C)` · `Nummern (N)` · `Spannung (P)` · `Fahren` (Cab & Stellwerk) & `3D (3)` · `DE/EN` · `Collab` · `Design` · `Ebenen (Shift+B)`.",
                    ),
                    (
                        "3. Die Auswahlleiste & Eigenschafts-Schalter",
                        GuideImage::Selection,
                        "Auswahlleiste mit Hoehe, Winkel und Eigenschaften",
                        "Erscheint unten, sobald Elemente markiert sind: Auswahl-Anzahl, Ebenen-Auswahl, **Hoehenfeld (mm)**, **Winkelfeld (deg)**, `Einspeisung (F)`, `Trennstelle (I)`, `Oberleitung (O)`, `OL-Einspeisung (Shift+F)`, `OL-Trennstelle (Shift+I)`, `Signal (Shift+S)`, `Weichenlaterne (W)` & `Decoder (Shift+W)`, `Bruecke (B)`, `Tunnel (T)`, Drehen und `Loeschen (Entf)`.",
                    ),
                    (
                        "4. Rechtsklick-Kontextmenue am Gleis",
                        GuideImage::ContextMenu,
                        "Rechtsklick-Kontextmenue eines Gleisstuecks",
                        "Rechtsklick auf ein Gleis oeffnet das Kontextmenue mit Artikelnummer, Ebene/Hoehe, `Hoehe & Steigung... (M)`, `Verbundene Gleise auswaehlen`, `Ganze Ebene auswaehlen`, `Eigenschaften / Info...`, `Gleis teilen / ersetzen`, Signal-Optionen (`Shift+S`), Bruecke (`B`), Tunnel (`T`), Oberleitung (`O`) und Weichen-Zubehoer (`W` / `Shift+W`).",
                    ),
                    (
                        "5. Panel Hoehe & Rampe",
                        GuideImage::HeightRamp,
                        "Panel Hoehe & Rampe, Reiter Steigung",
                        "- **Hoehe / Ebene**: Setzt gewaehlte Gleise auf die Hoehe einer Zielebene oder auf einen festen Millimeterwert.\n- **Steigung / Rampe**: Berechnet gleichmaessige lineare oder S-Kurven-Uebergaenge zwischen Start A und Ende B inkl. `Auto-Fit`, Gefaelle-Pruefung (`<= 3,0%` sicher, `3,0-4,5%` maessig, `> 4,5%` steil).\n- **Generator**: Erzeugt automatisch gerade, gebogene oder kreisfoermige Wendel-Rampen ab einem offenen Verbinder.",
                    ),
                ]
            } else {
                [
                    (
                        "1. The Main Window",
                        GuideImage::Layout,
                        "Main window areas",
                        "- **Top Toolbar**: Dropdown menus, catalog tab switchers, quick file/edit actions, and mode toggles.\n- **Left Catalog Sidebar**: Tracks (with search & filters), Roads, 3D Buildings, Terrain Editor, Table Benchwork, and Part List (used items & article numbers only, with PDF/CSV export).\n- **2D Canvas / 3D View (`3`)**: Workspace with edge millimeter rulers. Right/middle drag to pan, scroll wheel to zoom, `Ctrl+0` to fit.\n- **Right Layers Panel (`Shift+B`)**: Lists height decks with Eye (visibility), Lock (freeze), Delete, `+ Add Layer`, and `Heights / Ramp...`.\n- **Bottom Selection Bar**: Appears automatically whenever tracks or models are selected.",
                    ),
                    (
                        "2. The Toolbar & Quick Buttons",
                        GuideImage::Toolbar,
                        "Toolbar menus and quick action buttons",
                        "- **Top Row (Menus)**: Layout (New, Open, Open Recent, Demos, Save, Save As, Blueprint Export & Print, XML, Part List CSV, Import Track Catalog, Collaborate, Welcome), Edit, View, Settings & Help.\n- **Second Row (Left to Right)**: Tabs (`Tracks`, `Roads`, `3D`, `Terrain`, `Table`, `Part List`) · New/Open/Save · `Snap (S)` · `Layer Lock (Alt+L)` · `Measure (M)` · `CAD Tools` · Rotate `R` / `Shift+R` + Step · `Colors (C)` · `Labels (N)` · `Voltage (P)` · `Drive` (Cab & Signal Box) & `3D (3)` · `DE/EN` · `Collab` · `Theme` · `Layers (Shift+B)`.",
                    ),
                    (
                        "3. The Selection Bar & Property Toggles",
                        GuideImage::Selection,
                        "Selection bar with height, angle and property toggles",
                        "Appears at the bottom when items are selected: piece count, layer selector, **Height (mm)**, **Angle (deg)**, `Power Feeder (F)`, `Rail Isolator (I)`, `Catenary (O)`, `Catenary Feeder (Shift+F)`, `Catenary Isolator (Shift+I)`, `Signal (Shift+S)`, `Turnout Lantern (W)` & `Decoder (Shift+W)`, `Bridge (B)`, `Tunnel (T)`, Rotate buttons, and `Delete (Del)`.",
                    ),
                    (
                        "4. Track Right-Click Context Menu",
                        GuideImage::ContextMenu,
                        "Right-click context menu on a track piece",
                        "Right-click any track piece to inspect its catalog ID, layer & elevation, open `Height & Ramp... (M)`, select connected tracks or whole layer, inspect `Properties / Info...`, split/replace track, and toggle Signal (`Shift+S`), Bridge (`B`), Tunnel (`T`), Catenary (`O`), or Turnout Accessories (`W` / `Shift+W`).",
                    ),
                    (
                        "5. Height & Ramp Panel",
                        GuideImage::HeightRamp,
                        "Height & Ramp panel, Slope tab",
                        "- **Height / Level tab**: Moves tracks to a target deck height or fixed millimeter elevation.\n- **Slope / Ramp tab**: Computes smooth linear or S-curve grade transitions between Start A and End B with live gradient check (`<= 3.0%` safe, `3.0-4.5%` moderate, `> 4.5%` steep).\n- **Generator tab**: Builds straight, curved, or spiral helix ramp tracks directly from an open connector.",
                    ),
                ]
            };
            for (title, img, caption, body) in steps {
                render_guide_step_card(ui, ctx, p, dark, title, img, caption, body);
            }
        }

        // 2: Layers & Heights
        2 => {
            render_section_header(
                ui,
                p,
                if is_de { "Mehrebenen-Verwaltung & Hoehenplanung" } else { "Multi-Deck Layers & Height Management" },
                if is_de {
                    "Mit Railbench konstruieren Sie mehrstoeckige Modellbahnanlagen (z. B. Grundebene, Bergetappen, Rampen und verdeckte Schattenbahnhoefe) mit echten vertikalen Millimeterhoehen."
                } else {
                    "Design multi-level model train layouts (ground level, upper mountain decks, ramps, and hidden staging yards) with real vertical millimeter elevations."
                },
            );
            let cards = if is_de {
                vec![
                    HelpCard {
                        title: "Schwebendes Ebenen-Menue",
                        body: "Druecken Sie `Shift+B` oder klicken Sie auf **Ebenen** in der Leiste. Ebenen sind nach ihrer Hoehe sortiert (hoechste Ebene oben).",
                    },
                    HelpCard {
                        title: "Sichtbarkeit & Sperrschutz",
                        body: "Blendet ueberliegende Ebenen per **Auge-Symbol** aus oder friert sie per **Schloss-Symbol** ein. `Alt+L` schaltet den globalen Ebenenschutz um.",
                    },
                    HelpCard {
                        title: "Ebenen & Holzplatten",
                        body: "Ueber das Ebenen-Menue lassen sich Name, Farbe und Standardhoehe (mm) pro Ebene festlegen; ueber **Ansicht -> Holzplatten anzeigen** werden die Trassenbretter in 3D ein-/ausgeblendet.",
                    },
                    HelpCard {
                        title: "Gleise Ebene zuweisen (M)",
                        body: "Gleise markieren und Taste `M` druecken (oder **Hoehen / Rampe...** oeffnen), um ausgewaehlte Gleise einer Ebene oder Wunschhoehe zuzuordnen.",
                    },
                    HelpCard {
                        title: "Rampen- & Steigungsrechner",
                        body: "Berechnet gleichmaessige Uebergaenge (z. B. `0 mm -> 80 mm`) und prueft die Steigung:\n- `<= 3.0%`: Empfohlen (Sanft)\n- `3.0% - 4.5%`: Maessig (schwere Zuege pruefen)\n- `> 4.5%`: Warnung (Schleudergefahr)",
                    },
                ]
            } else {
                vec![
                    HelpCard {
                        title: "Floating Layers Menu",
                        body: "Press `Shift+B` or click the **Layers** button in the toolbar to toggle the floating layers manager sorted by deck height.",
                    },
                    HelpCard {
                        title: "Visibility & Lock Protection",
                        body: "Click the **Eye** icon to hide upper decks while working below, or lock a layer with the **Lock** icon. Press `Alt+L` to toggle layer selection lock.",
                    },
                    HelpCard {
                        title: "Edit Name, Color & Wood Plates",
                        body: "Configure each deck's name, color swatch, and base millimeter height in the Layers sidebar; toggle 3D contoured wood sub-plates via **View -> Show Wood Plates**.",
                    },
                    HelpCard {
                        title: "Move Tracks to Layer (M)",
                        body: "Select tracks and press `M` (or use the bottom Selection Bar dropdown) to assign tracks to another deck and synchronize elevation.",
                    },
                    HelpCard {
                        title: "Ramp & Incline Calculator",
                        body: "Computes smooth elevation transitions (`0 mm -> 80 mm`) with live gradient diagnostics:\n- `<= 3.0%`: Recommended\n- `3.0% - 4.5%`: Moderate\n- `> 4.5%`: Steep warning (slippage risk)",
                    },
                ]
            };
            render_card_grid(ui, p, dark, &cards);
            render_callout(
                ui,
                p,
                dark,
                if is_de {
                    "**Schwebende Auswahlleiste:** Sobald Gleise markiert sind, erscheint unten eine kompakte Leiste, um Ebene, Hoehe, Winkel und alle Elektrik-Schalter mit einem Klick zu steuern."
                } else {
                    "**Floating Selection Bar:** Whenever one or more tracks are selected, a quick bar appears at the bottom center of the viewport to edit layer, height, angle, and accessories in one click."
                },
            );
        }

        // 3: Print & Export
        3 => {
            render_section_header(
                ui,
                p,
                if is_de { "Ebenengetrennter PDF-Export & Bauplan-Druck (Strg+P)" } else { "Layer-Separated PDF Export & Blueprints (Ctrl+P)" },
                if is_de {
                    "Railbench exportiert echte ebenengetrennte Bauplaene sowie verlustfreie Projekt- und Stuecklisten-Dateien fuer den schrittweisen Anlagenbau."
                } else {
                    "Railbench exports true layer-separated vector blueprints alongside lossless project backups and parts lists designed for real layout construction."
                },
            );
            let cards = if is_de {
                vec![
                    HelpCard {
                        title: "1. Eine Seite je Ebene (PDF)",
                        body: "Jede Ebene wird auf einem eigenen vektorisierten PDF-Blatt ausgegeben (`Uebersicht`, pro Ebene ein Blatt und abschliessende Stueckliste).",
                    },
                    HelpCard {
                        title: "2. Exakt identischer Massstab",
                        body: "Alle Ebenenblaetter teilen sich exakt denselben Ursprung, Massstab und Rahmen - so liegen Brueckenpfeiler und Wendeln deckungsgleich uebereinander.",
                    },
                    HelpCard {
                        title: "3. Abgeblendete Referenzkonturen (Ghosting)",
                        body: "Auf Wunsch werden Nachbarebenen zart angedeutet, um Ueberfahrten, Tunnelportale und Stuetzen sofort ablesen zu koennen.",
                    },
                    HelpCard {
                        title: "4. SVG, XML, CSV & Projektformat",
                        body: "Unterstuetzt `.railbench` (JSON), `.xml`, massstabstreues `1:1 mm SVG` (inkl. Raster & Elektrik-Symbolen) und Semikolon-getrennte **Stuecklisten-CSV (`Strg+E`)**.",
                    },
                ]
            } else {
                vec![
                    HelpCard {
                        title: "1. One Sheet Per Layer (Vector PDF)",
                        body: "Exports a clean multi-page vector PDF containing a full overview page, dedicated sheet per layer, and final Part List.",
                    },
                    HelpCard {
                        title: "2. Identical Bounding Box & Scale",
                        body: "Every exported deck sheet shares the exact same world origin and scale so bridge piers, tunnel portals, and helix overlaps align perfectly.",
                    },
                    HelpCard {
                        title: "3. Ghosted Reference Outlines",
                        body: "Optionally overlay faint dimmed outlines of adjacent layers on each page for clear vertical spatial reference.",
                    },
                    HelpCard {
                        title: "4. 1:1 SVG, XML & Part List CSV",
                        body: "Export lossless `.railbench`, interoperable `.xml`, 1:1 mm vector `.svg` blueprints, and Excel-ready **Part List CSV (`Ctrl+E`)** with track totals.",
                    },
                ]
            };
            render_card_grid(ui, p, dark, &cards);
            render_callout(
                ui,
                p,
                dark,
                if is_de {
                    "**So exportieren Sie:** Druecken Sie `Strg+P` (oder **Anlage -> Bauplan-Export & Drucken...**) fuer Vektor-PDF, Drucken oder 1:1 mm SVG; XML und Teileliste-CSV liegen direkt im **Anlage**-Menue."
                } else {
                    "**How to Export / Print:** Press `Ctrl+P` (or **Layout -> Blueprint Export & Print...**) for Vector PDF, Printing, or 1:1 mm SVG; XML and Part List CSV are directly under the **Layout** menu."
                },
            );
        }

        // 4: Voltage Simulation
        4 => {
            render_section_header(
                ui,
                p,
                if is_de { "Spannungsabfall, Kurzschluss & Traktionsstrom" } else { "Voltage Drop, Short-Circuit & Traction Simulation" },
                if is_de {
                    "Pruefen Sie Spannungseinbrueche, getrennte Blockabschnitte, 2-Leiter-Kehrschleifen und Oberleitungs-Speisekreise in Echtzeit."
                } else {
                    "Verify reliable locomotive voltage, isolated block sections, 2-wire reversing loop short circuits, and overhead catenary feeds in real time."
                },
            );
            let cards = if is_de {
                vec![
                    HelpCard {
                        title: "Farb-Heatmap (Taste P)",
                        body: "Taste `P` blendet die Spannungs-Heatmap ein:\n- **Gruen (> 92%)**: Optimale Spannung\n- **Gelb/Orange (> 80%)**: Maessiger Abfall\n- **Rot (< 80%)**: Kritisch - Einspeisung ergaenzen!\n- **Grau/Rot markiert**: Stromlos oder **2-Leiter-Kurzschluss** (rote Bake in 3D!)",
                    },
                    HelpCard {
                        title: "Einspeisepunkte (F / Shift+F)",
                        body: "Gleis markieren und `F` druecken, um einen Schienen-Einspeisepunkt zu setzen (`Shift+F` fuer Oberleitung). Das Netz wird sofort neu berechnet.",
                    },
                    HelpCard {
                        title: "Trennstellen & Isolatoren (I / Shift+I)",
                        body: "`I` setzt einen Schienen-Isolierstoss (`Shift+I` in der Oberleitung) zur Trennung von Boosterkreisen, Kehrschleifen und Blockabschnitten.",
                    },
                    HelpCard {
                        title: "Spannung, Loks & Weichen-Zubehoer",
                        body: "Konfigurieren Sie `10V-24V` Presets, Lokstrom (`100-1000 mA`), Zuganzahl, **getrennte/parallele Oberleitung** sowie beleuchtete Weichenlaternen (`W`) & Decoder (`Shift+W`).",
                    },
                ]
            } else {
                vec![
                    HelpCard {
                        title: "Color Heatmap (P Key)",
                        body: "Press `P` to toggle the voltage heatmap:\n- **Green (> 92%)**: Optimal voltage\n- **Amber (> 80%)**: Moderate drop\n- **Red (< 80%)**: Critical drop - add feeder!\n- **Disconnected / Short**: Highlighted in 2D and marked with a red beacon in 3D!",
                    },
                    HelpCard {
                        title: "Power Feeders (F / Shift+F)",
                        body: "Select any track and press `F` to attach a rail power feeder (`Shift+F` for overhead catenary feeder). Network voltage recomputes live.",
                    },
                    HelpCard {
                        title: "Track Isolators (I / Shift+I)",
                        body: "Press `I` to place a rail isolator (`Shift+I` for catenary insulator) for booster districts, reversing loop isolation, and signal blocks.",
                    },
                    HelpCard {
                        title: "Voltage, Locos & Turnout Accessories",
                        body: "Configure `10V-24V` presets, per-loco load (`100-1000 mA`), train count, separate/parallel catenary mode, and lighted turnout lanterns (`W`) & decoders (`Shift+W`).",
                    },
                ]
            };
            render_card_grid(ui, p, dark, &cards);
        }

        // 5: Baseboards & Terrain
        5 => {
            render_section_header(
                ui,
                p,
                if is_de { "Grundplatte, Ebenenplatten, CAD-Sketcher & Gelaende" } else { "Table, Layer Plates, 2D CAD Sketcher & Terrain" },
                if is_de {
                    "Planen Sie Ihre Anlage passgenau fuer Ihren Raum - mit parametrischen Tischformen, interaktivem 2D-CAD-Sketcher und 3D-Gelaende-Editor."
                } else {
                    "Design your benchwork to match your room using modular table shapes, the interactive 2D CAD Sketcher, and the 3D Terrain Editor."
                },
            );
            let cards = if is_de {
                vec![
                    HelpCard {
                        title: "Mehr-Tisch Formen & CAD-Sketcher",
                        body: "Kombinieren Sie mehrere Tische (`Rechteck`, `L-Form`, `U-Form`, `T-Form`, `Dreieck`) oder zeichnen Sie freie Grund- und Ebenenplatten per **Polygon-Stift**, **Rechteck** und **Ecken-Editor**.",
                    },
                    HelpCard {
                        title: "Gelaende- & Berg-Editor (Auto-Tunnel)",
                        body: "Modellieren Sie 3D-Berge mit **Berg-** & **Grund-Pinseln** (`Heben`, `Glaetten`, `Plateau`, `Wasser/Sand/Erde`) oder Berg-Vorlagen. Gleise im Berg erhalten automatisch 3D-Tunnelroehren und Portale.",
                    },
                    HelpCard {
                        title: "Holzarten & Trassenbretter",
                        body: "Waehlen Sie Texturen wie **Birke hell**, **Nussbaum dunkel**, **Multiplex**, **Schiefer**, **Grasmatte** oder **CAD-Weiss**. Ebenen-Platten schneiden Steigungs-Trassen automatisch frei.",
                    },
                    HelpCard {
                        title: "Platte anpassen & Lineale (Shift+L)",
                        body: "Klicken Sie im `Platte`-Reiter auf **Platte an Gleise anpassen**, um die kompakteste Tischgroesse automatisch zu berechnen. `Shift+L` schaltet die Rand-Lineale um.",
                    },
                ]
            } else {
                vec![
                    HelpCard {
                        title: "Modular Tables & 2D CAD Sketcher",
                        body: "Combine multiple tables (`Rectangle`, `L-Shape`, `U-Shape`, `T-Shape`, `Triangle`) or sketch freeform tables and layer sub-plates using `Polygon Pen`, `Rectangle`, and `Vertex Edit`.",
                    },
                    HelpCard {
                        title: "Terrain & Mountain Editor (Auto-Tunnels)",
                        body: "Sculpt 3D mountains and ground surfaces with brushes (`Mountain Raise/Smooth/Flatten`, `Water/Sand/Dirt/Hills`) or presets. Intersecting tracks automatically generate 3D tunnel portals.",
                    },
                    HelpCard {
                        title: "Wood Finishes & Contoured Sub-Plates",
                        body: "Choose **Natural Birch**, **Dark Walnut**, **Plywood**, **Slate**, **Grass Mat**, or **Drafting White**, with automatic table cutouts for sloping tracks.",
                    },
                    HelpCard {
                        title: "Fit Table to Tracks & Rulers (Shift+L)",
                        body: "Click **Fit Table to Tracks** in the Board tab to compute tight benchwork bounds with margin. Toggle millimeter edge rulers anytime with `Shift+L`.",
                    },
                ]
            };
            render_card_grid(ui, p, dark, &cards);
        }

        // 6: 3D View
        6 => {
            render_section_header(
                ui,
                p,
                if is_de { "3D-Perspektive, ViewCube, Zuege 3D & 3D Bearbeiten" } else { "3D View, CAD ViewCube, Trains 3D & 3D Editing" },
                if is_de {
                    "Der native `wgpu` 3D-Viewer rendert Gleise, Bruecken, Tunnel, Oberleitung, Zuege und Gebaeude in Echtzeit mit 4x MSAA und Tag/Nacht-Zyklus."
                } else {
                    "The native `wgpu` 3D viewer renders tracks, bridges, tunnels, catenary, locomotives, and scenery in real time with 4x MSAA and a 24h Day/Night cycle."
                },
            );
            let cards = if is_de {
                vec![
                    HelpCard {
                        title: "Volle 360°/180° Kamera & CAD ViewCube",
                        body: "- **Linke Maustaste**: Freie Rundumsicht inkl. Blick **unter den Tisch** fuer Schattenbahnhoefe.\n- **Rechte/Mittlere Maustaste**: Verschieben (Pan) · **Mausrad / +/-**: Zoom.\n- **Mac-Trackpad / Magic Mouse**: Scrollen (zwei Finger) = Pan · Pinch oder `Cmd` + Scrollen = Zoom · `Option` + Scrollen = Orbit.\n- **ViewCube**: Klicken Sie direkt auf `Vorne`, `Hinten`, `Links`, `Rechts`, `Oben`, `Unten` oder die Isometrie-Ecken.",
                    },
                    HelpCard {
                        title: "Direkt in 3D bearbeiten (`3D Bearbeiten`)",
                        body: "Aktivieren Sie **3D Bearbeiten** in der 3D-Leiste (im `Halle`- und `CAD / Minimal`-Modus): Gleise und Modelle direkt anklicken, auf der Platte ziehen, mit `Alt+Ziehen` heben sowie per `R` / `Entf` bearbeiten (folgt dem aktiven Reiter-Filter).",
                    },
                    HelpCard {
                        title: "Fahrbetrieb, Cab View, Stellwerk & Automatik (`Fahren`)",
                        body: "Das abdockbare **Fahren**-Fenster (ideal für einen 2. Monitor) bietet `Geteilt`, `Führerstand` (BR 243, BR 96 Mallet, V 60) und `Stellwerk` mit Fahrregler, Bremse, Kuppeln, Weichen, 3-Lampen-Signalen (`Hp0`/`Hp1`/`Hp2`), deutschen Bahnübergängen (`BÜ` + DB `Bü 0/1`) sowie dem **Automatik**-Reiter für mehrstufige Zug- & Auto-Linien (`Pendel` / `Ring` mit Richtungswechsel pro Halt).",
                    },
                    HelpCard {
                        title: "Modulplanung (FREMO / Mini-Max / T-TRAK / N-TRAK)",
                        body: "Im Reiter **Platte** lassen sich genormte Module mit 90°-Übergangsprofilen anlegen, Trennkanten automatisch auf Weichen/Schräglage prüfen, einzelne Module als `.railmodule.json` speichern/einfügen (inkl. Drehung & Kanten-Snap) sowie Stückliste & PDF-Bauplan pro Modul filtern.",
                    },
                    HelpCard {
                        title: "16 Prozedurale 3D-Modelle & Transparente Daecher",
                        body: "`Bekohlung`, `Dieseltankstelle`, `Lokschuppen` & `Ringlokschuppen` (mit **transparenten Daechern** zur Gleiskontrolle innen), `Drehscheibe`, `Schiebebuehne`, `Bahnhof`, `Stellwerk`, `Signale`, `Baeume` sowie `.glb` / `.gltf`-Import.",
                    },
                    HelpCard {
                        title: "Umgebungsmodi & 24h Tag/Nacht-Zyklus",
                        body: "Wechseln Sie oben links zwischen **Halle & Landschaft** und **CAD / Minimal** und steuern Sie den dynamischen 24h-Sonnenlauf samt beleuchteten Fenstern, Signalen und Weichenlaternen.",
                    },
                    HelpCard {
                        title: "Zurueck zur 2D-Ansicht",
                        body: "Druecken Sie jederzeit `3`, `V` oder `Esc`, um nahtlos zwischen 3D-Ansicht und 2D-CAD-Planung umzuschalten.",
                    },
                ]
            } else {
                vec![
                    HelpCard {
                        title: "Full 360/180 Camera & CAD ViewCube",
                        body: "- **Left Drag**: Free orbit anywhere, including **underneath the baseboard** for staging yards.\n- **Right / Middle Drag**: Pan · **Wheel / +/-**: Zoom.\n- **Mac Trackpad / Magic Mouse**: Scroll (two fingers) = pan · Pinch or `Cmd` + scroll = zoom · `Option` + scroll = orbit.\n- **ViewCube**: Click `Front`, `Back`, `Left`, `Right`, `Top`, `Bottom`, or isometric corners.",
                    },
                    HelpCard {
                        title: "Direct 3D Editing (`Edit 3D`)",
                        body: "Toggle **Edit 3D** in the 3D top bar (works in both `Hall` and `CAD / Minimal`): pick tracks/models in 3D, drag on the table plane, `Alt+Drag` height, or run `R`, `Del`, Close Gap, and Parallel Tracks (scoped by active sidebar tab).",
                    },
                    HelpCard {
                        title: "Drive, Cab View, Signal Box & Automation (`Drive`)",
                        body: "Open the detachable **Drive** window (`Split`, `Cab View`, `Signal Box`) to drive **BR 243**, **BR 96 Mallet**, **V 60**, and road vehicles with 3-lamp signals (`Hp0`/`Hp1`/`Hp2`), German level crossings (`Bü 0/1`), and the **Automation** tab for multi-stop train & car schedules (`Bounce` / `Loop` with per-stop direction reversal).",
                    },
                    HelpCard {
                        title: "Module Planning (FREMO / Mini-Max / T-TRAK / N-TRAK)",
                        body: "In the **Table** tab, add standardized modules with 90° end-profile alignment markers, run live seam validation (detecting turnouts on seams or oblique crossings), save/insert reusable `.railmodule.json` modules with edge-to-edge snapping, and filter BOM/PDF exports per module.",
                    },
                    HelpCard {
                        title: "16 Built-in Models & Transparent Depot Roofs",
                        body: "Includes 16 procedural scale-aware models (Coaling Station, Diesel Fueling, Engine Shed & Roundhouse with **transparent roofs** to inspect interior tracks, Turntable, Transfer Table, Station, Signal Box, Trees) plus `.glb`/`.gltf` import.",
                    },
                    HelpCard {
                        title: "Environments & 24h Day/Night Cycle",
                        body: "Switch between **Hall & Landscape** and **CAD / Minimal**, and scrub the 24-hour sun/moon slider to inspect night-lit windows, signals, and equipped turnout lanterns.",
                    },
                    HelpCard {
                        title: "Return to 2D Plan",
                        body: "Press `3`, `V`, or `Esc` anytime to switch smoothly back to 2D CAD drafting.",
                    },
                ]
            };
            render_card_grid(ui, p, dark, &cards);
            render_callout(
                ui,
                p,
                dark,
                if is_de {
                    "**Weichenlaternen:** Jede Weiche zeigt automatisch eine mechanische DB-Weichenlaterne zur Simulation der Weichenstellung (unbeleuchtet, 0 mA). Erst mit montierter **Laterne (`W`)** leuchtet sie und zaehlt in der Stromsimulation mit."
                } else {
                    "**Turnout Lanterns:** Every turnout shows a mechanical DB position lantern so switch alignment is always visible (unlit, 0 mA). Equipping **Lantern (`W`)** lights it up and includes its current draw in the power simulation."
                },
            );
        }

        _ => {}
    }
}
