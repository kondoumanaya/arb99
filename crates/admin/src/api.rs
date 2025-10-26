use arb99_common::{BotMode, Result};
use std::sync::{Arc, RwLock};

#[derive(Debug, Clone)]
pub struct AdminState {
    pub mode: BotMode,
    pub drain_requested: bool,
    pub kill_switch: bool,
}

impl Default for AdminState {
    fn default() -> Self {
        Self {
            mode: BotMode::Monitoring,
            drain_requested: false,
            kill_switch: false,
        }
    }
}

pub struct AdminApi {
    state: Arc<RwLock<AdminState>>,
}

impl AdminApi {
    pub fn new() -> Self {
        Self {
            state: Arc::new(RwLock::new(AdminState::default())),
        }
    }

    pub fn set_mode(&self, mode: BotMode) -> Result<()> {
        if let Ok(mut state) = self.state.write() {
            state.mode = mode;
            tracing::info!(?mode, "Mode changed");
        }
        Ok(())
    }

    pub fn get_mode(&self) -> BotMode {
        self.state
            .read()
            .map(|s| s.mode)
            .unwrap_or(BotMode::Monitoring)
    }

    pub fn request_drain(&self) -> Result<()> {
        if let Ok(mut state) = self.state.write() {
            state.drain_requested = true;
            tracing::warn!("Drain requested");
        }
        Ok(())
    }

    pub fn is_drain_requested(&self) -> bool {
        self.state
            .read()
            .map(|s| s.drain_requested)
            .unwrap_or(false)
    }

    pub fn activate_kill_switch(&self) -> Result<()> {
        if let Ok(mut state) = self.state.write() {
            state.kill_switch = true;
            state.mode = BotMode::Monitoring;
            tracing::error!("Kill switch activated");
        }
        Ok(())
    }

    pub fn is_kill_switch_active(&self) -> bool {
        self.state.read().map(|s| s.kill_switch).unwrap_or(false)
    }

    pub fn reset_kill_switch(&self) -> Result<()> {
        if let Ok(mut state) = self.state.write() {
            state.kill_switch = false;
            tracing::info!("Kill switch reset");
        }
        Ok(())
    }

    pub fn get_state(&self) -> AdminState {
        self.state.read().map(|s| s.clone()).unwrap_or_default()
    }
}

impl Default for AdminApi {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_admin_api_mode() {
        let api = AdminApi::new();
        assert_eq!(api.get_mode(), BotMode::Monitoring);

        api.set_mode(BotMode::Active).unwrap();
        assert_eq!(api.get_mode(), BotMode::Active);
    }

    #[test]
    fn test_admin_api_drain() {
        let api = AdminApi::new();
        assert!(!api.is_drain_requested());

        api.request_drain().unwrap();
        assert!(api.is_drain_requested());
    }

    #[test]
    fn test_admin_api_kill_switch() {
        let api = AdminApi::new();
        assert!(!api.is_kill_switch_active());

        api.activate_kill_switch().unwrap();
        assert!(api.is_kill_switch_active());
        assert_eq!(api.get_mode(), BotMode::Monitoring);

        api.reset_kill_switch().unwrap();
        assert!(!api.is_kill_switch_active());
    }
}
