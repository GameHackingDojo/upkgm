use crate::pkg_info::common::{Architecture, Dependency, DistroType, IconCategory, IconSize, MaintainerScript, MultiArch, Package, set_executable, set_permissions, write_dbus_services};
use serde::{Deserialize, Serialize};
use std::io::Write;
use std::path::Path;
use tar::{Builder as TarBuilder, Header as TarHeader, HeaderMode};
use flate2::write::GzEncoder;
use flate2::Compression;

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct DebPackageConfig {
  // Debian control fields
  pub priority: DebPriority,       // required, optional, extra
  pub section: DebSection,         // main, contrib, non-free
  pub essential: bool,             // Is package essential?
  pub built_using: Option<String>, // For binary packages

  // Debian-specific relationships
  pub pre_depends: Vec<Dependency>, // Stronger than depends
  pub recommends: Vec<Dependency>,  // Suggested packages
  pub suggests: Vec<Dependency>,    // Weak suggestions
  pub enhances: Vec<Dependency>,    // Enhances other packages
  pub breaks: Vec<Dependency>,      // Breaks other packages

  // Runtime dependencies (distro-specific, overrides common)
  #[serde(default)]
  pub depends: Vec<String>,  
  #[serde(default)]
  pub check_depends: bool,

  // Debian scripts (maintainer scripts)
  pub preinst: Option<MaintainerScript>,
  pub postinst: Option<MaintainerScript>,
  pub prerm: Option<MaintainerScript>,
  pub postrm: Option<MaintainerScript>,

  // Debian specifics
  pub multi_arch: MultiArch, // same, foreign, allowed
  pub original_maintainer: Option<String>,
  pub uploaders: Vec<String>,
  pub standards_version: String,    // e.g., "4.6.2"
  pub rules_format: Option<String>, // e.g., "3.0 (quilt)"

  // Build system
  pub debhelper_compat: usize,        // Usually 10-13
  pub build_depends: Vec<Dependency>, // Build-time debs

  // Optional components
  pub cron: Option<CronConfig>,
  pub logrotate: Option<LogrotateConfig>,
  pub lintian_overrides: Vec<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum DebPriority {
  Required,
  Important,
  Standard,
  Optional,
  #[default]
  Extra,
}

// For DebPriority
impl std::fmt::Display for DebPriority {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    let s = match self {
      DebPriority::Required => "required",
      DebPriority::Important => "important",
      DebPriority::Standard => "standard",
      DebPriority::Optional => "optional",
      DebPriority::Extra => "extra",
    };
    write!(f, "{}", s)
  }
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum DebSection {
  #[default]
  Main,
  Contrib,
  NonFree,
  Custom(String),
}

// For DebSection
impl std::fmt::Display for DebSection {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    let s = match self {
      DebSection::Main => "main",
      DebSection::Contrib => "contrib",
      DebSection::NonFree => "non-free",
      DebSection::Custom(s) => s,
    };
    write!(f, "{}", s)
  }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct CronConfig {
  pub schedule: String, // e.g., "0 2 * * *"
  pub command: String,
  pub user: Option<String>, // default root
  pub file: Option<String>, // place in /etc/cron.d/
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct LogrotateConfig {
  pub path: String,         // e.g., "/var/log/myapp/*.log"
  pub options: Vec<String>, // e.g., "daily", "rotate 7", "compress"
  pub postrotate: Option<String>,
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
  pub source: std::path::PathBuf,
  pub size: IconSize, // "16x16", "32x32", "scalable", etc.
  pub dest_name: Option<String>,
  pub category: IconCategory, // add this
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DocFile {
  pub source: std::path::PathBuf,
  pub dest: std::path::PathBuf, // relative to /usr/share/doc/pkgname/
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

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct DbusService {
  pub name: String,
  pub exec: String,
  pub user: Option<String>, // system or session
}

pub fn to_debian_content(package: &Package) -> String {
  let mut content = String::new();

  // Debian control file format
  content.push_str(&format!("Package: {}\n", package.common.pkgname));
  if let Some(epoch) = package.common.epoch.filter(|e| *e > 0) {
    content.push_str(&format!("Version: {}:{}-{}\n", epoch, package.common.pkgver, package.common.pkgrel));
  } else {
    content.push_str(&format!("Version: {}-{}\n", package.common.pkgver, package.common.pkgrel));
  }

  // Architecture
  if !package.common.arch.is_empty() {
    let arch_str: Vec<String> = package.common.arch.iter().map(|a| a.to_distro_string(crate::pkg_info::common::DistroType::Debian)).collect();
    content.push_str(&format!("Architecture: {}\n", arch_str.join(" ")));
  }

  // Maintainer (required for Debian)
  content.push_str(&format!("Maintainer: {}\n", package.common.maintainer));

  // Description (special format: short description on first line, extended description below with leading space)
  let short_desc = package.common.pkgdesc.lines().next().unwrap_or(&package.common.pkgname).trim();
  content.push_str(&format!("Description: {}\n", short_desc));
  for line in package.common.pkgdesc.lines().skip(1) {
    content.push_str(&format!(" {}\n", line.trim()));
  }

  // Dependencies: 
  // - If deb_config.depends is set, use ONLY that (distro-specific overrides common)
  // - Otherwise use common.depends
  // - If check_depends enabled, validate each package exists
  let deb_deps = package.deb_config.as_ref()
    .filter(|c| !c.depends.is_empty())
    .map(|c| c.depends.clone())
    .unwrap_or_else(|| package.common.depends.iter().map(|d| d.name.clone()).collect());
  
  if !deb_deps.is_empty() {
    let check = package.deb_config.as_ref().map(|c| c.check_depends).unwrap_or(false);
    if check {
      for dep in &deb_deps {
        if !crate::pkg_info::common::check_package_available(dep, DistroType::Debian) {
          eprintln!("ERROR: Dependency '{}' not found in Debian package manager", dep);
        }
      }
    }
    let deps_str = deb_deps.join(", ");
    content.push_str(&format!("Depends: {}\n", deps_str));
  }

  // Optional fields
  if let Some(url) = &package.common.url {
    content.push_str(&format!("Homepage: {}\n", url));
  }

  // Debian-specific fields from config
  if let Some(deb_config) = &package.deb_config {
    if !deb_config.pre_depends.is_empty() {
      let deps_str: Vec<String> = deb_config.pre_depends.iter().map(|d| d.to_deb_format()).collect();
      content.push_str(&format!("Pre-Depends: {}\n", deps_str.join(", ")));
    }

    content.push_str(&format!("Priority: {}\n", deb_config.priority.to_string()));
    content.push_str(&format!("Section: {}\n", deb_config.section.to_string()));

    if deb_config.essential {
      content.push_str("Essential: yes\n");
    }

    if let Some(built_using) = &deb_config.built_using {
      content.push_str(&format!("Built-Using: {}\n", built_using));
    }

    if !deb_config.recommends.is_empty() {
      let deps_str: Vec<String> = deb_config.recommends.iter().map(|d| d.to_deb_format()).collect();
      content.push_str(&format!("Recommends: {}\n", deps_str.join(", ")));
    }

    if !deb_config.suggests.is_empty() {
      let deps_str: Vec<String> = deb_config.suggests.iter().map(|d| d.to_deb_format()).collect();
      content.push_str(&format!("Suggests: {}\n", deps_str.join(", ")));
    }

    if !deb_config.breaks.is_empty() {
      let deps_str: Vec<String> = deb_config.breaks.iter().map(|d| d.to_deb_format()).collect();
      content.push_str(&format!("Breaks: {}\n", deps_str.join(", ")));
    }

    content.push_str(&format!("Multi-Arch: {}\n", deb_config.multi_arch.to_string()));

    if let Some(original_maintainer) = &deb_config.original_maintainer {
      content.push_str(&format!("Original-Maintainer: {}\n", original_maintainer));
    }

    if !deb_config.uploaders.is_empty() {
      content.push_str(&format!("Uploaders: {}\n", deb_config.uploaders.join(", ")));
    }

    // Only include Standards-Version if non-empty
    if !deb_config.standards_version.is_empty() {
      content.push_str(&format!("Standards-Version: {}\n", deb_config.standards_version));
    }

    if let Some(rules_format) = &deb_config.rules_format {
      content.push_str(&format!("Rules-Requires-Root: {}\n", rules_format));
    }
  }

  // Ensure trailing newline
  if !content.ends_with('\n') {
    content.push('\n');
  }

  content
}

// Helper for generating Debian maintainer scripts
pub fn to_debian_install_script(package: &Package) -> String {
  let mut script = String::new();

  if let Some(install_script) = &package.common.install_script {
    script.push_str("#!/bin/sh\n");
    script.push_str("set -e\n\n");

    // Pre-install script
    if let Some(preinst) = &install_script.pre_install {
      script.push_str("# Pre-installation script\n");
      script.push_str(preinst);
      script.push_str("\n\n");
    }

    // Post-install script
    if let Some(postinst) = &install_script.post_install {
      script.push_str("# Post-installation script\n");
      script.push_str(postinst);
      script.push_str("\n\n");
    }

    // Pre-remove script
    if let Some(prerm) = &install_script.pre_remove {
      script.push_str("# Pre-removal script\n");
      script.push_str(prerm);
      script.push_str("\n\n");
    }

    // Post-remove script
    if let Some(postrm) = &install_script.post_remove {
      script.push_str("# Post-removal script\n");
      script.push_str(postrm);
      script.push_str("\n\n");
    }
  }

  script
}

// Helper for generating Debian source format
pub fn to_debian_source_format() -> String { "3.0 (quilt)\n".to_string() }

// Helper for generating Debian compat file
pub fn to_debian_compat(deb_config: &DebPackageConfig) -> String { format!("{}\n", deb_config.debhelper_compat) }

// Helper for generating Debian rules file
pub fn to_debian_rules(package: &Package) -> String {
  let mut rules = String::new();

  rules.push_str("#!/usr/bin/make -f\n");
  rules.push_str("# -*- makefile -*-\n\n");
  rules.push_str("%:\n");
  rules.push_str("\tdh $@\n\n");

  // Override rules if needed
  rules.push_str("override_dh_auto_build:\n");
  rules.push_str("\t# Custom build commands\n");
  rules.push_str("\t$(MAKE)\n\n");

  rules.push_str("override_dh_auto_install:\n");
  rules.push_str("\t# Custom install commands\n");
  rules.push_str("\tmkdir -p $(CURDIR)/debian/$(DEB_PACKAGE_NAME)\n");

  rules
}

pub fn write_debian_package_tree(pkg: &Package, source_dir: &str, staging_dir: impl AsRef<std::path::Path>) -> std::io::Result<()> {
  let staging_dir = staging_dir.as_ref();
  let source_dir = Path::new(source_dir);
  let debian = staging_dir.join("DEBIAN");
  std::fs::create_dir_all(&debian)?;

  // 1. Control file
  std::fs::write(debian.join("control"), to_debian_content(pkg))?;

  // 2. Maintainer scripts (from common)
  if let Some(install_script) = &pkg.common.install_script {
    write_script_if_present(&debian, "preinst", &install_script.pre_install)?;
    write_script_if_present(&debian, "postinst", &install_script.post_install)?;
    write_script_if_present(&debian, "prerm", &install_script.pre_remove)?;
    write_script_if_present(&debian, "postrm", &install_script.post_remove)?;
  }

  // 3. Conffiles
  if !pkg.common.config_files.is_empty() {
    let conffiles = debian.join("conffiles");
    let mut content = String::new();
    for conf in &pkg.common.config_files {
      content.push_str(conf);
      content.push('\n');
    }
    std::fs::write(conffiles, content)?;
  }

  // 4. Systemd units (common)
  if let Some(systemd) = &pkg.common.systemd {
    let systemd_dir = staging_dir.join("lib/systemd/system");
    std::fs::create_dir_all(&systemd_dir)?;
    if let Some(content) = &systemd.service {
      std::fs::write(systemd_dir.join(format!("{}.service", pkg.common.pkgname)), content)?;
    }
    if let Some(content) = &systemd.socket {
      std::fs::write(systemd_dir.join(format!("{}.socket", pkg.common.pkgname)), content)?;
    }
    if let Some(content) = &systemd.timer {
      std::fs::write(systemd_dir.join(format!("{}.timer", pkg.common.pkgname)), content)?;
    }
    if let Some(content) = &systemd.user_service {
      let user_dir = staging_dir.join("usr/lib/systemd/user");
      std::fs::create_dir_all(&user_dir)?;
      std::fs::write(user_dir.join(format!("{}.service", pkg.common.pkgname)), content)?;
    }
    if systemd.enable {
      let postinst_path = debian.join("postinst");
      let mut postinst = std::fs::read_to_string(&postinst_path).unwrap_or_default();
      postinst.push_str("\n# Enable systemd service\ndeb-systemd-helper enable ");
      postinst.push_str(&pkg.common.pkgname);
      postinst.push_str(".service >/dev/null || true\n");
      std::fs::write(postinst_path, postinst)?;
    }
  }

  // 5. Cron jobs (Debian-specific)
  if let Some(cron) = pkg.deb_config.as_ref().and_then(|c| c.cron.as_ref()) {
    let cron_dir = staging_dir.join("etc/cron.d");
    std::fs::create_dir_all(&cron_dir)?;
    let cron_content = format!("{} {} {}\n", cron.schedule, cron.user.as_deref().unwrap_or("root"), cron.command);
    let filename = cron.file.as_ref().unwrap_or(&pkg.common.pkgname);
    std::fs::write(cron_dir.join(filename), cron_content)?;
  }

  // 6. Logrotate (Debian-specific)
  if let Some(logrotate) = pkg.deb_config.as_ref().and_then(|c| c.logrotate.as_ref()) {
    let logrotate_dir = staging_dir.join("etc/logrotate.d");
    std::fs::create_dir_all(&logrotate_dir)?;
    let mut content = format!("{} {{\n", logrotate.path);
    for opt in &logrotate.options {
      content.push_str(&format!("    {}\n", opt));
    }
    if let Some(postrotate) = &logrotate.postrotate {
      content.push_str("    postrotate\n");
      content.push_str(&format!("        {}\n", postrotate));
      content.push_str("    endscript\n");
    }
    content.push_str("}\n");
    std::fs::write(logrotate_dir.join(&pkg.common.pkgname), content)?;
  }

  // 7. Shell completions (common)
  if let Some(comp) = &pkg.common.bash_completion {
    let dir = staging_dir.join("usr/share/bash-completion/completions");
    std::fs::create_dir_all(&dir)?;
    std::fs::write(dir.join(&pkg.common.pkgname), &comp.content)?;
  }
  if let Some(comp) = &pkg.common.zsh_completion {
    let dir = staging_dir.join("usr/share/zsh/vendor-completions");
    std::fs::create_dir_all(&dir)?;
    std::fs::write(dir.join(format!("_{}", pkg.common.pkgname)), &comp.content)?;
  }
  if let Some(comp) = &pkg.common.fish_completion {
    let dir = staging_dir.join("usr/share/fish/vendor_completions.d");
    std::fs::create_dir_all(&dir)?;
    std::fs::write(dir.join(format!("{}.fish", pkg.common.pkgname)), &comp.content)?;
  }

  // 8. Man pages (common)
  for man in &pkg.common.man_pages {
    let man_dir = staging_dir.join(format!("usr/share/man/man{}", man.section));
    std::fs::create_dir_all(&man_dir)?;
    let filename = format!("{}.{}", pkg.common.pkgname, man.section);
    std::fs::write(man_dir.join(filename), &man.content)?;
  }

  // 9. Desktop entry (common)
  if let Some(desktop) = &pkg.common.desktop {
    let apps_dir = staging_dir.join("usr/share/applications");
    std::fs::create_dir_all(&apps_dir)?;
    let desktop_content = desktop.generate();
    std::fs::write(apps_dir.join(pkg.common.desktop_file_name()), desktop_content)?;
  }

  // 10. Icons (common)
  for icon in &pkg.common.icons {
    let size_dir = icon.size.to_dir_name();
    let category_dir = icon.category.to_dir_name();
    let dest_dir = staging_dir.join(format!("usr/share/icons/hicolor/{}/{}", size_dir, category_dir));
    std::fs::create_dir_all(&dest_dir)?;
    let icon_name = icon.source.file_name().unwrap().display().to_string();
    let dest_name = icon.dest_name.as_ref().unwrap_or_else(|| &icon_name);
    std::fs::copy(&icon.source, dest_dir.join(dest_name))?;
  }

  // 11. Lintian overrides (Debian-specific)
  if let Some(config) = &pkg.deb_config {
    if !config.lintian_overrides.is_empty() {
      let overrides_dir = staging_dir.join("usr/share/lintian/overrides");
      std::fs::create_dir_all(&overrides_dir)?;
      let content = config.lintian_overrides.join("\n");
      std::fs::write(overrides_dir.join(&pkg.common.pkgname), content)?;
    }
  }

  // 12. tmpfiles.d (common)
  if let Some(tmpfiles) = &pkg.common.tmpfiles {
    let dir = staging_dir.join("usr/lib/tmpfiles.d");
    std::fs::create_dir_all(&dir)?;
    let content = tmpfiles.entries.join("\n");
    std::fs::write(dir.join(format!("{}.conf", pkg.common.pkgname)), content)?;
  }

  // 13. sysusers.d (common)
  if let Some(sysusers) = &pkg.common.sysusers {
    let dir = staging_dir.join("usr/lib/sysusers.d");
    std::fs::create_dir_all(&dir)?;
    let content = sysusers.entries.join("\n");
    std::fs::write(dir.join(format!("{}.conf", pkg.common.pkgname)), content)?;
  }

  // 14. Polkit actions (common)
  if let Some(polkit) = &pkg.common.polkit_action {
    let dir = staging_dir.join("usr/share/polkit-1/actions");
    std::fs::create_dir_all(&dir)?;
    let mut content = String::new();
    content.push_str("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n");
    content.push_str("<!DOCTYPE policyconfig PUBLIC \"-//freedesktop//DTD PolicyKit Policy Configuration 1.0//EN\"\n");
    content.push_str(" \"http://www.freedesktop.org/standards/PolicyKit/1.0/policyconfig.dtd\">\n");
    content.push_str("<policyconfig>\n");
    content.push_str(&format!("  <action id=\"{}\">\n", polkit.action_id));
    content.push_str(&format!("    <description>{}</description>\n", polkit.description));
    if let Some(icon) = &polkit.icon {
      content.push_str(&format!("    <icon_name>{}</icon_name>\n", icon));
    }
    for default in &polkit.defaults {
      content.push_str(&format!("    <defaults><allow_{}/></defaults>\n", default));
    }
    content.push_str("  </action>\n");
    content.push_str("</policyconfig>\n");
    std::fs::write(dir.join(format!("{}.policy", pkg.common.pkgname)), content)?;
  }

  // 15. D-Bus services (common)
  if let Some(dbus) = &pkg.common.dbus_service {
    write_dbus_services(staging_dir, dbus)?;
  }

  // 16. Documentation files (common)
  for doc in &pkg.common.doc_files {
    let dest_dir = staging_dir.join(format!("usr/share/doc/{}", pkg.common.pkgname));
    std::fs::create_dir_all(&dest_dir)?;
    let dest_name = doc.dest.file_name().unwrap_or_else(|| doc.source.file_name().unwrap());
    std::fs::copy(&doc.source, dest_dir.join(dest_name))?;
  }

  // 17. Metainfo / AppStream (common)
  if let Some(metainfo) = &pkg.common.metainfo {
    let dir = staging_dir.join("usr/share/metainfo");
    std::fs::create_dir_all(&dir)?;
    std::fs::write(dir.join(format!("{}.metainfo.xml", pkg.common.pkgname)), metainfo)?;
  }

  // 18. Regular files and directories (common)
  for file in &pkg.common.files {
    let dest = staging_dir.join(file.destination.strip_prefix("/").unwrap_or(&file.destination));
    if let Some(parent) = dest.parent() {
      std::fs::create_dir_all(parent)?;
    }
    if let Some(target) = &file.symlink {
      std::os::unix::fs::symlink(target, &dest)?;
    } else {
      let src = source_dir.join(&file.source);
      std::fs::copy(&src, &dest)?;
      if file.executable {
        set_permissions(&dest, file.effective_mode())?;
      }
    }
  }
  for dir in &pkg.common.directories {
    let path = staging_dir.join(dir.path.strip_prefix("/").unwrap_or(&dir.path));
    std::fs::create_dir_all(&path)?;
    if dir.mode.is_some() {
      set_permissions(&path, dir.effective_mode())?;
    }
  }

  Ok(())
}

fn write_script_if_present(debian_dir: impl AsRef<std::path::Path>, name: &str, content: &Option<String>) -> std::io::Result<()> {
  let debian_dir = debian_dir.as_ref();

  if let Some(script) = content {
    let path = debian_dir.join(name);
    std::fs::write(&path, script)?;
    set_executable(&path)?;
  }
  Ok(())
}

/// Build a Debian .deb package.
/// Pure Rust implementation - creates AR archive with control.tar.gz and data.tar.gz
pub fn build_deb_package(pkg: &Package, source_dir: &str, out_dir: impl AsRef<std::path::Path>) -> std::io::Result<std::path::PathBuf> {
  let out_dir = out_dir.as_ref();

  // Create a temporary staging directory
  let staging = tempfile::tempdir()?;
  let staging_path = staging.path();

  // Write the Debian package tree (pass source_dir for file lookups)
  write_debian_package_tree(pkg, source_dir, staging_path)?;

  // Determine output filename
  let arch_str = pkg.common.arch.first().unwrap_or(&Architecture::X86x64).to_distro_string(crate::pkg_info::common::DistroType::Debian);
  let deb_filename = format!("{}_{}-{}_{}.deb", pkg.common.pkgname, pkg.common.pkgver.to_string(), pkg.common.pkgrel, arch_str);
  let deb_path = out_dir.join(deb_filename);

  // Create the .deb package (AR archive format)
  create_deb_archive(staging_path, &deb_path)?;

  Ok(deb_path)
}

/// Create control.tar.gz from DEBIAN directory (files at root of archive, then gzip'd)
fn create_control_tar(staging_dir: &std::path::Path) -> std::io::Result<Vec<u8>> {
  use std::process::Command;

  let debian_dir = staging_dir.join("DEBIAN");
  if !debian_dir.exists() {
    return Err(std::io::Error::new(std::io::ErrorKind::NotFound, "DEBIAN not found"));
  }

  // Create a temp directory for tar (so files appear at root of archive)
  let temp_deb = std::env::temp_dir().join("deb_control_temp");
  std::fs::create_dir_all(&temp_deb)?;

  // Copy DEBIAN files to temp (flattening)
  if let Ok(entries) = std::fs::read_dir(&debian_dir) {
    for entry in entries.flatten() {
      let dest = temp_deb.join(entry.file_name());
      std::fs::copy(entry.path(), &dest)?;
    }
  }

  // Create tar archive with files at root level, then gzip it
  let output = Command::new("tar")
    .args(["-C", temp_deb.to_str().unwrap(), "-czf", "-", "."])
    .output()?;

  // Cleanup temp
  if let Ok(entries) = std::fs::read_dir(&temp_deb) {
    for entry in entries.flatten() {
      let _ = std::fs::remove_file(entry.path());
    }
  }
  let _ = std::fs::remove_dir(&temp_deb);

  if !output.status.success() {
    return Err(std::io::Error::new(std::io::ErrorKind::Other, "tar failed"));
  }

  Ok(output.stdout)
}

/// Create data.tar.gz from staging directory using system tar
fn create_data_tar(staging_dir: &std::path::Path) -> std::io::Result<Vec<u8>> {
  use std::process::Command;

  // Run tar to create data.tar.gz, excluding DEBIAN
  let output = Command::new("tar")
    .args(["-czf", "-", "--exclude=DEBIAN", "."])
    .current_dir(staging_dir)
    .output()?;

  if !output.status.success() {
    return Err(std::io::Error::new(std::io::ErrorKind::Other, "tar failed"));
  }

  Ok(output.stdout)
}

/// Create a .deb archive using system ar command
fn create_deb_archive(staging_dir: &std::path::Path, output_path: &std::path::Path) -> std::io::Result<()> {
  use std::process::Command;

  // Create tar files
  let control_tar = create_control_tar(staging_dir)?;
  let data_tar = create_data_tar(staging_dir)?;

  // Write files to staging directory
  std::fs::write(staging_dir.join("debian-binary"), b"2.0\n")?;
  std::fs::write(staging_dir.join("control.tar.gz"), &control_tar)?;
  std::fs::write(staging_dir.join("data.tar.gz"), &data_tar)?;

  // Use system ar in staging dir, output to temp file there
  let ar_file = staging_dir.join("tmp.deb");

  let status = Command::new("ar")
    .args(["rc", ar_file.to_str().unwrap(), "debian-binary", "control.tar.gz", "data.tar.gz"])
    .current_dir(staging_dir)
    .status()?;

  if !status.success() {
    return Err(std::io::Error::new(std::io::ErrorKind::Other, "ar failed"));
  }

  // Copy to output (handles cross-device)
  std::fs::copy(&ar_file, output_path)?;

  // Clean up
  let _ = std::fs::remove_file(ar_file);
  let _ = std::fs::remove_file(staging_dir.join("debian-binary"));
  let _ = std::fs::remove_file(staging_dir.join("control.tar.gz"));
  let _ = std::fs::remove_file(staging_dir.join("data.tar.gz"));

  Ok(())
}

fn write_ar_member<W: Write>(w: &mut W, name: &str, data: &[u8]) -> std::io::Result<()> {
  // GNU ar format: 60 bytes header + data (+ padding if odd)
  // Name: 16 bytes (left-justified, space-padded, with trailing slash)
  // Timestamp: 12 bytes (left-justified)
  // Owner: 6 bytes (left-justified)
  // Group: 6 bytes (left-justified)
  // Mode: 8 bytes (left-justified, decimal)
  // Size: 10 bytes (left-justified, decimal)
  // Magic: 2 bytes (`` \n)

  let name_with_slash = format!("{}/", name);
  let name_padded = format!("{:<16}", name_with_slash);
  let timestamp = format!("{:<12}", 0);
  let owner = format!("{:<6}", 0);
  let group = format!("{:<6}", 0);
  let mode = format!("{:<8}", 644);
  let size = format!("{:<10}", data.len());

  w.write_all(name_padded.as_bytes())?;
  w.write_all(timestamp.as_bytes())?;
  w.write_all(owner.as_bytes())?;
  w.write_all(group.as_bytes())?;
  w.write_all(mode.as_bytes())?;
  w.write_all(size.as_bytes())?;
  w.write_all(b"`\n")?;

  w.write_all(data)?;

  // Pad to even byte boundary
  if data.len() % 2 != 0 {
    w.write_all(&[0])?;
  }

  Ok(())
}

// pub fn generate_pkg_structure(path: impl Into<std::path::PathBuf>, app_name: impl AsRef<str>) -> std::io::Result<()> {
//   let path = path.into();
//   std::fs::create_dir_all(&path)?;

//   let app_name = app_name.as_ref();

//   // # Create DEBIAN directory (control files)
//   std::fs::create_dir_all(&path.join("/DEBIAN"))?;

//   // # Create filesystem structure
//   std::fs::create_dir_all(&path.join("/usr/bin"))?;
//   std::fs::create_dir_all(&path.join("/usr/sbin"))?;
//   std::fs::create_dir_all(&path.join("/usr/lib"))?;
//   std::fs::create_dir_all(&path.join(format!("/usr/lib/{app_name}")))?;
//   std::fs::create_dir_all(&path.join(format!("/usr/include/{app_name}")))?;
//   std::fs::create_dir_all(&path.join(format!("/usr/share/doc/{app_name}")))?;
//   std::fs::create_dir_all(&path.join("/usr/share/man/man1"))?;
//   std::fs::create_dir_all(&path.join("/usr/share/man/man5"))?;
//   std::fs::create_dir_all(&path.join("/usr/share/man/man8"))?;
//   std::fs::create_dir_all(&path.join(format!("/usr/share/{app_name}")))?;
//   std::fs::create_dir_all(&path.join("/usr/share/lintian/overrides"))?;
//   std::fs::create_dir_all(&path.join("/usr/share/metainfo"))?;
//   std::fs::create_dir_all(&path.join("/usr/share/applications"))?;
//   std::fs::create_dir_all(&path.join("/usr/share/icons/hicolor/16x16/apps"))?;
//   std::fs::create_dir_all(&path.join("/usr/share/icons/hicolor/32x32/apps"))?;
//   std::fs::create_dir_all(&path.join("/usr/share/icons/hicolor/48x48/apps"))?;
//   std::fs::create_dir_all(&path.join("/usr/share/icons/hicolor/64x64/apps"))?;
//   std::fs::create_dir_all(&path.join("/usr/share/icons/hicolor/128x128/apps"))?;
//   std::fs::create_dir_all(&path.join("/usr/share/icons/hicolor/256x256/apps"))?;
//   std::fs::create_dir_all(&path.join("/usr/share/icons/hicolor/scalable/apps"))?;
//   std::fs::create_dir_all(&path.join("/usr/share/bash-completion/completions"))?;
//   std::fs::create_dir_all(&path.join("/usr/share/zsh/vendor-completions"))?;
//   std::fs::create_dir_all(&path.join("/usr/share/fish/vendor_completions.d"))?;
//   std::fs::create_dir_all(&path.join("/usr/share/dbus-1/system.d"))?;
//   std::fs::create_dir_all(&path.join("/usr/share/dbus-1/services"))?;
//   std::fs::create_dir_all(&path.join("/usr/share/polkit-1/actions"))?;
//   std::fs::create_dir_all(&path.join(format!("/etc/{app_name}")))?;
//   std::fs::create_dir_all(&path.join("/etc/default"))?;
//   std::fs::create_dir_all(&path.join("/etc/cron.d"))?;
//   std::fs::create_dir_all(&path.join("/etc/cron.daily"))?;
//   std::fs::create_dir_all(&path.join("/etc/cron.weekly"))?;
//   std::fs::create_dir_all(&path.join("/etc/cron.monthly"))?;
//   std::fs::create_dir_all(&path.join("/etc/logrotate.d"))?;
//   std::fs::create_dir_all(&path.join("/etc/bash_completion.d"))?;
//   std::fs::create_dir_all(&path.join("/etc/systemd/system"))?;
//   std::fs::create_dir_all(&path.join("/lib/systemd/system"))?;
//   std::fs::create_dir_all(&path.join("/lib/systemd/system-sleep"))?;
//   std::fs::create_dir_all(&path.join("/lib/systemd/system-shutdown"))?;
//   std::fs::create_dir_all(&path.join("/usr/lib/systemd/user"))?;
//   std::fs::create_dir_all(&path.join("/usr/lib/tmpfiles.d"))?;
//   std::fs::create_dir_all(&path.join("/usr/lib/sysusers.d"))?;
//   std::fs::create_dir_all(&path.join(format!("/var/lib/{app_name}")))?;
//   std::fs::create_dir_all(&path.join(format!("/var/log/{app_name}")))?;
//   std::fs::create_dir_all(&path.join(format!("/var/cache/{app_name}")))?;
//   std::fs::create_dir_all(&path.join(format!("/var/spool/{app_name}")))?;
//   std::fs::create_dir_all(&path.join(format!("/var/run/{app_name}")))?;
//   std::fs::create_dir_all(&path.join(format!("/run/{app_name}")))?;
//   std::fs::create_dir_all(&path.join(format!("/tmp/{app_name}")))?;

//   // # ============ MANDATORY FILES ============
//   std::fs::File::create_new(&path.join("/DEBIAN/control"))?;
//   std::fs::File::create_new(&path.join(format!("/usr/share/doc/{app_name}/copyright")))?;
//   std::fs::File::create_new(&path.join(format!("/usr/share/doc/{app_name}/changelog.Debian")))?;

//   // # ============ OPTIONAL DEBIAN FILES ============
//   std::fs::File::create_new(&path.join("/DEBIAN/conffiles"))?;
//   std::fs::File::create_new(&path.join("/DEBIAN/preinst"))?;
//   std::fs::File::create_new(&path.join("/DEBIAN/postinst"))?;
//   std::fs::File::create_new(&path.join("/DEBIAN/prerm"))?;
//   std::fs::File::create_new(&path.join("/DEBIAN/postrm"))?;
//   std::fs::File::create_new(&path.join("/DEBIAN/templates"))?;
//   std::fs::File::create_new(&path.join("/DEBIAN/config"))?;
//   std::fs::File::create_new(&path.join("/DEBIAN/triggers"))?;
//   std::fs::File::create_new(&path.join("/DEBIAN/shlibs"))?;
//   std::fs::File::create_new(&path.join("/DEBIAN/symbols"))?;
//   std::fs::File::create_new(&path.join("/DEBIAN/md5sums"))?;

//   // # ============ DOCUMENTATION FILES ============
//   std::fs::File::create_new(&path.join(format!("/usr/share/doc/{app_name}/README.Debian")))?;
//   std::fs::File::create_new(&path.join(format!("/usr/share/doc/{app_name}/README")))?;
//   std::fs::File::create_new(&path.join(format!("/usr/share/doc/{app_name}/NEWS.Debian")))?;
//   std::fs::File::create_new(&path.join(format!("/usr/share/doc/{app_name}/TODO.Debian")))?;
//   std::fs::File::create_new(&path.join(format!("/usr/share/doc/{app_name}/AUTHORS")))?;
//   std::fs::File::create_new(&path.join(format!("/usr/share/doc/{app_name}/THANKS")))?;

//   // # ============ CONFIGURATION FILES ============
//   std::fs::File::create_new(&path.join(format!("/etc/{app_name}/config.toml")))?;
//   std::fs::File::create_new(&path.join(format!("/etc/{app_name}/config.yaml")))?;
//   std::fs::File::create_new(&path.join(format!("/etc/{app_name}/config.json")))?;
//   std::fs::File::create_new(&path.join(format!("/etc/default/{app_name}")))?;

//   // # ============ SYSTEMD SERVICE FILES ============
//   std::fs::File::create_new(&path.join(format!("/lib/systemd/system/{app_name}.service")))?;
//   std::fs::File::create_new(&path.join(format!("/lib/systemd/system/{app_name}.socket")))?;
//   std::fs::File::create_new(&path.join(format!("/lib/systemd/system/{app_name}.timer")))?;
//   std::fs::File::create_new(&path.join(format!("/lib/systemd/system/{app_name}@.service")))?;
//   std::fs::File::create_new(&path.join(format!("/usr/lib/systemd/user/{app_name}.service")))?;
//   std::fs::File::create_new(&path.join(format!("/usr/lib/tmpfiles.d/{app_name}.conf")))?;
//   std::fs::File::create_new(&path.join(format!("/usr/lib/sysusers.d/{app_name}.conf")))?;

//   // # ============ SYSTEM INTEGRATION ============
//   std::fs::File::create_new(&path.join(format!("/usr/share/dbus-1/system.d/{app_name}.conf")))?;
//   std::fs::File::create_new(&path.join(format!("/usr/share/dbus-1/services/{app_name}.service")))?;
//   std::fs::File::create_new(&path.join(format!("/usr/share/polkit-1/actions/{app_name}.policy")))?;
//   std::fs::File::create_new(&path.join(format!("/lib/systemd/system-sleep/{app_name}.sh")))?;
//   std::fs::File::create_new(&path.join(format!("/lib/systemd/system-shutdown/{app_name}.sh")))?;

//   // # ============ DESKTOP INTEGRATION ============
//   std::fs::File::create_new(&path.join(format!("/usr/share/applications/{app_name}.desktop")))?;
//   std::fs::File::create_new(&path.join(format!("/usr/share/metainfo/{app_name}.metainfo.xml")))?;
//   std::fs::File::create_new(&path.join(format!("/usr/share/metainfo/{app_name}.appdata.xml")))?;

//   // # ============ MAN PAGES ============
//   std::fs::File::create_new(&path.join(format!("/usr/share/man/man1/{app_name}.1")))?;
//   std::fs::File::create_new(&path.join(format!("/usr/share/man/man5/{app_name}.5")))?;
//   std::fs::File::create_new(&path.join(format!("/usr/share/man/man8/{app_name}.8")))?;

//   // # ============ SHELL COMPLETIONS ============
//   std::fs::File::create_new(&path.join(format!("/usr/share/bash-completion/completions/{app_name}")))?;
//   std::fs::File::create_new(&path.join(format!("/etc/bash_completion.d/{app_name}")))?;
//   std::fs::File::create_new(&path.join(format!("/usr/share/zsh/vendor-completions/_{app_name}")))?;
//   std::fs::File::create_new(&path.join(format!("/usr/share/fish/vendor_completions.d/{app_name}.fish")))?;

//   // # ============ CRON JOBS ============
//   std::fs::File::create_new(&path.join(format!("/etc/cron.d/{app_name}")))?;
//   std::fs::File::create_new(&path.join(format!("/etc/cron.daily/{app_name}")))?;
//   std::fs::File::create_new(&path.join(format!("/etc/cron.weekly/{app_name}")))?;
//   std::fs::File::create_new(&path.join(format!("/etc/cron.monthly/{app_name}")))?;

//   // # ============ LOGROTATE ============
//   std::fs::File::create_new(&path.join(format!("/etc/logrotate.d/{app_name}")))?;

//   // # ============ LINTIAN OVERRIDES ============
//   std::fs::File::create_new(&path.join(format!("/usr/share/lintian/overrides/{app_name}")))?;

//   // # ============ BINARY PLACEHOLDER ============
//   std::fs::File::create_new(&path.join(format!("/usr/bin/{app_name}")))?;
//   // chmod 755 "$PKG_DIR/usr/bin/{app_nameformat!()}"

//   // # ============ ADDITIONAL FILES ============
//   std::fs::File::create_new(&path.join(format!("/usr/share/{app_name}/default-data.json")))?;
//   std::fs::File::create_new(&path.join(format!("/var/log/{app_name}/app.log")))?;
//   std::fs::File::create_new(&path.join(format!("/var/log/{app_name}/error.log")))?;
//   Ok(())
// }

// #!/bin/bash

// # Configuration - adjust these variables
// APP_NAME="my-rust-app"
// VERSION="1.0.0"
// REVISION="1"
// ARCH="amd64"

// # Package directory name
// PKG_DIR="${APP_NAME}_${VERSION}-${REVISION}_${ARCH}"

// echo "📦 Creating Debian package template: $PKG_DIR"

// # Create DEBIAN directory (control files)
// mkdir -p "$PKG_DIR/DEBIAN"

// # Create filesystem structure
// mkdir -p "$PKG_DIR/usr/bin"
// mkdir -p "$PKG_DIR/usr/sbin"
// mkdir -p "$PKG_DIR/usr/lib"
// mkdir -p "$PKG_DIR/usr/lib/$APP_NAME"
// mkdir -p "$PKG_DIR/usr/include/$APP_NAME"
// mkdir -p "$PKG_DIR/usr/share/doc/$APP_NAME"
// mkdir -p "$PKG_DIR/usr/share/man/man1"
// mkdir -p "$PKG_DIR/usr/share/man/man5"
// mkdir -p "$PKG_DIR/usr/share/man/man8"
// mkdir -p "$PKG_DIR/usr/share/$APP_NAME"
// mkdir -p "$PKG_DIR/usr/share/lintian/overrides"
// mkdir -p "$PKG_DIR/usr/share/metainfo"
// mkdir -p "$PKG_DIR/usr/share/applications"
// mkdir -p "$PKG_DIR/usr/share/icons/hicolor/16x16/apps"
// mkdir -p "$PKG_DIR/usr/share/icons/hicolor/32x32/apps"
// mkdir -p "$PKG_DIR/usr/share/icons/hicolor/48x48/apps"
// mkdir -p "$PKG_DIR/usr/share/icons/hicolor/64x64/apps"
// mkdir -p "$PKG_DIR/usr/share/icons/hicolor/128x128/apps"
// mkdir -p "$PKG_DIR/usr/share/icons/hicolor/256x256/apps"
// mkdir -p "$PKG_DIR/usr/share/icons/hicolor/scalable/apps"
// mkdir -p "$PKG_DIR/usr/share/bash-completion/completions"
// mkdir -p "$PKG_DIR/usr/share/zsh/vendor-completions"
// mkdir -p "$PKG_DIR/usr/share/fish/vendor_completions.d"
// mkdir -p "$PKG_DIR/usr/share/dbus-1/system.d"
// mkdir -p "$PKG_DIR/usr/share/dbus-1/services"
// mkdir -p "$PKG_DIR/usr/share/polkit-1/actions"
// mkdir -p "$PKG_DIR/etc/$APP_NAME"
// mkdir -p "$PKG_DIR/etc/default"
// mkdir -p "$PKG_DIR/etc/cron.d"
// mkdir -p "$PKG_DIR/etc/cron.daily"
// mkdir -p "$PKG_DIR/etc/cron.weekly"
// mkdir -p "$PKG_DIR/etc/cron.monthly"
// mkdir -p "$PKG_DIR/etc/logrotate.d"
// mkdir -p "$PKG_DIR/etc/bash_completion.d"
// mkdir -p "$PKG_DIR/etc/systemd/system"
// mkdir -p "$PKG_DIR/lib/systemd/system"
// mkdir -p "$PKG_DIR/lib/systemd/system-sleep"
// mkdir -p "$PKG_DIR/lib/systemd/system-shutdown"
// mkdir -p "$PKG_DIR/usr/lib/systemd/user"
// mkdir -p "$PKG_DIR/usr/lib/tmpfiles.d"
// mkdir -p "$PKG_DIR/usr/lib/sysusers.d"
// mkdir -p "$PKG_DIR/var/lib/$APP_NAME"
// mkdir -p "$PKG_DIR/var/log/$APP_NAME"
// mkdir -p "$PKG_DIR/var/cache/$APP_NAME"
// mkdir -p "$PKG_DIR/var/spool/$APP_NAME"
// mkdir -p "$PKG_DIR/var/run/$APP_NAME"
// mkdir -p "$PKG_DIR/run/$APP_NAME"
// mkdir -p "$PKG_DIR/tmp/$APP_NAME"

// # ============ MANDATORY FILES ============
// touch "$PKG_DIR/DEBIAN/control"
// touch "$PKG_DIR/usr/share/doc/$APP_NAME/copyright"
// touch "$PKG_DIR/usr/share/doc/$APP_NAME/changelog.Debian"

// # ============ OPTIONAL DEBIAN FILES ============
// touch "$PKG_DIR/DEBIAN/conffiles"
// touch "$PKG_DIR/DEBIAN/preinst"
// touch "$PKG_DIR/DEBIAN/postinst"
// touch "$PKG_DIR/DEBIAN/prerm"
// touch "$PKG_DIR/DEBIAN/postrm"
// touch "$PKG_DIR/DEBIAN/templates"
// touch "$PKG_DIR/DEBIAN/config"
// touch "$PKG_DIR/DEBIAN/triggers"
// touch "$PKG_DIR/DEBIAN/shlibs"
// touch "$PKG_DIR/DEBIAN/symbols"
// touch "$PKG_DIR/DEBIAN/md5sums"

// # ============ DOCUMENTATION FILES ============
// touch "$PKG_DIR/usr/share/doc/$APP_NAME/README.Debian"
// touch "$PKG_DIR/usr/share/doc/$APP_NAME/README"
// touch "$PKG_DIR/usr/share/doc/$APP_NAME/NEWS.Debian"
// touch "$PKG_DIR/usr/share/doc/$APP_NAME/TODO.Debian"
// touch "$PKG_DIR/usr/share/doc/$APP_NAME/AUTHORS"
// touch "$PKG_DIR/usr/share/doc/$APP_NAME/THANKS"

// # ============ CONFIGURATION FILES ============
// touch "$PKG_DIR/etc/$APP_NAME/config.toml"
// touch "$PKG_DIR/etc/$APP_NAME/config.yaml"
// touch "$PKG_DIR/etc/$APP_NAME/config.json"
// touch "$PKG_DIR/etc/default/$APP_NAME"

// # ============ SYSTEMD SERVICE FILES ============
// touch "$PKG_DIR/lib/systemd/system/$APP_NAME.service"
// touch "$PKG_DIR/lib/systemd/system/$APP_NAME.socket"
// touch "$PKG_DIR/lib/systemd/system/$APP_NAME.timer"
// touch "$PKG_DIR/lib/systemd/system/$APP_NAME@.service"
// touch "$PKG_DIR/usr/lib/systemd/user/$APP_NAME.service"
// touch "$PKG_DIR/usr/lib/tmpfiles.d/$APP_NAME.conf"
// touch "$PKG_DIR/usr/lib/sysusers.d/$APP_NAME.conf"

// # ============ SYSTEM INTEGRATION ============
// touch "$PKG_DIR/usr/share/dbus-1/system.d/$APP_NAME.conf"
// touch "$PKG_DIR/usr/share/dbus-1/services/$APP_NAME.service"
// touch "$PKG_DIR/usr/share/polkit-1/actions/$APP_NAME.policy"
// touch "$PKG_DIR/lib/systemd/system-sleep/$APP_NAME.sh"
// touch "$PKG_DIR/lib/systemd/system-shutdown/$APP_NAME.sh"

// # ============ DESKTOP INTEGRATION ============
// touch "$PKG_DIR/usr/share/applications/$APP_NAME.desktop"
// touch "$PKG_DIR/usr/share/metainfo/$APP_NAME.metainfo.xml"
// touch "$PKG_DIR/usr/share/metainfo/$APP_NAME.appdata.xml"

// # ============ MAN PAGES ============
// touch "$PKG_DIR/usr/share/man/man1/$APP_NAME.1"
// touch "$PKG_DIR/usr/share/man/man5/$APP_NAME.5"
// touch "$PKG_DIR/usr/share/man/man8/$APP_NAME.8"

// # ============ SHELL COMPLETIONS ============
// touch "$PKG_DIR/usr/share/bash-completion/completions/$APP_NAME"
// touch "$PKG_DIR/etc/bash_completion.d/$APP_NAME"
// touch "$PKG_DIR/usr/share/zsh/vendor-completions/_$APP_NAME"
// touch "$PKG_DIR/usr/share/fish/vendor_completions.d/$APP_NAME.fish"

// # ============ CRON JOBS ============
// touch "$PKG_DIR/etc/cron.d/$APP_NAME"
// touch "$PKG_DIR/etc/cron.daily/$APP_NAME"
// touch "$PKG_DIR/etc/cron.weekly/$APP_NAME"
// touch "$PKG_DIR/etc/cron.monthly/$APP_NAME"

// # ============ LOGROTATE ============
// touch "$PKG_DIR/etc/logrotate.d/$APP_NAME"

// # ============ LINTIAN OVERRIDES ============
// touch "$PKG_DIR/usr/share/lintian/overrides/$APP_NAME"

// # ============ BINARY PLACEHOLDER ============
// touch "$PKG_DIR/usr/bin/$APP_NAME"
// chmod 755 "$PKG_DIR/usr/bin/$APP_NAME"

// # ============ ADDITIONAL FILES ============
// touch "$PKG_DIR/usr/share/$APP_NAME/default-data.json"
// touch "$PKG_DIR/var/log/$APP_NAME/app.log"
// touch "$PKG_DIR/var/log/$APP_NAME/error.log"

// echo ""
// echo "✅ Debian package template created: $PKG_DIR"
// echo ""
// echo "📁 Directory structure created:"
// tree -L 3 "$PKG_DIR" 2>/dev/null || find "$PKG_DIR" -type d | head -20
// echo ""
// echo "📝 Next steps:"
// echo "   1. Edit $PKG_DIR/DEBIAN/control with package metadata"
// echo "   2. Replace $PKG_DIR/usr/bin/$APP_NAME with your actual binary"
// echo "   3. Populate configuration files as needed"
// echo "   4. Build: dpkg-deb --build $PKG_DIR"
