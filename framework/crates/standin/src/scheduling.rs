use chrono::{DateTime, Duration, Timelike, Utc};
use spatie_laravel_contracts::{
    CommandOutput, Error, Result, Runtime,
    scheduling::{ScheduledCommand, Scheduler},
};
use std::str::FromStr;

#[derive(Default)]
pub struct LocalScheduler {
    tasks: Vec<ScheduledCommand>,
    last_minute: Option<DateTime<Utc>>,
}
impl Scheduler for LocalScheduler {
    fn register(&mut self, task: ScheduledCommand) -> Result<()> {
        parse(&task)?;
        self.tasks.push(task);
        Ok(())
    }
    fn tasks(&self) -> &[ScheduledCommand] {
        &self.tasks
    }
}
impl LocalScheduler {
    /// Call at least once per minute. Missed minutes are not replayed.
    pub fn run_pending(
        &mut self,
        runtime: &dyn Runtime,
        now: DateTime<Utc>,
    ) -> Result<Vec<CommandOutput>> {
        let now = now
            .with_second(0)
            .and_then(|d| d.with_nanosecond(0))
            .ok_or_else(|| Error::Invalid("invalid clock".into()))?;
        if self.last_minute.is_some_and(|last| last >= now) {
            return Ok(Vec::new());
        }
        self.last_minute = Some(now);
        let mut results = Vec::new();
        for task in &self.tasks {
            let (schedule, timezone) = parse(task)?;
            let before = now
                .checked_sub_signed(Duration::minutes(1))
                .ok_or_else(|| Error::Invalid("clock underflow".into()))?
                .with_timezone(&timezone);
            if schedule
                .after(&before)
                .next()
                .is_some_and(|due| due.with_timezone(&Utc) == now)
            {
                results.push(
                    runtime
                        .commands()
                        .find(&task.command)?
                        .run(runtime, &task.arguments)?,
                );
            }
        }
        Ok(results)
    }
}
fn parse(task: &ScheduledCommand) -> Result<(cron::Schedule, chrono_tz::Tz)> {
    if task.expression.split_whitespace().count() != 5 {
        return Err(Error::Invalid(
            "expected a five-field cron expression".into(),
        ));
    }
    let schedule = cron::Schedule::from_str(&format!("0 {} *", task.expression))
        .map_err(|e| Error::Invalid(e.to_string()))?;
    let timezone = task
        .timezone
        .parse()
        .map_err(|e: chrono_tz::ParseError| Error::Invalid(e.to_string()))?;
    Ok((schedule, timezone))
}
