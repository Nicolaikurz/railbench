use std::collections::BTreeMap;

use super::schematic::{
    layout_to_schematic, schematic_to_layout, SchematicCell, SchematicKind, SchematicLayer,
    SchematicPlan,
};
use super::*;

fn rot90_to_rocrail_ori(rot_90: u8) -> &'static str {
    // Matches RailControl clockwise LayoutRotation:
    // rot_90=0 (0° East)  -> "west"  (RC Rotation90)
    // rot_90=1 (90° South) -> "south" (RC Rotation180)
    // rot_90=2 (180° West) -> "east"  (RC Rotation270)
    // rot_90=3 (270° North)-> "north" (RC Rotation0)
    match rot_90 % 4 {
        0 => "west",
        1 => "south",
        2 => "east",
        _ => "north",
    }
}

fn rocrail_ori_to_rot90(ori: Option<&str>) -> u8 {
    match ori.unwrap_or("west").trim().to_ascii_lowercase().as_str() {
        "west" => 0,
        "south" => 1,
        "east" => 2,
        "north" => 3,
        _ => 0,
    }
}

fn protocol_to_rocrail(proto: Option<&str>) -> &'static str {
    match proto.unwrap_or("").trim().to_ascii_uppercase().as_str() {
        "DCC" => "N",
        "MM" | "MM1" | "MM2" => "M",
        "MFX" => "M",
        _ => "D",
    }
}

fn rocrail_to_protocol(prot: Option<&str>) -> Option<String> {
    match prot?.trim().to_ascii_uppercase().as_str() {
        "N" | "DCC" => Some("DCC".into()),
        "M" | "MM" => Some("MM".into()),
        _ => None,
    }
}

/// Returns `true` when `raw` looks like a Rocrail `plan.xml` document (`<plan ...>`).
pub fn is_rocrail_plan_xml(raw: &str) -> bool {
    let trimmed = raw.trim_start();
    if let Some(pos) = trimmed.find("<plan") {
        let after = trimmed.as_bytes().get(pos + 5).copied().unwrap_or(b' ');
        return after == b' ' || after == b'>' || after == b'\n' || after == b'\r' || after == b'\t';
    }
    false
}

/// Clean-room exporter from a RailBench `Layout` to Rocrail-compatible `plan.xml`.
pub fn export_rocrail_plan_xml(layout: &Layout, catalogs: &[Catalog]) -> String {
    let plan = layout_to_schematic(layout, catalogs, None);
    export_schematic_to_rocrail_xml(&plan)
}

pub fn export_schematic_to_rocrail_xml(plan: &SchematicPlan) -> String {
    let mut xml = String::from("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    let _ = writeln!(
        xml,
        "<plan title=\"{}\" rocrailversion=\"2.1\" healthy=\"true\">",
        escape_xml(&plan.title)
    );

    for layer in &plan.layers {
        let _ = writeln!(
            xml,
            "  <zlevel title=\"{}\" z=\"{}\"/>",
            escape_xml(&layer.name),
            layer.z
        );
    }

    // Track elements (<tklist>)
    xml.push_str("  <tklist>\n");
    let mut tk_idx = 0usize;
    for cell in &plan.cells {
        let tk_type = match cell.kind {
            SchematicKind::Straight => "straight",
            SchematicKind::Curve => "curve",
            SchematicKind::DoubleCurve => "dcurve",
            SchematicKind::Link => "connector",
            SchematicKind::Crossing => "crossing",
            SchematicKind::Buffer => "buffer",
            SchematicKind::Turntable => "turntable",
            SchematicKind::TransferTable => "transfertable",
            _ => continue,
        };
        tk_idx += 1;
        let id = if cell.id.trim().is_empty() {
            format!("tk{tk_idx}")
        } else {
            cell.id.clone()
        };
        let _ = writeln!(
            xml,
            "    <tk id=\"{}\" type=\"{}\" x=\"{}\" y=\"{}\" z=\"{}\" ori=\"{}\"/>",
            escape_xml(&id),
            tk_type,
            cell.x,
            cell.y,
            cell.z,
            rot90_to_rocrail_ori(cell.rot_90)
        );
    }
    xml.push_str("  </tklist>\n");

    // Switches (<swlist>)
    xml.push_str("  <swlist>\n");
    let mut sw_idx = 0usize;
    for cell in &plan.cells {
        let sw_type = match cell.kind {
            SchematicKind::TurnoutLeft => "left",
            SchematicKind::TurnoutRight => "right",
            SchematicKind::ThreeWay => "threeway",
            SchematicKind::DoubleSlip => "dcrossing",
            _ => continue,
        };
        sw_idx += 1;
        let id = if !cell.name.trim().is_empty() {
            cell.name.clone()
        } else {
            format!("sw{sw_idx}")
        };
        let addr = cell.address.unwrap_or(0);
        let prot = protocol_to_rocrail(cell.protocol.as_deref());
        let inv_attr = if cell.inverted { " inv=\"true\"" } else { "" };
        let _ = writeln!(
            xml,
            "    <sw id=\"{}\" type=\"{}\" x=\"{}\" y=\"{}\" z=\"{}\" ori=\"{}\" addr1=\"{}\" prot=\"{}\"{}/>",
            escape_xml(&id),
            sw_type,
            cell.x,
            cell.y,
            cell.z,
            rot90_to_rocrail_ori(cell.rot_90),
            addr,
            prot,
            inv_attr
        );
    }
    xml.push_str("  </swlist>\n");

    // Signals (<sglist>)
    xml.push_str("  <sglist>\n");
    let mut sg_idx = 0usize;
    for cell in &plan.cells {
        if cell.kind != SchematicKind::Signal {
            continue;
        }
        sg_idx += 1;
        let id = if !cell.name.trim().is_empty() {
            cell.name.clone()
        } else {
            format!("sg{sg_idx}")
        };
        let addr = cell.address.unwrap_or(0);
        let prot = protocol_to_rocrail(cell.protocol.as_deref());
        let _ = writeln!(
            xml,
            "    <sg id=\"{}\" type=\"light\" signal=\"main\" aspects=\"2\" x=\"{}\" y=\"{}\" z=\"{}\" ori=\"{}\" addr=\"{}\" prot=\"{}\"/>",
            escape_xml(&id),
            cell.x,
            cell.y,
            cell.z,
            rot90_to_rocrail_ori(cell.rot_90),
            addr,
            prot
        );
    }
    xml.push_str("  </sglist>\n");

    // Feedback sensors (<fblist>)
    xml.push_str("  <fblist>\n");
    let mut fb_idx = 0usize;
    for cell in &plan.cells {
        if cell.kind != SchematicKind::Feedback {
            continue;
        }
        fb_idx += 1;
        let id = if !cell.name.trim().is_empty() {
            cell.name.clone()
        } else {
            format!("fb{fb_idx}")
        };
        let addr = cell.address.unwrap_or(0);
        let _ = writeln!(
            xml,
            "    <fb id=\"{}\" x=\"{}\" y=\"{}\" z=\"{}\" ori=\"{}\" addr=\"{}\"/>",
            escape_xml(&id),
            cell.x,
            cell.y,
            cell.z,
            rot90_to_rocrail_ori(cell.rot_90),
            addr
        );
    }
    xml.push_str("  </fblist>\n");

    xml.push_str("</plan>\n");
    xml
}

fn unescape_xml_basic(s: &str) -> String {
    s.replace("&quot;", "\"")
        .replace("&apos;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&amp;", "&")
}

fn parse_attr(tag: &str, name: &str) -> Option<String> {
    let needle = format!("{name}=\"");
    let bytes = tag.as_bytes();
    let mut offset = 0usize;
    while let Some(rel) = tag[offset..].find(&needle) {
        let pos = offset + rel;
        let prev_ok = pos == 0
            || matches!(
                bytes[pos - 1],
                b' ' | b'\t' | b'\n' | b'\r' | b'<'
            );
        if prev_ok {
            let start = pos + needle.len();
            if let Some(end_rel) = tag[start..].find('"') {
                return Some(unescape_xml_basic(&tag[start..start + end_rel]));
            }
        }
        offset = pos + needle.len();
    }
    None
}

fn collect_tags<'a>(raw: &'a str, tag_name: &str) -> Vec<&'a str> {
    let open = format!("<{tag_name}");
    let mut out = Vec::new();
    let mut pos = 0usize;
    while let Some(rel) = raw[pos..].find(&open) {
        let start = pos + rel;
        let after = raw.as_bytes().get(start + open.len()).copied().unwrap_or(b' ');
        if matches!(after, b' ' | b'\t' | b'\n' | b'\r' | b'>' | b'/') {
            if let Some(end_rel) = raw[start..].find('>') {
                out.push(&raw[start..=start + end_rel]);
                pos = start + end_rel + 1;
                continue;
            }
        }
        pos = start + open.len();
    }
    out
}

/// Clean-room importer for Rocrail `plan.xml` into a RailBench `Layout`.
pub fn import_rocrail_plan_xml(raw: &str, catalogs: &[Catalog]) -> Result<Layout, String> {
    if !is_rocrail_plan_xml(raw) {
        return Err("Not a valid Rocrail plan.xml document (missing <plan>)".into());
    }

    let plan_tag = collect_tags(raw, "plan")
        .into_iter()
        .next()
        .unwrap_or("<plan>");
    let title = parse_attr(plan_tag, "title")
        .filter(|s| !s.trim().is_empty())
        .unwrap_or_else(|| "Imported Rocrail Plan".into());

    let mut layer_map: BTreeMap<i32, SchematicLayer> = BTreeMap::new();
    for ztag in collect_tags(raw, "zlevel") {
        let z = parse_attr(ztag, "z")
            .and_then(|v| v.parse::<i32>().ok())
            .unwrap_or(0);
        let name = parse_attr(ztag, "title")
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| format!("Ebene {}", z + 1));
        layer_map.entry(z).or_insert_with(|| SchematicLayer {
            z,
            id: format!("layer-{}", z + 1),
            name,
        });
    }

    let mut cells: Vec<SchematicCell> = Vec::new();

    // Tracks (<tk>)
    for (idx, tag) in collect_tags(raw, "tk").into_iter().enumerate() {
        let x = parse_attr(tag, "x").and_then(|v| v.parse::<i32>().ok()).unwrap_or(0);
        let y = parse_attr(tag, "y").and_then(|v| v.parse::<i32>().ok()).unwrap_or(0);
        let z = parse_attr(tag, "z").and_then(|v| v.parse::<i32>().ok()).unwrap_or(0);
        let ori = parse_attr(tag, "ori");
        let kind = match parse_attr(tag, "type").as_deref().unwrap_or("straight") {
            "curve" | "ccurve" => SchematicKind::Curve,
            "dcurve" => SchematicKind::DoubleCurve,
            "connector" => SchematicKind::Link,
            "crossing" => SchematicKind::Crossing,
            "buffer" => SchematicKind::Buffer,
            "turntable" => SchematicKind::Turntable,
            "transfertable" | "traverser" => SchematicKind::TransferTable,
            _ => SchematicKind::Straight,
        };
        let id = parse_attr(tag, "id").unwrap_or_else(|| format!("tk{}", idx + 1));
        layer_map.entry(z).or_insert_with(|| SchematicLayer {
            z,
            id: format!("layer-{}", z + 1),
            name: format!("Ebene {}", z + 1),
        });
        cells.push(SchematicCell {
            id: id.clone(),
            name: id,
            kind,
            x,
            y,
            z,
            rot_90: rocrail_ori_to_rot90(ori.as_deref()),
            address: None,
            protocol: None,
            inverted: false,
            has_tunnel: false,
            has_bridge: false,
        });
    }

    // Turntables (<tt>) & Transfer tables (<seltab>)
    for (idx, tag) in collect_tags(raw, "tt").into_iter().enumerate() {
        let x = parse_attr(tag, "x").and_then(|v| v.parse::<i32>().ok()).unwrap_or(0);
        let y = parse_attr(tag, "y").and_then(|v| v.parse::<i32>().ok()).unwrap_or(0);
        let z = parse_attr(tag, "z").and_then(|v| v.parse::<i32>().ok()).unwrap_or(0);
        let id = parse_attr(tag, "id").unwrap_or_else(|| format!("tt{}", idx + 1));
        layer_map.entry(z).or_insert_with(|| SchematicLayer {
            z,
            id: format!("layer-{}", z + 1),
            name: format!("Ebene {}", z + 1),
        });
        cells.push(SchematicCell {
            id: format!("tt-{}", idx + 1),
            name: id,
            kind: SchematicKind::Turntable,
            x,
            y,
            z,
            rot_90: 0,
            address: None,
            protocol: None,
            inverted: false,
            has_tunnel: false,
            has_bridge: false,
        });
    }
    for (idx, tag) in collect_tags(raw, "seltab").into_iter().enumerate() {
        let x = parse_attr(tag, "x").and_then(|v| v.parse::<i32>().ok()).unwrap_or(0);
        let y = parse_attr(tag, "y").and_then(|v| v.parse::<i32>().ok()).unwrap_or(0);
        let z = parse_attr(tag, "z").and_then(|v| v.parse::<i32>().ok()).unwrap_or(0);
        let id = parse_attr(tag, "id").unwrap_or_else(|| format!("st{}", idx + 1));
        layer_map.entry(z).or_insert_with(|| SchematicLayer {
            z,
            id: format!("layer-{}", z + 1),
            name: format!("Ebene {}", z + 1),
        });
        cells.push(SchematicCell {
            id: format!("st-{}", idx + 1),
            name: id,
            kind: SchematicKind::TransferTable,
            x,
            y,
            z,
            rot_90: 0,
            address: None,
            protocol: None,
            inverted: false,
            has_tunnel: false,
            has_bridge: false,
        });
    }

    // Switches (<sw>)
    for (idx, tag) in collect_tags(raw, "sw").into_iter().enumerate() {
        let x = parse_attr(tag, "x").and_then(|v| v.parse::<i32>().ok()).unwrap_or(0);
        let y = parse_attr(tag, "y").and_then(|v| v.parse::<i32>().ok()).unwrap_or(0);
        let z = parse_attr(tag, "z").and_then(|v| v.parse::<i32>().ok()).unwrap_or(0);
        let ori = parse_attr(tag, "ori");
        let kind = match parse_attr(tag, "type").as_deref().unwrap_or("left") {
            "right" => SchematicKind::TurnoutRight,
            "threeway" => SchematicKind::ThreeWay,
            "crossing" => SchematicKind::Crossing,
            "dcrossing" | "ccrossing" => SchematicKind::DoubleSlip,
            _ => SchematicKind::TurnoutLeft,
        };
        let id = parse_attr(tag, "id").unwrap_or_else(|| format!("sw{}", idx + 1));
        let addr = parse_attr(tag, "addr1")
            .and_then(|v| v.parse::<u16>().ok())
            .filter(|a| *a > 0);
        let prot = rocrail_to_protocol(parse_attr(tag, "prot").as_deref());
        let inv = parse_attr(tag, "inv")
            .map(|v| v.eq_ignore_ascii_case("true") || v == "1")
            .unwrap_or(false);
        layer_map.entry(z).or_insert_with(|| SchematicLayer {
            z,
            id: format!("layer-{}", z + 1),
            name: format!("Ebene {}", z + 1),
        });
        cells.push(SchematicCell {
            id: format!("sw-{}", idx + 1),
            name: id,
            kind,
            x,
            y,
            z,
            rot_90: rocrail_ori_to_rot90(ori.as_deref()),
            address: addr,
            protocol: prot,
            inverted: inv,
            has_tunnel: false,
            has_bridge: false,
        });
    }

    // Signals (<sg>)
    for (idx, tag) in collect_tags(raw, "sg").into_iter().enumerate() {
        let x = parse_attr(tag, "x").and_then(|v| v.parse::<i32>().ok()).unwrap_or(0);
        let y = parse_attr(tag, "y").and_then(|v| v.parse::<i32>().ok()).unwrap_or(0);
        let z = parse_attr(tag, "z").and_then(|v| v.parse::<i32>().ok()).unwrap_or(0);
        let ori = parse_attr(tag, "ori");
        let id = parse_attr(tag, "id").unwrap_or_else(|| format!("sg{}", idx + 1));
        let addr = parse_attr(tag, "addr")
            .and_then(|v| v.parse::<u16>().ok())
            .filter(|a| *a > 0);
        let prot = rocrail_to_protocol(parse_attr(tag, "prot").as_deref());
        layer_map.entry(z).or_insert_with(|| SchematicLayer {
            z,
            id: format!("layer-{}", z + 1),
            name: format!("Ebene {}", z + 1),
        });
        cells.push(SchematicCell {
            id: format!("sg-{}", idx + 1),
            name: id,
            kind: SchematicKind::Signal,
            x,
            y,
            z,
            rot_90: rocrail_ori_to_rot90(ori.as_deref()),
            address: addr,
            protocol: prot,
            inverted: false,
            has_tunnel: false,
            has_bridge: false,
        });
    }

    // Feedbacks (<fb>)
    for (idx, tag) in collect_tags(raw, "fb").into_iter().enumerate() {
        let x = parse_attr(tag, "x").and_then(|v| v.parse::<i32>().ok()).unwrap_or(0);
        let y = parse_attr(tag, "y").and_then(|v| v.parse::<i32>().ok()).unwrap_or(0);
        let z = parse_attr(tag, "z").and_then(|v| v.parse::<i32>().ok()).unwrap_or(0);
        let ori = parse_attr(tag, "ori");
        let id = parse_attr(tag, "id").unwrap_or_else(|| format!("fb{}", idx + 1));
        let addr = parse_attr(tag, "addr")
            .and_then(|v| v.parse::<u16>().ok())
            .filter(|a| *a > 0);
        layer_map.entry(z).or_insert_with(|| SchematicLayer {
            z,
            id: format!("layer-{}", z + 1),
            name: format!("Ebene {}", z + 1),
        });
        cells.push(SchematicCell {
            id: format!("fb-{}", idx + 1),
            name: id,
            kind: SchematicKind::Feedback,
            x,
            y,
            z,
            rot_90: rocrail_ori_to_rot90(ori.as_deref()),
            address: addr,
            protocol: None,
            inverted: false,
            has_tunnel: false,
            has_bridge: false,
        });
    }

    if cells.is_empty() {
        return Err("Rocrail plan.xml contains no track, switch, signal or feedback elements".into());
    }

    let plan = SchematicPlan {
        title,
        scale: "H0".into(),
        layers: layer_map.into_values().collect(),
        cells,
    };
    Ok(schematic_to_layout(&plan, catalogs, "H0"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::catalog::builtin_catalogs;
    use railbench_core::io::load_layout_json;

    #[test]
    fn rocrail_plan_xml_roundtrip() {
        let catalogs = builtin_catalogs();
        let sample = r#"<?xml version="1.0" encoding="UTF-8"?>
<plan title="Test Bahnhof" rocrailversion="2.1">
  <zlevel title="Hauptstrecke" z="0"/>
  <tklist>
    <tk id="tk1" type="straight" x="1" y="1" z="0" ori="west"/>
    <tk id="tk2" type="curve" x="2" y="1" z="0" ori="north"/>
    <tk id="tk3" type="buffer" x="3" y="1" z="0" ori="east"/>
  </tklist>
  <swlist>
    <sw id="W12" type="left" x="4" y="1" z="0" ori="west" addr1="12" prot="N"/>
  </swlist>
  <sglist>
    <sg id="S1" type="light" x="1" y="0" z="0" ori="west" addr="20" prot="N"/>
  </sglist>
  <fblist>
    <fb id="RM1" x="1" y="2" z="0" ori="west" addr="1"/>
  </fblist>
</plan>"#;
        assert!(is_rocrail_plan_xml(sample));
        let layout = import_rocrail_plan_xml(sample, &catalogs).expect("import rocrail xml");
        assert_eq!(layout.name, "Test Bahnhof");
        assert_eq!(layout.pieces.len(), 6);
        assert!(layout.pieces.iter().any(|p| p.decoder_address == Some(12)));

        let exported = export_rocrail_plan_xml(&layout, &catalogs);
        assert!(exported.contains("<plan title=\"Test Bahnhof\""));
        assert!(exported.contains("addr1=\"12\""));
        assert!(exported.contains("<tklist>"));
        assert!(exported.contains("<swlist>"));
    }

    #[test]
    fn export_alpenland_demotrack_to_rocrail_xml() {
        let catalogs = builtin_catalogs();
        let raw = std::fs::read_to_string("../../demotracks/alpenland-h0.railbench")
            .expect("read alpenland-h0.railbench");
        let layout = load_layout_json(&raw).expect("parse alpenland-h0.railbench");
        let xml = export_rocrail_plan_xml(&layout, &catalogs);
        assert!(is_rocrail_plan_xml(&xml));
        assert!(xml.contains("<zlevel "));
        assert!(xml.contains("<tk "));
        let _ = std::fs::create_dir_all("/tmp/rc-alpenland-test");
        let _ = std::fs::write("/tmp/rc-alpenland-test/alpenland-plan.xml", &xml);
        let reimported = import_rocrail_plan_xml(&xml, &catalogs).expect("reimport alpenland xml");
        assert!(!reimported.pieces.is_empty());
        println!(
            "Alpenland exported: {} bytes, {} layers, {} pieces reimported",
            xml.len(),
            reimported.layers.as_ref().map(|l| l.len()).unwrap_or(0),
            reimported.pieces.len()
        );
    }

    #[test]
    fn export_all_demotracks_to_rocrail_xml() {
        let catalogs = builtin_catalogs();
        let demos = [
            "alpenland-h0.railbench",
            "mainline-h0.railbench",
            "switching-n.railbench",
            "suitcase-z.railbench",
            "shunting-0.railbench",
            "garden-g.railbench",
        ];
        for name in demos {
            let path = format!("../../demotracks/{name}");
            let raw = std::fs::read_to_string(&path).expect(&path);
            let layout = load_layout_json(&raw).expect(&path);
            let xml = export_rocrail_plan_xml(&layout, &catalogs);
            assert!(is_rocrail_plan_xml(&xml), "{name}: invalid plan.xml");
            let reimp = import_rocrail_plan_xml(&xml, &catalogs).expect(&path);
            assert!(!reimp.pieces.is_empty(), "{name}: empty reimport");
            println!("{name}: {} bytes, {} pieces", xml.len(), reimp.pieces.len());
        }
    }
}
