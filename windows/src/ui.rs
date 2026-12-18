// Copyright © 2026 9hao.maker. See LICENSE.txt.
#![allow(unsafe_op_in_unsafe_fn)]
use crate::{
    server::{APK, Hub, PORT},
    wide,
};
use qrcode::{Color, QrCode};
use std::{
    cell::{Cell, OnceCell, RefCell},
    net::Ipv4Addr,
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
    selected: Cell<Option<Ipv4Addr>>,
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
        match (self.selected.get(), self.count.get()) {
            (None, _) => "未就绪".into(),
            (_, 0) => "等待连接".into(),
            (_, num) => format!("已连接 {num} 台"),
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
        data.szTip[..tip.len()].copy_from_slice(&tip);
        Shell_NotifyIconW(action, &data) != 0
    }
    unsafe fn refresh(&self, hwnd: HWND) {
        let now = self.hub.ips.lock().unwrap().clone();
        let count = self.hub.online.load(Ordering::Relaxed);
        if *self.ips.borrow() == now && count == self.count.get() {
            return;
        }
        self.count.set(count);
        if !self.selected.get().is_some_and(|ip| now.contains(&ip)) {
            self.selected.set(now.first().copied());
            self.copied.set(false);
        }
        if now.is_empty() {
            self.page.set(HOME);
        }
        self.ips.replace(now);
        self.notify(hwnd, NIM_MODIFY);
        self.layout(hwnd, None);
    }
    unsafe fn layout(&self, hwnd: HWND, proposed: Option<RECT>) {
        let home = self.page.get() == HOME;
        let mut bounds = self.rect(0, 0, WIDTH, if home { 144 } else { 322 });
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
            (COPY, 232, 66, 52, 22),
            (NEXT, 180, 66, 48, 22),
            (HOME, 12, 9, 56, 28),
        ] {
            let button = GetDlgItem(hwnd, id as _);
            let visible = if id == HOME {
                !home
            } else {
                home && (id != NEXT || self.ips.borrow().len() > 1)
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
                EnableWindow(button, (id == HOME || self.selected.get().is_some()) as _);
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
            NEXT => "切换",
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
                self.rect(72, 41, 110, 18),
                "本机 · 局域网直连",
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
            let address = self
                .selected
                .get()
                .map(|ip| format!("{ip}:{PORT}"))
                .unwrap_or_else(|| "请检查局域网或端口".into());
            self.text(
                dc,
                self.rect(38, 64, 138, 26),
                &address,
                12,
                false,
                INK,
                DT_LEFT,
            );
        } else if let Some(ip) = self.selected.get() {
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
                self.hub.payload(ip, &self.ips.borrow())
            } else {
                format!("http://{ip}:{PORT}/{APK}")
            };
            if let Ok(code) = QrCode::new(content.as_bytes()) {
                let cells = code.width() as i32;
                let step = self.px(222) / (cells + 8);
                let left = (self.px(WIDTH) - step * cells) / 2;
                let top = self.px(151) - step * cells / 2;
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
                format!("配对码   {}  {}  {}", &pin[..4], &pin[4..8], &pin[8..])
            } else {
                "请用手机相机扫码下载".into()
            };
            self.text(
                dc,
                self.rect(8, 256, 300, 22),
                &info,
                14,
                true,
                TEAL,
                DT_CENTER,
            );
            self.text(
                dc,
                self.rect(8, 278, 300, 20),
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
            (0, ""),
            (ABOUT, "关于"),
            (EXIT, "退出"),
        ] {
            let flags = if id == 0 {
                MF_SEPARATOR
            } else if matches!(id, PAIR | DOWNLOAD | COPY) && self.selected.get().is_none() {
                MF_GRAYED
            } else {
                MF_STRING
            };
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
                self.page.set(if self.selected.get().is_none() {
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
            NEXT => {
                let ips = self.ips.borrow();
                if let Some(index) = ips.iter().position(|ip| Some(*ip) == self.selected.get()) {
                    self.selected.set(Some(ips[(index + 1) % ips.len()]));
                    self.copied.set(false);
                    InvalidateRect(hwnd, null(), 0);
                    InvalidateRect(GetDlgItem(hwnd, COPY as _), null(), 0);
                }
            }
            COPY => {
                if let Some(ip) = self.selected.get() {
                    self.copied.set(copy_text(hwnd, &format!("{ip}:{PORT}")));
                    InvalidateRect(GetDlgItem(hwnd, COPY as _), null(), 0);
                    SetTimer(hwnd, 2, 1500, None);
                }
            }
            ABOUT => {
                MessageBoxW(hwnd,wide("novmic Lite  3.0.0  ·  Windows x64\n© 2026 9hao.maker  (@starxxy)\n\n个人非商业使用免费。商用须事先取得书面授权。\n分享或修改须保留署名、来源和许可，并注明修改。\n\n仅限可信局域网，文字以明文传输。\n详见 LICENSE.txt 与 THIRD-PARTY.txt。").as_ptr(),wide("关于 novmic Lite").as_ptr(),MB_OK|MB_ICONINFORMATION);
            }
            EXIT => {
                DestroyWindow(hwnd);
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
                    (NEXT, "切换"),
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
pub fn show(hub: Arc<Hub>) -> std::io::Result<()> {
    unsafe {
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        let name = wide("NovmicLiteWindow");
        let instance = GetModuleHandleW(null());
        PANEL.with(|slot| {
            slot.set(Panel {
                hub,
                page: Cell::new(HOME),
                dpi: Cell::new(96),
                ips: RefCell::default(),
                selected: Cell::new(None),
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
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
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
