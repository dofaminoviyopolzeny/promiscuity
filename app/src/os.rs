// Мелочи Windows, которые нужны и окну, и программе: буфер обмена, диалоги, проводник, память, батарея. У Mac то же самое в os_mac.rs.
use crate::core::util::wide;
use std::path::PathBuf;
use windows::{core::*, Win32::{Foundation::*, Security::Cryptography::*, System::{Com::*, DataExchange::*, Memory::*, Ole::*, Power::*, SystemInformation::*}, UI::{HiDpi::*, Shell::*, WindowsAndMessaging::*}}};
pub type Hw = HWND;
pub fn dpi() -> u32 { unsafe { GetDpiForSystem() } }
pub fn single(name: &str) -> bool { unsafe { let _ = windows::Win32::System::Threading::CreateMutexW(None, true, PCWSTR(wide(&format!("Local\\{name}")).as_ptr())); if GetLastError() != ERROR_ALREADY_EXISTS { return true; } if let Ok(h) = FindWindowW(if name.starts_with("panel") { w!("PromiscuityPanel") } else { w!("PromiscuityLauncher") }, None) { let _ = ShowWindow(h, SW_RESTORE); let _ = SetForegroundWindow(h); } false } }
pub unsafe fn list(h: HDROP) -> Vec<PathBuf> { unsafe { (0..DragQueryFileW(h, !0, None)).map(|i| { let n = DragQueryFileW(h, i, None) as usize; let mut b = vec![0u16; n + 1]; DragQueryFileW(h, i, Some(&mut b)); PathBuf::from(String::from_utf16_lossy(&b[..n])) }).collect() } }
// ---------- буфер обмена ----------
pub enum Clip { None, Text(String), Files(Vec<PathBuf>), Dib(Vec<u8>) }
pub fn paste(h: HWND, pic: bool) -> Clip { unsafe { if OpenClipboard(Some(h)).is_err() { return Clip::None; } let mem = |f: u32| -> Option<Vec<u8>> { let g = HGLOBAL(GetClipboardData(f).ok()?.0); let p = GlobalLock(g); if p.is_null() { return None; } let v = std::slice::from_raw_parts(p as *const u8, GlobalSize(g)).to_vec(); let _ = GlobalUnlock(g); Some(v) }; let r = if pic { if let Ok(d) = GetClipboardData(CF_HDROP.0 as u32) { Clip::Files(list(HDROP(d.0))) } else if let Some(d) = mem(CF_DIB.0 as u32) { Clip::Dib(d) } else { Clip::None } } else { mem(CF_UNICODETEXT.0 as u32).map(|b| { let w: Vec<u16> = b.chunks_exact(2).map(|c| u16::from_le_bytes([c[0], c[1]])).take_while(|c| *c != 0).collect(); Clip::Text(String::from_utf16_lossy(&w)) }).unwrap_or(Clip::None) }; let _ = CloseClipboard(); r } }
pub fn copy(h: HWND, s: &str) { unsafe { if OpenClipboard(Some(h)).is_err() { return; } let _ = EmptyClipboard(); let w = wide(s); if let Ok(g) = GlobalAlloc(GMEM_MOVEABLE, w.len() * 2) { let p = GlobalLock(g) as *mut u16; if !p.is_null() { std::ptr::copy_nonoverlapping(w.as_ptr(), p, w.len()); let _ = GlobalUnlock(g); let _ = SetClipboardData(CF_UNICODETEXT.0 as u32, Some(HANDLE(g.0))); } } let _ = CloseClipboard(); } }
// ---------- диалоги и проводник ----------
#[derive(Clone, Copy, PartialEq)] pub enum Ask { Picture, Folder, Java, Mod, Zip }
pub fn choose(h: isize, k: Ask) -> Vec<PathBuf> { unsafe { let _ = CoInitializeEx(None, COINIT_APARTMENTTHREADED); let r = (|| -> Result<Vec<PathBuf>> { let d: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_ALL)?; let (t, n, m, o) = match k { Ask::Picture => (w!("Картинка на фон"), w!("Картинки"), w!("*.png;*.jpg;*.jpeg;*.webp;*.gif;*.bmp"), FOS_FILEMUSTEXIST), Ask::Folder => (w!("Выбери папку"), w!(""), w!(""), FOS_PICKFOLDERS), Ask::Java => (w!("Где Java"), w!("Java"), w!("javaw.exe;java.exe"), FOS_FILEMUSTEXIST), Ask::Mod => (w!("Добавить моды"), w!("Моды"), w!("*.jar"), FOS_ALLOWMULTISELECT | FOS_FILEMUSTEXIST), Ask::Zip => (w!("Добавить"), w!("Архивы"), w!("*.zip"), FOS_ALLOWMULTISELECT | FOS_FILEMUSTEXIST) }; d.SetOptions(d.GetOptions()? | o | FOS_FORCEFILESYSTEM)?; d.SetTitle(t)?; if k != Ask::Folder { d.SetFileTypes(&[windows::Win32::UI::Shell::Common::COMDLG_FILTERSPEC { pszName: n, pszSpec: m }])?; } d.Show(Some(HWND(h as _)))?; let l = d.GetResults()?; let mut v = vec![]; for i in 0..l.GetCount()? { let p = l.GetItemAt(i)?.GetDisplayName(SIGDN_FILESYSPATH)?; v.push(PathBuf::from(p.to_string().unwrap_or_default())); CoTaskMemFree(Some(p.0 as _)); } Ok(v) })(); CoUninitialize(); r.unwrap_or_default() } }
// открыть папку или страницу. Сайты только https
pub fn open(s: &str) { let s = s.replace('/', if s.starts_with("https://") || s.starts_with("http://") { "/" } else { "\\" }); unsafe { ShellExecuteW(None, w!("open"), PCWSTR(wide(&s).as_ptr()), None, None, SW_SHOWNORMAL); } }
pub fn reveal(p: &std::path::Path) { let a = format!("/select,\"{}\"", p.to_string_lossy().replace('/', "\\")); unsafe { ShellExecuteW(None, w!("open"), w!("explorer.exe"), PCWSTR(wide(&a).as_ptr()), None, SW_SHOWNORMAL); } }
pub fn ram() -> f32 { unsafe { let mut m = MEMORYSTATUSEX { dwLength: size_of::<MEMORYSTATUSEX>() as u32, ..Default::default() }; let _ = GlobalMemoryStatusEx(&mut m); m.ullTotalPhys as f32 / (1u64 << 30) as f32 } }
pub fn battery() -> bool { unsafe { let mut s = SYSTEM_POWER_STATUS::default(); GetSystemPowerStatus(&mut s).is_ok() && s.ACLineStatus == 0 } }
// местное время: год, месяц с нуля, день, часы дробью
pub fn now() -> (i32, usize, i32, f32) { let t = unsafe { GetLocalTime() }; (t.wYear as i32, t.wMonth as usize - 1, t.wDay as i32, t.wHour as f32 + t.wMinute as f32 / 60.0 + t.wSecond as f32 / 3600.0) }
// появилось ли у программы своё окно
pub fn has_window(pid: u32) -> bool { struct Q(u32, bool); unsafe extern "system" fn f(h: HWND, l: LPARAM) -> BOOL { unsafe { let q = &mut *(l.0 as *mut Q); let mut p = 0; GetWindowThreadProcessId(h, Some(&mut p)); if p == q.0 && IsWindowVisible(h).as_bool() { let mut r = RECT::default(); let _ = GetWindowRect(h, &mut r); if r.right - r.left > 200 || IsIconic(h).as_bool() { q.1 = true; return false.into(); } } true.into() } } let mut q = Q(pid, false); unsafe { let _ = EnumWindows(Some(f), LPARAM(&mut q as *mut _ as isize)); } q.1 }
// сколько памяти занял лаунчер (МБ) и сколько процессора потратил (с)
pub fn mem() -> f64 { use windows::Win32::System::{ProcessStatus::*, Threading::*}; let mut c = PROCESS_MEMORY_COUNTERS_EX::default(); unsafe { let _ = GetProcessMemoryInfo(GetCurrentProcess(), &mut c as *mut _ as *mut _, size_of_val(&c) as u32); } c.PrivateUsage as f64 / 1048576.0 }
pub fn cpu() -> f64 { use windows::Win32::{Foundation::FILETIME, System::Threading::*}; let (mut a, mut b, mut k, mut u) = (FILETIME::default(), FILETIME::default(), FILETIME::default(), FILETIME::default()); unsafe { let _ = GetProcessTimes(GetCurrentProcess(), &mut a, &mut b, &mut k, &mut u); } let s = |f: FILETIME| ((f.dwHighDateTime as u64) << 32 | f.dwLowDateTime as u64) as f64 / 1e7; s(k) + s(u) }
// вывод в терминал, из которого запустили
pub fn console() { unsafe { let _ = windows::Win32::System::Console::AttachConsole(!0); } }
// папка для данных лаунчера, если другую не выбрали
pub fn home() -> PathBuf { PathBuf::from(std::env::var("APPDATA").unwrap_or_else(|_| ".".into())).join("promiscuity") }
// новый поток: Windows просит представиться, прежде чем звать её диалоги и картинки
pub fn thread() { unsafe { let _ = CoInitializeEx(None, COINIT_MULTITHREADED); } }
// подстроить готовое окно winit (нужно только Mac)
#[cfg(port)] pub fn tune(_: &winit::window::Window) {}
// выход. Проверочную версию с OpenGL обрываем сразу: драйвер AMD на обычном выходе крутится вечно
#[cfg(not(port))] pub fn bye() -> ! { std::process::exit(0) }
#[cfg(port)] pub fn bye() -> ! { use std::io::Write; let _ = std::io::stdout().flush(); unsafe { let _ = windows::Win32::System::Threading::TerminateProcess(windows::Win32::System::Threading::GetCurrentProcess(), 0); } std::process::exit(0) }
// ---------- токены: шифрует сама Windows, прочитать может только этот пользователь на этом компе ----------
pub fn seal(b: &[u8], open: bool) -> Option<Vec<u8>> { unsafe { let i = CRYPT_INTEGER_BLOB { cbData: b.len() as u32, pbData: b.as_ptr() as _ }; let mut o = CRYPT_INTEGER_BLOB::default(); if open { CryptUnprotectData(&i, None, None, None, None, 1, &mut o).ok()? } else { CryptProtectData(&i, None, None, None, None, 1, &mut o).ok()? } let v = std::slice::from_raw_parts(o.pbData, o.cbData as usize).to_vec(); LocalFree(Some(HLOCAL(o.pbData as _))); Some(v) } }
pub fn random(b: &mut [u8]) { unsafe { let _ = BCryptGenRandom(None, b, BCRYPT_USE_SYSTEM_PREFERRED_RNG); } }
// ---------- только для проверки версии с Mac: libcurl из Git ----------
#[cfg(port)] pub fn library(_: &str) -> Option<impl Fn(&str) -> *mut std::ffi::c_void> { use windows::Win32::System::LibraryLoader::*; let h = unsafe { LoadLibraryExW(w!("C:\\Program Files\\Git\\mingw64\\bin\\libcurl-4.dll"), None, LOAD_WITH_ALTERED_SEARCH_PATH).ok()? }; Some(move |n: &str| unsafe { GetProcAddress(h, PCSTR(format!("{n}\0").as_ptr())).map_or(std::ptr::null_mut(), |p| p as *mut std::ffi::c_void) }) }
#[cfg(port)] pub fn proxy() -> Option<String> { None } #[cfg(port)] pub fn certs() -> Option<String> { Some("C:/Program Files/Git/mingw64/etc/ssl/certs/ca-bundle.crt".into()) }
// в корзину, а не насовсем
pub fn trash(p: &std::path::Path) -> std::result::Result<(), String> { let mut w: Vec<u16> = p.to_string_lossy().encode_utf16().collect(); w.extend([0, 0]); let mut o = SHFILEOPSTRUCTW { wFunc: FO_DELETE, pFrom: PCWSTR(w.as_ptr()), fFlags: (FOF_ALLOWUNDO | FOF_NOCONFIRMATION | FOF_SILENT | FOF_NOERRORUI).0 as u16, ..Default::default() }; let r = unsafe { SHFileOperationW(&mut o) }; if r == 0 && !o.fAnyOperationsAborted.as_bool() { Ok(()) } else { Err("Не вышло убрать: файл занят".into()) } }
// ---------- файлы, программы, сеть ----------
pub fn free(p: &std::path::Path) -> Option<u64> { let mut d = p; while !d.is_dir() { d = d.parent()?; } let mut n = 0u64; unsafe { windows::Win32::Storage::FileSystem::GetDiskFreeSpaceExW(&HSTRING::from(d.as_os_str()), Some(&mut n), None, None) }.ok()?; Some(n) }
pub fn srv(h: &str) -> Option<(String, u16)> { use windows::Win32::NetworkManagement::Dns::{self, *}; unsafe { let mut p: *mut DNS_RECORDA = std::ptr::null_mut(); let r = Dns::DnsQuery_W(PCWSTR(wide(&format!("_minecraft._tcp.{h}")).as_ptr()), DNS_TYPE_SRV, DNS_QUERY_STANDARD, None, &mut p, None); if r.0 != 0 || p.is_null() { return None; } let mut q = p as *const DNS_RECORDW; let mut o = None; while !q.is_null() { if (*q).wType == DNS_TYPE_SRV.0 { let s = &(*q).Data.SRV; o = Some((PCWSTR(s.pNameTarget.0).to_string().ok()?, s.wPort)); break; } q = (*q).pNext; } DnsFree(Some(p as _), DnsFreeRecordList); o } }
pub fn roam() -> PathBuf { PathBuf::from(std::env::var("APPDATA").unwrap_or_default()) }
// чужую программу запускаем без чёрного окна
pub fn quiet(c: &mut std::process::Command) -> &mut std::process::Command { use std::os::windows::process::CommandExt; c.creation_flags(0x08000000) }
pub fn stop(pid: u32, force: bool) { let mut c = std::process::Command::new("taskkill"); c.args(["/PID", &pid.to_string()]); if force { c.arg("/F"); } let _ = quiet(&mut c).spawn(); }
// подождать, пока другой процесс закроется
pub fn wait(pid: u32) { use windows::Win32::System::Threading::*; unsafe { if let Ok(h) = OpenProcess(PROCESS_SYNCHRONIZE, false, pid) { WaitForSingleObject(h, 8000); let _ = CloseHandle(h); } } }
