// Textos de la interfaz y del backend (ES / EN), 1-a-1 con renderer/i18n.js y main.js.

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lang {
    Es,
    En,
}

impl Lang {
    pub fn from_str(s: &str) -> Self {
        if s == "en" {
            Lang::En
        } else {
            Lang::Es
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            Lang::Es => "es",
            Lang::En => "en",
        }
    }

    pub fn toggle(self) -> Self {
        match self {
            Lang::Es => Lang::En,
            Lang::En => Lang::Es,
        }
    }

    pub fn other_label(self) -> &'static str {
        match self {
            Lang::Es => "EN",
            Lang::En => "ES",
        }
    }
}

pub fn t(lang: Lang, key: &str) -> &'static str {
    match (lang, key) {
        // --- cabecera y secciones ---
        (Lang::Es, "secFolder") => "01 // CARPETA",
        (Lang::En, "secFolder") => "01 // FOLDER",
        (Lang::Es, "secAgents") => "02 // AGENTES",
        (Lang::En, "secAgents") => "02 // AGENTS",
        (Lang::Es, "secView") => "03 // VISTA",
        (Lang::En, "secView") => "03 // LAYOUT",
        (Lang::Es, "secUsage") => "04 // CONSUMO",
        (Lang::En, "secUsage") => "04 // USAGE",

        (Lang::Es, "browse") => "EXAMINAR",
        (Lang::En, "browse") => "BROWSE",
        (Lang::Es, "tile") => "MOSAICO",
        (Lang::En, "tile") => "TILE",
        (Lang::Es, "cascade") => "CASCADA",
        (Lang::En, "cascade") => "CASCADE",
        (Lang::Es, "log") => "LOG",
        (Lang::En, "log") => "LOG",

        (Lang::Es, "themeTitle") => "Alternar entre claro y oscuro",
        (Lang::En, "themeTitle") => "Toggle light and dark",
        (Lang::Es, "paletteTitle") => "Elegir tema de colores",
        (Lang::En, "paletteTitle") => "Choose a colour theme",
        (Lang::Es, "langTitle") => "Switch to English",
        (Lang::En, "langTitle") => "Cambiar a espanol",
        (Lang::Es, "redetect") => "Buscar de nuevo los agentes instalados",
        (Lang::En, "redetect") => "Scan again for installed agents",
        (Lang::Es, "tileTitle") => "Repartir las consolas en cuadricula",
        (Lang::En, "tileTitle") => "Arrange the consoles in a grid",
        (Lang::Es, "cascadeTitle") => "Soltar las consolas en cascada",
        (Lang::En, "cascadeTitle") => "Let the consoles float in a cascade",
        (Lang::Es, "logTitle") => "Ver la ruta del archivo de registro",
        (Lang::En, "logTitle") => "Show the log file path",
        (Lang::Es, "usageRefresh") => "Actualizar el consumo de cada agente",
        (Lang::En, "usageRefresh") => "Refresh each agent usage",

        // --- estado ---
        (Lang::Es, "hint") => {
            "arrastra la barra de una consola para moverla · esquina inferior derecha para redimensionar"
        }
        (Lang::En, "hint") => {
            "drag a console title bar to move it · drag the bottom-right corner to resize"
        }
        (Lang::Es, "start") => "elige una carpeta y abre un agente",
        (Lang::En, "start") => "choose a folder, then open an agent",
        (Lang::Es, "closed") => "consola cerrada",
        (Lang::En, "closed") => "console closed",
        (Lang::Es, "searching") => "buscando agentes...",
        (Lang::En, "searching") => "looking for agents...",
        (Lang::Es, "noneDetected") => "no se detecto ningun agente",
        (Lang::En, "noneDetected") => "no agents found",
        (Lang::Es, "installCancelled") => "instalacion cancelada",
        (Lang::En, "installCancelled") => "install cancelled",
        (Lang::Es, "autoTile") => "cuadricula automatica",
        (Lang::En, "autoTile") => "auto grid",
        (Lang::Es, "cascadeMsg") => "ventanas en cascada",
        (Lang::En, "cascadeMsg") => "cascading windows",
        (Lang::Es, "restored") => "tamano restaurado",
        (Lang::En, "restored") => "size restored",

        // --- agentes ---
        (Lang::Es, "starting") => "iniciando...",
        (Lang::En, "starting") => "starting...",
        (Lang::Es, "notInstalled") => "no detectado",
        (Lang::En, "notInstalled") => "not found",
        (Lang::Es, "toInstall") => "↓ instalar",
        (Lang::En, "toInstall") => "↓ install",
        (Lang::Es, "anthropic") => "Anthropic",
        (Lang::En, "anthropic") => "Anthropic",
        (Lang::Es, "google") => "Google",
        (Lang::En, "google") => "Google",
        (Lang::Es, "viaOpenCode") => "via OpenCode",
        (Lang::En, "viaOpenCode") => "via OpenCode",
        (Lang::Es, "openSource") => "codigo abierto",
        (Lang::En, "openSource") => "open source",
        (Lang::Es, "terminal") => "terminal",
        (Lang::En, "terminal") => "terminal",
        (Lang::Es, "custom") => "propio",
        (Lang::En, "custom") => "custom",
        (Lang::Es, "winget") => "winget",
        (Lang::En, "winget") => "winget",
        (Lang::Es, "officialInstaller") => "el instalador oficial",
        (Lang::En, "officialInstaller") => "the official installer",
        (Lang::Es, "npm") => "npm",
        (Lang::En, "npm") => "npm",

        // --- ventanas ---
        (Lang::Es, "closeWin") => "Cerrar consola",
        (Lang::En, "closeWin") => "Close console",
        (Lang::Es, "snapWin") => "Acomodar esta consola",
        (Lang::En, "snapWin") => "Snap this console",
        (Lang::Es, "resizeWin") => "Redimensionar",
        (Lang::En, "resizeWin") => "Resize",

        // --- consumo ---
        (Lang::Es, "checking") => "consultando...",
        (Lang::En, "checking") => "checking...",
        (Lang::Es, "noUsage") => "ningun agente informa consumo",
        (Lang::En, "noUsage") => "no agent reports usage",
        (Lang::Es, "session") => "sesion",
        (Lang::En, "session") => "session",
        (Lang::Es, "week") => "semana",
        (Lang::En, "week") => "week",
        (Lang::Es, "fiveHour") => "5 h",
        (Lang::En, "fiveHour") => "5 h",
        (Lang::Es, "spent") => "gastado",
        (Lang::En, "spent") => "spent",
        (Lang::Es, "sessions") => "sesiones",
        (Lang::En, "sessions") => "sessions",
        (Lang::Es, "used") => "usado",
        (Lang::En, "used") => "used",
        (Lang::Es, "balance") => "saldo",
        (Lang::En, "balance") => "left",
        (Lang::Es, "accumulated") => "",
        (Lang::En, "accumulated") => "",
        (Lang::Es, "missingKey") => "falta DEEPSEEK_API_KEY",
        (Lang::En, "missingKey") => "DEEPSEEK_API_KEY is not set",
        (Lang::Es, "noUsageData") => "sin datos de /usage",
        (Lang::En, "noUsageData") => "no /usage data",
        (Lang::Es, "noBalance") => "la respuesta no traia saldo",
        (Lang::En, "noBalance") => "the response carried no balance",
        (Lang::Es, "badResponse") => "respuesta ilegible",
        (Lang::En, "badResponse") => "could not read the response",
        (Lang::Es, "noStats") => "sin estadisticas",
        (Lang::En, "noStats") => "no statistics yet",

        // --- errores ---
        (Lang::Es, "unknownAgent") => "agente desconocido",
        (Lang::En, "unknownAgent") => "unknown agent",
        (Lang::Es, "folderMissing") => "la carpeta de trabajo ya no existe",
        (Lang::En, "folderMissing") => "the working folder no longer exists",
        (Lang::Es, "noAutoInstall") => "este agente no tiene instalacion automatica",
        (Lang::En, "noAutoInstall") => "this agent has no automatic installer",
        (Lang::Es, "installNotConfirmed") => "la instalacion no fue confirmada",
        (Lang::En, "installNotConfirmed") => "the installation was not confirmed",

        // --- distribuciones y temas ---
        (Lang::Es, "lay2col") => "dos columnas",
        (Lang::En, "lay2col") => "two columns",
        (Lang::Es, "lay3col") => "tres columnas",
        (Lang::En, "lay3col") => "three columns",
        (Lang::Es, "lay2row") => "dos filas",
        (Lang::En, "lay2row") => "two rows",
        (Lang::Es, "lay2x2") => "cuadricula 2 x 2",
        (Lang::En, "lay2x2") => "two by two",
        (Lang::Es, "laybigL") => "una grande y dos chicas",
        (Lang::En, "laybigL") => "one big, two small",
        (Lang::Es, "layfull") => "pantalla completa",
        (Lang::En, "layfull") => "full screen",

        (Lang::Es, "palSky") => "Celeste",
        (Lang::En, "palSky") => "Sky",
        (Lang::Es, "palMatrix") => "Matrix",
        (Lang::En, "palMatrix") => "Matrix",
        (Lang::Es, "palNeon") => "Neon",
        (Lang::En, "palNeon") => "Neon",
        (Lang::Es, "palAmber") => "Ambar",
        (Lang::En, "palAmber") => "Amber",
        (Lang::Es, "palPaper") => "Papel",
        (Lang::En, "palPaper") => "Paper",
        (Lang::Es, "palMono") => "Basico",
        (Lang::En, "palMono") => "Basic",

        // --- backend / dialogos ---
        (Lang::Es, "install") => "Instalar",
        (Lang::En, "install") => "Install",
        (Lang::Es, "cancel") => "Cancelar",
        (Lang::En, "cancel") => "Cancel",
        (Lang::Es, "dsNeedKey") => "DeepSeek necesita una API key.",
        (Lang::En, "dsNeedKey") => "DeepSeek needs an API key.",
        (Lang::Es, "dsGetKey") => "Consiguela en https://platform.deepseek.com/api_keys",
        (Lang::En, "dsGetKey") => "Get one at https://platform.deepseek.com/api_keys",
        (Lang::Es, "dsPrompt") => "Pega tu DEEPSEEK_API_KEY (no se vera al escribirla)",
        (Lang::En, "dsPrompt") => "Paste your DEEPSEEK_API_KEY (input stays hidden)",
        (Lang::Es, "dsSaved") => "Clave guardada.",
        (Lang::En, "dsSaved") => "Key saved.",
        (Lang::Es, "dsNoKey") => "Sin API key no se puede abrir DeepSeek.",
        (Lang::En, "dsNoKey") => "Without an API key DeepSeek cannot start.",
        (Lang::Es, "dsOpening") => "OpenCode con deepseek/deepseek-flash",
        (Lang::En, "dsOpening") => "OpenCode with deepseek/deepseek-flash",
        (Lang::Es, "pickFolderTitle") => "Carpeta de trabajo",
        (Lang::En, "pickFolderTitle") => "Working folder",

        // --- nuevas funciones v2.0 ---
        (Lang::Es, "addAgent") => "Agregar o editar agentes propios",
        (Lang::En, "addAgent") => "Add or edit custom agents",
        (Lang::Es, "agentModalTitle") => "AGENTES PERSONALIZADOS",
        (Lang::En, "agentModalTitle") => "CUSTOM AGENTS",
        (Lang::Es, "save") => "GUARDAR",
        (Lang::En, "save") => "SAVE",
        (Lang::Es, "delete") => "BORRAR",
        (Lang::En, "delete") => "DELETE",
        (Lang::Es, "close") => "CERRAR",
        (Lang::En, "close") => "CLOSE",
        (Lang::Es, "agentSaved") => "agente guardado",
        (Lang::En, "agentSaved") => "agent saved",
        (Lang::Es, "agentDeleted") => "agente borrado",
        (Lang::En, "agentDeleted") => "agent deleted",
        (Lang::Es, "agentNeedIdExe") => "id y ejecutable son obligatorios",
        (Lang::En, "agentNeedIdExe") => "id and executable are required",
        (Lang::Es, "broadcast") => "DIFUNDIR",
        (Lang::En, "broadcast") => "BROADCAST",
        (Lang::Es, "broadcastTitle") => "Enviar el mismo prompt a varias consolas a la vez",
        (Lang::En, "broadcastTitle") => "Send the same prompt to multiple consoles at once",
        (Lang::Es, "send") => "ENVIAR",
        (Lang::En, "send") => "SEND",
        (Lang::Es, "broadcastHint") => "escribe un prompt o comando y pulsa Enter...",
        (Lang::En, "broadcastHint") => "type a prompt or command and press Enter...",
        (Lang::Es, "broadcastSent") => "enviado a las consolas seleccionadas",
        (Lang::En, "broadcastSent") => "sent to selected consoles",
        (Lang::Es, "workspacesTitle") => "Proyectos recientes (clic para cambiar)",
        (Lang::En, "workspacesTitle") => "Recent workspaces (click to switch)",
        (Lang::Es, "searchHint") => "buscar en historial...",
        (Lang::En, "searchHint") => "search scrollback...",
        (Lang::Es, "jumpBottom") => "ir al final",
        (Lang::En, "jumpBottom") => "jump to bottom",
        (Lang::Es, "updateAvailable") => "Nueva version disponible en GitHub (clic para abrir)",
        (Lang::En, "updateAvailable") => "New version available on GitHub (click to open)",
        (Lang::Es, "activityDone") => "LISTO",
        (Lang::En, "activityDone") => "READY",
        (Lang::Es, "secSessions") => "00 // SESIONES",
        (Lang::En, "secSessions") => "00 // SESSIONS",
        (Lang::Es, "sessionsToggle") => "Mostrar u ocultar panel lateral de sesiones",
        (Lang::En, "sessionsToggle") => "Toggle sessions sidebar",
        (Lang::Es, "activeNow") => "ACTIVAS AHORA",
        (Lang::En, "activeNow") => "ACTIVE NOW",
        (Lang::Es, "recentSessions") => "ULTIMAS SESIONES",
        (Lang::En, "recentSessions") => "RECENT SESSIONS",
        (Lang::Es, "noActive") => "sin consolas abiertas",
        (Lang::En, "noActive") => "no open consoles",
        (Lang::Es, "noRecent") => "sin sesiones recientes",
        (Lang::En, "noRecent") => "no recent sessions",
        (Lang::Es, "removeRecent") => "Quitar de recientes",
        (Lang::En, "removeRecent") => "Remove from recent",

        // --- memoria .md (v2.1) ---
        (Lang::Es, "secMemory") => "MEMORIA (.MD)",
        (Lang::En, "secMemory") => "MEMORY (.MD)",
        (Lang::Es, "memoryBtn") => "MEM",
        (Lang::En, "memoryBtn") => "MEM",
        (Lang::Es, "memoryPick") => "ELEGIR .MD",
        (Lang::En, "memoryPick") => "PICK .MD",
        (Lang::Es, "memoryEdit") => "EDITAR",
        (Lang::En, "memoryEdit") => "EDIT",
        (Lang::Es, "memoryInject") => "INYECTAR",
        (Lang::En, "memoryInject") => "INJECT",
        (Lang::Es, "memoryInjectTip") => "Enviar el archivo de memoria .md como contexto a esta consola",
        (Lang::En, "memoryInjectTip") => "Send the active .md memory file as context to this console",
        (Lang::Es, "memoryInjectAllTip") => "Inyectar el archivo .md en la consola activa (o todas si no hay foco)",
        (Lang::En, "memoryInjectAllTip") => "Inject the .md file into the active console (or all if unfocused)",
        (Lang::Es, "memoryModalTitle") => "MEMORIA DE CONTEXTO (.MD)",
        (Lang::En, "memoryModalTitle") => "CONTEXT MEMORY (.MD)",
        (Lang::Es, "noMemory") => "sin archivo .md asignado",
        (Lang::En, "noMemory") => "no .md file assigned",
        (Lang::Es, "memorySaved") => "memoria .md guardada",
        (Lang::En, "memorySaved") => ".md memory saved",
        (Lang::Es, "memoryInjected") => "contexto .md inyectado en la consola",
        (Lang::En, "memoryInjected") => ".md context injected into console",
        (Lang::Es, "memoryPickTitle") => "Elegir archivo de memoria (.md)",
        (Lang::En, "memoryPickTitle") => "Choose memory file (.md)",

        _ => "",
    }
}

pub fn t_consoles(lang: Lang, n: usize) -> String {
    match lang {
        Lang::Es => {
            if n == 1 {
                "1 consola".into()
            } else {
                format!("{} consolas", n)
            }
        }
        Lang::En => {
            if n == 1 {
                "1 console".into()
            } else {
                format!("{} consoles", n)
            }
        }
    }
}

pub fn t_folder_set(lang: Lang, f: &str) -> String {
    match lang {
        Lang::Es => format!("carpeta: {}", f),
        Lang::En => format!("folder: {}", f),
    }
}

pub fn t_opened(lang: Lang, title: &str, f: &str) -> String {
    match lang {
        Lang::Es => format!("{} abierto en {}", title, f),
        Lang::En => format!("{} opened in {}", title, f),
    }
}

pub fn t_cannot_open(lang: Lang, m: &str) -> String {
    match lang {
        Lang::Es => format!("no se pudo abrir: {}", m),
        Lang::En => format!("could not open it: {}", m),
    }
}

pub fn t_session_ended(lang: Lang, code: i32) -> String {
    match lang {
        Lang::Es => format!("[sesion terminada con codigo {}]", code),
        Lang::En => format!("[session ended with code {}]", code),
    }
}

pub fn t_detected(lang: Lang, list: &str) -> String {
    match lang {
        Lang::Es => format!("detectados: {}", list),
        Lang::En => format!("found: {}", list),
    }
}

pub fn t_installing(lang: Lang, title: &str) -> String {
    match lang {
        Lang::Es => format!("instalando {}...", title),
        Lang::En => format!("installing {}...", title),
    }
}

pub fn t_installed(lang: Lang, title: &str) -> String {
    match lang {
        Lang::Es => format!("{} instalado y listo", title),
        Lang::En => format!("{} is installed and ready", title),
    }
}

pub fn t_install_stuck(lang: Lang, title: &str) -> String {
    match lang {
        Lang::Es => format!(
            "{} sigue sin aparecer; revisa la consola de instalacion",
            title
        ),
        Lang::En => format!(
            "{} still is not showing up; check the install console",
            title
        ),
    }
}

pub fn t_restoring(lang: Lang, n: usize) -> String {
    match lang {
        Lang::Es => {
            if n == 1 {
                "restaurando 1 consola...".into()
            } else {
                format!("restaurando {} consolas...", n)
            }
        }
        Lang::En => {
            if n == 1 {
                "restoring 1 console...".into()
            } else {
                format!("restoring {} consoles...", n)
            }
        }
    }
}

pub fn t_log_path(lang: Lang, p: &str) -> String {
    match lang {
        Lang::Es => format!("registro: {}", p),
        Lang::En => format!("log file: {}", p),
    }
}

pub fn t_install_hint(lang: Lang, how: &str, cmd: &str) -> String {
    match lang {
        Lang::Es => format!("No detectado. Haz clic para instalarlo con {}:\n{}", how, cmd),
        Lang::En => format!("Not found. Click to install it with {}:\n{}", how, cmd),
    }
}

pub fn t_not_in_path(lang: Lang, exe: &str) -> String {
    match lang {
        Lang::Es => format!("'{}' no esta en el PATH. Puedes intentarlo igual.", exe),
        Lang::En => format!("'{}' is not on your PATH. You can still try to run it.", exe),
    }
}

pub fn t_install_win(lang: Lang, title: &str) -> String {
    match lang {
        Lang::Es => format!("INSTALAR {}", title),
        Lang::En => format!("INSTALL {}", title),
    }
}

pub fn t_install_dialog(lang: Lang, title: &str, how: &str, cmd: &str) -> (String, String) {
    match lang {
        Lang::Es => (
            format!("Instalar {}", title),
            format!(
                "Se instalara {} con {}.\n\nSe ejecutara en una consola de la app:\n\n{}",
                title, how, cmd
            ),
        ),
        Lang::En => (
            format!("Install {}", title),
            format!(
                "{} will be installed with {}.\n\nThis will run in a console inside the app:\n\n{}",
                title, how, cmd
            ),
        ),
    }
}

pub fn t_at(lang: Lang, hhmm: &str) -> String {
    match lang {
        Lang::Es => format!("a las {}", hhmm),
        Lang::En => format!("at {}", hhmm),
    }
}

pub fn t_balance_detail(lang: Lang, cur: &str, granted: &str, topped: &str) -> String {
    match lang {
        Lang::Es => format!("{}: {} de regalo, {} recargado", cur, granted, topped),
        Lang::En => format!("{}: {} granted, {} topped up", cur, granted, topped),
    }
}

pub fn t_spent_detail(lang: Lang, total: &str) -> String {
    match lang {
        Lang::Es => format!("costo total acumulado: {}", total),
        Lang::En => format!("total cost so far: {}", total),
    }
}
