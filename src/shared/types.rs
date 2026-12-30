//! The crew profile, the recommendation and the state the app keeps, with the input validation.
//! JSON field names match what earlier versions stored, so saved crews still load.
use crate::sources::SourceId;
use serde::{Deserialize, Serialize, Serializer, de::DeserializeOwned};
use serde_json::{Map, Value};

/// Writes whole numbers as `84`, not `84.0`, in stored data, model prompts and messages.
pub mod num {
    use super::*;

    pub fn serialize<S: Serializer>(n: &f64, s: S) -> Result<S::Ok, S::Error> {
        if n.fract() == 0.0 && n.abs() < 9e15 { s.serialize_i64(*n as i64) } else { s.serialize_f64(*n) }
    }

    pub mod option {
        use super::*;

        pub fn serialize<S: Serializer>(n: &Option<f64>, s: S) -> Result<S::Ok, S::Error> {
            match n {
                Some(n) => super::serialize(n, s),
                None => s.serialize_none(),
            }
        }
    }
}

/// A closed set of choices, each with the word used in JSON and in forms.
macro_rules! choices {
    ($name:ident { $($variant:ident = $word:literal),+ $(,)? }) => {
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
        pub enum $name {
            $(#[serde(rename = $word)] $variant,)+
        }

        impl $name {
            pub const ALL: &'static [$name] = &[$($name::$variant),+];

            pub const fn word(self) -> &'static str {
                match self {
                    $($name::$variant => $word,)+
                }
            }
        }
    };
}

choices!(Boat { Single = "1x", Double = "2x", Quad = "4x", Pair = "2-", Four = "4-", CoxedFour = "4+", Eight = "8+" });
choices!(Blade { Comp = "comp", Smoothie = "smoothie", Fat = "fat" });
choices!(Rigger { WingBow = "wing-bow", WingStern = "wing-stern", SideMounted = "side-mounted", Unknown = "unknown" });
choices!(Sex { Men = "men", Women = "women" });
choices!(Age { Junior = "junior", Open = "open", Masters = "masters" });
choices!(WeightClass { Heavy = "heavy", Light = "light" });
choices!(Level { Club = "club", National = "national", International = "international" });
choices!(Technique { Novice = "novice", Developing = "developing", Solid = "solid", Advanced = "advanced" });
choices!(Load { Heavy = "heavy", Ok = "ok", Light = "light" });
choices!(Stroke { Short = "short", Ok = "ok", Long = "long" });
choices!(Conditions { Neutral = "neutral", Headwind = "headwind", Tailwind = "tailwind" });

impl Boat {
    pub fn is_scull(self) -> bool {
        self.word().ends_with('x')
    }
}

/// Accepts "6:45" or "6:45.3"; returns seconds, or None if unreadable or implausible.
pub fn parse_erg(text: &str) -> Option<f64> {
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    let (minutes, rest) = text.trim().split_once(':')?;
    let (whole, fraction) = match rest.split_once('.') {
        Some((whole, fraction)) => (whole, Some(fraction)),
        None => (rest, None),
    };
    if !digits(minutes) || minutes.len() > 2 || !digits(whole) || whole.len() != 2 || whole.as_bytes()[0] > b'5' {
        return None;
    }
    if fraction.is_some_and(|f| !digits(f)) {
        return None;
    }
    let seconds = minutes.parse::<f64>().ok()? * 60.0 + rest.parse::<f64>().ok()?;
    (320.0..=660.0).contains(&seconds).then_some(seconds)
}

/// One time (crew average) or a comma-separated list, one per seat.
pub fn parse_erg_list(text: &str) -> Option<Vec<f64>> {
    let parts: Vec<&str> = text.split(',').map(str::trim).filter(|p| !p.is_empty()).collect();
    if parts.is_empty() || parts.len() > 8 {
        return None;
    }
    parts.into_iter().map(parse_erg).collect()
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Setting {
    Spread,
    Inboard,
    Length,
    Height,
    Pitch,
}

impl Setting {
    pub const ALL: [Setting; 5] = [Setting::Spread, Setting::Inboard, Setting::Length, Setting::Height, Setting::Pitch];

    pub const fn word(self) -> &'static str {
        match self {
            Setting::Spread => "spread",
            Setting::Inboard => "inboard",
            Setting::Length => "length",
            Setting::Height => "height",
            Setting::Pitch => "pitch",
        }
    }

    pub fn from_word(word: &str) -> Option<Setting> {
        Self::ALL.into_iter().find(|s| s.word() == word)
    }

    /// The values the app accepts as a measurement at all.
    pub const fn limits(self) -> (f64, f64) {
        match self {
            Setting::Spread => (70.0, 180.0), // sweep spread, or sculling span
            Setting::Inboard => (70.0, 130.0),
            Setting::Length => (250.0, 400.0),
            Setting::Height => (10.0, 26.0),
            Setting::Pitch => (0.0, 10.0),
        }
    }
}

impl Serialize for Setting {
    fn serialize<S: Serializer>(&self, s: S) -> Result<S::Ok, S::Error> {
        s.serialize_str(self.word())
    }
}

impl<'de> Deserialize<'de> for Setting {
    fn deserialize<D: serde::Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let word = String::deserialize(d)?;
        Setting::from_word(&word).ok_or_else(|| serde::de::Error::custom("unknown setting"))
    }
}

/// Measurements on the boat now.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct Current {
    #[serde(default, skip_serializing_if = "Option::is_none", serialize_with = "num::option::serialize")]
    pub spread: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none", serialize_with = "num::option::serialize")]
    pub inboard: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none", serialize_with = "num::option::serialize")]
    pub length: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none", serialize_with = "num::option::serialize")]
    pub height: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none", serialize_with = "num::option::serialize")]
    pub pitch: Option<f64>,
}

impl Current {
    pub fn get(&self, setting: Setting) -> Option<f64> {
        match setting {
            Setting::Spread => self.spread,
            Setting::Inboard => self.inboard,
            Setting::Length => self.length,
            Setting::Height => self.height,
            Setting::Pitch => self.pitch,
        }
    }

    pub fn set(&mut self, setting: Setting, value: Option<f64>) {
        match setting {
            Setting::Spread => self.spread = value,
            Setting::Inboard => self.inboard = value,
            Setting::Length => self.length = value,
            Setting::Height => self.height = value,
            Setting::Pitch => self.pitch = value,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Profile {
    pub crew_name: String,
    pub boat: Boat,
    pub sex: Sex,
    pub age: Age,
    pub weight_class: WeightClass,
    pub level: Level,
    #[serde(default)]
    pub shell_make: String,
    #[serde(default)]
    pub shell_model: String,
    #[serde(default, skip_serializing_if = "Option::is_none", serialize_with = "num::option::serialize")]
    pub hull_min_kg: Option<f64>,
    #[serde(default, skip_serializing_if = "Option::is_none", serialize_with = "num::option::serialize")]
    pub hull_max_kg: Option<f64>,
    pub rigger_type: Rigger,
    pub blade: Blade,
    #[serde(default)]
    pub current: Current,
    pub erg2k: String,
    #[serde(default, skip_serializing_if = "Option::is_none", serialize_with = "num::option::serialize")]
    pub avg_weight_kg: Option<f64>,
    pub technique: Technique,
    pub load: Load,
    pub stroke: Stroke,
    pub fade: bool,
    pub conditions: Conditions,
    #[serde(default)]
    pub notes: String,
}

/// Collects every problem as "field: message", so the coach sees them all at once.
struct Reader<'a> {
    input: &'a Map<String, Value>,
    problems: Vec<String>,
}

impl Reader<'_> {
    fn choice<T: DeserializeOwned + Copy>(&mut self, key: &str, all: &[T], word: fn(T) -> &'static str) -> Option<T> {
        let found = self.input.get(key).and_then(|v| T::deserialize(v).ok());
        if found.is_none() {
            let words: Vec<&str> = all.iter().map(|c| word(*c)).collect();
            self.problems.push(format!("{key}: Choose one of {}", words.join(", ")));
        }
        found
    }

    fn text(&mut self, key: &str, min: usize, max: usize, required: bool, trim: bool) -> Option<String> {
        let value = match self.input.get(key) {
            None if !required => return Some(String::new()),
            Some(Value::String(s)) => s,
            _ => {
                self.problems.push(format!("{key}: Enter some text"));
                return None;
            }
        };
        let value = if trim { value.trim() } else { value };
        // Counted as the browser counts a field's maxlength.
        let length = value.encode_utf16().count();
        if length < min || length > max {
            self.problems.push(format!("{key}: Enter {min} to {max} characters"));
            return None;
        }
        Some(value.to_string())
    }

    fn measure(&mut self, value: Option<&Value>, path: &str, (min, max): (f64, f64)) -> Option<f64> {
        let value = value?;
        match value.as_f64() {
            Some(n) if n >= min && n <= max => Some(n),
            _ => {
                self.problems.push(format!("{path}: Enter a number from {min} to {max}"));
                None
            }
        }
    }
}

/// Validates anything a client, the model or storage hands over. Unknown keys are dropped.
pub fn parse_profile(value: &Value) -> Result<Profile, String> {
    let empty = Map::new();
    let Some(input) = value.as_object() else { return Err("Send the crew form".into()) };
    let mut r = Reader { input, problems: Vec::new() };

    let crew_name = r.text("crewName", 1, 60, true, true);
    let boat = r.choice("boat", Boat::ALL, Boat::word);
    let sex = r.choice("sex", Sex::ALL, Sex::word);
    let age = r.choice("age", Age::ALL, Age::word);
    let weight_class = r.choice("weightClass", WeightClass::ALL, WeightClass::word);
    let level = r.choice("level", Level::ALL, Level::word);
    let shell_make = r.text("shellMake", 0, 60, false, true);
    let shell_model = r.text("shellModel", 0, 60, false, true);
    let hull_min_kg = r.measure(input.get("hullMinKg"), "hullMinKg", (40.0, 130.0));
    let hull_max_kg = r.measure(input.get("hullMaxKg"), "hullMaxKg", (40.0, 130.0));
    let rigger_type = r.choice("riggerType", Rigger::ALL, Rigger::word);
    let blade = r.choice("blade", Blade::ALL, Blade::word);

    let mut current = Current::default();
    let measured = match input.get("current") {
        None => &empty,
        Some(Value::Object(map)) => map,
        Some(_) => {
            r.problems.push("current: Send the current measurements".into());
            &empty
        }
    };
    for setting in Setting::ALL {
        let path = format!("current.{}", setting.word());
        current.set(setting, r.measure(measured.get(setting.word()), &path, setting.limits()));
    }

    let erg2k = match input.get("erg2k").and_then(Value::as_str) {
        Some(s) if s.encode_utf16().count() <= 120 && parse_erg_list(s).is_some() => Some(s.to_string()),
        _ => {
            r.problems.push("erg2k: Enter 2k times as m:ss (one crew average, or up to 8 separated by commas)".into());
            None
        }
    };
    let avg_weight_kg = r.measure(input.get("avgWeightKg"), "avgWeightKg", (35.0, 130.0));
    let technique = r.choice("technique", Technique::ALL, Technique::word);
    let load = r.choice("load", Load::ALL, Load::word);
    let stroke = r.choice("stroke", Stroke::ALL, Stroke::word);
    let fade = input.get("fade").and_then(Value::as_bool);
    if fade.is_none() {
        r.problems.push("fade: Choose yes or no".into());
    }
    let conditions = r.choice("conditions", Conditions::ALL, Conditions::word);
    let notes = r.text("notes", 0, 500, false, false);

    let problems = r.problems.join("; ");
    (|| {
        if !problems.is_empty() {
            return None;
        }
        Some(Profile {
            crew_name: crew_name?,
            boat: boat?,
            sex: sex?,
            age: age?,
            weight_class: weight_class?,
            level: level?,
            shell_make: shell_make?,
            shell_model: shell_model?,
            hull_min_kg,
            hull_max_kg,
            rigger_type: rigger_type?,
            blade: blade?,
            current,
            erg2k: erg2k?,
            avg_weight_kg,
            technique: technique?,
            load: load?,
            stroke: stroke?,
            fade: fade?,
            conditions: conditions?,
            notes: notes?,
        })
    })()
    .ok_or(problems)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Basis {
    #[serde(rename = "published")]
    Published,
    /// A source says which way to move; the size of the step is this app's choice.
    #[serde(rename = "published direction")]
    PublishedDirection,
    #[serde(rename = "app assumption")]
    AppAssumption,
}

impl Basis {
    pub const fn word(self) -> &'static str {
        match self {
            Basis::Published => "published",
            Basis::PublishedDirection => "published direction",
            Basis::AppAssumption => "app assumption",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Adjustment {
    pub reason: String,
    pub effect: String,
    pub basis: Basis,
    /// Absent on recommendations saved before sources were recorded.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub sources: Option<Vec<SourceId>>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Targets {
    #[serde(serialize_with = "num::serialize")]
    pub spread: f64,
    #[serde(serialize_with = "num::serialize")]
    pub inboard: f64,
    #[serde(serialize_with = "num::serialize")]
    pub length: f64,
    #[serde(serialize_with = "num::serialize")]
    pub height: f64,
    pub pitch: String,
}

impl Targets {
    /// The number to put in a form field for a setting. Pitch is kept as "4°", so the sign is dropped.
    pub fn field(&self, setting: Setting) -> String {
        match setting {
            Setting::Spread => self.spread.to_string(),
            Setting::Inboard => self.inboard.to_string(),
            Setting::Length => self.length.to_string(),
            Setting::Height => self.height.to_string(),
            Setting::Pitch => self.pitch.trim_end_matches('°').to_string(),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Change {
    pub setting: Setting,
    #[serde(serialize_with = "num::serialize")]
    pub current: f64,
    #[serde(serialize_with = "num::serialize")]
    pub target: f64,
    #[serde(serialize_with = "num::serialize")]
    pub delta: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Recommendation {
    pub targets: Targets,
    #[serde(serialize_with = "num::serialize")]
    pub outboard: f64,
    /// outboard / inboard
    #[serde(serialize_with = "num::serialize")]
    pub gearing: f64,
    pub changes: Vec<Change>,
    #[serde(serialize_with = "num::option::serialize")]
    pub load_change_pct: Option<f64>,
    #[serde(serialize_with = "num::serialize")]
    pub crew_watts: f64,
    #[serde(serialize_with = "num::serialize")]
    pub reference_watts: f64,
    pub adjustments: Vec<Adjustment>,
    pub warnings: Vec<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Role {
    User,
    Assistant,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ChatMessage {
    pub id: String,
    pub role: Role,
    pub text: String,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryItem {
    pub id: String,
    pub at: String,
    pub crew_name: String,
    pub boat: Boat,
    #[serde(serialize_with = "num::serialize")]
    pub spread: f64,
    #[serde(serialize_with = "num::serialize")]
    pub inboard: f64,
    #[serde(serialize_with = "num::serialize")]
    pub length: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum Status {
    #[default]
    Idle,
    Running,
    Error,
}

#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct AgentState {
    pub profile: Option<Profile>,
    pub recommendation: Option<Recommendation>,
    pub explanation: Option<String>,
    pub status: Status,
    pub step: String,
    pub run_id: Option<String>,
    pub messages: Vec<ChatMessage>,
    pub history: Vec<HistoryItem>,
}
