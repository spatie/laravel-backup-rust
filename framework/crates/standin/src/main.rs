use clap::Parser;
use spatie_laravel_contracts::{Command, CommandOutput, Result, Runtime, ServiceProvider};
use spatie_laravel_standin::{Application, JsonConfig};
use std::{process::ExitCode, sync::Arc};

#[derive(Parser)]
#[command(about = "Local stand-in command runner, not Laravel Artisan")]
struct Arguments {
    #[arg(default_value = "list")]
    command: String,
    #[arg(trailing_var_arg = true, allow_hyphen_values = true)]
    arguments: Vec<String>,
}

struct HealthCheck;

impl Command for HealthCheck {
    fn name(&self) -> &'static str {
        "health:check"
    }
    fn run(&self, _runtime: &dyn Runtime, args: &[String]) -> Result<CommandOutput> {
        if !args.is_empty() {
            return Err(spatie_laravel_contracts::Error::Invalid(
                "health:check accepts no arguments".into(),
            ));
        }
        Ok(CommandOutput {
            exit_code: 0,
            stdout: "Stand-in runtime ready.\n".into(),
        })
    }
}

struct DemoProvider;

impl ServiceProvider for DemoProvider {
    fn register(&self, runtime: &mut dyn Runtime) -> Result<()> {
        runtime.commands_mut().register(Arc::new(HealthCheck))
    }
}

fn run(args: Arguments) -> Result<u8> {
    let mut app = Application::boot(JsonConfig::default(), &[&DemoProvider])?;
    if args.command == "list" {
        println!("{}", app.commands().names().join("\n"));
        return Ok(0);
    }
    let output = app.run(&args.command, &args.arguments)?;
    print!("{}", output.stdout);
    Ok(output.exit_code)
}

fn main() -> ExitCode {
    match run(Arguments::parse()) {
        Ok(code) => ExitCode::from(code),
        Err(error) => {
            eprintln!("{error}");
            ExitCode::FAILURE
        }
    }
}
