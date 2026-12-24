use std::sync::atomic::{AtomicU8, Ordering};

use counterrush_core::PcCategory;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum UiLanguage {
    PtBr,
    EnUs,
    RuRu,
}

impl UiLanguage {
    pub fn from_code(code: &str) -> Self {
        match code.trim() {
            "en" | "en_US" | "en-US" | "en-EUA" => Self::EnUs,
            "ru" | "ru_RU" | "ru-RU" => Self::RuRu,
            _ => Self::PtBr,
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            Self::PtBr => "pt_BR",
            Self::EnUs => "en_US",
            Self::RuRu => "ru_RU",
        }
    }

    pub fn to_u8(self) -> u8 {
        match self {
            Self::PtBr => 0,
            Self::EnUs => 1,
            Self::RuRu => 2,
        }
    }

    pub fn from_u8(value: u8) -> Self {
        match value {
            1 => Self::EnUs,
            2 => Self::RuRu,
            _ => Self::PtBr,
        }
    }

    pub fn load_atomic(flag: &AtomicU8) -> Self {
        Self::from_u8(flag.load(Ordering::SeqCst))
    }

    pub fn store_atomic(self, flag: &AtomicU8) {
        flag.store(self.to_u8(), Ordering::SeqCst);
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AutoStepStatusKind {
    Applying,
    Already,
    Skipped,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RestoreStepStatusKind {
    Checking,
    Reverting,
    AlreadyDefault,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BindSaveModeKind {
    NewFile,
    EnterName,
    UpdateCurrent,
    CreateNew,
    InvalidName,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum BindUpdateVerb {
    NewFileSaved,
    BindReplaced,
    BindMerged,
    FileUpdated,
}

pub fn neutral_status_message(lang: UiLanguage) -> &'static str {
    match lang {
        UiLanguage::EnUs => "No active optimization profile. Create or detect a profile to begin.",
        UiLanguage::RuRu => {
            "Нет активного профиля оптимизации. Создайте или определите профиль для начала."
        }
        UiLanguage::PtBr => {
            "Nenhum perfil de otimização ativo. Crie ou detecte um perfil para começar."
        }
    }
}

pub fn ready_status_message(lang: UiLanguage) -> &'static str {
    match lang {
        UiLanguage::EnUs => {
            "Ready to launch CS2 with 0.5ms polling rate and optimized CPU affinity."
        }
        UiLanguage::RuRu => {
            "Готово к запуску CS2 с частотой опроса 0.5 мс и оптимизированной привязкой ЦП."
        }
        UiLanguage::PtBr => {
            "Pronto para iniciar o CS2 com taxa de polling de 0.5ms e afinidade de CPU otimizada."
        }
    }
}

pub fn profile_required_status_message(lang: UiLanguage) -> &'static str {
    match lang {
        UiLanguage::EnUs => "Create or select a profile to enable optimizations.",
        UiLanguage::RuRu => "Создайте или выберите профиль для включения оптимизаций.",
        UiLanguage::PtBr => "Crie ou selecione um perfil para ativar otimizações.",
    }
}

fn tweak_display_name(lang: UiLanguage, tweak_name: &str) -> &str {
    match (lang, tweak_name) {
        (UiLanguage::EnUs, "cpu_core_0") => "CPU Affinity (Core 0)",
        (UiLanguage::EnUs, "timer_resolution") => "Timer Resolution (0.5ms)",
        (UiLanguage::EnUs, "process_priority") => "Process Priority",
        (UiLanguage::EnUs, "empty_standby") => "RAM Cleanup (Standby)",
        (UiLanguage::EnUs, "gpu_acceleration") => "App GPU Acceleration",
        (UiLanguage::EnUs, "dpi_optimization") => "DPI & Window Optimization",
        (UiLanguage::EnUs, "memory_compression") => "Memory Compression",
        (UiLanguage::EnUs, "mmcss") => "MMCSS Scheduler",
        (UiLanguage::EnUs, "hpet") => "HPET Timer",
        (UiLanguage::EnUs, "game_bar") => "Xbox Game Bar & DVR",
        (UiLanguage::EnUs, "msi") => "MSI Interrupt Mode",
        (UiLanguage::EnUs, "power_saving") => "PCIe/USB Power Saving",
        (UiLanguage::EnUs, "render_queue") => "Render Queue",
        (UiLanguage::EnUs, "cpu_power") => "CPU Power (EPP 0% In-Game)",

        (UiLanguage::RuRu, "cpu_core_0") => "Привязка ЦП (Ядро 0)",
        (UiLanguage::RuRu, "timer_resolution") => "Разрешение таймера (0.5 мс)",
        (UiLanguage::RuRu, "process_priority") => "Приоритет процесса",
        (UiLanguage::RuRu, "empty_standby") => "Очистка ОЗУ (Standby)",
        (UiLanguage::RuRu, "gpu_acceleration") => "Аппаратное ускорение GPU",
        (UiLanguage::RuRu, "dpi_optimization") => "Оптимизация DPI и окна",
        (UiLanguage::RuRu, "memory_compression") => "Сжатие памяти",
        (UiLanguage::RuRu, "mmcss") => "Планировщик MMCSS",
        (UiLanguage::RuRu, "hpet") => "Таймер HPET",
        (UiLanguage::RuRu, "game_bar") => "Xbox Game Bar и DVR",
        (UiLanguage::RuRu, "msi") => "Режим прерываний MSI",
        (UiLanguage::RuRu, "power_saving") => "Энергосбережение PCIe/USB",
        (UiLanguage::RuRu, "render_queue") => "Очередь рендеринга",
        (UiLanguage::RuRu, "cpu_power") => "Питание ЦП (EPP 0% в игре)",

        (_, "cpu_core_0") => "Afinidade de CPU (Núcleo 0)",
        (_, "timer_resolution") => "Temporizador (0.5ms)",
        (_, "process_priority") => "Prioridade de Processo",
        (_, "empty_standby") => "Limpeza de RAM (Standby)",
        (_, "gpu_acceleration") => "Aceleração de GPU em Apps",
        (_, "dpi_optimization") => "Otimização de DPI e Janela",
        (_, "memory_compression") => "Compactação de Memória",
        (_, "mmcss") => "Agendador MMCSS",
        (_, "hpet") => "Temporizador HPET",
        (_, "game_bar") => "Xbox Game Bar e DVR",
        (_, "msi") => "Modo de Interrupção MSI",
        (_, "power_saving") => "Economia de Energia PCIe/USB",
        (_, "render_queue") => "Fila de Renderização",
        (_, "cpu_power") => "Energia da CPU (EPP 0% em Jogo)",
        (_, other) => other,
    }
}

pub fn tweak_toggled_message(lang: UiLanguage, tweak_name: &str, active: bool) -> String {
    let display_name = tweak_display_name(lang, tweak_name);
    match (lang, active) {
        (UiLanguage::EnUs, true) => format!("Module '{display_name}' enabled."),
        (UiLanguage::EnUs, false) => format!("Module '{display_name}' disabled."),
        (UiLanguage::RuRu, true) => format!("Модуль «{display_name}» включён."),
        (UiLanguage::RuRu, false) => format!("Модуль «{display_name}» отключён."),
        (UiLanguage::PtBr, true) => format!("Módulo '{display_name}' ativado."),
        (UiLanguage::PtBr, false) => format!("Módulo '{display_name}' desativado."),
    }
}

pub fn tweak_reverted_message(lang: UiLanguage, tweak_name: &str) -> String {
    let display_name = tweak_display_name(lang, tweak_name);
    match lang {
        UiLanguage::EnUs => format!("Module '{display_name}' disabled and reverted to Windows default."),
        UiLanguage::RuRu => format!("Модуль «{display_name}» отключён и возвращён к стандартным настройкам Windows."),
        UiLanguage::PtBr => format!("Módulo '{display_name}' desativado e restaurado ao padrão do Windows."),
    }
}

pub fn tweak_rollback_failed(
    lang: UiLanguage,
    tweak_name: &str,
    err: &dyn std::fmt::Display,
) -> String {
    let display_name = tweak_display_name(lang, tweak_name);
    match lang {
        UiLanguage::EnUs => format!("Could not revert '{display_name}': {err}"),
        UiLanguage::RuRu => format!("Не удалось откатить «{display_name}»: {err}"),
        UiLanguage::PtBr => format!("Não foi possível reverter '{display_name}': {err}"),
    }
}

pub fn restore_defaults_starting(lang: UiLanguage) -> &'static str {
    match lang {
        UiLanguage::EnUs => "Restoring Windows default settings...",
        UiLanguage::RuRu => "Восстановление стандартных настроек Windows...",
        UiLanguage::PtBr => "Restaurando configurações padrão do Windows...",
    }
}

pub fn restore_modal_checking(lang: UiLanguage) -> &'static str {
    match lang {
        UiLanguage::EnUs => "Checking applied optimizations in Windows...",
        UiLanguage::RuRu => "Проверка применённых оптимизаций в Windows...",
        UiLanguage::PtBr => "Verificando otimizações aplicadas no Windows...",
    }
}

pub fn restore_step_label(
    lang: UiLanguage,
    tweak_id: &str,
    status: RestoreStepStatusKind,
) -> &'static str {
    match (lang, tweak_id, status) {
        // PT-BR
        (UiLanguage::PtBr, "disable_gpu_acceleration", RestoreStepStatusKind::Checking) => {
            "Verificando aceleração de GPU em aplicativos..."
        }
        (UiLanguage::PtBr, "disable_gpu_acceleration", RestoreStepStatusKind::Reverting) => {
            "Reativando aceleração de GPU em aplicativos secundários..."
        }
        (UiLanguage::PtBr, "disable_gpu_acceleration", RestoreStepStatusKind::AlreadyDefault) => {
            "Aceleração de GPU em aplicativos já está no padrão."
        }
        (UiLanguage::PtBr, "apply_dpi_optimization", RestoreStepStatusKind::Checking) => {
            "Verificando configuração de DPI e tela cheia..."
        }
        (UiLanguage::PtBr, "apply_dpi_optimization", RestoreStepStatusKind::Reverting) => {
            "Removendo flags de compatibilidade DPI do CS2..."
        }
        (UiLanguage::PtBr, "apply_dpi_optimization", RestoreStepStatusKind::AlreadyDefault) => {
            "Configuração de DPI do CS2 já está no padrão."
        }
        (UiLanguage::PtBr, "disable_memory_compression", RestoreStepStatusKind::Checking) => {
            "Verificando compactação de memória do Windows..."
        }
        (UiLanguage::PtBr, "disable_memory_compression", RestoreStepStatusKind::Reverting) => {
            "Reativando compactação de memória do Windows..."
        }
        (UiLanguage::PtBr, "disable_memory_compression", RestoreStepStatusKind::AlreadyDefault) => {
            "Compactação de memória já está no padrão."
        }
        (UiLanguage::PtBr, "apply_mmcss", RestoreStepStatusKind::Checking) => {
            "Verificando agendador multimídia (MMCSS)..."
        }
        (UiLanguage::PtBr, "apply_mmcss", RestoreStepStatusKind::Reverting) => {
            "Restaurando agendador multimídia (MMCSS) ao padrão..."
        }
        (UiLanguage::PtBr, "apply_mmcss", RestoreStepStatusKind::AlreadyDefault) => {
            "Agendador multimídia (MMCSS) já está no padrão."
        }
        (UiLanguage::PtBr, "disable_hpet", RestoreStepStatusKind::Checking) => {
            "Verificando configuração HPET no BCD..."
        }
        (UiLanguage::PtBr, "disable_hpet", RestoreStepStatusKind::Reverting) => {
            "Restaurando HPET ao padrão de boot do Windows..."
        }
        (UiLanguage::PtBr, "disable_hpet", RestoreStepStatusKind::AlreadyDefault) => {
            "Configuração HPET já está no padrão."
        }
        (UiLanguage::PtBr, "disable_game_bar", RestoreStepStatusKind::Checking) => {
            "Verificando Xbox Game Bar e GameDVR..."
        }
        (UiLanguage::PtBr, "disable_game_bar", RestoreStepStatusKind::Reverting) => {
            "Restaurando Xbox Game Bar, Game Mode e GameDVR..."
        }
        (UiLanguage::PtBr, "disable_game_bar", RestoreStepStatusKind::AlreadyDefault) => {
            "Xbox Game Bar e GameDVR já estão no padrão."
        }
        (UiLanguage::PtBr, "enable_msi", RestoreStepStatusKind::Checking) => {
            "Verificando modo de interrupção MSI..."
        }
        (UiLanguage::PtBr, "enable_msi", RestoreStepStatusKind::Reverting) => {
            "Revertendo modo MSI para o padrão dos dispositivos..."
        }
        (UiLanguage::PtBr, "enable_msi", RestoreStepStatusKind::AlreadyDefault) => {
            "Modo de interrupção MSI já está no padrão."
        }
        (UiLanguage::PtBr, "disable_power_saving", RestoreStepStatusKind::Checking) => {
            "Verificando economia de energia PCIe e USB..."
        }
        (UiLanguage::PtBr, "disable_power_saving", RestoreStepStatusKind::Reverting) => {
            "Restaurando economia de energia PCIe e USB..."
        }
        (UiLanguage::PtBr, "disable_power_saving", RestoreStepStatusKind::AlreadyDefault) => {
            "Economia de energia PCIe e USB já está no padrão."
        }
        (UiLanguage::PtBr, "apply_render_queue", RestoreStepStatusKind::Checking) => {
            "Verificando fila de renderização (Render Queue)..."
        }
        (UiLanguage::PtBr, "apply_render_queue", RestoreStepStatusKind::Reverting) => {
            "Restaurando fila de renderização (Render Queue)..."
        }
        (UiLanguage::PtBr, "apply_render_queue", RestoreStepStatusKind::AlreadyDefault) => {
            "Fila de renderização já está no padrão."
        }
        (UiLanguage::PtBr, "optimize_cpu_power", RestoreStepStatusKind::Checking) => {
            "Verificando energia da CPU (EPP em Jogo)..."
        }
        (UiLanguage::PtBr, "optimize_cpu_power", RestoreStepStatusKind::Reverting) => {
            "Restaurando energia da CPU (EPP)..."
        }
        (UiLanguage::PtBr, "optimize_cpu_power", RestoreStepStatusKind::AlreadyDefault) => {
            "Energia da CPU (EPP) já está no padrão."
        }
        (UiLanguage::PtBr, "apply_timer_resolution", RestoreStepStatusKind::Checking) => {
            "Verificando resolução do temporizador (0.5ms)..."
        }
        (UiLanguage::PtBr, "apply_timer_resolution", RestoreStepStatusKind::Reverting) => {
            "Restaurando resolução do temporizador ao padrão..."
        }
        (UiLanguage::PtBr, "apply_timer_resolution", RestoreStepStatusKind::AlreadyDefault) => {
            "Resolução do temporizador já está no padrão."
        }
        (UiLanguage::PtBr, "saving_profile", _) => {
            "Atualizando perfil e limpando otimizações..."
        }

        // EN-US
        (UiLanguage::EnUs, "disable_gpu_acceleration", RestoreStepStatusKind::Checking) => {
            "Checking app GPU acceleration..."
        }
        (UiLanguage::EnUs, "disable_gpu_acceleration", RestoreStepStatusKind::Reverting) => {
            "Re-enabling GPU acceleration in background apps..."
        }
        (UiLanguage::EnUs, "disable_gpu_acceleration", RestoreStepStatusKind::AlreadyDefault) => {
            "App GPU acceleration is already at default."
        }
        (UiLanguage::EnUs, "apply_dpi_optimization", RestoreStepStatusKind::Checking) => {
            "Checking DPI and fullscreen settings..."
        }
        (UiLanguage::EnUs, "apply_dpi_optimization", RestoreStepStatusKind::Reverting) => {
            "Removing CS2 DPI compatibility flags..."
        }
        (UiLanguage::EnUs, "apply_dpi_optimization", RestoreStepStatusKind::AlreadyDefault) => {
            "CS2 DPI configuration is already at default."
        }
        (UiLanguage::EnUs, "disable_memory_compression", RestoreStepStatusKind::Checking) => {
            "Checking Windows memory compression..."
        }
        (UiLanguage::EnUs, "disable_memory_compression", RestoreStepStatusKind::Reverting) => {
            "Re-enabling Windows memory compression..."
        }
        (UiLanguage::EnUs, "disable_memory_compression", RestoreStepStatusKind::AlreadyDefault) => {
            "Memory compression is already at default."
        }
        (UiLanguage::EnUs, "apply_mmcss", RestoreStepStatusKind::Checking) => {
            "Checking multimedia scheduler (MMCSS)..."
        }
        (UiLanguage::EnUs, "apply_mmcss", RestoreStepStatusKind::Reverting) => {
            "Restoring multimedia scheduler (MMCSS) to default..."
        }
        (UiLanguage::EnUs, "apply_mmcss", RestoreStepStatusKind::AlreadyDefault) => {
            "Multimedia scheduler (MMCSS) is already at default."
        }
        (UiLanguage::EnUs, "disable_hpet", RestoreStepStatusKind::Checking) => {
            "Checking HPET boot configuration..."
        }
        (UiLanguage::EnUs, "disable_hpet", RestoreStepStatusKind::Reverting) => {
            "Restoring HPET to Windows boot default..."
        }
        (UiLanguage::EnUs, "disable_hpet", RestoreStepStatusKind::AlreadyDefault) => {
            "HPET configuration is already at default."
        }
        (UiLanguage::EnUs, "disable_game_bar", RestoreStepStatusKind::Checking) => {
            "Checking Xbox Game Bar and GameDVR..."
        }
        (UiLanguage::EnUs, "disable_game_bar", RestoreStepStatusKind::Reverting) => {
            "Restoring Xbox Game Bar, Game Mode, and GameDVR..."
        }
        (UiLanguage::EnUs, "disable_game_bar", RestoreStepStatusKind::AlreadyDefault) => {
            "Xbox Game Bar and GameDVR are already at default."
        }
        (UiLanguage::EnUs, "enable_msi", RestoreStepStatusKind::Checking) => {
            "Checking MSI interrupt mode..."
        }
        (UiLanguage::EnUs, "enable_msi", RestoreStepStatusKind::Reverting) => {
            "Reverting MSI mode to device default..."
        }
        (UiLanguage::EnUs, "enable_msi", RestoreStepStatusKind::AlreadyDefault) => {
            "MSI interrupt mode is already at default."
        }
        (UiLanguage::EnUs, "disable_power_saving", RestoreStepStatusKind::Checking) => {
            "Checking PCIe and USB power saving..."
        }
        (UiLanguage::EnUs, "disable_power_saving", RestoreStepStatusKind::Reverting) => {
            "Restoring PCIe and USB power saving..."
        }
        (UiLanguage::EnUs, "disable_power_saving", RestoreStepStatusKind::AlreadyDefault) => {
            "PCIe and USB power saving is already at default."
        }
        (UiLanguage::EnUs, "apply_render_queue", RestoreStepStatusKind::Checking) => {
            "Checking Render Queue settings..."
        }
        (UiLanguage::EnUs, "apply_render_queue", RestoreStepStatusKind::Reverting) => {
            "Restoring Render Queue settings..."
        }
        (UiLanguage::EnUs, "apply_render_queue", RestoreStepStatusKind::AlreadyDefault) => {
            "Render Queue is already at default."
        }
        (UiLanguage::EnUs, "optimize_cpu_power", RestoreStepStatusKind::Checking) => {
            "Checking CPU power settings (EPP In-Game)..."
        }
        (UiLanguage::EnUs, "optimize_cpu_power", RestoreStepStatusKind::Reverting) => {
            "Restoring CPU power settings (EPP)..."
        }
        (UiLanguage::EnUs, "optimize_cpu_power", RestoreStepStatusKind::AlreadyDefault) => {
            "CPU power settings (EPP) are already at default."
        }
        (UiLanguage::EnUs, "apply_timer_resolution", RestoreStepStatusKind::Checking) => {
            "Checking timer resolution (0.5ms)..."
        }
        (UiLanguage::EnUs, "apply_timer_resolution", RestoreStepStatusKind::Reverting) => {
            "Restoring timer resolution to Windows default..."
        }
        (UiLanguage::EnUs, "apply_timer_resolution", RestoreStepStatusKind::AlreadyDefault) => {
            "Timer resolution is already at default."
        }
        (UiLanguage::EnUs, "saving_profile", _) => {
            "Updating profile and clearing optimizations..."
        }

        // RU-RU
        (UiLanguage::RuRu, "disable_gpu_acceleration", RestoreStepStatusKind::Checking) => {
            "Проверка ускорения GPU в приложениях..."
        }
        (UiLanguage::RuRu, "disable_gpu_acceleration", RestoreStepStatusKind::Reverting) => {
            "Восстановление ускорения GPU в фоновых приложениях..."
        }
        (UiLanguage::RuRu, "disable_gpu_acceleration", RestoreStepStatusKind::AlreadyDefault) => {
            "Ускорение GPU в приложениях уже в исходном состоянии."
        }
        (UiLanguage::RuRu, "apply_dpi_optimization", RestoreStepStatusKind::Checking) => {
            "Проверка параметров DPI и полного экрана..."
        }
        (UiLanguage::RuRu, "apply_dpi_optimization", RestoreStepStatusKind::Reverting) => {
            "Удаление флагов совместимости DPI для CS2..."
        }
        (UiLanguage::RuRu, "apply_dpi_optimization", RestoreStepStatusKind::AlreadyDefault) => {
            "Параметры DPI для CS2 уже в исходном состоянии."
        }
        (UiLanguage::RuRu, "disable_memory_compression", RestoreStepStatusKind::Checking) => {
            "Проверка сжатия памяти Windows..."
        }
        (UiLanguage::RuRu, "disable_memory_compression", RestoreStepStatusKind::Reverting) => {
            "Повторное включение сжатия памяти Windows..."
        }
        (UiLanguage::RuRu, "disable_memory_compression", RestoreStepStatusKind::AlreadyDefault) => {
            "Сжатие памяти уже в исходном состоянии."
        }
        (UiLanguage::RuRu, "apply_mmcss", RestoreStepStatusKind::Checking) => {
            "Проверка планировщика MMCSS..."
        }
        (UiLanguage::RuRu, "apply_mmcss", RestoreStepStatusKind::Reverting) => {
            "Восстановление планировщика MMCSS по умолчанию..."
        }
        (UiLanguage::RuRu, "apply_mmcss", RestoreStepStatusKind::AlreadyDefault) => {
            "Планировщик MMCSS уже в исходном состоянии."
        }
        (UiLanguage::RuRu, "disable_hpet", RestoreStepStatusKind::Checking) => {
            "Проверка параметров HPET в BCD..."
        }
        (UiLanguage::RuRu, "disable_hpet", RestoreStepStatusKind::Reverting) => {
            "Восстановление HPET к параметрам загрузки Windows..."
        }
        (UiLanguage::RuRu, "disable_hpet", RestoreStepStatusKind::AlreadyDefault) => {
            "Параметры HPET уже в исходном состоянии."
        }
        (UiLanguage::RuRu, "disable_game_bar", RestoreStepStatusKind::Checking) => {
            "Проверка Xbox Game Bar и GameDVR..."
        }
        (UiLanguage::RuRu, "disable_game_bar", RestoreStepStatusKind::Reverting) => {
            "Восстановление Xbox Game Bar, Game Mode и GameDVR..."
        }
        (UiLanguage::RuRu, "disable_game_bar", RestoreStepStatusKind::AlreadyDefault) => {
            "Xbox Game Bar и GameDVR уже в исходном состоянии."
        }
        (UiLanguage::RuRu, "enable_msi", RestoreStepStatusKind::Checking) => {
            "Проверка режима прерываний MSI..."
        }
        (UiLanguage::RuRu, "enable_msi", RestoreStepStatusKind::Reverting) => {
            "Возврат режима прерываний MSI по умолчанию..."
        }
        (UiLanguage::RuRu, "enable_msi", RestoreStepStatusKind::AlreadyDefault) => {
            "Режим прерываний MSI уже в исходном состоянии."
        }
        (UiLanguage::RuRu, "disable_power_saving", RestoreStepStatusKind::Checking) => {
            "Проверка энергосбережения PCIe и USB..."
        }
        (UiLanguage::RuRu, "disable_power_saving", RestoreStepStatusKind::Reverting) => {
            "Восстановление энергосбережения PCIe и USB..."
        }
        (UiLanguage::RuRu, "disable_power_saving", RestoreStepStatusKind::AlreadyDefault) => {
            "Энергосбережение PCIe и USB уже в исходном состоянии."
        }
        (UiLanguage::RuRu, "apply_render_queue", RestoreStepStatusKind::Checking) => {
            "Проверка очереди рендеринга (Render Queue)..."
        }
        (UiLanguage::RuRu, "apply_render_queue", RestoreStepStatusKind::Reverting) => {
            "Восстановление очереди рендеринга (Render Queue)..."
        }
        (UiLanguage::RuRu, "apply_render_queue", RestoreStepStatusKind::AlreadyDefault) => {
            "Очередь рендеринга уже в исходном состоянии."
        }
        (UiLanguage::RuRu, "optimize_cpu_power", RestoreStepStatusKind::Checking) => {
            "Проверка параметров питания ЦП (EPP в игре)..."
        }
        (UiLanguage::RuRu, "optimize_cpu_power", RestoreStepStatusKind::Reverting) => {
            "Восстановление параметров питания ЦП (EPP)..."
        }
        (UiLanguage::RuRu, "optimize_cpu_power", RestoreStepStatusKind::AlreadyDefault) => {
            "Параметры питания ЦП (EPP) уже в исходном состоянии."
        }
        (UiLanguage::RuRu, "apply_timer_resolution", RestoreStepStatusKind::Checking) => {
            "Проверка разрешения таймера (0.5 мс)..."
        }
        (UiLanguage::RuRu, "apply_timer_resolution", RestoreStepStatusKind::Reverting) => {
            "Восстановление разрешения таймера Windows..."
        }
        (UiLanguage::RuRu, "apply_timer_resolution", RestoreStepStatusKind::AlreadyDefault) => {
            "Разрешение таймера уже в исходном состоянии."
        }
        (UiLanguage::RuRu, "saving_profile", _) => {
            "Обновление профиля и сброс оптимизаций..."
        }

        _ => "",
    }
}

pub fn restore_defaults_done(
    lang: UiLanguage,
    reverted_count: usize,
    failed_count: usize,
) -> String {
    match (lang, reverted_count, failed_count) {
        (UiLanguage::EnUs, 0, 0) => {
            "Defaults restored: all optimizations disabled successfully.".to_string()
        }
        (UiLanguage::RuRu, 0, 0) => {
            "Настройки по умолчанию восстановлены: все оптимизации отключены.".to_string()
        }
        (UiLanguage::PtBr, 0, 0) => {
            "Padrão restaurado: todas as otimizações desativadas com sucesso.".to_string()
        }
        (UiLanguage::EnUs, rev, 0) => {
            format!("Defaults restored successfully ({rev} optimizations reverted in Windows).")
        }
        (UiLanguage::RuRu, rev, 0) => {
            format!("Стандартные настройки восстановлены ({rev} оптимизаций отменено в Windows).")
        }
        (UiLanguage::PtBr, rev, 0) => {
            format!("Padrão restaurado com sucesso ({rev} otimizações revertidas no Windows).")
        }
        (UiLanguage::EnUs, rev, fail) => {
            format!("Partial restore: {rev} reverted, {fail} could not be reverted (check permissions).")
        }
        (UiLanguage::RuRu, rev, fail) => {
            format!("Частичный откат: отменено {rev}, ошибок {fail} (проверьте права администратора).")
        }
        (UiLanguage::PtBr, rev, fail) => {
            format!("Restauração parcial: {rev} revertidas, {fail} não puderam ser revertidas (verifique permissões).")
        }
    }
}

pub fn auto_optimize_initial_step(lang: UiLanguage) -> &'static str {
    match lang {
        UiLanguage::EnUs => "Starting calibration...",
        UiLanguage::RuRu => "Запуск калибровки...",
        UiLanguage::PtBr => "Iniciando calibração...",
    }
}

pub fn auto_optimize_detecting_hw(lang: UiLanguage) -> &'static str {
    match lang {
        UiLanguage::EnUs => "Detecting hardware and system settings...",
        UiLanguage::RuRu => "Определение оборудования и параметров системы...",
        UiLanguage::PtBr => "Detectando hardware e configurações do sistema...",
    }
}

pub fn auto_optimize_analyzing_hw(lang: UiLanguage) -> &'static str {
    match lang {
        UiLanguage::EnUs => "Analyzing hardware and existing optimizations...",
        UiLanguage::RuRu => "Анализ оборудования и существующих оптимизаций...",
        UiLanguage::PtBr => "Analisando hardware e otimizações existentes...",
    }
}

pub fn auto_optimize_err_generate(lang: UiLanguage, err: &dyn std::fmt::Display) -> String {
    match lang {
        UiLanguage::EnUs => format!("Error generating optimization profile: {err}"),
        UiLanguage::RuRu => format!("Ошибка создания профиля оптимизации: {err}"),
        UiLanguage::PtBr => format!("Erro ao gerar perfil de otimização: {err}"),
    }
}

pub fn auto_optimize_err_save(lang: UiLanguage, err: &dyn std::fmt::Display) -> String {
    match lang {
        UiLanguage::EnUs => format!("Error saving AutoDetect.json: {err}"),
        UiLanguage::RuRu => format!("Ошибка сохранения AutoDetect.json: {err}"),
        UiLanguage::PtBr => format!("Erro ao salvar AutoDetect.json: {err}"),
    }
}

pub fn auto_optimize_cancelled(lang: UiLanguage) -> &'static str {
    match lang {
        UiLanguage::EnUs => "Automatic calibration cancelled by user.",
        UiLanguage::RuRu => "Автоматическая калибровка отменена пользователем.",
        UiLanguage::PtBr => "Calibração automática cancelada pelo usuário.",
    }
}

pub fn auto_optimize_cancelled_reverted(lang: UiLanguage) -> &'static str {
    match lang {
        UiLanguage::EnUs => "Automatic calibration cancelled by user. Changes reverted.",
        UiLanguage::RuRu => {
            "Автоматическая калибровка отменена пользователем. Изменения отменены."
        }
        UiLanguage::PtBr => "Calibração automática cancelada pelo usuário. Alterações revertidas.",
    }
}

pub fn auto_optimize_step_label(
    lang: UiLanguage,
    tweak_id: &str,
    status: AutoStepStatusKind,
) -> &'static str {
    match (lang, tweak_id, status) {
        // PT-BR
        (UiLanguage::PtBr, "apply_timer_resolution", AutoStepStatusKind::Applying) => {
            "Otimizando resolução do temporizador (0.5ms)..."
        }
        (UiLanguage::PtBr, "apply_timer_resolution", AutoStepStatusKind::Already) => {
            "Resolução do temporizador (0.5ms) já configurada — preservada."
        }
        (UiLanguage::PtBr, "apply_timer_resolution", AutoStepStatusKind::Skipped) => {
            "Resolução do temporizador mantida padrão."
        }
        (UiLanguage::PtBr, "apply_mmcss", AutoStepStatusKind::Applying) => {
            "Configurando agendador multimídia e rede (MMCSS)..."
        }
        (UiLanguage::PtBr, "apply_mmcss", AutoStepStatusKind::Already) => {
            "Agendador multimídia (MMCSS) já otimizado — preservado."
        }
        (UiLanguage::PtBr, "apply_mmcss", AutoStepStatusKind::Skipped) => {
            "Agendador multimídia (MMCSS) ignorado."
        }
        (UiLanguage::PtBr, "apply_dpi_optimization", AutoStepStatusKind::Applying) => {
            "Ajustando DPI e compatibilidade de tela inteira CS2..."
        }
        (UiLanguage::PtBr, "apply_dpi_optimization", AutoStepStatusKind::Already) => {
            "Otimização de DPI já configurada — preservada."
        }
        (UiLanguage::PtBr, "apply_dpi_optimization", AutoStepStatusKind::Skipped) => {
            "Otimização de DPI ignorada."
        }
        (UiLanguage::PtBr, "disable_gpu_acceleration", AutoStepStatusKind::Applying) => {
            "Desativando aceleração de GPU em aplicativos secundários..."
        }
        (UiLanguage::PtBr, "disable_gpu_acceleration", AutoStepStatusKind::Already) => {
            "Aceleração de GPU em apps já desativada — preservada."
        }
        (UiLanguage::PtBr, "disable_gpu_acceleration", AutoStepStatusKind::Skipped) => {
            "Aceleração de GPU em apps mantida para perfil Potente."
        }
        (UiLanguage::PtBr, "disable_memory_compression", AutoStepStatusKind::Applying) => {
            "Desativando compactação de memória do Windows..."
        }
        (UiLanguage::PtBr, "disable_memory_compression", AutoStepStatusKind::Already) => {
            "Compactação de memória já desativada — preservada."
        }
        (UiLanguage::PtBr, "disable_memory_compression", AutoStepStatusKind::Skipped) => {
            "Compactação de memória mantida (RAM <= 16 GB)."
        }
        (UiLanguage::PtBr, "empty_standby_list", AutoStepStatusKind::Applying) => {
            "Liberando cache de memória RAM em Standby..."
        }
        (UiLanguage::PtBr, "empty_standby_list", AutoStepStatusKind::Already) => {
            "Standby List já verificada."
        }
        (UiLanguage::PtBr, "empty_standby_list", AutoStepStatusKind::Skipped) => {
            "Limpeza da Standby List ignorada."
        }
        (UiLanguage::PtBr, "disable_hpet", AutoStepStatusKind::Applying) => {
            "Desativando HPET no BCD do Windows..."
        }
        (UiLanguage::PtBr, "disable_hpet", AutoStepStatusKind::Already) => {
            "HPET já desativado no sistema — preservado."
        }
        (UiLanguage::PtBr, "disable_hpet", AutoStepStatusKind::Skipped) => {
            "Configuração HPET mantida."
        }
        (UiLanguage::PtBr, "disable_game_bar", AutoStepStatusKind::Applying) => {
            "Desativando Xbox Game Bar e capturas GameDVR..."
        }
        (UiLanguage::PtBr, "disable_game_bar", AutoStepStatusKind::Already) => {
            "Xbox Game Bar / GameDVR já desativados — preservados."
        }
        (UiLanguage::PtBr, "disable_game_bar", AutoStepStatusKind::Skipped) => {
            "Xbox Game Bar mantido."
        }
        (UiLanguage::PtBr, "enable_msi", AutoStepStatusKind::Applying) => {
            "Ativando Modo MSI para GPU e periféricos..."
        }
        (UiLanguage::PtBr, "enable_msi", AutoStepStatusKind::Already) => {
            "Modo MSI já habilitado nos dispositivos — preservado."
        }
        (UiLanguage::PtBr, "enable_msi", AutoStepStatusKind::Skipped) => "Modo MSI ignorado.",
        (UiLanguage::PtBr, "disable_power_saving", AutoStepStatusKind::Applying) => {
            "Desativando suspensão de energia PCIe e USB..."
        }
        (UiLanguage::PtBr, "disable_power_saving", AutoStepStatusKind::Already) => {
            "Economia de energia PCIe/USB já desativada — preservada."
        }
        (UiLanguage::PtBr, "disable_power_saving", AutoStepStatusKind::Skipped) => {
            "Economia de energia PCIe/USB mantida."
        }
        (UiLanguage::PtBr, "apply_render_queue", AutoStepStatusKind::Applying) => {
            "Configurando fila de renderização (Render Queue)..."
        }
        (UiLanguage::PtBr, "apply_render_queue", AutoStepStatusKind::Already) => {
            "Fila de renderização já configurada — preservada."
        }
        (UiLanguage::PtBr, "apply_render_queue", AutoStepStatusKind::Skipped) => {
            "Fila de renderização não aplicável ao adaptador atual."
        }
        (UiLanguage::PtBr, "optimize_cpu_power", AutoStepStatusKind::Applying) => {
            "Configurando energia da CPU (EPP = 0% em AC durante o jogo)..."
        }
        (UiLanguage::PtBr, "optimize_cpu_power", AutoStepStatusKind::Already) => {
            "Energia da CPU (EPP em Jogo) já configurada — preservada."
        }
        (UiLanguage::PtBr, "optimize_cpu_power", AutoStepStatusKind::Skipped) => {
            "Energia da CPU (EPP em Jogo) mantida."
        }

        // EN-US
        (UiLanguage::EnUs, "apply_timer_resolution", AutoStepStatusKind::Applying) => {
            "Optimizing timer resolution (0.5ms)..."
        }
        (UiLanguage::EnUs, "apply_timer_resolution", AutoStepStatusKind::Already) => {
            "Timer resolution (0.5ms) already configured — preserved."
        }
        (UiLanguage::EnUs, "apply_timer_resolution", AutoStepStatusKind::Skipped) => {
            "Timer resolution kept at default."
        }
        (UiLanguage::EnUs, "apply_mmcss", AutoStepStatusKind::Applying) => {
            "Configuring multimedia and network scheduler (MMCSS)..."
        }
        (UiLanguage::EnUs, "apply_mmcss", AutoStepStatusKind::Already) => {
            "Multimedia scheduler (MMCSS) already optimized — preserved."
        }
        (UiLanguage::EnUs, "apply_mmcss", AutoStepStatusKind::Skipped) => {
            "Multimedia scheduler (MMCSS) skipped."
        }
        (UiLanguage::EnUs, "apply_dpi_optimization", AutoStepStatusKind::Applying) => {
            "Adjusting DPI and CS2 fullscreen compatibility..."
        }
        (UiLanguage::EnUs, "apply_dpi_optimization", AutoStepStatusKind::Already) => {
            "DPI optimization already configured — preserved."
        }
        (UiLanguage::EnUs, "apply_dpi_optimization", AutoStepStatusKind::Skipped) => {
            "DPI optimization skipped."
        }
        (UiLanguage::EnUs, "disable_gpu_acceleration", AutoStepStatusKind::Applying) => {
            "Disabling GPU acceleration in background applications..."
        }
        (UiLanguage::EnUs, "disable_gpu_acceleration", AutoStepStatusKind::Already) => {
            "App GPU acceleration already disabled — preserved."
        }
        (UiLanguage::EnUs, "disable_gpu_acceleration", AutoStepStatusKind::Skipped) => {
            "App GPU acceleration kept for High-End profile."
        }
        (UiLanguage::EnUs, "disable_memory_compression", AutoStepStatusKind::Applying) => {
            "Disabling Windows memory compression..."
        }
        (UiLanguage::EnUs, "disable_memory_compression", AutoStepStatusKind::Already) => {
            "Memory compression already disabled — preserved."
        }
        (UiLanguage::EnUs, "disable_memory_compression", AutoStepStatusKind::Skipped) => {
            "Memory compression kept (RAM <= 16 GB)."
        }
        (UiLanguage::EnUs, "empty_standby_list", AutoStepStatusKind::Applying) => {
            "Flushing RAM Standby cache..."
        }
        (UiLanguage::EnUs, "empty_standby_list", AutoStepStatusKind::Already) => {
            "Standby List already checked."
        }
        (UiLanguage::EnUs, "empty_standby_list", AutoStepStatusKind::Skipped) => {
            "Standby List cleanup skipped."
        }
        (UiLanguage::EnUs, "disable_hpet", AutoStepStatusKind::Applying) => {
            "Disabling HPET in Windows BCD..."
        }
        (UiLanguage::EnUs, "disable_hpet", AutoStepStatusKind::Already) => {
            "HPET already disabled on system — preserved."
        }
        (UiLanguage::EnUs, "disable_hpet", AutoStepStatusKind::Skipped) => {
            "HPET setting kept."
        }
        (UiLanguage::EnUs, "disable_game_bar", AutoStepStatusKind::Applying) => {
            "Disabling Xbox Game Bar and GameDVR captures..."
        }
        (UiLanguage::EnUs, "disable_game_bar", AutoStepStatusKind::Already) => {
            "Xbox Game Bar / GameDVR already disabled — preserved."
        }
        (UiLanguage::EnUs, "disable_game_bar", AutoStepStatusKind::Skipped) => {
            "Xbox Game Bar kept."
        }
        (UiLanguage::EnUs, "enable_msi", AutoStepStatusKind::Applying) => {
            "Enabling MSI Mode for GPU and peripherals..."
        }
        (UiLanguage::EnUs, "enable_msi", AutoStepStatusKind::Already) => {
            "MSI Mode already enabled on devices — preserved."
        }
        (UiLanguage::EnUs, "enable_msi", AutoStepStatusKind::Skipped) => "MSI Mode skipped.",
        (UiLanguage::EnUs, "disable_power_saving", AutoStepStatusKind::Applying) => {
            "Disabling PCIe and USB power saving..."
        }
        (UiLanguage::EnUs, "disable_power_saving", AutoStepStatusKind::Already) => {
            "PCIe/USB power saving already disabled — preserved."
        }
        (UiLanguage::EnUs, "disable_power_saving", AutoStepStatusKind::Skipped) => {
            "PCIe/USB power saving kept."
        }
        (UiLanguage::EnUs, "apply_render_queue", AutoStepStatusKind::Applying) => {
            "Configuring Render Queue..."
        }
        (UiLanguage::EnUs, "apply_render_queue", AutoStepStatusKind::Already) => {
            "Render Queue already configured — preserved."
        }
        (UiLanguage::EnUs, "apply_render_queue", AutoStepStatusKind::Skipped) => {
            "Render Queue not applicable to current adapter."
        }
        (UiLanguage::EnUs, "optimize_cpu_power", AutoStepStatusKind::Applying) => {
            "Configuring CPU power (EPP = 0% on AC while in-game)..."
        }
        (UiLanguage::EnUs, "optimize_cpu_power", AutoStepStatusKind::Already) => {
            "CPU power (EPP In-Game) already configured — preserved."
        }
        (UiLanguage::EnUs, "optimize_cpu_power", AutoStepStatusKind::Skipped) => {
            "CPU power (EPP In-Game) kept."
        }

        // RU-RU
        (UiLanguage::RuRu, "apply_timer_resolution", AutoStepStatusKind::Applying) => {
            "Оптимизация разрешения таймера (0.5 мс)..."
        }
        (UiLanguage::RuRu, "apply_timer_resolution", AutoStepStatusKind::Already) => {
            "Разрешение таймера (0.5 мс) уже настроено — сохранено."
        }
        (UiLanguage::RuRu, "apply_timer_resolution", AutoStepStatusKind::Skipped) => {
            "Разрешение таймера оставлено по умолчанию."
        }
        (UiLanguage::RuRu, "apply_mmcss", AutoStepStatusKind::Applying) => {
            "Настройка планировщика мультимедиа и сети (MMCSS)..."
        }
        (UiLanguage::RuRu, "apply_mmcss", AutoStepStatusKind::Already) => {
            "Планировщик MMCSS уже оптимизирован — сохранён."
        }
        (UiLanguage::RuRu, "apply_mmcss", AutoStepStatusKind::Skipped) => {
            "Планировщик MMCSS пропущен."
        }
        (UiLanguage::RuRu, "apply_dpi_optimization", AutoStepStatusKind::Applying) => {
            "Настройка DPI и полноэкранной совместимости CS2..."
        }
        (UiLanguage::RuRu, "apply_dpi_optimization", AutoStepStatusKind::Already) => {
            "Оптимизация DPI уже настроена — сохранена."
        }
        (UiLanguage::RuRu, "apply_dpi_optimization", AutoStepStatusKind::Skipped) => {
            "Оптимизация DPI пропущена."
        }
        (UiLanguage::RuRu, "disable_gpu_acceleration", AutoStepStatusKind::Applying) => {
            "Отключение аппаратного ускорения GPU в фоновых приложениях..."
        }
        (UiLanguage::RuRu, "disable_gpu_acceleration", AutoStepStatusKind::Already) => {
            "Ускорение GPU в приложениях уже отключено — сохранено."
        }
        (UiLanguage::RuRu, "disable_gpu_acceleration", AutoStepStatusKind::Skipped) => {
            "Ускорение GPU в приложениях сохранено для мощного ПК."
        }
        (UiLanguage::RuRu, "disable_memory_compression", AutoStepStatusKind::Applying) => {
            "Отключение сжатия памяти Windows..."
        }
        (UiLanguage::RuRu, "disable_memory_compression", AutoStepStatusKind::Already) => {
            "Сжатие памяти уже отключено — сохранено."
        }
        (UiLanguage::RuRu, "disable_memory_compression", AutoStepStatusKind::Skipped) => {
            "Сжатие памяти сохранено (ОЗУ <= 16 ГБ)."
        }
        (UiLanguage::RuRu, "empty_standby_list", AutoStepStatusKind::Applying) => {
            "Очистка кэша оперативной памяти (Standby)..."
        }
        (UiLanguage::RuRu, "empty_standby_list", AutoStepStatusKind::Already) => {
            "Список Standby уже проверен."
        }
        (UiLanguage::RuRu, "empty_standby_list", AutoStepStatusKind::Skipped) => {
            "Очистка Standby List пропущена."
        }
        (UiLanguage::RuRu, "disable_hpet", AutoStepStatusKind::Applying) => {
            "Отключение HPET в конфигурации загрузки Windows (BCD)..."
        }
        (UiLanguage::RuRu, "disable_hpet", AutoStepStatusKind::Already) => {
            "HPET уже отключён в системе — сохранён."
        }
        (UiLanguage::RuRu, "disable_hpet", AutoStepStatusKind::Skipped) => {
            "Настройка HPET сохранена."
        }
        (UiLanguage::RuRu, "disable_game_bar", AutoStepStatusKind::Applying) => {
            "Отключение Xbox Game Bar и записи GameDVR..."
        }
        (UiLanguage::RuRu, "disable_game_bar", AutoStepStatusKind::Already) => {
            "Xbox Game Bar / GameDVR уже отключены — сохранены."
        }
        (UiLanguage::RuRu, "disable_game_bar", AutoStepStatusKind::Skipped) => {
            "Xbox Game Bar сохранён."
        }
        (UiLanguage::RuRu, "enable_msi", AutoStepStatusKind::Applying) => {
            "Включение режима MSI для видеокарты и периферии..."
        }
        (UiLanguage::RuRu, "enable_msi", AutoStepStatusKind::Already) => {
            "Режим MSI уже включён на устройствах — сохранён."
        }
        (UiLanguage::RuRu, "enable_msi", AutoStepStatusKind::Skipped) => {
            "Режим MSI пропущен."
        }
        (UiLanguage::RuRu, "disable_power_saving", AutoStepStatusKind::Applying) => {
            "Отключение энергосбережения PCIe и USB..."
        }
        (UiLanguage::RuRu, "disable_power_saving", AutoStepStatusKind::Already) => {
            "Энергосбережение PCIe/USB уже отключено — сохранено."
        }
        (UiLanguage::RuRu, "disable_power_saving", AutoStepStatusKind::Skipped) => {
            "Энергосбережение PCIe/USB сохранено."
        }
        (UiLanguage::RuRu, "apply_render_queue", AutoStepStatusKind::Applying) => {
            "Настройка очереди рендеринга (Render Queue)..."
        }
        (UiLanguage::RuRu, "apply_render_queue", AutoStepStatusKind::Already) => {
            "Очередь рендеринга уже настроена — сохранена."
        }
        (UiLanguage::RuRu, "apply_render_queue", AutoStepStatusKind::Skipped) => {
            "Очередь рендеринга не применима к текущему адаптеру."
        }
        (UiLanguage::RuRu, "optimize_cpu_power", AutoStepStatusKind::Applying) => {
            "Настройка питания ЦП (EPP = 0% от сети во время игры)..."
        }
        (UiLanguage::RuRu, "optimize_cpu_power", AutoStepStatusKind::Already) => {
            "Питание ЦП (EPP в игре) уже настроено — сохранено."
        }
        (UiLanguage::RuRu, "optimize_cpu_power", AutoStepStatusKind::Skipped) => {
            "Питание ЦП (EPP в игре) сохранено."
        }

        _ => "",
    }
}

pub fn auto_optimize_completed_step(lang: UiLanguage) -> &'static str {
    match lang {
        UiLanguage::EnUs => "System optimized successfully!",
        UiLanguage::RuRu => "Система успешно оптимизирована!",
        UiLanguage::PtBr => "Sistema otimizado com sucesso!",
    }
}

pub fn category_display_name(lang: UiLanguage, category: PcCategory) -> &'static str {
    match (lang, category) {
        (UiLanguage::EnUs, PcCategory::Economico) => "Budget",
        (UiLanguage::EnUs, PcCategory::Intermediario) => "Mid-Range",
        (UiLanguage::EnUs, PcCategory::Potente) => "High-End",
        (UiLanguage::RuRu, PcCategory::Economico) => "Бюджетный",
        (UiLanguage::RuRu, PcCategory::Intermediario) => "Средний",
        (UiLanguage::RuRu, PcCategory::Potente) => "Мощный",
        (UiLanguage::PtBr, PcCategory::Economico) => "Econômico",
        (UiLanguage::PtBr, PcCategory::Intermediario) => "Intermediário",
        (UiLanguage::PtBr, PcCategory::Potente) => "Potente",
    }
}

pub fn auto_optimize_completed_status(
    lang: UiLanguage,
    category: PcCategory,
    gpu_model: &str,
    applied_count: usize,
    already_count: usize,
    blocked_count: usize,
) -> String {
    let cat_label = category_display_name(lang, category);
    match (lang, blocked_count == 0) {
        (UiLanguage::EnUs, true) => format!(
            "Hardware detected ({cat_label} • {gpu_model}). AutoDetect saved ({applied_count} applied now, {already_count} already optimized)."
        ),
        (UiLanguage::EnUs, false) => format!(
            "Hardware detected ({cat_label} • {gpu_model}). AutoDetect saved ({applied_count} applied now, {already_count} already optimized, {blocked_count} not applicable)."
        ),
        (UiLanguage::RuRu, true) => format!(
            "Оборудование определено ({cat_label} • {gpu_model}). AutoDetect сохранён (применено: {applied_count}, уже оптимизировано: {already_count})."
        ),
        (UiLanguage::RuRu, false) => format!(
            "Оборудование определено ({cat_label} • {gpu_model}). AutoDetect сохранён (применено: {applied_count}, уже оптимизировано: {already_count}, неприменимо: {blocked_count})."
        ),
        (UiLanguage::PtBr, true) => format!(
            "Hardware detectado ({cat_label} • {gpu_model}). AutoDetect salvo ({applied_count} aplicadas agora, {already_count} já estavam otimizadas)."
        ),
        (UiLanguage::PtBr, false) => format!(
            "Hardware detectado ({cat_label} • {gpu_model}). AutoDetect salvo ({applied_count} aplicadas agora, {already_count} já otimizadas, {blocked_count} não aplicáveis ao hardware)."
        ),
    }
}

pub fn configured_checking_profile(lang: UiLanguage) -> &'static str {
    match lang {
        UiLanguage::EnUs => "Checking profile and hardware compatibility...",
        UiLanguage::RuRu => "Проверка профиля и совместимости оборудования...",
        UiLanguage::PtBr => "Verificando perfil e compatibilidade do hardware...",
    }
}

pub fn configured_step_applying(lang: UiLanguage, tweak_id: &str) -> &'static str {
    if tweak_id == "disable_memory_compression" && lang == UiLanguage::PtBr {
        return "Calibrando compactação de memória do Windows...";
    }
    if tweak_id == "disable_hpet" && lang == UiLanguage::PtBr {
        return "Desativando HPET (temporizador de alta precisão)...";
    }
    auto_optimize_step_label(lang, tweak_id, AutoStepStatusKind::Applying)
}

pub fn configured_step_already(lang: UiLanguage, tweak_id: &str) -> &'static str {
    auto_optimize_step_label(lang, tweak_id, AutoStepStatusKind::Already)
}

pub fn launch_initial_step(lang: UiLanguage) -> &'static str {
    match lang {
        UiLanguage::EnUs => "Starting optimizations for CS2...",
        UiLanguage::RuRu => "Запуск оптимизаций для CS2...",
        UiLanguage::PtBr => "Iniciando otimizações para o CS2...",
    }
}

pub fn launch_status_starting(lang: UiLanguage) -> &'static str {
    match lang {
        UiLanguage::EnUs => "Optimizing system and launching CS2...",
        UiLanguage::RuRu => "Оптимизация системы и запуск CS2...",
        UiLanguage::PtBr => "Otimizando sistema e iniciando CS2...",
    }
}

pub fn launch_flow_initial_step(lang: UiLanguage) -> &'static str {
    match lang {
        UiLanguage::EnUs => "Starting calibration and applying optimizations...",
        UiLanguage::RuRu => "Запуск калибровки и применения оптимизаций...",
        UiLanguage::PtBr => "Iniciando calibração e aplicação de otimizações...",
    }
}

pub fn launch_cancelled_reverted(lang: UiLanguage) -> &'static str {
    match lang {
        UiLanguage::EnUs => "Launch cancelled by user. Changes reverted.",
        UiLanguage::RuRu => "Запуск отменён пользователем. Изменения отменены.",
        UiLanguage::PtBr => "Inicialização cancelada pelo usuário. Alterações revertidas.",
    }
}

pub fn launch_config_error(lang: UiLanguage, err: &dyn std::fmt::Display) -> String {
    match lang {
        UiLanguage::EnUs => format!("Configuration error: {err}"),
        UiLanguage::RuRu => format!("Ошибка конфигурации: {err}"),
        UiLanguage::PtBr => format!("Erro na configuração: {err}"),
    }
}

pub fn launch_download_title(lang: UiLanguage) -> &'static str {
    match lang {
        UiLanguage::EnUs => "GAME DOWNLOADING OR UPDATING",
        UiLanguage::RuRu => "ИГРА В ПРОЦЕССЕ ЗАГРУЗКИ ИЛИ ОБНОВЛЕНИЯ",
        UiLanguage::PtBr => "JOGO EM PROCESSO DE DOWNLOAD OU ATUALIZAÇÃO",
    }
}

pub fn launch_download_subtitle(lang: UiLanguage) -> &'static str {
    match lang {
        UiLanguage::EnUs => "Waiting for completion to continue",
        UiLanguage::RuRu => "Ожидание завершения для продолжения",
        UiLanguage::PtBr => "Aguardando finalização para continuar",
    }
}

pub fn launch_starting_steam(lang: UiLanguage) -> &'static str {
    match lang {
        UiLanguage::EnUs => "Launching Counter-Strike 2 via Steam...",
        UiLanguage::RuRu => "Запуск Counter-Strike 2 через Steam...",
        UiLanguage::PtBr => "Inicializando Counter-Strike 2 pela Steam...",
    }
}

pub fn launch_steam_starting_client(lang: UiLanguage) -> &'static str {
    match lang {
        UiLanguage::EnUs => "Starting Steam client...",
        UiLanguage::RuRu => "Запуск клиента Steam...",
        UiLanguage::PtBr => "Iniciando o cliente da Steam...",
    }
}

pub fn launch_steam_initializing(lang: UiLanguage) -> &'static str {
    match lang {
        UiLanguage::EnUs => "Waiting for Steam services to initialize...",
        UiLanguage::RuRu => "Ожидание инициализации служб Steam...",
        UiLanguage::PtBr => "Aguardando inicialização dos serviços da Steam...",
    }
}

pub fn launch_steam_waiting_login(lang: UiLanguage) -> &'static str {
    match lang {
        UiLanguage::EnUs => "Waiting for Steam user session confirmation...",
        UiLanguage::RuRu => "Ожидание подтверждения входа в Steam...",
        UiLanguage::PtBr => "Aguardando confirmação de login na Steam...",
    }
}

pub fn launch_error_title(
    lang: UiLanguage,
    err: &counterrush_core::windows_api::WindowsApiError,
) -> &'static str {
    use counterrush_core::windows_api::{SteamNotReadyReason, WindowsApiError};
    match (lang, err) {
        (
            UiLanguage::EnUs,
            WindowsApiError::SteamNotReady {
                reason: SteamNotReadyReason::ExecutableNotFound,
                ..
            },
        ) => "STEAM NOT FOUND",
        (
            UiLanguage::RuRu,
            WindowsApiError::SteamNotReady {
                reason: SteamNotReadyReason::ExecutableNotFound,
                ..
            },
        ) => "STEAM НЕ НАЙДЕН",
        (
            UiLanguage::PtBr,
            WindowsApiError::SteamNotReady {
                reason: SteamNotReadyReason::ExecutableNotFound,
                ..
            },
        ) => "STEAM NÃO ENCONTRADA",
        (
            UiLanguage::EnUs,
            WindowsApiError::SteamNotReady {
                reason:
                    SteamNotReadyReason::ProcessNotStarted
                    | SteamNotReadyReason::ClientNotInitialized,
                ..
            },
        ) => "STEAM STARTUP TIMED OUT",
        (
            UiLanguage::RuRu,
            WindowsApiError::SteamNotReady {
                reason:
                    SteamNotReadyReason::ProcessNotStarted
                    | SteamNotReadyReason::ClientNotInitialized,
                ..
            },
        ) => "ИСТЕКЛО ВРЕМЯ ОЖИДАНИЯ STEAM",
        (
            UiLanguage::PtBr,
            WindowsApiError::SteamNotReady {
                reason:
                    SteamNotReadyReason::ProcessNotStarted
                    | SteamNotReadyReason::ClientNotInitialized,
                ..
            },
        ) => "TEMPO LIMITE AGUARDANDO A STEAM",
        (
            UiLanguage::EnUs,
            WindowsApiError::SteamNotReady {
                reason: SteamNotReadyReason::UserNotLoggedIn,
                ..
            },
        ) => "STEAM LOGIN REQUIRED",
        (
            UiLanguage::RuRu,
            WindowsApiError::SteamNotReady {
                reason: SteamNotReadyReason::UserNotLoggedIn,
                ..
            },
        ) => "ТРЕБУЕТСЯ ВХОД В STEAM",
        (
            UiLanguage::PtBr,
            WindowsApiError::SteamNotReady {
                reason: SteamNotReadyReason::UserNotLoggedIn,
                ..
            },
        ) => "LOGIN NA STEAM NECESSÁRIO",
        (UiLanguage::EnUs, _) => "COULD NOT COMPLETE LAUNCH",
        (UiLanguage::RuRu, _) => "НЕ УДАЛОСЬ ЗАВЕРШИТЬ ЗАПУСК",
        (UiLanguage::PtBr, _) => "NÃO FOI POSSÍVEL CONCLUIR A INICIALIZAÇÃO",
    }
}

pub fn launch_error_detail(
    lang: UiLanguage,
    err: &counterrush_core::windows_api::WindowsApiError,
) -> String {
    use counterrush_core::windows_api::{SteamNotReadyReason, WindowsApiError};
    match err {
        WindowsApiError::SteamNotReady {
            reason,
            timeout_secs,
        } => match (lang, reason) {
            (UiLanguage::EnUs, SteamNotReadyReason::ExecutableNotFound) => {
                "Steam executable was not found. Check that Steam is installed correctly."
                    .to_string()
            }
            (UiLanguage::RuRu, SteamNotReadyReason::ExecutableNotFound) => {
                "Исполняемый файл Steam не найден. Проверьте правильность установки Steam."
                    .to_string()
            }
            (UiLanguage::PtBr, SteamNotReadyReason::ExecutableNotFound) => {
                "Executável da Steam não encontrado. Verifique se a Steam está instalada corretamente."
                    .to_string()
            }
            (UiLanguage::EnUs, SteamNotReadyReason::ProcessNotStarted) => {
                format!("Steam did not start within {timeout_secs}s. Open Steam manually and try again.")
            }
            (UiLanguage::RuRu, SteamNotReadyReason::ProcessNotStarted) => {
                format!("Steam не запустился за {timeout_secs} с. Откройте Steam вручную и повторите попытку.")
            }
            (UiLanguage::PtBr, SteamNotReadyReason::ProcessNotStarted) => {
                format!("A Steam não iniciou em até {timeout_secs}s. Abra a Steam manualmente e tente novamente.")
            }
            (UiLanguage::EnUs, SteamNotReadyReason::ClientNotInitialized) => {
                format!("Steam started, but its services did not finish initializing within {timeout_secs}s. Wait for any Steam updates and try again.")
            }
            (UiLanguage::RuRu, SteamNotReadyReason::ClientNotInitialized) => {
                format!("Steam запустился, но не завершил инициализацию служб за {timeout_secs} с. Дождитесь завершения обновлений Steam и повторите попытку.")
            }
            (UiLanguage::PtBr, SteamNotReadyReason::ClientNotInitialized) => {
                format!("A Steam iniciou, mas não concluiu a inicialização dos serviços em até {timeout_secs}s. Aguarde eventuais atualizações da Steam e tente novamente.")
            }
            (UiLanguage::EnUs, SteamNotReadyReason::UserNotLoggedIn) => {
                format!("Steam opened, but no active user session was confirmed within {timeout_secs}s. Sign in to Steam and try again.")
            }
            (UiLanguage::RuRu, SteamNotReadyReason::UserNotLoggedIn) => {
                format!("Steam открылся, но активная сессия пользователя не подтвердилась за {timeout_secs} с. Войдите в Steam и повторите попытку.")
            }
            (UiLanguage::PtBr, SteamNotReadyReason::UserNotLoggedIn) => {
                format!("A Steam abriu, mas não confirmou uma sessão de usuário ativa em até {timeout_secs}s. Faça login na Steam e tente novamente.")
            }
        },
        other => other.to_string(),
    }
}

pub fn launch_failed_status(
    lang: UiLanguage,
    err: &counterrush_core::windows_api::WindowsApiError,
) -> String {
    launch_failed(lang, &launch_error_detail(lang, err))
}

pub fn launch_failed(lang: UiLanguage, err: &dyn std::fmt::Display) -> String {
    match lang {
        UiLanguage::EnUs => format!("Failed to launch CS2: {err}"),
        UiLanguage::RuRu => format!("Не удалось запустить CS2: {err}"),
        UiLanguage::PtBr => format!("Falha ao iniciar CS2: {err}"),
    }
}

pub fn launch_success(lang: UiLanguage) -> &'static str {
    match lang {
        UiLanguage::EnUs => "CS2 OPTIMIZED SUCCESSFULLY",
        UiLanguage::RuRu => "CS2 УСПЕШНО ОПТИМИЗИРОВАН",
        UiLanguage::PtBr => "CS2 OTIMIZADO COM SUCESSO",
    }
}

pub fn steam_auto_detected_status(lang: UiLanguage, pid: u32) -> String {
    match lang {
        UiLanguage::EnUs => format!("CS2 detected via Steam (PID: {pid}). Applying optimizations..."),
        UiLanguage::RuRu => format!("CS2 обнаружен через Steam (PID: {pid}). Применение оптимизаций..."),
        UiLanguage::PtBr => format!("CS2 detectado via Steam (PID: {pid}). Aplicando otimizações..."),
    }
}

pub fn steam_auto_detected_step(lang: UiLanguage) -> &'static str {
    match lang {
        UiLanguage::EnUs => "CS2 detected via Steam. Starting optimizations...",
        UiLanguage::RuRu => "CS2 обнаружен через Steam. Запуск оптимизаций...",
        UiLanguage::PtBr => "CS2 detectado via Steam. Iniciando otimizações...",
    }
}

pub fn steam_auto_no_profile(lang: UiLanguage) -> &'static str {
    match lang {
        UiLanguage::EnUs => "No optimization profile selected for Steam Auto-Optimization.",
        UiLanguage::RuRu => "Не выбран профиль оптимизации для автооптимизации Steam.",
        UiLanguage::PtBr => "Nenhum perfil de otimização selecionado para auto-otimização Steam.",
    }
}

pub fn steam_auto_cancelled(lang: UiLanguage) -> &'static str {
    match lang {
        UiLanguage::EnUs => "Steam Auto-Optimization cancelled by user. Changes reverted.",
        UiLanguage::RuRu => "Автооптимизация Steam отменена пользователем. Изменения отменены.",
        UiLanguage::PtBr => "Auto-otimização Steam cancelada pelo usuário. Alterações revertidas.",
    }
}

pub fn steam_auto_applying_process(lang: UiLanguage) -> &'static str {
    match lang {
        UiLanguage::EnUs => "Applying priority and affinity to CS2 process...",
        UiLanguage::RuRu => "Применение приоритета и привязки к процессу CS2...",
        UiLanguage::PtBr => "Aplicando prioridade e afinidade no processo CS2...",
    }
}

pub fn steam_auto_done_status(lang: UiLanguage, profile_label: &str) -> String {
    match lang {
        UiLanguage::EnUs => {
            format!("CS2 optimized with profile '{profile_label}'! Waiting for game focus...")
        }
        UiLanguage::RuRu => {
            format!("CS2 оптимизирован с профилем '{profile_label}'! Ожидание фокуса игры...")
        }
        UiLanguage::PtBr => {
            format!("CS2 otimizado com o perfil '{profile_label}'! Aguardando foco do jogo...")
        }
    }
}

pub fn steam_auto_closed_status(lang: UiLanguage, pid: u32) -> String {
    match lang {
        UiLanguage::EnUs => format!("CS2 closed (PID: {pid}). Monitoring active."),
        UiLanguage::RuRu => format!("CS2 закрыт (PID: {pid}). Мониторинг активен."),
        UiLanguage::PtBr => format!("CS2 encerrado (PID: {pid}). Monitoramento ativo."),
    }
}

pub fn preset_selected_ok(lang: UiLanguage, preset_name: &str) -> String {
    match lang {
        UiLanguage::EnUs => format!("Profile '{preset_name}' selected and loaded successfully."),
        UiLanguage::RuRu => format!("Профиль «{preset_name}» выбран и успешно загружен."),
        UiLanguage::PtBr => format!("Perfil '{preset_name}' selecionado e carregado com sucesso."),
    }
}

pub fn preset_load_err(
    lang: UiLanguage,
    preset_name: &str,
    err: &dyn std::fmt::Display,
) -> String {
    match lang {
        UiLanguage::EnUs => format!("Error loading profile '{preset_name}': {err}"),
        UiLanguage::RuRu => format!("Ошибка загрузки профиля «{preset_name}»: {err}"),
        UiLanguage::PtBr => format!("Erro ao carregar perfil '{preset_name}': {err}"),
    }
}

pub fn profile_validation_error(lang: UiLanguage, raw_err: &str) -> String {
    if lang == UiLanguage::PtBr {
        return raw_err.to_string();
    }
    if raw_err.contains("não pode ser vazio") {
        return match lang {
            UiLanguage::EnUs => "Profile name cannot be empty.".to_string(),
            UiLanguage::RuRu => "Имя профиля не может быть пустым.".to_string(),
            UiLanguage::PtBr => raw_err.to_string(),
        };
    }
    if raw_err.contains("caracteres proibidos") {
        return match lang {
            UiLanguage::EnUs => "The name contains characters prohibited by the operating system.".to_string(),
            UiLanguage::RuRu => "Имя содержит символы, запрещённые операционной системой.".to_string(),
            UiLanguage::PtBr => raw_err.to_string(),
        };
    }
    if raw_err.contains("reservado") {
        return match lang {
            UiLanguage::EnUs => "File name reserved by the operating system.".to_string(),
            UiLanguage::RuRu => "Имя файла зарезервировано операционной системой.".to_string(),
            UiLanguage::PtBr => raw_err.to_string(),
        };
    }
    raw_err.to_string()
}

pub fn profile_created_ok(lang: UiLanguage, name: &str) -> String {
    match lang {
        UiLanguage::EnUs => format!("Profile '{name}' created and selected successfully!"),
        UiLanguage::RuRu => format!("Профиль «{name}» успешно создан и выбран!"),
        UiLanguage::PtBr => format!("Perfil '{name}' criado e selecionado com sucesso!"),
    }
}

pub fn profile_save_err(lang: UiLanguage, err: &dyn std::fmt::Display) -> String {
    match lang {
        UiLanguage::EnUs => format!("Failed to save file: {err}"),
        UiLanguage::RuRu => format!("Не удалось сохранить файл: {err}"),
        UiLanguage::PtBr => format!("Falha ao salvar arquivo: {err}"),
    }
}

pub fn launch_args_saved(lang: UiLanguage, file_stem: &str) -> String {
    match lang {
        UiLanguage::EnUs => format!("Launch parameters saved to profile '{file_stem}'."),
        UiLanguage::RuRu => format!("Параметры запуска сохранены в профиль «{file_stem}»."),
        UiLanguage::PtBr => {
            format!("Parâmetros de inicialização salvos no perfil '{file_stem}'.")
        }
    }
}

pub fn launch_args_save_err(lang: UiLanguage, err: &dyn std::fmt::Display) -> String {
    match lang {
        UiLanguage::EnUs => format!("Failed to save parameters: {err}"),
        UiLanguage::RuRu => format!("Не удалось сохранить параметры: {err}"),
        UiLanguage::PtBr => format!("Falha ao salvar parâmetros: {err}"),
    }
}

pub fn preferred_cfg_selected(lang: UiLanguage, cfg_file: &str, profile_name: &str) -> String {
    match lang {
        UiLanguage::EnUs => {
            format!("Preferred CFG '{cfg_file}' added to profile '{profile_name}' (+exec {cfg_file}).")
        }
        UiLanguage::RuRu => {
            format!("Предпочитаемый CFG «{cfg_file}» добавлен в профиль «{profile_name}» (+exec {cfg_file}).")
        }
        UiLanguage::PtBr => {
            format!("CFG preferida '{cfg_file}' adicionada ao perfil '{profile_name}' (+exec {cfg_file}).")
        }
    }
}

pub fn preferred_cfg_cleared(lang: UiLanguage, profile_name: &str) -> String {
    match lang {
        UiLanguage::EnUs => {
            format!("Preferred CFG removed from profile '{profile_name}' launch parameters.")
        }
        UiLanguage::RuRu => {
            format!("Предпочитаемый CFG удалён из параметров запуска профиля «{profile_name}».")
        }
        UiLanguage::PtBr => {
            format!("CFG preferida removida dos parâmetros do perfil '{profile_name}'.")
        }
    }
}

pub fn preferred_cfg_save_err(lang: UiLanguage, err: &dyn std::fmt::Display) -> String {
    match lang {
        UiLanguage::EnUs => format!("Failed to save preferred CFG: {err}"),
        UiLanguage::RuRu => format!("Не удалось сохранить предпочитаемый CFG: {err}"),
        UiLanguage::PtBr => format!("Falha ao salvar CFG preferida: {err}"),
    }
}

pub fn profile_deleted_empty(lang: UiLanguage, name: &str) -> String {
    match lang {
        UiLanguage::EnUs => format!("Profile '{name}' deleted successfully. No profiles remaining."),
        UiLanguage::RuRu => format!("Профиль «{name}» удалён. Других профилей нет."),
        UiLanguage::PtBr => {
            format!("Perfil '{name}' excluído com sucesso. Nenhum perfil restante.")
        }
    }
}

pub fn profile_deleted_switched(lang: UiLanguage, name: &str, next: &str) -> String {
    match lang {
        UiLanguage::EnUs => {
            format!("Profile '{name}' deleted. Active profile switched to '{next}'.")
        }
        UiLanguage::RuRu => {
            format!("Профиль «{name}» удалён. Активный профиль переключён на «{next}».")
        }
        UiLanguage::PtBr => {
            format!("Perfil '{name}' excluído. Perfil ativo alternado para '{next}'.")
        }
    }
}

pub fn profile_deleted_ok(lang: UiLanguage, name: &str) -> String {
    match lang {
        UiLanguage::EnUs => format!("Profile '{name}' deleted successfully."),
        UiLanguage::RuRu => format!("Профиль «{name}» успешно удалён."),
        UiLanguage::PtBr => format!("Perfil '{name}' excluído com sucesso."),
    }
}

pub fn profile_delete_err(
    lang: UiLanguage,
    name: &str,
    err: &dyn std::fmt::Display,
) -> String {
    match lang {
        UiLanguage::EnUs => format!("Error deleting profile '{name}': {err}"),
        UiLanguage::RuRu => format!("Ошибка удаления профиля «{name}»: {err}"),
        UiLanguage::PtBr => format!("Erro ao excluir perfil '{name}': {err}"),
    }
}

pub fn card_action_status(lang: UiLanguage, module_id: &str) -> &'static str {
    match (lang, module_id) {
        (UiLanguage::EnUs, "custom_optimization") => "Opening module: Custom Optimization",
        (UiLanguage::EnUs, "pro_cfg") => "Opening module: Pro .cfg Catalog",
        (UiLanguage::EnUs, "sensitivity_converter") => "Opening module: Sensitivity Converter",
        (UiLanguage::EnUs, "clips_recorder") => "Opening module: Clip Recorder",
        (UiLanguage::EnUs, "binds") => "Opening module: Bind Creator & Manager",
        (UiLanguage::EnUs, "crosshair_creator") => "Opening module: CS2 Crosshair Creator",
        (UiLanguage::EnUs, "workshop_maps") => "Opening module: CS2 Workshop Maps",
        (UiLanguage::EnUs, "benchmark") => "Opening module: Benchmark & Performance Analysis",
        (UiLanguage::EnUs, "about") => "Opening module: About CounterRush",
        (UiLanguage::EnUs, _) => "Module selected",

        (UiLanguage::RuRu, "custom_optimization") => "Открытие модуля: Пользовательская оптимизация",
        (UiLanguage::RuRu, "pro_cfg") => "Открытие модуля: Каталог про .cfg",
        (UiLanguage::RuRu, "sensitivity_converter") => "Открытие модуля: Конвертер чувствительности",
        (UiLanguage::RuRu, "clips_recorder") => "Открытие модуля: Запись клипов",
        (UiLanguage::RuRu, "binds") => "Открытие модуля: Генератор и менеджер биндов",
        (UiLanguage::RuRu, "crosshair_creator") => "Открытие модуля: Создатель прицела CS2",
        (UiLanguage::RuRu, "workshop_maps") => "Открытие модуля: Карты мастерской CS2",
        (UiLanguage::RuRu, "benchmark") => "Открытие модуля: Бенчмарк и анализ производительности",
        (UiLanguage::RuRu, "about") => "Открытие модуля: О CounterRush",
        (UiLanguage::RuRu, _) => "Модуль выбран",

        (_, "custom_optimization") => "Acessando módulo: Otimização Personalizada",
        (_, "pro_cfg") => "Acessando módulo: Catálogo de .cfg Profissionais",
        (_, "sensitivity_converter") => "Acessando módulo: Conversor de Sensibilidade",
        (_, "clips_recorder") => "Acessando módulo: Gravador de Clips",
        (_, "binds") => "Acessando módulo: Criador e Gerenciador de Binds",
        (_, "crosshair_creator") => "Acessando módulo: Criador de Mira CS2",
        (_, "workshop_maps") => "Acessando módulo: Mapas da Oficina CS2",
        (_, "benchmark") => "Acessando módulo: Benchmark e Análise de Desempenho",
        (_, "about") => "Acessando módulo: Sobre o CounterRush",
        _ => "Módulo selecionado",
    }
}

pub fn language_changed_status(lang: UiLanguage, code: &str) -> String {
    match lang {
        UiLanguage::EnUs => format!("Language changed to '{code}'."),
        UiLanguage::RuRu => format!("Язык изменен на '{code}'."),
        UiLanguage::PtBr => format!("Idioma alterado para '{code}'."),
    }
}

pub const REPOSITORY_URL: &str = "https://github.com/ThainanViniciusKatchan/CounterRush";

pub fn clipboard_err_prefix(lang: UiLanguage) -> &'static str {
    match lang {
        UiLanguage::EnUs => "Error accessing clipboard",
        UiLanguage::RuRu => "Ошибка доступа к буферу обмена",
        UiLanguage::PtBr => "Erro ao acessar clipboard",
    }
}

pub fn clipboard_copied_ok(lang: UiLanguage) -> &'static str {
    match lang {
        UiLanguage::EnUs => "Share link copied successfully.",
        UiLanguage::RuRu => "Ссылка для обмена успешно скопирована.",
        UiLanguage::PtBr => "Link para compartilhamento copiado com sucesso.",
    }
}

pub fn open_url_err_prefix(lang: UiLanguage) -> &'static str {
    match lang {
        UiLanguage::EnUs => "Error opening link",
        UiLanguage::RuRu => "Ошибка при открытии ссылки",
        UiLanguage::PtBr => "Erro ao abrir link",
    }
}

pub fn startup_toggled_status(
    lang: UiLanguage,
    enabled: bool,
    prev_steam_auto: bool,
) -> &'static str {
    match (lang, enabled, prev_steam_auto) {
        (UiLanguage::EnUs, true, _) => "Start with Windows enabled (Highest privileges).",
        (UiLanguage::EnUs, false, true) => {
            "Start with Windows and Steam Auto-Optimization disabled."
        }
        (UiLanguage::EnUs, false, false) => "Start with Windows disabled.",
        (UiLanguage::RuRu, true, _) => "Автозапуск с Windows включен (Наивысшие права).",
        (UiLanguage::RuRu, false, true) => {
            "Автозапуск с Windows и автооптимизация Steam отключены."
        }
        (UiLanguage::RuRu, false, false) => "Автозапуск с Windows отключен.",
        (UiLanguage::PtBr, true, _) => {
            "Inicialização com o Windows ativada com privilégios máximos."
        }
        (UiLanguage::PtBr, false, true) => {
            "Inicialização com o Windows e Auto-Otimização Steam desativadas."
        }
        (UiLanguage::PtBr, false, false) => "Inicialização com o Windows desativada.",
    }
}

pub fn startup_toggled_err_prefix(lang: UiLanguage) -> &'static str {
    match lang {
        UiLanguage::EnUs => "Failed to configure Windows startup",
        UiLanguage::RuRu => "Ошибка настройки автозапуска Windows",
        UiLanguage::PtBr => "Falha ao configurar inicialização com o Windows",
    }
}

pub fn steam_auto_toggled_status(lang: UiLanguage, enabled: bool) -> &'static str {
    match (lang, enabled) {
        (UiLanguage::EnUs, true) => "Steam Auto-Optimization and Startup enabled.",
        (UiLanguage::EnUs, false) => "Steam Auto-Optimization disabled.",
        (UiLanguage::RuRu, true) => "Автооптимизация Steam и автозапуск включены.",
        (UiLanguage::RuRu, false) => "Автооптимизация Steam отключена.",
        (UiLanguage::PtBr, true) => {
            "Auto-Otimização Steam e Inicialização com o Windows ativadas."
        }
        (UiLanguage::PtBr, false) => "Auto-Otimização Steam desativada.",
    }
}

pub fn steam_auto_toggled_err_prefix(lang: UiLanguage) -> &'static str {
    match lang {
        UiLanguage::EnUs => "Failed to configure Steam Auto-Optimization",
        UiLanguage::RuRu => "Ошибка настройки автооптимизации Steam",
        UiLanguage::PtBr => "Falha ao configurar Auto-Otimização Steam",
    }
}

// =============================================================================
// Mensagens dinâmicas da página Gerenciador de Binds (ui/src/binds.rs)
// =============================================================================

pub fn binds_default_status(lang: UiLanguage) -> &'static str {
    match lang {
        UiLanguage::EnUs => {
            "Select or type a .cfg file, capture a key, and check the desired commands."
        }
        UiLanguage::RuRu => {
            "Выберите или введите файл .cfg, назначьте клавишу и отметьте нужные команды."
        }
        UiLanguage::PtBr => {
            "Selecione ou digite um arquivo .cfg, capture uma tecla e marque os comandos desejados."
        }
    }
}

pub fn binds_save_mode_badge(lang: UiLanguage, mode: BindSaveModeKind) -> &'static str {
    match (lang, mode) {
        (UiLanguage::EnUs, BindSaveModeKind::NewFile) => "NEW FILE",
        (UiLanguage::EnUs, BindSaveModeKind::EnterName) => "ENTER NAME",
        (UiLanguage::EnUs, BindSaveModeKind::UpdateCurrent) => "UPDATE CURRENT",
        (UiLanguage::EnUs, BindSaveModeKind::CreateNew) => "CREATE NEW",
        (UiLanguage::EnUs, BindSaveModeKind::InvalidName) => "INVALID NAME",

        (UiLanguage::RuRu, BindSaveModeKind::NewFile) => "НОВЫЙ ФАЙЛ",
        (UiLanguage::RuRu, BindSaveModeKind::EnterName) => "ВВЕДИТЕ ИМЯ",
        (UiLanguage::RuRu, BindSaveModeKind::UpdateCurrent) => "ОБНОВИТЬ ТЕКУЩИЙ",
        (UiLanguage::RuRu, BindSaveModeKind::CreateNew) => "СОЗДАТЬ НОВЫЙ",
        (UiLanguage::RuRu, BindSaveModeKind::InvalidName) => "НЕВЕРНОЕ ИМЯ",

        (UiLanguage::PtBr, BindSaveModeKind::NewFile) => "NOVO ARQUIVO",
        (UiLanguage::PtBr, BindSaveModeKind::EnterName) => "DIGITE O NOME",
        (UiLanguage::PtBr, BindSaveModeKind::UpdateCurrent) => "ATUALIZAR ATUAL",
        (UiLanguage::PtBr, BindSaveModeKind::CreateNew) => "CRIAR NOVO",
        (UiLanguage::PtBr, BindSaveModeKind::InvalidName) => "NOME INVÁLIDO",
    }
}

pub fn binds_err_missing_file(lang: UiLanguage) -> &'static str {
    match lang {
        UiLanguage::EnUs => "Enter a .cfg file name or select an existing file.",
        UiLanguage::RuRu => "Введите имя файла .cfg или выберите существующий файл.",
        UiLanguage::PtBr => {
            "Informe um nome para o arquivo .cfg ou selecione um arquivo existente."
        }
    }
}

pub fn binds_err_missing_key(lang: UiLanguage) -> &'static str {
    match lang {
        UiLanguage::EnUs => "Click the key field and press the desired key before saving.",
        UiLanguage::RuRu => "Нажмите на поле клавиши и задайте нужную клавишу перед сохранением.",
        UiLanguage::PtBr => {
            "Clique no campo de tecla e pressione a tecla desejada antes de salvar."
        }
    }
}

pub fn binds_err_no_commands(lang: UiLanguage) -> &'static str {
    match lang {
        UiLanguage::EnUs => "Check at least one command in the list below to save.",
        UiLanguage::RuRu => "Отметьте хотя бы одну команду в списке ниже для сохранения.",
        UiLanguage::PtBr => "Marque ao menos um comando na listagem abaixo para salvar.",
    }
}

pub fn binds_err_invalid_file(lang: UiLanguage, err: &dyn std::fmt::Display) -> String {
    let raw = err.to_string();
    if lang == UiLanguage::PtBr {
        return format!("Nome de arquivo inválido: {raw}");
    }
    let translated = if raw.contains("não pode ser vazio") {
        match lang {
            UiLanguage::EnUs => "Configuration file name cannot be empty.".to_string(),
            UiLanguage::RuRu => "Имя файла конфигурации не может быть пустым.".to_string(),
            UiLanguage::PtBr => raw,
        }
    } else if raw.contains("referências de caminho") {
        match lang {
            UiLanguage::EnUs => {
                "Configuration file name cannot contain path references ('..').".to_string()
            }
            UiLanguage::RuRu => {
                "Имя файла конфигурации не может содержать ссылки на путь ('..').".to_string()
            }
            UiLanguage::PtBr => raw,
        }
    } else if raw.contains("terminar com ponto ou espaço") {
        match lang {
            UiLanguage::EnUs => {
                "Configuration file name cannot end with a dot or space.".to_string()
            }
            UiLanguage::RuRu => {
                "Имя файла конфигурации не может заканчиваться точкой или пробелом.".to_string()
            }
            UiLanguage::PtBr => raw,
        }
    } else if raw.contains("caracteres proibidos") {
        match lang {
            UiLanguage::EnUs => {
                "File name contains characters prohibited by the operating system.".to_string()
            }
            UiLanguage::RuRu => {
                "Имя файла содержит символы, запрещённые операционной системой.".to_string()
            }
            UiLanguage::PtBr => raw,
        }
    } else if raw.contains("reservado") {
        match lang {
            UiLanguage::EnUs => "File name reserved by the operating system.".to_string(),
            UiLanguage::RuRu => "Имя файла зарезервировано операционной системой.".to_string(),
            UiLanguage::PtBr => raw,
        }
    } else {
        raw
    };

    match lang {
        UiLanguage::EnUs => format!("Invalid file name: {translated}"),
        UiLanguage::RuRu => format!("Неверное имя файла: {translated}"),
        UiLanguage::PtBr => format!("Nome de arquivo inválido: {translated}"),
    }
}

pub fn binds_err_invalid_commands(lang: UiLanguage, err: &dyn std::fmt::Display) -> String {
    match lang {
        UiLanguage::EnUs => format!("Error in checked commands: {err}"),
        UiLanguage::RuRu => format!("Ошибка в отмеченных командах: {err}"),
        UiLanguage::PtBr => format!("Erro nos comandos marcados: {err}"),
    }
}

pub fn binds_conflict_message(
    lang: UiLanguage,
    key: &str,
    existing_cmd: &str,
    file_name: &str,
    unified_cmd: &str,
) -> String {
    match lang {
        UiLanguage::EnUs => format!(
            "Key '{key}' is already bound to \"{existing_cmd}\" in '{file_name}'. Replace with \"{unified_cmd}\" or merge with the existing bind?"
        ),
        UiLanguage::RuRu => format!(
            "Клавиша '{key}' уже назначена на \"{existing_cmd}\" в '{file_name}'. Заменить на \"{unified_cmd}\" или объединить с существующим биндом?"
        ),
        UiLanguage::PtBr => format!(
            "A tecla '{key}' já possui a bind \"{existing_cmd}\" em '{file_name}'. Deseja substituir por \"{unified_cmd}\" ou somar com a bind existente?"
        ),
    }
}

pub fn binds_conflict_status(lang: UiLanguage) -> &'static str {
    match lang {
        UiLanguage::EnUs => "Key is already bound. Choose Merge or Replace above.",
        UiLanguage::RuRu => "Клавиша уже назначена. Выберите «Добавить» или «Заменить» выше.",
        UiLanguage::PtBr => "A tecla já está associada. Escolha acima entre Somar ou Substituir.",
    }
}

fn translate_cs2_sync_warning(lang: UiLanguage, warn: &str) -> String {
    if lang == UiLanguage::PtBr {
        return warn.to_string();
    }
    const PREFIX: &str = "Salvo em config\\cfg (sem acesso ao diretório global do CS2: ";
    if let Some(rest) = warn.strip_prefix(PREFIX) {
        let detail = rest.strip_suffix(')').unwrap_or(rest);
        return match lang {
            UiLanguage::EnUs => {
                format!("Saved to config\\cfg (no access to CS2 global folder: {detail})")
            }
            UiLanguage::RuRu => {
                format!("Сохранено в config\\cfg (нет доступа к общей папке CS2: {detail})")
            }
            UiLanguage::PtBr => warn.to_string(),
        };
    }
    warn.to_string()
}

pub fn binds_saved_created(
    lang: UiLanguage,
    file_name: &str,
    bind_line: &str,
    cs2_warning: Option<&str>,
) -> String {
    match (lang, cs2_warning) {
        (UiLanguage::EnUs, None) => {
            format!("New file '{file_name}' created with {bind_line} (local + CS2).")
        }
        (UiLanguage::EnUs, Some(warn)) => {
            let w = translate_cs2_sync_warning(lang, warn);
            format!("New file '{file_name}' created with {bind_line}. {w}")
        }
        (UiLanguage::RuRu, None) => {
            format!("Создан новый файл '{file_name}': {bind_line} (локально + CS2).")
        }
        (UiLanguage::RuRu, Some(warn)) => {
            let w = translate_cs2_sync_warning(lang, warn);
            format!("Создан новый файл '{file_name}': {bind_line}. {w}")
        }
        (UiLanguage::PtBr, None) => {
            format!("Novo arquivo '{file_name}' criado com {bind_line} (local + CS2).")
        }
        (UiLanguage::PtBr, Some(warn)) => {
            format!("Novo arquivo '{file_name}' criado com {bind_line}. {warn}")
        }
    }
}

pub fn binds_saved_updated(
    lang: UiLanguage,
    verb: BindUpdateVerb,
    file_name: &str,
    bind_line: &str,
    cs2_warning: Option<&str>,
) -> String {
    let verb_str = match (lang, verb) {
        (UiLanguage::EnUs, BindUpdateVerb::NewFileSaved) => "New file saved",
        (UiLanguage::EnUs, BindUpdateVerb::BindReplaced) => "Bind replaced",
        (UiLanguage::EnUs, BindUpdateVerb::BindMerged) => "Bind merged",
        (UiLanguage::EnUs, BindUpdateVerb::FileUpdated) => "File updated",

        (UiLanguage::RuRu, BindUpdateVerb::NewFileSaved) => "Новый файл сохранён",
        (UiLanguage::RuRu, BindUpdateVerb::BindReplaced) => "Бинд заменён",
        (UiLanguage::RuRu, BindUpdateVerb::BindMerged) => "Бинд объединён",
        (UiLanguage::RuRu, BindUpdateVerb::FileUpdated) => "Файл обновлён",

        (UiLanguage::PtBr, BindUpdateVerb::NewFileSaved) => "Novo arquivo salvo",
        (UiLanguage::PtBr, BindUpdateVerb::BindReplaced) => "Bind substituída",
        (UiLanguage::PtBr, BindUpdateVerb::BindMerged) => "Bind somada",
        (UiLanguage::PtBr, BindUpdateVerb::FileUpdated) => "Arquivo atualizado",
    };

    match (lang, cs2_warning) {
        (UiLanguage::EnUs, None) => format!("{verb_str} in '{file_name}': {bind_line} (local + CS2)."),
        (UiLanguage::EnUs, Some(warn)) => {
            let w = translate_cs2_sync_warning(lang, warn);
            format!("{verb_str} in '{file_name}': {bind_line}. {w}")
        }
        (UiLanguage::RuRu, None) => {
            format!("{verb_str} в '{file_name}': {bind_line} (локально + CS2).")
        }
        (UiLanguage::RuRu, Some(warn)) => {
            let w = translate_cs2_sync_warning(lang, warn);
            format!("{verb_str} в '{file_name}': {bind_line}. {w}")
        }
        (UiLanguage::PtBr, None) => format!("{verb_str} em '{file_name}': {bind_line} (local + CS2)."),
        (UiLanguage::PtBr, Some(warn)) => format!("{verb_str} em '{file_name}': {bind_line}. {warn}"),
    }
}

pub fn binds_saved_cancelled(lang: UiLanguage, key: &str, path: &dyn std::fmt::Display) -> String {
    match lang {
        UiLanguage::EnUs => format!("Operation cancelled for key '{key}' in '{path}'."),
        UiLanguage::RuRu => format!("Операция отменена для клавиши '{key}' в '{path}'."),
        UiLanguage::PtBr => format!("Operação cancelada para tecla '{key}' em '{path}'."),
    }
}

pub fn binds_saved_restored(lang: UiLanguage, file_name: &str) -> String {
    match lang {
        UiLanguage::EnUs => format!("Backup of '{file_name}' restored."),
        UiLanguage::RuRu => format!("Резервная копия '{file_name}' восстановлена."),
        UiLanguage::PtBr => format!("Backup de '{file_name}' restaurado."),
    }
}

pub fn binds_save_err(lang: UiLanguage, err: &dyn std::fmt::Display) -> String {
    match lang {
        UiLanguage::EnUs => format!("Error saving bind: {err}"),
        UiLanguage::RuRu => format!("Ошибка сохранения бинда: {err}"),
        UiLanguage::PtBr => format!("Erro ao salvar bind: {err}"),
    }
}

pub fn binds_selection_cleared(lang: UiLanguage) -> &'static str {
    match lang {
        UiLanguage::EnUs => {
            "Selection cleared. Type a name in the file field to create a new .cfg."
        }
        UiLanguage::RuRu => {
            "Выбор сброшен. Введите имя в поле файла, чтобы создать новый .cfg."
        }
        UiLanguage::PtBr => {
            "Seleção limpa. Digite um nome no campo de arquivo para criar um novo .cfg."
        }
    }
}

pub fn binds_file_loaded(lang: UiLanguage, selected: &str) -> String {
    match lang {
        UiLanguage::EnUs => format!(
            "File '{selected}' loaded. Keep the name to update or change it to create a new file."
        ),
        UiLanguage::RuRu => format!(
            "Файл '{selected}' загружен. Оставьте имя для обновления или измените его, чтобы создать новый."
        ),
        UiLanguage::PtBr => format!(
            "Arquivo '{selected}' carregado. Mantenha o nome para atualizar ou altere para criar um novo arquivo."
        ),
    }
}

pub fn binds_key_removed(lang: UiLanguage) -> &'static str {
    match lang {
        UiLanguage::EnUs => "Key cleared. Click the field to capture another.",
        UiLanguage::RuRu => "Клавиша сброшена. Нажмите на поле, чтобы задать другую.",
        UiLanguage::PtBr => "Tecla removida. Clique no campo para capturar outra.",
    }
}

pub fn binds_key_captured(lang: UiLanguage, captured: &str) -> String {
    match lang {
        UiLanguage::EnUs => {
            format!("Key '{captured}' bound. Check the commands and click Save Bind.")
        }
        UiLanguage::RuRu => {
            format!("Клавиша '{captured}' выбрана. Отметьте команды и нажмите «Сохранить бинд».")
        }
        UiLanguage::PtBr => {
            format!("Tecla '{captured}' associada. Marque os comandos e clique em Salvar Bind.")
        }
    }
}

pub fn binds_commands_cleared(lang: UiLanguage) -> &'static str {
    match lang {
        UiLanguage::EnUs => "Command selection cleared.",
        UiLanguage::RuRu => "Выбор команд очищен.",
        UiLanguage::PtBr => "Seleção de comandos limpa.",
    }
}

pub fn binds_overwrite_cancelled(lang: UiLanguage) -> &'static str {
    match lang {
        UiLanguage::EnUs => "Replacement cancelled. No changes were written to disk.",
        UiLanguage::RuRu => "Замена отменена. Изменения не записаны в файл.",
        UiLanguage::PtBr => "Substituição cancelada. Nenhuma alteração foi gravada no arquivo.",
    }
}

pub fn binds_essential_key_captured_warning(
    lang: UiLanguage,
    key: &str,
    default_cmd: &str,
) -> String {
    match lang {
        UiLanguage::EnUs => {
            format!("Warning: key '{key}' ({default_cmd}) is essential for CS2 gameplay.")
        }
        UiLanguage::RuRu => format!(
            "Внимание: клавиша '{key}' ({default_cmd}) критически важна для геймплея CS2."
        ),
        UiLanguage::PtBr => {
            format!("Atenção: a tecla '{key}' ({default_cmd}) é essencial para a jogabilidade do CS2.")
        }
    }
}

pub fn binds_essential_key_prompt(lang: UiLanguage, key: &str, default_cmd: &str) -> String {
    match lang {
        UiLanguage::EnUs => format!(
            "Key '{key}' (default command \"{default_cmd}\") is essential for CS2 gameplay. Binding another command to it may disrupt core game controls. Do you want to save anyway?"
        ),
        UiLanguage::RuRu => format!(
            "Клавиша '{key}' (команда по умолчанию \"{default_cmd}\") критически важна для геймплея CS2. Назначение другого бинда может нарушить базовое управление игрой. Сохранить всё равно?"
        ),
        UiLanguage::PtBr => format!(
            "A tecla '{key}' (comando padrão \"{default_cmd}\") é essencial para a jogabilidade do CS2. Associar outra bind a ela pode atrapalhar os controles básicos do jogo. Deseja salvar mesmo assim?"
        ),
    }
}

pub fn binds_essential_key_status(lang: UiLanguage) -> &'static str {
    match lang {
        UiLanguage::EnUs => {
            "The selected key is essential for gameplay. Confirm above or choose another key."
        }
        UiLanguage::RuRu => {
            "Выбранная клавиша важна для геймплея. Подтвердите выше или выберите другую клавишу."
        }
        UiLanguage::PtBr => {
            "A tecla selecionada é essencial para a jogabilidade. Confirme acima ou escolha outra tecla."
        }
    }
}

pub fn binds_essential_key_cancelled(lang: UiLanguage) -> &'static str {
    match lang {
        UiLanguage::EnUs => "Change to essential key cancelled. Choose another key to continue.",
        UiLanguage::RuRu => "Изменение важной клавиши отменено. Выберите другую клавишу для продолжения.",
        UiLanguage::PtBr => "Alteração em tecla essencial cancelada. Escolha outra tecla para continuar.",
    }
}

pub fn binds_unbind_hint_both(lang: UiLanguage) -> &'static str {
    match lang {
        UiLanguage::EnUs => "Select the .cfg file (1) and capture the desired key (2) to remove the bind.",
        UiLanguage::RuRu => "Выберите файл .cfg (1) и задайте нужную клавишу (2), чтобы удалить бинд.",
        UiLanguage::PtBr => "Selecione o arquivo .cfg (1) e capture a tecla desejada (2) para remover a bind.",
    }
}

pub fn binds_unbind_hint_missing_file(lang: UiLanguage, key: &str) -> String {
    match lang {
        UiLanguage::EnUs => format!("Key '{key}' selected. Select or type the .cfg file (1) to apply unbind."),
        UiLanguage::RuRu => format!("Клавиша '{key}' выбрана. Выберите или введите файл .cfg (1) для unbind."),
        UiLanguage::PtBr => format!("Tecla '{key}' selecionada. Selecione ou digite o arquivo .cfg (1) para aplicar o unbind."),
    }
}

pub fn binds_unbind_hint_missing_key(lang: UiLanguage, file_name: &str) -> String {
    match lang {
        UiLanguage::EnUs => format!("File '{file_name}' ready. Capture the key (2) whose bind will be removed."),
        UiLanguage::RuRu => format!("Файл '{file_name}' готов. Задайте клавишу (2), бинд которой нужно удалить."),
        UiLanguage::PtBr => format!("Arquivo '{file_name}' pronto. Capture a tecla (2) cuja bind será removida."),
    }
}

pub fn binds_unbind_hint_found_existing(
    lang: UiLanguage,
    file_name: &str,
    existing_cmd: &str,
    key: &str,
) -> String {
    match lang {
        UiLanguage::EnUs => format!(
            "Active bind found in '{file_name}': \"{existing_cmd}\" on key '{key}'. Click Remove Bind to save unbind."
        ),
        UiLanguage::RuRu => format!(
            "Найден активный бинд в '{file_name}': \"{existing_cmd}\" на клавише '{key}'. Нажмите «Удалить бинд» для сохранения unbind."
        ),
        UiLanguage::PtBr => format!(
            "Bind ativa encontrada em '{file_name}': \"{existing_cmd}\" na tecla '{key}'. Clique em Remover Bind para gravar unbind."
        ),
    }
}

pub fn binds_unbind_hint_ready(lang: UiLanguage, file_name: &str, key: &str) -> String {
    match lang {
        UiLanguage::EnUs => format!(
            "Ready to write unbind \"{key}\" in '{file_name}' (local + CS2) to clear the key in CS2."
        ),
        UiLanguage::RuRu => format!(
            "Готово к записи unbind \"{key}\" в '{file_name}' (локально + CS2) для очистки клавиши в CS2."
        ),
        UiLanguage::PtBr => format!(
            "Pronto para gravar unbind \"{key}\" em '{file_name}' (local + CS2) e limpar a tecla no CS2."
        ),
    }
}

pub fn binds_unbind_saved_created(
    lang: UiLanguage,
    file_name: &str,
    unbind_line: &str,
    cs2_warning: Option<&str>,
) -> String {
    match (lang, cs2_warning) {
        (UiLanguage::EnUs, None) => {
            format!("New file '{file_name}' created with {unbind_line} (local + CS2).")
        }
        (UiLanguage::EnUs, Some(warn)) => {
            let w = translate_cs2_sync_warning(lang, warn);
            format!("New file '{file_name}' created with {unbind_line}. {w}")
        }
        (UiLanguage::RuRu, None) => {
            format!("Создан новый файл '{file_name}': {unbind_line} (локально + CS2).")
        }
        (UiLanguage::RuRu, Some(warn)) => {
            let w = translate_cs2_sync_warning(lang, warn);
            format!("Создан новый файл '{file_name}': {unbind_line}. {w}")
        }
        (UiLanguage::PtBr, None) => {
            format!("Novo arquivo '{file_name}' criado com {unbind_line} (local + CS2).")
        }
        (UiLanguage::PtBr, Some(warn)) => {
            format!("Novo arquivo '{file_name}' criado com {unbind_line}. {warn}")
        }
    }
}

pub fn binds_unbind_saved_updated(
    lang: UiLanguage,
    removed_existing_bind: bool,
    file_name: &str,
    unbind_line: &str,
    cs2_warning: Option<&str>,
) -> String {
    let verb_str = match (lang, removed_existing_bind) {
        (UiLanguage::EnUs, true) => "Bind removed and unbind applied",
        (UiLanguage::EnUs, false) => "Unbind applied",
        (UiLanguage::RuRu, true) => "Бинд удалён и применён unbind",
        (UiLanguage::RuRu, false) => "Применён unbind",
        (UiLanguage::PtBr, true) => "Bind removida e unbind aplicado",
        (UiLanguage::PtBr, false) => "Unbind aplicado",
    };

    match (lang, cs2_warning) {
        (UiLanguage::EnUs, None) => {
            format!("{verb_str} in '{file_name}': {unbind_line} (local + CS2).")
        }
        (UiLanguage::EnUs, Some(warn)) => {
            let w = translate_cs2_sync_warning(lang, warn);
            format!("{verb_str} in '{file_name}': {unbind_line}. {w}")
        }
        (UiLanguage::RuRu, None) => {
            format!("{verb_str} в '{file_name}': {unbind_line} (локально + CS2).")
        }
        (UiLanguage::RuRu, Some(warn)) => {
            let w = translate_cs2_sync_warning(lang, warn);
            format!("{verb_str} в '{file_name}': {unbind_line}. {w}")
        }
        (UiLanguage::PtBr, None) => {
            format!("{verb_str} em '{file_name}': {unbind_line} (local + CS2).")
        }
        (UiLanguage::PtBr, Some(warn)) => {
            format!("{verb_str} em '{file_name}': {unbind_line}. {warn}")
        }
    }
}

pub fn binds_unbind_err(lang: UiLanguage, err: &dyn std::fmt::Display) -> String {
    match lang {
        UiLanguage::EnUs => format!("Error removing bind: {err}"),
        UiLanguage::RuRu => format!("Ошибка удаления бинда: {err}"),
        UiLanguage::PtBr => format!("Erro ao remover bind: {err}"),
    }
}

pub fn binds_restore_defaults_hint_missing_file(lang: UiLanguage) -> &'static str {
    match lang {
        UiLanguage::EnUs => {
            "Select or enter the .cfg file in field (1) to restore its binds to CS2 defaults."
        }
        UiLanguage::RuRu => {
            "Выберите или введите файл .cfg в поле (1), чтобы сбросить его бинды к стандартным CS2."
        }
        UiLanguage::PtBr => {
            "Selecione ou informe o arquivo .cfg no campo (1) para restaurar suas binds ao padrão do CS2."
        }
    }
}

pub fn binds_restore_defaults_hint_ready(lang: UiLanguage, file_name: &str) -> String {
    match lang {
        UiLanguage::EnUs => format!(
            "Replaces all custom binds in '{file_name}' with official CS2 defaults (automatic backup saved in config\\cfg\\bkp)."
        ),
        UiLanguage::RuRu => format!(
            "Заменит все пользовательские бинды в '{file_name}' стандартными настройками CS2 (резервная копия в config\\cfg\\bkp)."
        ),
        UiLanguage::PtBr => format!(
            "Substituirá todas as binds personalizadas de '{file_name}' pelo padrão oficial do CS2 (backup automático salvo em config\\cfg\\bkp)."
        ),
    }
}

pub fn binds_restore_defaults_done(
    lang: UiLanguage,
    file_name: &str,
    cs2_warning: Option<&str>,
) -> String {
    match (lang, cs2_warning) {
        (UiLanguage::EnUs, None) => {
            format!("CS2 default binds restored in '{file_name}' (local + CS2).")
        }
        (UiLanguage::EnUs, Some(warn)) => {
            let w = translate_cs2_sync_warning(lang, warn);
            format!("CS2 default binds restored in '{file_name}'. {w}")
        }
        (UiLanguage::RuRu, None) => {
            format!("Стандартные бинды CS2 восстановлены в '{file_name}' (локально + CS2).")
        }
        (UiLanguage::RuRu, Some(warn)) => {
            let w = translate_cs2_sync_warning(lang, warn);
            format!("Стандартные бинды CS2 восстановлены в '{file_name}'. {w}")
        }
        (UiLanguage::PtBr, None) => {
            format!("Binds padrão do CS2 restauradas em '{file_name}' (local + CS2).")
        }
        (UiLanguage::PtBr, Some(warn)) => {
            format!("Binds padrão do CS2 restauradas em '{file_name}'. {warn}")
        }
    }
}

pub fn binds_restore_defaults_err(lang: UiLanguage, err: &dyn std::fmt::Display) -> String {
    match lang {
        UiLanguage::EnUs => format!("Error restoring default binds: {err}"),
        UiLanguage::RuRu => format!("Ошибка сброса биндов по умолчанию: {err}"),
        UiLanguage::PtBr => format!("Erro ao restaurar binds padrão: {err}"),
    }
}

pub fn binds_delete_cfg_confirm(lang: UiLanguage, file_name: &str) -> String {
    match lang {
        UiLanguage::EnUs => format!(
            "Do you really want to delete '{file_name}'? It will be removed from the local folder and the CS2 directory."
        ),
        UiLanguage::RuRu => format!(
            "Вы действительно хотите удалить файл '{file_name}'? Он будет удалён из локальной папки и каталога CS2."
        ),
        UiLanguage::PtBr => format!(
            "Deseja realmente excluir o arquivo '{file_name}'? Ele será removido da pasta local e do diretório do CS2."
        ),
    }
}

pub fn binds_delete_cfg_status(lang: UiLanguage) -> &'static str {
    match lang {
        UiLanguage::EnUs => "Confirm deleting the .cfg file or cancel to keep it.",
        UiLanguage::RuRu => "Подтвердите удаление файла .cfg или отмените, чтобы сохранить его.",
        UiLanguage::PtBr => "Confirme a exclusão do arquivo .cfg ou cancele para mantê-lo.",
    }
}

pub fn binds_delete_cfg_cancelled(lang: UiLanguage) -> &'static str {
    match lang {
        UiLanguage::EnUs => ".cfg file deletion cancelled.",
        UiLanguage::RuRu => "Удаление файла .cfg отменено.",
        UiLanguage::PtBr => "Exclusão de arquivo .cfg cancelada.",
    }
}

fn translate_cs2_delete_warning(lang: UiLanguage, warn: &str) -> String {
    if lang == UiLanguage::PtBr {
        return warn.to_string();
    }
    const PREFIX: &str =
        "Excluído de config\\cfg (sem permissão para remover do diretório global do CS2: ";
    if let Some(rest) = warn.strip_prefix(PREFIX) {
        let detail = rest.strip_suffix(')').unwrap_or(rest);
        return match lang {
            UiLanguage::EnUs => {
                format!("Deleted from config\\cfg (no permission to remove from CS2 global folder: {detail})")
            }
            UiLanguage::RuRu => {
                format!("Удалено из config\\cfg (нет прав для удаления из общей папки CS2: {detail})")
            }
            UiLanguage::PtBr => warn.to_string(),
        };
    }
    warn.to_string()
}

pub fn binds_delete_cfg_done(
    lang: UiLanguage,
    file_name: &str,
    cs2_warning: Option<&str>,
) -> String {
    match (lang, cs2_warning) {
        (UiLanguage::EnUs, None) => {
            format!("File '{file_name}' deleted successfully (local + CS2).")
        }
        (UiLanguage::EnUs, Some(warn)) => {
            let w = translate_cs2_delete_warning(lang, warn);
            format!("File '{file_name}' deleted. {w}")
        }
        (UiLanguage::RuRu, None) => {
            format!("Файл '{file_name}' успешно удалён (локально + CS2).")
        }
        (UiLanguage::RuRu, Some(warn)) => {
            let w = translate_cs2_delete_warning(lang, warn);
            format!("Файл '{file_name}' удалён. {w}")
        }
        (UiLanguage::PtBr, None) => {
            format!("Arquivo '{file_name}' excluído com sucesso (local + CS2).")
        }
        (UiLanguage::PtBr, Some(warn)) => {
            format!("Arquivo '{file_name}' excluído. {warn}")
        }
    }
}

pub fn binds_delete_cfg_err(lang: UiLanguage, err: &dyn std::fmt::Display) -> String {
    match lang {
        UiLanguage::EnUs => format!("Error deleting .cfg file: {err}"),
        UiLanguage::RuRu => format!("Ошибка удаления файла .cfg: {err}"),
        UiLanguage::PtBr => format!("Erro ao excluir arquivo .cfg: {err}"),
    }
}

pub fn content_view_mode_changed_status(lang: UiLanguage, is_grid: bool) -> &'static str {
    match (lang, is_grid) {
        (UiLanguage::EnUs, true) => "Default content view mode set to Grid.",
        (UiLanguage::EnUs, false) => "Default content view mode set to List.",
        (UiLanguage::RuRu, true) => "Режим отображения по умолчанию установлен: Сетка.",
        (UiLanguage::RuRu, false) => "Режим отображения по умолчанию установлен: Список.",
        (UiLanguage::PtBr, true) => "Modo de visualização padrão definido para Grade.",
        (UiLanguage::PtBr, false) => "Modo de visualização padrão definido para Lista.",
    }
}

pub fn update_checking_detail(lang: UiLanguage) -> &'static str {
    match lang {
        UiLanguage::EnUs => "Checking GitHub releases...",
        UiLanguage::RuRu => "Проверка релизов на GitHub...",
        UiLanguage::PtBr => "Buscando novas versões no GitHub...",
    }
}

pub fn update_checking_status(lang: UiLanguage) -> &'static str {
    match lang {
        UiLanguage::EnUs => "Checking for CounterRush updates on GitHub...",
        UiLanguage::RuRu => "Поиск обновлений CounterRush на GitHub...",
        UiLanguage::PtBr => "Verificando atualizações do CounterRush no GitHub...",
    }
}

pub fn update_available_detail(lang: UiLanguage, version: &str) -> String {
    match lang {
        UiLanguage::EnUs => format!("New version v{version} is available for download."),
        UiLanguage::RuRu => format!("Доступна новая версия v{version} для загрузки."),
        UiLanguage::PtBr => format!("Nova versão v{version} disponível para download."),
    }
}

pub fn update_available_status(lang: UiLanguage, version: &str) -> String {
    match lang {
        UiLanguage::EnUs => format!("Update v{version} available. Click Download Update."),
        UiLanguage::RuRu => format!("Доступно обновление v{version}. Нажмите «Загрузить обновление»."),
        UiLanguage::PtBr => format!("Atualização v{version} disponível. Clique em Baixar Atualização."),
    }
}

pub fn update_up_to_date_detail(lang: UiLanguage, version: &str) -> String {
    match lang {
        UiLanguage::EnUs => format!("You are already on the latest version (v{version})."),
        UiLanguage::RuRu => format!("У вас установлена последняя версия (v{version})."),
        UiLanguage::PtBr => format!("Você já está na versão mais recente (v{version})."),
    }
}

pub fn update_up_to_date_status(lang: UiLanguage, version: &str) -> String {
    match lang {
        UiLanguage::EnUs => format!("CounterRush v{version} is up to date."),
        UiLanguage::RuRu => format!("CounterRush v{version} актуален."),
        UiLanguage::PtBr => format!("O CounterRush v{version} já está atualizado."),
    }
}

pub fn update_downloading_detail(
    lang: UiLanguage,
    version: &str,
    percent: Option<u8>,
) -> String {
    match (lang, percent) {
        (UiLanguage::EnUs, Some(p)) => format!("Downloading v{version}... ({p}%)"),
        (UiLanguage::EnUs, None) => format!("Downloading v{version}..."),
        (UiLanguage::RuRu, Some(p)) => format!("Загрузка v{version}... ({p}%)"),
        (UiLanguage::RuRu, None) => format!("Загрузка v{version}..."),
        (UiLanguage::PtBr, Some(p)) => format!("Baixando versão v{version}... ({p}%)"),
        (UiLanguage::PtBr, None) => format!("Baixando versão v{version}..."),
    }
}

pub fn update_downloading_status(lang: UiLanguage, version: &str) -> String {
    match lang {
        UiLanguage::EnUs => format!("Downloading CounterRush v{version} from GitHub..."),
        UiLanguage::RuRu => format!("Загрузка CounterRush v{version} с GitHub..."),
        UiLanguage::PtBr => format!("Baixando atualização CounterRush v{version} do GitHub..."),
    }
}

pub fn update_ready_detail(lang: UiLanguage, version: &str) -> String {
    match lang {
        UiLanguage::EnUs => format!("v{version} downloaded. Restart CounterRush to finish updating."),
        UiLanguage::RuRu => format!("v{version} загружена. Перезапустите CounterRush для обновления."),
        UiLanguage::PtBr => format!("v{version} baixada. Reinicie o programa para concluir a atualização."),
    }
}

pub fn update_ready_status(lang: UiLanguage, version: &str) -> String {
    match lang {
        UiLanguage::EnUs => format!("Update v{version} ready. Click Restart to Update."),
        UiLanguage::RuRu => format!("Обновление v{version} готово. Нажмите «Перезапустить для обновления»."),
        UiLanguage::PtBr => format!("Atualização v{version} pronta. Clique em Reiniciar para Atualizar."),
    }
}

pub fn update_restarting_status(lang: UiLanguage) -> &'static str {
    match lang {
        UiLanguage::EnUs => "Applying update and restarting CounterRush...",
        UiLanguage::RuRu => "Применение обновления и перезапуск CounterRush...",
        UiLanguage::PtBr => "Aplicando atualização e reiniciando o CounterRush...",
    }
}

pub fn update_error_network(lang: UiLanguage) -> &'static str {
    match lang {
        UiLanguage::EnUs => "Unable to reach GitHub. Check your internet connection.",
        UiLanguage::RuRu => "Не удалось подключиться к GitHub. Проверьте интернет-соединение.",
        UiLanguage::PtBr => "Não foi possível conectar ao GitHub. Verifique sua internet.",
    }
}

pub fn update_error_rate_limited(lang: UiLanguage, retry_after_secs: Option<u64>) -> String {
    match (lang, retry_after_secs) {
        (UiLanguage::EnUs, Some(s)) => format!("GitHub API limit reached. Try again in {s}s."),
        (UiLanguage::EnUs, None) => "GitHub API limit reached. Please try again later.".to_string(),
        (UiLanguage::RuRu, Some(s)) => format!("Превышен лимит API GitHub. Повторите через {s} с."),
        (UiLanguage::RuRu, None) => "Превышен лимит API GitHub. Повторите позже.".to_string(),
        (UiLanguage::PtBr, Some(s)) => {
            format!("Limite de consultas do GitHub atingido. Tente em {s}s.")
        }
        (UiLanguage::PtBr, None) => {
            "Limite de consultas do GitHub atingido. Tente novamente mais tarde.".to_string()
        }
    }
}

pub fn update_error_no_asset(lang: UiLanguage, version: &str) -> String {
    match lang {
        UiLanguage::EnUs => format!("No compatible Windows package found for v{version}."),
        UiLanguage::RuRu => format!("Не найден совместимый пакет Windows для v{version}."),
        UiLanguage::PtBr => format!("Nenhum pacote Windows compatível encontrado para v{version}."),
    }
}

pub fn update_error_checksum(lang: UiLanguage) -> &'static str {
    match lang {
        UiLanguage::EnUs => "Integrity check failed for the downloaded file. Try again.",
        UiLanguage::RuRu => "Ошибка проверки целостности загруженного файла. Повторите попытку.",
        UiLanguage::PtBr => "Falha na verificação de integridade do arquivo baixado. Tente novamente.",
    }
}

pub fn update_error_restart(lang: UiLanguage, err: &str) -> String {
    match lang {
        UiLanguage::EnUs => format!("Failed to restart for update: {err}"),
        UiLanguage::RuRu => format!("Не удалось перезапустить для обновления: {err}"),
        UiLanguage::PtBr => format!("Falha ao reiniciar para atualizar: {err}"),
    }
}

pub fn update_error_generic(lang: UiLanguage, err: &str) -> String {
    match lang {
        UiLanguage::EnUs => format!("Update failed: {err}"),
        UiLanguage::RuRu => format!("Ошибка обновления: {err}"),
        UiLanguage::PtBr => format!("Erro na atualização: {err}"),
    }
}

pub fn optimization_catalog_display_name(lang: UiLanguage, opt_id: &str) -> &str {
    match (lang, opt_id) {
        (UiLanguage::EnUs, "empty_standby_list") => "RAM Cleanup (Standby)",
        (UiLanguage::EnUs, "cs2_priority") => "CS2 High Priority",
        (UiLanguage::EnUs, "cs2_affinity") => "CPU Affinity (Core 0 Off)",
        (UiLanguage::EnUs, "disable_gpu_acceleration") => "App GPU Acceleration Off",
        (UiLanguage::EnUs, "apply_dpi_optimization") => "DPI & Window Optimization",
        (UiLanguage::EnUs, "disable_memory_compression") => "Disable Memory Compression",
        (UiLanguage::EnUs, "apply_timer_resolution") => "Timer Resolution (0.5ms)",
        (UiLanguage::EnUs, "apply_mmcss") => "MMCSS Scheduler",
        (UiLanguage::EnUs, "disable_hpet") => "Disable HPET",
        (UiLanguage::EnUs, "disable_game_bar") => "Disable Xbox Game Bar & DVR",
        (UiLanguage::EnUs, "enable_msi") => "MSI Interrupt Mode",
        (UiLanguage::EnUs, "disable_power_saving") => "Disable PCIe/USB Power Saving",
        (UiLanguage::EnUs, "apply_render_queue") => "Render Queue",
        (UiLanguage::EnUs, "optimize_cpu_power") => "CPU Power (EPP 0% In-Game)",

        (UiLanguage::RuRu, "empty_standby_list") => "Очистка ОЗУ (Standby)",
        (UiLanguage::RuRu, "cs2_priority") => "Высокий приоритет CS2",
        (UiLanguage::RuRu, "cs2_affinity") => "Привязка ЦП (без ядра 0)",
        (UiLanguage::RuRu, "disable_gpu_acceleration") => "Откл. ускорения GPU в приложениях",
        (UiLanguage::RuRu, "apply_dpi_optimization") => "Оптимизация DPI и окна",
        (UiLanguage::RuRu, "disable_memory_compression") => "Откл. сжатия памяти",
        (UiLanguage::RuRu, "apply_timer_resolution") => "Разрешение таймера (0.5 мс)",
        (UiLanguage::RuRu, "apply_mmcss") => "Планировщик MMCSS",
        (UiLanguage::RuRu, "disable_hpet") => "Отключение HPET",
        (UiLanguage::RuRu, "disable_game_bar") => "Откл. Xbox Game Bar и DVR",
        (UiLanguage::RuRu, "enable_msi") => "Режим прерываний MSI",
        (UiLanguage::RuRu, "disable_power_saving") => "Откл. энергосбережения PCIe/USB",
        (UiLanguage::RuRu, "apply_render_queue") => "Очередь рендеринга",
        (UiLanguage::RuRu, "optimize_cpu_power") => "Питание ЦП (EPP 0% в игре)",

        (_, "empty_standby_list") => "Limpeza de RAM (Standby)",
        (_, "cs2_priority") => "Prioridade Alta no CS2",
        (_, "cs2_affinity") => "Afinidade de CPU (Núcleo 0 Off)",
        (_, "disable_gpu_acceleration") => "Desativar Aceleração de GPU em Apps",
        (_, "apply_dpi_optimization") => "Otimização de DPI e Modo Janela",
        (_, "disable_memory_compression") => "Desativar Compactação de Memória",
        (_, "apply_timer_resolution") => "Resolução de Timer (0.5ms)",
        (_, "apply_mmcss") => "Agendador MMCSS",
        (_, "disable_hpet") => "Desativar HPET",
        (_, "disable_game_bar") => "Desativar Xbox Game Bar e DVR",
        (_, "enable_msi") => "Modo de Interrupção MSI",
        (_, "disable_power_saving") => "Desativar Economia de Energia PCIe/USB",
        (_, "apply_render_queue") => "Fila de Renderização",
        (_, "optimize_cpu_power") => "Energia da CPU (EPP 0% em Jogo)",
        (_, other) => other,
    }
}

pub fn format_new_optimizations_summary(lang: UiLanguage, ids: &[String]) -> String {
    ids.iter()
        .map(|id| optimization_catalog_display_name(lang, id))
        .collect::<Vec<_>>()
        .join(" • ")
}

pub fn sensitivity_input_hint(lang: UiLanguage, game: counterrush_core::SourceGame) -> &'static str {
    use counterrush_core::SourceGame;
    match (lang, game) {
        (UiLanguage::EnUs, SourceGame::Valorant) => "Example: 0.40",
        (UiLanguage::EnUs, SourceGame::RainbowSixSiege) => "Integer slider (e.g., 10)",
        (UiLanguage::EnUs, SourceGame::CrossFire) => "Scale 0–100 (e.g., 5)",
        (UiLanguage::EnUs, SourceGame::Pubg) => "General slider 0–100 (e.g., 40)",
        (UiLanguage::EnUs, SourceGame::Fortnite) => "Percentage % (e.g., 8.0)",

        (UiLanguage::RuRu, SourceGame::Valorant) => "Пример: 0.40",
        (UiLanguage::RuRu, SourceGame::RainbowSixSiege) => "Целое число (напр., 10)",
        (UiLanguage::RuRu, SourceGame::CrossFire) => "Шкала 0–100 (напр., 5)",
        (UiLanguage::RuRu, SourceGame::Pubg) => "Общий ползунок 0–100 (напр., 40)",
        (UiLanguage::RuRu, SourceGame::Fortnite) => "Процент % (напр., 8.0)",

        (_, SourceGame::Valorant) => "Ex: 0.40",
        (_, SourceGame::RainbowSixSiege) => "Slider inteiro (ex: 10)",
        (_, SourceGame::CrossFire) => "Escala 0–100 (ex: 5)",
        (_, SourceGame::Pubg) => "Slider geral 0–100 (ex: 40)",
        (_, SourceGame::Fortnite) => "Porcentagem % (ex: 8.0)",
    }
}

pub fn sensitivity_game_note(lang: UiLanguage, game: counterrush_core::SourceGame) -> &'static str {
    use counterrush_core::SourceGame;
    match (lang, game) {
        (UiLanguage::EnUs, SourceGame::Valorant) => {
            "Uses Valorant's exact yaw (0.07°/count) compared to CS2 (0.022°/count) to keep identical cm/360°."
        }
        (UiLanguage::EnUs, SourceGame::RainbowSixSiege) => {
            "Uses R6S base yaw (0.00573°/count at multiplier 0.02). Adjust the multiplier if customized in GameSettings.ini."
        }
        (UiLanguage::EnUs, SourceGame::CrossFire) => {
            "Uses the community-estimated 1:1 yaw baseline (0.022°/count). Clients may vary slightly; fine-tune using cm/360°."
        }
        (UiLanguage::EnUs, SourceGame::Pubg) => {
            "PUBG uses an exponential slider (0–100) for General (hip-fire) sensitivity. FOV or ADS differences may require fine-tuning via cm/360°."
        }
        (UiLanguage::EnUs, SourceGame::Fortnite) => {
            "Enter the in-game percentage value (e.g., 8.0 for 8%). Uses yaw 0.005556°/count per 1%."
        }

        (UiLanguage::RuRu, SourceGame::Valorant) => {
            "Использует точный yaw Valorant (0.07°/отсчёт) против CS2 (0.022°/отсчёт) для одинакового cm/360°."
        }
        (UiLanguage::RuRu, SourceGame::RainbowSixSiege) => {
            "Использует базовый yaw R6S (0.00573°/отсчёт при множителе 0.02). Измените множитель, если правили GameSettings.ini."
        }
        (UiLanguage::RuRu, SourceGame::CrossFire) => {
            "Использует оценочный базовый yaw 1:1 (0.022°/отсчёт). Возможны небольшие отличия клиентов; уточните по cm/360°."
        }
        (UiLanguage::RuRu, SourceGame::Pubg) => {
            "В PUBG используется экспоненциальный ползунок (0–100) для общей чувствительности. При другом FOV уточните по cm/360°."
        }
        (UiLanguage::RuRu, SourceGame::Fortnite) => {
            "Введите значение в процентах из меню (напр., 8.0 для 8%). Использует yaw 0.005556°/отсчёт на 1%."
        }

        (_, SourceGame::Valorant) => {
            "Usa o yaw exato do Valorant (0.07°/count) em relação ao CS2 (0.022°/count) para manter o mesmo cm/360°."
        }
        (_, SourceGame::RainbowSixSiege) => {
            "Usa o yaw base do R6S (0.00573°/count no multiplicador 0.02). Ajuste o multiplicador se você alterou o GameSettings.ini."
        }
        (_, SourceGame::CrossFire) => {
            "Usa a estimativa comunitária 1:1 (0.022°/count). Clientes podem variar levemente; faça o ajuste fino pelo cm/360°."
        }
        (_, SourceGame::Pubg) => {
            "O PUBG usa escala exponencial (0–100) na sensibilidade geral (hip-fire). Diferenças de FOV/ADS podem exigir ajuste fino pelo cm/360°."
        }
        (_, SourceGame::Fortnite) => {
            "Informe o valor em porcentagem do menu (ex.: 8.0 para 8%). Usa yaw de 0.005556°/count por 1%."
        }
    }
}

pub fn sensitivity_validation_error(
    lang: UiLanguage,
    err: counterrush_core::SensitivityValidationError,
) -> &'static str {
    use counterrush_core::SensitivityValidationError as E;
    match (lang, err) {
        (UiLanguage::EnUs, E::EmptySensitivity) => "Enter your current game sensitivity.",
        (UiLanguage::EnUs, E::InvalidSensitivity) => "Invalid sensitivity. Use numbers only (e.g., 0.40).",
        (UiLanguage::EnUs, E::NonPositiveSensitivity) => "Sensitivity must be greater than zero.",
        (UiLanguage::EnUs, E::PubgSensitivityOutOfRange) => "For PUBG, enter a value between 0 and 100.",
        (UiLanguage::EnUs, E::EmptySourceDpi) => "Enter your source mouse DPI.",
        (UiLanguage::EnUs, E::InvalidSourceDpi) => "Invalid source DPI. Use numbers only (e.g., 800).",
        (UiLanguage::EnUs, E::NonPositiveSourceDpi) => "Source DPI must be greater than zero.",
        (UiLanguage::EnUs, E::EmptyTargetDpi) => "Enter your target CS2 mouse DPI.",
        (UiLanguage::EnUs, E::InvalidTargetDpi) => "Invalid CS2 DPI. Use numbers only (e.g., 800).",
        (UiLanguage::EnUs, E::NonPositiveTargetDpi) => "CS2 DPI must be greater than zero.",
        (UiLanguage::EnUs, E::EmptyR6Multiplier) => "Enter MouseSensitivityMultiplierUnit (default: 0.02).",
        (UiLanguage::EnUs, E::InvalidR6Multiplier) => "Invalid multiplier. Use numbers only (e.g., 0.02).",
        (UiLanguage::EnUs, E::NonPositiveR6Multiplier) => "R6S multiplier must be greater than zero.",
        (UiLanguage::EnUs, E::NonFiniteResult) => "Could not compute a valid value with these inputs.",

        (UiLanguage::RuRu, E::EmptySensitivity) => "Введите вашу текущую чувствительность.",
        (UiLanguage::RuRu, E::InvalidSensitivity) => "Неверная чувствительность. Используйте только числа (напр., 0.40).",
        (UiLanguage::RuRu, E::NonPositiveSensitivity) => "Чувствительность должна быть больше нуля.",
        (UiLanguage::RuRu, E::PubgSensitivityOutOfRange) => "Для PUBG введите значение от 0 до 100.",
        (UiLanguage::RuRu, E::EmptySourceDpi) => "Введите исходный DPI мыши.",
        (UiLanguage::RuRu, E::InvalidSourceDpi) => "Неверный исходный DPI. Используйте только числа (напр., 800).",
        (UiLanguage::RuRu, E::NonPositiveSourceDpi) => "Исходный DPI должен быть больше нуля.",
        (UiLanguage::RuRu, E::EmptyTargetDpi) => "Введите DPI мыши для CS2.",
        (UiLanguage::RuRu, E::InvalidTargetDpi) => "Неверный DPI для CS2. Используйте только числа (напр., 800).",
        (UiLanguage::RuRu, E::NonPositiveTargetDpi) => "DPI для CS2 должен быть больше нуля.",
        (UiLanguage::RuRu, E::EmptyR6Multiplier) => "Введите MouseSensitivityMultiplierUnit (по умолчанию: 0.02).",
        (UiLanguage::RuRu, E::InvalidR6Multiplier) => "Неверный множитель. Используйте только числа (напр., 0.02).",
        (UiLanguage::RuRu, E::NonPositiveR6Multiplier) => "Множитель R6S должен быть больше нуля.",
        (UiLanguage::RuRu, E::NonFiniteResult) => "Не удалось рассчитать корректное значение для этих параметров.",

        (_, E::EmptySensitivity) => "Informe sua sensibilidade atual no jogo de origem.",
        (_, E::InvalidSensitivity) => "Sensibilidade inválida. Use apenas números (ex.: 0.40).",
        (_, E::NonPositiveSensitivity) => "A sensibilidade deve ser maior que zero.",
        (_, E::PubgSensitivityOutOfRange) => "No PUBG, informe um valor entre 0 e 100.",
        (_, E::EmptySourceDpi) => "Informe o DPI atual do mouse.",
        (_, E::InvalidSourceDpi) => "DPI de origem inválido. Use apenas números (ex.: 800).",
        (_, E::NonPositiveSourceDpi) => "O DPI de origem deve ser maior que zero.",
        (_, E::EmptyTargetDpi) => "Informe o DPI que você usa no CS2.",
        (_, E::InvalidTargetDpi) => "DPI do CS2 inválido. Use apenas números (ex.: 800).",
        (_, E::NonPositiveTargetDpi) => "O DPI do CS2 deve ser maior que zero.",
        (_, E::EmptyR6Multiplier) => "Informe o MouseSensitivityMultiplierUnit (padrão: 0.02).",
        (_, E::InvalidR6Multiplier) => "Multiplicador inválido. Use apenas números (ex.: 0.02).",
        (_, E::NonPositiveR6Multiplier) => "O multiplicador do R6S deve ser maior que zero.",
        (_, E::NonFiniteResult) => "Não foi possível calcular um valor válido com esses dados.",
    }
}

pub fn sensitivity_command_copied(lang: UiLanguage, cmd: &str) -> String {
    match lang {
        UiLanguage::EnUs => format!("Copied to clipboard: {cmd}"),
        UiLanguage::RuRu => format!("Скопировано в буфер обмена: {cmd}"),
        UiLanguage::PtBr => format!("Copiado para a área de transferência: {cmd}"),
    }
}

pub fn sensitivity_copy_failed(lang: UiLanguage) -> &'static str {
    match lang {
        UiLanguage::EnUs => "Failed to copy command to clipboard.",
        UiLanguage::RuRu => "Не удалось скопировать команду в буфер обмена.",
        UiLanguage::PtBr => "Falha ao copiar o comando para a área de transferência.",
    }
}

pub fn clips_status_label(lang: UiLanguage, status_code: i32) -> &'static str {
    match (lang, status_code) {
        (UiLanguage::EnUs, 1) => "RECORDING",
        (UiLanguage::EnUs, 2) => "ERROR",
        (UiLanguage::EnUs, _) => "STOPPED",
        (UiLanguage::RuRu, 1) => "ЗАПИСЬ",
        (UiLanguage::RuRu, 2) => "ОШИБКА",
        (UiLanguage::RuRu, _) => "ОСТАНОВЛЕН",
        (_, 1) => "GRAVANDO",
        (_, 2) => "ERRO",
        (_, _) => "PARADO",
    }
}

pub fn clips_knife_label(lang: UiLanguage) -> &'static str {
    match lang {
        UiLanguage::EnUs => "Knife",
        UiLanguage::RuRu => "Нож",
        UiLanguage::PtBr => "Faca",
    }
}

pub fn clips_library_summary(lang: UiLanguage, count: usize, total_size: &str) -> String {
    match lang {
        UiLanguage::EnUs => format!("{count} clip(s) • {total_size}"),
        UiLanguage::RuRu => format!("{count} клип(ов) • {total_size}"),
        UiLanguage::PtBr => format!("{count} clip(s) • {total_size}"),
    }
}

pub fn clips_window_summary(
    lang: UiLanguage,
    est_clip_secs: u64,
    wrap: u32,
    seg_secs: u32,
    total_buf_secs: u64,
) -> String {
    match lang {
        UiLanguage::EnUs => format!(
            "Est. clip: {est_clip_secs}s • Buffer: {wrap} × {seg_secs}s ({total_buf_secs}s)"
        ),
        UiLanguage::RuRu => format!(
            "Клип ~{est_clip_secs}с • Буфер: {wrap} × {seg_secs}с ({total_buf_secs}с)"
        ),
        UiLanguage::PtBr => format!(
            "Clip ~{est_clip_secs}s • Buffer: {wrap} × {seg_secs}s ({total_buf_secs}s)"
        ),
    }
}

pub fn clips_no_hw_encoder(lang: UiLanguage) -> &'static str {
    match lang {
        UiLanguage::EnUs => "no HW encoder detected",
        UiLanguage::RuRu => "аппаратный кодировщик не найден",
        UiLanguage::PtBr => "nenhum encoder HW detectado",
    }
}

pub fn clips_ffmpeg_found(
    lang: UiLanguage,
    resolved_path: &str,
    has_ddagrab: bool,
    encoders: &str,
) -> String {
    let dda = if has_ddagrab { "OK" } else { "NO" };
    match lang {
        UiLanguage::EnUs => {
            format!("FFmpeg ready: {resolved_path} | ddagrab: {dda} | encoders: {encoders}")
        }
        UiLanguage::RuRu => {
            format!("FFmpeg готов: {resolved_path} | ddagrab: {dda} | кодировщики: {encoders}")
        }
        UiLanguage::PtBr => {
            format!("FFmpeg pronto: {resolved_path} | ddagrab: {dda} | encoders: {encoders}")
        }
    }
}

pub fn clips_saved_toast(lang: UiLanguage, name: &str, reason: &str, elapsed_ms: u128) -> String {
    match lang {
        UiLanguage::EnUs => format!("Clip saved ({reason}, {elapsed_ms}ms): {name}"),
        UiLanguage::RuRu => format!("Клип сохранён ({reason}, {elapsed_ms}мс): {name}"),
        UiLanguage::PtBr => format!("Clip salvo ({reason}, {elapsed_ms}ms): {name}"),
    }
}

pub fn clips_started_status(lang: UiLanguage) -> &'static str {
    match lang {
        UiLanguage::EnUs => "Clip recorder active (waiting for CS2 GSI events).",
        UiLanguage::RuRu => "Запись клипов активна (ожидание событий CS2 GSI).",
        UiLanguage::PtBr => "Gravador de clips ativo (aguardando eventos GSI do CS2).",
    }
}

pub fn clips_stopped_status(lang: UiLanguage) -> &'static str {
    match lang {
        UiLanguage::EnUs => "Clip recorder stopped.",
        UiLanguage::RuRu => "Запись клипов остановлена.",
        UiLanguage::PtBr => "Gravador de clips parado.",
    }
}

pub fn clips_folder_dialog_title(lang: UiLanguage) -> &'static str {
    match lang {
        UiLanguage::EnUs => "Select the folder where clips will be saved",
        UiLanguage::RuRu => "Выберите папку для сохранения клипов",
        UiLanguage::PtBr => "Selecione a pasta onde os clips serão salvos",
    }
}

pub fn clips_folder_updated(lang: UiLanguage) -> &'static str {
    match lang {
        UiLanguage::EnUs => "Clips output folder updated.",
        UiLanguage::RuRu => "Папка сохранения клипов обновлена.",
        UiLanguage::PtBr => "Pasta de saída dos clips atualizada.",
    }
}

pub fn clips_deleted_ok(lang: UiLanguage) -> &'static str {
    match lang {
        UiLanguage::EnUs => "Clip deleted.",
        UiLanguage::RuRu => "Клип удалён.",
        UiLanguage::PtBr => "Clip excluído.",
    }
}

pub fn clips_selection_summary(lang: UiLanguage, selected: usize, total: usize) -> String {
    match lang {
        UiLanguage::EnUs => format!("{selected} of {total} selected"),
        UiLanguage::RuRu => format!("Выбрано {selected} из {total}"),
        UiLanguage::PtBr => format!("{selected} de {total} selecionado(s)"),
    }
}

pub fn clips_deleted_many_result(lang: UiLanguage, deleted: usize, failed: usize) -> String {
    match (lang, failed) {
        (UiLanguage::EnUs, 0) => format!("{deleted} clip(s) deleted."),
        (UiLanguage::EnUs, f) => format!("{deleted} clip(s) deleted; {f} failed to delete."),
        (UiLanguage::RuRu, 0) => format!("Удалено клипов: {deleted}."),
        (UiLanguage::RuRu, f) => format!("Удалено клипов: {deleted}; ошибок удаления: {f}."),
        (UiLanguage::PtBr, 0) => format!("{deleted} clip(s) excluído(s)."),
        (UiLanguage::PtBr, f) => format!("{deleted} clip(s) excluído(s); falha ao excluir {f}."),
    }
}

pub fn clips_gsi_installed(lang: UiLanguage, path: &str) -> String {
    match lang {
        UiLanguage::EnUs => format!("GSI file installed at: {path}"),
        UiLanguage::RuRu => format!("Файл GSI установлен: {path}"),
        UiLanguage::PtBr => format!("Arquivo GSI instalado em: {path}"),
    }
}

pub fn clips_config_saved_restarting(lang: UiLanguage) -> &'static str {
    match lang {
        UiLanguage::EnUs => "Settings saved automatically. Updating clip recorder...",
        UiLanguage::RuRu => "Настройки сохранены автоматически. Обновление записи клипов...",
        UiLanguage::PtBr => "Configurações salvas automaticamente. Atualizando gravador...",
    }
}

pub fn clips_config_auto_saved(lang: UiLanguage) -> &'static str {
    match lang {
        UiLanguage::EnUs => "Settings saved automatically.",
        UiLanguage::RuRu => "Настройки сохранены автоматически.",
        UiLanguage::PtBr => "Configurações salvas automaticamente.",
    }
}

pub fn clips_auto_record_toggled(lang: UiLanguage, enabled: bool) -> &'static str {
    match (lang, enabled) {
        (UiLanguage::EnUs, true) => "Auto-record when CS2 opens enabled (saved automatically).",
        (UiLanguage::EnUs, false) => "Auto-record when CS2 opens disabled (saved automatically).",
        (UiLanguage::RuRu, true) => "Автозапись при запуске CS2 включена (сохранено автоматически).",
        (UiLanguage::RuRu, false) => "Автозапись при запуске CS2 отключена (сохранено автоматически).",
        (_, true) => "Gravação automática ao abrir o CS2 ativada (salva automaticamente).",
        (_, false) => "Gravação automática ao abrir o CS2 desativada (salva automaticamente).",
    }
}

pub fn clips_restart_cs2_gsi_alert(lang: UiLanguage) -> &'static str {
    match lang {
        UiLanguage::EnUs => {
            "CS2 is currently running. CS2 only loads gamestate_integration_counterrush.cfg on startup — restart CS2 for GSI triggers to work."
        }
        UiLanguage::RuRu => {
            "CS2 сейчас запущена. Игра читает gamestate_integration_counterrush.cfg только при старте — перезапустите CS2 для работы GSI."
        }
        UiLanguage::PtBr => {
            "O CS2 está aberto. O jogo só carrega o gamestate_integration_counterrush.cfg na inicialização — reinicie o CS2 para o GSI funcionar."
        }
    }
}

pub fn clips_onetap_cfg_replaced_restart_alert(lang: UiLanguage) -> &'static str {
    match lang {
        UiLanguage::EnUs => {
            "GSI .cfg updated automatically for One Tap (player_weapons). Restart CS2 so the game sends ammo data, or activate anyway."
        }
        UiLanguage::RuRu => {
            "Файл GSI .cfg автоматически обновлён для One Tap (player_weapons). Перезапустите CS2 для отправки патронов или включите сейчас."
        }
        UiLanguage::PtBr => {
            "Arquivo GSI .cfg substituído automaticamente para One Tap (player_weapons). Reinicie o CS2 para o jogo enviar os dados de munição."
        }
    }
}

pub fn clips_onetap_cfg_replaced_saved(lang: UiLanguage) -> &'static str {
    match lang {
        UiLanguage::EnUs => "One Tap enabled, GSI .cfg updated and settings saved automatically.",
        UiLanguage::RuRu => "One Tap включён, GSI .cfg обновлён и настройки сохранены автоматически.",
        UiLanguage::PtBr => "One Tap ativado, arquivo GSI .cfg substituído e configurações salvas automaticamente.",
    }
}

pub fn clips_onetap_cfg_replace_failed(lang: UiLanguage, err: &dyn std::fmt::Display) -> String {
    match lang {
        UiLanguage::EnUs => format!("Settings saved, but failed to update CS2 GSI .cfg: {err}"),
        UiLanguage::RuRu => format!("Настройки сохранены, но не удалось обновить GSI .cfg: {err}"),
        UiLanguage::PtBr => format!("Configurações salvas, mas falhou ao atualizar o .cfg do CS2: {err}"),
    }
}

pub fn clips_onetap_activated_restart_note(lang: UiLanguage) -> &'static str {
    match lang {
        UiLanguage::EnUs => "One Tap kept active. Restart CS2 when convenient to load the updated .cfg.",
        UiLanguage::RuRu => "One Tap оставлен активным. Перезапустите CS2 для загрузки обновлённого .cfg.",
        UiLanguage::PtBr => "One Tap mantido ativo. Reinicie o CS2 quando puder para carregar o novo .cfg.",
    }
}

pub fn clips_auto_encoder_label(lang: UiLanguage, gpu: &str, encoder: &str) -> String {
    match lang {
        UiLanguage::EnUs => format!("Auto-detected for {gpu}: {encoder}"),
        UiLanguage::RuRu => format!("Автовыбор для {gpu}: {encoder}"),
        UiLanguage::PtBr => format!("Detectado automaticamente para {gpu}: {encoder}"),
    }
}

pub fn clips_capture_mode_ddagrab_fse_warning(lang: UiLanguage) -> &'static str {
    match lang {
        UiLanguage::EnUs => "Note: DPI optimization forces Exclusive Fullscreen. With DXGI (ddagrab), use Fullscreen Windowed in CS2 if clips show only the desktop.",
        UiLanguage::RuRu => "Примечание: оптимизация DPI включает эксклюзивный полный экран. Для DXGI (ddagrab) используйте «На весь экран в окне» в CS2.",
        UiLanguage::PtBr => "Aviso: a otimização de DPI força Tela Cheia Exclusiva. Com DXGI (ddagrab), use 'Tela Cheia em Janela' no CS2 se o jogo não aparecer.",
    }
}

pub fn clips_capture_mode_ddagrab_ok(lang: UiLanguage) -> &'static str {
    match lang {
        UiLanguage::EnUs => "Capture mode: DXGI (ddagrab) • Full-Range sRGB (0–255) with safe reconnect.",
        UiLanguage::RuRu => "Режим захвата: DXGI (ddagrab) • Full-Range sRGB (0–255) с автопереподключением.",
        UiLanguage::PtBr => "Modo de captura: DXGI (ddagrab) • sRGB Full Range (0–255) com reconexão segura.",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_repository_url_and_share_copied_messages() {
        assert_eq!(
            REPOSITORY_URL,
            "https://github.com/ThainanViniciusKatchan/CounterRush"
        );
        assert_eq!(
            clipboard_copied_ok(UiLanguage::PtBr),
            "Link para compartilhamento copiado com sucesso."
        );
        assert_eq!(
            clipboard_copied_ok(UiLanguage::EnUs),
            "Share link copied successfully."
        );
        assert_eq!(
            clipboard_copied_ok(UiLanguage::RuRu),
            "Ссылка для обмена успешно скопирована."
        );
    }
}
