//! Yardımcı süreçler: Tellal kapanınca onlar da kapanır.

use std::ffi::OsStr;
use std::os::unix::process::CommandExt;
use std::process::Command;

pub fn komut(program: impl AsRef<OsStr>) -> Command {
    let mut k = Command::new(program);
    // SAFETY: prctl, fork ile exec arasında çağrılması güvenli bir sistem çağrısıdır.
    unsafe {
        k.pre_exec(|| {
            libc::prctl(libc::PR_SET_PDEATHSIG, libc::SIGKILL);
            Ok(())
        });
    }
    k
}
