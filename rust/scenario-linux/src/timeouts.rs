use std::time::Duration;

pub const STEP_TIMEOUT: Duration = Duration::from_secs(15);
pub const STEP_DEADLINE: Duration = Duration::from_secs(90);
pub const APP_LAUNCH_TIMEOUT: Duration = Duration::from_secs(60);
pub const APP_STOP_TIMEOUT: Duration = Duration::from_secs(30);
pub const APP_TERM_GRACE: Duration = Duration::from_secs(2);
pub const APP_KILL_GRACE: Duration = Duration::from_secs(10);
pub const PROVIDER_HELLO_TIMEOUT: Duration = Duration::from_secs(15);
pub const PROVIDER_ROUTES_TIMEOUT: Duration = Duration::from_secs(15);
pub const PROVIDER_TERM_GRACE: Duration = Duration::from_secs(2);
pub const PROVIDER_STOP_TIMEOUT: Duration = Duration::from_secs(15);
pub const XVFB_START_TIMEOUT: Duration = Duration::from_secs(10);
pub const A11Y_READY_TIMEOUT: Duration = Duration::from_secs(30);
pub const A11Y_PROBE_TIMEOUT: Duration = Duration::from_secs(5);
pub const FOCUS_MOVE_TIMEOUT: Duration = Duration::from_secs(3);
pub const POPOVER_SHOW_TIMEOUT: Duration = Duration::from_secs(5);
pub const XVFB_STOP_TIMEOUT: Duration = Duration::from_secs(15);
pub const SCENARIO_TIMEOUT: Duration = Duration::from_secs(180);
pub const SUPERVISOR_GRACE: Duration = Duration::from_secs(60);
pub const POLL_INTERVAL: Duration = Duration::from_millis(250);
pub const DBUS_SAMPLE_WINDOW: Duration = Duration::from_secs(2);
pub const PRESS_SETTLE: Duration = Duration::from_millis(500);
pub const PARENT_POLL_INTERVAL: Duration = Duration::from_millis(300);
pub const DEBUG_DUMP_TIMEOUT: Duration = Duration::from_secs(10);

pub const TREE_NODE_LIMIT: usize = 12_000;
pub const TREE_DUMP_LINE_LIMIT: usize = 3000;
pub const APP_STDERR_TAIL_LINES: usize = 120;
