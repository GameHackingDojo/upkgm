use crate::pkg_info::common::{Architecture, DbusConfig, Dependency, Package, set_permissions, write_dbus_services};
use serde::{Deserialize, Serialize};
use std::io::{Read, Seek, Write};
use std::os::unix::fs::PermissionsExt;
use flate2::write::GzEncoder;
use flate2::Compression;
use rpm::{Dependency as RpmDependency, FileOptions, PackageBuilder};

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct RpmPackageConfig {
  // RPM spec fields
  pub summary: String, // Short description
  pub group: RpmGroup, // System Environment/Base, etc.
  pub distribution: Option<String>,
  pub vendor: Option<String>,
  pub packager: Option<String>,

  // RPM-specific dependencies
  pub requires: Vec<Dependency>,
  pub build_requires: Vec<Dependency>,
  pub requires_pre: Vec<Dependency>,
  pub requires_post: Vec<Dependency>,
  pub requires_preun: Vec<Dependency>,
  pub requires_postun: Vec<Dependency>,

  pub obsoletes: Vec<Dependency>,
  pub provides_rpm: Vec<Dependency>,
  pub conflicts_rpm: Vec<Dependency>,
  pub recommends_rpm: Vec<Dependency>,
  pub suggests_rpm: Vec<Dependency>,
  pub supplements: Vec<Dependency>,
  pub enhances_rpm: Vec<Dependency>,

  // RPM scripts
  pub pre_install: Option<String>,         // %pre
  pub post_install: Option<String>,        // %post
  pub pre_uninstall: Option<String>,       // %preun
  pub post_uninstall: Option<String>,      // %postun
  pub verification_script: Option<String>, // %verifyscript

  // RPM build flags
  pub autoreqprov: bool,      // Auto requires/provides
  pub autoreq: Option<bool>,  // Auto requires only
  pub autoprov: Option<bool>, // Auto provides only
  pub autopatch: bool,        // Auto apply patches

  // RPM specifics
  pub epoch_rpm: Option<usize>,       // RPM epoch (different from version epoch)
  pub serial: Option<String>,         // Serial number
  pub source_package: Option<String>, // For debuginfo packages
  pub icon: Option<String>,           // Icon filename

  // Build macros
  pub build_root: Option<String>,         // %buildroot
  pub rpm_optimize_flags: Option<String>, // %optflags
  pub rpm_debug_package: bool,            // Generate debuginfo
}

#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum RpmGroup {
  Amusement,
  AmusementGames,
  ApplicationsArchiving,
  ApplicationsBuilding,
  ApplicationsCommunications,
  ApplicationsDatabases,
  ApplicationsEditors,
  ApplicationsEmulators,
  ApplicationsEngineering,
  ApplicationsFile,
  ApplicationsGraphics,
  ApplicationsInternet,
  ApplicationsMultimedia,
  ApplicationsProductivity,
  ApplicationsPublishing,
  ApplicationsSystem,
  ApplicationsText,
  DevelopmentDebug,
  DevelopmentLanguages,
  DevelopmentLibraries,
  DevelopmentSystem,
  #[default]
  DevelopmentTools,
  Documentation,
  SystemEnvironmentBase,
  SystemEnvironmentDaemons,
  SystemEnvironmentKernel,
  SystemEnvironmentLibraries,
  SystemEnvironmentShells,
  UserInterfaceDesktops,
  UserInterfaceX,
  UserInterfaceXHardware,
  Custom(String),
}

// For RpmGroup
impl std::fmt::Display for RpmGroup {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    let s = match self {
      RpmGroup::Amusement => "Amusement",
      RpmGroup::AmusementGames => "Amusement/Games",
      RpmGroup::ApplicationsArchiving => "Applications/Archiving",
      RpmGroup::ApplicationsBuilding => "Applications/Building",
      RpmGroup::ApplicationsCommunications => "Applications/Communications",
      RpmGroup::ApplicationsDatabases => "Applications/Databases",
      RpmGroup::ApplicationsEditors => "Applications/Editors",
      RpmGroup::ApplicationsEmulators => "Applications/Emulators",
      RpmGroup::ApplicationsEngineering => "Applications/Engineering",
      RpmGroup::ApplicationsFile => "Applications/File",
      RpmGroup::ApplicationsGraphics => "Applications/Graphics",
      RpmGroup::ApplicationsInternet => "Applications/Internet",
      RpmGroup::ApplicationsMultimedia => "Applications/Multimedia",
      RpmGroup::ApplicationsProductivity => "Applications/Productivity",
      RpmGroup::ApplicationsPublishing => "Applications/Publishing",
      RpmGroup::ApplicationsSystem => "Applications/System",
      RpmGroup::ApplicationsText => "Applications/Text",
      RpmGroup::DevelopmentDebug => "Development/Debug",
      RpmGroup::DevelopmentLanguages => "Development/Languages",
      RpmGroup::DevelopmentLibraries => "Development/Libraries",
      RpmGroup::DevelopmentSystem => "Development/System",
      RpmGroup::DevelopmentTools => "Development/Tools",
      RpmGroup::Documentation => "Documentation",
      RpmGroup::SystemEnvironmentBase => "System Environment/Base",
      RpmGroup::SystemEnvironmentDaemons => "System Environment/Daemons",
      RpmGroup::SystemEnvironmentKernel => "System Environment/Kernel",
      RpmGroup::SystemEnvironmentLibraries => "System Environment/Libraries",
      RpmGroup::SystemEnvironmentShells => "System Environment/Shells",
      RpmGroup::UserInterfaceDesktops => "User Interface/Desktops",
      RpmGroup::UserInterfaceX => "User Interface/X",
      RpmGroup::UserInterfaceXHardware => "User Interface/X Hardware Support",
      RpmGroup::Custom(s) => s,
    };
    write!(f, "{}", s)
  }
}

pub fn to_rpm_spec_content(package: &Package) -> String {
  let mut spec = String::new();

  // Header
  spec.push_str("# RPM Spec file\n");
  spec.push_str(&format!("Name:       {}\n", package.common.pkgname));
  spec.push_str(&format!("Version:    {}\n", package.common.pkgver));
  spec.push_str(&format!("Release:    {}\n", package.common.pkgrel));

  if let Some(epoch) = package.common.epoch {
    spec.push_str(&format!("Epoch:      {}\n", epoch));
  }

  spec.push_str(&format!("Summary:    {}\n", package.common.pkgdesc));

  // License
  if !package.common.license.is_empty() {
    let license_str: Vec<String> = package.common.license.iter().map(|l| l.to_string()).collect();
    spec.push_str(&format!("License:    {}\n", license_str.join(" and ")));
  }

  // URL
  if let Some(url) = &package.common.url {
    spec.push_str(&format!("URL:        {}\n", url));
  }

  // Source
  for (i, source) in package.common.source.iter().enumerate() {
    spec.push_str(&format!("Source{}:    {}\n", i, source.url));
  }

  // Architecture
  if !package.common.arch.is_empty() {
    let arch_str: Vec<String> = package.common.arch.iter().map(|a| a.to_distro_string(crate::pkg_info::common::DistroType::Fedora)).collect();
    spec.push_str(&format!("BuildArch:  {}\n", arch_str.join(" ")));
  } else {
    spec.push_str("BuildArch:  noarch\n");
  }

  // Dependencies
  if !package.common.depends.is_empty() {
    let deps_str: Vec<String> = package.common.depends.iter().map(|d| d.to_rpm_format()).collect();
    spec.push_str(&format!("Requires:   {}\n", deps_str.join(", ")));
  }

  // Build dependencies
  if let Some(deb_config) = &package.deb_config {
    if !deb_config.build_depends.is_empty() {
      let deps_str: Vec<String> = deb_config.build_depends.iter().map(|d| d.to_rpm_format()).collect();
      spec.push_str(&format!("BuildRequires: {}\n", deps_str.join(", ")));
    }
  }

  // RPM-specific fields
  if let Some(rpm_config) = &package.rpm_config {
    spec.push_str(&format!("Summary:     {}\n", rpm_config.summary));
    spec.push_str(&format!("Group:       {}\n", rpm_config.group.to_string()));

    if let Some(distribution) = &rpm_config.distribution {
      spec.push_str(&format!("Distribution: {}\n", distribution));
    }

    if let Some(vendor) = &rpm_config.vendor {
      spec.push_str(&format!("Vendor:      {}\n", vendor));
    }

    if let Some(packager) = &rpm_config.packager {
      spec.push_str(&format!("Packager:    {}\n", packager));
    }

    // Additional dependencies
    if !rpm_config.requires_pre.is_empty() {
      let deps_str: Vec<String> = rpm_config.requires_pre.iter().map(|d| d.to_rpm_format()).collect();
      spec.push_str(&format!("Requires(pre): {}\n", deps_str.join(", ")));
    }

    if !rpm_config.requires_post.is_empty() {
      let deps_str: Vec<String> = rpm_config.requires_post.iter().map(|d| d.to_rpm_format()).collect();
      spec.push_str(&format!("Requires(post): {}\n", deps_str.join(", ")));
    }

    if !rpm_config.obsoletes.is_empty() {
      let deps_str: Vec<String> = rpm_config.obsoletes.iter().map(|d| d.to_rpm_format()).collect();
      spec.push_str(&format!("Obsoletes:  {}\n", deps_str.join(", ")));
    }

    if !rpm_config.provides_rpm.is_empty() {
      let deps_str: Vec<String> = rpm_config.provides_rpm.iter().map(|d| d.to_rpm_format()).collect();
      spec.push_str(&format!("Provides:   {}\n", deps_str.join(", ")));
    }

    // Build flags
    if rpm_config.autoreqprov {
      spec.push_str("AutoReqProv: yes\n");
    }

    if rpm_config.autopatch {
      spec.push_str("AutoPatch: yes\n");
    }

    if rpm_config.rpm_debug_package {
      spec.push_str("%debug_package\n");
    }
  }

  // Description
  spec.push_str("\n%description\n");
  spec.push_str(&package.common.pkgdesc);
  spec.push_str("\n\n");

  // Prep section
  spec.push_str("%prep\n");
  spec.push_str("%setup -q\n");
  spec.push_str("\n");

  // Build section
  spec.push_str("%build\n");
  spec.push_str("make %{?_smp_mflags}\n");
  spec.push_str("\n");

  // Install section
  spec.push_str("%install\n");
  spec.push_str("rm -rf $RPM_BUILD_ROOT\n");
  spec.push_str("make install DESTDIR=$RPM_BUILD_ROOT\n");
  spec.push_str("\n");

  // Files section
  spec.push_str("%files\n");
  spec.push_str("%defattr(-,root,root,-)\n");
  spec.push_str("/usr/bin/*\n");
  spec.push_str("/usr/share/*\n");
  spec.push_str("\n");

  // Changelog
  spec.push_str("%changelog\n");
  spec.push_str("* Mon Jan 01 2024 Maintainer <email@example.com> - 1.0-1\n");
  spec.push_str("- Initial package\n");

  spec
}

pub fn write_rpm_package_tree(pkg: &Package, source_dir: &str, build_root: impl AsRef<std::path::Path>) -> std::io::Result<std::path::PathBuf> {
  let build_root = build_root.as_ref();
  let source_dir = std::path::Path::new(source_dir);
  std::fs::create_dir_all(build_root)?;

  // 1. Copy regular files and directories (common)
  for file in &pkg.common.files {
    let dest = build_root.join(file.destination.strip_prefix("/").unwrap_or(&file.destination));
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
    let path = build_root.join(dir.path.strip_prefix("/").unwrap_or(&dir.path));
    std::fs::create_dir_all(&path)?;
    if dir.mode.is_some() {
      set_permissions(&path, dir.effective_mode())?;
    };
  }

  // 3. Systemd units (common)
  if let Some(systemd) = &pkg.common.systemd {
    let systemd_dir = build_root.join("lib/systemd/system");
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
      let user_dir = build_root.join("usr/lib/systemd/user");
      std::fs::create_dir_all(&user_dir)?;
      std::fs::write(user_dir.join(format!("{}.service", pkg.common.pkgname)), content)?;
    }
    // RPM handles enabling via %systemd_post macros in the spec file, not here.
  }

  // 4. Shell completions (common)
  if let Some(comp) = &pkg.common.bash_completion {
    let dir = build_root.join("usr/share/bash-completion/completions");
    std::fs::create_dir_all(&dir)?;
    std::fs::write(dir.join(&pkg.common.pkgname), &comp.content)?;
  }
  if let Some(comp) = &pkg.common.zsh_completion {
    let dir = build_root.join("usr/share/zsh/vendor-completions");
    std::fs::create_dir_all(&dir)?;
    std::fs::write(dir.join(format!("_{}", pkg.common.pkgname)), &comp.content)?;
  }
  if let Some(comp) = &pkg.common.fish_completion {
    let dir = build_root.join("usr/share/fish/vendor_completions.d");
    std::fs::create_dir_all(&dir)?;
    std::fs::write(dir.join(format!("{}.fish", pkg.common.pkgname)), &comp.content)?;
  }

  // 5. Man pages (common)
  for man in &pkg.common.man_pages {
    let man_dir = build_root.join(format!("usr/share/man/man{}", man.section));
    std::fs::create_dir_all(&man_dir)?;
    let filename = format!("{}.{}", pkg.common.pkgname, man.section);
    std::fs::write(man_dir.join(filename), &man.content)?;
  }

  // 6. Desktop entry (common)
  if let Some(desktop) = &pkg.common.desktop {
    let apps_dir = build_root.join("usr/share/applications");
    std::fs::create_dir_all(&apps_dir)?;
    let desktop_content = desktop.generate();
    std::fs::write(apps_dir.join(pkg.common.desktop_file_name()), desktop_content)?;
  }

  // 7. Icons (common)
  for icon in &pkg.common.icons {
    let size_dir = icon.size.to_dir_name();
    let category_dir = icon.category.to_dir_name();
    let dest_dir = build_root.join(format!("usr/share/icons/hicolor/{}/{}", size_dir, category_dir));
    std::fs::create_dir_all(&dest_dir)?;
    let icon_name = icon.source.file_name().unwrap().display().to_string();
    let dest_name = icon.dest_name.as_ref().unwrap_or_else(|| &icon_name);
    std::fs::copy(&icon.source, dest_dir.join(dest_name))?;
  }

  // 8. tmpfiles.d (common)
  if let Some(tmpfiles) = &pkg.common.tmpfiles {
    let dir = build_root.join("usr/lib/tmpfiles.d");
    std::fs::create_dir_all(&dir)?;
    let content = tmpfiles.entries.join("\n");
    std::fs::write(dir.join(format!("{}.conf", pkg.common.pkgname)), content)?;
  }

  // 9. sysusers.d (common)
  if let Some(sysusers) = &pkg.common.sysusers {
    let dir = build_root.join("usr/lib/sysusers.d");
    std::fs::create_dir_all(&dir)?;
    let content = sysusers.entries.join("\n");
    std::fs::write(dir.join(format!("{}.conf", pkg.common.pkgname)), content)?;
  }

  // 10. Polkit actions (common)
  if let Some(polkit) = &pkg.common.polkit_action {
    let dir = build_root.join("usr/share/polkit-1/actions");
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

  // 11. D-Bus services (common)
  if let Some(dbus) = &pkg.common.dbus_service {
    write_dbus_services(build_root, dbus)?;
  }

  // 12. Documentation files (common)
  for doc in &pkg.common.doc_files {
    let dest_dir = build_root.join(format!("usr/share/doc/{}", pkg.common.pkgname));
    std::fs::create_dir_all(&dest_dir)?;
    let dest_name = doc.dest.file_name().unwrap_or_else(|| doc.source.file_name().unwrap());
    std::fs::copy(&doc.source, dest_dir.join(dest_name))?;
  }

  // 13. Metainfo / AppStream (common)
  if let Some(metainfo) = &pkg.common.metainfo {
    let dir = build_root.join("usr/share/metainfo");
    std::fs::create_dir_all(&dir)?;
    std::fs::write(dir.join(format!("{}.metainfo.xml", pkg.common.pkgname)), metainfo)?;
  }

  Ok(build_root.to_path_buf())
}

/// Build an RPM package.
/// Pure Rust implementation - creates RPM lead + header + cpio.gz payload
pub fn build_rpm_package(pkg: &Package, source_dir: &str, out_dir: impl AsRef<std::path::Path>) -> std::io::Result<std::path::PathBuf> {
  let out_dir = out_dir.as_ref();

  // Create a temporary build root
  let build_root = tempfile::tempdir()?;
  let build_root_path = build_root.path();

  // Write the RPM tree (pass source_dir for file lookups)
  write_rpm_package_tree(pkg, source_dir, build_root_path)?;

  // Determine output filename
  let arch = Architecture::from_pkg(pkg);
  let rpm_name = format!("{}-{}-{}.{}.rpm", pkg.common.pkgname, pkg.common.pkgver.to_string(), pkg.common.pkgrel, arch);
  let rpm_path = out_dir.join(&rpm_name);

  // Create the RPM package
  create_rpm_package(pkg, build_root_path, &rpm_path)?;

  Ok(rpm_path)
}

impl Architecture {
  fn from_pkg(pkg: &Package) -> &'static str {
    match pkg.common.arch.first() {
      Some(crate::pkg_info::common::Architecture::X86x64) => "x86_64",
      Some(crate::pkg_info::common::Architecture::Arm64) => "aarch64",
      Some(crate::pkg_info::common::Architecture::I386 | 
           crate::pkg_info::common::Architecture::I486 | 
           crate::pkg_info::common::Architecture::I586 | 
           crate::pkg_info::common::Architecture::I686) => "i686",
      _ => "noarch",
    }
  }
}

/// Create the RPM package file
fn create_rpm_package(pkg: &Package, build_root: &std::path::Path, output_path: &std::path::Path) -> std::io::Result<()> {
  fn collect_files(root: &std::path::Path, dir: &std::path::Path, files: &mut Vec<(std::path::PathBuf, String)>) -> std::io::Result<()> {
    for entry in std::fs::read_dir(dir)? {
      let path = entry?.path();
      let rel = path.strip_prefix(root).unwrap_or(&path);
      let dest = format!("/{}", rel.display());
      if path.is_dir() {
        collect_files(root, &path, files)?;
      } else if path.is_file() {
        files.push((path, dest));
      }
    }
    Ok(())
  }

  let mut files = Vec::new();
  collect_files(build_root, build_root, &mut files)?;

  let name = pkg.common.pkgname.clone();
  let ver = pkg.common.pkgver.to_string();
  let summary = pkg.common.pkgdesc.lines().next().unwrap_or(&name).to_string();
  let arch = Architecture::from_pkg(pkg);
  let license = if pkg.common.license.is_empty() {
    "GPL-3.0-only".to_string()
  } else {
    pkg.common.license.iter().map(|l| l.to_string()).collect::<Vec<_>>().join(" AND ")
  };

  let mut builder = PackageBuilder::new(&name, &ver, &license, arch, &summary);
  builder.release(pkg.common.pkgrel.to_string());
  if let Some(epoch) = pkg.common.epoch.filter(|e| *e > 0) {
    builder.epoch(epoch as u32);
  }
  if let Some(url) = &pkg.common.url {
    builder.url(url);
  }
  builder.description(&pkg.common.pkgdesc);
  if let Some(vendor) = &pkg.common.vendor {
    builder.vendor(vendor);
  }
  if let Some(rpm_config) = &pkg.rpm_config {
    builder.group(rpm_config.group.to_string());
    if let Some(vendor) = &rpm_config.vendor {
      builder.vendor(vendor);
    }
    if let Some(packager) = &rpm_config.packager {
      builder.packager(packager);
    }
  }
  for dep in &pkg.common.depends {
    builder.requires(RpmDependency::any(&dep.name));
  }

  for (path, dest) in files {
    let mode = std::fs::metadata(&path).map(|m| m.permissions().mode() & 0o777).unwrap_or(0o644);
    let opts = FileOptions::new(&dest).permissions(mode as u16);
    builder.with_file(&path, opts).map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e.to_string()))?;
  }

  let rpm = builder.build().map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e.to_string()))?;
  rpm.write_file(output_path).map_err(|e| std::io::Error::new(std::io::ErrorKind::Other, e.to_string()))?;
  Ok(())
}

/// RPM package file format magic
const RPM_MAGIC: &[u8; 4] = b"\xed\xab\xee\x1c";

/// Write RPM lead (16-byte header + 80 bytes reserved)
fn write_rpm_lead<W: Write>(mut w: &mut W, pkg: &Package, arch_str: &str) -> std::io::Result<()> {
  let name = format!("{}-{}-{}", pkg.common.pkgname, pkg.common.pkgver.to_string(), pkg.common.pkgrel);
  let version = pkg.common.pkgver.to_string();

  // Magic
  w.write_all(RPM_MAGIC)?;

  // Major version (4 for RPM v4)
  w.write_all(&[4, 0])?;

  // Archive type (0 for binary)
  w.write_all(&[0, 0])?;

  // Number of entries (placeholder)
  w.write_all(&[0, 0, 0, 0])?;

  // Index section size
  w.write_all(&16u32.to_le_bytes())?;

  // Unused (reserved)
  w.write_all(&[0u8; 16])?;

  // Signature size (placeholder)
  w.write_all(&8u32.to_le_bytes())?;

  // Reserved (unused in v4)
  w.write_all(&[0u8; 16])?;

  // Package name (16 bytes + nulls)
  let name_len = name.len().min(65);
  let mut name_bytes = [0u8; 66];
  name_bytes[..name_len].copy_from_slice(name.as_bytes());
  w.write_all(&name_bytes)?;

  // Release/version (bytes 66-131)
  let rel_len = version.len().min(65);
  let mut rel_bytes = [0u8; 66];
  rel_bytes[..rel_len].copy_from_slice(version.as_bytes());
  w.write_all(&rel_bytes)?;

  // Binary package type (1 for binary)
  w.write_all(&1u16.to_le_bytes())?;

  // Architecture
  let arch_code: u16 = match arch_str {
    "x86_64" | "i686" | "aarch64" => 1,
    _ => 0,
  };
  w.write_all(&arch_code.to_le_bytes())?;

  // OS (1 for Linux)
  w.write_all(&1u16.to_le_bytes())?;

  // Reserved
  w.write_all(&[0u8; 2])?;

  // Reserved
  w.write_all(&[0u8; 4])?;

  Ok(())
}

/// Write RPM header (simplified)
fn write_rpm_header<W: Write>(w: &mut W, pkg: &Package, arch_str: &str) -> std::io::Result<()> {
  use std::io::Write;

  // Header magic
  w.write_all(RPM_MAGIC)?;

  // Version
  w.write_all(&[0, 0])?;

  // Number of tag entries
  let num_entries: u32 = 8;
  w.write_all(&num_entries.to_le_bytes())?;

  // Store size (will adjust)
  let store_size: u32 = 200;
  w.write_all(&store_size.to_le_bytes())?;

  // Write index entries (16 bytes each)
  let mut offset = 0u32;

  // 1000 = NAME
  w.write_all(&1000u32.to_le_bytes())?; // tag
  w.write_all(&8u32.to_le_bytes())?; // type (string)
  w.write_all(&offset.to_le_bytes())?; // offset
  w.write_all(&1u32.to_le_bytes())?; // count
  offset += (pkg.common.pkgname.len() + 1) as u32;

  // 1001 = VERSION
  w.write_all(&1001u32.to_le_bytes())?;
  w.write_all(&8u32.to_le_bytes())?;
  w.write_all(&offset.to_le_bytes())?;
  w.write_all(&1u32.to_le_bytes())?;
  offset += (pkg.common.pkgver.to_string().len() + 1) as u32;

  // 1002 = RELEASE  
  w.write_all(&1002u32.to_le_bytes())?;
  w.write_all(&8u32.to_le_bytes())?;
  w.write_all(&offset.to_le_bytes())?;
  w.write_all(&1u32.to_le_bytes())?;
  offset += (pkg.common.pkgrel.to_string().len() + 1) as u32;

  // 1015 = SUMMARY
  w.write_all(&1015u32.to_le_bytes())?;
  w.write_all(&8u32.to_le_bytes())?;
  w.write_all(&offset.to_le_bytes())?;
  w.write_all(&1u32.to_le_bytes())?;
  offset += (pkg.common.pkgdesc.len() + 1) as u32;

  // 1033 = ARCH
  w.write_all(&1033u32.to_le_bytes())?;
  w.write_all(&8u32.to_le_bytes())?;
  w.write_all(&offset.to_le_bytes())?;
  w.write_all(&1u32.to_le_bytes())?;
  offset += (arch_str.len() + 1) as u32;

  // 1022 = LICENSE
  w.write_all(&1022u32.to_le_bytes())?;
  w.write_all(&8u32.to_le_bytes())?;
  w.write_all(&offset.to_le_bytes())?;
  w.write_all(&1u32.to_le_bytes())?;
  let lic = if !pkg.common.license.is_empty() { pkg.common.license.first().unwrap().to_string() } else { "MIT".to_string() };
  offset += (lic.len() + 1) as u32;

  // 1032 = OS
  w.write_all(&1032u32.to_le_bytes())?;
  w.write_all(&8u32.to_le_bytes())?;
  w.write_all(&offset.to_le_bytes())?;
  w.write_all(&1u32.to_le_bytes())?;
  offset += 6; // "linux\0"

  // 1012 = SIZE
  w.write_all(&1012u32.to_le_bytes())?;
  w.write_all(&5u32.to_le_bytes())?; // int32
  w.write_all(&4096u32.to_le_bytes())?;
  w.write_all(&1u32.to_le_bytes())?;

  // Store data (null-terminated strings)
  w.write_all(pkg.common.pkgname.as_bytes())?;
  w.write_all(&[0])?;

  w.write_all(pkg.common.pkgver.to_string().as_bytes())?;
  w.write_all(&[0])?;

  w.write_all(pkg.common.pkgrel.to_string().as_bytes())?;
  w.write_all(&[0])?;

  w.write_all(pkg.common.pkgdesc.as_bytes())?;
  w.write_all(&[0])?;

  w.write_all(arch_str.as_bytes())?;
  w.write_all(&[0])?;

  w.write_all(lic.as_bytes())?;
  w.write_all(&[0])?;

  w.write_all(b"linux")?;
  w.write_all(&[0])?;

  Ok(())
}

/// Create cpio.gz payload from build root
fn create_cpio_payload(build_root: &std::path::Path) -> std::io::Result<Vec<u8>> {
  let mut buffer = Vec::new();
  let encoder = GzEncoder::new(&mut buffer, Compression::default());

  // Use cpio format (ASCII little endian)
  let mut cpio = CpioWriter::new(encoder);

  add_files_to_cpio(&mut cpio, build_root, build_root)?;

  cpio.finish()?;

  Ok(buffer)
}

/// Simple cpio writer
struct CpioWriter<W: Write> {
  writer: W,
  done: bool,
  count: u32,
}

impl<W: Write> CpioWriter<W> {
  fn new(writer: W) -> Self {
    Self { writer, done: false, count: 0 }
  }

  fn finish(mut self) -> std::io::Result<()> {
    if !self.done {
      // Write TRAILER! entry
      let trailer = "TRAILER!!!";
      let header = CpioHeader::new(trailer, 0);
      header.write(&mut self.writer)?;
      self.writer.write_all(&[0u8; 512])?;
      self.done = true;
    }

    self.writer.flush()?;
    Ok(())
  }
}

struct CpioHeader {
  name: Vec<u8>,
  inode: u32,
}

impl CpioHeader {
  fn new(name: &str, _size: u32) -> Self {
    let mut name_bytes = name.as_bytes().to_vec();
    name_bytes.push(0);
    Self { name: name_bytes, inode: 0 }
  }

  fn write<W: Write>(&self, w: &mut W) -> std::io::Result<()> {
    // cpio newc format (binary little endian)
    let name_len = self.name.len() as u16;

    // Magic
    w.write_all(b"070701")?;

    // inode
    w.write_all(&self.inode.to_le_bytes())?;

    // mode (regular file 0644 = 0o100644)
    w.write_all(&0o100644u32.to_le_bytes())?;

    // uid
    w.write_all(&0u32.to_le_bytes())?;

    // gid
    w.write_all(&0u32.to_le_bytes())?;

    // nlink
    w.write_all(&1u32.to_le_bytes())?;

    // mtime
    w.write_all(&0u32.to_le_bytes())?;

    // file size (placeholder, updated later)
    w.write_all(&0u32.to_le_bytes())?;

    // major
    w.write_all(&0u32.to_le_bytes())?;

    // minor
    w.write_all(&0u32.to_le_bytes())?;

    // rmajor
    w.write_all(&0u32.to_le_bytes())?;

    // rminor
    w.write_all(&0u32.to_le_bytes())?;

    // name length
    w.write_all(&name_len.to_le_bytes())?;

    // check (0)
    w.write_all(&0u32.to_le_bytes())?;

    // name + null padding
    let pad = (self.name.len() as u16 % 2);
    w.write_all(&self.name)?;
    if pad == 1 {
      w.write_all(&[0])?;
    }

    Ok(())
  }
}

fn add_files_to_cpio<W: Write>(cpio: &mut CpioWriter<W>, root: &std::path::Path, current: &std::path::Path) -> std::io::Result<()> {
  for entry in std::fs::read_dir(current)? {
    let entry = entry?;
    let path = entry.path();
    let relative = path.strip_prefix(root).unwrap_or(&path);
    let name = relative.display().to_string();

    if path.is_dir() {
      add_files_to_cpio(cpio, root, &path)?;
    } else if path.is_file() {
      let size = entry.metadata()?.len() as u32;
      let header = CpioHeader::new(&name, size);
      header.write(&mut cpio.writer)?;
      std::io::copy(&mut std::fs::File::open(&path)?, &mut cpio.writer)?;
      // Pad to even byte
      if size % 2 != 0 {
        cpio.writer.write_all(&[0])?;
      }
      cpio.count += 1;
    }
  }
  Ok(())
}
