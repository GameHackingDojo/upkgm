use clap::{Parser, Subcommand};
use crate::pkg_info::scripting::{PackageTomlParser, generate_template_programmatically};
use crate::pkg_info::distro::{appimage::build_appimage, arch::build_arch_package, deb::build_deb_package, rpm::build_rpm_package, tarball::build_tarball};
use crate::pkg_info::common::{FileVersion, PackageFormat};
use std::path::Path;

mod desktop;
mod pkg_info;

#[derive(Parser)]
#[command(name = "pkg_maker")]
#[command(version = "0.1.0")]
#[command(about = "A unified Linux package builder", long_about = None)]
struct Cli {
    /// Build packages (default)
    #[arg(short = 'b', long = "build")]
    build: bool,

    /// Generate a template.toml file
    #[arg(short = 'g', long = "gen-template")]
    gen_template: Option<String>,

    /// List supported output formats
    #[arg(short = 'f', long = "formats")]
    formats: bool,

    /// Show configuration and exit (dry run)
    #[arg(short = 'c', long = "config")]
    config: bool,

    #[arg(short, long, default_value = "template.toml")]
    template: String,

    #[arg(short, long, default_value = "sources")]
    sources: String,

    /// Override the package version (X.Y.Z)
    #[arg(long)]
    pkgver: Option<String>,

    /// Override the package release number
    #[arg(long)]
    pkgrel: Option<usize>,

    #[arg(short, long, default_value = "output")]
    output: String,
}

fn main() -> std::io::Result<()> {
    let cli = Cli::parse();

    let command = if cli.gen_template.is_some() {
        "gen_template"
    } else if cli.formats {
        "formats"
    } else if cli.config {
        "config"
    } else {
        "build"
    };

    match command {
        "gen_template" => {
            let output_path = cli.gen_template.unwrap_or_else(|| cli.template.clone());
            let template = generate_template_programmatically();
            std::fs::write(&output_path, &template)?;
            println!("Created template file: {}", output_path);
            println!("Please fill in the template and add source files to '{}' directory", cli.sources);
        }
        "formats" => {
            println!("Supported output formats:");
            println!("  deb    - Debian package (.deb)");
            println!("  rpm    - RPM package (.rpm)");
            println!("  arch   - Arch Linux package (.pkg.tar.zst)");
            println!("  appimage - AppImage bundle (.AppImage)");
            println!("  tarball  - Portable tarball (.tar.gz)");
        }
        "config" | "build" => {
            if !Path::new(&cli.template).exists() {
                eprintln!("Error: Template file '{}' not found.", cli.template);
                eprintln!("Run: pkg_maker --gen-template");
                std::process::exit(1);
            }

            if !Path::new(&cli.sources).exists() {
                std::fs::create_dir_all(&cli.sources)?;
                println!("Created source directory: {}", cli.sources);
                println!("Please add source files to this directory");
                return Ok(());
            }

            std::fs::create_dir_all(&cli.output)?;

            let mut parser = PackageTomlParser::new();
            let mut package = match parser.parse_file(&cli.template) {
                Ok(pkg) => pkg,
                Err(e) => {
                    eprintln!("Error parsing template: {}", e);
                    return Err(std::io::Error::new(std::io::ErrorKind::InvalidInput, e.to_string()));
                }
            };

            if let Some(version) = &cli.pkgver {
                package.common.pkgver = FileVersion::from_str(version)
                    .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidInput, e))?;
            }
            if let Some(release) = cli.pkgrel {
                package.common.pkgrel = release;
            }

            println!("Package: {} v{}", package.common.pkgname, package.common.pkgver);
            println!("Output formats: {:?}", package.output_formats);
            println!("Output directory: {}", cli.output);
            println!();

            println!("Source files in '{}':", cli.sources);
            for entry in std::fs::read_dir(&cli.sources)? {
                let entry = entry?;
                let src = entry.path();
                if src.is_file() {
                    let name = src.file_name().unwrap().to_string_lossy();
                    println!("  {}", name);
                }
            }
            println!();

            if command == "config" {
                println!("(Dry run - no packages built)");
                return Ok(());
            }

            println!("##### Building Packages #####");
            let mut failed = Vec::new();
            for format in &package.output_formats {
                println!("Building {} package...", format);
                match format {
                    PackageFormat::Deb => {
                        match build_deb_package(&package, &cli.sources, &cli.output) {
                            Ok(path) => println!("  Created: {}", path.display()),
                            Err(e) => { eprintln!("  Error building .deb: {}", e); failed.push(format.to_string()); }
                        }
                    }
                    PackageFormat::Rpm => {
                        match build_rpm_package(&package, &cli.sources, &cli.output) {
                            Ok(path) => println!("  Created: {}", path.display()),
                            Err(e) => { eprintln!("  Error building .rpm: {}", e); failed.push(format.to_string()); }
                        }
                    }
                    PackageFormat::Arch => {
                        match build_arch_package(&package, &cli.sources, &cli.output) {
                            Ok(path) => println!("  Created: {}", path.display()),
                            Err(e) => { eprintln!("  Error building .pkg.tar.zst: {}", e); failed.push(format.to_string()); }
                        }
                    }
                    PackageFormat::AppImage => {
                        match build_appimage(&package, &cli.sources, &cli.output) {
                            Ok(path) => println!("  Created: {}", path.display()),
                            Err(e) => { eprintln!("  Error building .AppImage: {}", e); failed.push(format.to_string()); }
                        }
                    }
                    PackageFormat::Tarball => {
                        match build_tarball(&package, &cli.sources, &cli.output) {
                            Ok(path) => println!("  Created: {}", path.display()),
                            Err(e) => { eprintln!("  Error building .tar.gz: {}", e); failed.push(format.to_string()); }
                        }
                    }
                    _ => {}
                }
            }

            if !failed.is_empty() {
                return Err(std::io::Error::new(std::io::ErrorKind::Other, format!("failed formats: {}", failed.join(", "))));
            }

            println!("\nDone! Packages created in: {}", cli.output);
        }
        _ => {
            eprintln!("Unknown command. Use --help for usage.");
            std::process::exit(1);
        }
    }

    Ok(())
}