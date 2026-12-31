//! Asks Windows for full speed. On battery, it runs programs that have no
//! window in front of the user at about a third of that
//! (docs/decisions/0026).

use windows::Win32::System::Threading::{
    GetCurrentProcess, PROCESS_POWER_THROTTLING_CURRENT_VERSION,
    PROCESS_POWER_THROTTLING_EXECUTION_SPEED, PROCESS_POWER_THROTTLING_STATE,
    ProcessPowerThrottling, SetProcessInformation,
};

/// As long as this is there, the whole program runs at full speed.
pub struct FullSpeed(());

impl FullSpeed {
    pub fn ask() -> Self {
        never_slow_down(PROCESS_POWER_THROTTLING_EXECUTION_SPEED);
        Self(())
    }
}

impl Drop for FullSpeed {
    fn drop(&mut self) {
        never_slow_down(0);
    }
}

/// `ways` are the ways to slow a program down that Windows mustn't use on this
/// one. It's up to Windows what to do about the others.
fn never_slow_down(ways: u32) {
    let state = PROCESS_POWER_THROTTLING_STATE {
        Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
        ControlMask: ways,
        StateMask: 0,
    };
    // If that fails, everything takes longer, but it's done all the same.
    let _ = unsafe {
        SetProcessInformation(
            GetCurrentProcess(),
            ProcessPowerThrottling,
            (&raw const state).cast(),
            size_of_val(&state) as u32,
        )
    };
}

#[cfg(test)]
mod tests {
    use windows::Win32::System::Threading::GetProcessInformation;

    use super::*;

    #[test]
    fn windows_does_as_asked() {
        let decided = || {
            let mut state = PROCESS_POWER_THROTTLING_STATE {
                Version: PROCESS_POWER_THROTTLING_CURRENT_VERSION,
                ..Default::default()
            };
            let size = size_of_val(&state) as u32;
            let into = (&raw mut state).cast();
            let process = unsafe { GetCurrentProcess() };
            unsafe { GetProcessInformation(process, ProcessPowerThrottling, into, size) }
                .expect("an answer");
            (state.ControlMask, state.StateMask)
        };
        let speed = FullSpeed::ask();
        assert_eq!(decided(), (PROCESS_POWER_THROTTLING_EXECUTION_SPEED, 0));
        drop(speed);
        assert_eq!(decided(), (0, 0));
    }
}
