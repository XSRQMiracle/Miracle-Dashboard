use std::{env, path::PathBuf, process::Command};

use anyhow::{Context, Result, anyhow, bail};

fn main() -> Result<()> {
    let mut args = env::args().skip(1);
    match args.next().as_deref() {
        Some("bundle-web") => bundle_web(),
        Some("check") => {
            bundle_web()?;
            run("cargo", &["check", "--workspace"])
        }
        Some("release") => {
            bundle_web()?;
            run("cargo", &["build", "--release", "-p", "daemon"])
        }
        Some("help") | None => {
            println!("xtask commands:");
            println!("  bundle-web  Build the Svelte WebUI for daemon embedding");
            println!("  check       Build WebUI and run cargo check");
            println!("  release     Build WebUI and release daemon binary");
            Ok(())
        }
        Some(command) => bail!("unknown xtask command: {command}"),
    }
}

fn bundle_web() -> Result<()> {
    let root = repo_root()?;
    run_in(&root, "npm", &["--prefix", "web", "install"])?;
    run_in(&root, "npm", &["--prefix", "web", "run", "build"])
}

fn repo_root() -> Result<PathBuf> {
    let output = Command::new("git")
        .args(["rev-parse", "--show-toplevel"])
        .output()
        .context("locate git root")?;
    if !output.status.success() {
        return Err(anyhow!("git rev-parse failed"));
    }
    Ok(PathBuf::from(String::from_utf8(output.stdout)?.trim()))
}

fn run(command: &str, args: &[&str]) -> Result<()> {
    let cwd = env::current_dir().context("current directory")?;
    run_in(&cwd, command, args)
}

fn run_in(cwd: &PathBuf, command: &str, args: &[&str]) -> Result<()> {
    let mut command = Command::new(command);
    command.current_dir(cwd).args(args);

    if cfg!(target_os = "macos")
        && env::var_os("DEVELOPER_DIR").is_none()
        && PathBuf::from("/Library/Developer/CommandLineTools").exists()
    {
        command.env("DEVELOPER_DIR", "/Library/Developer/CommandLineTools");
    }

    let status = command
        .status()
        .with_context(|| format!("run command in {}", cwd.display()))?;
    if status.success() {
        Ok(())
    } else {
        bail!("command failed with {status}")
    }
}
