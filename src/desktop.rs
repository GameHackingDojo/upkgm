use crate::pkg_info::common::FileVersion;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct DesktopEntry {
  /// Desktop Entry Specification version (usually "1.0", "1.1", "1.2", "1.3", "1.4", "1.5")
  pub version: Option<FileVersion>,

  /// Type of desktop entry (Application, Link, Directory)
  pub entry_type: DesktopType,

  /// Name of the application (required)
  pub name: String,

  /// Generic name (e.g., "Web Browser" for Firefox)
  pub generic_name: Option<String>,

  /// Comment/tooltip description
  pub comment: Option<String>,

  /// Icon to display (name or full path)
  pub icon: Option<String>,

  /// Executable command with arguments
  pub exec: Option<String>,

  /// Terminal application?
  pub terminal: bool,

  /// Path to working directory
  pub path: Option<String>,

  /// URL for Link type entries
  pub url: Option<String>,

  /// MIME types supported
  pub mime_types: Vec<String>,

  /// Categories for menu placement
  pub categories: Vec<Category>,

  /// Keywords for searching
  pub keywords: Vec<String>,

  /// Startup notification support
  pub startup_notify: bool,

  /// Startup WM class
  pub startup_wm_class: Option<String>,

  /// Whether to show in menus
  pub no_display: bool,

  /// Hidden from menus
  pub hidden: bool,

  /// Only show in specific desktop environments
  pub only_show_in: Vec<DesktopEnvironment>,

  /// Not show in specific desktop environments
  pub not_show_in: Vec<DesktopEnvironment>,

  /// DBus activation support
  pub dbus_activation: Option<String>,

  /// Actions for the application (e.g., "New Window")
  pub actions: Vec<DesktopAction>,

  /// Additional fields for Desktop Actions
  pub desktop_actions: HashMap<String, DesktopAction>,

  /// Implements specific interfaces
  pub implements: Vec<String>,

  /// Try exec (check if executable exists before showing)
  pub try_exec: Option<String>,

  /// Prefers non-default GPU
  pub prefers_non_default_gpu: bool,

  /// Single main window
  pub single_main_window: bool,

  /// Additional keys not covered (for extensions)
  pub extra_keys: HashMap<String, String>,

  /// Localized versions of fields
  pub localized: HashMap<String, LocalizedString>,
}

// #[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
// pub enum DesktopVersion {
//   V1_0,
//   V1_1,
//   V1_2,
//   V1_3,
//   V1_4,
//   V1_5,
//   V1_6,
//   V1_7,
//   V1_8,
//   V1_9,
// }

// impl Default for DesktopVersion {
//   fn default() -> Self { DesktopVersion::V1_5 }
// }

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub enum DesktopType {
  Application,
  Link,
  Directory,
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub enum Category {
  // Main Categories
  AudioVideo,
  Audio,
  Video,
  Development,
  Education,
  Game,
  Graphics,
  Network,
  Office,
  Settings,
  System,
  Utility,

  // Additional Categories
  Building,
  Debugger,
  IDE,
  GUIDesigner,
  Profiling,
  RevisionControl,
  Translation,
  Calendar,
  ContactManagement,
  Database,
  Dictionary,
  Chart,
  Email,
  Finance,
  FlowChart,
  PDA,
  ProjectManagement,
  Presentation,
  Spreadsheet,
  WordProcessor,
  XDGDesktopEntry,
  XDGEmail,
  XDGCalendar,
  XDGContactManager,
  XDGDatabase,
  XDGChart,
  XDGSpreadsheet,
  XDGWordProcessor,
  XDGGraphics,
  XDGVectorGraphics,
  XDGRasterGraphics,
  XDG3DGraphics,
  XDGBuilding,
  XDGDebugger,
  XDGIDE,
  XDGGUIDesigner,
  XDGProfiling,
  XDGRevisionControl,
  XDGTranslation,
  XDGContactManagement,
  XDGDictionary,
  XDGFinance,
  XDGFlowChart,
  XGDPDA,
  XDGProjectManagement,
  XDGPresentation,
  Archiving,
  Compression,
  Electronics,
  Emulator,
  Engineering,
  FileManager,
  FileTransfer,
  HamRadio,
  HardwareSettings,
  Monitor,
  NetworkFileTransfer,
  PackageManager,
  RemoteAccess,
  Security,
  TerminalEmulator,
  TextEditor,
  WebBrowser,
  WebDevelopment,
  Calculator,
  Clock,
  TextTools,
  DesktopSettings,
  DocumentViewer,
  Editor,
  FileTools,
  FileSystem,
  Filesystem,
  FontViewer,
  Help,
  InstantMessaging,
  IRCClient,
  LogViewer,
  News,
  P2P,
  Printing,
  Screensaver,
  TrayIcon,

  // Desktop Environments
  GNOME,
  GTK,
  KDE,
  LXDE,
  LXQt,
  MATE,
  Pantheon,
  Unity,
  XFCE,

  Custom(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub enum DesktopEnvironment {
  GNOME,
  GNOMEClassic,
  KDE,
  LXDE,
  LXQt,
  MATE,
  Pantheon,
  Unity,
  XFCE,
  Cinnamon,
  Budgie,
  Deepin,
  Enlightenment,
  Sugar,
  Custom(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct DesktopAction {
  pub name: String,
  pub exec: String,
  pub icon: Option<String>,
  pub enabled: bool,
}

impl std::fmt::Display for DesktopAction {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { write!(f, "{}", self) }
}

impl std::str::FromStr for DesktopAction {
  type Err = String;

  fn from_str(s: &str) -> Result<Self, Self::Err> {
    let s_trimmed = s.trim();

    let mut name = None;
    let mut exec = None;
    let mut icon = None;
    let mut enabled = true;

    // Format 1: key=value pairs separated by semicolons
    // Example: "name=New Window;exec=myapp --new-window;icon=window-new"
    if s_trimmed.contains('=') {
      for part in s_trimmed.split(';') {
        if let Some((key, value)) = part.split_once('=') {
          match key.trim() {
            "name" => name = Some(value.trim().to_string()),
            "exec" => exec = Some(value.trim().to_string()),
            "icon" => icon = Some(value.trim().to_string()),
            "enabled" => enabled = value.trim().parse::<bool>().unwrap_or(true),
            _ => {}
          }
        }
      }
    }
    // Format 2: colon-separated: "name:exec:icon"
    else if s_trimmed.contains(':') {
      let parts: Vec<&str> = s_trimmed.split(':').collect();
      match parts.len() {
        2 => {
          name = Some(parts[0].trim().to_string());
          exec = Some(parts[1].trim().to_string());
        }
        3 => {
          name = Some(parts[0].trim().to_string());
          exec = Some(parts[1].trim().to_string());
          icon = Some(parts[2].trim().to_string());
        }
        _ => {
          return Err(format!("Invalid DesktopAction format: '{}'. Expected 'name:exec' or 'name:exec:icon'", s_trimmed));
        }
      }
    }
    // Format 3: simple string (name only, exec same as name)
    else {
      name = Some(s_trimmed.to_string());
      exec = Some(s_trimmed.to_string());
    }

    // Validate required fields
    let name = name.ok_or_else(|| "Missing 'name' field in DesktopAction".to_string())?;
    let exec = exec.ok_or_else(|| "Missing 'exec' field in DesktopAction".to_string())?;

    Ok(DesktopAction { name, exec, icon, enabled })
  }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize, Serialize)]
pub struct LocalizedString {
  pub language_code: String, // e.g., "en_US", "fr_FR", "de_DE"
  pub value: String,
}

impl DesktopEntry {
  /// Create a new desktop entry for an application
  pub fn new_application(name: impl Into<String>, exec: impl Into<String>) -> Self {
    Self {
      version: None,
      entry_type: DesktopType::Application,
      name: name.into(),
      generic_name: None,
      comment: None,
      icon: None,
      exec: Some(exec.into()),
      terminal: false,
      path: None,
      url: None,
      mime_types: Vec::new(),
      categories: Vec::new(),
      keywords: Vec::new(),
      startup_notify: false,
      startup_wm_class: None,
      no_display: false,
      hidden: false,
      only_show_in: Vec::new(),
      not_show_in: Vec::new(),
      dbus_activation: None,
      actions: Vec::new(),
      desktop_actions: HashMap::new(),
      implements: Vec::new(),
      try_exec: None,
      prefers_non_default_gpu: false,
      single_main_window: false,
      extra_keys: HashMap::new(),
      localized: HashMap::new(),
    }
  }

  /// Create a new desktop entry for a URL link
  pub fn new_link(name: impl Into<String>, url: impl Into<String>) -> Self {
    Self {
      version: None,
      entry_type: DesktopType::Link,
      name: name.into(),
      generic_name: None,
      comment: None,
      icon: None,
      exec: None,
      terminal: false,
      path: None,
      url: Some(url.into()),
      mime_types: Vec::new(),
      categories: Vec::new(),
      keywords: Vec::new(),
      startup_notify: false,
      startup_wm_class: None,
      no_display: false,
      hidden: false,
      only_show_in: Vec::new(),
      not_show_in: Vec::new(),
      dbus_activation: None,
      actions: Vec::new(),
      desktop_actions: HashMap::new(),
      implements: Vec::new(),
      try_exec: None,
      prefers_non_default_gpu: false,
      single_main_window: false,
      extra_keys: HashMap::new(),
      localized: HashMap::new(),
    }
  }

  /// Create a new desktop entry for a directory
  pub fn new_directory(name: impl Into<String>) -> Self {
    Self {
      version: None,
      entry_type: DesktopType::Directory,
      name: name.into(),
      generic_name: None,
      comment: None,
      icon: None,
      exec: None,
      terminal: false,
      path: None,
      url: None,
      mime_types: Vec::new(),
      categories: Vec::new(),
      keywords: Vec::new(),
      startup_notify: false,
      startup_wm_class: None,
      no_display: false,
      hidden: false,
      only_show_in: Vec::new(),
      not_show_in: Vec::new(),
      dbus_activation: None,
      actions: Vec::new(),
      desktop_actions: HashMap::new(),
      implements: Vec::new(),
      try_exec: None,
      prefers_non_default_gpu: false,
      single_main_window: false,
      extra_keys: HashMap::new(),
      localized: HashMap::new(),
    }
  }

  /// Add a generic name
  pub fn with_generic_name(mut self, name: impl Into<String>) -> Self {
    self.generic_name = Some(name.into());
    self
  }

  /// Add a comment/description
  pub fn with_comment(mut self, comment: impl Into<String>) -> Self {
    self.comment = Some(comment.into());
    self
  }

  /// Set the icon
  pub fn with_icon(mut self, icon: impl Into<String>) -> Self {
    self.icon = Some(icon.into());
    self
  }

  /// Set to run in terminal
  pub fn with_terminal(mut self, terminal: bool) -> Self {
    self.terminal = terminal;
    self
  }

  /// Set working directory
  pub fn with_path(mut self, path: impl Into<String>) -> Self {
    self.path = Some(path.into());
    self
  }

  /// Add MIME types
  pub fn with_mime_types(mut self, mime_types: Vec<impl Into<String>>) -> Self {
    self.mime_types = mime_types.into_iter().map(|s| s.into()).collect();
    self
  }

  /// Add a MIME type
  pub fn add_mime_type(mut self, mime_type: impl Into<String>) -> Self {
    self.mime_types.push(mime_type.into());
    self
  }

  /// Add categories
  pub fn with_categories(mut self, categories: Vec<Category>) -> Self {
    self.categories = categories;
    self
  }

  /// Add a category
  pub fn add_category(mut self, category: Category) -> Self {
    self.categories.push(category);
    self
  }

  /// Add keywords for search
  pub fn with_keywords(mut self, keywords: Vec<impl Into<String>>) -> Self {
    self.keywords = keywords.into_iter().map(|s| s.into()).collect();
    self
  }

  /// Enable startup notification
  pub fn with_startup_notify(mut self, enabled: bool) -> Self {
    self.startup_notify = enabled;
    self
  }

  /// Set startup WM class
  pub fn with_startup_wm_class(mut self, class: impl Into<String>) -> Self {
    self.startup_wm_class = Some(class.into());
    self
  }

  /// Hide from menus
  pub fn hidden(mut self, hidden: bool) -> Self {
    self.hidden = hidden;
    self
  }

  /// Don't display in menus
  pub fn no_display(mut self, no_display: bool) -> Self {
    self.no_display = no_display;
    self
  }

  /// Only show in specific desktop environments
  pub fn only_show_in(mut self, envs: Vec<DesktopEnvironment>) -> Self {
    self.only_show_in = envs;
    self
  }

  /// Don't show in specific desktop environments
  pub fn not_show_in(mut self, envs: Vec<DesktopEnvironment>) -> Self {
    self.not_show_in = envs;
    self
  }

  /// Add a desktop action (e.g., "New Window")
  pub fn add_action(mut self, name: impl Into<String>, action: DesktopAction) -> Self {
    let name_str = name.into();
    // self.actions.push(name_str.clone());
    self.actions.push(action.clone());
    self.desktop_actions.insert(name_str, action);
    self
  }

  /// Set DBus activation
  pub fn with_dbus_activation(mut self, dbus_name: impl Into<String>) -> Self {
    self.dbus_activation = Some(dbus_name.into());
    self
  }

  /// Add a localized string
  pub fn add_localized(mut self, language_code: impl Into<String>, field: impl Into<String>, value: impl Into<String>) -> Self {
    let language_code = language_code.into();
    let key = format!("{}_{}", field.into(), language_code);
    self.localized.insert(key, LocalizedString { language_code, value: value.into() });
    self
  }

  /// Add an extra key-value pair
  pub fn add_extra_key(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
    self.extra_keys.insert(key.into(), value.into());
    self
  }

  /// Generate the desktop file content
  pub fn generate(&self) -> String {
    let mut content = String::new();

    // Header
    content.push_str("[Desktop Entry]\n");

    // Version
    if let Some(version) = &self.version {
      content.push_str(&format!("Version={}\n", version.to_string()));
    }

    // Type
    content.push_str(&format!("Type={}\n", self.entry_type.to_string()));

    // Name (required)
    content.push_str(&format!("Name={}\n", self.escape_value(&self.name)));

    // Optional fields
    if let Some(generic_name) = &self.generic_name {
      content.push_str(&format!("GenericName={}\n", self.escape_value(generic_name)));
    }

    if let Some(comment) = &self.comment {
      content.push_str(&format!("Comment={}\n", self.escape_value(comment)));
    }

    if let Some(icon) = &self.icon {
      content.push_str(&format!("Icon={}\n", self.escape_value(icon)));
    }

    // Exec (for Application type)
    if let Some(exec) = &self.exec {
      content.push_str(&format!("Exec={}\n", self.escape_value(exec)));
    }

    // URL (for Link type)
    if let Some(url) = &self.url {
      content.push_str(&format!("URL={}\n", self.escape_value(url)));
    }

    // Terminal
    if self.terminal {
      content.push_str("Terminal=true\n");
    }

    // Path
    if let Some(path) = &self.path {
      content.push_str(&format!("Path={}\n", self.escape_value(path)));
    }

    // MIME types
    if !self.mime_types.is_empty() {
      content.push_str(&format!("MimeType={}\n", self.mime_types.join(";")));
    }

    // Categories
    if !self.categories.is_empty() {
      let categories_str: Vec<String> = self.categories.iter().map(|c| c.to_string()).collect();
      content.push_str(&format!("Categories={}\n", categories_str.join(";")));
    }

    // Keywords
    if !self.keywords.is_empty() {
      content.push_str(&format!("Keywords={}\n", self.keywords.join(";")));
    }

    // Startup notification
    if self.startup_notify {
      content.push_str("StartupNotify=true\n");
    }

    // Startup WM class
    if let Some(class) = &self.startup_wm_class {
      content.push_str(&format!("StartupWMClass={}\n", self.escape_value(class)));
    }

    // NoDisplay
    if self.no_display {
      content.push_str("NoDisplay=true\n");
    }

    // Hidden
    if self.hidden {
      content.push_str("Hidden=true\n");
    }

    // OnlyShowIn
    if !self.only_show_in.is_empty() {
      let envs: Vec<String> = self.only_show_in.iter().map(|e| e.to_string()).collect();
      content.push_str(&format!("OnlyShowIn={}\n", envs.join(";")));
    }

    // NotShowIn
    if !self.not_show_in.is_empty() {
      let envs: Vec<String> = self.not_show_in.iter().map(|e| e.to_string()).collect();
      content.push_str(&format!("NotShowIn={}\n", envs.join(";")));
    }

    // DBus activation
    if let Some(dbus) = &self.dbus_activation {
      content.push_str(&format!("DBusActivatable={}\n", self.escape_value(dbus)));
    }

    // TryExec
    if let Some(try_exec) = &self.try_exec {
      content.push_str(&format!("TryExec={}\n", self.escape_value(try_exec)));
    }

    // PrefersNonDefaultGPU
    if self.prefers_non_default_gpu {
      content.push_str("PrefersNonDefaultGPU=true\n");
    }

    // SingleMainWindow
    if self.single_main_window {
      content.push_str("SingleMainWindow=true\n");
    }

    // Implements
    if !self.implements.is_empty() {
      content.push_str(&format!("Implements={}\n", self.implements.join(";")));
    }

    // Desktop Actions
    if !self.actions.is_empty() {
      content.push_str(&format!(
        "Actions={}\n",
        self.actions.iter().map(|a| a.name.clone()).collect::<Vec<String>>().join(";")
      ));
      content.push('\n');

      for action_name in &self.actions {
        if let Some(action) = self.desktop_actions.get(&action_name.to_string()) {
          content.push_str(&format!("[Desktop Action {}]\n", action_name));
          content.push_str(&format!("Name={}\n", self.escape_value(&action.name)));
          content.push_str(&format!("Exec={}\n", self.escape_value(&action.exec)));
          if let Some(icon) = &action.icon {
            content.push_str(&format!("Icon={}\n", self.escape_value(icon)));
          }
          content.push('\n');
        }
      }
    }

    // Localized fields
    for (key, localized) in &self.localized {
      content.push_str(&format!("{}={}\n", key, self.escape_value(&localized.value)));
    }

    // Extra keys
    for (key, value) in &self.extra_keys {
      content.push_str(&format!("{}={}\n", key, self.escape_value(value)));
    }

    content
  }

  /// Escape special characters in values
  fn escape_value(&self, value: &str) -> String {
    let mut escaped = String::new();
    for c in value.chars() {
      match c {
        '\n' => escaped.push_str("\\n"),
        '\t' => escaped.push_str("\\t"),
        '\r' => escaped.push_str("\\r"),
        '\\' => escaped.push_str("\\\\"),
        ';' => escaped.push_str("\\;"),
        '=' => escaped.push_str("\\="),
        // ',' => escaped.push_str("\\,"),
        _ => escaped.push(c),
      }
    }
    escaped
  }

  /// Save to file
  pub fn save_to_file(&self, path: &PathBuf) -> std::io::Result<()> { std::fs::write(path, self.generate()) }
}

// impl DesktopVersion {
//   fn to_string(&self) -> String {
//     match self {
//       DesktopVersion::V1_0 => "1.0",
//       DesktopVersion::V1_1 => "1.1",
//       DesktopVersion::V1_2 => "1.2",
//       DesktopVersion::V1_3 => "1.3",
//       DesktopVersion::V1_4 => "1.4",
//       DesktopVersion::V1_5 => "1.5",
//       DesktopVersion::V1_6 => "1.6",
//       DesktopVersion::V1_7 => "1.7",
//       DesktopVersion::V1_8 => "1.8",
//       DesktopVersion::V1_9 => "1.9",
//     }
//     .to_string()
//   }
// }

impl DesktopType {
  fn to_string(&self) -> String {
    match self {
      DesktopType::Application => "Application",
      DesktopType::Link => "Link",
      DesktopType::Directory => "Directory",
    }
    .to_string()
  }
}

impl Category {
  fn to_string(&self) -> String {
    match self {
      Category::AudioVideo => "AudioVideo",
      Category::Audio => "Audio",
      Category::Video => "Video",
      Category::Development => "Development",
      Category::Education => "Education",
      Category::Game => "Game",
      Category::Graphics => "Graphics",
      Category::Network => "Network",
      Category::Office => "Office",
      Category::Settings => "Settings",
      Category::System => "System",
      Category::Utility => "Utility",
      Category::Building => "Building",
      Category::Debugger => "Debugger",
      Category::IDE => "IDE",
      Category::GUIDesigner => "GUIDesigner",
      Category::Profiling => "Profiling",
      Category::RevisionControl => "RevisionControl",
      Category::Translation => "Translation",
      Category::Calendar => "Calendar",
      Category::ContactManagement => "ContactManagement",
      Category::Database => "Database",
      Category::Dictionary => "Dictionary",
      Category::Chart => "Chart",
      Category::Email => "Email",
      Category::Finance => "Finance",
      Category::FlowChart => "FlowChart",
      Category::PDA => "PDA",
      Category::ProjectManagement => "ProjectManagement",
      Category::Presentation => "Presentation",
      Category::Spreadsheet => "Spreadsheet",
      Category::WordProcessor => "WordProcessor",
      Category::XDGDesktopEntry => "XDGDesktopEntry",
      Category::XDGEmail => "XDGEmail",
      Category::XDGCalendar => "XDGCalendar",
      Category::XDGContactManager => "XDGContactManager",
      Category::XDGDatabase => "XDGDatabase",
      Category::XDGChart => "XDGChart",
      Category::XDGSpreadsheet => "XDGSpreadsheet",
      Category::XDGWordProcessor => "XDGWordProcessor",
      Category::XDGGraphics => "XDGGraphics",
      Category::XDGVectorGraphics => "XDGVectorGraphics",
      Category::XDGRasterGraphics => "XDGRasterGraphics",
      Category::XDG3DGraphics => "XDG3DGraphics",
      Category::XDGBuilding => "XDGBuilding",
      Category::XDGDebugger => "XDGDebugger",
      Category::XDGIDE => "XDGIDE",
      Category::XDGGUIDesigner => "XDGGUIDesigner",
      Category::XDGProfiling => "XDGProfiling",
      Category::XDGRevisionControl => "XDGRevisionControl",
      Category::XDGTranslation => "XDGTranslation",
      Category::Archiving => "Archiving",
      Category::Compression => "Compression",
      Category::Electronics => "Electronics",
      Category::Emulator => "Emulator",
      Category::Engineering => "Engineering",
      Category::FileManager => "FileManager",
      Category::FileTransfer => "FileTransfer",
      Category::HamRadio => "HamRadio",
      Category::HardwareSettings => "HardwareSettings",
      Category::Monitor => "Monitor",
      Category::NetworkFileTransfer => "NetworkFileTransfer",
      Category::PackageManager => "PackageManager",
      Category::RemoteAccess => "RemoteAccess",
      Category::Security => "Security",
      Category::TerminalEmulator => "TerminalEmulator",
      Category::TextEditor => "TextEditor",
      Category::WebBrowser => "WebBrowser",
      Category::WebDevelopment => "WebDevelopment",
      Category::Calculator => "Calculator",
      Category::Clock => "Clock",
      Category::TextTools => "TextTools",
      Category::DesktopSettings => "DesktopSettings",
      Category::DocumentViewer => "DocumentViewer",
      Category::Editor => "Editor",
      Category::FileTools => "FileTools",
      Category::FileSystem => "FileSystem",
      Category::Filesystem => "Filesystem",
      Category::FontViewer => "FontViewer",
      Category::Help => "Help",
      Category::InstantMessaging => "InstantMessaging",
      Category::IRCClient => "IRCClient",
      Category::LogViewer => "LogViewer",
      Category::News => "News",
      Category::P2P => "P2P",
      Category::Printing => "Printing",
      Category::Screensaver => "Screensaver",
      Category::TrayIcon => "TrayIcon",
      Category::GNOME => "GNOME",
      Category::GTK => "GTK",
      Category::KDE => "KDE",
      Category::LXDE => "LXDE",
      Category::LXQt => "LXQt",
      Category::MATE => "MATE",
      Category::Pantheon => "Pantheon",
      Category::Unity => "Unity",
      Category::XFCE => "XFCE",
      Category::Custom(s) => s.as_str(),
      _ => "Unknown",
    }
    .to_string()
  }
}

impl DesktopEnvironment {
  fn to_string(&self) -> String {
    match self {
      DesktopEnvironment::GNOME => "GNOME",
      DesktopEnvironment::GNOMEClassic => "GNOME Classic",
      DesktopEnvironment::KDE => "KDE",
      DesktopEnvironment::LXDE => "LXDE",
      DesktopEnvironment::LXQt => "LXQt",
      DesktopEnvironment::MATE => "MATE",
      DesktopEnvironment::Pantheon => "Pantheon",
      DesktopEnvironment::Unity => "Unity",
      DesktopEnvironment::XFCE => "XFCE",
      DesktopEnvironment::Cinnamon => "Cinnamon",
      DesktopEnvironment::Budgie => "Budgie",
      DesktopEnvironment::Deepin => "Deepin",
      DesktopEnvironment::Enlightenment => "Enlightenment",
      DesktopEnvironment::Sugar => "Sugar",
      DesktopEnvironment::Custom(s) => s.as_str(),
      _ => "Unknown",
    }
    .to_string()
  }
}
