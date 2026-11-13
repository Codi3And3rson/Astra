//! Trusted-owner cancellation and parent lifetime. No worker authority.
use super::*;
use windows_sys::Win32::{Foundation::*, System::Threading::*};
pub struct Cancellation { path: PathBuf, parent: HANDLE }
impl Cancellation {
    pub fn new(root: &Path, id: &str, parent: Option<u32>) -> Result<Self> {
        id_ok(id)?;
        let handle = if let Some(pid) = parent {
            let h = unsafe { OpenProcess(PROCESS_SYNCHRONIZE, 0, pid) };
            ensure!(!h.is_null(), "parent process unavailable"); h
        } else { std::ptr::null_mut() };
        Ok(Self { path: root.join(format!("cancel-{id}")), parent: handle })
    }
    pub fn cancelled(&self) -> bool {
        self.path.exists() || (!self.parent.is_null() && unsafe { WaitForSingleObject(self.parent,0) } != WAIT_TIMEOUT)
    }
    pub fn check(&self) -> Result<()> { ensure!(!self.cancelled(), "inference cancelled"); Ok(()) }
}
impl Drop for Cancellation {
    fn drop(&mut self) { if !self.parent.is_null() { unsafe { CloseHandle(self.parent); } } }
}
