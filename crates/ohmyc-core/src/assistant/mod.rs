//! Desktop assistant panel domain: which agent sessions need attention.
//! Pure state and parsing live here; sockets, windows, and jumps live in the
//! desktop crate.

pub mod mapping;
pub mod persist;
pub mod store;
pub mod timeline_seed;
pub mod types;

pub use mapping::{AgentSpec, AssistantAgentId, AGENT_SPECS};
pub use store::{AssistantStore, SeedRow, ViewedReceipt};
pub use types::{
    is_codex_thread_id, parse_frame, AssistantAgent, AssistantSession, AssistantSnapshot, AssistantStatus, FrameError,
    HostEvent, JumpOutcome, SessionKey, SessionLocator, TurnOrder, WIRE_VERSION,
};
