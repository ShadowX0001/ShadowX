//! Importer for PojavLauncher/Mojo-compatible custom control JSON.
//!
//! Pojav stores controls in `mControlDataList` with normalized or pixel-based
//! positions. This importer converts the standard Minecraft controls into the
//! launcher's normalized touch preset model. Unknown/custom controls are
//! reported instead of silently being assigned the wrong action.
use super::layout::{Control, Mode, Placement, Settings};
use serde_json::Value;

#[derive(Clone, Debug, PartialEq)]
pub struct ImportReport {
    pub settings: Settings,
    pub imported_controls: usize,
    pub skipped_controls: usize,
    pub warnings: Vec<String>,
}

fn number(value: &Value) -> Option<f32> {
    value.as_f64().map(|n| n as f32).filter(|n| n.is_finite())
}

fn normalized(value: &Value, extent: f32) -> Option<f32> {
    let n = number(value)?;
    if n < 0.0 {
        return None;
    }
    Some(
        if n > 1.0 && extent > 0.0 {
            n / extent
        } else {
            n
        }
        .clamp(0.0, 1.0),
    )
}

fn control_for_name(name: &str) -> Option<Control> {
    let key: String = name
        .to_ascii_lowercase()
        .chars()
        .filter(|c| !matches!(c, ' ' | '-' | '_'))
        .collect();
    let key = key.strip_prefix("button").unwrap_or(&key);
    match key {
        "move" | "joystick" | "movement" | "leftjoystick" => Some(Control::Move),
        "jump" | "flyup" => Some(Control::Jump),
        "sneak" | "crouch" | "flydown" => Some(Control::Sneak),
        "attack" | "mine" | "leftclick" => Some(Control::Attack),
        "use" | "place" | "rightclick" => Some(Control::Use),
        "sprint" | "run" => Some(Control::Sprint),
        "inventory" | "inv" => Some(Control::Inventory),
        "chat" => Some(Control::Chat),
        "pause" | "menu" => Some(Control::Pause),
        "perspective" | "camera" | "f5" => Some(Control::Perspective),
        "offhand" | "swap" => Some(Control::Offhand),
        "debug" | "f3" => Some(Control::Debug),
        _ => None,
    }
}

/// Convert a Pojav control JSON document into ShadowX touch settings.
///
/// `viewport` is the source layout's width and height in pixels. Pass the
/// dimensions used when the layout was authored; normalized positions work
/// regardless of viewport. The source file is never modified.
pub fn import_pojav_json(input: &str, viewport: [u32; 2]) -> Result<ImportReport, String> {
    let root: Value =
        serde_json::from_str(input).map_err(|e| format!("Invalid control-layout JSON: {e}"))?;
    let list = root
        .get("mControlDataList")
        .and_then(Value::as_array)
        .ok_or_else(|| "Missing Pojav mControlDataList array".to_owned())?;
    let mut settings = Settings::default();
    let mut imported_controls = 0;
    let mut skipped_controls = 0;
    let mut warnings = Vec::new();
    let width = viewport[0].max(1) as f32;
    let height = viewport[1].max(1) as f32;

    for (index, item) in list.iter().enumerate() {
        let name = item.get("name").and_then(Value::as_str).unwrap_or("");
        let Some(control) = control_for_name(name) else {
            skipped_controls += 1;
            warnings.push(format!(
                "Control #{index} ('{name}') is custom or unsupported and was skipped."
            ));
            continue;
        };
        let x = item.get("dynamicX").and_then(|v| normalized(v, width));
        let y = item.get("dynamicY").and_then(|v| normalized(v, height));
        let (Some(x), Some(y)) = (x, y) else {
            skipped_controls += 1;
            warnings.push(format!(
                "Control '{name}' has a non-numeric/dynamic position and was skipped."
            ));
            continue;
        };
        let w = item.get("width").and_then(number).unwrap_or(64.0);
        let h = item.get("height").and_then(number).unwrap_or(w);
        let max_dimension = w.max(h).max(1.0);
        let size = (max_dimension / height).clamp(0.035, 0.60);
        let opacity = item
            .get("opacity")
            .and_then(number)
            .unwrap_or(0.65)
            .clamp(0.0, 1.0);
        let mut placement = Placement::new(x, y, size);
        placement.opacity = opacity;
        placement.width_ratio = (w / max_dimension).clamp(0.1, 4.0);
        placement.height_ratio = (h / max_dimension).clamp(0.1, 4.0);
        placement.toggleable = item
            .get("isToggle")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        placement.swipeable = item
            .get("isSwipeable")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        placement.passthrough = item
            .get("passThruEnabled")
            .and_then(Value::as_bool)
            .unwrap_or(false);
        for mode in Mode::ALL {
            settings.layouts[mode.index()][control as usize] = placement;
        }
        imported_controls += 1;
    }
    if imported_controls == 0 {
        return Err("No supported standard controls were found in this Pojav layout.".into());
    }
    settings.sanitize();
    Ok(ImportReport {
        settings,
        imported_controls,
        skipped_controls,
        warnings,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn imports_standard_controls_and_normalizes_pixel_positions() {
        let json = r#"{
            "version": 3,
            "mControlDataList": [
                {"name":"button_jump","dynamicX":900,"dynamicY":700,"width":100,"height":100,"opacity":0.8,"isToggle":true},
                {"name":"ATTACK","dynamicX":1200,"dynamicY":500,"width":80,"height":80},
                {"name":"CUSTOM_BUTTON","dynamicX":600,"dynamicY":600,"width":60,"height":60}
            ]
        }"#;
        let report = import_pojav_json(json, [1600, 900]).unwrap();
        assert_eq!(report.imported_controls, 2);
        assert_eq!(report.skipped_controls, 1);
        let jump = report.settings.layouts[Mode::Crosshair.index()][Control::Jump as usize];
        assert!((jump.center[0] - 0.5625).abs() < 0.001);
        assert!((jump.center[1] - 0.7777).abs() < 0.002);
        assert!(jump.toggleable);
    }

    #[test]
    fn rejects_missing_control_list_and_invalid_json() {
        assert!(import_pojav_json("{", [1920, 1080]).is_err());
        assert!(import_pojav_json("{}", [1920, 1080]).is_err());
    }

    #[test]
    fn reports_dynamic_expression_positions_instead_of_corrupting_layout() {
        let json = r#"{"mControlDataList":[{"name":"JUMP","dynamicX":"${screen_width} - 100","dynamicY":300,"width":80}]}"#;
        let report = import_pojav_json(json, [1920, 1080]).unwrap_err();
        assert!(report.contains("No supported standard controls"));
    }
}
