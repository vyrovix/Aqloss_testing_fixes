use anyhow::{bail, Context, Result};
use base64::Engine;
use std::env;
use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus};

const APP_BINARY: &str = "Aqloss";
const APP_ID: &str = "xyz.nokarin.aqloss";

fn run(program: &OsStr, args: &[&OsStr], cwd: &Path) -> Result<()> {
    println!(
        "+ {} {}",
        program.to_string_lossy(),
        args.iter()
            .map(|a| a.to_string_lossy())
            .collect::<Vec<_>>()
            .join(" ")
    );
    let status = Command::new(program)
        .args(args)
        .current_dir(cwd)
        .status()
        .with_context(|| format!("could not start {}", program.to_string_lossy()))?;
    ensure_success(status, program)
}

fn ensure_success(status: ExitStatus, program: &OsStr) -> Result<()> {
    if !status.success() {
        bail!(
            "{} exited with status {}",
            program.to_string_lossy(),
            status
        );
    }
    Ok(())
}

fn find_on_path(name: &str) -> Result<PathBuf> {
    let path = env::var_os("PATH").context("PATH is not set")?;
    for directory in env::split_paths(&path) {
        let candidate = directory.join(name);
        if candidate.is_file() {
            return Ok(candidate.canonicalize().unwrap_or(candidate));
        }
    }
    bail!("{name} was not found on PATH")
}

fn find_named(
    root: &Path,
    name: &str,
    preferred_mode: FlutterBuildMode,
    allow_other_mode_fallback: bool,
) -> Result<PathBuf> {
    let mut matches = Vec::new();
    let mut pending = vec![root.to_path_buf()];
    while let Some(directory) = pending.pop() {
        let entries = match fs::read_dir(&directory) {
            Ok(entries) => entries,
            Err(_) => continue,
        };
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                pending.push(path);
            } else if path.file_name() == Some(OsStr::new(name)) {
                matches.push(path);
            }
        }
    }

    matches.sort_by_key(|path| {
        let text = path
            .strip_prefix(root)
            .unwrap_or(path)
            .to_string_lossy()
            .to_ascii_lowercase();
        let preferred = text.contains(preferred_mode.as_str());
        let other_mode = match preferred_mode {
            FlutterBuildMode::Debug => text.contains("release") || text.contains("profile"),
            FlutterBuildMode::Release => text.contains("debug") || text.contains("profile"),
        };
        let linux_x64 = text.contains("linux-x64");
        (
            if preferred {
                0
            } else if other_mode {
                2
            } else {
                1
            },
            if linux_x64 { 0 } else { 1 },
            text,
        )
    });
    let selected = matches.into_iter().next().with_context(|| {
        format!(
            "{name} for Flutter {} mode was not found below {}. Run `flutter precache --linux` and retry",
            preferred_mode.as_str(),
            root.display()
        )
    })?;
    let relative = selected
        .strip_prefix(root)
        .unwrap_or(&selected)
        .to_string_lossy()
        .to_ascii_lowercase();
    let is_other_mode = match preferred_mode {
        FlutterBuildMode::Debug => relative.contains("release") || relative.contains("profile"),
        FlutterBuildMode::Release => relative.contains("debug") || relative.contains("profile"),
    };
    if is_other_mode && !allow_other_mode_fallback {
        bail!(
            "found {name} for the wrong Flutter build mode at {}; requested {} mode",
            selected.display(),
            preferred_mode.as_str()
        );
    }
    Ok(selected)
}

fn copy_dir(source: &Path, destination: &Path) -> Result<()> {
    fs::create_dir_all(destination)?;
    for entry in
        fs::read_dir(source).with_context(|| format!("cannot read {}", source.display()))?
    {
        let entry = entry?;
        let source_path = entry.path();
        let destination_path = destination.join(entry.file_name());
        if source_path.is_dir() {
            copy_dir(&source_path, &destination_path)?;
        } else {
            fs::copy(&source_path, &destination_path).with_context(|| {
                format!(
                    "cannot copy {} to {}",
                    source_path.display(),
                    destination_path.display()
                )
            })?;
        }
    }
    Ok(())
}

fn copy_file(source: &Path, destination: &Path) -> Result<()> {
    if let Some(parent) = destination.parent() {
        fs::create_dir_all(parent)?;
    }
    fs::copy(source, destination).with_context(|| {
        format!(
            "cannot copy {} to {}",
            source.display(),
            destination.display()
        )
    })?;
    Ok(())
}

fn cargo_target_dir(root: &Path) -> PathBuf {
    match env::var_os("CARGO_TARGET_DIR").map(PathBuf::from) {
        Some(path) if path.is_absolute() => path,
        Some(path) => root.join(path),
        None => root.join("target"),
    }
}

fn project_root() -> Result<PathBuf> {
    let current = env::current_dir().context("cannot determine current directory")?;
    current
        .ancestors()
        .find(|path| {
            path.join("Cargo.toml").is_file()
                && path.join("pubspec.yaml").is_file()
                && path.join("tools/aqloss-build/Cargo.toml").is_file()
        })
        .map(Path::to_path_buf)
        .context("could not find the Aqloss repository root; run Cargo from inside the repository")
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum FlutterBuildMode {
    Debug,
    Release,
}

impl FlutterBuildMode {
    fn as_str(self) -> &'static str {
        match self {
            Self::Debug => "debug",
            Self::Release => "release",
        }
    }
}

fn profile_from_executable_path(executable: &Path) -> Option<String> {
    executable
        .parent()
        .and_then(Path::file_name)
        .and_then(OsStr::to_str)
        .map(str::to_owned)
        .filter(|profile| !profile.is_empty())
}

fn cargo_profile_output_directory(profile: &str) -> &str {
    match profile {
        "dev" | "debug" | "test" => "debug",
        "release" | "bench" => "release",
        custom => custom,
    }
}

fn selected_cargo_profile() -> Result<String> {
    if let Some(profile) = env::var_os("AQLOSS_CARGO_PROFILE") {
        let profile = profile
            .into_string()
            .map_err(|_| anyhow::anyhow!("AQLOSS_CARGO_PROFILE is not valid UTF-8"))?;
        if !profile.trim().is_empty() {
            return Ok(profile);
        }
    }

    let executable = env::current_exe().context("cannot determine aqloss-build executable path")?;
    profile_from_executable_path(&executable).with_context(|| {
        format!(
            "cannot infer Cargo profile from executable path {}; set AQLOSS_CARGO_PROFILE to the profile name",
            executable.display()
        )
    })
}

fn flutter_mode_for_profile(root: &Path, profile: &str) -> Result<FlutterBuildMode> {
    let manifest_path = root.join("Cargo.toml");
    let manifest_text = fs::read_to_string(&manifest_path)
        .with_context(|| format!("cannot read {}", manifest_path.display()))?;
    let manifest: toml::Value = toml::from_str(&manifest_text)
        .with_context(|| format!("cannot parse {}", manifest_path.display()))?;
    resolve_flutter_mode(profile, &manifest, &mut Vec::new())
}

fn resolve_flutter_mode(
    profile: &str,
    manifest: &toml::Value,
    visited: &mut Vec<String>,
) -> Result<FlutterBuildMode> {
    match profile {
        "dev" | "debug" | "test" => return Ok(FlutterBuildMode::Debug),
        "release" | "bench" => return Ok(FlutterBuildMode::Release),
        _ => {}
    }

    if visited
        .iter()
        .any(|visited_profile| visited_profile == profile)
    {
        bail!(
            "Cargo profile inheritance cycle detected: {} -> {profile}",
            visited.join(" -> ")
        );
    }

    let profile_definition = manifest
        .get("profile")
        .and_then(toml::Value::as_table)
        .and_then(|profiles| profiles.get(profile))
        .and_then(toml::Value::as_table)
        .with_context(|| {
            format!(
                "Cargo profile `{profile}` is not defined in Cargo.toml; define it with an `inherits = \"dev\"` or `inherits = \"release\"` setting"
            )
        })?;
    let inherited_profile = profile_definition
        .get("inherits")
        .and_then(toml::Value::as_str)
        .with_context(|| {
            format!("Cargo profile `{profile}` must specify which profile it inherits from")
        })?;

    visited.push(profile.to_owned());
    let mode = resolve_flutter_mode(inherited_profile, manifest, visited);
    visited.pop();
    mode
}

fn build(root: &Path, cargo_profile: &str) -> Result<PathBuf> {
    if !cfg!(target_os = "linux") {
        bail!("Aqloss is currently configured for Linux builds only");
    }

    let flutter_mode = flutter_mode_for_profile(root, cargo_profile)?;
    println!(
        "Building Rust profile `{cargo_profile}` and Flutter `{}` mode",
        flutter_mode.as_str()
    );

    let flutter = find_on_path("flutter")?;
    let cargo = find_on_path("cargo")?;
    let flutter_root = env::var_os("FLUTTER_ROOT")
        .map(PathBuf::from)
        .or_else(|| {
            flutter
                .parent()
                .and_then(Path::parent)
                .map(Path::to_path_buf)
        })
        .context("could not determine Flutter SDK root; set FLUTTER_ROOT")?;

    run(
        flutter.as_os_str(),
        &[OsStr::new("pub"), OsStr::new("get")],
        root,
    )?;
    run(
        flutter.as_os_str(),
        &[OsStr::new("precache"), OsStr::new("--linux")],
        root,
    )?;

    let workspace_manifest = root.join("Cargo.toml");
    run(
        cargo.as_os_str(),
        &[
            OsStr::new("build"),
            OsStr::new("--profile"),
            OsStr::new(cargo_profile),
            OsStr::new("--manifest-path"),
            workspace_manifest.as_os_str(),
            OsStr::new("--package"),
            OsStr::new("aqloss_rust_core"),
            OsStr::new("--package"),
            OsStr::new("aqloss-linux-runner"),
        ],
        root,
    )?;

    let flutter_output = root.join(format!("build/aqloss_flutter/{}", flutter_mode.as_str()));
    if flutter_output.exists() {
        fs::remove_dir_all(&flutter_output)?;
    }
    fs::create_dir_all(&flutter_output)?;
    let output_arg = format!("--output={}", flutter_output.display());
    let dart_defines_arg = env::var("AQLOSS_CHANNEL").ok().map(|channel| {
        let define = format!("AQLOSS_CHANNEL={channel}");
        format!(
            "-dDartDefines={}",
            base64::engine::general_purpose::URL_SAFE.encode(define)
        )
    });
    let is_debug = flutter_mode == FlutterBuildMode::Debug;
    let tree_shake_icons_arg = format!("-dTreeShakeIcons={}", !is_debug);
    let track_widget_creation_arg = format!("-dTrackWidgetCreation={is_debug}");
    let build_mode_arg = format!("-dBuildMode={}", flutter_mode.as_str());
    let assemble_target = format!("{}_bundle_linux-x64_assets", flutter_mode.as_str());
    let mut assemble_args = vec![
        OsStr::new("assemble"),
        OsStr::new(output_arg.as_str()),
        OsStr::new("-dTargetPlatform=linux-x64"),
        OsStr::new("-dTargetFile=lib/main.dart"),
        OsStr::new(build_mode_arg.as_str()),
        OsStr::new(tree_shake_icons_arg.as_str()),
        OsStr::new("-dDartObfuscation=false"),
        OsStr::new(track_widget_creation_arg.as_str()),
    ];
    if let Some(define) = dart_defines_arg.as_deref() {
        assemble_args.push(OsStr::new(define));
    }
    assemble_args.push(OsStr::new(assemble_target.as_str()));
    run(flutter.as_os_str(), &assemble_args, root)?;

    let engine_artifacts = flutter_root.join("bin/cache/artifacts/engine");
    let engine = find_named(
        &engine_artifacts,
        "libflutter_linux_gtk.so",
        flutter_mode,
        false,
    )?;
    let icu_data = find_named(&engine_artifacts, "icudtl.dat", flutter_mode, true)?;
    let native_output = cargo_target_dir(root).join(cargo_profile_output_directory(cargo_profile));
    let runner = native_output.join(APP_BINARY);
    let rust_core = native_output.join("libaqloss_rust_core.so");
    let app_so = flutter_output.join("lib/libapp.so");
    let flutter_assets = flutter_output.join("flutter_assets");

    for required in [&runner, &rust_core, &flutter_assets, &engine, &icu_data] {
        if !required.exists() {
            bail!("expected build artifact is missing: {}", required.display());
        }
    }
    if is_debug {
        let kernel_blob = flutter_assets.join("kernel_blob.bin");
        if !kernel_blob.is_file() {
            bail!(
                "Flutter debug bundle is missing {}; the debug JIT bundle was not assembled correctly",
                kernel_blob.display()
            );
        }
    } else if !app_so.is_file() {
        bail!(
            "Flutter release bundle is missing {}; the release AOT bundle was not assembled correctly",
            app_so.display()
        );
    }

    let bundle = root.join(format!("build/linux/x64/{}/bundle", flutter_mode.as_str()));
    if bundle.exists() {
        fs::remove_dir_all(&bundle)?;
    }
    fs::create_dir_all(&bundle)?;
    copy_file(&runner, &bundle.join(APP_BINARY))?;
    if app_so.is_file() {
        copy_file(&app_so, &bundle.join("lib/libapp.so"))?;
    }
    copy_file(&rust_core, &bundle.join("lib/libaqloss_rust_core.so"))?;
    copy_file(&engine, &bundle.join("lib/libflutter_linux_gtk.so"))?;
    copy_file(&icu_data, &bundle.join("data/icudtl.dat"))?;
    copy_dir(&flutter_assets, &bundle.join("data/flutter_assets"))?;

    println!("Built {APP_ID} at {}", bundle.display());
    println!("Launch with: {}", bundle.join(APP_BINARY).display());
    Ok(bundle)
}

fn main() -> Result<()> {
    let root = project_root()?;
    let command = env::args().nth(1).unwrap_or_else(|| "run".to_owned());
    match command.as_str() {
        "build" | "release" => {
            build(&root, &selected_cargo_profile()?)?;
        }
        "run" => {
            let bundle = build(&root, &selected_cargo_profile()?)?;
            let status = Command::new(bundle.join(APP_BINARY))
                .current_dir(&bundle)
                .status()?;
            ensure_success(status, OsStr::new(APP_BINARY))?;
        }
        "clean" => {
            for target in [root.join("build/linux"), root.join("build/aqloss_flutter")] {
                if target.exists() {
                    fs::remove_dir_all(target)?;
                }
            }
            println!("Removed Linux application bundles");
        }
        other => bail!("unknown command `{other}`; use build, run, or clean"),
    }
    Ok(())
}

#[cfg(test)]
mod profile_tests {
    use super::{
        cargo_profile_output_directory, profile_from_executable_path, resolve_flutter_mode,
        FlutterBuildMode,
    };
    use std::path::Path;

    #[test]
    fn debug_profile_selects_flutter_debug_mode() {
        let manifest: toml::Value = toml::from_str(
            r#"
            [profile.debug]
            inherits = "dev"
            "#,
        )
        .unwrap();

        assert_eq!(
            resolve_flutter_mode("debug", &manifest, &mut Vec::new()).unwrap(),
            FlutterBuildMode::Debug
        );
    }

    #[test]
    fn release_profile_selects_flutter_release_mode() {
        let manifest: toml::Value = toml::from_str("[profile.release]\n").unwrap();
        assert_eq!(
            resolve_flutter_mode("release", &manifest, &mut Vec::new()).unwrap(),
            FlutterBuildMode::Release
        );
    }

    #[test]
    fn fullnative_inherits_flutter_release_mode() {
        let manifest: toml::Value = toml::from_str(
            r#"
            [profile.fullnative]
            inherits = "release"
            "#,
        )
        .unwrap();

        assert_eq!(
            resolve_flutter_mode("fullnative", &manifest, &mut Vec::new()).unwrap(),
            FlutterBuildMode::Release
        );
    }

    #[test]
    fn custom_profiles_follow_their_inheritance_chain() {
        let manifest: toml::Value = toml::from_str(
            r#"
            [profile.debug]
            inherits = "dev"

            [profile.local-debug]
            inherits = "debug"
            "#,
        )
        .unwrap();

        assert_eq!(
            resolve_flutter_mode("local-debug", &manifest, &mut Vec::new()).unwrap(),
            FlutterBuildMode::Debug
        );
    }

    #[test]
    fn profile_inheritance_cycles_are_rejected() {
        let manifest: toml::Value = toml::from_str(
            r#"
            [profile.first]
            inherits = "second"

            [profile.second]
            inherits = "first"
            "#,
        )
        .unwrap();

        assert!(resolve_flutter_mode("first", &manifest, &mut Vec::new()).is_err());
    }

    #[test]
    fn built_in_profiles_use_cargo_output_directory_names() {
        assert_eq!(cargo_profile_output_directory("debug"), "debug");
        assert_eq!(cargo_profile_output_directory("dev"), "debug");
        assert_eq!(cargo_profile_output_directory("release"), "release");
        assert_eq!(cargo_profile_output_directory("bench"), "release");
        assert_eq!(cargo_profile_output_directory("fullnative"), "fullnative");
    }

    #[test]
    fn executable_profile_is_taken_from_the_parent_directory() {
        let executable = Path::new("/tmp/aqloss-target/fullnative/aqloss-build");
        assert_eq!(
            profile_from_executable_path(executable).as_deref(),
            Some("fullnative")
        );
    }
}
