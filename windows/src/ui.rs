// Copyright © 2026 9hao.maker. See LICENSE.txt.
#![allow(unsafe_op_in_unsafe_fn)]
use crate::{
    log,
    network::{self, NetworkAddress, SavedChoice},
    server::{APK, Hub, PORT},
    wide,
};
use qrcode::{Color, EcLevel, QrCode};
use std::{
    cell::{Cell, OnceCell, RefCell},
    fs,
    net::Ipv4Addr,
    path::{Path, PathBuf},
    ptr::{null, null_mut},
    sync::{Arc, atomic::Ordering},
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::{DataExchange::*, LibraryLoader::*, Memory::*},
    UI::{Controls::*, HiDpi::*, Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
};

const TRAY: u32 = WM_APP + 1;
const HOME: usize = 1;
const PAIR: usize = 2;
const DOWNLOAD: usize = 3;
const COPY: usize = 4;
const NEXT: usize = 5;
const ABOUT: usize = 6;
const EXIT: usize = 7;
const LOG: usize = 8;
const NETWORK_BASE: usize = 100;
const WIDTH: i32 = 316;
const STYLE: u32 = WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_CLIPCHILDREN;
const INK: u32 = 0x31271a;
const MUTED: u32 = 0x816e60;
const TEAL: u32 = 0xcc6600;
const WHITE: u32 = 0xffffff;
const PALE: u32 = 0xfef0e8;
const CARD_EDGE: u32 = 0xeae4e2;
const FIELD: u32 = 0xf9f6f4;
struct Panel {
    hub: Arc<Hub>,
    page: Cell<usize>,
    dpi: Cell<u32>,
    ips: RefCell<Vec<Ipv4Addr>>,
    networks: RefCell<Vec<NetworkAddress>>,
    selected: RefCell<Option<NetworkAddress>>,
    saved: RefCell<Option<SavedChoice>>,
    saved_path: PathBuf,
    log_file: PathBuf,
    log_dir: PathBuf,
    count: Cell<usize>,
    copied: Cell<bool>,
    taskbar: u32,
}
thread_local! {static PANEL:OnceCell<Panel>=const{OnceCell::new()};}

unsafe fn copy_text(hwnd: HWND, value: &str) -> bool {
    let data = wide(value);
    if OpenClipboard(hwnd) == 0 {
        return false;
    }
    let block = GlobalAlloc(GMEM_MOVEABLE, data.len() * 2);
    let mut success = false;
    if !block.is_null() {
        let buf = GlobalLock(block) as *mut u16;
        if !buf.is_null() {
            std::ptr::copy_nonoverlapping(data.as_ptr(), buf, data.len());
            GlobalUnlock(block);
            success = EmptyClipboard() != 0 && !SetClipboardData(13, block).is_null();
        }
        if !success {
            GlobalFree(block);
        }
    }
    CloseClipboard();
    success
}
unsafe fn fill(dc: HDC, area: RECT, color: u32) {
    let brush = CreateSolidBrush(color);
    FillRect(dc, &area, brush);
    DeleteObject(brush);
}
impl Panel {
    fn px(&self, logical: i32) -> i32 {
        (logical * self.dpi.get() as i32 + 48) / 96
    }
    fn rect(&self, left: i32, top: i32, width: i32, height: i32) -> RECT {
        RECT {
            left: self.px(left),
            top: self.px(top),
            right: self.px(left + width),
            bottom: self.px(top + height),
        }
    }
    fn status(&self) -> String {
        match (self.selected.borrow().is_some(), self.count.get()) {
            (false, _) => "未就绪".into(),
            (true, 0) => "等待连接".into(),
            (true, num) => format!("已连接 {num} 台"),
        }
    }
    unsafe fn notify(&self, hwnd: HWND, action: u32) -> bool {
        let mut data = NOTIFYICONDATAW {
            cbSize: size_of::<NOTIFYICONDATAW>() as _,
            hWnd: hwnd,
            uID: 1,
            uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
            uCallbackMessage: TRAY,
            hIcon: LoadIconW(GetModuleHandleW(null()), 1 as _),
            ..Default::default()
        };
        let tip = wide(&format!("novmic Lite · {}", self.status()));
        let count = tip.len().min(data.szTip.len().saturating_sub(1));
        data.szTip[..count].copy_from_slice(&tip[..count]);
        Shell_NotifyIconW(action, &data) != 0
    }
    unsafe fn fill_network_menu(&self, menu: HMENU) {
        let networks = self.networks.borrow();
        let selected = self.selected.borrow();
        for (index, network) in networks.iter().enumerate() {
            let short_name: String = if network.name.chars().count() > 22 {
                network
                    .name
                    .chars()
                    .take(21)
                    .chain(std::iter::once('…'))
                    .collect()
            } else {
                network.name.clone()
            };
            let short_name = short_name.replace('&', "&&");
            let suffix = if network.is_virtual {
                "（虚拟）"
            } else {
                ""
            };
            let label = format!("{short_name}{suffix} · {}", network.ip);
            let checked = selected
                .as_ref()
                .is_some_and(|current| current.name == network.name && current.ip == network.ip);
            let flags = MF_STRING | if checked { MF_CHECKED } else { 0 };
            AppendMenuW(menu, flags, NETWORK_BASE + index, wide(&label).as_ptr());
        }
    }
    unsafe fn choose_network(&self, hwnd: HWND) {
        let button = GetDlgItem(hwnd, NEXT as _);
        let mut bounds = RECT::default();
        GetWindowRect(button, &mut bounds);
        let menu = CreatePopupMenu();
        self.fill_network_menu(menu);
        SetForegroundWindow(hwnd);
        let chosen = TrackPopupMenu(
            menu,
            TPM_LEFTALIGN | TPM_TOPALIGN | TPM_RETURNCMD | TPM_NONOTIFY,
            bounds.left,
            bounds.bottom,
            0,
            hwnd,
            null(),
        );
        DestroyMenu(menu);
        PostMessageW(hwnd, WM_NULL, 0, 0);
        if chosen >= NETWORK_BASE as i32 {
            self.select_network(hwnd, chosen as usize - NETWORK_BASE);
        }
    }
    unsafe fn select_network(&self, hwnd: HWND, index: usize) {
        let Some(network) = self.networks.borrow().get(index).cloned() else {
            return;
        };
        let saved = SavedChoice {
            name: network.name.clone(),
            ip: Some(network.ip),
        };
        self.selected.replace(Some(network));
        self.saved.replace(Some(saved.clone()));
        let _ = fs::write(&self.saved_path, saved.encode());
        self.copied.set(false);
        self.notify(hwnd, NIM_MODIFY);
        InvalidateRect(hwnd, null(), 0);
        InvalidateRect(GetDlgItem(hwnd, COPY as _), null(), 0);
    }
    unsafe fn open_logs(&self, hwnd: HWND) {
        let open_dir = !self.log_file.exists();
        if open_dir {
            let _ = fs::create_dir_all(&self.log_dir);
        }
        let path = if open_dir {
            self.log_dir.to_string_lossy()
        } else {
            self.log_file.to_string_lossy()
        };
        let result = ShellExecuteW(
            hwnd,
            wide("open").as_ptr(),
            wide(&path).as_ptr(),
            null(),
            null(),
            SW_SHOWNORMAL,
        );
        if result as isize <= 32 {
            log::warn("ui", &format!("open log path failed code={}", result as isize));
            MessageBoxW(
                hwnd,
                wide("无法打开日志文件，请稍后重试。").as_ptr(),
                wide("运行日志").as_ptr(),
                MB_OK | MB_ICONWARNING,
            );
        }
    }
    unsafe fn refresh(&self, hwnd: HWND) {
        let networks = self.hub.networks.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let now = self.hub.ips.lock().unwrap_or_else(|e| e.into_inner()).clone();
        let count = self.hub.online.load(Ordering::Relaxed);
        if *self.networks.borrow() == networks
            && *self.ips.borrow() == now
            && count == self.count.get()
        {
            return;
        }
        let current = self.selected.borrow().clone();
        let saved = self.saved.borrow().clone();
        let selected = network::choose(&networks, current.as_ref(), saved.as_ref()).cloned();
        let selection_changed = *self.selected.borrow() != selected;
        self.count.set(count);
        self.selected.replace(selected);
        if selection_changed {
            self.copied.set(false);
        }
        if now.is_empty() {
            self.page.set(HOME);
        }
        self.networks.replace(networks);
        self.ips.replace(now);
        self.notify(hwnd, NIM_MODIFY);
        self.layout(hwnd, None);
    }
    unsafe fn layout(&self, hwnd: HWND, proposed: Option<RECT>) {
        let home = self.page.get() == HOME;
        let mut bounds = self.rect(0, 0, WIDTH, if home { 144 } else { 360 });
        AdjustWindowRectExForDpi(&mut bounds, STYLE, 0, 0, self.dpi.get());
        let width = bounds.right - bounds.left;
        let height = bounds.bottom - bounds.top;
        let mut pos = proposed.unwrap_or_default();
        if proposed.is_none() {
            GetWindowRect(hwnd, &mut pos);
        }
        let mut monitor = MONITORINFO {
            cbSize: size_of::<MONITORINFO>() as _,
            ..Default::default()
        };
        GetMonitorInfoW(
            MonitorFromRect(&pos, MONITOR_DEFAULTTONEAREST),
            &mut monitor,
        );
        let work = monitor.rcWork;
        let left = pos.left.min(work.right - width).max(work.left);
        let top = pos.top.min(work.bottom - height).max(work.top);
        if IsIconic(hwnd) == 0 {
            SetWindowPos(
                hwnd,
                null_mut(),
                left,
                top,
                width,
                height,
                SWP_NOZORDER | SWP_NOACTIVATE,
            );
        }
        for (id, left, top, width, height) in [
            (DOWNLOAD, 30, 96, 124, 28),
            (PAIR, 162, 96, 124, 28),
            (COPY, 240, 66, 48, 22),
            (NEXT, 166, 66, 70, 22),
            (HOME, 12, 9, 56, 28),
        ] {
            let button = GetDlgItem(hwnd, id as _);
            let visible = if id == HOME {
                !home
            } else {
                home && (id != NEXT || self.networks.borrow().len() > 1)
            };
            if visible {
                MoveWindow(
                    button,
                    self.px(left),
                    self.px(top),
                    self.px(width),
                    self.px(height),
                    1,
                );
                EnableWindow(
                    button,
                    (id == HOME || self.selected.borrow().is_some()) as _,
                );
            }
            ShowWindow(button, if visible { SW_SHOWNA } else { SW_HIDE });
        }
        InvalidateRect(hwnd, null(), 0);
    }
    // Align the GDI text options at each call site.
    #[expect(clippy::too_many_arguments)]
    unsafe fn text(
        &self,
        dc: HDC,
        mut area: RECT,
        label: &str,
        size: i32,
        bold: bool,
        color: u32,
        align: u32,
    ) {
        let font = CreateFontW(
            -self.px(size),
            0,
            0,
            0,
            if bold { 600 } else { 400 },
            0,
            0,
            0,
            DEFAULT_CHARSET as _,
            0,
            0,
            CLEARTYPE_QUALITY as _,
            0,
            wide("Microsoft YaHei UI").as_ptr(),
        );
        let old = SelectObject(dc, font);
        SetBkMode(dc, TRANSPARENT as _);
        SetTextColor(dc, color);
        DrawTextW(
            dc,
            wide(label).as_ptr(),
            -1,
            &mut area,
            DT_NOPREFIX | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | align,
        );
        SelectObject(dc, old);
        DeleteObject(font);
    }
    unsafe fn button(&self, draw: &DRAWITEMSTRUCT) {
        let id = draw.CtlID as usize;
        let label = match id {
            PAIR => "配对手机",
            DOWNLOAD => "下载手机端",
            NEXT => "选择网卡",
            COPY if self.copied.get() => "已复制",
            COPY => "复制",
            _ => "‹ 返回",
        };
        let dc = draw.hDC;
        let area = draw.rcItem;
        let active = draw.itemState & ODS_DISABLED == 0;
        let color = if !active {
            PALE
        } else if draw.itemState & ODS_SELECTED != 0 {
            0x995000
        } else if id == PAIR {
            TEAL
        } else {
            PALE
        };
        let fg = if !active {
            MUTED
        } else if color == TEAL || color == 0x995000 {
            WHITE
        } else {
            TEAL
        };
        fill(dc, area, WHITE);
        let brush = CreateSolidBrush(color);
        let old = SelectObject(dc, brush);
        let pen = SelectObject(dc, GetStockObject(NULL_PEN));
        RoundRect(dc, 0, 0, area.right, area.bottom, self.px(12), self.px(12));
        SelectObject(dc, pen);
        SelectObject(dc, old);
        DeleteObject(brush);
        self.text(
            dc,
            area,
            label,
            if id == COPY || id == NEXT { 12 } else { 13 },
            true,
            fg,
            DT_CENTER,
        );
        if draw.itemState & ODS_FOCUS != 0 {
            DrawFocusRect(dc, &area);
        }
    }
    unsafe fn paint(&self, hwnd: HWND) {
        let mut paint = PAINTSTRUCT::default();
        let dc = BeginPaint(hwnd, &mut paint);
        fill(dc, paint.rcPaint, WHITE);
        let page = self.page.get();
        if page == HOME {
            let ready = self.count.get() > 0;
            let selected = self.selected.borrow().clone();
            fill(dc, self.rect(12, 12, 292, 122), CARD_EDGE);
            fill(dc, self.rect(13, 13, 290, 120), WHITE);
            fill(dc, self.rect(28, 24, 34, 34), PALE);
            let brush = CreateSolidBrush(TEAL);
            let old = SelectObject(dc, brush);
            let pen = SelectObject(dc, GetStockObject(NULL_PEN));
            RoundRect(
                dc,
                self.px(33),
                self.px(31),
                self.px(57),
                self.px(50),
                self.px(3),
                self.px(3),
            );
            SelectObject(dc, pen);
            SelectObject(dc, old);
            DeleteObject(brush);
            fill(dc, self.rect(38, 46, 14, 2), WHITE);
            self.text(
                dc,
                self.rect(72, 20, 144, 22),
                &self.hub.name,
                14,
                true,
                INK,
                DT_LEFT,
            );
            self.text(
                dc,
                self.rect(72, 41, 144, 18),
                &selected
                    .as_ref()
                    .map(|network| format!("{} · 局域网直连", network.name))
                    .unwrap_or_else(|| "本机 · 局域网直连".into()),
                11,
                false,
                MUTED,
                DT_LEFT,
            );
            fill(dc, self.rect(222, 24, 72, 24), PALE);
            self.text(
                dc,
                self.rect(222, 24, 72, 24),
                &self.status(),
                11,
                true,
                if ready { TEAL } else { MUTED },
                DT_CENTER,
            );
            fill(dc, self.rect(28, 64, 260, 26), FIELD);
            let address = selected
                .as_ref()
                .map(|network| format!("{}:{PORT}", network.ip))
                .unwrap_or_else(|| "请检查局域网或端口".into());
            self.text(
                dc,
                self.rect(38, 64, 124, 26),
                &address,
                12,
                false,
                INK,
                DT_LEFT,
            );
        } else if let Some(network) = self.selected.borrow().clone() {
            let ip = network.ip;
            let pairing = page == PAIR;
            let title = if pairing {
                "配对手机"
            } else {
                "下载手机端"
            };
            self.text(
                dc,
                self.rect(68, 9, 180, 28),
                title,
                15,
                true,
                INK,
                DT_CENTER,
            );
            let content = if pairing {
                self.hub.pairing_payload(ip)
            } else {
                format!("http://{ip}:{PORT}/{APK}")
            };
            if let Ok(code) = QrCode::with_error_correction_level(content.as_bytes(), EcLevel::L) {
                let cells = code.width() as i32;
                let max_side = self.px(260);
                let step = (max_side / cells).max(1);
                let left = (self.px(WIDTH) - step * cells) / 2;
                let top = self.px(38) + (max_side - step * cells) / 2;
                let brush = CreateSolidBrush(INK);
                for row in 0..cells {
                    for col in 0..cells {
                        if code[(col as usize, row as usize)] == Color::Dark {
                            let x_pos = left + col * step;
                            let y_pos = top + row * step;
                            FillRect(
                                dc,
                                &RECT {
                                    left: x_pos,
                                    top: y_pos,
                                    right: x_pos + step,
                                    bottom: y_pos + step,
                                },
                                brush,
                            );
                        }
                    }
                }
                DeleteObject(brush);
            }
            let pin = &self.hub.pin;
            let info = if pairing {
                format!("配对码   {}  {}  {}", pin.get(..4).unwrap_or(""), pin.get(4..8).unwrap_or(""), pin.get(8..).unwrap_or(""))
            } else {
                "请用手机相机扫码下载".into()
            };
            self.text(
                dc,
                self.rect(8, 318, 300, 22),
                &info,
                14,
                true,
                TEAL,
                DT_CENTER,
            );
            self.text(
                dc,
                self.rect(8, 340, 300, 20),
                &format!("{ip}:{PORT}"),
                12,
                false,
                MUTED,
                DT_CENTER,
            );
        }
        EndPaint(hwnd, &paint);
    }
    unsafe fn menu(&self, hwnd: HWND) {
        let mut cursor = POINT::default();
        GetCursorPos(&mut cursor);
        let menu = CreatePopupMenu();
        for (id, title) in [
            (HOME, "打开主窗口"),
            (PAIR, "配对手机"),
            (DOWNLOAD, "下载手机端"),
            (COPY, "复制地址"),
        ] {
            let flags = if id == 0 {
                MF_SEPARATOR
            } else if matches!(id, PAIR | DOWNLOAD | COPY) && self.selected.borrow().is_none() {
                MF_GRAYED
            } else {
                MF_STRING
            };
            AppendMenuW(menu, flags, id, wide(title).as_ptr());
        }
        if !self.networks.borrow().is_empty() {
            let networks = CreatePopupMenu();
            self.fill_network_menu(networks);
            AppendMenuW(menu, MF_POPUP, networks as usize, wide("选择网卡").as_ptr());
        }
        for (id, title) in [(0, ""), (LOG, "运行日志"), (ABOUT, "关于"), (EXIT, "退出")] {
            let flags = if id == 0 { MF_SEPARATOR } else { MF_STRING };
            AppendMenuW(menu, flags, id, wide(title).as_ptr());
        }
        SetForegroundWindow(hwnd);
        let chosen = TrackPopupMenu(
            menu,
            TPM_RIGHTBUTTON | TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTALIGN | TPM_BOTTOMALIGN,
            cursor.x,
            cursor.y,
            0,
            hwnd,
            null(),
        );
        DestroyMenu(menu);
        PostMessageW(hwnd, WM_NULL, 0, 0);
        if chosen > 0 {
            self.command(hwnd, chosen as usize);
        }
    }
    unsafe fn command(&self, hwnd: HWND, id: usize) {
        match id {
            HOME | PAIR | DOWNLOAD => {
                self.page.set(if self.selected.borrow().is_none() {
                    HOME
                } else {
                    id
                });
                if IsIconic(hwnd) != 0 {
                    ShowWindow(hwnd, SW_RESTORE);
                }
                self.layout(hwnd, None);
                ShowWindow(hwnd, SW_SHOW);
                SetForegroundWindow(hwnd);
            }
            NEXT => self.choose_network(hwnd),
            COPY => {
                if let Some(network) = self.selected.borrow().as_ref() {
                    self.copied
                        .set(copy_text(hwnd, &format!("{}:{PORT}", network.ip)));
                    InvalidateRect(GetDlgItem(hwnd, COPY as _), null(), 0);
                    SetTimer(hwnd, 2, 1500, None);
                }
            }
            ABOUT => {
                let about = format!(
                    "novmic Lite  {}  ·  Windows x64\n© 2026 9hao.maker  (@starxxy)\n\n个人非商业使用免费。商用须事先取得书面授权。\n分享或修改须保留署名、来源和许可，并注明修改。\n\n仅限可信局域网，文字以明文传输。\n详见 LICENSE.txt 与 THIRD-PARTY.txt。\n\n运行日志：{}",
                    env!("CARGO_PKG_VERSION"),
                    self.log_file.display()
                );
                MessageBoxW(hwnd, wide(&about).as_ptr(), wide("关于 novmic Lite").as_ptr(), MB_OK|MB_ICONINFORMATION);
            }
            LOG => self.open_logs(hwnd),
            EXIT => {
                DestroyWindow(hwnd);
            }
            chosen if chosen >= NETWORK_BASE => {
                self.select_network(hwnd, chosen - NETWORK_BASE);
            }
            _ => {}
        }
    }
    unsafe fn event(&self, hwnd: HWND, msg: u32, word: WPARAM, param: LPARAM) -> LRESULT {
        match msg {
            WM_CREATE => {
                self.dpi.set(GetDpiForWindow(hwnd));
                for (id, title) in [
                    (PAIR, "配对手机"),
                    (DOWNLOAD, "下载手机端"),
                    (COPY, "复制"),
                    (NEXT, "选择网卡"),
                    (HOME, "返回"),
                ] {
                    CreateWindowExW(
                        0,
                        wide("BUTTON").as_ptr(),
                        wide(title).as_ptr(),
                        WS_CHILD | WS_TABSTOP | BS_OWNERDRAW as u32,
                        0,
                        0,
                        0,
                        0,
                        hwnd,
                        id as HMENU,
                        GetModuleHandleW(null()),
                        null(),
                    );
                }
                self.layout(hwnd, None);
                self.notify(hwnd, NIM_ADD);
                SetTimer(hwnd, 1, 1000, None);
            }
            WM_TIMER if word == 2 => {
                KillTimer(hwnd, 2);
                self.copied.set(false);
                InvalidateRect(GetDlgItem(hwnd, COPY as _), null(), 0);
            }
            WM_TIMER => self.refresh(hwnd),
            WM_COMMAND => self.command(hwnd, word & 0xffff),
            WM_PAINT => self.paint(hwnd),
            WM_DRAWITEM => {
                self.button(&*(param as *const DRAWITEMSTRUCT));
                return 1;
            }
            WM_DPICHANGED => {
                self.dpi.set(word as u32 & 0xffff);
                self.layout(hwnd, Some(*(param as *const RECT)));
            }
            WM_CONTEXTMENU => self.menu(hwnd),
            TRAY => match param as u32 {
                WM_LBUTTONUP => self.command(hwnd, HOME),
                WM_RBUTTONUP => self.menu(hwnd),
                _ => {}
            },
            WM_CLOSE => {
                self.page.set(HOME);
                if self.notify(hwnd, NIM_MODIFY) {
                    ShowWindow(hwnd, SW_HIDE);
                } else {
                    DestroyWindow(hwnd);
                }
            }
            WM_DESTROY => {
                self.notify(hwnd, NIM_DELETE);
                PostQuitMessage(0);
            }
            other if other == self.taskbar => {
                self.notify(hwnd, NIM_ADD);
            }
            _ => return DefWindowProcW(hwnd, msg, word, param),
        }
        0
    }
}
unsafe extern "system" fn dispatch(hwnd: HWND, msg: u32, word: WPARAM, param: LPARAM) -> LRESULT {
    PANEL.with(|slot| slot.get().unwrap().event(hwnd, msg, word, param))
}
pub fn show(hub: Arc<Hub>, home: &Path) -> std::io::Result<()> {
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let name = wide("NovmicLiteWindow");
        let instance = GetModuleHandleW(null());
        let saved_path = home.join("network.json");
        let saved = fs::read_to_string(&saved_path)
            .ok()
            .and_then(|text| SavedChoice::parse(&text));
        PANEL.with(|slot| {
            slot.set(Panel {
                hub,
                page: Cell::new(HOME),
                dpi: Cell::new(96),
                ips: RefCell::default(),
                networks: RefCell::default(),
                selected: RefCell::new(None),
                saved: RefCell::new(saved),
                saved_path,
                log_file: crate::log::file(home),
                log_dir: crate::log::directory(home),
                count: Cell::new(0),
                copied: Cell::new(false),
                taskbar: RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()),
            })
            .ok()
        });
        let class = WNDCLASSW {
            hInstance: instance,
            lpszClassName: name.as_ptr(),
            lpfnWndProc: Some(dispatch),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            hIcon: LoadIconW(instance, 1 as _),
            ..Default::default()
        };
        if RegisterClassW(&class) == 0 {
            return Err(std::io::Error::last_os_error());
        }
        let hwnd = CreateWindowExW(
            0,
            name.as_ptr(),
            wide("novmic Lite").as_ptr(),
            STYLE,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            340,
            190,
            null_mut(),
            null_mut(),
            instance,
            null(),
        );
        if hwnd.is_null() {
            return Err(std::io::Error::last_os_error());
        }
        ShowWindow(hwnd, SW_SHOW);
        let mut msg = MSG::default();
        loop {
            let result = GetMessageW(&mut msg, null_mut(), 0, 0);
            if result < 0 {
                log::error("ui", "GetMessageW failed");
                return Err(std::io::Error::last_os_error());
            }
            if result == 0 {
                break;
            }
            if msg.message == WM_KEYDOWN && msg.wParam == VK_ESCAPE as usize {
                SendMessageW(hwnd, WM_COMMAND, HOME, 0);
                continue;
            }
            if IsDialogMessageW(hwnd, &msg) == 0 {
                TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
    }
    Ok(())
}
