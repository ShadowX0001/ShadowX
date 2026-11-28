//! Importer for PojavLauncher/Mojo custom-control JSON layouts.
use super::custom::CustomButton;
use super::layout::{Control, ControlStyle, Mode, Placement, Settings};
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

/// Small arithmetic evaluator for Pojav's documented dynamicX/dynamicY expressions.
/// Only arithmetic and known layout variables are accepted; no code is evaluated.
struct Expression<'a> {
    input: &'a [u8],
    at: usize,
}

impl<'a> Expression<'a> {
    fn new(input: &'a str) -> Self {
        Self {
            input: input.as_bytes(),
            at: 0,
        }
    }

    fn spaces(&mut self) {
        while self.at < self.input.len() && self.input[self.at].is_ascii_whitespace() {
            self.at += 1;
        }
    }

    fn expression(&mut self) -> Option<f32> {
        let mut value = self.term()?;
        loop {
            self.spaces();
            match self.input.get(self.at).copied() {
                Some(b'+') => {
                    self.at += 1;
                    value += self.term()?;
                }
                Some(b'-') => {
                    self.at += 1;
                    value -= self.term()?;
                }
                _ => return Some(value),
            }
        }
    }

    fn term(&mut self) -> Option<f32> {
        let mut value = self.factor()?;
        loop {
            self.spaces();
            match self.input.get(self.at).copied() {
                Some(b'*') => {
                    self.at += 1;
                    value *= self.factor()?;
                }
                Some(b'/') => {
                    self.at += 1;
                    let divisor = self.factor()?;
                    if divisor.abs() < f32::EPSILON {
                        return None;
                    }
                    value /= divisor;
                }
                _ => return Some(value),
            }
        }
    }

    fn factor(&mut self) -> Option<f32> {
        self.spaces();
        if self.input.get(self.at) == Some(&b'+') {
            self.at += 1;
            return self.factor();
        }
        if self.input.get(self.at) == Some(&b'-') {
            self.at += 1;
            return Some(-self.factor()?);
        }
        if self.input.get(self.at) == Some(&b'(') {
            self.at += 1;
            let value = self.expression()?;
            self.spaces();
            if self.input.get(self.at) != Some(&b')') {
                return None;
            }
            self.at += 1;
            return Some(value);
        }
        let start = self.at;
        while self.at < self.input.len()
            && (self.input[self.at].is_ascii_digit() || self.input[self.at] == b'.')
        {
            self.at += 1;
        }
        if start == self.at {
            return None;
        }
        std::str::from_utf8(&self.input[start..self.at]).ok()?.parse().ok()
    }
}

fn eval_position(value: &Value, vars: &[(&str, f32)]) -> Option<f32> {
    if let Some(n) = number(value) {
        return Some(n);
    }
    let raw = value.as_str()?;
    let mut expanded = raw.to_owned();
    for (name, value) in vars {
        let token = "$".to_owned() + "{" + name + "}";
        expanded = expanded.replace(&token, &value.to_string());
    }
    if expanded.contains("{") || expanded.contains("}") {
        return None;
    }
    let mut parser = Expression::new(&expanded);
    let result = parser.expression()?;
    parser.spaces();
    (parser.at == parser.input.len() && result.is_finite()).then_some(result)
}

fn control_for_item(item: &Value) -> Option<Control> {
    let code = item
        .get("keycodes")
        .and_then(Value::as_array)
        .and_then(|codes| {
            codes
                .iter()
                .find_map(|value| value.as_i64().filter(|code| *code != 0))
        })
        .unwrap_or(0);
    match code {
        292 => return Some(Control::Debug),       // GLFW F3
        294 => return Some(Control::Perspective), // GLFW F5
        84 => return Some(Control::Chat),         // GLFW T
        69 => return Some(Control::Inventory),    // GLFW E
        340 | 344 => return Some(Control::Sneak),  // GLFW Shift
        32 => return Some(Control::Jump),         // GLFW Space
        -3 => return Some(Control::Attack),        // Pojav primary mouse
        -4 => return Some(Control::Use),           // Pojav secondary mouse
        _ => {}
    }

    let name = item.get("name").and_then(Value::as_str).unwrap_or("");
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
        "attack" | "mine" | "leftclick" | "pri" => Some(Control::Attack),
        "use" | "place" | "rightclick" | "sec" => Some(Control::Use),
        "sprint" | "run" => Some(Control::Sprint),
        "inventory" | "inv" => Some(Control::Inventory),
        "chat" => Some(Control::Chat),
        "pause" | "menu" => Some(Control::Pause),
        "perspective" | "camera" | "f5" | "3rd" => Some(Control::Perspective),
        "offhand" | "swap" => Some(Control::Offhand),
        "debug" | "f3" => Some(Control::Debug),
        _ => None,
    }
}

fn custom_key_token(code: i64) -> Option<&'static str> {
    match code {
        87 => Some("key.keyboard.w"),
        65 => Some("key.keyboard.a"),
        83 => Some("key.keyboard.s"),
        68 => Some("key.keyboard.d"),
        81 => Some("key.keyboard.q"),
        82 => Some("key.keyboard.r"),
        70 => Some("key.keyboard.f"),
        71 => Some("key.keyboard.g"),
        67 => Some("key.keyboard.c"),
        88 => Some("key.keyboard.x"),
        90 => Some("key.keyboard.z"),
        _ => None,
    }
}

/// Convert standard Pojav/Mojo controls into ShadowX normalized placements.
/// `viewport` is the source layout's screen width and height in pixels.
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
    let margin = 2.0_f32;

    for (index, item) in list.iter().enumerate() {
        let name = item.get("name").and_then(Value::as_str).unwrap_or("");
        let code = item
            .get("keycodes")
            .and_then(Value::as_array)
            .and_then(|codes| {
                codes
                    .iter()
                    .find_map(|value| value.as_i64().filter(|code| *code != 0))
            })
            .unwrap_or(0);
        let control = control_for_item(item);
        if control.is_none() && custom_key_token(code).is_none() {
            skipped_controls += 1;
            warnings.push(format!(
                "Control #{index} ('{name}') is a custom/system key and was skipped."
            ));
            continue;
        }
        let w = item.get("width").and_then(number).unwrap_or(64.0).max(1.0);
        let h = item.get("height").and_then(number).unwrap_or(w).max(1.0);
        let vars = [
            ("screen_width", width),
            ("screen_height", height),
            ("width", w),
            ("height", h),
            ("left", 0.0),
            ("top", 0.0),
            ("right", width - w),
            ("bottom", height - h),
            ("margin", margin),
        ];
        let x = item.get("dynamicX").and_then(|v| eval_position(v, &vars));
        let y = item.get("dynamicY").and_then(|v| eval_position(v, &vars));
        let (Some(x), Some(y)) = (x, y) else {
            skipped_controls += 1;
            warnings.push(format!(
                "Control '{name}' has an unsupported position expression and was skipped."
            ));
            continue;
        };
        // Pojav expressions position the top-left corner; ShadowX stores the center.
        let center_x = ((x + w / 2.0) / width).clamp(0.0, 1.0);
        let center_y = ((y + h / 2.0) / height).clamp(0.0, 1.0);
        // Placement size is a fraction of surface height; ratios preserve non-square buttons.
        let max_dimension = w.max(h);
        let size = (max_dimension / height).clamp(0.035, 0.60);
        let opacity = item
            .get("opacity")
            .and_then(number)
            .unwrap_or(0.65)
            .clamp(0.0, 1.0);
        let mut placement = Placement::new(center_x, center_y, size);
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
        if let Some(control) = control {
            for mode in Mode::ALL {
                settings.layouts[mode.index()][control as usize] = placement;
            }
        } else if let Some(token) = custom_key_token(code) {
            let mut button = CustomButton::new(token.to_owned(), settings.custom_buttons.len());
            button.custom_label = name.to_owned();
            button.layouts = [placement; 3];
            settings.custom_buttons.push(button);
            settings.control_style = ControlStyle::GoyControl;
        }
        imported_controls += 1;
    }

    if let Some(drawers) = root.get("mDrawerDataList").and_then(Value::as_array) {
        if !drawers.is_empty() {
            skipped_controls += drawers.len();
            warnings.push(format!(
                "{} control drawer(s) were not imported; ShadowX has no matching drawer model yet.",
                drawers.len()
            ));
        }
    }
    if let Some(joysticks) = root.get("mJoystickDataList").and_then(Value::as_array) {
        if !joysticks.is_empty() {
            warnings.push(format!(
                "{} custom joystick(s) were not imported; the built-in ShadowX movement control remains available.",
                joysticks.len()
            ));
        }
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
    fn imports_pojav_default_layout_names_and_expressions() {
        let json = r#"{
            "version": 4,
            "scaledAt": 100,
            "mControlDataList": [
                {"name":"Debug","keycodes":[292,0,0,0],"dynamicX":"${margin}","dynamicY":"${margin}","width":80,"height":30,"opacity":0.8},
                {"name":"Inv","keycodes":[69,0,0,0],"dynamicX":"${right} - ${margin}","dynamicY":"${bottom} - ${margin}","width":50,"height":50},
                {"name":"▲","keycodes":[87,0,0,0],"dynamicX":"${margin}","dynamicY":"${bottom} - ${height}","width":50,"height":50},
                {"name":"Keyboard","keycodes":[-1,0,0,0],"dynamicX":"${margin}","dynamicY":"${margin}","width":80,"height":30}
            ],
            "mDrawerDataList": []
        }"#;
        let report = import_pojav_json(json, [1600, 900]).unwrap();
        assert_eq!(report.imported_controls, 3);
        assert_eq!(report.skipped_controls, 1);
        assert_eq!(report.settings.control_style, ControlStyle::GoyControl);
        assert_eq!(report.settings.custom_buttons.len(), 1);
        assert_eq!(report.settings.custom_buttons[0].key, "key.keyboard.w");
        let debug = report.settings.layouts[Mode::Crosshair.index()][Control::Debug as usize];
        assert!((debug.center[0] - 0.02625).abs() < 0.001);
        assert!((debug.center[1] - 0.01889).abs() < 0.001);
        let inventory =
            report.settings.layouts[Mode::Tap.index()][Control::Inventory as usize];
        assert!(inventory.toggleable == false);
        assert!((inventory.center[0] - 0.983125).abs() < 0.001);
    }

    #[test]
    fn expression_parser_obeys_precedence_and_rejects_unknown_variables() {
        let vars = [("width", 50.0), ("screen_width", 1280.0)];
        let parsed = eval_position(&Value::String("2 + ${width} * 3".into()), &vars);
        assert_eq!(parsed, Some(152.0));
        assert!(eval_position(
            &Value::String("${unknown} + 2".into()),
            &vars
        ).is_none());
    }

    #[test]
    fn rejects_missing_control_list_and_invalid_json() {
        assert!(import_pojav_json("{", [1920, 1080]).is_err());
        assert!(import_pojav_json("{}", [1920, 1080]).is_err());
    }
}
