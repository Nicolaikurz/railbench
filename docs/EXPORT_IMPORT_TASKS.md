# Aufgabenplan: Gleisplan Import & Export (Rocrail & Märklin CS2/CS3)

## Ziel
Gleispläne aus **RailBench** in ein schematisches Stellpult-Raster überführen und kompatible **Export- und Import-Funktionen** für folgende Formate umsetzen:
1. **Rocrail** (`plan.xml`)
2. **Märklin CS2 / CS3** (`gleisbild.cs2` + `gleisbilder/*.cs2`, importierbar auf CS2, CS2-PC und per CS2-Import auf CS3)

> **Rechtlicher Hinweis (Clean-Room-Regeln):**
> - Komplett eigener Quellcode; **kein** kopierter Code, keine fremden SVG-Symbole, Logos oder Handbuchtexte von Rocrail oder Märklin.
> - Markennamen nur sachlich/beschreibend im Menü verwenden (z. B. *„Export für Rocrail (plan.xml)“*, *„Export für Märklin CS2/CS3 (.cs2)“*) plus Hinweis auf unabhängige Drittanbieter-Kompatibilität.
> - Nur offene Klartext-Formate (`plan.xml`, `.cs2`) nutzen – kein Umgehen von Schutzmechanismen oder proprietären Binärdatenbanken.

---

## Architektur: Gemeinsames Zwischenmodell (`SchematicPlan`)

Alle Zielsteuerungen arbeiten auf einem ganzzahligen 2D-Raster `(x, y)` pro Ebene (`z`) mit 90°-Drehungen (`0° / 90° / 180° / 270°`).

```text
RailBench Layout (mm, Winkel, Connectors, Layers)
        │
        ▼
  SchematicPlan  ◄──►  Rocrail Adapter (plan.xml)
  (Raster x,y,z) ◄──►  Märklin CS2 Adapter (gleisbild.cs2 + gleisbilder/*.cs2)
```

---

## Aufgabenliste

### 1. Optionale Digital-Metadaten in `railbench-core`
- [ ] In `rust/railbench-core/src/types.rs` (`TrackPiece`) optionale, 100 % abwärtskompatible Felder ergänzen (`#[serde(default, skip_serializing_if = "Option::is_none")]`):
  - `decoder_address: Option<u16>` (Weichen-, Signal- oder Rückmelder-Adresse)
  - `decoder_protocol: Option<String>` (`DCC`, `MM`, `mfx`)
- [ ] In der RailBench-Eigenschaften-Seitenleiste (Inspector) Eingabefelder für Adresse & Protokoll bei Weichen, Signalen und Kontakten anzeigen.

### 2. Gemeinsamer Konverter `SchematicPlan` (`rust/railbench-app/src/export/schematic.rs`)
- [ ] Neutrale Datenstrukturen definieren:
  - `SchematicLayer { id, name, z }`
  - `SchematicCell { x, y, z, rotation_90, kind, name, address, protocol, flags }`
  - `SchematicKind`: `Straight`, `Curve`, `TurnoutLeft`, `TurnoutRight`, `ThreeWay`, `Crossing`, `DoubleSlip`, `Buffer`, `Signal`, `Feedback`, `Tunnel`, `Bridge`, `Connector`
- [ ] **RailBench → `SchematicPlan`**:
  - Ebenen (`Layer`) 1:1 auf `z`-Ebenen abbilden.
  - Gleisstücke über `CatalogEntry.kind` auf `SchematicKind` mappen (inkl. `has_signal`, `has_tunnel`, `has_bridge`, `is_isolator`).
  - Konfigurierbare Rastergröße (z. B. Kompakt / Mittel / Fein) + Kollisionsauflösung, damit schräge Bahnhöfe und enge Radien nicht übereinander landen.
  - Verbindungen (`connectors.connected_to`) nutzen, um saubere Übergänge und 90°-Drehungen zu bestimmen.
- [ ] **`SchematicPlan` → RailBench** (für Import aus Rocrail / CS2):
  - Rasterzellen auf Standard-Gleisstücke des gewählten Katalogs/Maßstabs abbilden und automatisch über `update_layout_connections` verbinden.
- [ ] Unit-Tests mit den Demo-Strecken aus `demotracks/` (`mainline-h0.railbench`, `alpenland-h0.railbench`, …).

### 3. Rocrail-Adapter (`rust/railbench-app/src/export/rocrail.rs`)
- [ ] **Export (`plan.xml`)**:
  - `<plan>` mit `<zlevel>` je Ebene erzeugen.
  - `<tklist>` (`straight`, `curve`, `buffer`, `connector`, …) mit `x`, `y`, `z`, `ori="north|east|south|west"`.
  - `<swlist>` (`left`, `right`, `threeway`, `crossing`, `dcrossing`) inkl. optionaler `addr1`/`prot`.
  - `<sglist>` (Signale) und `<fblist>` (Rückmelder/Kontakte).
- [ ] **Import (`plan.xml`)**:
  - `<zlevel>`, `<tklist>`, `<swlist>`, `<sglist>`, `<fblist>` parsen → `SchematicPlan` → RailBench `Layout`.
- [ ] Roundtrip- und Validierungstests (Export → Re-Import & Prüfung in Rocrail).

### 4. Märklin CS2/CS3-Adapter (`rust/railbench-app/src/export/maerklin_cs2.rs`)
- [ ] **Export (`gleisbild.cs2` + `gleisbilder/<name>.cs2`)**:
  - `gleisbild.cs2` mit `[seite]`-Einträgen pro Ebene erzeugen.
  - Pro Ebene eine `.cs2`-Datei mit `[element]`-Blöcken erzeugen:
    - `.id` (X/Y-Koordinate im CS2-Format)
    - `.typ` (`gerade`, `bogen`, `linksweiche`, `rechtsweiche`, `dreiwegweiche`, `dkw`, `prellbock`, `signal`, `s88kontakt`, …)
    - `.drehung` (`0..3`)
    - `.artikel` / Adresse (falls hinterlegt)
  - Als ZIP-Archiv oder Ordnerstruktur exportieren, die direkt auf USB-Stick für CS2 / CS3-Import bzw. CS2-PC-Software kopiert werden kann.
- [ ] **Import (`.cs2`)**:
  - `gleisbild.cs2` + `gleisbilder/*.cs2` einlesen → `SchematicPlan` → RailBench `Layout`.
- [ ] Unit-Tests für CS2-Koordinaten-Codierung und Element-Mapping.

### 5. UI-Integration in RailBench
- [ ] Im Export-Dialog (`Datei → Exportieren`) neuen Bereich **„Steuerungs-Gleisplan“** ergänzen:
  - Auswahl: **Rocrail (`plan.xml`)** oder **Märklin CS2/CS3 (`.cs2`)**
  - Kompakte 2D-Raster-Vorschau pro Ebene + Schieberegler für Rasterdichte vor dem Speichern.
- [ ] Im Import-Dialog (`Datei → Importieren`) **Rocrail (`plan.xml`)** und **Märklin CS2 (`.cs2`)** anbieten.
- [ ] Hinweis auf unabhängige Drittanbieter-Kompatibilität in UI & `README.md` aufnehmen.

### 6. Optional: Direkter Import in RailControl
- [ ] Prüfen, ob RailControl dieselben Formate (**Rocrail `plan.xml`** und **Märklin `.cs2`**) direkt über die Web-UI importieren/exportieren soll (legt neue Ebenen an, ohne bestehende Loks oder Einstellungen zu verändern).
