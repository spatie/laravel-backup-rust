---
title: Commands
weight: 4
---

Register `Command` implementations through a provider. Commands receive an explicit runtime and a slice of arguments, then return output and an exit code. Argument parsing belongs to each command; there is no PHP signature parser. The CLI uses Clap only for the outer command selection.

```rust
use std::sync::Arc;
use spatie_laravel_contracts::{Command, CommandOutput, Result, Runtime};
use spatie_laravel_standin::Application;

struct Greet;
impl Command for Greet {
    fn name(&self) -> &'static str { "demo:greet" }
    fn run(&self, _: &dyn Runtime, args: &[String]) -> Result<CommandOutput> {
        Ok(CommandOutput { exit_code: 0, stdout: format!("Hello {}!\n", args.join(" ")) })
    }
}
let mut app = Application::default();
app.commands_mut().register(Arc::new(Greet))?;
assert_eq!(app.run("demo:greet", &["Freek".into()])?.stdout, "Hello Freek!\n");
# Ok::<(), spatie_laravel_contracts::Error>(())
```

Run the included probe with `cargo run --locked --bin standin-artisan -- health:check`. `list` prints sorted registered command names. Unknown commands and command errors exit unsuccessfully and print the error on stderr. The runtime preserves a command's nonzero exit code. There is no scheduler, interactive prompting, progress display, or signal handling layer.
