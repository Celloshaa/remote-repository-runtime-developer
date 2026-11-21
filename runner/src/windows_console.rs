#![cfg(windows)]

use std::collections::{BTreeMap, BTreeSet};
use std::ffi::OsString;
use std::fs;
use std::io::Write as _;
use std::mem;
use std::os::windows::ffi::OsStringExt as _;
use std::os::windows::io::{AsRawHandle as _, FromRawHandle as _, OwnedHandle};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use anyhow::{Context, Result, bail};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use windows_sys::Win32::Foundation::{FILETIME, HANDLE, INVALID_HANDLE_VALUE};
use windows_sys::Win32::Storage::FileSystem::{
    CreateFileW, FILE_GENERIC_READ, FILE_GENERIC_WRITE, FILE_SHARE_READ, FILE_SHARE_WRITE,
    OPEN_EXISTING,
};
use windows_sys::Win32::System::Console::{
    AttachConsole, CONSOLE_SCREEN_BUFFER_INFO, COORD, FreeConsole, GetConsoleProcessList,
    GetConsoleScreenBufferInfo, GetConsoleTitleW, INPUT_RECORD, KEY_EVENT, KEY_EVENT_RECORD,
    ReadConsoleOutputCharacterW, WriteConsoleInputW,
};
use windows_sys::Win32::System::Diagnostics::ToolHelp::{
    CreateToolhelp32Snapshot, PROCESSENTRY32W, Process32FirstW, Process32NextW, TH32CS_SNAPPROCESS,
};
use windows_sys::Win32::System::Threading::{
    GetCurrentProcessId, GetProcessTimes, OpenProcess, PROCESS_QUERY_LIMITED_INFORMATION,
    QueryFullProcessImageNameW,
};

pub(crate) const HELPER_COMMAND: &str = "__windows-console";
const RESULT_ARG: &str = "--result";
const REQUEST_ARG: &str = "--request";
const HELPER_TIMEOUT: Duration = Duration::from_secs(8);
const DEFAULT_LINES: usize = 40;
const MAX_LINES: usize = 200;
const DEFAULT_LIMIT: usize = 50;
const MAX_LIMIT: usize = 200;
const MAX_INPUT_CHARS: usize = 16_384;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(tag = "action", rename_all = "snake_case")]
enum HelperRequest {
    List {
        limit: usize,
    },
    Read {
        terminal_ref: String,
        lines: usize,
    },
    Send {
        terminal_ref: String,
        input: String,
        execute: bool,
        send_to: String,
    },
}

#[derive(Debug, Clone, Serialize)]
struct ProcessInfo {
    pid: u32,
    parent_pid: u32,
    name: String,
    path: Option<String>,
    created: Option<u64>,
}

#[derive(Debug, Clone)]
struct ProcessEntry {
    parent_pid: u32,
    name: String,
}

#[derive(Debug, Clone)]
struct TerminalRef {
    root_pid: u32,
    created: u64,
}

struct ConsoleDetach;

impl Drop for ConsoleDetach {
    fn drop(&mut self) {
        unsafe {
            FreeConsole();
        }
    }
}

fn last_os_error(context: &'static str) -> anyhow::Error {
    anyhow::Error::new(std::io::Error::last_os_error()).context(context)
}

unsafe fn owned_handle(handle: HANDLE, context: &'static str) -> Result<OwnedHandle> {
    if handle.is_null() || handle == INVALID_HANDLE_VALUE {
        return Err(last_os_error(context));
    }
    Ok(unsafe { OwnedHandle::from_raw_handle(handle.cast()) })
}

fn wide_string(buffer: &[u16]) -> String {
    let end = buffer
        .iter()
        .position(|value| *value == 0)
        .unwrap_or(buffer.len());
    OsString::from_wide(&buffer[..end])
        .to_string_lossy()
        .into_owned()
}

fn process_entries() -> Result<BTreeMap<u32, ProcessEntry>> {
    let snapshot = unsafe { CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) };
    let snapshot = unsafe { owned_handle(snapshot, "cannot snapshot Windows processes")? };
    let mut entry = PROCESSENTRY32W {
        dwSize: mem::size_of::<PROCESSENTRY32W>() as u32,
        ..Default::default()
    };
    let mut result = BTreeMap::new();
    let mut ok = unsafe { Process32FirstW(snapshot.as_raw_handle().cast(), &mut entry) } != 0;
    while ok {
        result.insert(
            entry.th32ProcessID,
            ProcessEntry {
                parent_pid: entry.th32ParentProcessID,
                name: wide_string(&entry.szExeFile),
            },
        );
        ok = unsafe { Process32NextW(snapshot.as_raw_handle().cast(), &mut entry) } != 0;
    }
    Ok(result)
}

fn process_handle(pid: u32) -> Option<OwnedHandle> {
    let handle = unsafe { OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, 0, pid) };
    if handle.is_null() {
        return None;
    }
    Some(unsafe { OwnedHandle::from_raw_handle(handle.cast()) })
}

fn process_created(pid: u32) -> Option<u64> {
    let handle = process_handle(pid)?;
    let mut created = FILETIME::default();
    let mut exited = FILETIME::default();
    let mut kernel = FILETIME::default();
    let mut user = FILETIME::default();
    if unsafe {
        GetProcessTimes(
            handle.as_raw_handle().cast(),
            &mut created,
            &mut exited,
            &mut kernel,
            &mut user,
        )
    } == 0
    {
        return None;
    }
    Some((u64::from(created.dwHighDateTime) << 32) | u64::from(created.dwLowDateTime))
}

fn process_path(pid: u32) -> Option<String> {
    let handle = process_handle(pid)?;
    let mut buffer = vec![0u16; 32_768];
    let mut length = buffer.len() as u32;
    if unsafe {
        QueryFullProcessImageNameW(
            handle.as_raw_handle().cast(),
            0,
            buffer.as_mut_ptr(),
            &mut length,
        )
    } == 0
    {
        return None;
    }
    buffer.truncate(length as usize);
    Some(String::from_utf16_lossy(&buffer))
}

fn console_processes(helper_pid: u32) -> Vec<u32> {
    let mut buffer = vec![0u32; 64];
    loop {
        let count = unsafe { GetConsoleProcessList(buffer.as_mut_ptr(), buffer.len() as u32) };
        if count == 0 {
            return Vec::new();
        }
        if count as usize <= buffer.len() {
            buffer.truncate(count as usize);
            buffer.retain(|pid| *pid != helper_pid);
            buffer.sort_unstable();
            buffer.dedup();
            return buffer;
        }
        buffer.resize(count as usize, 0);
    }
}

fn console_title() -> String {
    let mut buffer = vec![0u16; 1024];
    let length = unsafe { GetConsoleTitleW(buffer.as_mut_ptr(), buffer.len() as u32) };
    buffer.truncate(length as usize);
    String::from_utf16_lossy(&buffer)
}

fn attach(pid: u32) -> Result<ConsoleDetach> {
    unsafe {
        FreeConsole();
    }
    if unsafe { AttachConsole(pid) } == 0 {
        return Err(last_os_error("TERMINAL_NOT_ATTACHABLE"));
    }
    Ok(ConsoleDetach)
}

fn root_pid(group: &[u32], entries: &BTreeMap<u32, ProcessEntry>) -> Option<u32> {
    let group = group.iter().copied().collect::<BTreeSet<_>>();
    group
        .iter()
        .copied()
        .filter(|pid| {
            entries
                .get(pid)
                .is_none_or(|entry| !group.contains(&entry.parent_pid))
        })
        .min_by_key(|pid| process_created(*pid).unwrap_or(u64::MAX))
        .or_else(|| group.iter().copied().min())
}

fn terminal_ref(root_pid: u32) -> Option<String> {
    process_created(root_pid).map(|created| format!("winconsole:{root_pid}:{created}"))
}

fn parse_terminal_ref(value: &str) -> Result<TerminalRef> {
    let mut parts = value.split(':');
    if parts.next() != Some("winconsole") {
        bail!("TERMINAL_STALE: unsupported terminal reference");
    }
    let root_pid = parts
        .next()
        .context("TERMINAL_STALE: terminal reference has no PID")?
        .parse::<u32>()
        .context("TERMINAL_STALE: terminal PID is invalid")?;
    let created = parts
        .next()
        .context("TERMINAL_STALE: terminal reference has no creation identity")?
        .parse::<u64>()
        .context("TERMINAL_STALE: terminal creation identity is invalid")?;
    if parts.next().is_some() {
        bail!("TERMINAL_STALE: terminal reference has unexpected fields");
    }
    Ok(TerminalRef { root_pid, created })
}

fn validate_terminal_ref(reference: &TerminalRef) -> Result<()> {
    if process_created(reference.root_pid) != Some(reference.created) {
        bail!("TERMINAL_STALE: the referenced terminal root process is no longer the same process");
    }
    Ok(())
}

fn process_info(pid: u32, entries: &BTreeMap<u32, ProcessEntry>) -> ProcessInfo {
    let entry = entries.get(&pid);
    ProcessInfo {
        pid,
        parent_pid: entry.map_or(0, |entry| entry.parent_pid),
        name: entry
            .map(|entry| entry.name.clone())
            .unwrap_or_else(|| format!("pid-{pid}")),
        path: process_path(pid),
        created: process_created(pid),
    }
}

fn read_screen(lines: usize) -> Result<Value> {
    let conout = "CONOUT$\0".encode_utf16().collect::<Vec<_>>();
    let output = unsafe {
        CreateFileW(
            conout.as_ptr(),
            FILE_GENERIC_READ | FILE_GENERIC_WRITE,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            std::ptr::null(),
            OPEN_EXISTING,
            0,
            std::ptr::null_mut(),
        )
    };
    let output = unsafe { owned_handle(output, "TERMINAL_READ_FAILED")? };
    let mut info = CONSOLE_SCREEN_BUFFER_INFO::default();
    if unsafe { GetConsoleScreenBufferInfo(output.as_raw_handle().cast(), &mut info) } == 0 {
        return Err(last_os_error("TERMINAL_READ_FAILED"));
    }
    let width = usize::try_from(info.dwSize.X.max(0)).unwrap_or_default();
    if width == 0 {
        return Ok(json!({"lines": [], "width": 0, "height": 0}));
    }
    let requested = lines.clamp(1, MAX_LINES);
    let bottom = info.srWindow.Bottom.max(0) as usize;
    let top = bottom.saturating_add(1).saturating_sub(requested);
    let mut rendered = Vec::new();
    for y in top..=bottom {
        let mut buffer = vec![0u16; width];
        let mut read = 0u32;
        let coord = COORD {
            X: 0,
            Y: i16::try_from(y).unwrap_or(i16::MAX),
        };
        if unsafe {
            ReadConsoleOutputCharacterW(
                output.as_raw_handle().cast(),
                buffer.as_mut_ptr(),
                buffer.len() as u32,
                coord,
                &mut read,
            )
        } == 0
        {
            return Err(last_os_error("TERMINAL_READ_FAILED"));
        }
        buffer.truncate(read as usize);
        rendered.push(String::from_utf16_lossy(&buffer).trim_end().to_string());
    }
    Ok(json!({
        "lines": rendered,
        "width": info.dwSize.X.max(0),
        "height": info.dwSize.Y.max(0),
        "window": {
            "left": info.srWindow.Left,
            "top": info.srWindow.Top,
            "right": info.srWindow.Right,
            "bottom": info.srWindow.Bottom
        },
        "cursor": {"x": info.dwCursorPosition.X, "y": info.dwCursorPosition.Y}
    }))
}

fn guard_matches(send_to: &str, group: &[u32], entries: &BTreeMap<u32, ProcessEntry>) -> bool {
    let requested = send_to.trim().to_ascii_lowercase();
    if requested.is_empty() || requested == "*" {
        return false;
    }
    if let Some(pid) = requested
        .strip_prefix("pid:")
        .and_then(|value| value.parse::<u32>().ok())
    {
        return group.contains(&pid);
    }
    group.iter().any(|pid| {
        let info = process_info(*pid, entries);
        let name = info.name.to_ascii_lowercase();
        let stem = name.strip_suffix(".exe").unwrap_or(&name);
        let path = info.path.unwrap_or_default().to_ascii_lowercase();
        requested == name || requested == stem || requested == path
    })
}

fn input_record(character: u16, down: bool, virtual_key: u16) -> INPUT_RECORD {
    let mut key = KEY_EVENT_RECORD {
        bKeyDown: i32::from(down),
        wRepeatCount: 1,
        wVirtualKeyCode: virtual_key,
        ..Default::default()
    };
    key.uChar.UnicodeChar = character;
    let mut record = INPUT_RECORD {
        EventType: KEY_EVENT as u16,
        ..Default::default()
    };
    record.Event.KeyEvent = key;
    record
}

fn send_input(input: &str, execute: bool) -> Result<usize> {
    if input.chars().count() > MAX_INPUT_CHARS {
        bail!("TERMINAL_INPUT_TOO_LARGE: input exceeds {MAX_INPUT_CHARS} characters");
    }
    let conin = "CONIN$\0".encode_utf16().collect::<Vec<_>>();
    let handle = unsafe {
        CreateFileW(
            conin.as_ptr(),
            FILE_GENERIC_READ | FILE_GENERIC_WRITE,
            FILE_SHARE_READ | FILE_SHARE_WRITE,
            std::ptr::null(),
            OPEN_EXISTING,
            0,
            std::ptr::null_mut(),
        )
    };
    let handle = unsafe { owned_handle(handle, "TERMINAL_SEND_FAILED")? };

    let mut records = Vec::new();
    for character in input.encode_utf16() {
        records.push(input_record(character, true, 0));
        records.push(input_record(character, false, 0));
    }
    if execute {
        records.push(input_record(b'\r' as u16, true, 0x0D));
        records.push(input_record(b'\r' as u16, false, 0x0D));
    }
    if records.is_empty() {
        return Ok(0);
    }

    let mut written = 0u32;
    if unsafe {
        WriteConsoleInputW(
            handle.as_raw_handle().cast(),
            records.as_ptr(),
            records.len() as u32,
            &mut written,
        )
    } == 0
    {
        return Err(last_os_error("TERMINAL_SEND_FAILED"));
    }
    if written != records.len() as u32 {
        bail!(
            "TERMINAL_SEND_FAILED: console accepted {written} of {} input records",
            records.len()
        );
    }
    Ok(input.chars().count() + usize::from(execute))
}

fn list_terminals(limit: usize) -> Result<Value> {
    let entries = process_entries()?;
    let helper_pid = unsafe { GetCurrentProcessId() };
    unsafe {
        FreeConsole();
    }
    let mut seen = BTreeSet::new();
    let mut terminals = Vec::new();
    for pid in entries.keys().copied() {
        if pid == helper_pid || seen.contains(&pid) {
            continue;
        }
        let Ok(detach) = attach(pid) else {
            continue;
        };
        let group = console_processes(helper_pid);
        let title = console_title();
        drop(detach);
        if group.is_empty() {
            continue;
        }
        seen.extend(group.iter().copied());
        let Some(root) = root_pid(&group, &entries) else {
            continue;
        };
        let Some(reference) = terminal_ref(root) else {
            continue;
        };
        let processes = group
            .iter()
            .copied()
            .map(|pid| process_info(pid, &entries))
            .collect::<Vec<_>>();
        terminals.push(json!({
            "terminal_ref": reference,
            "title": title,
            "root_pid": root,
            "processes": processes
        }));
        if terminals.len() >= limit.clamp(1, MAX_LIMIT) {
            break;
        }
    }
    Ok(json!({"terminals": terminals, "total_returned": terminals.len()}))
}

fn read_terminal(reference: &TerminalRef, lines: usize) -> Result<Value> {
    validate_terminal_ref(reference)?;
    let entries = process_entries()?;
    let helper_pid = unsafe { GetCurrentProcessId() };
    let detach = attach(reference.root_pid)?;
    let group = console_processes(helper_pid);
    if !group.contains(&reference.root_pid) {
        bail!("TERMINAL_STALE: terminal root process is no longer attached to this console");
    }
    let title = console_title();
    let screen = read_screen(lines)?;
    let processes = group
        .iter()
        .copied()
        .map(|pid| process_info(pid, &entries))
        .collect::<Vec<_>>();
    drop(detach);
    Ok(json!({
        "terminal_ref": format!("winconsole:{}:{}", reference.root_pid, reference.created),
        "title": title,
        "processes": processes,
        "screen": screen
    }))
}

fn send_terminal(
    reference: &TerminalRef,
    input: &str,
    execute: bool,
    send_to: &str,
) -> Result<Value> {
    validate_terminal_ref(reference)?;
    let entries = process_entries()?;
    let helper_pid = unsafe { GetCurrentProcessId() };
    let detach = attach(reference.root_pid)?;
    let group = console_processes(helper_pid);
    if !group.contains(&reference.root_pid) {
        bail!("TERMINAL_STALE: terminal root process is no longer attached to this console");
    }
    if !guard_matches(send_to, &group, &entries) {
        bail!("TERMINAL_GUARD_FAILED: send_to does not match a process in the referenced console");
    }
    let accepted = send_input(input, execute)?;
    drop(detach);
    Ok(json!({
        "terminal_ref": format!("winconsole:{}:{}", reference.root_pid, reference.created),
        "sent": true,
        "accepted_characters": accepted,
        "execute": execute,
        "send_to": send_to
    }))
}

fn helper_result(request: HelperRequest) -> Result<Value> {
    match request {
        HelperRequest::List { limit } => list_terminals(limit),
        HelperRequest::Read {
            terminal_ref,
            lines,
        } => {
            let reference = parse_terminal_ref(&terminal_ref)?;
            read_terminal(&reference, lines)
        }
        HelperRequest::Send {
            terminal_ref,
            input,
            execute,
            send_to,
        } => {
            let reference = parse_terminal_ref(&terminal_ref)?;
            send_terminal(&reference, &input, execute, &send_to)
        }
    }
}

fn helper_paths(arguments: &[String]) -> Result<(PathBuf, PathBuf)> {
    if arguments.len() != 4 || arguments[0] != REQUEST_ARG || arguments[2] != RESULT_ARG {
        bail!(
            "usage: repository-runner {HELPER_COMMAND} --request <absolute-path> --result <absolute-path>"
        );
    }
    let request_path = PathBuf::from(&arguments[1]);
    let result_path = PathBuf::from(&arguments[3]);
    if !request_path.is_absolute() || !result_path.is_absolute() {
        bail!("Windows console helper request/result paths must be absolute");
    }
    Ok((request_path, result_path))
}

pub(crate) fn run_helper(arguments: Vec<String>) -> Result<()> {
    let (request_path, result_path) = helper_paths(&arguments)?;
    let input = fs::read(&request_path).context("Windows console helper request is unavailable")?;
    let _ = fs::remove_file(&request_path);
    let request: HelperRequest =
        serde_json::from_slice(&input).context("Windows console helper request is invalid")?;
    let value = match helper_result(request) {
        Ok(value) => json!({"ok": true, "value": value}),
        Err(error) => json!({"ok": false, "error": format!("{error:#}")}),
    };
    if let Some(parent) = result_path.parent() {
        fs::create_dir_all(parent)?;
    }
    let temporary = result_path.with_extension(format!("{}.tmp", uuid::Uuid::new_v4().simple()));
    {
        let mut output = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&temporary)?;
        output.write_all(&serde_json::to_vec(&value)?)?;
        output.sync_all()?;
    }
    fs::rename(temporary, result_path)?;
    Ok(())
}

async fn invoke_helper(config_dir: &Path, request: &HelperRequest) -> Result<Value> {
    let temp = crate::resource_resolver::Resolver::new(config_dir)
        .temp_state()?
        .path
        .join("windows-console");
    fs::create_dir_all(&temp)?;
    let identity = uuid::Uuid::new_v4().simple().to_string();
    let request_path = temp.join(format!("{identity}.request.json"));
    let result_path = temp.join(format!("{identity}.result.json"));
    {
        let mut request_file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&request_path)?;
        request_file.write_all(&serde_json::to_vec(request)?)?;
        request_file.sync_all()?;
    }
    let executable =
        std::env::current_exe().context("cannot resolve repository-runner executable")?;
    let mut command = tokio::process::Command::new(executable);
    command
        .arg(HELPER_COMMAND)
        .arg(REQUEST_ARG)
        .arg(&request_path)
        .arg(RESULT_ARG)
        .arg(&result_path)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    let mut child = command
        .spawn()
        .context("cannot start Windows console helper")?;
    let status = match tokio::time::timeout(HELPER_TIMEOUT, child.wait()).await {
        Ok(status) => status?,
        Err(_) => {
            let _ = child.kill().await;
            bail!(
                "TERMINAL_HELPER_TIMEOUT: Windows console helper exceeded {:?}",
                HELPER_TIMEOUT
            );
        }
    };
    if !status.success() {
        bail!("TERMINAL_HELPER_FAILED: Windows console helper exited with {status}");
    }
    let bytes = fs::read(&result_path).context("Windows console helper produced no result")?;
    let _ = fs::remove_file(&result_path);
    let _ = fs::remove_file(&request_path);
    let wrapper: Value = serde_json::from_slice(&bytes)?;
    if wrapper.get("ok").and_then(Value::as_bool) == Some(true) {
        return wrapper
            .get("value")
            .cloned()
            .context("Windows console helper result has no value");
    }
    bail!(
        "{}",
        wrapper
            .get("error")
            .and_then(Value::as_str)
            .unwrap_or("TERMINAL_HELPER_FAILED")
    )
}

pub(crate) async fn manage(
    config_dir: &Path,
    arguments: &serde_json::Map<String, Value>,
) -> Result<Value> {
    let action = arguments
        .get("action")
        .and_then(Value::as_str)
        .context("manage_terminal.action is required")?;
    let request = match action {
        "list" => HelperRequest::List {
            limit: arguments
                .get("limit")
                .and_then(Value::as_u64)
                .map(|value| value as usize)
                .unwrap_or(DEFAULT_LIMIT)
                .clamp(1, MAX_LIMIT),
        },
        "read" => HelperRequest::Read {
            terminal_ref: arguments
                .get("terminal_ref")
                .and_then(Value::as_str)
                .context("manage_terminal.read requires terminal_ref")?
                .to_string(),
            lines: arguments
                .get("lines")
                .and_then(Value::as_u64)
                .map(|value| value as usize)
                .unwrap_or(DEFAULT_LINES)
                .clamp(1, MAX_LINES),
        },
        "send" => {
            let send_to = arguments
                .get("send_to")
                .and_then(Value::as_str)
                .context("manage_terminal.send requires send_to")?;
            if send_to.trim().is_empty() || send_to == "*" {
                bail!(
                    "manage_terminal.send_to must identify one process name/path or pid:<PID>; wildcard is forbidden"
                );
            }
            HelperRequest::Send {
                terminal_ref: arguments
                    .get("terminal_ref")
                    .and_then(Value::as_str)
                    .context("manage_terminal.send requires terminal_ref")?
                    .to_string(),
                input: arguments
                    .get("input")
                    .and_then(Value::as_str)
                    .context("manage_terminal.send requires input")?
                    .to_string(),
                execute: arguments
                    .get("execute")
                    .and_then(Value::as_bool)
                    .unwrap_or(false),
                send_to: send_to.to_string(),
            }
        }
        _ => bail!("manage_terminal.action must be list, read, or send"),
    };
    invoke_helper(config_dir, &request).await
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn terminal_reference_rejects_stale_or_malformed_identity() {
        assert!(parse_terminal_ref("bad:1:2").is_err());
        assert!(parse_terminal_ref("winconsole:abc:2").is_err());
        let parsed = parse_terminal_ref("winconsole:42:99").unwrap();
        assert_eq!(parsed.root_pid, 42);
        assert_eq!(parsed.created, 99);
    }

    #[test]
    fn send_guard_pid_match_is_exact_and_wildcard_never_matches() {
        let entries = BTreeMap::new();
        assert!(guard_matches("pid:42", &[7, 42, 90], &entries));
        assert!(!guard_matches("pid:41", &[7, 42, 90], &entries));
        assert!(!guard_matches("*", &[42], &entries));
        assert!(!guard_matches("", &[42], &entries));
    }

    #[test]
    fn input_records_preserve_unicode_and_enter_is_explicit() {
        let record = input_record('ژ' as u16, true, 0);
        assert_eq!(record.EventType, KEY_EVENT as u16);
        let key = unsafe { record.Event.KeyEvent };
        assert_ne!(key.bKeyDown, 0);
        assert_eq!(unsafe { key.uChar.UnicodeChar }, 'ژ' as u16);
        assert_eq!(key.wVirtualKeyCode, 0);
    }
}
