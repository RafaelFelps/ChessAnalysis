//! Aviso de abertura no Windows, o mesmo da versão atual: aparece antes da janela, que espera o WebView2 iniciar.
use analise_de_partidas::ui::TITLE;
use std::{
    ptr::null,
    thread,
    time::{Duration, Instant},
};
use windows_sys::{
    Win32::{
        Foundation::HWND,
        System::{LibraryLoader::GetModuleHandleW, SystemServices::SS_BITMAP},
        UI::{
            Controls::{ACM_OPENW, ACS_AUTOPLAY, ACS_TIMER, ICC_ANIMATE_CLASS, INITCOMMONCONTROLSEX, InitCommonControlsEx},
            HiDpi::{
                DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2, DPI_AWARENESS_CONTEXT_UNAWARE, SetProcessDpiAwarenessContext,
                SetThreadDpiAwarenessContext,
            },
            WindowsAndMessaging::{
                CreateWindowExW, DestroyWindow, DispatchMessageW, FindWindowW, GetSystemMetrics, IMAGE_BITMAP, IsWindowVisible, LoadImageW,
                MSG, PM_REMOVE, PeekMessageW, SM_CXSCREEN, SM_CYSCREEN, STM_SETIMAGE, SW_SHOWNOACTIVATE, SendMessageW, ShowWindow,
                WS_CHILD, WS_EX_NOACTIVATE, WS_EX_TOOLWINDOW, WS_EX_TOPMOST, WS_POPUP, WS_VISIBLE,
            },
        },
    },
    w,
};

const SIZE: (i32, i32) = (500, 200);
/// Se a janela não abrir, o aviso não fica para sempre
const LIMIT: Duration = Duration::from_secs(60);

/// Mostra o aviso até a janela do app aparecer
pub fn show() {
    // SAFETY: sem ponteiros. Vem antes da primeira janela, senão o app inteiro ficaria borrado em telas com escala.
    unsafe { SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2) };
    thread::spawn(|| {
        let started = Instant::now();
        // SAFETY: a janela é criada, usada e destruída nesta mesma thread
        unsafe {
            let window = open();
            if window.is_null() {
                return;
            }
            while !app_visible() && started.elapsed() < LIMIT {
                let mut msg = MSG::default();
                while PeekMessageW(&raw mut msg, std::ptr::null_mut(), 0, 0, PM_REMOVE) != 0 {
                    DispatchMessageW(&raw const msg);
                }
                thread::sleep(Duration::from_millis(15));
            }
            DestroyWindow(window);
        }
    });
}

fn app_visible() -> bool {
    let title: Vec<u16> = TITLE.encode_utf16().chain([0]).collect();
    // SAFETY: os textos terminam em zero e vivem durante a chamada
    unsafe {
        let window = FindWindowW(w!("Window Class"), title.as_ptr());
        !window.is_null() && IsWindowVisible(window) != 0
    }
}

/// Imagem parada (recurso 1) com o carregamento animado (recurso 2) no canto; os dois vêm do build.rs
unsafe fn open() -> HWND {
    // SAFETY: recursos do próprio executável; se faltarem, as chamadas só devolvem nulo
    unsafe {
        // nesta thread, o Windows amplia o aviso conforme a escala da tela
        SetThreadDpiAwarenessContext(DPI_AWARENESS_CONTEXT_UNAWARE);
        let module = GetModuleHandleW(null());
        let image = LoadImageW(module, 1 as _, IMAGE_BITMAP, 0, 0, 0);
        if image.is_null() {
            return image;
        }
        InitCommonControlsEx(&INITCOMMONCONTROLSEX { dwSize: size_of::<INITCOMMONCONTROLSEX>() as u32, dwICC: ICC_ANIMATE_CLASS });
        let (x, y) = ((GetSystemMetrics(SM_CXSCREEN) - SIZE.0) / 2, (GetSystemMetrics(SM_CYSCREEN) - SIZE.1) / 2);
        let create = |ex, class, name, style, (x, y, w, h), parent| {
            CreateWindowExW(ex, class, name, style, x, y, w, h, parent, std::ptr::null_mut(), module, null())
        };
        // sem ativar: o foco fica livre para a janela do app
        let ex = WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE;
        let window =
            create(ex, w!("STATIC"), w!("Abrindo Análise de Partidas"), WS_POPUP | SS_BITMAP, (x, y, SIZE.0, SIZE.1), std::ptr::null_mut());
        SendMessageW(window, STM_SETIMAGE, IMAGE_BITMAP as usize, image as isize);
        let style = WS_CHILD | WS_VISIBLE | ACS_AUTOPLAY | ACS_TIMER;
        let loading = create(0, w!("SysAnimate32"), null(), style, (452, 152, 24, 24), window);
        SendMessageW(loading, ACM_OPENW, module as usize, 2);
        ShowWindow(window, SW_SHOWNOACTIVATE);
        window
    }
}
