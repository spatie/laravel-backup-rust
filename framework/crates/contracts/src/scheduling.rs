//! Registration contract. Hosts own polling, overlap locks, and process supervision.
use crate::Result;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScheduledCommand {
    pub command: String,
    pub arguments: Vec<String>,
    /// Five-field cron expression.
    pub expression: String,
    pub timezone: String,
}

pub trait Scheduler {
    fn register(&mut self, task: ScheduledCommand) -> Result<()>;
    fn tasks(&self) -> &[ScheduledCommand];
}
