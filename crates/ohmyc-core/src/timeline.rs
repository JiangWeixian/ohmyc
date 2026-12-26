//! Timeline read layer — mirrors the Timeline plugin’s SQLite query behavior
//! and reads SQLite at `$OHMYC_HOME/timeline.db` (default
//! `~/.config/ohmyc/timeline.db`) via rusqlite. Legacy session dates are UTC;
//! usage-event days follow the local calendar.

mod dates;
mod db;
mod events;
mod heatmap;
mod session;
mod skill_usage;
mod types;
pub mod usage;

#[cfg(test)]
pub(crate) mod test_db;

pub use db::{default_db_path, open_db};
pub use events::events;
pub use heatmap::{heatmap, read_summary, summary};
pub use session::{projects, session, status, years};
pub use skill_usage::{skill_usage, skill_usage_for_agents};
pub use types::{
    DayEvents, EventsQuery, EventsResult, HeatmapPoint, HeatmapQuery, Metric, ProjectGroup, SessionDetail, SessionRow,
    SessionSkill, SessionTool, SkillUsage, SkillUsagePoint, TimelineStatus, TimelineSummary,
};

use dates::{date_to_utc_ms, generate_date_range, parse_ymd};
use events::TOKEN_TOTAL_SQL;
use heatmap::session_count;
