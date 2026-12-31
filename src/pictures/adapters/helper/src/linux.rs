// SPDX-License-Identifier: AGPL-3.0-or-later
// Additional permissions: LICENSE-EXCEPTIONS.md

//! Locks the program that decodes in, on Linux. See ADR-0055.

use landlock::{ABI, Access, AccessFs, AccessNet, Ruleset, RulesetAttr, RulesetError, Scope};
use rustix::process::{Resource, Rlimit, setrlimit};
use seccompiler::{
    BpfProgram, SeccompAction, SeccompCmpArgLen, SeccompCmpOp, SeccompCondition, SeccompFilter,
    SeccompRule, TargetArch,
};
use std::collections::BTreeMap;
use std::io;

/// The newest Landlock rules that we know. An older system applies the part that it knows.
const NEWEST: ABI = ABI::V6;

/// System calls that decoding needs with any arguments: memory, waiting, time, randomness, signals, the end.
const ALWAYS: [libc::c_long; 16] = [
    libc::SYS_close,
    libc::SYS_mmap,
    libc::SYS_munmap,
    libc::SYS_mremap,
    libc::SYS_mprotect,
    libc::SYS_brk,
    libc::SYS_madvise,
    libc::SYS_futex,
    libc::SYS_sched_yield,
    libc::SYS_clock_gettime,
    libc::SYS_getrandom,
    libc::SYS_rt_sigreturn,
    libc::SYS_rt_sigprocmask,
    libc::SYS_sigaltstack,
    libc::SYS_exit,
    libc::SYS_exit_group,
];

/// In this order: memory, no new rights, files and network, system calls.
pub fn lock(most: u64) -> io::Result<()> {
    limit_memory(most)?;
    rustix::thread::set_no_new_privs(true)?;
    // Without Landlock, seccomp still refuses every file and every connection.
    let _ = forbid_files_and_network();
    allow_only_decoding()
}

/// `RLIMIT_DATA` and not `RLIMIT_AS`, because the address space also holds the whole app and the stacks.
/// The limit cannot be raised again.
fn limit_memory(most: u64) -> io::Result<()> {
    let limit = Rlimit {
        current: Some(most),
        maximum: Some(most),
    };
    Ok(setrlimit(Resource::Data, limit)?)
}

fn forbid_files_and_network() -> Result<(), RulesetError> {
    Ruleset::default()
        .handle_access(AccessFs::from_all(NEWEST))?
        .handle_access(AccessNet::from_all(NEWEST))?
        .scope(Scope::from_all(NEWEST))?
        .create()?
        .restrict_self()?;
    Ok(())
}

/// Any other system call stops the program at once, in all its threads.
fn allow_only_decoding() -> io::Result<()> {
    let arch = TargetArch::try_from(std::env::consts::ARCH).map_err(io::Error::other)?;
    let rules = rules().map_err(io::Error::other)?;
    let filter = SeccompFilter::new(
        rules,
        SeccompAction::KillProcess,
        SeccompAction::Allow,
        arch,
    );
    let program: BpfProgram = filter
        .map_err(io::Error::other)?
        .try_into()
        .map_err(io::Error::other)?;
    seccompiler::apply_filter_all_threads(&program).map_err(io::Error::other)
}

/// Reading only the picture, writing only the answer and errors.
fn rules() -> Result<BTreeMap<i64, Vec<SeccompRule>>, seccompiler::BackendError> {
    let on = |descriptors: &[u64]| -> Result<Vec<SeccompRule>, seccompiler::BackendError> {
        let first = |fd| SeccompCondition::new(0, SeccompCmpArgLen::Dword, SeccompCmpOp::Eq, fd);
        descriptors
            .iter()
            .map(|fd| SeccompRule::new(vec![first(*fd)?]))
            .collect()
    };
    let mut rules: BTreeMap<_, _> = ALWAYS.iter().map(|call| (*call, Vec::new())).collect();
    rules.insert(libc::SYS_read, on(&[0])?);
    rules.insert(libc::SYS_write, on(&[1, 2])?);
    Ok(rules)
}
