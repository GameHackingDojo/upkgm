use crate::{desktop::{Category, DesktopAction, DesktopEntry}, pkg_info::{common::{Architecture, BuildScript, FileVersion, HashAlgorithm, Licence, MultiArch, Package, PackageFile, PackageFormat, Source, SourceType}, distro::{arch::{ArchPackageConfig, BuildOption}, deb::{DebPackageConfig, DebPriority, DebSection}, rpm::{RpmGroup, RpmPackageConfig}}}};
use serde::{Deserialize, Serialize, de};
use std::{collections::HashMap, fs, path::{Path, PathBuf}, str::FromStr};
use thiserror::Error;

// Error types
#[derive(Error, Debug)]
pub enum VariableError {
  #[error("Undefined variable: {0}")]
  UndefinedVariable(String),

  #[error("Circular reference detected: {0}")]
  CircularReference(String),

  #[error("Invalid variable name: {0}")]
  InvalidVariableName(String),

  #[error("Type mismatch: expected {expected}, found {found}")]
  TypeMismatch { expected: String, found: String },

  #[error("Parse error: {0}")]
  ParseError(String),

  #[error("Missing required variable: {0}")]
  MissingRequiredVariable(String),
}

// Variable types
#[derive(Debug, Clone, PartialEq)]
pub enum VariableValue {
  String(String),
  Integer(i64),
  Boolean(bool),
  Array(Vec<VariableValue>),
  Table(HashMap<String, VariableValue>),
  Null,
}

impl VariableValue {
  pub fn as_string(&self) -> Result<&str, VariableError> {
    match self {
      VariableValue::String(s) => Ok(s),
      _ => Err(VariableError::TypeMismatch { expected: "string".to_string(), found: self.type_name() }),
    }
  }

  pub fn as_integer(&self) -> Result<i64, VariableError> {
    match self {
      VariableValue::Integer(i) => Ok(*i),
      _ => Err(VariableError::TypeMismatch { expected: "integer".to_string(), found: self.type_name() }),
    }
  }

  pub fn as_boolean(&self) -> Result<bool, VariableError> {
    match self {
      VariableValue::Boolean(b) => Ok(*b),
      _ => Err(VariableError::TypeMismatch { expected: "boolean".to_string(), found: self.type_name() }),
    }
  }

  pub fn as_array(&self) -> Result<&Vec<VariableValue>, VariableError> {
    match self {
      VariableValue::Array(a) => Ok(a),
      _ => Err(VariableError::TypeMismatch { expected: "array".to_string(), found: self.type_name() }),
    }
  }

  fn type_name(&self) -> String {
    match self {
      VariableValue::String(_) => "string",
      VariableValue::Integer(_) => "integer",
      VariableValue::Boolean(_) => "boolean",
      VariableValue::Array(_) => "array",
      VariableValue::Table(_) => "table",
      VariableValue::Null => "null",
    }
    .to_string()
  }
}

// Variable context with resolution
#[derive(Debug, Clone)]
pub struct VariableContext {
  variables: HashMap<String, VariableValue>,
  computed: HashMap<String, VariableValue>,
  resolving: std::collections::HashSet<String>,
}

impl VariableContext {
  pub fn new() -> Self {
    Self {
      variables: HashMap::new(),
      computed: HashMap::new(),
      resolving: std::collections::HashSet::new(),
    }
  }

  // Define a variable
  pub fn define(&mut self, name: impl Into<String>, value: VariableValue) -> Result<(), VariableError> {
    let name = name.into();
    self.validate_variable_name(&name)?;
    self.variables.insert(name, value);
    Ok(())
  }

  // Define from TOML value
  pub fn define_from_toml(&mut self, name: impl Into<String>, value: toml::Value) -> Result<(), VariableError> {
    let name = name.into();
    let var_value = self.toml_to_variable(value)?;
    self.define(name, var_value)
  }

  // Get variable with resolution
  pub fn get(&mut self, name: &str) -> Result<VariableValue, VariableError> {
    // Check if already computed
    if let Some(value) = self.computed.get(name) {
      return Ok(value.clone());
    }

    // Check for circular references
    if self.resolving.contains(name) {
      return Err(VariableError::CircularReference(name.to_string()));
    }

    // Get raw value
    let variables = self.variables.clone();
    let raw = variables.get(name).ok_or_else(|| VariableError::UndefinedVariable(name.to_string()))?;

    // Resolve variable references in the value
    self.resolving.insert(name.to_string());
    let resolved = self.resolve_variable_value(raw)?;
    self.resolving.remove(name);

    self.computed.insert(name.to_string(), resolved.clone());
    Ok(resolved)
  }

  // Resolve variable references in a value
  fn resolve_variable_value(&mut self, value: &VariableValue) -> Result<VariableValue, VariableError> {
    match value {
      VariableValue::String(s) => {
        let resolved = self.resolve_string(s)?;
        Ok(VariableValue::String(resolved))
      }
      VariableValue::Array(arr) => {
        let resolved_arr: Result<Vec<VariableValue>, VariableError> = arr.iter().map(|v| self.resolve_variable_value(v)).collect();
        Ok(VariableValue::Array(resolved_arr?))
      }
      VariableValue::Table(table) => {
        let mut resolved_table = HashMap::new();
        for (k, v) in table {
          resolved_table.insert(k.clone(), self.resolve_variable_value(v)?);
        }
        Ok(VariableValue::Table(resolved_table))
      }
      _ => Ok(value.clone()),
    }
  }

  // Resolve variables in a string (supports {{var}} and $var syntax)
  fn resolve_string(&mut self, s: &str) -> Result<String, VariableError> {
    let mut result = s.to_string();

    // Handle {{variable}} syntax
    let re = regex::Regex::new(r"\{\{([^}]+)\}\}").unwrap();
    for cap in re.captures_iter(s) {
      let var_name = &cap[1];
      let value = self.get(var_name)?;
      let replacement = match value {
        VariableValue::String(v) => v,
        VariableValue::Integer(v) => v.to_string(),
        VariableValue::Boolean(v) => v.to_string(),
        _ => return Err(VariableError::TypeMismatch { expected: "string or number".to_string(), found: value.type_name() }),
      };
      result = result.replace(&format!("{{{{{}}}}}", var_name), &replacement);
    }

    // Handle $variable syntax (but not ${variable} which is handled above)
    let re2 = regex::Regex::new(r"\$([a-zA-Z_][a-zA-Z0-9_]*)").unwrap();
    for cap in re2.captures_iter(&result.clone()) {
      let var_name = &cap[1];
      // Skip if it's part of ${var}
      if let Some(pos) = cap.get(0) {
        let before = &result[..pos.start()];
        if before.ends_with('{') {
          continue;
        }
      }

      let value = self.get(var_name)?;
      let replacement = match value {
        VariableValue::String(v) => v,
        VariableValue::Integer(v) => v.to_string(),
        VariableValue::Boolean(v) => v.to_string(),
        _ => continue,
      };
      result = result.replace(&format!("${}", var_name), &replacement);
    }

    Ok(result)
  }

  // Validate variable name
  fn validate_variable_name(&self, name: &str) -> Result<(), VariableError> {
    if name.is_empty() {
      return Err(VariableError::InvalidVariableName("empty name".to_string()));
    }

    let first_char = name.chars().next().unwrap();
    if !first_char.is_ascii_alphabetic() && first_char != '_' {
      return Err(VariableError::InvalidVariableName(format!(
        "variable name must start with letter or underscore: {}",
        name
      )));
    }

    for c in name.chars() {
      if !c.is_ascii_alphanumeric() && c != '_' {
        return Err(VariableError::InvalidVariableName(format!("variable name contains invalid character: {}", c)));
      }
    }

    Ok(())
  }

  // Convert TOML value to VariableValue
  fn toml_to_variable(&self, value: toml::Value) -> Result<VariableValue, VariableError> {
    match value {
      toml::Value::String(s) => Ok(VariableValue::String(s)),
      toml::Value::Integer(i) => Ok(VariableValue::Integer(i)),
      toml::Value::Boolean(b) => Ok(VariableValue::Boolean(b)),
      toml::Value::Array(arr) => {
        let mut result = Vec::new();
        for v in arr {
          result.push(self.toml_to_variable(v)?);
        }
        Ok(VariableValue::Array(result))
      }
      toml::Value::Table(table) => {
        let mut result = HashMap::new();
        for (k, v) in table {
          result.insert(k, self.toml_to_variable(v)?);
        }
        Ok(VariableValue::Table(result))
      }
      toml::Value::Float(_) => Err(VariableError::ParseError("floats not supported".to_string())),
      toml::Value::Datetime(_) => Err(VariableError::ParseError("datetime not supported".to_string())),
    }
  }
}

// PKGBUILD-like variable resolver with built-in variables
pub struct PkgbuildVariableResolver {
  context: VariableContext,
  builtin_vars: HashMap<String, String>,
}

impl PkgbuildVariableResolver {
  pub fn new() -> Self {
    let mut resolver = Self { context: VariableContext::new(), builtin_vars: HashMap::new() };
    resolver.init_builtin_vars();
    resolver
  }

  fn init_builtin_vars(&mut self) {
    // PKGBUILD built-in variables
    let builtins = vec!["pkgdir", "srcdir", "startdir", "BUILDDIR", "SRCDEST", "SRCPKGDEST", "PKGDEST", "LOGDEST", "PACMAN", "CARCH", "CHOST", "CFLAGS", "CXXFLAGS", "LDFLAGS", "MAKEFLAGS", "DEBUG_CFLAGS", "DEBUG_CXXFLAGS", "DEBUG_LDFLAGS"];

    for var in builtins {
      self.builtin_vars.insert(var.to_string(), String::new());
    }
  }

  pub fn set_builtin_var(&mut self, name: impl Into<String>, value: impl Into<String>) { self.builtin_vars.insert(name.into(), value.into()); }

  pub fn define_variable(&mut self, name: impl Into<String>, value: VariableValue) -> Result<(), VariableError> { self.context.define(name, value) }

  pub fn get_variable(&mut self, name: &str) -> Result<VariableValue, VariableError> {
    // Check built-in vars first
    if let Some(value) = self.builtin_vars.get(name) {
      return Ok(VariableValue::String(value.clone()));
    }

    // Then check context
    self.context.get(name)
  }

  pub fn resolve_string(&mut self, s: &str) -> Result<String, VariableError> { self.context.resolve_string(s) }
}

// TOML structs
#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct PackageToml {
  pub package: PackageInfo,
  #[serde(default)]
  pub variables: Option<HashMap<String, toml::Value>>,
  #[serde(default)]
  pub sources: Option<SourcesConfig>,
  #[serde(default)]
  pub install: Option<InstallConfig>,
  #[serde(default)]
  pub desktop: Option<DesktopConfig>,
  #[serde(default)]
  pub build: Option<BuildConfig>,
  #[serde(default)]
  pub deb: Option<DebConfig>,
  #[serde(default)]
  pub rpm: Option<RpmConfig>,
  #[serde(default, rename = "arch_linux")]
  pub arch_linux: Option<ArchConfig>,
  #[serde(default)]
  pub appimage: Option<AppImageConfig>,
  #[serde(default)]
  pub tarball: Option<crate::pkg_info::distro::tarball::TarballConfig>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct PackageInfo {
  pub name: String,
  pub version: String,
  pub release: usize,
  pub epoch: Option<usize>,
  pub description: String,
  pub maintainer: String,
  pub url: Option<String>,
  pub homepage: Option<String>,
  pub bug_tracker: Option<String>,

  #[serde(default)]
  pub arch: Option<PackageArchInfo>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct PackageArchInfo {
  pub architectures: Vec<String>,
  pub license: Vec<String>,
  #[serde(default)]
  pub groups: Vec<String>,
  #[serde(default)]
  pub backup: Vec<String>,
  #[serde(default)]
  pub options: Vec<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct PackageDependencies {
  #[serde(default)]
  pub depends: Vec<String>,
  #[serde(default)]
  pub build_depends: Vec<String>,
  #[serde(default)]
  pub check_depends: Vec<String>,
  #[serde(default)]
  pub opt_depends: Vec<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct SourcesConfig {
  pub sources: Vec<SourceEntry>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct SourceEntry {
  pub url: String,
  pub sha256: Option<String>,
  pub branch: Option<String>,
  pub tag: Option<String>,
  pub commit: Option<String>,
  pub vcs: Option<bool>,
  pub local: Option<bool>,
  #[serde(rename = "type")]
  pub source_type: Option<String>,
  pub strip: Option<usize>,
  pub dest_dir: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct InstallConfig {
  #[serde(default)]
  pub binaries: Vec<InstallFile>,
  #[serde(default)]
  pub configs: Vec<InstallFile>,
  #[serde(default)]
  pub data_files: Vec<InstallFile>,
  #[serde(default)]
  pub directories: Vec<InstallDirectory>,
  #[serde(default)]
  pub symlinks: Vec<InstallSymlink>,
  #[serde(default)]
  pub depends: Vec<String>,
  #[serde(default)]
  pub check_depends: bool,  // Validate dependencies exist in package manager
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct InstallFile {
  pub source: String,
  pub dest: String,
  pub mode: Option<u32>,
  pub recursive: Option<bool>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct InstallDirectory {
  pub path: String,
  pub mode: Option<u32>,
  pub owner: Option<String>,
  pub group: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct InstallSymlink {
  pub target: String,
  pub link: String,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct DesktopConfig {
  pub enabled: bool,
  pub name: String,
  pub exec: Option<String>,
  pub generic_name: Option<String>,
  pub comment: Option<String>,
  pub icon: Option<String>,
  pub categories: Vec<String>,
  pub keywords: Option<Vec<String>>,
  pub startup_notify: Option<bool>,
  pub terminal: Option<bool>,
  pub desktop_id: Option<String>,
  pub startup_wm_class: Option<String>,
  pub actions: Option<HashMap<String, DesktopActionConfig>>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct DesktopActionConfig {
  pub name: String,
  pub exec: String,
  pub icon: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct BuildConfig {
  pub script: Option<String>,
  pub install_script: Option<String>,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct DebConfig {
  pub enabled: bool,
  pub priority: String,
  pub section: String,
  pub essential: Option<bool>,
  pub multi_arch: Option<String>,
  pub debhelper_compat: Option<usize>,
  #[serde(default)]
  pub depends: Vec<String>,  // Distro-specific dependencies (overrides common)
  #[serde(default)]
  pub check_depends: bool,   // Validate dependencies exist
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct RpmConfig {
  pub enabled: bool,
  pub group: String,
  pub distribution: Option<String>,
  pub vendor: Option<String>,
  pub packager: Option<String>,
  #[serde(default)]
  pub depends: Vec<String>,  // Distro-specific dependencies
  #[serde(default)]
  pub check_depends: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct ArchConfig {
  pub enabled: bool,
  #[serde(default)]
  pub groups: Vec<String>,
  #[serde(default)]
  pub backup: Vec<String>,
  #[serde(default)]
  pub options: Vec<String>,
  #[serde(default)]
  pub depends: Vec<String>,  // Distro-specific dependencies
  #[serde(default)]
  pub check_depends: bool,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct AppImageConfig {
  pub enabled: bool,
  pub update_information: Option<String>,
  pub sign_key: Option<String>,
  pub compress: Option<String>,
}

// Main parser with variable resolution
pub struct PackageTomlParser {
  resolver: PkgbuildVariableResolver,
}

impl PackageTomlParser {
  pub fn new() -> Self { Self { resolver: PkgbuildVariableResolver::new() } }

  // Parse TOML file with variable resolution
  pub fn parse_file<P: AsRef<Path>>(&mut self, path: P) -> Result<Package, VariableError> {
    let content = fs::read_to_string(path).map_err(|e| VariableError::ParseError(format!("Failed to read file: {}", e)))?;

    self.parse_str(&content)
  }

  // Parse TOML string with variable resolution
  pub fn parse_str(&mut self, content: &str) -> Result<Package, VariableError> {
    // First parse TOML without variables
    let mut toml_pkg: PackageToml = toml::from_str(content).map_err(|e| VariableError::ParseError(format!("TOML parse error: {}", e)))?;

    // Load user variables
    if let Some(vars) = toml_pkg.clone().variables {
      for (name, value) in vars {
        self.resolver.define_variable(&name, self.resolver.context.toml_to_variable(value)?)?;
      }
    }

    // Set built-in variables from package info
    self.resolver.context.define("name", VariableValue::String(toml_pkg.package.name.clone()))?;
    self.resolver.context.define("pkgname", VariableValue::String(toml_pkg.package.name.clone()))?;
    self.resolver.context.define("version", VariableValue::String(toml_pkg.package.version.clone()))?;
    self.resolver.context.define("pkgver", VariableValue::String(toml_pkg.package.version.clone()))?;
    self.resolver.context.define("pkgrel", VariableValue::Integer(toml_pkg.package.release as i64))?;
    // Arch Linux build variables - use placeholders that won't be resolved
    self.resolver.context.define("pkgdir", VariableValue::String("".to_string()))?;
    self.resolver.context.define("srcdir", VariableValue::String("".to_string()))?;
    self.resolver.context.define("startdir", VariableValue::String("".to_string()))?;
    self.resolver.set_builtin_var("pkgname", &toml_pkg.package.name);
    self.resolver.set_builtin_var("pkgver", &toml_pkg.package.version);
    self.resolver.set_builtin_var("pkgrel", toml_pkg.package.release.to_string());

    // Resolve all string fields
    self.resolve_package_fields(&mut toml_pkg)?;

    // Convert to Package struct
    self.convert_to_package(toml_pkg)
  }

  // Resolve variables in all string fields
  fn resolve_package_fields(&mut self, pkg: &mut PackageToml) -> Result<(), VariableError> {
    // Resolve package info
    pkg.package.name = self.resolver.resolve_string(&pkg.package.name)?;
    pkg.package.version = self.resolver.resolve_string(&pkg.package.version)?;
    pkg.package.description = self.resolver.resolve_string(&pkg.package.description)?;
    pkg.package.maintainer = self.resolver.resolve_string(&pkg.package.maintainer)?;

    if let Some(url) = &mut pkg.package.url {
      *url = self.resolver.resolve_string(url)?;
    }
    if let Some(homepage) = &mut pkg.package.homepage {
      *homepage = self.resolver.resolve_string(homepage)?;
    }
    if let Some(bug_tracker) = &mut pkg.package.bug_tracker {
      *bug_tracker = self.resolver.resolve_string(bug_tracker)?;
    }

    // Resolve sources
    if let Some(sources) = &mut pkg.sources {
      for source in &mut sources.sources {
        source.url = self.resolver.resolve_string(&source.url)?;
        if let Some(dest_dir) = &mut source.dest_dir {
          *dest_dir = self.resolver.resolve_string(dest_dir)?;
        }
      }
    }

    // Resolve install paths
    if let Some(install) = &mut pkg.install {
      for binary in &mut install.binaries {
        binary.source = self.resolver.resolve_string(&binary.source)?;
        binary.dest = self.resolver.resolve_string(&binary.dest)?;
      }
      for config in &mut install.configs {
        config.source = self.resolver.resolve_string(&config.source)?;
        config.dest = self.resolver.resolve_string(&config.dest)?;
      }
      for data in &mut install.data_files {
        data.source = self.resolver.resolve_string(&data.source)?;
        data.dest = self.resolver.resolve_string(&data.dest)?;
      }
      for dir in &mut install.directories {
        dir.path = self.resolver.resolve_string(&dir.path)?;
      }
      for symlink in &mut install.symlinks {
        symlink.target = self.resolver.resolve_string(&symlink.target)?;
        symlink.link = self.resolver.resolve_string(&symlink.link)?;
      }
    }

    // Resolve build scripts
    if let Some(build) = &mut pkg.build {
      if let Some(script) = &mut build.script {
        *script = self.resolver.resolve_string(script)?;
      }
      if let Some(install_script) = &mut build.install_script {
        *install_script = self.resolver.resolve_string(install_script)?;
      }
    }

    Ok(())
  }

  // Convert resolved TOML to Package struct
  fn convert_to_package(&self, toml: PackageToml) -> Result<Package, VariableError> {
    let mut package = Package::new(&toml.package.name, FileVersion::from_str(toml.package.version).unwrap(), toml.package.release).with_description(&toml.package.description).with_maintainer_string(&toml.package.maintainer).build();

    // Set epoch
    if let Some(epoch) = toml.package.epoch {
      package.common.epoch = Some(epoch);
    }

    // Set URL
    if let Some(url) = toml.package.url {
      package.common.url = Some(url);
    }

    // Set architectures
    if let Some(arch_info) = toml.package.arch {
      for arch_str in arch_info.architectures {
        let arch = self.parse_architecture(&arch_str)?;
        package.common.arch.push(arch);
      }
      package.common.license = arch_info.license.iter().map(|l| Licence::from_str(l).unwrap()).collect();
    }

    // Build sources
    if let Some(sources) = toml.sources {
      for source_entry in sources.sources {
        let source = self.create_source(source_entry)?;
        package.common.source.push(source);
      }
    }

    // Build install commands
    if let Some(install) = toml.install {
      let mut commands = Vec::new();

      for binary in install.binaries {
        let mode = binary.mode.unwrap_or(755);
        let dest = binary.dest.trim_start_matches('/');
        // Add to files list
        let pkg_file = PackageFile::new(&binary.source, &dest)
          .with_mode(mode)
          .executable();
        package.common.files.push(pkg_file);
        commands.push(format!("install -Dm{} \"{}\" \"$pkgdir/{}\"", mode, binary.source, dest));
      }

      for config in install.configs {
        let mode = config.mode.unwrap_or(644);
        let dest = config.dest.trim_start_matches('/');
        // Add to files list as config file
        let pkg_file = PackageFile::config_file(&config.source, &dest)
          .with_mode(mode);
        package.common.files.push(pkg_file);
        commands.push(format!("install -Dm{} \"{}\" \"$pkgdir/{}\"", mode, config.source, dest));
      }

      for data in install.data_files {
        let mode = data.mode.unwrap_or(644);
        let dest = data.dest.trim_start_matches('/');
        // Add to files list
        let pkg_file = PackageFile::new(&data.source, &dest)
          .with_mode(mode);
        package.common.files.push(pkg_file);
        commands.push(format!("install -Dm{} \"{}\" \"$pkgdir/{}\"", mode, data.source, dest));
      }

      for dir in install.directories {
        let mode = dir.mode.unwrap_or(755);
        let path = dir.path.trim_start_matches('/');
        commands.push(format!("install -dm{} \"$pkgdir/{}\"", mode, path));
      }

      for symlink in install.symlinks {
        let link = symlink.link.trim_start_matches('/');
        commands.push(format!("ln -sf \"{}\" \"$pkgdir/{}\"", symlink.target, link));
      }

      if !commands.is_empty() {
        package.common.build_script = BuildScript::from_commands(commands);
      }

      // Add dependencies from install section
      for dep in install.depends {
        package.common.depends.push(crate::pkg_info::common::Dependency {
          name: dep,
          version: None,
          architecture: None,
          alternative_of: None,
        });
      }
    }

    // Build desktop entry
    if let Some(desktop) = toml.desktop {
      if desktop.enabled {
        let desktop_id = desktop.desktop_id.clone();
        package.common.desktop_id = desktop_id.clone();
        let desktop_entry = self.create_desktop_entry(desktop, &package)?;
        // Set desktop entry in package for all distro handlers
        package.common.desktop = Some(desktop_entry.clone());
        // Add desktop file to sources and install
        let desktop_content = desktop_entry.generate();
        let desktop_source = Source::file(desktop_content).with_filename(package.common.desktop_file_name());
        package.common.source.push(desktop_source);

        // Add install command
        package.common.build_script.content.push_str(&format!(
          "\ninstall -Dm644 {} \"$pkgdir/usr/share/applications/{}\"\n",
          package.common.desktop_file_name(),
          package.common.desktop_file_name()
        ));
      }
    }

    // Add Debian config
    if let Some(deb) = toml.deb {
      if deb.enabled {
        let deb_config = DebPackageConfig {
          priority: self.parse_deb_priority(&deb.priority)?,
          section: self.parse_deb_section(&deb.section)?,
          essential: deb.essential.unwrap_or(false),
          multi_arch: self.parse_multi_arch(deb.multi_arch.as_deref().unwrap_or("no"))?,
          debhelper_compat: deb.debhelper_compat.unwrap_or(13),
          depends: deb.depends,
          check_depends: deb.check_depends,
          // ... other fields
          ..Default::default()
        };
        package.deb_config = Some(deb_config);
        package.output_formats.push(PackageFormat::Deb);
      }
    }

    // Add RPM config
    if let Some(rpm) = toml.rpm {
      if rpm.enabled {
        let rpm_config = RpmPackageConfig {
          group: self.parse_rpm_group(&rpm.group)?,
          distribution: rpm.distribution,
          vendor: rpm.vendor,
          packager: rpm.packager,
          // ... other fields
          ..Default::default()
        };
        package.rpm_config = Some(rpm_config);
        package.output_formats.push(PackageFormat::Rpm);
      }
    }

    // Add Arch config
    if let Some(arch) = toml.arch_linux {
      if arch.enabled {
        let arch_config = ArchPackageConfig {
          groups: arch.groups,
          backup: arch.backup,
          options: arch.options.iter().map(|o| BuildOption::from_str(o).unwrap_or_default()).collect(),
          ..Default::default()
        };
        package.arch_config = Some(arch_config);
        package.output_formats.push(PackageFormat::Arch);
      }
    }

    if let Some(appimage) = toml.appimage {
      if appimage.enabled {
        package.appimage_config = Some(crate::pkg_info::distro::appimage::AppImageConfig {
          enabled: true,
          update_information: appimage.update_information,
          sign_key: appimage.sign_key,
          compress: appimage.compress,
        });
        package.output_formats.push(PackageFormat::AppImage);
      }
    }

    if let Some(tarball) = toml.tarball {
      if tarball.enabled {
        package.tarball_config = Some(tarball);
        package.output_formats.push(PackageFormat::Tarball);
      }
    }

    Ok(package)
  }

  // Helper parsers
  fn parse_architecture(&self, s: &str) -> Result<Architecture, VariableError> {
    match s {
      "x86_64" => Ok(Architecture::X86x64),
      "i686" => Ok(Architecture::I686),
      "aarch64" | "arm64" => Ok(Architecture::Arm64),
      "armv7h" => Ok(Architecture::Armv7h),
      "any" => Ok(Architecture::Any),
      _ => Err(VariableError::ParseError(format!("Unknown architecture: {}", s))),
    }
  }

  fn parse_deb_priority(&self, s: &str) -> Result<DebPriority, VariableError> {
    match s {
      "required" => Ok(DebPriority::Required),
      "important" => Ok(DebPriority::Important),
      "standard" => Ok(DebPriority::Standard),
      "optional" => Ok(DebPriority::Optional),
      "extra" => Ok(DebPriority::Extra),
      _ => Err(VariableError::ParseError(format!("Unknown priority: {}", s))),
    }
  }

  fn parse_deb_section(&self, s: &str) -> Result<DebSection, VariableError> {
    match s {
      "main" => Ok(DebSection::Main),
      "contrib" => Ok(DebSection::Contrib),
      "non-free" => Ok(DebSection::NonFree),
      _ => Ok(DebSection::Custom(s.to_string())),
    }
  }

  fn parse_multi_arch(&self, s: &str) -> Result<MultiArch, VariableError> {
    match s {
      "same" => Ok(MultiArch::Same),
      "foreign" => Ok(MultiArch::Foreign),
      "allowed" => Ok(MultiArch::Allowed),
      "no" => Ok(MultiArch::No),
      _ => Err(VariableError::ParseError(format!("Unknown multi-arch: {}", s))),
    }
  }

  fn parse_rpm_group(&self, s: &str) -> Result<RpmGroup, VariableError> {
    // Simplified parsing
    Ok(RpmGroup::Custom(s.to_string()))
  }

  fn create_source(&self, entry: SourceEntry) -> Result<Source, VariableError> {
    let mut source = Source::file(entry.url);

    if let Some(sha256) = entry.sha256 {
      let mut checksums = HashMap::new();
      checksums.insert(HashAlgorithm::Sha256, sha256);
      source.checksums = checksums;
    }

    if entry.vcs == Some(true) {
      source.source_type = SourceType::Git;
      source.skip_checksum = true;
      if let Some(branch) = entry.branch {
        source.vcs_ref = Some(branch);
      }
      if let Some(tag) = entry.tag {
        source.vcs_ref = Some(tag);
      }
      if let Some(commit) = entry.commit {
        source.vcs_revision = Some(commit);
      }
    }

    if entry.local == Some(true) {
      source.source_type = SourceType::Local;
      source.skip_checksum = true;
    }

    if let Some(strip) = entry.strip {
      source.strip_components = Some(strip);
    }

    if let Some(dest_dir) = entry.dest_dir {
      source.dest_dir = Some(PathBuf::from(dest_dir));
    }

    Ok(source)
  }

  fn create_desktop_entry(&self, config: DesktopConfig, pkg: &Package) -> Result<DesktopEntry, VariableError> {
    let wm_class = config.startup_wm_class.clone().or_else(|| config.desktop_id.clone());
    // Resolve exec: use config.exec if provided, otherwise default to pkgname
    let resolved_exec = if let Some(exec) = config.exec {
      exec
        .replace("{{name}}", &pkg.common.pkgname)
        .replace("{{version}}", &pkg.common.pkgver.to_string())
    } else {
      pkg.common.pkgname.clone()
    };
    let mut desktop = DesktopEntry::new_application(&config.name, &resolved_exec);

    if let Some(generic_name) = config.generic_name {
      desktop = desktop.with_generic_name(generic_name);
    }

    // Resolve template variables in comment (e.g., {{description}})
    let resolved_comment = if let Some(comment) = config.comment {
      comment
        .replace("{{description}}", &pkg.common.pkgdesc)
        .replace("{{name}}", &pkg.common.pkgname)
        .replace("{{version}}", &pkg.common.pkgver.to_string())
    } else {
      pkg.common.pkgdesc.clone()
    };
    desktop = desktop.with_comment(&resolved_comment);

    // Resolve template variables in icon (e.g., {{name}})
    let resolved_icon = if let Some(icon) = config.icon {
      icon
        .replace("{{description}}", &pkg.common.pkgdesc)
        .replace("{{name}}", &pkg.common.pkgname)
        .replace("{{version}}", &pkg.common.pkgver.to_string())
    } else {
      pkg.common.pkgname.clone()
    };
    desktop = desktop.with_icon(&resolved_icon);

    for category in config.categories {
      desktop = desktop.add_category(self.parse_category(&category)?);
    }

    if let Some(keywords) = config.keywords {
      desktop = desktop.with_keywords(keywords);
    }

    if let Some(startup_notify) = config.startup_notify {
      desktop = desktop.with_startup_notify(startup_notify);
    }

    if let Some(terminal) = config.terminal {
      desktop = desktop.with_terminal(terminal);
    }

    if let Some(class) = wm_class {
      desktop = desktop.with_startup_wm_class(class);
    }

    if let Some(actions) = config.actions {
      for (name, action) in actions {
        desktop = desktop.add_action(&name, DesktopAction::from_str(&action.exec).unwrap());
      }
    }

    Ok(desktop)
  }

  fn parse_category(&self, s: &str) -> Result<Category, VariableError> {
    match s {
      "Utility" => Ok(Category::Utility),
      "System" => Ok(Category::System),
      "Development" => Ok(Category::Development),
      "Network" => Ok(Category::Network),
      "Graphics" => Ok(Category::Graphics),
      "AudioVideo" => Ok(Category::AudioVideo),
      "Game" => Ok(Category::Game),
      "Office" => Ok(Category::Office),
      "Education" => Ok(Category::Education),
      _ => Ok(Category::Custom(s.to_string())),
    }
  }
}

pub fn generate_template(template_path: &Path, include_examples: bool) -> Result<(), std::io::Error> {
  let template_content = if include_examples { generate_template_programmatically() } else { get_minimal_template() };

  fs::write(template_path, template_content)
}

fn get_minimal_template() -> String {
  r#"# Minimal Package Configuration Template
# ==============================================================================

[package]
name = "myapp"
version = "1.0.0"
release = 1
description = "A brief description of your application"
maintainer = "Your Name <youremail@example.com>"

[package.arch]
architectures = ["x86_64"]
license = ["MIT"]

[package.dependencies]
depends = ["gtk4"]

[package.sources]
sources = [
    { url = "https://github.com/user/myapp/archive/v1.0.0.tar.gz", sha256 = "" },
]

[package.install]
binaries = [
    { source = "target/release/{{name}}", dest = "/usr/bin/{{name}}", mode = 755 },
]

[package.desktop]
enabled = true
name = "My Application"
categories = ["Utility"]

[package.build]
script = '''
#!/bin/bash
set -e
make
make install DESTDIR="$pkgdir"
'''

[package.deb]
enabled = false

[package.rpm]
enabled = false

[package.arch_linux]
enabled = true
"#.to_string()
}

// Generate template programmatically
pub fn generate_template_programmatically() -> String {
  let mut template = String::new();

  // Header
  template.push_str("# ==============================================================================\n");
  template.push_str("# Package Configuration Template\n");
  template.push_str("# ==============================================================================\n");
  template.push_str("# Generated by Package Builder\n");
  template.push_str("#\n");
  template.push_str("# Usage:\n");
  template.push_str("#   1. Copy this file to your project\n");
  template.push_str("#   2. Replace 'myapp' with your application name\n");
  template.push_str("#   3. Fill in the required fields\n");
  template.push_str("#   4. Run the package builder\n");
  template.push_str("# ==============================================================================\n\n");

  // Package section
  template.push_str("[package]\n");
  template.push_str(&format!("name = \"{}\"\n", "myapp"));
  template.push_str(&format!("version = \"{}\"\n", "1.0.0"));
  template.push_str(&format!("release = {}\n", 1));
  template.push_str("epoch = 0\n");
  template.push_str("description = \"A brief description of your application\"\n");
  template.push_str("maintainer = \"Your Name <youremail@example.com>\"\n");
  template.push_str("url = \"https://example.com/myapp\"\n");
  template.push_str("homepage = \"https://example.com/myapp\"\n");
  template.push_str("bug_tracker = \"https://github.com/user/myapp/issues\"\n\n");

  // Architecture section under package
  template.push_str("[package.arch]\n");
  template.push_str("architectures = [\"x86_64\"]\n");
  template.push_str("license = [\"MIT\"]\n\n");

  // Top-level sections (no package. prefix)
  // Sources section
  template.push_str("[sources]\n");
  template.push_str("sources = [\n");
  template.push_str("    { url = \"https://github.com/user/myapp/archive/v1.0.0.tar.gz\", sha256 = \"\" },\n");
  template.push_str("]\n\n");

  // Variables section
  template.push_str("[variables]\n");
  template.push_str("# Custom variables (use {{var}} in other fields)\n");
  template.push_str("build_dir = \"build\"\n");
  template.push_str("config_dir = \"/etc/myapp\"\n");
  template.push_str("data_dir = \"/usr/share/myapp\"\n\n");

// Install section
  template.push_str("[install]\n");
  template.push_str("# Binaries (place compiled binaries in sources/ directory)\n");
  template.push_str("binaries = [\n");
  template.push_str("    { source = \"{{name}}\", dest = \"/usr/bin/{{name}}\", mode = 755 },\n");
  template.push_str("]\n");
  template.push_str("# Config files (place in sources/ directory)\n");
  template.push_str("configs = [\n");
  template.push_str("    # { source = \"{{name}}.conf\", dest = \"/etc/{{name}}/{{name}}.conf\", mode = 644 },\n");
  template.push_str("]\n");
  template.push_str("# Data files (icons, desktop files, etc.)\n");
  template.push_str("data_files = [\n");
  template.push_str("    # Icon file (place in sources/ directory, e.g., {{name}}.svg)\n");
  template.push_str("    # { source = \"{{name}}.svg\", dest = \"/usr/share/icons/hicolor/scalable/apps/{{name}}.svg\" },\n");
  template.push_str("    # Desktop file (auto-generated from [desktop] section, no manual entry needed)\n");
  template.push_str("]\n");
  template.push_str("directories = []\n");
  template.push_str("symlinks = []\n\n");

  // Desktop section
  template.push_str("[desktop]\n");
  template.push_str("enabled = true\n");
  template.push_str("name = \"My Application\"\n");
  template.push_str("exec = \"{{name}}\"  # Executable command (supports {{name}}, {{version}})\n");
  template.push_str("generic_name = \"Application Tool\"\n");
  template.push_str("comment = \"A brief description\"\n");
  template.push_str("icon = \"{{name}}\"  # Icon filename (e.g., icons/scalable/{{name}}.svg)\n");
  template.push_str("categories = [\"Utility\"]\n");
  template.push_str("keywords = [\"app\", \"tool\"]\n");
  template.push_str("startup_notify = true\n");
  template.push_str("terminal = false\n");

  // Build script
  template.push_str("[build]\n");
  template.push_str("script = '''\n");
  template.push_str("#!/bin/bash\n");
  template.push_str("set -e\n\n");
  template.push_str("echo \"Building {{name}} version {{version}}\"\n\n");
  template.push_str("# Build commands\n");
  template.push_str("make\n");
  template.push_str("'''\n\n");

  template.push_str("install_script = '''\n");
  template.push_str("#!/bin/bash\n");
  template.push_str("set -e\n\n");
  template.push_str("make install DESTDIR=\"$pkgdir\"\n");
  template.push_str("'''\n\n");

  // Debian section (top-level)
  template.push_str("[deb]\n");
  template.push_str("enabled = true\n");
  template.push_str("priority = \"optional\"\n");
  template.push_str("section = \"main\"\n");
  template.push_str("essential = false\n");
  template.push_str("multi_arch = \"foreign\"\n");
  template.push_str("debhelper_compat = 13\n\n");

  // RPM section (top-level)
  template.push_str("[rpm]\n");
  template.push_str("enabled = true\n");
  template.push_str("group = \"Applications/System\"\n");
  template.push_str("distribution = \"Fedora\"\n");
  template.push_str("vendor = \"Your Organization\"\n");
  template.push_str("packager = \"Your Name <youremail@example.com>\"\n\n");

  // Arch Linux section (top-level)
  template.push_str("[arch_linux]\n");
  template.push_str("enabled = true\n");
  template.push_str("groups = []\n");
  template.push_str("backup = []\n");
  template.push_str("options = [\"strip\", \"zipman\"]\n");

  template
}

// #[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct TemplateGenerator {
  name: String,
  version: String,
  description: String,
  maintainer: String,
  email: String,
}

impl TemplateGenerator {
  pub fn new() -> Self {
    Self {
      name: "myapp".to_string(),
      version: "1.0.0".to_string(),
      description: "A new application".to_string(),
      maintainer: "Your Name".to_string(),
      email: "youremail@example.com".to_string(),
    }
  }

  pub fn with_name(mut self, name: impl Into<String>) -> Self {
    self.name = name.into();
    self
  }

  pub fn with_version(mut self, version: impl Into<String>) -> Self {
    self.version = version.into();
    self
  }

  pub fn with_description(mut self, description: impl Into<String>) -> Self {
    self.description = description.into();
    self
  }

  pub fn with_maintainer(mut self, maintainer: impl Into<String>, email: impl Into<String>) -> Self {
    self.maintainer = maintainer.into();
    self.email = email.into();
    self
  }

  pub fn generate(&self) -> String {
    let mut template = String::new();

    template.push_str(&format!("# Package configuration for {}\n", self.name));
    template.push_str(&format!("# Generated by Package Builder\n\n"));

    template.push_str("[package]\n");
    template.push_str(&format!("name = \"{}\"\n", self.name));
    template.push_str(&format!("version = \"{}\"\n", self.version));
    template.push_str("release = 1\n");
    template.push_str(&format!("description = \"{}\"\n", self.description));
    template.push_str(&format!("maintainer = \"{} <{}>\"\n", self.maintainer, self.email));
    template.push_str("\n");

    template.push_str("[package.arch_linux]\n");
    template.push_str("enabled = true\n");
    template.push_str("architectures = [\"x86_64\"]\n");
    template.push_str("license = [\"MIT\"]\n");
    template.push_str("groups = []\n");
    template.push_str("backup = []\n");
    template.push_str("options = [\"strip\", \"zipman\"]\n\n");

    template.push_str("[package.dependencies]\n");
    template.push_str("depends = []\n");
    template.push_str("build_depends = []\n");
    template.push_str("check_depends = []\n");
    template.push_str("opt_depends = []\n\n");

    template.push_str("[package.sources]\n");
    template.push_str(&format!("sources = [\n"));
    template.push_str(&format!(
      "    {{ url = \"https://github.com/user/{}/archive/v{}.tar.gz\", sha256 = \"\" }},\n",
      self.name, self.version
    ));
    template.push_str(&format!("    {{ url = \"{}.desktop\", local = true }},\n", self.name));
    template.push_str("]\n\n");

    template.push_str("[package.install]\n");
    template.push_str("binaries = [\n");
    template.push_str(&format!(
      "    {{ source = \"target/release/{}\", dest = \"/usr/bin/{}\", mode = 755 }},\n",
      self.name, self.name
    ));
    template.push_str("]\n\n");

    template.push_str("[package.desktop]\n");
    template.push_str("enabled = true\n");
    template.push_str(&format!("name = \"{}\"\n", self.name));
    template.push_str("categories = [\"Utility\"]\n\n");

    template.push_str("[package.build]\n");
    template.push_str("script = '''\n");
    template.push_str("#!/bin/bash\n");
    template.push_str("set -e\n\n");
    template.push_str("make\n");
    template.push_str("make install DESTDIR=\"$pkgdir\"\n");
    template.push_str("'''\n");

    template
  }

  pub fn save(&self, path: impl Into<PathBuf>) -> Result<(), std::io::Error> { fs::write(path.into(), self.generate()) }
}
