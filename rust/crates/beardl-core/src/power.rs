/// Guard that keeps the system awake while active downloads are running.
///
/// On Windows, `SetThreadExecutionState` is tracked per-thread, so a dedicated
/// background worker thread owns the execution state across the lifetime of the guard.
pub struct PreventSuspendGuard {
    active: bool,
    #[cfg(windows)]
    tx: Option<std::sync::mpsc::Sender<PowerCommand>>,
    #[cfg(windows)]
    worker: Option<std::thread::JoinHandle<()>>,
}

#[cfg(windows)]
enum PowerCommand {
    Set(bool),
    Shutdown,
}

impl Default for PreventSuspendGuard {
    fn default() -> Self {
        Self::new()
    }
}

impl std::fmt::Debug for PreventSuspendGuard {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PreventSuspendGuard")
            .field("active", &self.active)
            .finish()
    }
}

impl PreventSuspendGuard {
    pub fn new() -> Self {
        #[cfg(windows)]
        {
            let (tx, rx) = std::sync::mpsc::channel::<PowerCommand>();
            let worker = std::thread::Builder::new()
                .name("beardl-power-guard".to_string())
                .spawn(move || {
                    use windows_sys::Win32::System::Power::{
                        ES_CONTINUOUS, ES_SYSTEM_REQUIRED, SetThreadExecutionState,
                    };

                    let mut current_active = false;
                    while let Ok(cmd) = rx.recv() {
                        match cmd {
                            PowerCommand::Set(next) => {
                                if current_active != next {
                                    current_active = next;
                                    let flags = if next {
                                        ES_CONTINUOUS | ES_SYSTEM_REQUIRED
                                    } else {
                                        ES_CONTINUOUS
                                    };
                                    unsafe {
                                        SetThreadExecutionState(flags);
                                    }
                                }
                            }
                            PowerCommand::Shutdown => break,
                        }
                    }

                    if current_active {
                        unsafe {
                            SetThreadExecutionState(ES_CONTINUOUS);
                        }
                    }
                })
                .ok();

            Self {
                active: false,
                tx: worker.as_ref().map(|_| tx),
                worker,
            }
        }

        #[cfg(not(windows))]
        {
            Self { active: false }
        }
    }

    pub fn is_active(&self) -> bool {
        self.active
    }

    pub fn set_active(&mut self, active: bool) {
        if self.active == active {
            return;
        }
        self.active = active;

        #[cfg(windows)]
        if let Some(ref tx) = self.tx {
            let _ = tx.send(PowerCommand::Set(active));
        }
    }
}

impl Drop for PreventSuspendGuard {
    fn drop(&mut self) {
        self.active = false;
        #[cfg(windows)]
        {
            if let Some(tx) = self.tx.take() {
                let _ = tx.send(PowerCommand::Shutdown);
            }
            if let Some(worker) = self.worker.take() {
                let _ = worker.join();
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn assert_send<T: Send>() {}

    #[test]
    fn guard_transitions_cross_thread_and_drop_are_safe() {
        assert_send::<PreventSuspendGuard>();

        let mut guard = PreventSuspendGuard::new();
        assert!(!guard.is_active());

        guard.set_active(true);
        assert!(guard.is_active());

        // Redundant transition is a no-op
        guard.set_active(true);
        assert!(guard.is_active());

        // Moving across threads and dropping must clear execution state on the dedicated thread.
        let handle = std::thread::spawn(move || {
            guard.set_active(false);
            assert!(!guard.is_active());
            guard.set_active(true);
            assert!(guard.is_active());
            drop(guard);
        });
        handle.join().unwrap();
    }
}
