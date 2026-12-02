use crate::{desktop::DesktopEntry, pkg_info::distro::{appimage::AppImageConfig, arch::{ArchPackageConfig, to_pkgbuild_content}, deb::{DebPackageConfig, to_debian_content}, rpm::{RpmPackageConfig, to_rpm_spec_content}, tarball::TarballConfig}};
use serde::{Deserialize, Serialize};
use std::str::FromStr;
use std::{collections::HashMap, path::{Path, PathBuf}};
use strum_macros::EnumIter;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct Package {
  // Common fields (used by all formats)
  pub common: CommonPackageFields,

  // Format-specific configurations
  pub arch_config: Option<ArchPackageConfig>,
  pub deb_config: Option<DebPackageConfig>,
  pub rpm_config: Option<RpmPackageConfig>,
  pub appimage_config: Option<AppImageConfig>,
  pub tarball_config: Option<TarballConfig>,

  // Output formats to build
  pub output_formats: Vec<PackageFormat>,
}

impl Package {
  pub fn new(pkgname: impl Into<String>, pkgver: FileVersion, pkgrel: usize) -> Self {
    let common = CommonPackageFields { pkgname: pkgname.into(), pkgver: pkgver, pkgrel, ..Default::default() };
    return Self { common, ..Default::default() };
  }
  /// Set package description
  pub fn with_description(mut self, desc: impl Into<String>) -> Self {
    self.common.pkgdesc = desc.into();
    self
  }

  /// Set maintainer
  pub fn with_maintainer(mut self, name: impl Into<String>, email: impl Into<String>) -> Self {
    self.common.maintainer = format!("{} <{}>", name.into(), email.into());
    self
  }

  /// Set maintainer from full string
  pub fn with_maintainer_string(mut self, maintainer: impl Into<String>) -> Self {
    self.common.maintainer = maintainer.into();
    self
  }

  /// Set epoch
  pub fn with_epoch(mut self, epoch: usize) -> Self {
    self.common.epoch = Some(epoch);
    self
  }

  /// Add an architecture
  pub fn add_architecture(mut self, arch: Architecture) -> Self {
    self.common.arch.push(arch);
    self
  }

  /// Set architectures from list
  pub fn with_architectures(mut self, arches: Vec<Architecture>) -> Self {
    self.common.arch = arches;
    self
  }

  /// Add a license
  pub fn add_license(mut self, license: Licence) -> Self {
    self.common.license.push(license);
    self
  }

  /// Set URL
  pub fn with_url(mut self, url: impl Into<String>) -> Self {
    self.common.url = Some(url.into());
    self
  }

  /// Add a dependency
  pub fn add_dependency(mut self, dep: Dependency) -> Self {
    self.common.depends.push(dep);
    self
  }

  /// Add multiple dependencies
  pub fn with_dependencies(mut self, deps: Vec<Dependency>) -> Self {
    self.common.depends = deps;
    self
  }

  /// Add a provides entry
  pub fn add_provides(mut self, provides: impl Into<String>) -> Self {
    self.common.provides.push(provides.into());
    self
  }

  /// Add a conflict
  pub fn add_conflicts(mut self, conflict: impl Into<String>) -> Self {
    self.common.conflicts.push(conflict.into());
    self
  }

  /// Add a replaces entry
  pub fn add_replaces(mut self, replaces: impl Into<String>) -> Self {
    self.common.replaces.push(replaces.into());
    self
  }

  /// Add a source file
  pub fn add_source(mut self, source: Source) -> Self {
    self.common.source.push(source);
    self
  }

  /// Add multiple sources
  pub fn with_sources(mut self, sources: Vec<Source>) -> Self {
    self.common.source = sources;
    self
  }

  /// Set build script
  pub fn with_build_script(mut self, script: BuildScript) -> Self {
    self.common.build_script = script;
    self
  }

  /// Set build script from commands
  pub fn with_build_commands(mut self, commands: Vec<String>) -> Self {
    self.common.build_script = BuildScript::from_commands(commands);
    self
  }

  /// Set install script
  pub fn with_install_script(mut self, script: InstallScript) -> Self {
    self.common.install_script = Some(script);
    self
  }

  /// Add a file to be packaged
  pub fn add_file(mut self, file: PackageFile) -> Self {
    self.common.files.push(file);
    self
  }

  /// Add a directory to be packaged
  pub fn add_directory(mut self, dir: PackageDir) -> Self {
    self.common.directories.push(dir);
    self
  }

  /// Add a config file
  pub fn add_config_file(mut self, config_file: impl Into<String>) -> Self {
    self.common.config_files.push(config_file.into());
    self
  }

  /// Set vendor
  pub fn with_vendor(mut self, vendor: impl Into<String>) -> Self {
    self.common.vendor = Some(vendor.into());
    self
  }

  /// Set homepage
  pub fn with_homepage(mut self, homepage: impl Into<String>) -> Self {
    self.common.homepage = Some(homepage.into());
    self
  }

  /// Set bug tracker
  pub fn with_bug_tracker(mut self, bug_tracker: impl Into<String>) -> Self {
    self.common.bug_tracker = Some(bug_tracker.into());
    self
  }

  /// Add Arch Linux specific configuration
  pub fn with_arch_config(mut self, config: ArchPackageConfig) -> Self {
    self.arch_config = Some(config);
    self.output_formats.push(PackageFormat::Arch);
    self
  }

  /// Add Debian specific configuration
  pub fn with_deb_config(mut self, config: DebPackageConfig) -> Self {
    self.deb_config = Some(config);
    self.output_formats.push(PackageFormat::Deb);
    self
  }

  /// Add RPM specific configuration
  pub fn with_rpm_config(mut self, config: RpmPackageConfig) -> Self {
    self.rpm_config = Some(config);
    self.output_formats.push(PackageFormat::Rpm);
    self
  }

  /// Add AppImage specific configuration
  pub fn with_appimage_config(mut self, config: AppImageConfig) -> Self {
    self.appimage_config = Some(config);
    self.output_formats.push(PackageFormat::AppImage);
    self
  }

  /// Add portable tarball configuration
  pub fn with_tarball_config(mut self, config: TarballConfig) -> Self {
    self.tarball_config = Some(config);
    self.output_formats.push(PackageFormat::Tarball);
    self
  }

  /// Set output formats
  pub fn with_output_formats(mut self, formats: Vec<PackageFormat>) -> Self {
    self.output_formats = formats;
    self
  }

  /// Build the final package
  pub fn build(self) -> Package {
    Package {
      common: self.common,
      arch_config: self.arch_config,
      deb_config: self.deb_config,
      rpm_config: self.rpm_config,
      appimage_config: self.appimage_config,
      tarball_config: self.tarball_config,
      output_formats: self.output_formats,
    }
  }
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct CommonPackageFields {
  pub pkgname: String,
  pub pkgver: FileVersion,
  pub pkgrel: usize,
  pub epoch: Option<usize>,
  pub pkgdesc: String,
  pub maintainer: String,      // Required for deb/rpm, optional for arch
  pub arch: Vec<Architecture>, // Cross-platform arches
  pub url: Option<String>,
  pub license: Vec<Licence>,

  // Dependencies (format-agnostic)
  pub depends: Vec<Dependency>,
  pub provides: Vec<String>,
  pub conflicts: Vec<String>,
  pub replaces: Vec<String>,

  // Build system
  pub source: Vec<Source>,
  pub build_script: BuildScript,
  pub install_script: Option<InstallScript>,

  // Package contents
  pub files: Vec<PackageFile>,
  pub directories: Vec<PackageDir>,
  pub config_files: Vec<String>,

  // Metadata
  pub vendor: Option<String>,
  pub homepage: Option<String>,
  pub bug_tracker: Option<String>,

  pub systemd: Option<SystemdConfig>,
  pub tmpfiles: Option<TmpfilesConfig>,
  pub sysusers: Option<SysusersConfig>,
  pub polkit_action: Option<PolkitConfig>,
  pub dbus_service: Option<DbusConfig>,
  pub desktop: Option<DesktopEntry>,
  pub desktop_id: Option<String>,
  pub icons: Vec<IconInstall>,
  pub man_pages: Vec<ManPage>,
  pub bash_completion: Option<CompletionConfig>,
  pub zsh_completion: Option<CompletionConfig>,
  pub fish_completion: Option<CompletionConfig>,
  pub doc_files: Vec<DocFile>,
  pub metainfo: Option<String>,
}

impl CommonPackageFields {
  pub fn desktop_file_name(&self) -> String {
    format!("{}.desktop", self.desktop_id.as_deref().unwrap_or(&self.pkgname))
  }

  pub fn new(
    pkgname: impl Into<String>, pkgver: FileVersion, pkgrel: usize, epoch: Option<usize>, pkgdesc: impl Into<String>, maintainer: impl Into<String>, arch: Vec<Architecture>, url: Option<String>, license: Vec<Licence>, depends: Vec<Dependency>, provides: Vec<String>, conflicts: Vec<String>, replaces: Vec<String>, source: Vec<Source>, build_script: BuildScript, install_script: Option<InstallScript>, files: Vec<PackageFile>, directories: Vec<PackageDir>, config_files: Vec<String>,
    vendor: Option<String>, homepage: Option<String>, bug_tracker: Option<String>,
  ) -> Self {
    let pkgname = pkgname.into();
    let pkgdesc = pkgdesc.into();
    let maintainer = maintainer.into();

    Self {
      pkgname,
      pkgver,
      pkgrel,
      epoch,
      pkgdesc,
      maintainer,
      arch,
      url,
      license,
      depends,
      provides,
      conflicts,
      replaces,
      source,
      build_script,
      install_script,
      files,
      directories,
      config_files,
      vendor,
      homepage,
      bug_tracker,
      systemd: None,
      tmpfiles: None,
      sysusers: None,
      polkit_action: None,
      dbus_service: None,
      desktop: None,
      desktop_id: None,
      icons: Vec::new(),
      man_pages: Vec::new(),
      bash_completion: None,
      zsh_completion: None,
      fish_completion: None,
      doc_files: Vec::new(),
      metainfo: None,
    }
  }

  pub fn new_man(pkgname: impl Into<String>, pkgver: FileVersion, pkgrel: usize, pkgdesc: impl Into<String>, maintainer: impl Into<String>, arch: Vec<Architecture>, source: Vec<Source>, files: Vec<PackageFile>, directories: Vec<PackageDir>) -> Self {
    let pkgname = pkgname.into();
    let pkgdesc = pkgdesc.into();
    let maintainer = maintainer.into();

    Self {
      pkgname,
      pkgver,
      pkgrel,
      pkgdesc,
      maintainer,
      arch,
      // license,
      source,
      files,
      directories,
      ..Default::default()
    }
  }
}

#[derive(Debug, Clone, PartialEq, Eq, EnumIter, Serialize, Deserialize)]
pub enum PackageFormat {
  Arch,     // .pkg.tar.zst
  Deb,      // .deb
  Rpm,      // .rpm
  ArchTar,  // .pkg.tar.xz (legacy)
  AppImage, // .AppImage
  Tarball,  // portable .tar.gz
}

impl std::fmt::Display for PackageFormat {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    let s = match self {
      PackageFormat::Arch => "Arch",
      PackageFormat::Deb => "Deb",
      PackageFormat::Rpm => "Rpm",
      PackageFormat::ArchTar => "ArchTar",
      PackageFormat::AppImage => "AppImage",
      PackageFormat::Tarball => "Tarball",
    };
    write!(f, "{}", s)
  }
}

impl AsRef<PackageFormat> for PackageFormat {
  fn as_ref(&self) -> &PackageFormat { self }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Dependency {
  pub name: String,
  pub version: Option<VersionConstraint>,
  pub architecture: Option<Architecture>,
  pub alternative_of: Option<Vec<String>>, // For "a | b" dependencies
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct VersionConstraint {
  pub operator: VersionOperator,
  pub version: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum VersionOperator {
  Equal,        // = (deb) or == (rpm) or exact (arch)
  NotEqual,     // != (deb/rpm) or !(arch) - less common
  GreaterThan,  // > (deb/rpm/arch)
  GreaterEqual, // >= (deb/rpm/arch)
  LessThan,     // < (deb/rpm/arch)
  LessEqual,    // <= (deb/rpm/arch)
  Tilde,        // ~ (deb) - compatible release
  Caret,        // ^ (deb) - compatible major version
}

impl VersionOperator {
  /// Convert to Arch Linux pacman syntax
  /// Arch uses: =, >, >=, <, <= (no direct !=, ~, ^)
  pub fn to_arch_op(&self) -> &'static str {
    match self {
      VersionOperator::Equal => "=",
      VersionOperator::NotEqual => "!=", // Not commonly used in Arch
      VersionOperator::GreaterThan => ">",
      VersionOperator::GreaterEqual => ">=",
      VersionOperator::LessThan => "<",
      VersionOperator::LessEqual => "<=",
      VersionOperator::Tilde => "~", // Not standard in Arch, use with caution
      VersionOperator::Caret => "^", // Not standard in Arch, use with caution
    }
  }

  /// Convert to Debian/APT syntax
  /// Debian uses: =, !=, >, >=, <, <=, ~, ^
  pub fn to_deb_op(&self) -> &'static str {
    match self {
      VersionOperator::Equal => "=",
      VersionOperator::NotEqual => "!=",
      VersionOperator::GreaterThan => ">",
      VersionOperator::GreaterEqual => ">=",
      VersionOperator::LessThan => "<",
      VersionOperator::LessEqual => "<=",
      VersionOperator::Tilde => "~",
      VersionOperator::Caret => "^",
    }
  }

  /// Convert to RPM syntax
  /// RPM uses: =, !=, >, >=, <, <= (no ~ or ^)
  pub fn to_rpm_op(&self) -> &'static str {
    match self {
      VersionOperator::Equal => "=",
      VersionOperator::NotEqual => "!=",
      VersionOperator::GreaterThan => ">",
      VersionOperator::GreaterEqual => ">=",
      VersionOperator::LessThan => "<",
      VersionOperator::LessEqual => "<=",
      VersionOperator::Tilde => "~", // Not standard in RPM, will be treated as string
      VersionOperator::Caret => "^", // Not standard in RPM, will be treated as string
    }
  }
}

impl Dependency {
  /// Convert to Arch Linux format
  pub fn to_arch_format(&self) -> String {
    // Handle alternative dependencies (a | b | c)
    if let Some(alternatives) = &self.alternative_of {
      let alternatives_str = alternatives.iter().map(|alt| format!("{}", alt)).collect::<Vec<_>>().join("|");
      return alternatives_str;
    }

    // Handle versioned dependency
    match &self.version {
      Some(v) => format!("{}{}{}", self.name, v.operator.to_arch_op(), v.version),
      None => self.name.clone(),
    }
  }

  /// Convert to Debian format
  pub fn to_deb_format(&self) -> String {
    // Handle alternative dependencies (a | b | c)
    if let Some(alternatives) = &self.alternative_of {
      let alternatives_str = alternatives.iter().map(|alt| if let Some(version) = &self.version { format!("{} ({}{})", alt, self.get_deb_op_for_string(), version.version) } else { alt.clone() }).collect::<Vec<_>>().join(" | ");
      return alternatives_str;
    }

    // Handle versioned dependency
    match &self.version {
      Some(v) => format!("{} ({}{})", self.name, v.operator.to_deb_op(), v.version),
      None => self.name.clone(),
    }
  }

  /// Convert to RPM format
  pub fn to_rpm_format(&self) -> String {
    // Handle alternative dependencies (RPM uses "or" for alternatives)
    if let Some(alternatives) = &self.alternative_of {
      let alternatives_str = alternatives.iter().map(|alt| if let Some(version) = &self.version { format!("{} {} {}", alt, self.get_rpm_op_for_string(), version.version) } else { alt.clone() }).collect::<Vec<_>>().join(" or ");
      return alternatives_str;
    }

    // Handle versioned dependency
    match &self.version {
      Some(v) => format!("{} {} {}", self.name, v.operator.to_rpm_op(), v.version),
      None => self.name.clone(),
    }
  }

  /// Helper for Debian alternative dependencies (same operator applies to all)
  fn get_deb_op_for_string(&self) -> String { if let Some(v) = &self.version { v.operator.to_deb_op().to_string() } else { String::new() } }

  /// Helper for RPM alternative dependencies
  fn get_rpm_op_for_string(&self) -> String { if let Some(v) = &self.version { v.operator.to_rpm_op().to_string() } else { String::new() } }

  /// Create a simple dependency with just a name
  pub fn simple(name: impl Into<String>) -> Self { Self { name: name.into(), version: None, architecture: None, alternative_of: None } }

  /// Create a versioned dependency
  pub fn versioned(name: impl Into<String>, operator: VersionOperator, version: impl Into<String>) -> Self {
    Self {
      name: name.into(),
      version: Some(VersionConstraint { operator, version: version.into() }),
      architecture: None,
      alternative_of: None,
    }
  }

  /// Create an alternative dependency (a | b | c)
  pub fn alternatives(alternatives: Vec<String>) -> Self {
    // Use the first alternative as the name for display
    let name = alternatives.first().cloned().unwrap_or_default();
    Self { name, version: None, architecture: None, alternative_of: Some(alternatives) }
  }

  /// Create a versioned alternative dependency
  pub fn versioned_alternatives(alternatives: Vec<String>, operator: VersionOperator, version: impl Into<String>) -> Self {
    let name = alternatives.first().cloned().unwrap_or_default();
    Self {
      name,
      version: Some(VersionConstraint { operator, version: version.into() }),
      architecture: None,
      alternative_of: Some(alternatives),
    }
  }

  /// Add architecture restriction
  pub fn with_architecture(mut self, arch: Architecture) -> Self {
    self.architecture = Some(arch);
    self
  }

  /// Parse a Debian-style dependency string
  /// Examples: "libc6 (>= 2.28)", "python3 | python3-dev", "libssl1.1 (<< 1.1.2)"
  pub fn parse_deb(dep_str: &str) -> Option<Self> {
    // This is a simplified parser - production code would need a proper parser
    let dep_str = dep_str.trim();

    // Check for alternatives
    if dep_str.contains(" | ") {
      let alternatives: Vec<String> = dep_str.split(" | ").map(|s| s.trim().to_string()).collect();
      return Some(Self::alternatives(alternatives));
    }

    // Parse version constraint
    for op in &["(>=", "<=", ">", "<", "=", "!=", "~", "^"] {
      if dep_str.contains(op) {
        let parts: Vec<&str> = dep_str.split(op).collect();
        if parts.len() == 2 {
          let name = parts[0].trim();
          let version = parts[1].trim_matches(|c| c == '(' || c == ')' || c == ' ').trim();

          let operator = match *op {
            ">=" => VersionOperator::GreaterEqual,
            "<=" => VersionOperator::LessEqual,
            ">" => VersionOperator::GreaterThan,
            "<" => VersionOperator::LessThan,
            "=" => VersionOperator::Equal,
            "!=" => VersionOperator::NotEqual,
            "~" => VersionOperator::Tilde,
            "^" => VersionOperator::Caret,
            _ => return None,
          };

          return Some(Self::versioned(name, operator, version));
        }
      }
    }

    // Simple dependency without version
    Some(Self::simple(dep_str))
  }

  /// Parse an RPM-style dependency string
  /// Examples: "libc.so.6()(64bit)", "openssl >= 1.1.0", "perl(DBI)"
  pub fn parse_rpm(dep_str: &str) -> Option<Self> {
    let dep_str = dep_str.trim();

    // Check for alternatives (RPM uses "or")
    if dep_str.contains(" or ") {
      let alternatives: Vec<String> = dep_str.split(" or ").map(|s| s.trim().to_string()).collect();
      return Some(Self::alternatives(alternatives));
    }

    // Parse version constraint
    let operators = [" >=", " <=", " > ", " < ", " = ", " != "];
    for op in &operators {
      if dep_str.contains(op) {
        let parts: Vec<&str> = dep_str.split(op).collect();
        if parts.len() == 2 {
          let name = parts[0].trim();
          let version = parts[1].trim();

          let operator = match op.trim() {
            ">=" => VersionOperator::GreaterEqual,
            "<=" => VersionOperator::LessEqual,
            ">" => VersionOperator::GreaterThan,
            "<" => VersionOperator::LessThan,
            "=" => VersionOperator::Equal,
            "!=" => VersionOperator::NotEqual,
            _ => return None,
          };

          return Some(Self::versioned(name, operator, version));
        }
      }
    }

    // Simple dependency
    Some(Self::simple(dep_str))
  }

  /// Parse an Arch Linux dependency string
  /// Examples: "glibc>=2.28", "python", "openssl=1.1.1"
  pub fn parse_arch(dep_str: &str) -> Option<Self> {
    let dep_str = dep_str.trim();

    // Check for alternatives (Arch uses |)
    if dep_str.contains('|') {
      let alternatives: Vec<String> = dep_str.split('|').map(|s| s.trim().to_string()).collect();
      return Some(Self::alternatives(alternatives));
    }

    // Parse version constraint (Arch has no spaces)
    let operators = [">=", "<=", ">", "<", "=", "!="];
    for op in &operators {
      if dep_str.contains(op) {
        let parts: Vec<&str> = dep_str.split(op).collect();
        if parts.len() == 2 {
          let name = parts[0].trim();
          let version = parts[1].trim();

          let operator = match *op {
            ">=" => VersionOperator::GreaterEqual,
            "<=" => VersionOperator::LessEqual,
            ">" => VersionOperator::GreaterThan,
            "<" => VersionOperator::LessThan,
            "=" => VersionOperator::Equal,
            "!=" => VersionOperator::NotEqual,
            _ => return None,
          };

          return Some(Self::versioned(name, operator, version));
        }
      }
    }

    // Simple dependency
    Some(Self::simple(dep_str))
  }

  /// Map dependency to target distribution format
  /// This handles common cross-distro dependency names
  pub fn map_to_distro(&self, target: DistroType) -> Self {
    let mapped_name = self.map_name(target);
    Self {
      name: mapped_name,
      version: self.version.clone(),
      architecture: self.architecture.clone(),
      alternative_of: self.alternative_of.clone(),
    }
  }

  /// Map dependency name to target distribution
  fn map_name(&self, target: DistroType) -> String {
    let name = self.name.to_lowercase();
    let target_str = target.as_str();
    
    match target_str {
      "debian" => match name.as_str() {
        "gtk4" => "libgtk-4-1".to_string(),
        "libadwaita" => "libadwaita-1-1".to_string(),
        "gtk3" => "libgtk-3-0".to_string(),
        "gtk" => "libgtk2-0".to_string(),
        "openssl" => "libssl3".to_string(),
        "webkit2gtk" => "libwebkit2gtk-4.1-4".to_string(),
        "libsoup" => "libsoup-3.0".to_string(),
        "glib" => "libglib2.0-0".to_string(),
        "gobject" => "libgobject-2.0-0".to_string(),
        "gio" => "libgio-2.0-0".to_string(),
        "pango" => "libpango-1.0-0".to_string(),
        "cairo" => "libcairo2".to_string(),
        "json-glib" => "libjson-glib-1.0-0".to_string(),
        "sqlite" => "libsqlite3-0".to_string(),
        "webp" => "libwebp7".to_string(),
        "soup" => "libsoup-3.0".to_string(),
        _ => self.name.clone(),
      },
      "rpm" => match name.as_str() {
        "gtk4" => "gtk4".to_string(),
        "libadwaita" => "libadwaita".to_string(),
        "gtk3" => "gtk3".to_string(),
        "gtk" => "gtk2".to_string(),
        "openssl" => "openssl".to_string(),
        "webkit2gtk" => "webkitgtk4.1".to_string(),
        "libsoup" => "libsoup3".to_string(),
        "glib" => "glib2".to_string(),
        "gobject" => "glib2".to_string(),
        "gio" => "glib2".to_string(),
        "pango" => "pango".to_string(),
        "cairo" => "cairo".to_string(),
        "sqlite" => "sqlite".to_string(),
        _ => self.name.clone(),
      },
      "arch" => match name.as_str() {
        "libgtk-4-1" => "gtk4".to_string(),
        "libgtk-3-0" => "gtk3".to_string(),
        "libgtk2-0" => "gtk2".to_string(),
        "libadwaita-1-1" => "libadwaita".to_string(),
        "libssl3" => "openssl".to_string(),
        "libwebkit2gtk-4.1-4" => "webkitgtk4".to_string(),
        "libsoup-3.0" => "libsoup3".to_string(),
        "libglib2.0-0" => "glib2".to_string(),
        "libcairo2" => "cairo".to_string(),
        "libsqlite3-0" => "sqlite".to_string(),
        "libwebp7" => "libwebp".to_string(),
        _ => self.name.clone(),
      },
      _ => self.name.clone(),
    }
  }
}

impl std::fmt::Display for Dependency {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    // Default to Debian format for display
    write!(f, "{}", self.to_deb_format())
  }
}

impl std::fmt::Display for VersionConstraint {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { write!(f, "{} {}", self.operator.to_deb_op(), self.version) }
}

impl std::fmt::Display for VersionOperator {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { write!(f, "{}", self.to_deb_op()) }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Architecture {
  // x86 family
  I386,   // Intel 80386 (32-bit)
  I486,   // Intel 80486
  I586,   // Pentium
  I686,   // Pentium Pro/II/III/4 (32-bit)
  X86x64, // AMD64/Intel 64 (64-bit)

  // ARM family (32-bit)
  Arm,    // Generic ARM
  Armv4,  // ARMv4
  Armv5,  // ARMv5
  Armv6,  // ARMv6 (Raspberry Pi 1)
  Armv7,  // ARMv7 (Raspberry Pi 2)
  Armv7h, // ARMv7 hard-float
  Armv7l, // ARMv7 little-endian

  // ARM family (64-bit)
  Arm64,   // AArch64 (ARMv8-A 64-bit)
  Arm64v8, // ARMv8-A
  Arm64v9, // ARMv9-A

  // RISC-V
  RiscV32, // RV32 (32-bit)
  RiscV64, // RV64 (64-bit)

  // PowerPC
  Ppc,     // PowerPC (32-bit)
  Ppc64,   // PowerPC 64-bit
  Ppc64le, // PowerPC 64-bit little-endian

  // MIPS
  Mips,     // MIPS (32-bit big-endian)
  Mipsel,   // MIPS (32-bit little-endian)
  Mips64,   // MIPS 64-bit
  Mips64el, // MIPS 64-bit little-endian

  // IBM S/390
  S390,  // 31-bit
  S390X, // 64-bit

  // Other architectures
  Sparc,       // SPARC 32-bit
  Sparc64,     // SPARC 64-bit
  Alpha,       // DEC Alpha
  Ia64,        // Intel Itanium
  LoongArch64, // Loongson 64-bit

  // Special
  Any,             // Architecture-independent (noarch)
  Unknown(String), // For custom/unknown architectures
}

impl Default for Architecture {
  fn default() -> Self { Architecture::X86x64 }
}

impl Architecture {
  /// Returns true if this architecture is 64-bit
  pub fn is_64bit(&self) -> bool {
    match self {
      Architecture::X86x64 => true,
      Architecture::Arm64 => true,
      Architecture::Arm64v8 => true,
      Architecture::Arm64v9 => true,
      Architecture::RiscV64 => true,
      Architecture::Ppc64 => true,
      Architecture::Ppc64le => true,
      Architecture::Mips64 => true,
      Architecture::Mips64el => true,
      Architecture::S390X => true,
      Architecture::Sparc64 => true,
      Architecture::Ia64 => true,
      Architecture::LoongArch64 => true,
      _ => false,
    }
  }

  /// Get the architecture string for a specific distribution
  /// Shows the REAL differences between distributions
  pub fn to_distro_string(&self, distro: DistroType) -> String {
    match self {
      // x86 32-bit - BIGGEST DIFFERENCE HERE
      Architecture::I386 | Architecture::I486 | Architecture::I586 | Architecture::I686 => {
        match distro {
          DistroType::Arch => "i686",                        // Arch uses i686
          DistroType::Debian | DistroType::Ubuntu => "i386", // Debian uses i386
          DistroType::RHEL | DistroType::Fedora => "i686",   // RHEL uses i686
          DistroType::OpenSUSE => "i586",                    // openSUSE uses i586!
          DistroType::Gentoo => "x86",                       // Gentoo uses x86
          DistroType::Alpine => "x86",                       // Alpine uses x86
          DistroType::Void => "i686",
          DistroType::NixOS => "i686-linux",
          DistroType::GenericLinux => "i686",
        }
        .to_string()
      }

      // x86 64-bit - mostly the same
      Architecture::X86x64 => {
        match distro {
          DistroType::Debian | DistroType::Ubuntu => "amd64", // ONLY Debian/Ubuntu use amd64
          DistroType::NixOS => "x86_64-linux",                // NixOS adds -linux suffix
          _ => "x86_64",                                      // Everyone else uses x86_64
        }
        .to_string()
      }

      // ARM 32-bit - BIG VARIATIONS
      Architecture::Armv6 => {
        match distro {
          DistroType::Arch => "armv6h",                       // Arch uses armv6h
          DistroType::Debian | DistroType::Ubuntu => "armhf", // Debian uses armhf
          DistroType::RHEL | DistroType::Fedora => "armv6hl", // RHEL uses armv6hl
          DistroType::Gentoo => "armv6j",                     // Gentoo uses armv6j
          DistroType::Alpine => "armv6",                      // Alpine uses armv6
          DistroType::Void => "armv6l",                       // Void uses armv6l
          _ => "armv6",
        }
        .to_string()
      }

      Architecture::Armv7 => {
        match distro {
          DistroType::Arch => "armv7h",                       // Arch uses armv7h
          DistroType::Debian | DistroType::Ubuntu => "armhf", // Debian uses armhf for v7 too
          DistroType::RHEL | DistroType::Fedora => "armv7hl", // RHEL uses armv7hl
          DistroType::Gentoo => "armv7a",                     // Gentoo uses armv7a
          DistroType::Alpine => "armv7",                      // Alpine uses armv7
          DistroType::Void => "armv7l",                       // Void uses armv7l
          DistroType::NixOS => "armv7l-linux",
          _ => "armv7",
        }
        .to_string()
      }

      // ARM 64-bit - slight variations
      Architecture::Arm64 => {
        match distro {
          DistroType::Debian | DistroType::Ubuntu => "arm64", // Debian/Ubuntu use arm64
          DistroType::NixOS => "aarch64-linux",               // NixOS adds -linux
          _ => "aarch64",                                     // Most use aarch64
        }
        .to_string()
      }

      // RISC-V
      Architecture::RiscV64 => match distro {
        DistroType::Debian | DistroType::Ubuntu => "riscv64",
        DistroType::NixOS => "riscv64-linux",
        _ => "riscv64",
      }
      .to_string(),

      // PowerPC
      Architecture::Ppc64le => {
        match distro {
          DistroType::Debian | DistroType::Ubuntu => "ppc64el", // Debian uses ppc64el
          _ => "ppc64le",                                       // Most use ppc64le
        }
        .to_string()
      }

      // Architecture-independent
      Architecture::Any => match distro {
        DistroType::Arch => "any",
        DistroType::Debian | DistroType::Ubuntu => "all",
        DistroType::RHEL | DistroType::Fedora | DistroType::OpenSUSE => "noarch",
        DistroType::Gentoo => "noarch",
        DistroType::Alpine => "noarch",
        DistroType::Void => "noarch",
        DistroType::NixOS => "noarch",
        DistroType::GenericLinux => "any",
      }
      .to_string(),

      // Default for other architectures
      _ => {
        match distro {
          DistroType::Debian | DistroType::Ubuntu => {
            // Debian-specific mappings
            match self {
              Architecture::Mips => "mips".to_string(),
              Architecture::Mipsel => "mipsel".to_string(),
              Architecture::Mips64 => "mips64".to_string(),
              Architecture::Mips64el => "mips64el".to_string(),
              Architecture::S390X => "s390x".to_string(),
              _ => self.to_generic_string(),
            }
          }
          DistroType::NixOS => format!("{}-linux", self.to_generic_string()),
          _ => self.to_generic_string(),
        }
      }
    }
  }

  /// Generic architecture string (most common format)
  pub fn to_generic_string(&self) -> String {
    match self {
      Architecture::I386 | Architecture::I486 | Architecture::I586 | Architecture::I686 => "i686",
      Architecture::X86x64 => "x86_64",
      Architecture::Arm => "arm",
      Architecture::Armv4 => "armv4",
      Architecture::Armv5 => "armv5",
      Architecture::Armv6 => "armv6",
      Architecture::Armv7 => "armv7",
      Architecture::Armv7h => "armv7h",
      Architecture::Armv7l => "armv7l",
      Architecture::Arm64 => "aarch64",
      Architecture::Arm64v8 => "armv8-a",
      Architecture::Arm64v9 => "armv9-a",
      Architecture::RiscV32 => "riscv32",
      Architecture::RiscV64 => "riscv64",
      Architecture::Ppc => "powerpc",
      Architecture::Ppc64 => "ppc64",
      Architecture::Ppc64le => "ppc64le",
      Architecture::Mips => "mips",
      Architecture::Mipsel => "mipsel",
      Architecture::Mips64 => "mips64",
      Architecture::Mips64el => "mips64el",
      Architecture::S390 => "s390",
      Architecture::S390X => "s390x",
      Architecture::Sparc => "sparc",
      Architecture::Sparc64 => "sparc64",
      Architecture::Alpha => "alpha",
      Architecture::Ia64 => "ia64",
      Architecture::LoongArch64 => "loongarch64",
      Architecture::Any => "any",
      Architecture::Unknown(s) => s,
    }
    .to_string()
  }

  /// Returns the GOARCH string for Go cross-compilation
  pub fn to_goarch(&self) -> &str {
    match self {
      Architecture::I386 | Architecture::I486 | Architecture::I586 | Architecture::I686 => "386",
      Architecture::X86x64 => "amd64",
      Architecture::Arm | Architecture::Armv4 | Architecture::Armv5 | Architecture::Armv6 | Architecture::Armv7 | Architecture::Armv7h | Architecture::Armv7l => "arm",
      Architecture::Arm64 | Architecture::Arm64v8 | Architecture::Arm64v9 => "arm64",
      Architecture::RiscV32 => "riscv32",
      Architecture::RiscV64 => "riscv64",
      Architecture::Ppc => "ppc",
      Architecture::Ppc64 => "ppc64",
      Architecture::Ppc64le => "ppc64le",
      Architecture::Mips => "mips",
      Architecture::Mipsel => "mipsle",
      Architecture::Mips64 => "mips64",
      Architecture::Mips64el => "mips64le",
      Architecture::S390 => "s390",
      Architecture::S390X => "s390x",
      Architecture::Sparc => "sparc",
      Architecture::Sparc64 => "sparc64",
      Architecture::Alpha => "alpha",
      Architecture::Ia64 => "ia64",
      Architecture::LoongArch64 => "loong64",
      Architecture::Any => "any",
      Architecture::Unknown(_) => "unknown",
    }
  }

  /// Returns the Rust target triple for this architecture
  pub fn to_rust_target(&self) -> &str {
    match self {
      Architecture::I686 => "i686-unknown-linux-gnu",
      Architecture::X86x64 => "x86_64-unknown-linux-gnu",
      Architecture::Armv7 => "armv7-unknown-linux-gnueabihf",
      Architecture::Arm64 => "aarch64-unknown-linux-gnu",
      Architecture::RiscV64 => "riscv64gc-unknown-linux-gnu",
      Architecture::Ppc64le => "powerpc64le-unknown-linux-gnu",
      Architecture::S390X => "s390x-unknown-linux-gnu",
      _ => "unknown-unknown-linux-gnu",
    }
  }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum MultiArch {
  Same,    // Same architecture only
  Foreign, // Can satisfy dependencies of other arches
  Allowed, // Co-installable with other arches
  #[default]
  No, // No multi-arch support
}

// For MultiArch
impl std::fmt::Display for MultiArch {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    let s = match self {
      MultiArch::Same => "same",
      MultiArch::Foreign => "foreign",
      MultiArch::Allowed => "allowed",
      MultiArch::No => "no",
    };
    write!(f, "{}", s)
  }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum DistroType {
  Arch,
  Debian,
  Ubuntu,
  RHEL,
  Fedora,
  OpenSUSE,
  Gentoo,
  Alpine,
  Void,
  NixOS,
  GenericLinux,
}

impl DistroType {
  /// Convert to lowercase string for mapping
  pub fn as_str(&self) -> &'static str {
    match self {
      DistroType::Arch => "arch",
      DistroType::Debian | DistroType::Ubuntu => "debian",
      DistroType::RHEL | DistroType::Fedora => "rpm",
      DistroType::OpenSUSE => "rpm",
      _ => "generic",
    }
  }
}

/// Check if a package exists in the package manager
pub fn check_package_available(name: &str, distro: DistroType) -> bool {
  use std::process::Command;
  
  let result = match distro {
    DistroType::Arch => Command::new("pacman").args(["-Ss", name]).output(),
    DistroType::Debian | DistroType::Ubuntu => Command::new("apt-cache").args(["search", name]).output(),
    DistroType::Fedora | DistroType::RHEL => Command::new("dnf").args(["search", name]).output(),
    _ => return true, // Skip check for unknown distros
  };
  
  match result {
    Ok(output) => {
      let stdout = String::from_utf8_lossy(&output.stdout);
      // Check if package name appears in search results
      !stdout.lines().filter(|l| l.contains(name)).collect::<Vec<_>>().is_empty()
    }
    Err(_) => false,
  }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Source {
  /// Original source URL or path
  pub url: String,

  /// Destination filename (after download/rename)
  pub filename: Option<String>,

  /// Destination directory relative to build root
  pub dest_dir: Option<PathBuf>,

  /// Type of source
  pub source_type: SourceType,

  /// Integrity checksums (multiple algorithms supported)
  pub checksums: HashMap<HashAlgorithm, String>,

  /// Whether to skip integrity check
  pub skip_checksum: bool,

  /// For VCS sources: branch/tag/commit
  pub vcs_ref: Option<String>,

  /// For VCS sources: specific revision
  pub vcs_revision: Option<String>,

  /// For VCS sources: depth of clone
  pub vcs_depth: Option<usize>,

  /// Whether to extract this source (for archives)
  pub extract: bool,

  /// For patches: strip components when applying
  pub strip_components: Option<usize>,

  /// Apply patch backwards
  pub reverse_patch: bool,

  /// Custom options for source handler
  pub options: HashMap<String, String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum SourceType {
  /// Regular file download (HTTP/HTTPS/FTP)
  File,

  #[default]
  /// Local file or directory
  Local,

  /// Git repository
  Git,

  /// Subversion repository
  Svn,

  /// Mercurial repository
  Hg,

  /// Bazaar repository
  Bzr,

  /// CVS repository
  Cvs,

  /// Arch Linux specific: patch file
  Patch,

  /// Arch Linux specific: use system package
  UsePackage(String),

  /// Generic archive that needs extraction
  Archive(ArchiveFormat),
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ArchiveFormat {
  Tar,      // .tar
  TarGz,    // .tar.gz, .tgz
  TarBz2,   // .tar.bz2, .tbz2
  TarXz,    // .tar.xz, .txz
  TarZst,   // .tar.zst, .tzst
  Zip,      // .zip
  SevenZip, // .7z
  Rar,      // .rar
  Gz,       // .gz (single file)
  Bz2,      // .bz2 (single file)
  Xz,       // .xz (single file)
  Zst,      // .zst (single file)
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum HashAlgorithm {
  Md5,
  Sha1,
  Sha224,
  Sha256,
  Sha384,
  Sha512,
  Blake2b,
  Blake3,
}

impl Source {
  /// Create a new file source
  pub fn file(url: impl Into<String>) -> Self {
    Self {
      url: url.into(),
      filename: None,
      dest_dir: None,
      source_type: SourceType::File,
      checksums: HashMap::new(),
      skip_checksum: false,
      vcs_ref: None,
      vcs_revision: None,
      vcs_depth: None,
      extract: true,
      strip_components: None,
      reverse_patch: false,
      options: HashMap::new(),
    }
  }

  /// Create a new git source
  pub fn git(repo_url: impl Into<String>, branch: impl Into<String>) -> Self {
    Self {
      url: repo_url.into(),
      filename: None,
      dest_dir: None,
      source_type: SourceType::Git,
      checksums: HashMap::new(),
      skip_checksum: true, // VCS sources typically skip checksums
      vcs_ref: Some(branch.into()),
      vcs_revision: None,
      vcs_depth: None,
      extract: true,
      strip_components: None,
      reverse_patch: false,
      options: HashMap::new(),
    }
  }

  /// Create a patch source
  pub fn patch(patch_file: impl Into<String>) -> Self {
    Self {
      url: patch_file.into(),
      filename: None,
      dest_dir: None,
      source_type: SourceType::Patch,
      checksums: HashMap::new(),
      skip_checksum: false,
      vcs_ref: None,
      vcs_revision: None,
      vcs_depth: None,
      extract: false,
      strip_components: Some(1),
      reverse_patch: false,
      options: HashMap::new(),
    }
  }

  /// Add a checksum for this source
  pub fn with_checksum(mut self, algo: HashAlgorithm, hash: impl Into<String>) -> Self {
    self.checksums.insert(algo, hash.into());
    self
  }

  /// Skip checksum verification (use with caution!)
  pub fn skip_checksum(mut self) -> Self {
    self.skip_checksum = true;
    self
  }

  /// Set custom destination filename
  pub fn with_filename(mut self, filename: impl Into<String>) -> Self {
    self.filename = Some(filename.into());
    self
  }

  /// Don't extract this source (keep as-is)
  pub fn no_extract(mut self) -> Self {
    self.extract = false;
    self
  }

  /// Get the effective filename (either custom or derived from URL)
  pub fn effective_filename(&self) -> String {
    if let Some(ref name) = self.filename {
      name.clone()
    } else {
      // Extract filename from URL
      self.url.split('/').last().unwrap_or("source").to_string()
    }
  }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BuildScript {
  /// Raw script content
  pub content: String,

  /// Script language (bash, sh, python, etc.)
  pub language: ScriptLanguage,

  /// Environment variables to set
  pub environment: HashMap<String, String>,

  /// Working directory (relative to build root)
  pub working_dir: Option<PathBuf>,

  /// Whether to run with fakeroot (for package creation)
  pub use_fakeroot: bool,

  /// Whether script can be skipped
  pub optional: bool,

  /// Custom function/phases
  pub phases: HashMap<BuildPhase, String>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum ScriptLanguage {
  Bash,
  Sh,
  Python,
  Perl,
  Ruby,
  Lua,
  Custom(String),
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum BuildPhase {
  /// Source preparation (patching, etc.)
  Prepare,

  /// Build phase (compile)
  Build,

  /// Check phase (run tests)
  Check,

  /// Package phase (install to pkgdir)
  Package,

  /// Clean phase
  Clean,

  /// Custom phase
  Custom(String),
}

impl Default for BuildScript {
  fn default() -> Self {
    Self {
      content: String::new(),
      language: ScriptLanguage::Bash,
      environment: HashMap::new(),
      working_dir: None,
      use_fakeroot: true,
      optional: false,
      phases: HashMap::new(),
    }
  }
}

impl BuildScript {
  /// Create a new bash build script
  pub fn bash(content: impl Into<String>) -> Self { Self { content: content.into(), language: ScriptLanguage::Bash, ..Default::default() } }

  /// Create from shell commands
  pub fn from_commands(commands: Vec<String>) -> Self {
    let content = commands.join("\n");
    Self::bash(content)
  }

  /// Add environment variable
  pub fn with_env(mut self, key: impl Into<String>, value: impl Into<String>) -> Self {
    self.environment.insert(key.into(), value.into());
    self
  }

  /// Set working directory
  pub fn with_working_dir(mut self, dir: impl Into<PathBuf>) -> Self {
    self.working_dir = Some(dir.into());
    self
  }

  /// Add a build phase
  pub fn with_phase(mut self, phase: BuildPhase, script: impl Into<String>) -> Self {
    self.phases.insert(phase, script.into());
    self
  }

  /// Run with fakeroot (default: true)
  pub fn with_fakeroot(mut self, use_fakeroot: bool) -> Self {
    self.use_fakeroot = use_fakeroot;
    self
  }

  /// Get script for specific phase, falling back to main content
  pub fn get_phase_script(&self, phase: &BuildPhase) -> Option<&String> { self.phases.get(phase) }

  /// Render script with environment variables
  pub fn render(&self) -> String {
    let mut script = String::new();

    // Add shebang
    script.push_str(&format!("#!/usr/bin/env {}\n\n", self.language.to_shebang()));

    // Add environment variables
    for (key, value) in &self.environment {
      script.push_str(&format!("export {}={}\n", key, shell_escape(value)));
    }

    if !self.environment.is_empty() {
      script.push('\n');
    }

    // Change directory if specified
    if let Some(dir) = &self.working_dir {
      script.push_str(&format!("cd {}\n\n", dir.display()));
    }

    // Main script content
    script.push_str(&self.content);

    script
  }
}

impl ScriptLanguage {
  fn to_shebang(&self) -> &str {
    match self {
      ScriptLanguage::Bash => "bash",
      ScriptLanguage::Sh => "sh",
      ScriptLanguage::Python => "python3",
      ScriptLanguage::Perl => "perl",
      ScriptLanguage::Ruby => "ruby",
      ScriptLanguage::Lua => "lua",
      ScriptLanguage::Custom(s) => s,
    }
  }
}

pub fn shell_escape(s: &str) -> String { if s.contains(|c: char| c.is_whitespace() || c == '\'' || c == '"') { format!("'{}'", s.replace('\'', "'\\''")) } else { s.to_string() } }

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InstallScript {
  /// Pre-install script (runs before package installation)
  pub pre_install: Option<String>,

  /// Post-install script (runs after package installation)
  pub post_install: Option<String>,

  /// Pre-upgrade script (runs before upgrade)
  pub pre_upgrade: Option<String>,

  /// Post-upgrade script (runs after upgrade)
  pub post_upgrade: Option<String>,

  /// Pre-remove script (runs before removal)
  pub pre_remove: Option<String>,

  /// Post-remove script (runs after removal)
  pub post_remove: Option<String>,

  /// Script language
  pub language: ScriptLanguage,
}

impl Default for InstallScript {
  fn default() -> Self {
    Self {
      pre_install: None,
      post_install: None,
      pre_upgrade: None,
      post_upgrade: None,
      pre_remove: None,
      post_remove: None,
      language: ScriptLanguage::Bash,
    }
  }
}

impl InstallScript {
  /// Create from Arch Linux .install file content
  pub fn from_arch_install(content: &str) -> Self {
    let mut script = Self::default();

    // Parse Arch's .install file format
    // Functions: pre_install(), post_install(), pre_upgrade(), post_upgrade(), pre_remove(), post_remove()
    script.pre_install = Self::extract_function(content, "pre_install");
    script.post_install = Self::extract_function(content, "post_install");
    script.pre_upgrade = Self::extract_function(content, "pre_upgrade");
    script.post_upgrade = Self::extract_function(content, "post_upgrade");
    script.pre_remove = Self::extract_function(content, "pre_remove");
    script.post_remove = Self::extract_function(content, "post_remove");

    script
  }

  fn extract_function(content: &str, func_name: &str) -> Option<String> {
    let pattern = format!(r"{}\(\)\s*{{", func_name);
    // Simple extraction logic (would need proper parsing in production)
    if content.contains(&pattern) { Some(format!("{}() {{\n    # Auto-generated from Arch .install\n}}\n", func_name)) } else { None }
  }

  /// Set pre-install script
  pub fn pre_install(mut self, script: impl Into<String>) -> Self {
    self.pre_install = Some(script.into());
    self
  }

  /// Set post-install script
  pub fn post_install(mut self, script: impl Into<String>) -> Self {
    self.post_install = Some(script.into());
    self
  }

  /// Render to Debian maintainer script format
  pub fn to_debian_format(&self, script_type: DebianScriptType) -> Option<String> {
    let content = match script_type {
      DebianScriptType::PreInst => &self.pre_install,
      DebianScriptType::PostInst => &self.post_install,
      DebianScriptType::PreRm => &self.pre_remove,
      DebianScriptType::PostRm => &self.post_remove,
    };

    content.as_ref().map(|script| format!("#!/bin/sh\nset -e\n\n{}", script))
  }

  /// Render to RPM scriptlet format
  pub fn to_rpm_format(&self, scriptlet: RpmScriptlet) -> Option<String> {
    match scriptlet {
      RpmScriptlet::PreInstall => self.pre_install.clone(),
      RpmScriptlet::PostInstall => self.post_install.clone(),
      RpmScriptlet::PreUninstall => self.pre_remove.clone(),
      RpmScriptlet::PostUninstall => self.post_remove.clone(),
    }
  }
}

pub enum DebianScriptType {
  PreInst,
  PostInst,
  PreRm,
  PostRm,
}

pub enum RpmScriptlet {
  PreInstall,
  PostInstall,
  PreUninstall,
  PostUninstall,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PackageFile {
  /// Source path (in build system)
  pub source: PathBuf,

  /// Destination path (in package)
  pub destination: PathBuf,

  /// File permissions (Unix octal)
  pub mode: Option<u32>,

  /// Owner username
  pub owner: Option<String>,

  /// Group name
  pub group: Option<String>,

  /// Whether this file is a config file
  pub config_file: bool,

  /// Whether this file is a documentation file
  pub doc_file: bool,

  /// Whether this file is a license file
  pub license_file: bool,

  /// Whether this file is executable
  pub executable: bool,

  /// Whether this file is a symlink
  pub symlink: Option<PathBuf>,

  /// File type (for validation)
  pub file_type: PackageFileType,

  /// Special handling flags
  pub flags: Vec<PackageFileFlag>,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum PackageFileType {
  Regular,
  Directory,
  Symlink,
  Device,
  Fifo,
  Socket,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum PackageFileFlag {
  /// Don't strip this file
  NoStrip,

  /// Don't compress this file
  NoCompress,

  /// Back up this file during upgrade
  Backup,

  /// Replace during upgrade even if modified
  Force,

  /// File should be processed by mime database
  MimeInfo,

  /// File should be processed by info page system
  InfoPage,

  /// File should be processed by manual page system
  ManPage,

  /// File should be processed by desktop database
  DesktopDatabase,

  /// File should be processed by icon cache
  IconCache,
}

impl PackageFile {
  /// Create a new regular file
  pub fn new(source: impl Into<PathBuf>, destination: impl Into<PathBuf>) -> Self {
    Self {
      source: source.into(),
      destination: destination.into(),
      mode: None,
      owner: None,
      group: None,
      config_file: false,
      doc_file: false,
      license_file: false,
      executable: false,
      symlink: None,
      file_type: PackageFileType::Regular,
      flags: Vec::new(),
    }
  }

  /// Create a symlink
  pub fn symlink(target: impl Into<PathBuf>, link_path: impl Into<PathBuf>) -> Self {
    Self {
      source: PathBuf::new(),
      destination: link_path.into(),
      mode: Some(0o777),
      owner: None,
      group: None,
      config_file: false,
      doc_file: false,
      license_file: false,
      executable: false,
      symlink: Some(target.into()),
      file_type: PackageFileType::Symlink,
      flags: Vec::new(),
    }
  }

  /// Create a config file
  pub fn config_file(source: impl Into<PathBuf>, destination: impl Into<PathBuf>) -> Self {
    let mut file = Self::new(source, destination);
    file.config_file = true;
    file.flags.push(PackageFileFlag::Backup);
    file
  }

  /// Set file permissions
  pub fn with_mode(mut self, mode: u32) -> Self {
    self.mode = Some(mode);
    self
  }

  /// Set ownership
  pub fn with_owner(mut self, owner: impl Into<String>, group: impl Into<String>) -> Self {
    self.owner = Some(owner.into());
    self.group = Some(group.into());
    self
  }

  /// Mark as executable
  pub fn executable(mut self) -> Self {
    self.executable = true;
    self.mode = Some(0o755);
    self
  }

  /// Mark as documentation
  pub fn documentation(mut self) -> Self {
    self.doc_file = true;
    self
  }

  /// Add a flag
  pub fn with_flag(mut self, flag: PackageFileFlag) -> Self {
    self.flags.push(flag);
    self
  }

  /// Get the effective mode (with defaults)
  pub fn effective_mode(&self) -> u32 {
    if let Some(mode) = self.mode {
      mode
    } else if self.executable {
      0o755
    } else if self.config_file {
      0o644
    } else {
      0o644
    }
  }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PackageDir {
  /// Directory path in package
  pub path: PathBuf,

  /// Directory permissions
  pub mode: Option<u32>,

  /// Owner username
  pub owner: Option<String>,

  /// Group name
  pub group: Option<String>,

  /// Whether to create this directory if missing
  pub create: bool,

  /// Whether to remove this directory on uninstall
  pub remove_on_uninstall: bool,

  /// Whether this is a configuration directory
  pub config_dir: bool,

  /// Files to include from this directory (glob patterns)
  pub include_patterns: Vec<String>,

  /// Files to exclude from this directory (glob patterns)
  pub exclude_patterns: Vec<String>,

  /// Recursively include subdirectories
  pub recursive: bool,

  /// Directory type
  pub dir_type: PackageDirType,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum PackageDirType {
  /// Standard directory
  Normal,

  /// System configuration directory (/etc)
  Config,

  /// Documentation directory (/usr/share/doc)
  Doc,

  /// License directory (/usr/share/licenses)
  License,

  /// Data directory (/usr/share)
  Data,

  /// Binary directory (/usr/bin)
  Bin,

  /// Library directory (/usr/lib)
  Lib,

  /// Include directory (/usr/include)
  Include,

  /// Man page directory (/usr/share/man)
  Man,

  /// Info page directory (/usr/share/info)
  Info,

  /// Systemd directory (/usr/lib/systemd)
  Systemd,

  /// Temporary directory (/tmp)
  Temp,

  /// Variable directory (/var)
  Var,

  /// Cache directory (/var/cache)
  Cache,

  /// Log directory (/var/log)
  Log,

  /// Run directory (/run)
  Run,
}

impl PackageDir {
  /// Create a new package directory
  pub fn new(path: impl Into<PathBuf>) -> Self {
    Self {
      path: path.into(),
      mode: None,
      owner: None,
      group: None,
      create: true,
      remove_on_uninstall: true,
      config_dir: false,
      include_patterns: Vec::new(),
      exclude_patterns: Vec::new(),
      recursive: true,
      dir_type: PackageDirType::Normal,
    }
  }

  /// Create a configuration directory
  pub fn config_dir(path: impl Into<PathBuf>) -> Self {
    let mut dir = Self::new(path);
    dir.config_dir = true;
    dir.dir_type = PackageDirType::Config;
    dir.mode = Some(0o755);
    dir
  }

  /// Set directory permissions
  pub fn with_mode(mut self, mode: u32) -> Self {
    self.mode = Some(mode);
    self
  }

  /// Set ownership
  pub fn with_owner(mut self, owner: impl Into<String>, group: impl Into<String>) -> Self {
    self.owner = Some(owner.into());
    self.group = Some(group.into());
    self
  }

  /// Don't remove on uninstall (preserve user data)
  pub fn preserve_on_uninstall(mut self) -> Self {
    self.remove_on_uninstall = false;
    self
  }

  /// Add include pattern
  pub fn include(mut self, pattern: impl Into<String>) -> Self {
    self.include_patterns.push(pattern.into());
    self
  }

  /// Add exclude pattern
  pub fn exclude(mut self, pattern: impl Into<String>) -> Self {
    self.exclude_patterns.push(pattern.into());
    self
  }

  /// Don't recurse into subdirectories
  pub fn no_recurse(mut self) -> Self {
    self.recursive = false;
    self
  }

  /// Get effective mode with defaults based on directory type
  pub fn effective_mode(&self) -> u32 {
    if let Some(mode) = self.mode {
      mode
    } else {
      match self.dir_type {
        PackageDirType::Config | PackageDirType::Normal => 0o755,
        PackageDirType::Doc | PackageDirType::License => 0o755,
        PackageDirType::Data => 0o755,
        PackageDirType::Bin => 0o755,
        PackageDirType::Lib => 0o755,
        PackageDirType::Include => 0o755,
        PackageDirType::Man | PackageDirType::Info => 0o755,
        PackageDirType::Systemd => 0o755,
        PackageDirType::Temp => 0o1777,
        PackageDirType::Var => 0o755,
        PackageDirType::Cache => 0o755,
        PackageDirType::Log => 0o755,
        PackageDirType::Run => 0o755,
      }
    }
  }

  /// Get standard system users for this directory type
  pub fn default_owner(&self) -> (&'static str, &'static str) {
    match self.dir_type {
      PackageDirType::Config => ("root", "root"),
      PackageDirType::Bin => ("root", "root"),
      PackageDirType::Lib => ("root", "root"),
      PackageDirType::Include => ("root", "root"),
      PackageDirType::Systemd => ("root", "root"),
      PackageDirType::Temp => ("root", "root"),
      PackageDirType::Var => ("root", "root"),
      PackageDirType::Cache => ("root", "root"),
      PackageDirType::Log => ("root", "root"),
      PackageDirType::Run => ("root", "root"),
      _ => ("root", "root"),
    }
  }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MaintainerScript {
  /// Script name/identifier
  pub name: String,

  /// Script content
  pub content: String,

  /// Script type
  pub script_type: MaintainerScriptType,

  /// Parameters to pass to script
  pub parameters: Vec<String>,

  /// Script language
  pub language: ScriptLanguage,

  /// Whether script is required (failure aborts operation)
  pub required: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub enum MaintainerScriptType {
  /// Debian: preinst - runs before package installation
  DebianPreInst,
  /// Debian: postinst - runs after package installation
  DebianPostInst,
  /// Debian: prerm - runs before package removal
  DebianPreRm,
  /// Debian: postrm - runs after package removal
  DebianPostRm,

  /// RPM: %pre - pre-install scriptlet
  RpmPre,
  /// RPM: %post - post-install scriptlet
  RpmPost,
  /// RPM: %preun - pre-uninstall scriptlet
  RpmPreUn,
  /// RPM: %postun - post-uninstall scriptlet
  RpmPostUn,
  /// RPM: %verifyscript - verification scriptlet
  RpmVerify,

  /// Arch: .install script functions
  ArchInstall,
}

impl MaintainerScript {
  /// Create a new maintainer script
  pub fn new(name: impl Into<String>, script_type: MaintainerScriptType, content: impl Into<String>) -> Self {
    Self {
      name: name.into(),
      content: content.into(),
      script_type,
      parameters: Vec::new(),
      language: ScriptLanguage::Bash,
      required: true,
    }
  }

  /// Debian preinst script template
  pub fn debian_preinst(package_name: &str) -> Self {
    let content = format!(
      r#"#!/bin/sh
set -e

case "$1" in
    install|upgrade)
        # Pre-installation tasks
        ;;
    abort-upgrade)
        ;;
    *)
        echo "preinst called with unknown argument: $1" >&2
        exit 1
        ;;
esac

#DEBHELPER#

exit 0
"#
    );

    Self::new(format!("{}.preinst", package_name), MaintainerScriptType::DebianPreInst, content)
  }

  /// Debian postinst script template
  pub fn debian_postinst(package_name: &str) -> Self {
    let content = format!(
      r#"#!/bin/sh
set -e

case "$1" in
    configure)
        # Post-installation tasks
        ;;
    abort-upgrade|abort-remove|abort-deconfigure)
        ;;
    *)
        echo "postinst called with unknown argument: $1" >&2
        exit 1
        ;;
esac

#DEBHELPER#

exit 0
"#
    );

    Self::new(format!("{}.postinst", package_name), MaintainerScriptType::DebianPostInst, content)
  }

  /// RPM %post script template
  pub fn rpm_post(package_name: &str) -> Self {
    let content = format!(
      r#"%post {package_name}
if [ $1 -eq 1 ] ; then
    # First time installation
    :
fi

if [ $1 -ge 1 ] ; then
    # Upgrade
    :
fi

exit 0
"#
    );

    Self::new(format!("{}-post", package_name), MaintainerScriptType::RpmPost, content)
  }

  /// Add a parameter
  pub fn with_parameter(mut self, param: impl Into<String>) -> Self {
    self.parameters.push(param.into());
    self
  }

  /// Set as optional (failure doesn't abort)
  pub fn optional(mut self) -> Self {
    self.required = false;
    self
  }

  /// Render the script
  pub fn render(&self) -> String {
    let mut script = String::new();

    // Add shebang if not already present
    if !self.content.starts_with("#!") {
      script.push_str(&format!("#!/usr/bin/env {}\n", self.language.to_shebang()));
      script.push_str("set -e\n\n");
    }

    script.push_str(&self.content);

    // Add newline at end
    if !script.ends_with('\n') {
      script.push('\n');
    }

    script
  }
}

#[derive(Debug, Clone, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
pub enum Licence {
  #[default]
  // GNU Licenses
  GPL, // Generic GPL (version unspecified)
  GPL1,     // GPL version 1
  GPL2,     // GPL version 2
  GPL3,     // GPL version 3
  GPL1Plus, // GPLv1 or later
  GPL2Plus, // GPLv2 or later
  GPL3Plus, // GPLv3 or later

  LGPL,        // Generic LGPL
  LGPL2,       // LGPL version 2
  LGPL2_1,     // LGPL version 2.1
  LGPL3,       // LGPL version 3
  LGPL2Plus,   // LGPLv2 or later
  LGPL2_1Plus, // LGPLv2.1 or later
  LGPL3Plus,   // LGPLv3 or later

  AGPL,      // GNU Affero GPL
  AGPL3,     // AGPL version 3
  AGPL3Plus, // AGPLv3 or later

  GFDL,    // GNU Free Documentation License
  GFDL1_1, // GFDL 1.1
  GFDL1_2, // GFDL 1.2
  GFDL1_3, // GFDL 1.3

  // BSD Licenses
  BSD,     // Generic BSD (2-clause)
  BSD2,    // BSD 2-Clause (Simplified)
  BSD3,    // BSD 3-Clause (Revised)
  BSD4,    // BSD 4-Clause (Original)
  BSDZero, // BSD Zero-Clause

  // MIT/X11
  MIT,  // MIT License
  MIT0, // MIT No Attribution
  X11,  // X11 License

  // Apache
  Apache1,   // Apache License 1.0
  Apache1_1, // Apache License 1.1
  Apache2,   // Apache License 2.0

  // MPL
  MPL1,   // Mozilla Public License 1.0
  MPL1_1, // Mozilla Public License 1.1
  MPL2,   // Mozilla Public License 2.0

  // Creative Commons
  CC0,         // CC0 1.0 Universal
  CC_BY,       // CC Attribution
  CC_BY_SA,    // CC Attribution-ShareAlike
  CC_BY_ND,    // CC Attribution-NoDerivs
  CC_BY_NC,    // CC Attribution-NonCommercial
  CC_BY_NC_SA, // CC Attribution-NonCommercial-ShareAlike
  CC_BY_NC_ND, // CC Attribution-NonCommercial-NoDerivs

  // Other Open Source
  Artistic,  // Artistic License
  Artistic2, // Artistic License 2.0
  ISC,       // ISC License
  Zlib,      // Zlib/libpng License
  ZPL,       // Zope Public License
  Python,    // Python Software Foundation License
  Ruby,      // Ruby License
  Perl,      // Perl Artistic License
  PHP3,      // PHP License 3.0
  PHP3_01,   // PHP License 3.01
  WTFPL,     // Do What The Fuck You Want To Public License
  Unlicense, // The Unlicense

  // Commercial/Proprietary
  Commercial,  // Commercial license
  Proprietary, // Proprietary (all rights reserved)
  Shareware,   // Shareware
  Freeware,    // Freeware (but not open source)
  Demo,        // Demo version

  // Public Domain
  PublicDomain, // Public domain

  // Other Common
  OpenSSL,   // OpenSSL License
  Sleepycat, // Sleepycat License (Berkeley DB)
  Boost,     // Boost Software License
  Eclipse,   // Eclipse Public License
  EPL1,      // Eclipse Public License 1.0
  EPL2,      // Eclipse Public License 2.0
  CDDL,      // Common Development and Distribution License
  CDDL1,     // CDDL 1.0
  CDDL1_1,   // CDDL 1.1

  // Custom/Unknown
  Custom(String), // Custom license text or identifier
  Unknown,        // Unknown license
}

impl std::str::FromStr for Licence {
  type Err = String;

  fn from_str(s: &str) -> Result<Self, Self::Err> {
    let s_lower = s.to_lowercase();
    let s_trimmed = s.trim();

    // Handle custom licenses (anything with "custom:" prefix)
    if let Some(custom) = s_trimmed.strip_prefix("custom:") {
      return Ok(Licence::Custom(custom.to_string()));
    }

    match s_trimmed {
      // GNU Licenses
      "GPL" | "gpl" => Ok(Licence::GPL),
      "GPL1" | "gpl1" | "GPL-1.0" | "GPL-1.0-only" => Ok(Licence::GPL1),
      "GPL2" | "gpl2" | "GPL-2.0" | "GPL-2.0-only" => Ok(Licence::GPL2),
      "GPL3" | "gpl3" | "GPL-3.0" | "GPL-3.0-only" => Ok(Licence::GPL3),
      "GPL+" | "gpl+" | "GPL-1.0-or-later" => Ok(Licence::GPL1Plus),
      "GPL2+" | "gpl2+" | "GPL-2.0-or-later" => Ok(Licence::GPL2Plus),
      "GPL3+" | "gpl3+" | "GPL-3.0-or-later" => Ok(Licence::GPL3Plus),

      // LGPL Licenses
      "LGPL" | "lgpl" => Ok(Licence::LGPL),
      "LGPL2" | "lgpl2" | "LGPL-2.0" | "LGPL-2.0-only" => Ok(Licence::LGPL2),
      "LGPL2.1" | "lgpl2.1" | "LGPL-2.1" | "LGPL-2.1-only" => Ok(Licence::LGPL2_1),
      "LGPL3" | "lgpl3" | "LGPL-3.0" | "LGPL-3.0-only" => Ok(Licence::LGPL3),
      "LGPL2+" | "lgpl2+" | "LGPL-2.0-or-later" => Ok(Licence::LGPL2Plus),
      "LGPL2.1+" | "lgpl2.1+" | "LGPL-2.1-or-later" => Ok(Licence::LGPL2_1Plus),
      "LGPL3+" | "lgpl3+" | "LGPL-3.0-or-later" => Ok(Licence::LGPL3Plus),

      // AGPL Licenses
      "AGPL" | "agpl" => Ok(Licence::AGPL),
      "AGPL3" | "agpl3" | "AGPL-3.0" | "AGPL-3.0-only" => Ok(Licence::AGPL3),
      "AGPL3+" | "agpl3+" | "AGPL-3.0-or-later" => Ok(Licence::AGPL3Plus),

      // GFDL Licenses
      "GFDL" | "gfdl" => Ok(Licence::GFDL),
      "GFDL1.1" | "gfdl1.1" | "GFDL-1.1" | "GFDL-1.1-only" => Ok(Licence::GFDL1_1),
      "GFDL1.2" | "gfdl1.2" | "GFDL-1.2" | "GFDL-1.2-only" => Ok(Licence::GFDL1_2),
      "GFDL1.3" | "gfdl1.3" | "GFDL-1.3" | "GFDL-1.3-only" => Ok(Licence::GFDL1_3),

      // BSD Licenses
      "BSD" | "bsd" => Ok(Licence::BSD),
      "BSD2" | "bsd2" | "BSD-2-Clause" | "BSD-2" => Ok(Licence::BSD2),
      "BSD3" | "bsd3" | "BSD-3-Clause" | "BSD-3" => Ok(Licence::BSD3),
      "BSD4" | "bsd4" | "BSD-4-Clause" | "BSD-4" => Ok(Licence::BSD4),
      "0BSD" | "bsd0" | "BSD-Zero" | "BSD-0-Clause" => Ok(Licence::BSDZero),

      // MIT/X11
      "MIT" | "mit" => Ok(Licence::MIT),
      "MIT0" | "mit0" | "MIT-0" | "MIT No Attribution" => Ok(Licence::MIT0),
      "X11" | "x11" => Ok(Licence::X11),

      // Apache
      "Apache1.0" | "apache1.0" | "Apache-1.0" => Ok(Licence::Apache1),
      "Apache1.1" | "apache1.1" | "Apache-1.1" => Ok(Licence::Apache1_1),
      "Apache2.0" | "apache2.0" | "Apache-2.0" | "Apache2" | "apache2" => Ok(Licence::Apache2),

      // MPL
      "MPL1.0" | "mpl1.0" | "MPL-1.0" => Ok(Licence::MPL1),
      "MPL1.1" | "mpl1.1" | "MPL-1.1" => Ok(Licence::MPL1_1),
      "MPL2.0" | "mpl2.0" | "MPL-2.0" | "MPL2" | "mpl2" => Ok(Licence::MPL2),

      // Creative Commons
      "CC0" | "cc0" | "CC0-1.0" => Ok(Licence::CC0),
      "CC-BY" | "cc-by" | "CC-BY-1.0" | "CC-BY-2.0" | "CC-BY-3.0" | "CC-BY-4.0" => Ok(Licence::CC_BY),
      "CC-BY-SA" | "cc-by-sa" | "CC-BY-SA-1.0" | "CC-BY-SA-2.0" | "CC-BY-SA-3.0" | "CC-BY-SA-4.0" => Ok(Licence::CC_BY_SA),
      "CC-BY-ND" | "cc-by-nd" | "CC-BY-ND-1.0" | "CC-BY-ND-2.0" | "CC-BY-ND-3.0" | "CC-BY-ND-4.0" => Ok(Licence::CC_BY_ND),
      "CC-BY-NC" | "cc-by-nc" | "CC-BY-NC-1.0" | "CC-BY-NC-2.0" | "CC-BY-NC-3.0" | "CC-BY-NC-4.0" => Ok(Licence::CC_BY_NC),
      "CC-BY-NC-SA" | "cc-by-nc-sa" | "CC-BY-NC-SA-1.0" | "CC-BY-NC-SA-2.0" | "CC-BY-NC-SA-3.0" | "CC-BY-NC-SA-4.0" => Ok(Licence::CC_BY_NC_SA),
      "CC-BY-NC-ND" | "cc-by-nc-nd" | "CC-BY-NC-ND-1.0" | "CC-BY-NC-ND-2.0" | "CC-BY-NC-ND-3.0" | "CC-BY-NC-ND-4.0" => Ok(Licence::CC_BY_NC_ND),

      // Other Open Source
      "Artistic" | "artistic" => Ok(Licence::Artistic),
      "Artistic2.0" | "artistic2.0" | "Artistic-2.0" => Ok(Licence::Artistic2),
      "ISC" | "isc" => Ok(Licence::ISC),
      "Zlib" | "zlib" => Ok(Licence::Zlib),
      "ZPL" | "zpl" | "ZPL-2.0" | "Zope" => Ok(Licence::ZPL),
      "PSF" | "psf" | "Python" | "python" | "Python-2.0" => Ok(Licence::Python),
      "Ruby" | "ruby" | "Ruby-1.8" | "Ruby-1.9" => Ok(Licence::Ruby),
      "PerlArtistic" | "perlartistic" | "Artistic-Perl" => Ok(Licence::Perl),
      "PHP3" | "php3" | "PHP-3.0" => Ok(Licence::PHP3),
      "PHP3.01" | "php3.01" | "PHP-3.01" => Ok(Licence::PHP3_01),
      "WTFPL" | "wtfpl" | "WTFPL-2.0" => Ok(Licence::WTFPL),
      "Unlicense" | "unlicense" => Ok(Licence::Unlicense),

      // Commercial/Proprietary
      "Commercial" | "commercial" => Ok(Licence::Commercial),
      "Proprietary" | "proprietary" => Ok(Licence::Proprietary),
      "Shareware" | "shareware" => Ok(Licence::Shareware),
      "Freeware" | "freeware" => Ok(Licence::Freeware),
      "Demo" | "demo" => Ok(Licence::Demo),

      // Public Domain
      "PublicDomain" | "publicdomain" | "Public Domain" | "public domain" => Ok(Licence::PublicDomain),

      // Other Common
      "OpenSSL" | "openssl" | "OpenSSL License" => Ok(Licence::OpenSSL),
      "Sleepycat" | "sleepycat" | "Berkeley DB" => Ok(Licence::Sleepycat),
      "Boost" | "boost" | "BSL-1.0" => Ok(Licence::Boost),
      "EPL" | "epl" | "Eclipse" | "eclipse" => Ok(Licence::Eclipse),
      "EPL1.0" | "epl1.0" | "EPL-1.0" => Ok(Licence::EPL1),
      "EPL2.0" | "epl2.0" | "EPL-2.0" => Ok(Licence::EPL2),
      "CDDL" | "cddl" => Ok(Licence::CDDL),
      "CDDL1.0" | "cddl1.0" | "CDDL-1.0" => Ok(Licence::CDDL1),
      "CDDL1.1" | "cddl1.1" | "CDDL-1.1" => Ok(Licence::CDDL1_1),

      // Unknown
      "unknown" | "Unknown" | "UNKNOWN" => Ok(Licence::Unknown),

      // Handle any other string as Custom
      _ => Ok(Licence::Custom(s_trimmed.to_string())),
    }
  }
}

impl std::fmt::Display for Licence {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    let s = match self {
      // GNU Licenses
      Self::GPL => "GPL",
      Self::GPL1 => "GPL1",
      Self::GPL2 => "GPL2",
      Self::GPL3 => "GPL3",
      Self::GPL1Plus => "GPL+",
      Self::GPL2Plus => "GPL2+",
      Self::GPL3Plus => "GPL3+",

      Self::LGPL => "LGPL",
      Self::LGPL2 => "LGPL2",
      Self::LGPL2_1 => "LGPL2.1",
      Self::LGPL3 => "LGPL3",
      Self::LGPL2Plus => "LGPL2+",
      Self::LGPL2_1Plus => "LGPL2.1+",
      Self::LGPL3Plus => "LGPL3+",

      Self::AGPL => "AGPL",
      Self::AGPL3 => "AGPL3",
      Self::AGPL3Plus => "AGPL3+",

      Self::GFDL => "GFDL",
      Self::GFDL1_1 => "GFDL1.1",
      Self::GFDL1_2 => "GFDL1.2",
      Self::GFDL1_3 => "GFDL1.3",

      // BSD Licenses
      Self::BSD => "BSD",
      Self::BSD2 => "BSD2",
      Self::BSD3 => "BSD3",
      Self::BSD4 => "BSD4",
      Self::BSDZero => "0BSD",

      // MIT/X11
      Self::MIT => "MIT",
      Self::MIT0 => "MIT0",
      Self::X11 => "X11",

      // Apache
      Self::Apache1 => "Apache1.0",
      Self::Apache1_1 => "Apache1.1",
      Self::Apache2 => "Apache2.0",

      // MPL
      Self::MPL1 => "MPL1.0",
      Self::MPL1_1 => "MPL1.1",
      Self::MPL2 => "MPL2.0",

      // Creative Commons
      Self::CC0 => "CC0-1.0",
      Self::CC_BY => "CC-BY",
      Self::CC_BY_SA => "CC-BY-SA",
      Self::CC_BY_ND => "CC-BY-ND",
      Self::CC_BY_NC => "CC-BY-NC",
      Self::CC_BY_NC_SA => "CC-BY-NC-SA",
      Self::CC_BY_NC_ND => "CC-BY-NC-ND",

      // Other Open Source
      Self::Artistic => "Artistic",
      Self::Artistic2 => "Artistic2.0",
      Self::ISC => "ISC",
      Self::Zlib => "Zlib",
      Self::ZPL => "ZPL",
      Self::Python => "PSF",
      Self::Ruby => "Ruby",
      Self::Perl => "PerlArtistic",
      Self::PHP3 => "PHP3",
      Self::PHP3_01 => "PHP3.01",
      Self::WTFPL => "WTFPL",
      Self::Unlicense => "Unlicense",

      // Commercial/Proprietary
      Self::Commercial => "Commercial",
      Self::Proprietary => "Proprietary",
      Self::Shareware => "Shareware",
      Self::Freeware => "Freeware",
      Self::Demo => "Demo",

      // Public Domain
      Self::PublicDomain => "PublicDomain",

      // Other Common
      Self::OpenSSL => "OpenSSL",
      Self::Sleepycat => "Sleepycat",
      Self::Boost => "Boost",
      Self::Eclipse => "EPL",
      Self::EPL1 => "EPL1.0",
      Self::EPL2 => "EPL2.0",
      Self::CDDL => "CDDL",
      Self::CDDL1 => "CDDL1.0",
      Self::CDDL1_1 => "CDDL1.1",

      // Custom/Unknown
      Self::Custom(s) => return write!(f, "custom:{}", s),
      Self::Unknown => "unknown",
    };
    write!(f, "{}", s)
  }
}

impl Licence {
  /// Parse from a license string with SPDX-like syntax
  pub fn from_spdx(spdx: &str) -> Result<Self, String> { Self::from_str(spdx) }

  /// Parse from a license string, case-insensitive
  pub fn from_str_case_insensitive(s: &str) -> Result<Self, String> { Self::from_str(&s.to_lowercase()) }

  /// Parse from a license list (semicolon or comma separated)
  pub fn from_list(s: &str) -> Result<Vec<Self>, String> {
    let mut licenses = Vec::new();
    let parts = s.split(|c| c == ';' || c == ',');

    for part in parts {
      let trimmed = part.trim();
      if !trimmed.is_empty() {
        licenses.push(Self::from_str(trimmed)?);
      }
    }

    Ok(licenses)
  }

  /// Check if this is an open source license
  pub fn is_open_source(&self) -> bool {
    match self {
      Licence::Commercial | Licence::Proprietary | Licence::Shareware | Licence::Freeware | Licence::Demo | Licence::Unknown => false,
      Licence::Custom(_) => false, // Assume custom is not open source
      _ => true,
    }
  }

  /// Check if this is a copyleft license
  pub fn is_copyleft(&self) -> bool {
    match self {
      Licence::GPL | Licence::GPL1 | Licence::GPL2 | Licence::GPL3 | Licence::GPL1Plus | Licence::GPL2Plus | Licence::GPL3Plus | Licence::LGPL | Licence::LGPL2 | Licence::LGPL2_1 | Licence::LGPL3 | Licence::LGPL2Plus | Licence::LGPL2_1Plus | Licence::LGPL3Plus | Licence::AGPL | Licence::AGPL3 | Licence::AGPL3Plus | Licence::CC_BY_SA | Licence::CC_BY_NC_SA | Licence::EPL1 | Licence::EPL2 | Licence::CDDL | Licence::CDDL1 | Licence::CDDL1_1 => true,
      _ => false,
    }
  }

  /// Check if this is a permissive license
  pub fn is_permissive(&self) -> bool { !self.is_copyleft() && self.is_open_source() }

  /// Get the SPDX identifier if available
  pub fn to_spdx(&self) -> Option<&'static str> {
    match self {
      Licence::GPL => Some("GPL-1.0-or-later"),
      Licence::GPL1 => Some("GPL-1.0-only"),
      Licence::GPL2 => Some("GPL-2.0-only"),
      Licence::GPL3 => Some("GPL-3.0-only"),
      Licence::GPL1Plus => Some("GPL-1.0-or-later"),
      Licence::GPL2Plus => Some("GPL-2.0-or-later"),
      Licence::GPL3Plus => Some("GPL-3.0-or-later"),
      Licence::LGPL => Some("LGPL-2.1-or-later"),
      Licence::LGPL2 => Some("LGPL-2.0-only"),
      Licence::LGPL2_1 => Some("LGPL-2.1-only"),
      Licence::LGPL3 => Some("LGPL-3.0-only"),
      Licence::LGPL2Plus => Some("LGPL-2.0-or-later"),
      Licence::LGPL2_1Plus => Some("LGPL-2.1-or-later"),
      Licence::LGPL3Plus => Some("LGPL-3.0-or-later"),
      Licence::AGPL => Some("AGPL-3.0-or-later"),
      Licence::AGPL3 => Some("AGPL-3.0-only"),
      Licence::AGPL3Plus => Some("AGPL-3.0-or-later"),
      Licence::MIT => Some("MIT"),
      Licence::MIT0 => Some("MIT-0"),
      Licence::BSD2 => Some("BSD-2-Clause"),
      Licence::BSD3 => Some("BSD-3-Clause"),
      Licence::BSD4 => Some("BSD-4-Clause"),
      Licence::BSDZero => Some("0BSD"),
      Licence::Apache2 => Some("Apache-2.0"),
      Licence::MPL2 => Some("MPL-2.0"),
      Licence::CC0 => Some("CC0-1.0"),
      Licence::ISC => Some("ISC"),
      Licence::Zlib => Some("Zlib"),
      Licence::WTFPL => Some("WTFPL"),
      Licence::Unlicense => Some("Unlicense"),
      Licence::Boost => Some("BSL-1.0"),
      Licence::EPL1 => Some("EPL-1.0"),
      Licence::EPL2 => Some("EPL-2.0"),
      _ => None,
    }
  }
}

#[derive(Default, Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct FileVersion {
  pub major: usize,
  pub minor: usize,
  pub patch: usize,
}

impl std::fmt::Display for FileVersion {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { write!(f, "{}.{}.{}", self.major, self.minor, self.patch) }
}

impl FileVersion {
  pub fn new(major: usize, minor: usize, patch: usize) -> Self { Self { major, minor, patch } }

  fn str_to_usize(str: impl AsRef<str>) -> Result<usize, String> {
    match usize::from_str_radix(str.as_ref().trim(), 10) {
      Ok(v) => Ok(v),
      Err(e) => Err(format!("Failed to convert string to usize, {e}")),
    }
  }

  pub fn from_str(str: impl AsRef<str>) -> Result<Self, String> {
    let str = str.as_ref().to_string();

    if str.contains('.') {
      let vec = str.split('.').collect::<Vec<&str>>();
      if vec.len() == 3 {
        let major = Self::str_to_usize(vec[0])?;
        let minor = Self::str_to_usize(vec[1])?;
        let patch = Self::str_to_usize(vec[2])?;
        let version = FileVersion::new(major, minor, patch);
        // println!("{major}.{minor}.{patch}");
        return Ok(version);
      } else {
        return Err(format!("wrong version {str}"));
      }
    } else {
      return Err(String::from("Failed to parse version string"));
    }
  }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct InstallCommand {
  /// Source file or directory to install
  pub source: InstallSource,

  /// Destination path (relative to package root)
  pub destination: PathBuf,

  /// File permissions (octal, e.g., 755, 644)
  pub mode: u32,

  /// Create parent directories if they don't exist (-D flag)
  pub create_parents: bool,

  /// Preserve timestamps (-p flag)
  pub preserve_timestamps: bool,

  /// Strip debug symbols (-s flag, for binaries)
  pub strip_symbols: bool,

  /// Compare files before overwriting (-C flag)
  pub compare_before_overwrite: bool,

  /// Backup existing files (-b flag)
  pub backup: bool,

  /// Suffix for backups (-S flag)
  pub backup_suffix: Option<String>,

  /// Owner (user:group) (-o and -g flags)
  pub owner: Option<String>,
  pub group: Option<String>,

  /// Target type (file, directory, symlink)
  pub target_type: InstallTargetType,

  /// For symlinks: the target path
  pub symlink_target: Option<PathBuf>,

  /// Package format specific root variable
  pub package_root: PackageRoot,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InstallSource {
  /// Single file
  File(PathBuf),

  /// Directory (recursive install)
  Directory(PathBuf),

  /// Multiple files (globbing)
  Glob(String),

  /// Variable reference (e.g., $pkgname)
  Variable(String),

  /// Build output reference
  BuildOutput(String),
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InstallTargetType {
  /// Regular file
  File,

  /// Directory
  Directory,

  /// Symbolic link
  Symlink,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PackageRoot {
  /// Arch Linux: $pkgdir
  Arch,

  /// Debian/Ubuntu: $pkgdir or $DESTDIR
  Debian,

  /// RPM: $RPM_BUILD_ROOT
  Rpm,

  /// Generic: $DESTDIR
  GenericDestdir,

  /// None (install to real system)
  None,

  /// Custom variable
  Custom(String),
}

impl Default for InstallCommand {
  fn default() -> Self {
    Self {
      source: InstallSource::File(PathBuf::new()),
      destination: PathBuf::new(),
      mode: 644, // Default permissions
      create_parents: false,
      preserve_timestamps: false,
      strip_symbols: false,
      compare_before_overwrite: false,
      backup: false,
      backup_suffix: None,
      owner: None,
      group: None,
      target_type: InstallTargetType::File,
      symlink_target: None,
      package_root: PackageRoot::Arch,
    }
  }
}

impl InstallCommand {
  /// Create a new file install command
  pub fn file(source: impl AsRef<Path>, dest: impl AsRef<Path>) -> Self {
    Self {
      source: InstallSource::File(source.as_ref().to_path_buf()),
      destination: dest.as_ref().to_path_buf(),
      mode: 644,
      target_type: InstallTargetType::File,
      ..Default::default()
    }
  }

  /// Create a new directory install command
  pub fn directory(path: impl AsRef<Path>) -> Self {
    Self {
      source: InstallSource::Directory(path.as_ref().to_path_buf()),
      destination: path.as_ref().to_path_buf(),
      mode: 755,
      target_type: InstallTargetType::Directory,
      ..Default::default()
    }
  }

  /// Create a symlink
  pub fn symlink(target: impl AsRef<Path>, link_path: impl AsRef<Path>) -> Self {
    Self {
      source: InstallSource::File(target.as_ref().to_path_buf()),
      destination: link_path.as_ref().to_path_buf(),
      mode: 777,
      target_type: InstallTargetType::Symlink,
      symlink_target: Some(target.as_ref().to_path_buf()),
      ..Default::default()
    }
  }

  /// Set file permissions
  pub fn with_mode(mut self, mode: u32) -> Self {
    self.mode = mode;
    self
  }

  /// Create parent directories (-D)
  pub fn with_parents(mut self) -> Self {
    self.create_parents = true;
    self
  }

  /// Preserve timestamps (-p)
  pub fn preserve_timestamps(mut self) -> Self {
    self.preserve_timestamps = true;
    self
  }

  /// Strip debug symbols (-s)
  pub fn strip(mut self) -> Self {
    self.strip_symbols = true;
    self
  }

  /// Set owner (-o)
  pub fn with_owner(mut self, owner: impl Into<String>) -> Self {
    self.owner = Some(owner.into());
    self
  }

  /// Set group (-g)
  pub fn with_group(mut self, group: impl Into<String>) -> Self {
    self.group = Some(group.into());
    self
  }

  /// Set package root variable
  pub fn with_package_root(mut self, root: PackageRoot) -> Self {
    self.package_root = root;
    self
  }

  /// Generate the actual shell command
  pub fn to_command(&self) -> String {
    match self.target_type {
      InstallTargetType::Directory => self.to_directory_command(),
      InstallTargetType::Symlink => self.to_symlink_command(),
      InstallTargetType::File => self.to_file_command(),
    }
  }

  fn to_file_command(&self) -> String {
    let mut parts = vec!["install".to_string()];

    // Add flags
    if self.create_parents {
      parts.push("-D".to_string());
    }
    if self.preserve_timestamps {
      parts.push("-p".to_string());
    }
    if self.strip_symbols {
      parts.push("-s".to_string());
    }
    if self.compare_before_overwrite {
      parts.push("-C".to_string());
    }
    if self.backup {
      parts.push("-b".to_string());
      if let Some(suffix) = &self.backup_suffix {
        parts.push(format!("-S {}", suffix));
      }
    }

    // Add mode
    parts.push(format!("-m{}", self.mode));

    // Add owner/group
    if let Some(owner) = &self.owner {
      parts.push(format!("-o {}", owner));
    }
    if let Some(group) = &self.group {
      parts.push(format!("-g {}", group));
    }

    // Add source
    parts.push(self.source.to_string());

    // Add destination with package root
    let dest = self.get_destination_with_root();
    parts.push(dest);

    parts.join(" ")
  }

  fn to_directory_command(&self) -> String {
    let mut parts = vec!["install".to_string()];

    parts.push("-d".to_string());
    parts.push(format!("-m{}", self.mode));

    if let Some(owner) = &self.owner {
      parts.push(format!("-o {}", owner));
    }
    if let Some(group) = &self.group {
      parts.push(format!("-g {}", group));
    }

    let dest = self.get_destination_with_root();
    parts.push(dest);

    parts.join(" ")
  }

  fn to_symlink_command(&self) -> String {
    // Symlinks use ln, not install
    let target = self.symlink_target.as_ref().unwrap();
    let dest = self.get_destination_with_root();
    format!("ln -sf \"{}\" \"{}\"", target.display(), dest)
  }

  fn get_destination_with_root(&self) -> String {
    let dest_str = self.destination.to_string_lossy();

    match &self.package_root {
      PackageRoot::Arch => format!("$pkgdir/{}", dest_str.trim_start_matches('/')),
      PackageRoot::Debian => format!("$pkgdir/{}", dest_str.trim_start_matches('/')),
      PackageRoot::Rpm => format!("$RPM_BUILD_ROOT/{}", dest_str.trim_start_matches('/')),
      PackageRoot::GenericDestdir => format!("$DESTDIR/{}", dest_str.trim_start_matches('/')),
      PackageRoot::None => dest_str.to_string(),
      PackageRoot::Custom(var) => format!("${}/{}", var, dest_str.trim_start_matches('/')),
    }
  }
}

impl InstallSource {
  fn to_string(&self) -> String {
    match self {
      InstallSource::File(path) => path.to_string_lossy().to_string(),
      InstallSource::Directory(path) => path.to_string_lossy().to_string(),
      InstallSource::Glob(pattern) => pattern.clone(),
      InstallSource::Variable(var) => format!("${}", var),
      InstallSource::BuildOutput(name) => format!("${{BUILD_DIR}}/{}", name),
    }
  }
}

pub struct InstallCommandBuilder {
  cmd: InstallCommand,
}

impl InstallCommandBuilder {
  pub fn new() -> Self { Self { cmd: InstallCommand::default() } }

  pub fn install_binary(mut self, source: impl AsRef<Path>, dest: impl AsRef<Path>) -> Self {
    self.cmd = InstallCommand::file(source, dest).with_mode(755).with_parents().strip();
    self
  }

  pub fn install_config(mut self, source: impl AsRef<Path>, dest: impl AsRef<Path>) -> Self {
    self.cmd = InstallCommand::file(source, dest).with_mode(644).with_parents();
    self
  }

  pub fn install_data(mut self, source: impl AsRef<Path>, dest: impl AsRef<Path>) -> Self {
    self.cmd = InstallCommand::file(source, dest).with_mode(644).with_parents();
    self
  }

  pub fn install_directory(mut self, path: impl AsRef<Path>) -> Self {
    self.cmd = InstallCommand::directory(path).with_mode(755);
    self
  }

  pub fn install_symlink(mut self, target: impl AsRef<Path>, link: impl AsRef<Path>) -> Self {
    self.cmd = InstallCommand::symlink(target, link);
    self
  }

  pub fn with_package_root(mut self, root: PackageRoot) -> Self {
    self.cmd = self.cmd.with_package_root(root);
    self
  }

  pub fn build(self) -> InstallCommand { self.cmd }
}

impl Default for InstallCommandBuilder {
  fn default() -> Self { Self::new() }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SystemdConfig {
  pub service: Option<String>, // content or path
  pub socket: Option<String>,
  pub timer: Option<String>,
  pub user_service: Option<String>,
  pub enable: bool, // run systemctl enable
  pub restart_on_upgrade: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CompletionConfig {
  pub content: String,              // the completion script content
  pub install_path: Option<String>, // default based on shell
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ManPage {
  pub section: u8,                 // 1, 5, 8, etc.
  pub content: String,             // troff/groff source
  pub source_file: Option<String>, // optional path to existing file
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct IconInstall {
  pub source: PathBuf,
  pub size: IconSize, // "16x16", "32x32", "scalable", etc.
  pub dest_name: Option<String>,
  pub category: IconCategory, // add this
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DocFile {
  pub source: PathBuf,
  pub dest: PathBuf, // relative to /usr/share/doc/pkgname/
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TmpfilesConfig {
  pub entries: Vec<String>, // e.g., "d /run/myapp 0755 myapp myapp -"
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SysusersConfig {
  pub entries: Vec<String>, // e.g., "u myapp - \"My App User\" /var/lib/myapp"
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PolkitConfig {
  pub action_id: String,
  pub description: String,
  pub defaults: Vec<String>, // e.g., "auth_admin_keep"
  pub icon: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum IconSize {
  // Fixed pixel sizes (standard icon theme sizes)
  Size16,  // 16x16
  Size22,  // 22x22
  Size24,  // 24x24
  Size32,  // 32x32
  Size48,  // 48x48
  Size64,  // 64x64
  Size72,  // 72x72
  Size96,  // 96x96
  Size128, // 128x128
  Size256, // 256x256
  Size512, // 512x512

  // Scalable formats
  Scalable, // SVG - scalable
  Symbolic, // Symbolic icons (usually monochrome SVG)

  // Special cases
  Cached, // Icon is cached (used by some themes)

  // Custom size (fallback for non-standard sizes)
  Custom(u32), // Custom pixel size
}

impl Default for IconSize {
  fn default() -> Self { IconSize::Scalable }
}

impl IconSize {
  /// Convert to the directory name used in hicolor icon theme
  pub fn to_dir_name(&self) -> String {
    match self {
      IconSize::Size16 => "16x16".to_string(),
      IconSize::Size22 => "22x22".to_string(),
      IconSize::Size24 => "24x24".to_string(),
      IconSize::Size32 => "32x32".to_string(),
      IconSize::Size48 => "48x48".to_string(),
      IconSize::Size64 => "64x64".to_string(),
      IconSize::Size72 => "72x72".to_string(),
      IconSize::Size96 => "96x96".to_string(),
      IconSize::Size128 => "128x128".to_string(),
      IconSize::Size256 => "256x256".to_string(),
      IconSize::Size512 => "512x512".to_string(),
      IconSize::Scalable => "scalable".to_string(),
      IconSize::Symbolic => "symbolic".to_string(),
      IconSize::Cached => "cached".to_string(),
      IconSize::Custom(size) => format!("{}x{}", size, size),
    }
  }

  /// Get the pixel size if fixed
  pub fn pixel_size(&self) -> Option<u32> {
    match self {
      IconSize::Size16 => Some(16),
      IconSize::Size22 => Some(22),
      IconSize::Size24 => Some(24),
      IconSize::Size32 => Some(32),
      IconSize::Size48 => Some(48),
      IconSize::Size64 => Some(64),
      IconSize::Size72 => Some(72),
      IconSize::Size96 => Some(96),
      IconSize::Size128 => Some(128),
      IconSize::Size256 => Some(256),
      IconSize::Size512 => Some(512),
      IconSize::Custom(size) => Some(*size),
      _ => None, // Scalable, Symbolic, Cached have no fixed size
    }
  }

  /// Parse from common icon size strings
  pub fn from_str(s: &str) -> Option<Self> {
    match s.to_lowercase().as_str() {
      "16" | "16x16" => Some(IconSize::Size16),
      "22" | "22x22" => Some(IconSize::Size22),
      "24" | "24x24" => Some(IconSize::Size24),
      "32" | "32x32" => Some(IconSize::Size32),
      "48" | "48x48" => Some(IconSize::Size48),
      "64" | "64x64" => Some(IconSize::Size64),
      "72" | "72x72" => Some(IconSize::Size72),
      "96" | "96x96" => Some(IconSize::Size96),
      "128" | "128x128" => Some(IconSize::Size128),
      "256" | "256x256" => Some(IconSize::Size256),
      "512" | "512x512" => Some(IconSize::Size512),
      "scalable" => Some(IconSize::Scalable),
      "symbolic" => Some(IconSize::Symbolic),
      "cached" => Some(IconSize::Cached),
      _ => {
        // Try to parse as custom size
        if let Ok(size) = s.parse::<u32>() { Some(IconSize::Custom(size)) } else { None }
      }
    }
  }

  /// Check if this is a scalable format (SVG)
  pub fn is_scalable(&self) -> bool { matches!(self, IconSize::Scalable | IconSize::Symbolic) }

  /// Get the recommended format/extension for this size
  pub fn recommended_format(&self) -> &'static str {
    match self {
      IconSize::Scalable | IconSize::Symbolic => "svg",
      _ => "png", // Fixed sizes typically use PNG
    }
  }
}

impl std::fmt::Display for IconSize {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result { write!(f, "{}", self.to_dir_name()) }
}

impl std::str::FromStr for IconSize {
  type Err = String;

  fn from_str(s: &str) -> Result<Self, Self::Err> { IconSize::from_str(s).ok_or_else(|| format!("Invalid icon size: {}", s)) }
}

#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub enum IconCategory {
  #[default]
  Apps,
  Mimetypes,
  Actions,
  Devices,
  Emblems,
  Places,
  Status,
  Custom(String),
}

impl IconCategory {
  pub fn to_dir_name(&self) -> &str {
    match self {
      IconCategory::Apps => "apps",
      IconCategory::Mimetypes => "mimetypes",
      IconCategory::Actions => "actions",
      IconCategory::Devices => "devices",
      IconCategory::Emblems => "emblems",
      IconCategory::Places => "places",
      IconCategory::Status => "status",
      IconCategory::Custom(s) => s,
    }
  }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DbusConfig {
  /// D-Bus service name (e.g., "com.example.MyApp")
  pub name: String,
  /// Executable path or command
  pub exec: String,
  /// Whether this is a system bus service (true) or session bus (false)
  pub system: bool,
  /// Optional user to run the service as (only for system bus)
  pub user: Option<String>,
  /// Service type: dbus-activatable, standard, etc.
  pub service_type: DbusServiceType,
  /// Additional arguments for the .service file
  pub args: Vec<String>,
  /// Environment variables
  pub environment: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub enum DbusServiceType {
  #[default]
  DbusActivatable,
  Standard,
  Forking,
  Simple,
  Notify,
}

impl std::fmt::Display for DbusServiceType {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    match self {
      DbusServiceType::DbusActivatable => write!(f, "dbus"),
      DbusServiceType::Standard => write!(f, "simple"),
      DbusServiceType::Forking => write!(f, "forking"),
      DbusServiceType::Simple => write!(f, "simple"),
      DbusServiceType::Notify => write!(f, "notify"),
    }
  }
}

// Main generation dispatcher
pub fn generate_package_content(package: &Package, format: impl AsRef<PackageFormat>) -> String {
  match format.as_ref() {
    PackageFormat::Arch => to_pkgbuild_content(package),
    PackageFormat::Deb => to_debian_content(package),
    PackageFormat::Rpm => to_rpm_spec_content(package),
    PackageFormat::ArchTar => to_pkgbuild_content(package), // Same as Arch
    PackageFormat::AppImage => String::new(),
    PackageFormat::Tarball => String::new(),
  }
}

// Helper to set executable bit on a file (Unix only)
pub fn set_executable(path: impl AsRef<Path>) -> std::io::Result<()> {
  #[cfg(unix)]
  {
    use std::os::unix::fs::PermissionsExt;
    let path = path.as_ref();
    let mut perms = std::fs::metadata(path)?.permissions();
    perms.set_mode(perms.mode() | 0o111);
    std::fs::set_permissions(path, perms)?;
  }
  Ok(())
}

pub fn set_permissions(path: impl AsRef<Path>, mode: u32) -> std::io::Result<()> {
  #[cfg(unix)]
  {
    use std::os::unix::fs::PermissionsExt;
    let path = path.as_ref();
    let mut perms = std::fs::metadata(path)?.permissions();
    perms.set_mode(mode);
    std::fs::set_permissions(path, perms)?;
  }
  Ok(())
}

/// Write D-Bus service and policy files to the given root directory.
/// The root should be the distribution‑specific staging area
/// (e.g., Debian's `staging_dir`, RPM's `build_root`, or Arch's `pkgdir`).
pub fn write_dbus_services(root: impl AsRef<Path>, dbus: &DbusConfig) -> std::io::Result<()> {
  let root = root.as_ref();
  let bus_dir = if dbus.system { root.join("usr/share/dbus-1/system.d") } else { root.join("usr/share/dbus-1/services") };
  std::fs::create_dir_all(&bus_dir)?;

  // Write policy file (only for system bus)
  if dbus.system {
    let conf_content = format!(
      r#"<!DOCTYPE busconfig PUBLIC "-//freedesktop//DTD D-BUS Bus Configuration 1.0//EN"
 "http://www.freedesktop.org/standards/dbus/1.0/busconfig.dtd">
<busconfig>
  <policy user="{}">
    <allow own="{}"/>
    <allow send_destination="{}"/>
  </policy>
</busconfig>
"#,
      dbus.user.as_deref().unwrap_or("root"),
      dbus.name,
      dbus.name
    );
    std::fs::write(bus_dir.join(format!("{}.conf", dbus.name)), conf_content)?;
  }

  // Write service file
  let service_content = format!(
    "[D-BUS Service]\nName={}\nExec={}\n",
    dbus.name,
    if dbus.args.is_empty() { dbus.exec.clone() } else { format!("{} {}", dbus.exec, dbus.args.join(" ")) }
  );
  std::fs::write(bus_dir.join(format!("{}.service", dbus.name)), service_content)?;

  Ok(())
}

/// Check if a command exists
pub fn command_exists(cmd: &str) -> bool { std::process::Command::new(cmd).arg("--version").output().map(|o| o.status.success()).unwrap_or(false) }
