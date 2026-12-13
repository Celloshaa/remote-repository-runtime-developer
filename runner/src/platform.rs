//! Host-platform boundary for Runner lifecycle and process/filesystem primitives.
//!
//! Phase 2 isolated the existing Unix implementation from the cross-platform core.
//! Phase 3 supplies native Windows implementations for process-tree ownership, process and
//! directory observation, exclusive locking, PowerShell execution, and user-bound secret
//! protection while preserving the existing Unix semantics.

use std::ffi::OsStr;
use std::fs::File;
use std::path::Path;
#[cfg(unix)]
use std::process::Command as StdCommand;

#[cfg(unix)]
use anyhow::Result;
use tokio::net::TcpStream;
#[cfg(unix)]
use tokio::process::Command as TokioCommand;
use tokio_util::sync::CancellationToken;

#[cfg(unix)]
mod imp {
    use super::*;
    use anyhow::Context;
    use std::os::fd::{AsRawFd, FromRawFd};
    use std::os::unix::ffi::OsStrExt;
    use std::os::unix::process::CommandExt as _;
    use std::{fs, io};

    pub(crate) fn validate_runner_host() -> Result<()> {
        Ok(())
    }

    pub(crate) fn replace_file(source: &Path, destination: &Path) -> Result<()> {
        fs::rename(source, destination).with_context(|| {
            format!(
                "cannot replace {} with {}",
                destination.display(),
                source.display()
            )
        })
    }

    pub(crate) fn available_space(path: &Path) -> Result<u64> {
        let path = std::ffi::CString::new(path.as_os_str().as_bytes())
            .context("storage path contains an interior NUL")?;
        let mut stats = std::mem::MaybeUninit::<libc::statvfs>::uninit();
        if unsafe { libc::statvfs(path.as_ptr(), stats.as_mut_ptr()) } != 0 {
            return Err(io::Error::last_os_error()).context("cannot inspect available disk space");
        }
        let stats = unsafe { stats.assume_init() };
        Ok((stats.f_bavail as u64).saturating_mul(stats.f_frsize as u64))
    }

    #[cfg(target_os = "linux")]
    pub(crate) fn notify_ready(socket: Option<&OsStr>) -> io::Result<()> {
        use std::os::linux::net::SocketAddrExt;
        use std::os::unix::net::{SocketAddr, UnixDatagram};

        let Some(socket) = socket else {
            return Ok(());
        };
        let bytes = socket.as_bytes();
        let address = match bytes.first() {
            Some(b'@') => SocketAddr::from_abstract_name(&bytes[1..])?,
            Some(b'/') => SocketAddr::from_pathname(socket)?,
            _ => {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidInput,
                    "NOTIFY_SOCKET must be an absolute or abstract Unix socket",
                ));
            }
        };
        let notifier = UnixDatagram::unbound()?;
        notifier.set_nonblocking(true)?;
        notifier.send_to_addr(b"READY=1", &address)?;
        Ok(())
    }

    #[cfg(not(target_os = "linux"))]
    pub(crate) fn notify_ready(socket: Option<&OsStr>) -> io::Result<()> {
        if socket.is_some() {
            return Err(io::Error::new(
                io::ErrorKind::Unsupported,
                "NOTIFY_SOCKET readiness is supported only by the Linux host",
            ));
        }
        Ok(())
    }

    pub(crate) async fn monitor_disconnect(stream: TcpStream) -> io::Result<()> {
        let descriptor = unsafe { libc::epoll_create1(libc::EPOLL_CLOEXEC) };
        if descriptor < 0 {
            return Err(io::Error::last_os_error());
        }
        let descriptor = unsafe { File::from_raw_fd(descriptor) };
        let mut event = libc::epoll_event {
            events: libc::EPOLLRDHUP as u32,
            u64: 0,
        };
        if unsafe {
            libc::epoll_ctl(
                descriptor.as_raw_fd(),
                libc::EPOLL_CTL_ADD,
                stream.as_raw_fd(),
                &mut event,
            )
        } < 0
        {
            return Err(io::Error::last_os_error());
        }
        let events = tokio::io::unix::AsyncFd::new(descriptor)?;
        let _ready = events.readable().await?;
        Ok(())
    }

    pub(crate) struct DirectoryEvents(tokio::io::unix::AsyncFd<File>);

    impl DirectoryEvents {
        pub(crate) fn new(directory: &Path) -> Result<Self> {
            let path = std::ffi::CString::new(directory.as_os_str().as_bytes())?;
            let descriptor = unsafe { libc::inotify_init1(libc::IN_CLOEXEC | libc::IN_NONBLOCK) };
            if descriptor < 0 {
                return Err(io::Error::last_os_error()).context("cannot open event observer");
            }
            let file = unsafe { File::from_raw_fd(descriptor) };
            let mask = libc::IN_MOVED_TO
                | libc::IN_CREATE
                | libc::IN_DELETE
                | libc::IN_CLOSE_WRITE
                | libc::IN_DELETE_SELF
                | libc::IN_MOVE_SELF;
            if unsafe { libc::inotify_add_watch(file.as_raw_fd(), path.as_ptr(), mask) } < 0 {
                return Err(io::Error::last_os_error()).context("cannot watch directory");
            }
            Ok(Self(tokio::io::unix::AsyncFd::new(file)?))
        }

        pub(crate) async fn changed(&self) -> Result<()> {
            loop {
                let mut ready = self.0.readable().await?;
                match ready.try_io(|descriptor| {
                    let mut buffer = [0u8; std::mem::size_of::<libc::inotify_event>()
                        + libc::NAME_MAX as usize
                        + 1];
                    let read = unsafe {
                        libc::read(
                            descriptor.as_raw_fd(),
                            buffer.as_mut_ptr().cast(),
                            buffer.len(),
                        )
                    };
                    if read < 0 {
                        return Err(io::Error::last_os_error());
                    }
                    let mut offset = 0;
                    let mut changed = false;
                    while offset + std::mem::size_of::<libc::inotify_event>() <= read as usize {
                        let event = unsafe {
                            buffer
                                .as_ptr()
                                .add(offset)
                                .cast::<libc::inotify_event>()
                                .read_unaligned()
                        };
                        if event.mask
                            & (libc::IN_IGNORED
                                | libc::IN_DELETE_SELF
                                | libc::IN_MOVE_SELF
                                | libc::IN_UNMOUNT)
                            != 0
                        {
                            return Err(io::Error::new(
                                io::ErrorKind::NotFound,
                                "watched directory disappeared",
                            ));
                        }
                        changed |=
                            event.mask & !libc::IN_CREATE != 0 || event.mask & libc::IN_ISDIR != 0;
                        offset += std::mem::size_of::<libc::inotify_event>() + event.len as usize;
                    }
                    Ok(changed)
                }) {
                    Ok(Ok(false)) => continue,
                    Ok(result) => {
                        return result.map(|_| ()).context("cannot read event notification");
                    }
                    Err(_) => continue,
                }
            }
        }
    }

    pub(crate) struct ProcessEvents(Option<tokio::io::unix::AsyncFd<File>>);

    impl ProcessEvents {
        pub(crate) fn new(pid: u32, _identity: &str) -> Result<Self> {
            let descriptor = unsafe { libc::syscall(libc::SYS_pidfd_open, pid, 0) };
            let process = if descriptor < 0 {
                let error = io::Error::last_os_error();
                if error.raw_os_error() != Some(libc::ESRCH) {
                    return Err(error).context("cannot observe process exit");
                }
                None
            } else {
                let file = unsafe { File::from_raw_fd(descriptor as i32) };
                Some(tokio::io::unix::AsyncFd::new(file)?)
            };
            Ok(Self(process))
        }

        pub(crate) async fn exited(&self) -> Result<()> {
            match &self.0 {
                Some(process) => process
                    .readable()
                    .await
                    .map(|_| ())
                    .context("cannot observe process"),
                None => Ok(()),
            }
        }

        pub(crate) fn was_missing_at_registration(&self) -> bool {
            self.0.is_none()
        }
    }

    pub(crate) struct ExclusiveFileLock {
        file: File,
    }

    impl ExclusiveFileLock {
        pub(crate) fn new(file: File, context: &'static str) -> Result<Self> {
            if unsafe { libc::flock(file.as_raw_fd(), libc::LOCK_EX) } != 0 {
                return Err(io::Error::last_os_error()).context(context);
            }
            Ok(Self { file })
        }
    }

    impl Drop for ExclusiveFileLock {
        fn drop(&mut self) {
            unsafe {
                libc::flock(self.file.as_raw_fd(), libc::LOCK_UN);
            }
        }
    }

    pub(crate) fn configure_std_process_group(command: &mut StdCommand) {
        command.process_group(0);
    }

    pub(crate) fn configure_tokio_process_group(command: &mut TokioCommand) {
        command.process_group(0);
    }

    pub(crate) struct ManagedProcessLaunch;

    impl ManagedProcessLaunch {
        pub(crate) fn assign(&self, _pid: u32) -> Result<()> {
            Ok(())
        }

        #[cfg(test)]
        pub(crate) fn assign_for_test(&self, _pid: u32) -> Result<()> {
            Ok(())
        }
    }

    pub(crate) struct ManagedProcessGuard;

    pub(crate) fn prepare_managed_process(_nonce: &str) -> Result<ManagedProcessLaunch> {
        Ok(ManagedProcessLaunch)
    }

    pub(crate) fn adopt_managed_process(_nonce: &str) -> Result<ManagedProcessGuard> {
        Ok(ManagedProcessGuard)
    }

    pub(crate) fn managed_process_matches(pid: u32, name: &str, value: &str) -> bool {
        let Ok(environment) = fs::read(format!("/proc/{pid}/environ")) else {
            return false;
        };
        let expected = format!("{name}={value}\0");
        environment
            .windows(expected.len())
            .any(|window| window == expected.as_bytes())
    }

    #[cfg(target_os = "linux")]
    fn linux_process_stat(pid: u32) -> Option<(char, u32, String)> {
        let stat = fs::read_to_string(format!("/proc/{pid}/stat")).ok()?;
        let fields = stat.rsplit_once(") ")?.1.split_whitespace().collect::<Vec<_>>();
        Some((
            fields.first()?.chars().next()?,
            fields.get(2)?.parse().ok()?,
            fields.get(19)?.to_string(),
        ))
    }

    #[cfg(target_os = "linux")]
    fn linux_process_tree(root: u32) -> Vec<(u32, String)> {
        let mut found = std::collections::BTreeSet::new();
        let mut pending = vec![root];
        while let Some(pid) = pending.pop() {
            if !found.insert(pid) {
                continue;
            }
            if let Ok(children) =
                fs::read_to_string(format!("/proc/{pid}/task/{pid}/children"))
            {
                pending.extend(
                    children
                        .split_whitespace()
                        .filter_map(|value| value.parse::<u32>().ok()),
                );
            }
        }
        found
            .into_iter()
            .filter_map(|pid| linux_process_stat(pid).map(|(_, _, start)| (pid, start)))
            .collect()
    }

    #[cfg(target_os = "linux")]
    fn linux_process_identity_is_live(pid: u32, start: &str) -> bool {
        linux_process_stat(pid)
            .is_some_and(|(state, _, current_start)| state != 'Z' && current_start == start)
    }

    #[cfg(target_os = "linux")]
    fn linux_process_group(group: u32) -> Result<Vec<(u32, String)>> {
        let mut identities = Vec::new();
        for entry in fs::read_dir("/proc").context("cannot enumerate Linux processes")? {
            let Ok(entry) = entry else {
                continue;
            };
            let Some(pid) = entry
                .file_name()
                .to_str()
                .and_then(|value| value.parse::<u32>().ok())
            else {
                continue;
            };
            if let Some((_, process_group, start)) = linux_process_stat(pid)
                && process_group == group
            {
                identities.push((pid, start));
            }
        }
        Ok(identities)
    }

    #[cfg(target_os = "linux")]
    fn terminate_process_identity(pid: u32, start: &str) -> Result<()> {
        if !linux_process_identity_is_live(pid, start) {
            return Ok(());
        }
        if unsafe { libc::kill(pid as i32, libc::SIGKILL) } != 0 {
            let error = io::Error::last_os_error();
            if error.raw_os_error() != Some(libc::ESRCH) {
                return Err(error).with_context(|| format!("cannot terminate process {pid}"));
            }
        }
        Ok(())
    }

    #[derive(Clone, Copy)]
    pub(crate) struct ShellTermination {
        pid: Option<u32>,
    }

    impl ShellTermination {
        pub(crate) fn terminate(&self) -> Result<()> {
            let Some(pid) = self.pid else {
                return Ok(());
            };
            terminate_process_tree(pid)
        }

        pub(crate) async fn terminate_and_wait(&self) -> Result<()> {
            let Some(pid) = self.pid else {
                return Ok(());
            };
            #[cfg(target_os = "linux")]
            {
                let mut identities = linux_process_tree(pid)
                    .into_iter()
                    .collect::<std::collections::BTreeMap<_, _>>();
                for (member, start) in linux_process_group(pid)? {
                    identities.insert(member, start);
                }
                terminate_process_tree(pid)?;
                for (descendant, start) in &identities {
                    terminate_process_identity(*descendant, start)?;
                }
                while identities.iter().any(|(descendant, start)| {
                    linux_process_identity_is_live(*descendant, start)
                }) {
                    tokio::time::sleep(std::time::Duration::from_millis(1)).await;
                }
                return Ok(());
            }
            #[cfg(not(target_os = "linux"))]
            {
                terminate_process_tree(pid)
            }
        }
    }

    pub(crate) struct ShellChild {
        child: tokio::process::Child,
    }

    impl ShellChild {
        pub(crate) fn termination(&self) -> ShellTermination {
            ShellTermination {
                pid: self.child.id(),
            }
        }

        pub(crate) async fn wait(&mut self) -> io::Result<std::process::ExitStatus> {
            self.child.wait().await
        }

        pub(crate) fn try_wait(&mut self) -> io::Result<Option<std::process::ExitStatus>> {
            self.child.try_wait()
        }

        pub(crate) fn take_stdout(&mut self) -> Option<tokio::process::ChildStdout> {
            self.child.stdout.take()
        }

        pub(crate) async fn wait_with_output(self) -> io::Result<std::process::Output> {
            self.child.wait_with_output().await
        }

        pub(crate) fn terminate_tree(&self) -> Result<()> {
            self.termination().terminate()
        }
    }

    fn shell_command(script: &str) -> TokioCommand {
        let shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/bash".to_string());
        let mut command = TokioCommand::new(shell);
        command.arg("-lc").arg(script);
        configure_tokio_process_group(&mut command);
        command
    }

    pub(crate) async fn spawn_captured_shell(script: &str, directory: &Path) -> Result<ShellChild> {
        let mut command = shell_command(script);
        command
            .current_dir(directory)
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .kill_on_drop(true);
        Ok(ShellChild {
            child: command.spawn().context("cannot launch shell command")?,
        })
    }

    pub(crate) async fn spawn_captured_shell_with_environment(
        script: &str,
        directory: &Path,
        environment: &std::collections::BTreeMap<String, String>,
    ) -> Result<ShellChild> {
        let mut command = shell_command(script);
        command
            .current_dir(directory)
            .envs(environment)
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .kill_on_drop(true);
        Ok(ShellChild {
            child: command.spawn().context("cannot launch shell command")?,
        })
    }

    pub(crate) async fn spawn_captured_program_with_environment(
        program: &Path,
        arguments: &[std::ffi::OsString],
        directory: &Path,
        environment: &std::collections::BTreeMap<String, String>,
    ) -> Result<ShellChild> {
        let mut command = TokioCommand::new(program);
        command
            .args(arguments)
            .current_dir(directory)
            .envs(environment)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::piped())
            .stderr(std::process::Stdio::piped())
            .kill_on_drop(true);
        configure_tokio_process_group(&mut command);
        Ok(ShellChild {
            child: command
                .spawn()
                .with_context(|| format!("cannot launch {}", program.display()))?,
        })
    }

    pub(crate) async fn spawn_inherited_shell(
        script: &str,
        directory: &Path,
    ) -> Result<ShellChild> {
        let mut command = shell_command(script);
        command
            .current_dir(directory)
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::inherit())
            .stderr(std::process::Stdio::inherit())
            .kill_on_drop(true);
        Ok(ShellChild {
            child: command
                .spawn()
                .context("cannot launch managed execution command")?,
        })
    }

    fn terminate_process_tree(pid: u32) -> Result<()> {
        if unsafe { libc::kill(-(pid as i32), libc::SIGKILL) } != 0 {
            let error = io::Error::last_os_error();
            if error.raw_os_error() != Some(libc::ESRCH) {
                return Err(error).context("cannot terminate process group");
            }
        }
        Ok(())
    }
}

#[cfg(windows)]
#[path = "platform_windows.rs"]
mod imp;

pub(crate) use imp::*;

pub(crate) fn git_program(config_dir: Option<&std::path::Path>) -> std::path::PathBuf {
    #[cfg(windows)]
    {
        config_dir
            .map(|config_dir| {
                crate::resource_resolver::Resolver::new(config_dir)
                    .component_or_system_program("system.git", "git", "git", "git")
                    .path
            })
            .unwrap_or_else(|| {
                crate::resource_resolver::Resolver::system_program("system.git", "git").path
            })
    }
    #[cfg(not(windows))]
    {
        let _ = config_dir;
        crate::resource_resolver::Resolver::system_program("system.git", "git").path
    }
}

pub(crate) async fn observe_disconnect(stream: TcpStream, cancellation: CancellationToken) {
    if let Err(error) = monitor_disconnect(stream).await {
        eprintln!("connection-disconnect observer failed: {error}");
    }
    cancellation.cancel();
}
