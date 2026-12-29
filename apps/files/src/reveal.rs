//! "Show in folder" of browsers and other programs, on Windows. They do not say which file on the command line:
//! `SHOpenFolderAndSelectItems` starts the default explorer with the folder alone, waits for a window that says it
//! shows it (in `IShellWindows`) and asks that window's view to select the items. This is that window, as far as
//! the question goes.

use std::{ffi::c_void, os::windows::ffi::{OsStrExt as _, OsStringExt as _}, path::{Path, PathBuf}, sync::Mutex};

use windows::{
    Win32::{
        Foundation::{E_NOINTERFACE, E_NOTIMPL, HWND, LPARAM, LRESULT, RECT, S_FALSE, VARIANT_TRUE, WPARAM},
        System::{
            Com::{
                CLSCTX_ALL, CoCreateInstance, DISPATCH_FLAGS, DISPPARAMS, EXCEPINFO, IDispatch, IDispatch_Impl, IServiceProvider, IServiceProvider_Impl, IStream,
                ITypeInfo,
            },
            Ole::{IOleWindow_Impl, OLEMENUGROUPWIDTHS},
            Variant::{InitVariantFromBuffer, VARIANT, VariantClear},
        },
        UI::{
            Controls::{LPFNSVADDPROPSHEETPAGE, TBBUTTON},
            Shell::{
                _SVGIO, Common::ITEMIDLIST, FOLDERSETTINGS, GPFIDL_FLAGS, ILCombine, ILFree, ILGetSize, IShellBrowser, IShellBrowser_Impl, IShellView,
                IShellView_Impl, IShellWindows, SHGetPathFromIDListEx, SHParseDisplayName, SWC_BROWSER, ShellWindows,
            },
            WindowsAndMessaging::{HMENU, MSG},
        },
    },
    core::{BOOL, GUID, HRESULT, IUnknownImpl as _, PCWSTR, Ref, Result, implement},
};

/// The items asked to be selected, with the flags of each request (`SVSI_*`).
static ASKED: Mutex<Vec<(PathBuf, u32)>> = Mutex::new(Vec::new());

pub fn take() -> Vec<(PathBuf, u32)> {
    ASKED.lock().map(|mut a| std::mem::take(&mut *a)).unwrap_or_default()
}

/// The folder, as the shell names it. Freed with the window that holds it.
struct Folder(*mut ITEMIDLIST);

impl Drop for Folder {
    fn drop(&mut self) {
        unsafe { ILFree(Some(self.0)) }
    }
}

#[implement(IDispatch, IServiceProvider, IShellBrowser, IShellView)]
struct View {
    folder: Folder,
    hwnd: isize,
    wake: Box<dyn Fn()>,
}

/// The registration, which lasts while this does. To be used and dropped on the window's thread.
pub struct ShellWindow {
    windows: IShellWindows,
    cookie: i32,
}

impl Drop for ShellWindow {
    fn drop(&mut self) {
        let _ = unsafe { self.windows.Revoke(self.cookie) };
    }
}

/// Says that the window `hwnd` shows `folder`. `wake` is called when items are asked to be selected.
pub fn offer(folder: &Path, hwnd: isize, wake: impl Fn() + 'static) -> Result<ShellWindow> {
    let name: Vec<u16> = folder.as_os_str().encode_wide().chain([0]).collect();
    let mut pidl = std::ptr::null_mut();
    unsafe { SHParseDisplayName(PCWSTR(name.as_ptr()), None::<&windows::Win32::System::Com::IBindCtx>, &mut pidl, 0, None)? };
    let folder = Folder(pidl);
    let bytes = unsafe { ILGetSize(Some(folder.0)) };
    let mut location = unsafe { InitVariantFromBuffer(folder.0.cast(), bytes)? };
    let view: IDispatch = View { folder, hwnd, wake: Box::new(wake) }.into();
    let done = (|| unsafe {
        let windows: IShellWindows = CoCreateInstance(&ShellWindows, None, CLSCTX_ALL)?;
        let cookie = windows.Register(&view, hwnd as i32, SWC_BROWSER)?;
        let shell = ShellWindow { windows, cookie };
        shell.windows.OnNavigate(cookie, &location)?;
        shell.windows.OnActivated(cookie, VARIANT_TRUE)?;
        Ok(shell)
    })();
    let _ = unsafe { VariantClear(&mut location) };
    done
}

fn no<T>() -> Result<T> {
    Err(E_NOTIMPL.into())
}

impl IDispatch_Impl for View_Impl {
    fn GetTypeInfoCount(&self) -> Result<u32> {
        Ok(0)
    }
    fn GetTypeInfo(&self, _: u32, _: u32) -> Result<ITypeInfo> {
        no()
    }
    fn GetIDsOfNames(&self, _: *const GUID, _: *const PCWSTR, _: u32, _: u32, _: *mut i32) -> Result<()> {
        no()
    }
    fn Invoke(&self, _: i32, _: *const GUID, _: u32, _: DISPATCH_FLAGS, _: *const DISPPARAMS, _: *mut VARIANT, _: *mut EXCEPINFO, _: *mut u32) -> Result<()> {
        no()
    }
}

impl IServiceProvider_Impl for View_Impl {
    fn QueryService(&self, _: *const GUID, riid: *const GUID, out: *mut *mut c_void) -> Result<()> {
        if riid.is_null() || out.is_null() {
            return Err(E_NOINTERFACE.into());
        }
        unsafe { self.QueryInterface(riid, out).ok() }
    }
}

impl IOleWindow_Impl for View_Impl {
    fn GetWindow(&self) -> Result<HWND> {
        Ok(HWND(self.hwnd as *mut c_void))
    }
    fn ContextSensitiveHelp(&self, _: BOOL) -> Result<()> {
        no()
    }
}

impl IShellBrowser_Impl for View_Impl {
    fn InsertMenusSB(&self, _: HMENU, _: *mut OLEMENUGROUPWIDTHS) -> Result<()> {
        no()
    }
    fn SetMenuSB(&self, _: HMENU, _: isize, _: HWND) -> Result<()> {
        no()
    }
    fn RemoveMenusSB(&self, _: HMENU) -> Result<()> {
        no()
    }
    fn SetStatusTextSB(&self, _: &PCWSTR) -> Result<()> {
        no()
    }
    fn EnableModelessSB(&self, _: BOOL) -> Result<()> {
        no()
    }
    fn TranslateAcceleratorSB(&self, _: *const MSG, _: u16) -> Result<()> {
        no()
    }
    fn BrowseObject(&self, _: *const ITEMIDLIST, _: u32) -> Result<()> {
        no()
    }
    fn GetViewStateStream(&self, _: u32) -> Result<IStream> {
        no()
    }
    fn GetControlWindow(&self, _: u32) -> Result<HWND> {
        no()
    }
    fn SendControlMsg(&self, _: u32, _: u32, _: WPARAM, _: LPARAM, _: *mut LRESULT) -> Result<()> {
        no()
    }
    fn QueryActiveShellView(&self) -> Result<IShellView> {
        Ok(self.to_interface())
    }
    fn OnViewWindowActive(&self, _: Ref<IShellView>) -> Result<()> {
        no()
    }
    fn SetToolbarItems(&self, _: *const TBBUTTON, _: u32, _: u32) -> Result<()> {
        no()
    }
}

impl IShellView_Impl for View_Impl {
    fn TranslateAccelerator(&self, _: *const MSG) -> HRESULT {
        S_FALSE
    }
    fn EnableModeless(&self, _: BOOL) -> Result<()> {
        no()
    }
    fn UIActivate(&self, _: u32) -> Result<()> {
        Ok(())
    }
    fn Refresh(&self) -> Result<()> {
        Ok(())
    }
    fn CreateViewWindow(&self, _: Ref<IShellView>, _: *const FOLDERSETTINGS, _: Ref<IShellBrowser>, _: *const RECT) -> Result<HWND> {
        no()
    }
    fn DestroyViewWindow(&self) -> Result<()> {
        no()
    }
    fn GetCurrentInfo(&self) -> Result<FOLDERSETTINGS> {
        no()
    }
    fn AddPropertySheetPages(&self, _: u32, _: LPFNSVADDPROPSHEETPAGE, _: LPARAM) -> Result<()> {
        no()
    }
    fn SaveViewState(&self) -> Result<()> {
        no()
    }
    fn SelectItem(&self, item: *const ITEMIDLIST, flags: u32) -> Result<()> {
        if item.is_null() {
            return Ok(());
        }
        let mut name = vec![0u16; 32768];
        let found = unsafe {
            let whole = ILCombine(Some(self.folder.0), Some(item));
            let found = !whole.is_null() && SHGetPathFromIDListEx(whole, &mut name, GPFIDL_FLAGS(0)).as_bool();
            ILFree(Some(whole));
            found
        };
        if found {
            let end = name.iter().position(|&c| c == 0).unwrap_or(0);
            if let Ok(mut asked) = ASKED.lock() {
                asked.push((std::ffi::OsString::from_wide(&name[..end]).into(), flags));
            }
            (self.wake)();
        }
        Ok(())
    }
    fn GetItemObject(&self, _: &_SVGIO, _: *const GUID, _: *mut *mut c_void) -> Result<()> {
        no()
    }
}
