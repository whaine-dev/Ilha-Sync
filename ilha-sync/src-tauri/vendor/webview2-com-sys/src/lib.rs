#[allow(
    non_snake_case,
    non_upper_case_globals,
    non_camel_case_types,
    dead_code,
    clippy::all
)]
pub mod Microsoft {
    pub mod Web {
        pub mod WebView2 {
            pub mod Win32 {
                mod windows_core {
                    macro_rules! link_webview2 {
                        ($library:literal $abi:literal fn $($function:tt)*) => (
                            #[cfg_attr(
                                target_env = "msvc",
                                link(name = "WebView2LoaderStatic", kind = "static")
                            )]
                            #[cfg_attr(
                                not(target_env = "msvc"),
                                link(name = "WebView2Loader.dll")
                            )]
                            extern $abi {
                                pub fn $($function)*;
                            }
                        )
                    }

                    pub(crate) use ::windows_core::*;
                    pub(crate) use link_webview2 as link;
                }

                include!("bindings.rs");
            }
        }
    }
}

pub mod declared_interfaces;

#[cfg(test)]
mod test {
    use windows_core::w;

    use crate::Microsoft::Web::WebView2::Win32::*;

    #[test]
    fn compare_eq() {
        let mut result = 1;
        unsafe { CompareBrowserVersions(w!("1.0.0"), w!("1.0.0"), &mut result) }.unwrap();
        assert_eq!(0, result);
    }

    #[test]
    fn compare_lt() {
        let mut result = 0;
        unsafe { CompareBrowserVersions(w!("1.0.0"), w!("1.0.1"), &mut result) }.unwrap();
        assert_eq!(-1, result);
    }

    #[test]
    fn compare_gt() {
        let mut result = 0;
        unsafe { CompareBrowserVersions(w!("2.0.0"), w!("1.0.1"), &mut result) }.unwrap();
        assert_eq!(1, result);
    }
}

/// Ilha Sync: o WebView2Loader.dll vai dentro do .exe e é carregado daqui.
#[cfg(windows)]
pub(crate) mod embedded {
    use core::ffi::c_void;
    use std::{os::windows::ffi::OsStrExt, sync::OnceLock};
    const DLL: &[u8] = include_bytes!("../x64/WebView2Loader.dll");

    windows_core::link!("kernel32.dll" "system" fn LoadLibraryW(name: *const u16) -> *mut c_void);
    windows_core::link!("kernel32.dll" "system" fn GetProcAddress(module: *mut c_void, name: *const u8) -> *const c_void);

    fn module() -> usize {
        static M: OnceLock<usize> = OnceLock::new();
        *M.get_or_init(|| {
            let base = std::env::var_os("LOCALAPPDATA").map(std::path::PathBuf::from).unwrap_or_else(std::env::temp_dir);
            let dir = base.join("IlhaSync");
            let _ = std::fs::create_dir_all(&dir);
            let file = dir.join("WebView2Loader.dll");
            if std::fs::read(&file).map_or(true, |old| old != DLL) {
                let _ = std::fs::write(&file, DLL);
            }
            let wide: Vec<u16> = file.as_os_str().encode_wide().chain(Some(0)).collect();
            unsafe { LoadLibraryW(wide.as_ptr()) as usize }
        })
    }
    pub unsafe fn proc(name: &[u8]) -> *const c_void {
        let p = unsafe { GetProcAddress(module() as *mut c_void, name.as_ptr()) };
        assert!(!p.is_null(), "WebView2Loader indisponível");
        p
    }
}
