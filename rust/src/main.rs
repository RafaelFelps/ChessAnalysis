#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

#[cfg(windows)]
mod splash;

use analise_de_partidas::{store::data_dir, ui};
use std::fs;

fn main() {
    // Uma janela só: a trava vale enquanto o app estiver aberto, e o sistema a solta mesmo se ele cair
    let _ = fs::create_dir_all(data_dir());
    let lock = fs::File::create(data_dir().join("app.lock"));
    if let Ok(lock) = &lock
        && matches!(lock.try_lock(), Err(fs::TryLockError::WouldBlock))
    {
        #[cfg(windows)]
        windows::show_open_window();
        #[cfg(not(windows))]
        eprintln!("O app já está aberto.");
        return;
    }
    #[cfg(windows)]
    if !windows::has_webview() {
        return;
    }
    #[cfg(windows)]
    splash::show();
    ui::launch();
}

#[cfg(windows)]
mod windows {
    use analise_de_partidas::ui::{TITLE, webview_version};
    use std::ptr::null;
    use windows_sys::{
        Win32::UI::{
            Shell::ShellExecuteW,
            WindowsAndMessaging::{
                FindWindowW, IDYES, MB_ICONINFORMATION, MB_YESNO, MessageBoxW, SW_RESTORE, SW_SHOWNORMAL, SetForegroundWindow, ShowWindow,
            },
        },
        w,
    };

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain([0]).collect()
    }

    /// Traz para a frente a janela que já está aberta. A classe evita pegar a versão atual do app, que tem o mesmo título.
    pub fn show_open_window() {
        // SAFETY: os textos terminam em zero e vivem durante a chamada; a janela é conferida antes do uso
        unsafe {
            let window = FindWindowW(w!("Window Class"), wide(TITLE).as_ptr());
            if !window.is_null() {
                ShowWindow(window, SW_RESTORE);
                SetForegroundWindow(window);
            }
        }
    }

    /// Sem o WebView2 a janela não abre: explica e oferece a página de download da Microsoft
    pub fn has_webview() -> bool {
        if webview_version().is_ok() {
            return true;
        }
        let text = wide(
            "O app precisa do Microsoft Edge WebView2, que não está instalado neste computador.\n\nAbrir a página da Microsoft para instalar?",
        );
        // SAFETY: os textos terminam em zero e vivem durante as chamadas
        unsafe {
            if MessageBoxW(std::ptr::null_mut(), text.as_ptr(), wide(TITLE).as_ptr(), MB_YESNO | MB_ICONINFORMATION) == IDYES {
                let url = w!("https://developer.microsoft.com/microsoft-edge/webview2/consumer/");
                ShellExecuteW(std::ptr::null_mut(), w!("open"), url, null(), null(), SW_SHOWNORMAL);
            }
        }
        false
    }
}
