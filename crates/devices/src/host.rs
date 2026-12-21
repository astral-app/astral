use std::io::Read;
use std::path::Path;

const TOKEN_BYTES: usize = 16;

pub fn random_hex() -> Result<String, String> {
    let mut bytes = [0u8; TOKEN_BYTES];
    std::fs::File::open("/dev/urandom")
        .and_then(|mut file| file.read_exact(&mut bytes))
        .map_err(|error| format!("Failed to read random bytes: {error}"))?;

    Ok(bytes.iter().map(|byte| format!("{byte:02x}")).collect())
}

pub fn free_gigabytes(directory: &Path) -> i64 {
    use std::os::unix::ffi::OsStrExt;

    let Ok(path) = std::ffi::CString::new(directory.as_os_str().as_bytes()) else {
        return 0;
    };

    let mut stats = std::mem::MaybeUninit::<libc::statvfs>::uninit();

    if unsafe { libc::statvfs(path.as_ptr(), stats.as_mut_ptr()) } != 0 {
        return 0;
    }

    let stats = unsafe { stats.assume_init() };
    let bytes = u128::from(stats.f_bavail) * u128::from(stats.f_frsize);
    i64::try_from(bytes >> 30).unwrap_or(i64::MAX)
}

#[cfg(target_os = "macos")]
pub fn process_paths() -> Vec<(i32, String)> {
    let capacity = unsafe { libc::proc_listallpids(std::ptr::null_mut(), 0) }.max(0) as usize + 64;
    let mut pids = vec![0i32; capacity];
    let size = (pids.len() * std::mem::size_of::<i32>()) as libc::c_int;
    let count = unsafe { libc::proc_listallpids(pids.as_mut_ptr().cast(), size) }.max(0) as usize;
    let mut buffer = vec![0u8; libc::PROC_PIDPATHINFO_MAXSIZE as usize];

    pids.into_iter()
        .take(count)
        .filter_map(|pid| {
            let length =
                unsafe { libc::proc_pidpath(pid, buffer.as_mut_ptr().cast(), buffer.len() as u32) };

            (length > 0).then(|| {
                (
                    pid,
                    String::from_utf8_lossy(&buffer[..length as usize]).into_owned(),
                )
            })
        })
        .collect()
}

#[cfg(not(target_os = "macos"))]
pub fn process_paths() -> Vec<(i32, String)> {
    let Ok(entries) = std::fs::read_dir("/proc") else {
        return Vec::new();
    };

    entries
        .flatten()
        .filter_map(|entry| {
            let pid = entry.file_name().to_string_lossy().parse().ok()?;
            let path = std::fs::read_link(entry.path().join("exe")).ok()?;
            Some((pid, path.to_string_lossy().into_owned()))
        })
        .collect()
}

pub fn find_process(fragment: &str) -> Option<i32> {
    let me = std::process::id() as i32;
    let mut found = None;

    for (pid, path) in process_paths() {
        if path.contains(fragment) {
            if pid == me {
                return Some(pid);
            }

            found = found.or(Some(pid));
        }
    }

    found
}

pub fn process_running(pattern: &str) -> bool {
    use sysinfo::{ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};

    let Ok(mut system) = System::new() else {
        return false;
    };

    system.refresh_processes_specifics(
        ProcessesToUpdate::All,
        true,
        ProcessRefreshKind::nothing().with_cmd(UpdateKind::Always),
    );

    system.processes().values().any(|process| {
        let command_line: Vec<String> = process
            .cmd()
            .iter()
            .map(|part| part.to_string_lossy().into_owned())
            .collect();

        command_line.join(" ").contains(pattern)
    })
}
