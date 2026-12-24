#[cfg(windows)]
#[allow(unsafe_code)]
pub fn attach_to_parent() {
    use windows_sys::Win32::{
        Foundation::{HANDLE, INVALID_HANDLE_VALUE},
        Storage::FileSystem::{FILE_TYPE_UNKNOWN, GetFileType},
        System::Console::{
            ATTACH_PARENT_PROCESS, AttachConsole, GetStdHandle, STD_ERROR_HANDLE, STD_HANDLE,
            STD_INPUT_HANDLE, STD_OUTPUT_HANDLE, SetStdHandle,
        },
    };

    const STREAMS: [STD_HANDLE; 3] = [STD_INPUT_HANDLE, STD_OUTPUT_HANDLE, STD_ERROR_HANDLE];

    let open = |which: STD_HANDLE| -> Option<HANDLE> {
        let handle = unsafe { GetStdHandle(which) };

        if handle.is_null() || handle == INVALID_HANDLE_VALUE {
            return None;
        }

        (unsafe { GetFileType(handle) } != FILE_TYPE_UNKNOWN).then_some(handle)
    };

    let preserved = STREAMS.map(|which| (which, open(which)));

    if preserved.iter().all(|(_, handle)| handle.is_some()) {
        return;
    }

    if unsafe { AttachConsole(ATTACH_PARENT_PROCESS) } == 0 {
        return;
    }

    for (which, handle) in preserved {
        if let Some(handle) = handle {
            let _inherited_stream_stays = unsafe { SetStdHandle(which, handle) };
        }
    }
}

#[cfg(not(windows))]
pub fn attach_to_parent() {}
