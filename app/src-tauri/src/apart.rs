//! For tests: runs one in a program of its own, with a clipboard of its own,
//! so that none ever touches the user's.
//!
//! In Windows, a clipboard belongs to a window station. The user's windows are
//! in the one called `WinSta0`. This makes another, which has no screen.

use std::ffi::c_void;
use std::io::{Read, pipe};
use std::os::windows::io::AsRawHandle;
use std::sync::{Mutex, PoisonError};
use std::time::Duration;
use std::{any, env, process, thread};

use windows::Win32::Foundation::{CloseHandle, HANDLE, HANDLE_FLAG_INHERIT, SetHandleInformation};
use windows::Win32::System::StationsAndDesktops::{
    CreateDesktopW, CreateWindowStationW, GetProcessWindowStation, GetThreadDesktop,
    GetUserObjectInformationW, SetProcessWindowStation, UOI_NAME,
};
use windows::Win32::System::Threading::{
    CREATE_NO_WINDOW, CreateProcessW, GetCurrentThreadId, GetExitCodeProcess, INFINITE,
    PROCESS_INFORMATION, STARTF_USESTDHANDLES, STARTUPINFOW, WaitForSingleObject,
};
use windows::core::{HSTRING, PWSTR, Result};

/// The desktop that tests run on.
const DESKTOP: &str = "snipscrub-tests";
/// All rights to the station and the desktop: `MAXIMUM_ALLOWED`.
const ALL: u32 = 0x0200_0000;
/// The exit code of a program that ran its test to the end. The test runner
/// itself returns others.
const PASSED: u32 = 42;
/// How long one test may take.
const LIMIT: Duration = Duration::from_secs(60);

/// Runs `test`, the body of the test that calls this.
pub fn apart<F: FnOnce()>(test: F) {
    let desktop = unsafe { GetThreadDesktop(GetCurrentThreadId()) }.expect("a desktop");
    if name(HANDLE(desktop.0)) == DESKTOP {
        let station = unsafe { GetProcessWindowStation() }.expect("a station");
        assert_ne!(name(HANDLE(station.0)), "WinSta0");
        thread::spawn(|| {
            thread::sleep(LIMIT);
            println!("it took too long");
            process::exit(1);
        });
        test();
        process::exit(PASSED as i32);
    }

    // One at a time, as they share that one clipboard.
    static PLACE: Mutex<Option<String>> = Mutex::new(None);
    let mut place = PLACE.lock().unwrap_or_else(PoisonError::into_inner);
    let place = place.get_or_insert_with(|| make_place().expect("a window station"));
    // `snipscrub_app::watch::tests::name_of_the_test::{{closure}}`
    let path = any::type_name::<F>().trim_end_matches("::{{closure}}");
    let (_, test) = path.split_once("::").expect("a path");
    let (code, output) = run(test, place).expect("a program of its own");
    assert_eq!(
        code, PASSED,
        "the exit code of {test}, which said:\n{output}"
    );
}

/// Makes the station and its desktop, and returns what Windows calls the two
/// together. They're there until this program ends.
fn make_place() -> Result<String> {
    unsafe {
        let own = GetProcessWindowStation()?;
        // Only an administrator can choose a name. Without one, there's one
        // station for everything the user runs.
        let station = CreateWindowStationW(None, 0, ALL, None)?;
        // A desktop is always made in the station the program is in.
        SetProcessWindowStation(station)?;
        let desktop = CreateDesktopW(
            &HSTRING::from(DESKTOP),
            None,
            None,
            Default::default(),
            ALL,
            None,
        );
        SetProcessWindowStation(own)?;
        desktop?;
        Ok(format!("{}\\{DESKTOP}", name(HANDLE(station.0))))
    }
}

/// Runs this program again at `place`, for one test only. Returns its exit
/// code and what it printed.
fn run(test: &str, place: &str) -> Result<(u32, String)> {
    let program = env::current_exe().expect("this program");
    let line = format!(
        "\"{}\" --exact {test} --include-ignored --nocapture",
        program.display()
    );
    let mut line: Vec<u16> = line.encode_utf16().chain([0]).collect();
    let mut place: Vec<u16> = place.encode_utf16().chain([0]).collect();
    let (mut output, input) = pipe().expect("a pipe");
    let handle = HANDLE(input.as_raw_handle());
    let startup = STARTUPINFOW {
        cb: size_of::<STARTUPINFOW>() as u32,
        lpDesktop: PWSTR(place.as_mut_ptr()),
        dwFlags: STARTF_USESTDHANDLES,
        hStdOutput: handle,
        hStdError: handle,
        ..Default::default()
    };
    let mut started = PROCESS_INFORMATION::default();
    unsafe {
        SetHandleInformation(handle, HANDLE_FLAG_INHERIT.0, HANDLE_FLAG_INHERIT)?;
        CreateProcessW(
            None,
            Some(PWSTR(line.as_mut_ptr())),
            None,
            None,
            true,
            CREATE_NO_WINDOW,
            None,
            None,
            &startup,
            &mut started,
        )?;
    }
    drop(input);
    let mut printed = Vec::new();
    output.read_to_end(&mut printed).expect("its output");
    let mut code = 0;
    unsafe {
        WaitForSingleObject(started.hProcess, INFINITE);
        GetExitCodeProcess(started.hProcess, &mut code)?;
        CloseHandle(started.hThread)?;
        CloseHandle(started.hProcess)?;
    }
    Ok((code, String::from_utf8_lossy(&printed).into_owned()))
}

/// The name of a window station or a desktop.
fn name(object: HANDLE) -> String {
    let mut name = [0u16; 128];
    let into = name.as_mut_ptr().cast::<c_void>();
    let size = size_of_val(&name) as u32;
    unsafe { GetUserObjectInformationW(object, UOI_NAME, Some(into), size, None) }.expect("a name");
    let end = name.iter().position(|c| *c == 0).unwrap_or(name.len());
    String::from_utf16_lossy(&name[..end])
}
