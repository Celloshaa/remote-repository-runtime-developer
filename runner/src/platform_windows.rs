use super::*;

use std::io;
use std::os::windows::ffi::OsStrExt;
use std::os::windows::io::{AsRawHandle, AsRawSocket, FromRawHandle, OwnedHandle};
use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::{Child as StdChild, Command as StdCommand, ExitStatus, Stdio};
use std::ptr;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use anyhow::{Context, Result, bail};
use tokio::io::AsyncWriteExt;
use tokio::process::Command as TokioCommand;
use windows_sys::Win32::Foundation::{
    ERROR_INVALID_PARAMETER, ERROR_IO_PENDING, ERROR_OPERATION_ABORTED, GetLastError,
    INVALID_HANDLE_VALUE, WAIT_FAILED, WAIT_OBJECT_0, WAIT_TIMEOUT,
};
use windows_sys::Win32::Networking::WinSock::{
    FD_CLOSE, SOCKET_ERROR, WSA_INVALID_EVENT, WSACloseEvent, WSACreateEvent, WSAEnumNetworkEvents,
    WSAEventSelect, WSAGetLastError, WSANETWORKEVENTS,
};
use windows_sys::Win32::Security::Cryptography::{
    CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData,
};
use windows_sys::Win32::Storage::FileSystem::{
    CreateFileW, FILE_FLAG_BACKUP_SEMANTICS, FILE_FLAG_OVERLAPPED, FILE_LIST_DIRECTORY,
    FILE_NOTIFY_CHANGE_DIR_NAME, FILE_NOTIFY_CHANGE_FILE_NAME, FILE_NOTIFY_CHANGE_LAST_WRITE,
    FILE_NOTIFY_CHANGE_SIZE, FILE_SHARE_DELETE, FILE_SHARE_READ, FILE_SHARE_WRITE,
    GetDiskFreeSpaceExW, LOCKFILE_EXCLUSIVE_LOCK, LockFileEx, MOVEFILE_REPLACE_EXISTING,
    MOVEFILE_WRITE_THROUGH, MoveFileExW, OPEN_EXISTING, ReadDirectoryChangesW, UnlockFileEx,
};
use windows_sys::Win32::System::IO::{CancelIoEx, GetOverlappedResult, OVERLAPPED};
use windows_sys::Win32::System::JobObjects::{
    AssignProcessToJobObject, CreateJobObjectW, IsProcessInJob, JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE,
    JOBOBJECT_EXTENDED_LIMIT_INFORMATION, JobObjectExtendedLimitInformation, OpenJobObjectW,
    SetInformationJobObject, TerminateJobObject,
};
use windows_sys::Win32::System::SystemServices::{
    JOB_OBJECT_QUERY, JOB_OBJECT_SET_ATTRIBUTES, JOB_OBJECT_TERMINATE,
};
use windows_sys::Win32::System::Threading::{
    CREATE_NO_WINDOW, CreateEventW, INFINITE, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
    PROCESS_SET_QUOTA, PROCESS_SYNCHRONIZE, PROCESS_TERMINATE, ResetEvent, SetEvent,
    WaitForMultipleObjects, WaitForSingleObject,
};

const MANAGED_JOB_PREFIX: &str = r"Local\OpenAI.Developer.ManagedExecution.";
const MANAGED_JOB_READY_PREFIX: &str = r"Local\OpenAI.Developer.ManagedExecution.Ready.";
pub(crate) const WINDOWS_SHELL_HELPER: &str = "__windows-shell";

fn wide(value: &OsStr) -> Vec<u16> {
    value.encode_wide().chain(std::iter::once(0)).collect()
}
pub(crate) fn available_space(path: &Path) -> Result<u64> {
    let path = wide(path.as_os_str());
    let mut available = 0u64;
    if unsafe {
        GetDiskFreeSpaceExW(
            path.as_ptr(),
            &mut available,
            ptr::null_mut(),
            ptr::null_mut(),
        )
    } == 0
    {
        return Err(io::Error::last_os_error()).context("cannot inspect available disk space");
    }
    Ok(available)
}

fn raw_handle(handle: &OwnedHandle) -> windows_sys::Win32::Foundation::HANDLE {
    handle.as_raw_handle() as windows_sys::Win32::Foundation::HANDLE
}

pub(crate) fn replace_file(source: &Path, destination: &Path) -> Result<()> {
    let source = wide(source.as_os_str());
    let destination = wide(destination.as_os_str());
    if unsafe {
        MoveFileExW(
            source.as_ptr(),
            destination.as_ptr(),
            MOVEFILE_REPLACE_EXISTING | MOVEFILE_WRITE_THROUGH,
        )
    } == 0
    {
        return Err(io::Error::last_os_error()).context("cannot replace configuration file");
    }
    Ok(())
}

unsafe fn owned_handle(
    handle: windows_sys::Win32::Foundation::HANDLE,
    context: &'static str,
) -> Result<OwnedHandle> {
    if handle.is_null() || handle == INVALID_HANDLE_VALUE {
        return Err(io::Error::last_os_error()).context(context);
    }
    Ok(unsafe { OwnedHandle::from_raw_handle(handle.cast()) })
}

fn process_handle(pid: u32, access: u32, context: &'static str) -> Result<OwnedHandle> {
    let handle = unsafe { OpenProcess(access, 0, pid) };
    unsafe { owned_handle(handle, context) }
}

pub(crate) fn wait_process_exit(pid: u32) -> Result<()> {
    let handle = unsafe { OpenProcess(PROCESS_SYNCHRONIZE, 0, pid) };
    if handle.is_null() {
        let error = io::Error::last_os_error();
        if error.raw_os_error() == Some(ERROR_INVALID_PARAMETER as i32) {
            // The process may exit between helper spawn and OpenProcess. That already
            // satisfies the restart barrier; do not strand the replacement helper.
            return Ok(());
        }
        return Err(error).context("cannot open process for exit wait");
    }
    let process = unsafe { OwnedHandle::from_raw_handle(handle.cast()) };
    if unsafe { WaitForSingleObject(raw_handle(&process), INFINITE) } == WAIT_FAILED {
        return Err(io::Error::last_os_error()).context("cannot wait for process exit");
    }
    Ok(())
}

#[derive(Clone)]
struct JobHandle {
    handle: Arc<OwnedHandle>,
}

impl JobHandle {
    fn create(name: Option<&str>, kill_on_close: bool) -> Result<Self> {
        let name = name.map(|value| wide(OsStr::new(value)));
        let pointer = name.as_ref().map_or(ptr::null(), |value| value.as_ptr());
        let handle = unsafe { CreateJobObjectW(ptr::null(), pointer) };
        let job = Self {
            handle: Arc::new(unsafe { owned_handle(handle, "cannot create Windows Job Object")? }),
        };
        if kill_on_close {
            job.set_kill_on_close()?;
        }
        Ok(job)
    }

    fn open(name: &str, access: u32) -> Result<Self> {
        let name = wide(OsStr::new(name));
        let handle = unsafe { OpenJobObjectW(access, 0, name.as_ptr()) };
        Ok(Self {
            handle: Arc::new(unsafe { owned_handle(handle, "cannot open Windows Job Object")? }),
        })
    }

    fn set_kill_on_close(&self) -> Result<()> {
        let mut limits = JOBOBJECT_EXTENDED_LIMIT_INFORMATION::default();
        limits.BasicLimitInformation.LimitFlags = JOB_OBJECT_LIMIT_KILL_ON_JOB_CLOSE;
        let ok = unsafe {
            SetInformationJobObject(
                raw_handle(&self.handle),
                JobObjectExtendedLimitInformation,
                (&limits as *const JOBOBJECT_EXTENDED_LIMIT_INFORMATION).cast(),
                std::mem::size_of::<JOBOBJECT_EXTENDED_LIMIT_INFORMATION>() as u32,
            )
        };
        if ok == 0 {
            return Err(io::Error::last_os_error()).context("cannot configure Windows Job Object");
        }
        Ok(())
    }

    fn assign_pid(&self, pid: u32) -> Result<()> {
        let process = process_handle(
            pid,
            PROCESS_SET_QUOTA | PROCESS_TERMINATE,
            "cannot open Windows process for Job Object assignment",
        )?;
        let ok =
            unsafe { AssignProcessToJobObject(raw_handle(&self.handle), raw_handle(&process)) };
        if ok == 0 {
            return Err(io::Error::last_os_error())
                .context("cannot assign Windows process to Job Object");
        }
        Ok(())
    }

    fn contains_process(&self, process: &OwnedHandle) -> Result<bool> {
        let mut result = 0;
        let ok =
            unsafe { IsProcessInJob(raw_handle(process), raw_handle(&self.handle), &mut result) };
        if ok == 0 {
            return Err(io::Error::last_os_error())
                .context("cannot query Windows Job Object membership");
        }
        Ok(result != 0)
    }

    fn terminate(&self) -> Result<()> {
        if unsafe { TerminateJobObject(raw_handle(&self.handle), 1) } == 0 {
            return Err(io::Error::last_os_error()).context("cannot terminate Windows Job Object");
        }
        Ok(())
    }
}

pub(crate) struct OwnedChild {
    child: StdChild,
    job: JobHandle,
}

impl OwnedChild {
    pub(crate) fn id(&self) -> u32 {
        self.child.id()
    }

    pub(crate) fn try_wait(&mut self) -> io::Result<Option<ExitStatus>> {
        self.child.try_wait()
    }

    pub(crate) fn terminate_tree(&self) -> Result<()> {
        self.job.terminate()
    }

    pub(crate) fn wait(&mut self) -> io::Result<ExitStatus> {
        self.child.wait()
    }
}

pub(crate) fn spawn_owned_child(command: &mut StdCommand) -> Result<OwnedChild> {
    command.creation_flags(CREATE_NO_WINDOW);
    let mut child = command
        .spawn()
        .context("cannot start Windows Agent-owned process")?;
    let job = JobHandle::create(None, true)?;
    if let Err(error) = job.assign_pid(child.id()) {
        let _ = child.kill();
        let _ = child.wait();
        return Err(error);
    }
    Ok(OwnedChild { child, job })
}

fn managed_job_name(nonce: &str) -> String {
    format!("{MANAGED_JOB_PREFIX}{nonce}")
}

fn managed_job_ready_name(nonce: &str) -> String {
    format!("{MANAGED_JOB_READY_PREFIX}{nonce}")
}

fn named_event(name: &str) -> Result<OwnedHandle> {
    let name = wide(OsStr::new(name));
    unsafe {
        owned_handle(
            CreateEventW(ptr::null(), 1, 0, name.as_ptr()),
            "cannot create or open Windows managed execution event",
        )
    }
}

pub(crate) struct ManagedProcessLaunch {
    job: JobHandle,
    ready_event: OwnedHandle,
}

impl ManagedProcessLaunch {
    pub(crate) fn assign(&self, pid: u32) -> Result<()> {
        self.job.assign_pid(pid)?;
        let process = process_handle(
            pid,
            PROCESS_SYNCHRONIZE,
            "cannot open managed execution helper for adoption handshake",
        )?;
        let handles = [raw_handle(&self.ready_event), raw_handle(&process)];
        match unsafe { WaitForMultipleObjects(2, handles.as_ptr(), 0, INFINITE) } {
            WAIT_OBJECT_0 => Ok(()),
            wait if wait == WAIT_OBJECT_0 + 1 => {
                bail!("managed execution helper exited before adopting its Windows Job Object")
            }
            WAIT_FAILED => Err(io::Error::last_os_error())
                .context("cannot wait for Windows managed execution adoption"),
            wait => bail!("unexpected Windows managed execution adoption wait result {wait}"),
        }
    }

    #[cfg(test)]
    pub(crate) fn assign_for_test(&self, pid: u32) -> Result<()> {
        self.job.assign_pid(pid)
    }
}

pub(crate) struct ManagedProcessGuard {
    _job: JobHandle,
}

pub(crate) fn prepare_managed_process(nonce: &str) -> Result<ManagedProcessLaunch> {
    Ok(ManagedProcessLaunch {
        // Kill-on-close is active before the helper is spawned. If the launching Runner
        // disappears before the helper adopts the named job, Windows terminates the
        // assigned helper instead of leaving an orphan. The adoption handshake guarantees
        // the helper owns a second handle before the launcher may return and drop this one.
        job: JobHandle::create(Some(&managed_job_name(nonce)), true)?,
        ready_event: named_event(&managed_job_ready_name(nonce))?,
    })
}

pub(crate) fn adopt_managed_process(nonce: &str) -> Result<ManagedProcessGuard> {
    let job = JobHandle::open(
        &managed_job_name(nonce),
        JOB_OBJECT_QUERY | JOB_OBJECT_SET_ATTRIBUTES | JOB_OBJECT_TERMINATE,
    )?;
    job.set_kill_on_close()?;
    let ready_event = named_event(&managed_job_ready_name(nonce))?;
    if unsafe { SetEvent(raw_handle(&ready_event)) } == 0 {
        return Err(io::Error::last_os_error())
            .context("cannot signal Windows managed execution adoption");
    }
    Ok(ManagedProcessGuard { _job: job })
}

pub(crate) fn managed_process_matches(pid: u32, _environment_name: &str, nonce: &str) -> bool {
    let Ok(process) = process_handle(
        pid,
        PROCESS_QUERY_LIMITED_INFORMATION | PROCESS_SYNCHRONIZE,
        "cannot open managed process",
    ) else {
        return false;
    };
    // A terminated Windows process object remains queryable while another handle is open.
    // A durable running record is valid only while the process kernel object is unsignaled.
    if unsafe { WaitForSingleObject(raw_handle(&process), 0) } != WAIT_TIMEOUT {
        return false;
    }
    let Ok(job) = JobHandle::open(&managed_job_name(nonce), JOB_OBJECT_QUERY) else {
        return false;
    };
    job.contains_process(&process).unwrap_or(false)
}

pub(crate) fn validate_runner_host() -> Result<()> {
    // The supported Windows host is Windows 11. All native primitives required by this
    // phase are resolved lazily by the OS; startup needs no compatibility fallback.
    Ok(())
}

pub(crate) fn notify_ready(socket: Option<&OsStr>) -> io::Result<()> {
    if socket.is_some() {
        return Err(io::Error::new(
            io::ErrorKind::Unsupported,
            "NOTIFY_SOCKET is a Unix service-manager contract",
        ));
    }
    Ok(())
}

pub(crate) async fn monitor_disconnect(stream: TcpStream) -> io::Result<()> {
    tokio::task::spawn_blocking(move || {
        let socket = stream.as_raw_socket();
        let event = unsafe { WSACreateEvent() };
        if event == WSA_INVALID_EVENT {
            return Err(io::Error::from_raw_os_error(unsafe { WSAGetLastError() }));
        }

        if unsafe { WSAEventSelect(socket as _, event, FD_CLOSE as i32) } == SOCKET_ERROR {
            let error = io::Error::from_raw_os_error(unsafe { WSAGetLastError() });
            unsafe {
                WSACloseEvent(event);
            }
            return Err(error);
        }

        let wait = unsafe { WaitForSingleObject(event as _, INFINITE) };
        let result = if wait == WAIT_OBJECT_0 {
            let mut events = WSANETWORKEVENTS::default();
            if unsafe { WSAEnumNetworkEvents(socket as _, event, &mut events) } == SOCKET_ERROR {
                Err(io::Error::from_raw_os_error(unsafe { WSAGetLastError() }))
            } else if events.lNetworkEvents & FD_CLOSE as i32 != 0 {
                Ok(())
            } else {
                Err(io::Error::other(
                    "Windows socket disconnect event fired without FD_CLOSE",
                ))
            }
        } else if wait == WAIT_FAILED {
            Err(io::Error::last_os_error())
        } else {
            Err(io::Error::other(format!(
                "unexpected Windows socket disconnect wait result {wait}"
            )))
        };

        unsafe {
            let _ = WSAEventSelect(socket as _, WSA_INVALID_EVENT, 0);
            WSACloseEvent(event);
        }
        result
    })
    .await
    .map_err(io::Error::other)?
}

#[derive(Clone)]
enum DirectorySignal {
    Generation(u64),
    Failed(String),
}

pub(crate) struct DirectoryEvents {
    _handle: Arc<OwnedHandle>,
    stop_event: Arc<OwnedHandle>,
    signal: tokio::sync::watch::Receiver<DirectorySignal>,
    seen: AtomicU64,
    worker: Mutex<Option<std::thread::JoinHandle<()>>>,
}

impl DirectoryEvents {
    pub(crate) fn new(directory: &Path) -> Result<Self> {
        let path = wide(directory.as_os_str());
        let handle = unsafe {
            CreateFileW(
                path.as_ptr(),
                FILE_LIST_DIRECTORY,
                FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
                ptr::null(),
                OPEN_EXISTING,
                FILE_FLAG_BACKUP_SEMANTICS | FILE_FLAG_OVERLAPPED,
                ptr::null_mut(),
            )
        };
        let handle = Arc::new(unsafe {
            owned_handle(handle, "cannot open Windows directory event observer")?
        });
        let stop_event = Arc::new(unsafe {
            owned_handle(
                CreateEventW(ptr::null(), 1, 0, ptr::null()),
                "cannot create Windows directory stop event",
            )?
        });
        let (sender, receiver) = tokio::sync::watch::channel(DirectorySignal::Generation(0));
        let (ready_sender, ready_receiver) =
            std::sync::mpsc::sync_channel::<std::result::Result<(), String>>(1);
        let worker_handle = Arc::clone(&handle);
        let worker_stop_event = Arc::clone(&stop_event);
        let worker = std::thread::Builder::new()
            .name("developer-directory-events".to_string())
            .spawn(move || {
                let mut generation = 0u64;
                let mut ready_sender = Some(ready_sender);
                let event = unsafe { CreateEventW(ptr::null(), 1, 0, ptr::null()) };
                let event = match unsafe { owned_handle(event, "cannot create directory event") } {
                    Ok(event) => event,
                    Err(error) => {
                        let message = format!("{error:#}");
                        if let Some(ready) = ready_sender.take() {
                            let _ = ready.send(Err(message.clone()));
                        }
                        let _ = sender.send(DirectorySignal::Failed(message));
                        return;
                    }
                };
                let mut buffer = [0u8; 4096];
                let filter = FILE_NOTIFY_CHANGE_FILE_NAME
                    | FILE_NOTIFY_CHANGE_DIR_NAME
                    | FILE_NOTIFY_CHANGE_LAST_WRITE
                    | FILE_NOTIFY_CHANGE_SIZE;

                loop {
                    if unsafe { ResetEvent(raw_handle(&event)) } == 0 {
                        let message = io::Error::last_os_error().to_string();
                        if let Some(ready) = ready_sender.take() {
                            let _ = ready.send(Err(message.clone()));
                        }
                        let _ = sender.send(DirectorySignal::Failed(message));
                        return;
                    }
                    let mut overlapped = OVERLAPPED {
                        hEvent: raw_handle(&event),
                        ..Default::default()
                    };
                    let queued = unsafe {
                        ReadDirectoryChangesW(
                            raw_handle(&worker_handle),
                            buffer.as_mut_ptr().cast(),
                            buffer.len() as u32,
                            0,
                            filter,
                            ptr::null_mut(),
                            &mut overlapped,
                            None,
                        )
                    };
                    if queued == 0 {
                        let error = unsafe { GetLastError() };
                        if error != ERROR_IO_PENDING {
                            let message = io::Error::from_raw_os_error(error as i32).to_string();
                            if let Some(ready) = ready_sender.take() {
                                let _ = ready.send(Err(message.clone()));
                            }
                            let _ = sender.send(DirectorySignal::Failed(message));
                            return;
                        }
                    }
                    if let Some(ready) = ready_sender.take()
                        && ready.send(Ok(())).is_err()
                    {
                        return;
                    }

                    let handles = [raw_handle(&event), raw_handle(&worker_stop_event)];
                    let wait = unsafe { WaitForMultipleObjects(2, handles.as_ptr(), 0, INFINITE) };
                    if wait == WAIT_OBJECT_0 + 1 {
                        unsafe {
                            CancelIoEx(raw_handle(&worker_handle), &overlapped);
                            WaitForSingleObject(raw_handle(&event), INFINITE);
                        }
                        return;
                    }
                    if wait != WAIT_OBJECT_0 {
                        let message = if wait == WAIT_FAILED {
                            io::Error::last_os_error().to_string()
                        } else {
                            format!("unexpected directory event wait result {wait}")
                        };
                        let _ = sender.send(DirectorySignal::Failed(message));
                        return;
                    }

                    let mut transferred = 0u32;
                    if unsafe {
                        GetOverlappedResult(
                            raw_handle(&worker_handle),
                            &overlapped,
                            &mut transferred,
                            0,
                        )
                    } == 0
                    {
                        let error = unsafe { GetLastError() };
                        if error == ERROR_OPERATION_ABORTED {
                            return;
                        }
                        let _ = sender.send(DirectorySignal::Failed(
                            io::Error::from_raw_os_error(error as i32).to_string(),
                        ));
                        return;
                    }
                    generation = generation.wrapping_add(1).max(1);
                    if sender
                        .send(DirectorySignal::Generation(generation))
                        .is_err()
                    {
                        return;
                    }
                }
            })
            .context("cannot start Windows directory event observer")?;

        match ready_receiver
            .recv()
            .context("Windows directory event observer stopped before readiness")?
        {
            Ok(()) => {}
            Err(message) => {
                unsafe {
                    SetEvent(raw_handle(&stop_event));
                }
                let _ = worker.join();
                bail!("cannot arm Windows directory event observer: {message}");
            }
        }

        Ok(Self {
            _handle: handle,
            stop_event,
            signal: receiver,
            seen: AtomicU64::new(0),
            worker: Mutex::new(Some(worker)),
        })
    }

    pub(crate) async fn changed(&self) -> Result<()> {
        let mut signal = self.signal.clone();
        loop {
            match signal.borrow().clone() {
                DirectorySignal::Generation(generation) => {
                    let seen = self.seen.load(Ordering::Acquire);
                    if generation > seen {
                        self.seen.store(generation, Ordering::Release);
                        return Ok(());
                    }
                }
                DirectorySignal::Failed(message) => {
                    bail!("cannot observe Windows directory: {message}")
                }
            }
            signal
                .changed()
                .await
                .context("Windows directory event observer stopped")?;
        }
    }
}

impl Drop for DirectoryEvents {
    fn drop(&mut self) {
        unsafe {
            SetEvent(raw_handle(&self.stop_event));
        }
        if let Ok(worker) = self.worker.get_mut()
            && let Some(worker) = worker.take()
        {
            let _ = worker.join();
        }
    }
}

pub(crate) struct ProcessEvents {
    process: Option<Arc<OwnedHandle>>,
}

impl ProcessEvents {
    pub(crate) fn new(pid: u32, identity: &str) -> Result<Self> {
        let handle = unsafe {
            OpenProcess(
                PROCESS_SYNCHRONIZE | PROCESS_QUERY_LIMITED_INFORMATION,
                0,
                pid,
            )
        };
        if handle.is_null() {
            let error = unsafe { GetLastError() };
            if error == ERROR_INVALID_PARAMETER {
                return Ok(Self { process: None });
            }
            return Err(io::Error::from_raw_os_error(error as i32))
                .context("cannot observe Windows process exit");
        }
        let process = unsafe { OwnedHandle::from_raw_handle(handle.cast()) };
        let job = JobHandle::open(&managed_job_name(identity), JOB_OBJECT_QUERY)
            .context("cannot reopen managed execution identity")?;
        if !job.contains_process(&process)? {
            bail!("managed execution process identity changed before observer registration");
        }
        Ok(Self {
            process: Some(Arc::new(process)),
        })
    }

    pub(crate) async fn exited(&self) -> Result<()> {
        let Some(process) = self.process.as_ref().cloned() else {
            return Ok(());
        };
        tokio::task::spawn_blocking(move || {
            let wait = unsafe { WaitForSingleObject(raw_handle(&process), INFINITE) };
            if wait == WAIT_OBJECT_0 {
                Ok(())
            } else if wait == WAIT_FAILED {
                Err(io::Error::last_os_error()).context("cannot observe Windows process")
            } else {
                bail!("unexpected Windows process wait result {wait}")
            }
        })
        .await
        .context("Windows process observer thread failed")?
    }

    pub(crate) fn was_missing_at_registration(&self) -> bool {
        self.process.is_none()
    }
}

pub(crate) struct ExclusiveFileLock {
    file: File,
}

impl ExclusiveFileLock {
    pub(crate) fn new(file: File, context: &'static str) -> Result<Self> {
        let mut overlapped = OVERLAPPED::default();
        let ok = unsafe {
            LockFileEx(
                file.as_raw_handle() as windows_sys::Win32::Foundation::HANDLE,
                LOCKFILE_EXCLUSIVE_LOCK,
                0,
                u32::MAX,
                u32::MAX,
                &mut overlapped,
            )
        };
        if ok == 0 {
            return Err(io::Error::last_os_error()).context(context);
        }
        Ok(Self { file })
    }
}

impl Drop for ExclusiveFileLock {
    fn drop(&mut self) {
        let mut overlapped = OVERLAPPED::default();
        unsafe {
            UnlockFileEx(
                self.file.as_raw_handle() as windows_sys::Win32::Foundation::HANDLE,
                0,
                u32::MAX,
                u32::MAX,
                &mut overlapped,
            );
        }
    }
}

pub(crate) fn configure_std_process_group(_command: &mut StdCommand) {}

#[derive(Clone)]
pub(crate) struct ShellTermination {
    job: JobHandle,
}

impl ShellTermination {
    pub(crate) fn terminate(&self) -> Result<()> {
        self.job.terminate()
    }
}

pub(crate) struct ShellChild {
    child: tokio::process::Child,
    job: JobHandle,
}

impl ShellChild {
    pub(crate) fn termination(&self) -> ShellTermination {
        ShellTermination {
            job: self.job.clone(),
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
        let Self { child, job } = self;
        let result = child.wait_with_output().await;
        drop(job);
        result
    }

    pub(crate) fn terminate_tree(&self) -> Result<()> {
        self.job.terminate()
    }
}

fn shell_host_executable() -> Result<PathBuf> {
    let current =
        std::env::current_exe().context("cannot resolve repository-runner for Windows shell")?;
    #[cfg(test)]
    {
        if current
            .parent()
            .and_then(Path::file_name)
            .is_some_and(|name| name.eq_ignore_ascii_case("deps"))
            && let Some(debug_dir) = current.parent().and_then(Path::parent)
        {
            let candidate = debug_dir.join("repository-runner.exe");
            if candidate.is_file() {
                return Ok(candidate);
            }
        }
    }
    Ok(current)
}

pub(crate) fn native_windows_directory(directory: &Path) -> String {
    let text = directory.to_string_lossy();
    if let Some(rest) = text.strip_prefix(r"\\?\")
        && rest.as_bytes().get(1) == Some(&b':')
    {
        return rest.to_owned();
    }
    text.into_owned()
}

async fn spawn_shell(
    script: &str,
    directory: &Path,
    capture_output: bool,
    helper_arguments: &[String],
    environment: Option<&std::collections::BTreeMap<String, String>>,
) -> Result<ShellChild> {
    let job = JobHandle::create(None, true)?;
    let executable = shell_host_executable()?;
    let helper_directory = executable
        .parent()
        .context("repository-runner has no parent directory")?;
    let mut command = TokioCommand::new(&executable);
    command.arg(WINDOWS_SHELL_HELPER);
    if helper_arguments.is_empty() {
        command
            .arg("--windows")
            .arg(native_windows_directory(directory));
    } else {
        command.args(helper_arguments);
    }
    command
        .current_dir(helper_directory)
        .stdin(Stdio::piped())
        .kill_on_drop(true);
    if let Some(environment) = environment {
        command.envs(environment);
    }
    if capture_output {
        command.stdout(Stdio::piped()).stderr(Stdio::piped());
    } else {
        command.stdout(Stdio::inherit()).stderr(Stdio::inherit());
    }
    let mut child = command
        .spawn()
        .context("cannot launch Windows shell host process")?;
    let pid = child.id().context("Windows shell host has no process id")?;
    job.assign_pid(pid)?;
    let mut stdin = child
        .stdin
        .take()
        .context("Windows shell host has no stdin")?;
    stdin
        .write_all(script.as_bytes())
        .await
        .context("cannot send command to Windows shell host")?;
    drop(stdin);
    Ok(ShellChild { child, job })
}

pub(crate) async fn spawn_captured_shell(script: &str, directory: &Path) -> Result<ShellChild> {
    spawn_shell(script, directory, true, &[], None).await
}

pub(crate) async fn spawn_captured_shell_with_environment(
    script: &str,
    directory: &Path,
    environment: &std::collections::BTreeMap<String, String>,
) -> Result<ShellChild> {
    spawn_shell(script, directory, true, &[], Some(environment)).await
}

pub(crate) async fn spawn_captured_program_with_environment(
    program: &Path,
    arguments: &[std::ffi::OsString],
    directory: &Path,
    environment: &std::collections::BTreeMap<String, String>,
) -> Result<ShellChild> {
    let job = JobHandle::create(None, true)?;
    let mut command = tokio::process::Command::new(program);
    command
        .args(arguments)
        .current_dir(directory)
        .envs(environment)
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped())
        .kill_on_drop(true);
    let child = command
        .spawn()
        .with_context(|| format!("cannot launch {}", program.display()))?;
    let pid = child.id().context("captured program has no process id")?;
    job.assign_pid(pid)?;
    Ok(ShellChild { child, job })
}

pub(crate) async fn spawn_inherited_shell(script: &str, directory: &Path) -> Result<ShellChild> {
    spawn_shell(script, directory, false, &[], None).await
}

pub(crate) async fn spawn_captured_wsl_shell(
    script: &str,
    host_directory: &Path,
    distribution: &str,
    linux_directory: &str,
) -> Result<ShellChild> {
    let arguments = vec![
        "--wsl".to_string(),
        distribution.to_string(),
        linux_directory.to_string(),
    ];
    spawn_shell(script, host_directory, true, &arguments, None).await
}

pub(crate) async fn spawn_inherited_wsl_shell(
    script: &str,
    host_directory: &Path,
    distribution: &str,
    linux_directory: &str,
) -> Result<ShellChild> {
    let arguments = vec![
        "--wsl".to_string(),
        distribution.to_string(),
        linux_directory.to_string(),
    ];
    spawn_shell(script, host_directory, false, &arguments, None).await
}

pub(crate) fn wsl_executable() -> Result<PathBuf> {
    let root = std::env::var_os("SystemRoot").context("Windows SystemRoot is unavailable")?;
    let path = PathBuf::from(root).join("System32").join("wsl.exe");
    if !path.is_file() {
        bail!("WSL is not installed or wsl.exe is unavailable");
    }
    Ok(path)
}

fn windows_powershell_command(script: &str, windows_directory: &str) -> StdCommand {
    let escaped = windows_directory.replace('\'', "''");
    let script = format!(
        "$ErrorActionPreference = 'Stop';\n$global:LASTEXITCODE = 0;\nSet-Location -LiteralPath '{escaped}';\n{script}\nif ($LASTEXITCODE -ne 0) {{ exit $LASTEXITCODE }}"
    );
    let mut command = StdCommand::new("powershell.exe");
    command
        .args(["-NoLogo", "-NoProfile", "-NonInteractive", "-Command"])
        .arg(script);
    command
}

pub(crate) fn run_shell_helper(arguments: Vec<String>) -> Result<()> {
    use std::io::Read as _;

    let mut script = String::new();
    std::io::stdin()
        .read_to_string(&mut script)
        .context("cannot read Windows shell command")?;
    if script.is_empty() {
        bail!("Windows shell command is empty");
    }
    let status = match arguments.as_slice() {
        [mode, windows_directory] if mode == "--windows" => {
            windows_powershell_command(&script, windows_directory)
                .status()
                .context("cannot start Windows PowerShell")?
        }
        [mode, distribution, linux_directory] if mode == "--wsl" => {
            // Let wsl.exe own the Linux cwd and exec boundary directly. The previous nested
            // `/bin/sh -c ... "$2"` trampoline lost the script payload on Windows WSL argv
            // translation, producing false-success exit code 0 with empty output and no effects.
            StdCommand::new(wsl_executable()?)
                .arg("--distribution")
                .arg(distribution)
                .arg("--cd")
                .arg(linux_directory)
                .arg("--exec")
                .arg("/bin/sh")
                .arg("-lc")
                .arg(script)
                .status()
                .with_context(|| {
                    format!("cannot start WSL distribution {distribution:?} shell command")
                })?
        }
        _ => bail!("invalid Windows shell helper arguments"),
    };
    if !status.success() {
        std::process::exit(status.code().unwrap_or(1));
    }
    Ok(())
}

pub(crate) fn protect_secret(bytes: &[u8]) -> Result<Vec<u8>> {
    let length = u32::try_from(bytes.len()).context("secret is too large for Windows DPAPI")?;
    let input = CRYPT_INTEGER_BLOB {
        cbData: length,
        pbData: bytes.as_ptr().cast_mut(),
    };
    let mut output = CRYPT_INTEGER_BLOB::default();
    let ok = unsafe {
        CryptProtectData(
            &input,
            ptr::null(),
            ptr::null(),
            ptr::null(),
            ptr::null(),
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut output,
        )
    };
    if ok == 0 {
        return Err(io::Error::last_os_error()).context("Windows DPAPI protection failed");
    }
    let protected =
        unsafe { std::slice::from_raw_parts(output.pbData, output.cbData as usize).to_vec() };
    unsafe {
        windows_sys::Win32::Foundation::LocalFree(output.pbData.cast());
    }
    Ok(protected)
}

#[cfg(test)]
pub(crate) fn test_process_exited(pid: u32) -> Result<bool> {
    let handle = unsafe { OpenProcess(PROCESS_SYNCHRONIZE, 0, pid) };
    if handle.is_null() {
        let error = unsafe { GetLastError() };
        if error == ERROR_INVALID_PARAMETER {
            return Ok(true);
        }
        return Err(io::Error::from_raw_os_error(error as i32))
            .context("cannot open Windows test process");
    }
    let process = unsafe { OwnedHandle::from_raw_handle(handle.cast()) };
    match unsafe { WaitForSingleObject(raw_handle(&process), 2_000) } {
        WAIT_OBJECT_0 => Ok(true),
        windows_sys::Win32::Foundation::WAIT_TIMEOUT => Ok(false),
        WAIT_FAILED => {
            Err(io::Error::last_os_error()).context("cannot wait for Windows test process")
        }
        wait => bail!("unexpected Windows test process wait result {wait}"),
    }
}

pub(crate) fn unprotect_secret(bytes: &[u8]) -> Result<Vec<u8>> {
    let length = u32::try_from(bytes.len()).context("protected secret is too large")?;
    let input = CRYPT_INTEGER_BLOB {
        cbData: length,
        pbData: bytes.as_ptr().cast_mut(),
    };
    let mut output = CRYPT_INTEGER_BLOB::default();
    let ok = unsafe {
        CryptUnprotectData(
            &input,
            ptr::null_mut(),
            ptr::null(),
            ptr::null(),
            ptr::null(),
            CRYPTPROTECT_UI_FORBIDDEN,
            &mut output,
        )
    };
    if ok == 0 {
        return Err(io::Error::last_os_error()).context("Windows DPAPI unprotect failed");
    }
    let plaintext =
        unsafe { std::slice::from_raw_parts(output.pbData, output.cbData as usize).to_vec() };
    unsafe {
        windows_sys::Win32::Foundation::LocalFree(output.pbData.cast());
    }
    Ok(plaintext)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn unique_path(label: &str) -> std::path::PathBuf {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        std::env::temp_dir().join(format!(
            "developer-windows-{label}-{}-{nonce}",
            std::process::id()
        ))
    }

    #[test]
    fn dpapi_round_trip_is_lossless_and_not_plaintext() {
        let plaintext = b"developer-secret-sentinel";
        let protected = protect_secret(plaintext).unwrap();
        assert_ne!(protected, plaintext);
        assert!(
            !protected
                .windows(plaintext.len())
                .any(|window| window == plaintext)
        );
        assert_eq!(unprotect_secret(&protected).unwrap(), plaintext);
    }

    #[tokio::test]
    async fn directory_events_observe_native_file_changes() {
        let directory = unique_path("directory-events");
        std::fs::create_dir(&directory).unwrap();
        let events = DirectoryEvents::new(&directory).unwrap();
        std::fs::write(directory.join("changed.txt"), b"changed").unwrap();
        tokio::time::timeout(std::time::Duration::from_secs(2), events.changed())
            .await
            .unwrap()
            .unwrap();
        drop(events);
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn exclusive_file_lock_releases_for_reacquisition() {
        let path = unique_path("exclusive-lock");
        let first = std::fs::OpenOptions::new()
            .create(true)
            .read(true)
            .write(true)
            .truncate(false)
            .open(&path)
            .unwrap();
        let lock = ExclusiveFileLock::new(first, "cannot lock Windows test file").unwrap();
        drop(lock);
        let second = std::fs::OpenOptions::new()
            .read(true)
            .write(true)
            .open(&path)
            .unwrap();
        let lock = ExclusiveFileLock::new(second, "cannot reacquire Windows test file").unwrap();
        drop(lock);
        std::fs::remove_file(path).unwrap();
    }

    #[tokio::test]
    async fn managed_job_identity_and_process_handle_observation_are_exact() {
        let nonce = format!(
            "test-{}-{}",
            std::process::id(),
            SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        );
        let launch = prepare_managed_process(&nonce).unwrap();
        let mut child = StdCommand::new("powershell.exe")
            .args([
                "-NoLogo",
                "-NoProfile",
                "-NonInteractive",
                "-Command",
                "Start-Sleep -Seconds 30",
            ])
            .spawn()
            .unwrap();
        let pid = child.id();
        launch.assign_for_test(pid).unwrap();
        assert!(managed_process_matches(
            pid,
            "REPOSITORY_RUNTIME_HOST_JOB_NONCE",
            &nonce
        ));
        let events = ProcessEvents::new(pid, &nonce).unwrap();
        child.kill().unwrap();
        child.wait().unwrap();
        assert!(
            !managed_process_matches(pid, "REPOSITORY_RUNTIME_HOST_JOB_NONCE", &nonce),
            "terminated process must not remain a live managed job solely because its kernel object is still queryable"
        );
        tokio::time::timeout(std::time::Duration::from_secs(2), events.exited())
            .await
            .unwrap()
            .unwrap();
        drop(launch);
    }

    #[test]
    fn windows_shell_command_not_found_is_nonzero() {
        let directory = unique_path("shell-command-not-found");
        std::fs::create_dir(&directory).unwrap();
        let output = windows_powershell_command(
            "DefinitelyNotARealDeveloperCommand; Write-Output 'after'",
            directory.to_string_lossy().as_ref(),
        )
        .output()
        .unwrap();
        assert!(!output.status.success(), "{output:?}");
        assert_ne!(output.status.code(), Some(0), "{output:?}");
        let stderr = String::from_utf8_lossy(&output.stderr);
        assert!(stderr.contains("CommandNotFoundException"), "{stderr}");
        assert!(
            !String::from_utf8_lossy(&output.stdout).contains("after"),
            "script continued after command-not-found"
        );
        std::fs::remove_dir_all(directory).unwrap();
    }

    #[test]
    fn windows_shell_success_and_explicit_exit_code_are_preserved() {
        let directory = unique_path("shell-exit-code");
        std::fs::create_dir(&directory).unwrap();
        let directory_text = directory.to_string_lossy();

        let output = windows_powershell_command("Write-Output 'ok'", directory_text.as_ref())
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
        assert!(String::from_utf8_lossy(&output.stdout).contains("ok"));

        let output = windows_powershell_command("exit 7", directory_text.as_ref())
            .output()
            .unwrap();
        assert_eq!(output.status.code(), Some(7), "{output:?}");

        for code in [1, 7, 9, 127] {
            let output = windows_powershell_command(
                &format!("cmd.exe /d /s /c \"exit /b {code}\""),
                directory_text.as_ref(),
            )
            .output()
            .unwrap();
            assert_eq!(output.status.code(), Some(code), "{output:?}");
        }

        let extended = format!(r"\\?\{}", directory_text);
        let native = native_windows_directory(Path::new(&extended));
        assert_eq!(native, directory_text.as_ref());
        let output = windows_powershell_command("cmd.exe /d /s /c cd", &native)
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
        assert_eq!(
            String::from_utf8_lossy(&output.stdout).trim(),
            directory_text.as_ref()
        );

        std::fs::remove_dir_all(directory).unwrap();
    }
}
