mod project;
use anyhow::{Context, Result};
use clap::{Arg, ArgAction, ArgMatches, Command, arg, value_parser};
use kiln_core::{clients, config, runtime, services::images, stack};
use std::path::PathBuf;

fn cli() -> Command {
    let mut cli = Command::new("Kiln")
        .version(project::KILN.version)
        .about("Manage local AI runtimes and coding sessions")
        .arg_required_else_help(true)
        .args_conflicts_with_subcommands(true)
        .arg(arg!(--"check-update" "Check for a new Kiln release").conflicts_with("update"))
        .arg(arg!(--update "Update Kiln and its installed widget"))
        .subcommand(
            Command::new("catalog")
                .about("Find, preview or install a model")
                .arg(arg!(<operation>).value_parser([
                    "engines",
                    "search",
                    "variants",
                    "installed",
                    "preview",
                    "install",
                ]))
                .arg(arg!(--data <JSON>).default_value("{}")),
        )
        .subcommand(
            Command::new("services")
                .about("Inspect or deploy a missing Compose service")
                .arg(arg!(<operation>).value_parser(["list", "install"]))
                .arg(arg!(--data <JSON>).default_value("{}")),
        )
        .subcommand(
            Command::new("images")
                .about("Check and manage service image versions")
                .arg(arg!(<operation>).value_parser([
                    "status",
                    "check",
                    "daily",
                    "manual",
                    "skip",
                    "unskip",
                    "update",
                    "rollback",
                    "update-all",
                ]))
                .arg(arg!([service]).value_parser(stack::SERVICES))
                .arg(arg!([tag]))
                .arg(arg!(--token <TOKEN>))
                .arg(
                    arg!(--data <JSON> "Reviewed plan from images update-all")
                        .conflicts_with_all(["service", "token"]),
                )
                .arg(arg!(--apply)),
        )
        .subcommand(
            Command::new("studio")
                .about("Choose a local engine, tune a profile or connect a frontend")
                .arg(
                    arg!(<operation>).value_parser(["status", "tune", "preview", "apply", "relay"]),
                )
                .arg(arg!(--data <JSON>).default_value("{}")),
        )
        .subcommand(
            Command::new("gateway")
                .about("Run one local API for every app and inspect its choices")
                .arg(arg!(<operation>).value_parser([
                    "status", "key", "learned", "prefer", "avoid", "forget", "serve", "voice",
                ]))
                .arg(arg!(--data <JSON>).default_value("{}")),
        )
        .subcommand(
            Command::new("knowledge")
                .about("Search your documents and manage what local models remember")
                .arg(arg!(<operation>).value_parser([
                    "status", "index", "unindex", "refresh", "search", "remember", "forget",
                ]))
                .arg(arg!(--data <JSON>).default_value("{}")),
        )
        .subcommand(Command::new("init").about("Prepare private Compose files"))
        .subcommand(
            Command::new("adopt")
                .about("Adopt a trusted Compose deployment")
                .arg(arg!(<directory>).value_parser(value_parser!(PathBuf))),
        )
        .subcommand(
            Command::new("list")
                .about("List services and models")
                .arg(arg!(--json)),
        )
        .subcommand(Command::new("routes").about("List LiteLLM aliases and fallbacks"))
        .subcommand(Command::new("webui").about("Open WebUI"))
        .subcommand(Command::new("gaming").arg(arg!(<mode>).value_parser(["on", "off"])))
        .subcommand(Command::new("switch").arg(arg!(<service>).value_parser(stack::GPU)));
    for action in ["start", "stop", "deploy", "update"] {
        let opt = if matches!(action, "start" | "stop") {
            arg!(--"expected-id" <ID>)
        } else {
            arg!(--apply).required(true)
        };
        cli = cli.subcommand(
            Command::new(action)
                .arg(arg!(<service>).value_parser(stack::SERVICES))
                .arg(opt),
        );
    }
    for action in [
        "opencode", "pi", "load", "unload", "pull", "remove", "create",
    ] {
        let mut cmd =
            Command::new(action).arg(Arg::new("model").value_name("RUNTIME/MODEL").required(true));
        if action == "remove" {
            cmd = cmd.arg(
                Arg::new("yes")
                    .long("yes")
                    .required(true)
                    .action(ArgAction::SetTrue),
            )
        }
        if action == "create" {
            cmd = cmd
                .arg(arg!([file]).value_parser(value_parser!(PathBuf)))
                .arg(arg!(--quantize <LEVEL>))
        }
        cli = cli.subcommand(cmd);
    }
    cli
}

async fn execute(action: &str, args: &ArgMatches) -> Result<i32> {
    let optional = |key: &str| {
        args.try_get_one::<String>(key)
            .ok()
            .flatten()
            .map(String::as_str)
    };
    let get = |key: &str| optional(key).unwrap();
    let data = match optional("data") {
        Some("-") => std::io::read_to_string(std::io::stdin())?,
        other => other.unwrap_or_default().into(),
    };
    match action {
        "studio" => kiln_core::studio::run(get("operation"), &data).await?,
        "gateway" => kiln_core::gateway::run(get("operation"), &data).await?,
        "knowledge" => kiln_core::knowledge::run(get("operation"), &data).await?,
        "catalog" => kiln_core::acquire::run(get("operation"), get("data")).await?,
        "images" => {
            let name = optional("service").unwrap_or_default();
            let tag = optional("tag").unwrap_or_default();
            let token = optional("token").unwrap_or_default();
            if get("operation") == "update-all" {
                let data = optional("data");
                anyhow::ensure!(
                    name.is_empty() && token.is_empty() && args.get_flag("apply") == data.is_some(),
                    "Review images update-all, then pass --data JSON --apply"
                );
                return images::update_all(data).await.map(|_| 0);
            }
            anyhow::ensure!(optional("data").is_none(), "--data requires update-all");
            match get("operation") {
                action @ ("update" | "rollback") => {
                    anyhow::ensure!(
                        args.get_flag("apply"),
                        "Review the service and pass --apply. Rollback cannot undo database migrations."
                    );
                    return images::apply(name, tag, token, action == "rollback")
                        .await
                        .map(|_| 0);
                }
                "check" => images::check().await?,
                "status" => (),
                op => images::preferences(op, name, tag, token)?,
            }
            println!("{}", images::status()?);
        }
        "services" => {
            if get("operation") == "list" {
                println!("{}", kiln_core::services::list().await?);
            } else {
                kiln_core::services::install(get("data")).await?;
            }
        }
        "init" => println!("{}", stack::initialize()?.display()),
        "adopt" => println!(
            "{}",
            stack::adopt(args.get_one::<PathBuf>("directory").unwrap())
                .await?
                .display()
        ),
        "list" => {
            let mut data = runtime::inventory().await?;
            if args.get_flag("json") {
                data["images"] = images::status().unwrap_or_default();
                data["update"] = project::status(false).unwrap_or_default();
                println!("{data}")
            } else {
                for (name, service) in data["services"].as_object().unwrap() {
                    println!("{name} {}", service["health"].as_str().unwrap());
                }
                for row in data["models"].as_array().unwrap() {
                    let state = match row["loaded"].as_bool() {
                        Some(true) => "loaded",
                        Some(false) => "idle",
                        None => "available",
                    };
                    println!("{} {state}", row["id"].as_str().unwrap());
                }
                for name in data["errors"].as_array().unwrap() {
                    eprintln!("{} unreachable", name.as_str().unwrap())
                }
            }
        }
        "routes" => println!("{}", serde_json::to_string_pretty(&stack::routes()?)?),
        "pi" | "opencode" => return clients::launch(action, get("model")).await,
        "deploy" | "update" => {
            let _lock = stack::install_lock()?;
            let dir = config()?.join("stack");
            stack::manifest(&dir).await?;
            let pull = if action == "update" {
                "always"
            } else {
                "missing"
            };
            stack::compose(
                &dir,
                &["up", "-d", "--pull", pull, "--no-deps", get("service")],
                3600,
            )
            .await?;
        }
        "start" | "stop" | "gaming" | "switch" | "webui" => {
            let current = stack::services().await?;
            let on = optional("mode") == Some("on");
            if on || matches!(action, "stop" | "switch") {
                eprintln!(
                    "Stopping services can trigger configured cloud fallbacks. Check kiln routes."
                )
            }
            match action {
                "gaming" => stack::gaming(on, &current).await?,
                "switch" => stack::switch(get("service"), &current).await?,
                "webui" => {
                    let url = current
                        .get("open-webui")
                        .and_then(|s| s.url.as_ref())
                        .context("No published WebUI address")?;
                    return Ok(tokio::process::Command::new("xdg-open")
                        .arg(url)
                        .status()
                        .await?
                        .code()
                        .unwrap_or(1));
                }
                _ => {
                    stack::control(action, get("service"), &current, optional("expected-id"))
                        .await?
                }
            }
        }
        _ => {
            runtime::manage(
                action,
                get("model"),
                args.try_get_one::<PathBuf>("file")
                    .ok()
                    .flatten()
                    .map(|p| p.as_path()),
                optional("quantize"),
            )
            .await?
        }
    }
    Ok(0)
}

fn run() -> Result<i32> {
    let args = cli().get_matches();
    if let Some((action, matches)) = args.subcommand() {
        return tokio::runtime::Builder::new_current_thread()
            .enable_all()
            .build()?
            .block_on(execute(action, matches));
    }
    if args.get_flag("update") {
        project::apply()?
    } else {
        println!("{}", project::status(true)?)
    }
    Ok(0)
}

fn main() {
    std::process::exit(run().unwrap_or_else(|error| {
        eprintln!("Kiln: {error}");
        1
    }))
}
