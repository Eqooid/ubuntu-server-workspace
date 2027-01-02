//! One GET_TREE reply describes workspaces and tiled and floating views atomically.
use serde_json::Value;
use std::collections::HashSet;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Target {
    Applications,
    Space(u64),
    Window(u64),
}

#[derive(Debug, PartialEq, Eq)]
pub struct Window {
    pub id: u64,
    pub app: String,
    pub title: String,
    pub focused: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub struct Space {
    pub id: u64,
    pub name: String,
    number: Option<u32>,
    pub windows: Vec<Window>,
}

#[derive(Default, Debug, PartialEq, Eq)]
pub struct Model {
    pub spaces: Vec<Space>,
    pub active: Option<u64>,
}

fn label(value: &Value, limit: usize) -> Option<String> {
    if value.is_null() {
        return Some(String::new());
    }
    let mut chars = value.as_str()?.chars().map(|ch| match ch {
        '\u{061c}'
        | '\u{200b}'..='\u{200f}'
        | '\u{2028}'..='\u{202e}'
        | '\u{2060}'..='\u{206f}'
        | '\u{feff}' => ' ',
        c if c.is_control() => ' ',
        c => c,
    });
    let mut result = chars.by_ref().take(limit).collect::<String>();
    if chars.next().is_some() {
        result.push_str("...")
    }
    Some(result.trim().into())
}

pub fn id(node: &Value) -> Option<u64> {
    node["id"]
        .as_u64()
        .filter(|n| (1..=i32::MAX as u64).contains(n))
}

impl Model {
    pub fn parse(root: &Value) -> Option<Self> {
        if root["type"] != "root" {
            return None;
        }
        let mut model = Self::default();
        let mut ids = HashSet::new();
        for output in root["nodes"].as_array()? {
            if output["type"] != "output" {
                return None;
            }
            if output["name"] == "__i3" {
                continue;
            }
            for ws in output["nodes"].as_array()? {
                if ws["type"] != "workspace" || model.spaces.len() >= 256 {
                    return None;
                }
                let key = id(ws)?;
                if !ids.insert(key) {
                    return None;
                }
                let name = label(&ws["name"], 48)?;
                if name.is_empty() {
                    return None;
                }
                // Only canonical decimal names can be addressed by number.
                let number = ws["num"]
                    .as_u64()
                    .and_then(|n| i32::try_from(n).ok())
                    .filter(|n| ws["name"].as_str() == Some(n.to_string().as_str()))
                    .map(|n| n as u32);
                let mut space = Space {
                    id: key,
                    name,
                    number,
                    windows: vec![],
                };
                let mut focused = ws["focused"].as_bool()?;
                space.collect(ws, &mut ids, &mut focused, 0)?;
                if focused && model.active.replace(key).is_some() {
                    return None;
                }
                model.spaces.push(space);
            }
        }
        Some(model)
    }

    pub fn windows(&self) -> &[Window] {
        self.spaces
            .iter()
            .find(|w| Some(w.id) == self.active)
            .map_or(&[], |w| w.windows.as_slice())
    }

    pub fn targets(&self) -> impl Iterator<Item = Target> + '_ {
        std::iter::once(Target::Applications)
            .chain(self.spaces.iter().map(|s| Target::Space(s.id)))
            .chain(self.windows().iter().map(|w| Target::Window(w.id)))
    }

    pub fn command(&self, target: Target) -> Option<String> {
        let window = match target {
            Target::Applications => return None,
            Target::Window(key) => self.windows().iter().find(|w| w.id == key)?,
            Target::Space(key) => {
                let ws = self.spaces.iter().find(|w| w.id == key)?;
                if let Some(num) = ws.number {
                    return Some(format!("workspace number {num}"));
                }
                ws.windows.first()?
            }
        };
        Some(format!("[con_id={}] focus", window.id))
    }
}

impl Space {
    fn collect(
        &mut self,
        parent: &Value,
        ids: &mut HashSet<u64>,
        focused: &mut bool,
        depth: usize,
    ) -> Option<()> {
        if depth > 32 {
            return None;
        }
        for field in ["nodes", "floating_nodes"] {
            for node in parent[field].as_array()? {
                let key = id(node)?;
                if ids.len() >= 4096
                    || !ids.insert(key)
                    || !matches!(node["type"].as_str()?, "con" | "floating_con")
                {
                    return None;
                }
                let current = node["focused"].as_bool()?;
                if current && std::mem::replace(focused, true) {
                    return None;
                }
                if !node["nodes"].as_array()?.is_empty()
                    || !node["floating_nodes"].as_array()?.is_empty()
                {
                    self.collect(node, ids, focused, depth + 1)?;
                    continue;
                }
                // Ignore empty split containers. A Wayland view has an app_id
                // field even when the client has not supplied an identifier.
                if node.get("app_id").is_none() && node["window"].is_null() {
                    continue;
                }
                let app = label(&node["app_id"], 64)?;
                let app = match app.as_str() {
                    "org.eqooid.WorkspaceHome" => "Workspace Home".into(),
                    "foot" => "Foot".into(),
                    "" => "Unknown app".into(),
                    _ => app,
                };
                self.windows.push(Window {
                    id: key,
                    app,
                    title: label(&node["name"], 256)?,
                    focused: current,
                });
            }
        }
        Some(())
    }
}
