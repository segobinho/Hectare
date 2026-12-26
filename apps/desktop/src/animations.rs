//! A opção de animações do sistema.

/// Indica se o sistema permite animações. O GPUI não consulta isso sozinho.
#[cfg(windows)]
pub fn are_on_in_system() -> bool {
    use windows::UI::ViewManagement::UISettings;
    // Sem resposta, vale o padrão do Windows.
    UISettings::new()
        .and_then(|settings| settings.AnimationsEnabled())
        .unwrap_or(true)
}

/// Fora do Windows, a escolha fica só nas configurações do programa.
#[cfg(not(windows))]
pub const fn are_on_in_system() -> bool {
    true
}
