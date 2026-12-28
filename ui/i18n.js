(function () {
  "use strict";

  var SUPPORTED_LANGS = [
    { code: "en", label: "EN", name: "English" },
    { code: "it", label: "IT", name: "Italiano" },
    { code: "es", label: "ES", name: "Español" },
    { code: "fr", label: "FR", name: "Français" },
    { code: "de", label: "DE", name: "Deutsch" },
  ];

  var MESSAGES = {
    en: {
      "app.title": "Logitech G316 X 98",
      "app.subtitle": "Per-key RGB & LED Bar control",

      "nav.aria": "Main navigation",
      "nav.dashboard": "Dashboard",
      "nav.lights": "Lights",
      "nav.settings": "Settings",

      "header.connTitle": "HID++ connection status",
      "header.connWaiting": "Waiting…",
      "header.connConnected": "HID++ Connected",
      "header.connDisconnected": "Disconnected",
      "header.connSearching": "Searching…",
      "header.afkTitle": "System activity status",
      "header.afkActive": "ACTIVE",
      "header.afkIdle": "AFK",
      "header.languageAria": "Language",
      "header.shortcutsTitle": "Shortcuts & help (?)",
      "header.shortcutsAria": "Keyboard shortcuts",
      "header.minimizeTitle": "Minimize to system tray",
      "header.minimize": "Minimize",
      "header.exitTitle": "Close application",
      "header.exit": "Exit",

      "toast.title": "Click to dismiss",
      "toast.closeAria": "Dismiss notification",

      "shortcuts.title": "Shortcuts & controls",
      "shortcuts.closeAria": "Close dialog",
      "shortcuts.switchTabs": "Switch between Dashboard, Lights and Settings",
      "shortcuts.keyClick": "Click",
      "shortcuts.selectSingle": "Select a single key or LED zone",
      "shortcuts.addRemove": "Add or remove items from the selection",
      "shortcuts.keyDrag": "Drag area",
      "shortcuts.marquee": "Multi-select rectangle on the keyboard",
      "shortcuts.esc": "Close dialogs or clear selection in Lights",
      "shortcuts.help": "Open this quick reference panel",
      "shortcuts.close": "Close",

      "exit.title": "Close application?",
      "exit.body": "Closing the program will stop real-time RGB control for the Logitech G316 X 98. You can also minimize it to the system tray to keep it running in the background.",
      "exit.cancel": "Cancel",
      "exit.tray": "Minimize to tray",
      "exit.exit": "Exit",

      "dash.conn.title": "HID++ Connection",
      "dash.conn.reconnect": "Reconnect",
      "dash.conn.waiting": "Waiting for status…",
      "dash.conn.connected": "Connected",
      "dash.conn.disconnected": "Disconnected",
      "dash.conn.framesSent": "Frames sent:",

      "dash.afk.title": "Activity & AFK Status",
      "dash.afk.idle": "Idle",
      "dash.afk.autoAfk": "Auto-AFK",
      "dash.afk.enabled": "Enabled ({secs} s)",
      "dash.afk.disabled": "Disabled",
      "dash.afk.footer": "System idle detection",
      "dash.afk.configure": "Configure AFK →",

      "dash.sum.title": "Keys & Colors Summary",
      "dash.sum.openLights": "Open Lights",
      "dash.sum.allRainbow": "All Rainbow",
      "dash.sum.previewLabel": "Live hardware preview",
      "dash.sum.previewMeta": "{keys} keys · {zones} LED zones",
      "dash.sum.statKeyStatic": "Static Keys",
      "dash.sum.statKeyRainbow": "Rainbow Keys",
      "dash.sum.statBarStatic": "Static LED Bar",
      "dash.sum.statBarRainbow": "Rainbow LED Bar",
      "dash.sum.ratioStatic": "Static: {count} ({pct}%)",
      "dash.sum.ratioRainbow": "Rainbow: {count} ({pct}%)",
      "dash.sum.paletteTitle": "Configured color palette",
      "dash.sum.more": "+{count} more",
      "dash.sum.rainbow": "Rainbow",
      "dash.sum.emptyPalette": "No colors configured",

      "dash.cfg.title": "Configuration",
      "dash.cfg.busy": "Operation in progress…",
      "dash.cfg.save": "Save (.json)",
      "dash.cfg.saveAs": "Save as…",
      "dash.cfg.load": "Load (.json)",
      "dash.cfg.loadDialog": "Load from file…",
      "dash.cfg.activePath": "Active path",
      "dash.cfg.lastFile": "Last file:",
      "dash.cfg.noneSession": "None this session",
      "dash.cfg.time": "Time:",

      "dash.tooltip.keyFallback": "Key {index}",
      "dash.tooltip.zoneFallback": "Zone {index}",

      "lights.sel.none": "No selection",
      "lights.sel.one": "1 selected",
      "lights.sel.many": "{count} selected",
      "lights.btn.allKeys": "All keys",
      "lights.btn.lightBar": "LED bar",
      "lights.btn.selectAll": "Select all",
      "lights.btn.deselect": "Deselect",
      "lights.toolbar.hint": "Drag to select · Ctrl/Shift multi-select",
      "lights.btn.allRainbow": "All Rainbow",
      "lights.btn.allRainbowTitle": "Set all keys and the LED bar to Rainbow mode",

      "lights.bar.header": "Front LED Bar ({count} zones)",
      "lights.bar.zoneFallback": "Light Bar {label}",
      "lights.tooltip.keyFallback": "Key {index}",
      "lights.tooltip.zoneFallback": "Zone {index}",

      "lights.inspector.empty": "Select one or more keys or LED bar zones to edit their color.",
      "lights.inspector.active": "Editing: {targets}",
      "lights.inspector.keyOne": "1 key",
      "lights.inspector.keyMany": "{count} keys",
      "lights.inspector.zoneOne": "1 LED zone",
      "lights.inspector.zoneMany": "{count} LED zones",

      "lights.mode.static": "Static Color",
      "lights.mode.rainbow": "Color Wave",
      "lights.mode.rainbowFull": "Rainbow Full",
      "lights.mode.starlight": "Starlight",
      "lights.mode.reactiveRipple": "Reactive Ripple",
      "lights.effect.applySelection": "Apply to selection",
      "lights.effect.applyAll": "Apply to all",
      "lights.static.title": "Static Color",
      "lights.static.pickerAria": "Color picker",
      "lights.static.hex": "HEX",
      "lights.static.channelAria": "Channel {ch}",

      "lights.preset.logitechCyan": "Logitech Cyan",
      "lights.preset.white": "White",
      "lights.preset.electricBlue": "Electric Blue",
      "lights.preset.neonPurple": "Neon Purple",
      "lights.preset.crimsonRed": "Crimson Red",
      "lights.preset.emeraldGreen": "Emerald Green",
      "lights.preset.sunsetAmber": "Sunset Amber",
      "lights.preset.off": "Off",

      "lights.rainbow.title": "Color Wave",
      "lights.rainbow.desc": "Flows a continuous rainbow wave across keys and LED zones along the selected direction.",
      "lights.rainbow.apply": "Apply Color Wave to selection",
      "lights.rainbow.speed": "Global speed",
      "lights.rainbow.speedAria": "Rainbow speed in degrees per second",
      "lights.wave.direction": "Direction",
      "lights.wave.dir.left_to_right": "Left → Right",
      "lights.wave.dir.right_to_left": "Right → Left",
      "lights.wave.dir.top_to_bottom": "Top → Bottom",
      "lights.wave.dir.bottom_to_top": "Bottom → Top",
      "lights.wave.dir.center_out": "Center → Out",
      "lights.wave.dir.outside_in": "Outside → In",
      "lights.wave.width": "Wave width (Space)",
      "lights.wave.widthAria": "Wave spatial width multiplier",

      "lights.rainbowFull.title": "Rainbow Full",
      "lights.rainbowFull.desc": "All selected keys and LED zones cycle through the full color spectrum together synchronously.",

      "lights.starlight.title": "Starlight",
      "lights.starlight.desc": "Twinkles random keys that softly fade out over a customizable background.",
      "lights.starlight.bgMode": "Background mode",
      "lights.starlight.bgColorAria": "Starlight background color",
      "lights.starlight.starMode": "Star mode",
      "lights.starlight.starColorAria": "Starlight star color",
      "lights.starlight.layerMode.static": "Static color",
      "lights.starlight.layerMode.color_wave": "Color Wave",
      "lights.starlight.layerMode.rainbow_full": "Rainbow Full",
      "lights.starlight.count": "Random keys",
      "lights.starlight.countAria": "Number of simultaneously twinkling keys",
      "lights.starlight.fade": "Fade duration",
      "lights.starlight.fadeAria": "Starlight fade duration in milliseconds",

      "lights.ripple.title": "Reactive Ripple",
      "lights.ripple.desc": "Expands a glowing wave from each pressed key across the keyboard and LED bar.",
      "lights.ripple.colorMode": "Wave color",
      "lights.ripple.colorAria": "Reactive ripple color",
      "lights.ripple.colorMode.rainbow": "Rainbow",
      "lights.ripple.colorMode.static": "Static color",
      "lights.ripple.fade": "Fade duration",
      "lights.ripple.fadeAria": "Ripple fade duration in milliseconds",
      "lights.ripple.speed": "Wave speed",
      "lights.ripple.speedAria": "Ripple propagation speed in key units per second",

      "settings.autostart.title": "Start with Windows",
      "settings.autostart.subtitle": "Manage automatic background startup at sign-in.",
      "settings.autostart.label": "Start automatically with Windows minimized",
      "settings.autostart.hint": "Adds or removes the entry in the current user registry.",
      "settings.autostart.regKey": "Key:",
      "settings.autostart.regValue": "Value:",
      "settings.autostart.regArg": "Argument:",
      "settings.autostart.btnTray": "Minimize to system tray now",

      "settings.afk.title": "AFK / Idle Management",
      "settings.afk.subtitle": "Temporarily pauses RGB frame updates when the system is idle.",
      "settings.afk.label": "Auto-AFK",
      "settings.afk.hint": "Lets the keyboard play its native animation during idle periods.",
      "settings.afk.timeout": "Idle timeout",
      "settings.afk.note": "While AFK, the keyboard stops receiving RGB packets and plays its native idle animation; control resumes immediately on any key press or mouse movement.",

      "settings.info.title": "Application Info",
      "settings.info.subtitle": "Build details, developer and target device.",
      "settings.info.version": "Version:",
      "settings.info.developer": "Developer:",
      "settings.info.github": "GitHub:",
      "settings.info.hardware": "Hardware:",
    },

    it: {
      "app.title": "Logitech G316 X 98",
      "app.subtitle": "Controllo RGB per-tasto & Barra LED",

      "nav.aria": "Navigazione principale",
      "nav.dashboard": "Dashboard",
      "nav.lights": "Luci",
      "nav.settings": "Impostazioni",

      "header.connTitle": "Stato connessione HID++",
      "header.connWaiting": "In attesa…",
      "header.connConnected": "HID++ Connessa",
      "header.connDisconnected": "Disconnessa",
      "header.connSearching": "In ricerca…",
      "header.afkTitle": "Stato attività sistema",
      "header.afkActive": "ATTIVO",
      "header.afkIdle": "AFK",
      "header.languageAria": "Lingua",
      "header.shortcutsTitle": "Scorciatoie e guida (?)",
      "header.shortcutsAria": "Scorciatoie da tastiera",
      "header.minimizeTitle": "Riduci nella barra di sistema",
      "header.minimize": "Riduci",
      "header.exitTitle": "Chiudi l'applicazione",
      "header.exit": "Esci",

      "toast.title": "Clicca per chiudere",
      "toast.closeAria": "Chiudi notifica",

      "shortcuts.title": "Scorciatoie e controlli",
      "shortcuts.closeAria": "Chiudi finestra",
      "shortcuts.switchTabs": "Passa tra Dashboard, Luci e Impostazioni",
      "shortcuts.keyClick": "Click",
      "shortcuts.selectSingle": "Seleziona un singolo tasto o una zona LED",
      "shortcuts.addRemove": "Aggiunge o rimuove elementi dalla selezione",
      "shortcuts.keyDrag": "Trascina area",
      "shortcuts.marquee": "Selezione rettangolare multipla sulla tastiera",
      "shortcuts.esc": "Chiude le modali o azzera la selezione in Luci",
      "shortcuts.help": "Apre questo pannello di riferimento rapido",
      "shortcuts.close": "Chiudi",

      "exit.title": "Chiudere l'applicazione?",
      "exit.body": "Chiudendo il programma verrà interrotto il controllo RGB in tempo reale per la Logitech G316 X 98. Puoi anche ridurla nella barra di sistema per mantenerla attiva in background.",
      "exit.cancel": "Annulla",
      "exit.tray": "Riduci nella tray",
      "exit.exit": "Esci",

      "dash.conn.title": "Connessione HID++",
      "dash.conn.reconnect": "Riconnetti",
      "dash.conn.waiting": "In attesa di stato…",
      "dash.conn.connected": "Connesso",
      "dash.conn.disconnected": "Disconnesso",
      "dash.conn.framesSent": "Frame inviati:",

      "dash.afk.title": "Stato Attività & AFK",
      "dash.afk.idle": "Inattività",
      "dash.afk.autoAfk": "Auto-AFK",
      "dash.afk.enabled": "Attivo ({secs} s)",
      "dash.afk.disabled": "Disabilitato",
      "dash.afk.footer": "Rilevamento idle del sistema",
      "dash.afk.configure": "Configura AFK →",

      "dash.sum.title": "Riepilogo Tasti e Colori",
      "dash.sum.openLights": "Apri Luci",
      "dash.sum.allRainbow": "Tutti Rainbow",
      "dash.sum.previewLabel": "Anteprima hardware live",
      "dash.sum.previewMeta": "{keys} tasti · {zones} zone LED",
      "dash.sum.statKeyStatic": "Tasti Static",
      "dash.sum.statKeyRainbow": "Tasti Rainbow",
      "dash.sum.statBarStatic": "Barra LED Static",
      "dash.sum.statBarRainbow": "Barra LED Rainbow",
      "dash.sum.ratioStatic": "Static: {count} ({pct}%)",
      "dash.sum.ratioRainbow": "Rainbow: {count} ({pct}%)",
      "dash.sum.paletteTitle": "Palette colori configurati",
      "dash.sum.more": "+{count} altri",
      "dash.sum.rainbow": "Rainbow",
      "dash.sum.emptyPalette": "Nessun colore configurato",

      "dash.cfg.title": "Configurazione",
      "dash.cfg.busy": "Operazione in corso…",
      "dash.cfg.save": "Salva (.json)",
      "dash.cfg.saveAs": "Salva con nome…",
      "dash.cfg.load": "Carica (.json)",
      "dash.cfg.loadDialog": "Carica da file…",
      "dash.cfg.activePath": "Percorso attivo",
      "dash.cfg.lastFile": "Ultimo file:",
      "dash.cfg.noneSession": "Nessuno in questa sessione",
      "dash.cfg.time": "Orario:",

      "dash.tooltip.keyFallback": "Tasto {index}",
      "dash.tooltip.zoneFallback": "Zona {index}",

      "lights.sel.none": "Nessuna selezione",
      "lights.sel.one": "1 selezionato",
      "lights.sel.many": "{count} selezionati",
      "lights.btn.allKeys": "Tutti i tasti",
      "lights.btn.lightBar": "Barra LED",
      "lights.btn.selectAll": "Seleziona tutto",
      "lights.btn.deselect": "Deseleziona",
      "lights.toolbar.hint": "Trascina per selezionare · Ctrl/Shift multipla",
      "lights.btn.allRainbow": "Tutti Rainbow",
      "lights.btn.allRainbowTitle": "Imposta tutti i tasti e la barra LED in modalità Rainbow",

      "lights.bar.header": "Barra LED frontale ({count} zone)",
      "lights.bar.zoneFallback": "Barra LED {label}",
      "lights.tooltip.keyFallback": "Tasto {index}",
      "lights.tooltip.zoneFallback": "Zona {index}",

      "lights.inspector.empty": "Seleziona uno o più tasti o zone della barra LED per modificare il colore.",
      "lights.inspector.active": "Modifica attiva su: {targets}",
      "lights.inspector.keyOne": "1 tasto",
      "lights.inspector.keyMany": "{count} tasti",
      "lights.inspector.zoneOne": "1 zona LED",
      "lights.inspector.zoneMany": "{count} zone LED",

      "lights.mode.static": "Colore Fisso",
      "lights.mode.rainbow": "Onda Colore",
      "lights.mode.rainbowFull": "Arcobaleno Full",
      "lights.mode.starlight": "Stelle",
      "lights.mode.reactiveRipple": "Onda Reattiva",
      "lights.effect.applySelection": "Applica alla selezione",
      "lights.effect.applyAll": "Applica a tutti",
      "lights.static.title": "Colore Fisso (Static)",
      "lights.static.pickerAria": "Selettore colore",
      "lights.static.hex": "HEX",
      "lights.static.channelAria": "Canale {ch}",

      "lights.preset.logitechCyan": "Logitech Cyan",
      "lights.preset.white": "Bianco",
      "lights.preset.electricBlue": "Blu Elettrico",
      "lights.preset.neonPurple": "Viola Neon",
      "lights.preset.crimsonRed": "Rosso Cremisi",
      "lights.preset.emeraldGreen": "Verde Smeraldo",
      "lights.preset.sunsetAmber": "Ambra Tramonto",
      "lights.preset.off": "Spento",

      "lights.rainbow.title": "Onda Colore (Color Wave)",
      "lights.rainbow.desc": "Fa scorrere un'onda arcobaleno continua sui tasti e sulle zone LED nella direzione scelta.",
      "lights.rainbow.apply": "Applica Onda Colore alla selezione",
      "lights.rainbow.speed": "Velocità globale",
      "lights.rainbow.speedAria": "Velocità arcobaleno in gradi al secondo",
      "lights.wave.direction": "Direzione",
      "lights.wave.dir.left_to_right": "Sinistra → Destra",
      "lights.wave.dir.right_to_left": "Destra → Sinistra",
      "lights.wave.dir.top_to_bottom": "Alto → Basso",
      "lights.wave.dir.bottom_to_top": "Basso → Alto",
      "lights.wave.dir.center_out": "Centro → Esterno",
      "lights.wave.dir.outside_in": "Esterno → Centro",
      "lights.wave.width": "Ampiezza onda (Space)",
      "lights.wave.widthAria": "Moltiplicatore ampiezza spaziale dell'onda",

      "lights.rainbowFull.title": "Arcobaleno Full",
      "lights.rainbowFull.desc": "Tutti i tasti e le zone LED selezionate cambiano colore insieme in modo sincrono.",

      "lights.starlight.title": "Stelle (Starlight)",
      "lights.starlight.desc": "Illumina tasti casuali che sfumano dolcemente sopra uno sfondo configurabile.",
      "lights.starlight.bgMode": "Modalità sfondo",
      "lights.starlight.bgColorAria": "Colore sfondo Starlight",
      "lights.starlight.starMode": "Modalità stelle",
      "lights.starlight.starColorAria": "Colore stelle Starlight",
      "lights.starlight.layerMode.static": "Colore fisso",
      "lights.starlight.layerMode.color_wave": "Onda Colore",
      "lights.starlight.layerMode.rainbow_full": "Arcobaleno Full",
      "lights.starlight.count": "Tasti casuali",
      "lights.starlight.countAria": "Numero di tasti scintillanti contemporaneamente",
      "lights.starlight.fade": "Durata dissolvenza",
      "lights.starlight.fadeAria": "Durata dissolvenza Starlight in millisecondi",

      "lights.ripple.title": "Onda Reattiva (Reactive Ripple)",
      "lights.ripple.desc": "Espande un'onda luminosa da ogni tasto premuto su tastiera e barra LED.",
      "lights.ripple.colorMode": "Colore onda",
      "lights.ripple.colorAria": "Colore onda reattiva",
      "lights.ripple.colorMode.rainbow": "Arcobaleno",
      "lights.ripple.colorMode.static": "Colore fisso",
      "lights.ripple.fade": "Durata dissolvenza",
      "lights.ripple.fadeAria": "Durata dissolvenza onda reattiva in millisecondi",
      "lights.ripple.speed": "Velocità onda",
      "lights.ripple.speedAria": "Velocità di propagazione dell'onda in unità tasto al secondo",

      "settings.autostart.title": "Avvio con Windows",
      "settings.autostart.subtitle": "Gestisci l'esecuzione automatica in background all'accesso.",
      "settings.autostart.label": "Avvio automatico con Windows ridotto a icona",
      "settings.autostart.hint": "Aggiunge o rimuove la voce nel registro dell'utente corrente.",
      "settings.autostart.regKey": "Chiave:",
      "settings.autostart.regValue": "Valore:",
      "settings.autostart.regArg": "Argomento:",
      "settings.autostart.btnTray": "Riduci subito nella system tray",

      "settings.afk.title": "Gestione AFK / Idle",
      "settings.afk.subtitle": "Sospende temporaneamente l'invio di frame RGB quando il sistema è inattivo.",
      "settings.afk.label": "Auto-AFK",
      "settings.afk.hint": "Lascia alla tastiera l'animazione nativa durante i periodi di pausa.",
      "settings.afk.timeout": "Timeout inattività",
      "settings.afk.note": "Durante lo stato AFK la tastiera non riceve pacchetti RGB e riproduce la propria animazione nativa di inattività; il controllo riprende immediatamente alla pressione di un tasto o al movimento del mouse.",

      "settings.info.title": "Informazioni Applicazione",
      "settings.info.subtitle": "Dettagli build, sviluppatore e dispositivo target.",
      "settings.info.version": "Versione:",
      "settings.info.developer": "Sviluppatore:",
      "settings.info.github": "GitHub:",
      "settings.info.hardware": "Hardware:",
    },

    es: {
      "app.title": "Logitech G316 X 98",
      "app.subtitle": "Control RGB por tecla y barra LED",

      "nav.aria": "Navegación principal",
      "nav.dashboard": "Panel",
      "nav.lights": "Luces",
      "nav.settings": "Ajustes",

      "header.connTitle": "Estado de conexión HID++",
      "header.connWaiting": "Esperando…",
      "header.connConnected": "HID++ Conectado",
      "header.connDisconnected": "Desconectado",
      "header.connSearching": "Buscando…",
      "header.afkTitle": "Estado de actividad del sistema",
      "header.afkActive": "ACTIVO",
      "header.afkIdle": "AFK",
      "header.languageAria": "Idioma",
      "header.shortcutsTitle": "Atajos y ayuda (?)",
      "header.shortcutsAria": "Atajos de teclado",
      "header.minimizeTitle": "Minimizar a la bandeja del sistema",
      "header.minimize": "Minimizar",
      "header.exitTitle": "Cerrar aplicación",
      "header.exit": "Salir",

      "toast.title": "Haz clic para cerrar",
      "toast.closeAria": "Cerrar notificación",

      "shortcuts.title": "Atajos y controles",
      "shortcuts.closeAria": "Cerrar diálogo",
      "shortcuts.switchTabs": "Cambiar entre Panel, Luces y Ajustes",
      "shortcuts.keyClick": "Clic",
      "shortcuts.selectSingle": "Seleccionar una sola tecla o zona LED",
      "shortcuts.addRemove": "Añadir o quitar elementos de la selección",
      "shortcuts.keyDrag": "Arrastrar área",
      "shortcuts.marquee": "Selección rectangular múltiple en el teclado",
      "shortcuts.esc": "Cerrar diálogos o limpiar selección en Luces",
      "shortcuts.help": "Abrir este panel de referencia rápida",
      "shortcuts.close": "Cerrar",

      "exit.title": "¿Cerrar la aplicación?",
      "exit.body": "Al cerrar el programa se detendrá el control RGB en tiempo real para el Logitech G316 X 98. También puedes minimizarlo a la bandeja del sistema para mantenerlo activo en segundo plano.",
      "exit.cancel": "Cancelar",
      "exit.tray": "Minimizar a la bandeja",
      "exit.exit": "Salir",

      "dash.conn.title": "Conexión HID++",
      "dash.conn.reconnect": "Reconectar",
      "dash.conn.waiting": "Esperando estado…",
      "dash.conn.connected": "Conectado",
      "dash.conn.disconnected": "Desconectado",
      "dash.conn.framesSent": "Fotogramas enviados:",

      "dash.afk.title": "Actividad y estado AFK",
      "dash.afk.idle": "Inactividad",
      "dash.afk.autoAfk": "Auto-AFK",
      "dash.afk.enabled": "Activo ({secs} s)",
      "dash.afk.disabled": "Deshabilitado",
      "dash.afk.footer": "Detección de inactividad del sistema",
      "dash.afk.configure": "Configurar AFK →",

      "dash.sum.title": "Resumen de teclas y colores",
      "dash.sum.openLights": "Abrir Luces",
      "dash.sum.allRainbow": "Todo Arcoíris",
      "dash.sum.previewLabel": "Vista previa en vivo",
      "dash.sum.previewMeta": "{keys} teclas · {zones} zonas LED",
      "dash.sum.statKeyStatic": "Teclas estáticas",
      "dash.sum.statKeyRainbow": "Teclas arcoíris",
      "dash.sum.statBarStatic": "Barra LED estática",
      "dash.sum.statBarRainbow": "Barra LED arcoíris",
      "dash.sum.ratioStatic": "Estático: {count} ({pct}%)",
      "dash.sum.ratioRainbow": "Arcoíris: {count} ({pct}%)",
      "dash.sum.paletteTitle": "Paleta de colores configurados",
      "dash.sum.more": "+{count} más",
      "dash.sum.rainbow": "Arcoíris",
      "dash.sum.emptyPalette": "Sin colores configurados",

      "dash.cfg.title": "Configuración",
      "dash.cfg.busy": "Operación en curso…",
      "dash.cfg.save": "Guardar (.json)",
      "dash.cfg.saveAs": "Guardar como…",
      "dash.cfg.load": "Cargar (.json)",
      "dash.cfg.loadDialog": "Cargar desde archivo…",
      "dash.cfg.activePath": "Ruta activa",
      "dash.cfg.lastFile": "Último archivo:",
      "dash.cfg.noneSession": "Ninguno en esta sesión",
      "dash.cfg.time": "Hora:",

      "dash.tooltip.keyFallback": "Tecla {index}",
      "dash.tooltip.zoneFallback": "Zona {index}",

      "lights.sel.none": "Sin selección",
      "lights.sel.one": "1 seleccionado",
      "lights.sel.many": "{count} seleccionados",
      "lights.btn.allKeys": "Todas las teclas",
      "lights.btn.lightBar": "Barra LED",
      "lights.btn.selectAll": "Seleccionar todo",
      "lights.btn.deselect": "Deseleccionar",
      "lights.toolbar.hint": "Arrastra para seleccionar · Ctrl/Shift múltiple",
      "lights.btn.allRainbow": "Todo Arcoíris",
      "lights.btn.allRainbowTitle": "Establecer todas las teclas y la barra LED en modo Arcoíris",

      "lights.bar.header": "Barra LED frontal ({count} zonas)",
      "lights.bar.zoneFallback": "Barra LED {label}",
      "lights.tooltip.keyFallback": "Tecla {index}",
      "lights.tooltip.zoneFallback": "Zona {index}",

      "lights.inspector.empty": "Selecciona una o más teclas o zonas de la barra LED para editar su color.",
      "lights.inspector.active": "Editando: {targets}",
      "lights.inspector.keyOne": "1 tecla",
      "lights.inspector.keyMany": "{count} teclas",
      "lights.inspector.zoneOne": "1 zona LED",
      "lights.inspector.zoneMany": "{count} zonas LED",

      "lights.mode.static": "Color fijo",
      "lights.mode.rainbow": "Onda de Color",
      "lights.mode.rainbowFull": "Arcoíris Total",
      "lights.mode.starlight": "Estrellas",
      "lights.mode.reactiveRipple": "Onda Reactiva",
      "lights.effect.applySelection": "Aplicar a la selección",
      "lights.effect.applyAll": "Aplicar a todo",
      "lights.static.title": "Color fijo (Static)",
      "lights.static.pickerAria": "Selector de color",
      "lights.static.hex": "HEX",
      "lights.static.channelAria": "Canal {ch}",

      "lights.preset.logitechCyan": "Cian Logitech",
      "lights.preset.white": "Blanco",
      "lights.preset.electricBlue": "Azul eléctrico",
      "lights.preset.neonPurple": "Púrpura neón",
      "lights.preset.crimsonRed": "Rojo carmesí",
      "lights.preset.emeraldGreen": "Verde esmeralda",
      "lights.preset.sunsetAmber": "Ámbar atardecer",
      "lights.preset.off": "Apagado",

      "lights.rainbow.title": "Onda de Color (Color Wave)",
      "lights.rainbow.desc": "Desplaza una onda arcoíris continua por las teclas y zonas LED en la dirección elegida.",
      "lights.rainbow.apply": "Aplicar Onda de Color a la selección",
      "lights.rainbow.speed": "Velocidad global",
      "lights.rainbow.speedAria": "Velocidad del arcoíris en grados por segundo",
      "lights.wave.direction": "Dirección",
      "lights.wave.dir.left_to_right": "Izquierda → Derecha",
      "lights.wave.dir.right_to_left": "Derecha → Izquierda",
      "lights.wave.dir.top_to_bottom": "Arriba → Abajo",
      "lights.wave.dir.bottom_to_top": "Abajo → Arriba",
      "lights.wave.dir.center_out": "Centro → Fuera",
      "lights.wave.dir.outside_in": "Fuera → Centro",
      "lights.wave.width": "Ancho de onda (Space)",
      "lights.wave.widthAria": "Multiplicador de ancho espacial de la onda",

      "lights.rainbowFull.title": "Arcoíris Total",
      "lights.rainbowFull.desc": "Todas las teclas y zonas LED seleccionadas recorren el espectro juntas de forma sincronizada.",

      "lights.starlight.title": "Estrellas (Starlight)",
      "lights.starlight.desc": "Hace destellar teclas aleatorias que se desvanecen suavemente sobre un fondo configurable.",
      "lights.starlight.bgMode": "Modo de fondo",
      "lights.starlight.bgColorAria": "Color de fondo de Starlight",
      "lights.starlight.starMode": "Modo de estrellas",
      "lights.starlight.starColorAria": "Color de estrellas de Starlight",
      "lights.starlight.layerMode.static": "Color fijo",
      "lights.starlight.layerMode.color_wave": "Onda de Color",
      "lights.starlight.layerMode.rainbow_full": "Arcoíris Total",
      "lights.starlight.count": "Teclas aleatorias",
      "lights.starlight.countAria": "Número de teclas destellando simultáneamente",
      "lights.starlight.fade": "Duración del fundido",
      "lights.starlight.fadeAria": "Duración del fundido de Starlight en milisegundos",

      "lights.ripple.title": "Onda Reactiva (Reactive Ripple)",
      "lights.ripple.desc": "Expande una onda luminosa desde cada tecla pulsada por el teclado y la barra LED.",
      "lights.ripple.colorMode": "Color de onda",
      "lights.ripple.colorAria": "Color de onda reactiva",
      "lights.ripple.colorMode.rainbow": "Arcoíris",
      "lights.ripple.colorMode.static": "Color fijo",
      "lights.ripple.fade": "Duración del fundido",
      "lights.ripple.fadeAria": "Duración del fundido de la onda en milisegundos",
      "lights.ripple.speed": "Velocidad de onda",
      "lights.ripple.speedAria": "Velocidad de propagación de la onda en unidades de tecla por segundo",

      "settings.autostart.title": "Iniciar con Windows",
      "settings.autostart.subtitle": "Gestiona el inicio automático en segundo plano al iniciar sesión.",
      "settings.autostart.label": "Iniciar automáticamente con Windows minimizado",
      "settings.autostart.hint": "Añade o elimina la entrada en el registro del usuario actual.",
      "settings.autostart.regKey": "Clave:",
      "settings.autostart.regValue": "Valor:",
      "settings.autostart.regArg": "Argumento:",
      "settings.autostart.btnTray": "Minimizar ahora a la bandeja",

      "settings.afk.title": "Gestión AFK / Inactividad",
      "settings.afk.subtitle": "Pausa temporalmente las actualizaciones RGB cuando el sistema está inactivo.",
      "settings.afk.label": "Auto-AFK",
      "settings.afk.hint": "Permite que el teclado muestre su animación nativa durante las pausas.",
      "settings.afk.timeout": "Tiempo de inactividad",
      "settings.afk.note": "En modo AFK, el teclado deja de recibir paquetes RGB y reproduce su animación nativa de inactividad; el control se reanuda de inmediato al pulsar una tecla o mover el ratón.",

      "settings.info.title": "Información de la aplicación",
      "settings.info.subtitle": "Detalles de compilación, desarrollador y dispositivo.",
      "settings.info.version": "Versión:",
      "settings.info.developer": "Desarrollador:",
      "settings.info.github": "GitHub:",
      "settings.info.hardware": "Hardware:",
    },

    fr: {
      "app.title": "Logitech G316 X 98",
      "app.subtitle": "Contrôle RGB par touche et barre LED",

      "nav.aria": "Navigation principale",
      "nav.dashboard": "Tableau de bord",
      "nav.lights": "Lumières",
      "nav.settings": "Paramètres",

      "header.connTitle": "État de connexion HID++",
      "header.connWaiting": "En attente…",
      "header.connConnected": "HID++ Connecté",
      "header.connDisconnected": "Déconnecté",
      "header.connSearching": "Recherche…",
      "header.afkTitle": "État d'activité du système",
      "header.afkActive": "ACTIF",
      "header.afkIdle": "AFK",
      "header.languageAria": "Langue",
      "header.shortcutsTitle": "Raccourcis et aide (?)",
      "header.shortcutsAria": "Raccourcis clavier",
      "header.minimizeTitle": "Réduire dans la zone de notification",
      "header.minimize": "Réduire",
      "header.exitTitle": "Fermer l'application",
      "header.exit": "Quitter",

      "toast.title": "Cliquer pour fermer",
      "toast.closeAria": "Fermer la notification",

      "shortcuts.title": "Raccourcis et contrôles",
      "shortcuts.closeAria": "Fermer la fenêtre",
      "shortcuts.switchTabs": "Basculer entre Tableau de bord, Lumières et Paramètres",
      "shortcuts.keyClick": "Clic",
      "shortcuts.selectSingle": "Sélectionner une seule touche ou zone LED",
      "shortcuts.addRemove": "Ajouter ou retirer des éléments de la sélection",
      "shortcuts.keyDrag": "Glisser la zone",
      "shortcuts.marquee": "Sélection rectangulaire multiple sur le clavier",
      "shortcuts.esc": "Fermer les boîtes de dialogue ou effacer la sélection",
      "shortcuts.help": "Ouvrir ce panneau de référence rapide",
      "shortcuts.close": "Fermer",

      "exit.title": "Fermer l'application ?",
      "exit.body": "La fermeture du programme arrêtera le contrôle RGB en temps réel pour le Logitech G316 X 98. Vous pouvez aussi le réduire dans la zone de notification pour le garder actif en arrière-plan.",
      "exit.cancel": "Annuler",
      "exit.tray": "Réduire dans la barre",
      "exit.exit": "Quitter",

      "dash.conn.title": "Connexion HID++",
      "dash.conn.reconnect": "Reconnecter",
      "dash.conn.waiting": "En attente de l'état…",
      "dash.conn.connected": "Connecté",
      "dash.conn.disconnected": "Déconnecté",
      "dash.conn.framesSent": "Trames envoyées :",

      "dash.afk.title": "Activité et état AFK",
      "dash.afk.idle": "Inactivité",
      "dash.afk.autoAfk": "Auto-AFK",
      "dash.afk.enabled": "Actif ({secs} s)",
      "dash.afk.disabled": "Désactivé",
      "dash.afk.footer": "Détection d'inactivité du système",
      "dash.afk.configure": "Configurer AFK →",

      "dash.sum.title": "Résumé des touches et couleurs",
      "dash.sum.openLights": "Ouvrir Lumières",
      "dash.sum.allRainbow": "Tout Arc-en-ciel",
      "dash.sum.previewLabel": "Aperçu matériel en direct",
      "dash.sum.previewMeta": "{keys} touches · {zones} zones LED",
      "dash.sum.statKeyStatic": "Touches fixes",
      "dash.sum.statKeyRainbow": "Touches arc-en-ciel",
      "dash.sum.statBarStatic": "Barre LED fixe",
      "dash.sum.statBarRainbow": "Barre LED arc-en-ciel",
      "dash.sum.ratioStatic": "Fixe : {count} ({pct}%)",
      "dash.sum.ratioRainbow": "Arc-en-ciel : {count} ({pct}%)",
      "dash.sum.paletteTitle": "Palette de couleurs configurées",
      "dash.sum.more": "+{count} autres",
      "dash.sum.rainbow": "Arc-en-ciel",
      "dash.sum.emptyPalette": "Aucune couleur configurée",

      "dash.cfg.title": "Configuration",
      "dash.cfg.busy": "Opération en cours…",
      "dash.cfg.save": "Enregistrer (.json)",
      "dash.cfg.saveAs": "Enregistrer sous…",
      "dash.cfg.load": "Charger (.json)",
      "dash.cfg.loadDialog": "Charger un fichier…",
      "dash.cfg.activePath": "Chemin actif",
      "dash.cfg.lastFile": "Dernier fichier :",
      "dash.cfg.noneSession": "Aucun cette session",
      "dash.cfg.time": "Heure :",

      "dash.tooltip.keyFallback": "Touche {index}",
      "dash.tooltip.zoneFallback": "Zone {index}",

      "lights.sel.none": "Aucune sélection",
      "lights.sel.one": "1 sélectionné",
      "lights.sel.many": "{count} sélectionnés",
      "lights.btn.allKeys": "Toutes les touches",
      "lights.btn.lightBar": "Barre LED",
      "lights.btn.selectAll": "Tout sélectionner",
      "lights.btn.deselect": "Désélectionner",
      "lights.toolbar.hint": "Glisser pour sélectionner · Ctrl/Shift multiple",
      "lights.btn.allRainbow": "Tout Arc-en-ciel",
      "lights.btn.allRainbowTitle": "Passer toutes les touches et la barre LED en mode Arc-en-ciel",

      "lights.bar.header": "Barre LED frontale ({count} zones)",
      "lights.bar.zoneFallback": "Barre LED {label}",
      "lights.tooltip.keyFallback": "Touche {index}",
      "lights.tooltip.zoneFallback": "Zone {index}",

      "lights.inspector.empty": "Sélectionnez une ou plusieurs touches ou zones LED pour modifier leur couleur.",
      "lights.inspector.active": "Édition : {targets}",
      "lights.inspector.keyOne": "1 touche",
      "lights.inspector.keyMany": "{count} touches",
      "lights.inspector.zoneOne": "1 zone LED",
      "lights.inspector.zoneMany": "{count} zones LED",

      "lights.mode.static": "Couleur fixe",
      "lights.mode.rainbow": "Vague Couleur",
      "lights.mode.rainbowFull": "Arc-en-ciel Complet",
      "lights.mode.starlight": "Étoiles",
      "lights.mode.reactiveRipple": "Onde Réactive",
      "lights.effect.applySelection": "Appliquer à la sélection",
      "lights.effect.applyAll": "Appliquer à tout",
      "lights.static.title": "Couleur fixe (Static)",
      "lights.static.pickerAria": "Sélecteur de couleur",
      "lights.static.hex": "HEX",
      "lights.static.channelAria": "Canal {ch}",

      "lights.preset.logitechCyan": "Cyan Logitech",
      "lights.preset.white": "Blanc",
      "lights.preset.electricBlue": "Bleu électrique",
      "lights.preset.neonPurple": "Violet néon",
      "lights.preset.crimsonRed": "Rouge cramoisi",
      "lights.preset.emeraldGreen": "Vert émeraude",
      "lights.preset.sunsetAmber": "Ambre couchant",
      "lights.preset.off": "Éteint",

      "lights.rainbow.title": "Vague Couleur (Color Wave)",
      "lights.rainbow.desc": "Fait défiler une vague arc-en-ciel continue sur les touches et zones LED selon la direction choisie.",
      "lights.rainbow.apply": "Appliquer Vague Couleur à la sélection",
      "lights.rainbow.speed": "Vitesse globale",
      "lights.rainbow.speedAria": "Vitesse de l'arc-en-ciel en degrés par seconde",
      "lights.wave.direction": "Direction",
      "lights.wave.dir.left_to_right": "Gauche → Droite",
      "lights.wave.dir.right_to_left": "Droite → Gauche",
      "lights.wave.dir.top_to_bottom": "Haut → Bas",
      "lights.wave.dir.bottom_to_top": "Bas → Haut",
      "lights.wave.dir.center_out": "Centre → Extérieur",
      "lights.wave.dir.outside_in": "Extérieur → Centre",
      "lights.wave.width": "Largeur d'onde (Space)",
      "lights.wave.widthAria": "Multiplicateur de largeur spatiale de la vague",

      "lights.rainbowFull.title": "Arc-en-ciel Complet",
      "lights.rainbowFull.desc": "Toutes les touches et zones LED sélectionnées parcourent le spectre de façon synchrone.",

      "lights.starlight.title": "Étoiles (Starlight)",
      "lights.starlight.desc": "Fait scintiller des touches aléatoires qui s'estompent doucement sur un fond personnalisable.",
      "lights.starlight.bgMode": "Mode d'arrière-plan",
      "lights.starlight.bgColorAria": "Couleur d'arrière-plan Starlight",
      "lights.starlight.starMode": "Mode des étoiles",
      "lights.starlight.starColorAria": "Couleur des étoiles Starlight",
      "lights.starlight.layerMode.static": "Couleur fixe",
      "lights.starlight.layerMode.color_wave": "Vague Couleur",
      "lights.starlight.layerMode.rainbow_full": "Arc-en-ciel Complet",
      "lights.starlight.count": "Touches aléatoires",
      "lights.starlight.countAria": "Nombre de touches scintillant simultanément",
      "lights.starlight.fade": "Durée du fondu",
      "lights.starlight.fadeAria": "Durée du fondu Starlight en millisecondes",

      "lights.ripple.title": "Onde Réactive (Reactive Ripple)",
      "lights.ripple.desc": "Propage une onde lumineuse depuis chaque touche pressée sur le clavier et la barre LED.",
      "lights.ripple.colorMode": "Couleur de l'onde",
      "lights.ripple.colorAria": "Couleur de l'onde réactive",
      "lights.ripple.colorMode.rainbow": "Arc-en-ciel",
      "lights.ripple.colorMode.static": "Couleur fixe",
      "lights.ripple.fade": "Durée du fondu",
      "lights.ripple.fadeAria": "Durée du fondu de l'onde en millisecondes",
      "lights.ripple.speed": "Vitesse de l'onde",
      "lights.ripple.speedAria": "Vitesse de propagation de l'onde en unités touche par seconde",

      "settings.autostart.title": "Démarrer avec Windows",
      "settings.autostart.subtitle": "Gérez le démarrage automatique en arrière-plan à la connexion.",
      "settings.autostart.label": "Démarrer automatiquement avec Windows réduit",
      "settings.autostart.hint": "Ajoute ou supprime l'entrée dans le registre de l'utilisateur actuel.",
      "settings.autostart.regKey": "Clé :",
      "settings.autostart.regValue": "Valeur :",
      "settings.autostart.regArg": "Argument :",
      "settings.autostart.btnTray": "Réduire dans la zone de notification",

      "settings.afk.title": "Gestion AFK / Inactivité",
      "settings.afk.subtitle": "Suspend temporairement l'envoi des trames RGB lorsque le système est inactif.",
      "settings.afk.label": "Auto-AFK",
      "settings.afk.hint": "Laisse le clavier afficher son animation native pendant les pauses.",
      "settings.afk.timeout": "Délai d'inactivité",
      "settings.afk.note": "En mode AFK, le clavier ne reçoit plus de paquets RGB et joue son animation native d'inactivité ; le contrôle reprend immédiatement à l'appui d'une touche ou au mouvement de la souris.",

      "settings.info.title": "Informations sur l'application",
      "settings.info.subtitle": "Détails de compilation, développeur et périphérique cible.",
      "settings.info.version": "Version :",
      "settings.info.developer": "Développeur :",
      "settings.info.github": "GitHub :",
      "settings.info.hardware": "Matériel :",
    },

    de: {
      "app.title": "Logitech G316 X 98",
      "app.subtitle": "RGB-Steuerung pro Taste & LED-Leiste",

      "nav.aria": "Hauptnavigation",
      "nav.dashboard": "Übersicht",
      "nav.lights": "Lichter",
      "nav.settings": "Einstellungen",

      "header.connTitle": "HID++-Verbindungsstatus",
      "header.connWaiting": "Warte…",
      "header.connConnected": "HID++ Verbunden",
      "header.connDisconnected": "Getrennt",
      "header.connSearching": "Suche…",
      "header.afkTitle": "Systemaktivitätsstatus",
      "header.afkActive": "AKTIV",
      "header.afkIdle": "AFK",
      "header.languageAria": "Sprache",
      "header.shortcutsTitle": "Tastenkürzel & Hilfe (?)",
      "header.shortcutsAria": "Tastenkürzel",
      "header.minimizeTitle": "In den Infobereich minimieren",
      "header.minimize": "Minimieren",
      "header.exitTitle": "Anwendung schließen",
      "header.exit": "Beenden",

      "toast.title": "Zum Schließen klicken",
      "toast.closeAria": "Benachrichtigung schließen",

      "shortcuts.title": "Tastenkürzel & Steuerung",
      "shortcuts.closeAria": "Dialog schließen",
      "shortcuts.switchTabs": "Zwischen Übersicht, Lichter und Einstellungen wechseln",
      "shortcuts.keyClick": "Klick",
      "shortcuts.selectSingle": "Einzelne Taste oder LED-Zone auswählen",
      "shortcuts.addRemove": "Elemente zur Auswahl hinzufügen oder entfernen",
      "shortcuts.keyDrag": "Bereich ziehen",
      "shortcuts.marquee": "Rechteckige Mehrfachauswahl auf der Tastatur",
      "shortcuts.esc": "Dialoge schließen oder Auswahl in Lichter aufheben",
      "shortcuts.help": "Diese Kurzreferenz öffnen",
      "shortcuts.close": "Schließen",

      "exit.title": "Anwendung schließen?",
      "exit.body": "Beim Schließen des Programms wird die Echtzeit-RGB-Steuerung für die Logitech G316 X 98 beendet. Sie können sie auch in den Infobereich minimieren, um sie im Hintergrund weiterlaufen zu lassen.",
      "exit.cancel": "Abbrechen",
      "exit.tray": "In Infobereich",
      "exit.exit": "Beenden",

      "dash.conn.title": "HID++-Verbindung",
      "dash.conn.reconnect": "Neu verbinden",
      "dash.conn.waiting": "Warte auf Status…",
      "dash.conn.connected": "Verbunden",
      "dash.conn.disconnected": "Getrennt",
      "dash.conn.framesSent": "Gesendete Frames:",

      "dash.afk.title": "Aktivität & AFK-Status",
      "dash.afk.idle": "Inaktivität",
      "dash.afk.autoAfk": "Auto-AFK",
      "dash.afk.enabled": "Aktiv ({secs} s)",
      "dash.afk.disabled": "Deaktiviert",
      "dash.afk.footer": "System-Leerlauferkennung",
      "dash.afk.configure": "AFK konfigurieren →",

      "dash.sum.title": "Tasten- & Farbübersicht",
      "dash.sum.openLights": "Lichter öffnen",
      "dash.sum.allRainbow": "Alle Regenbogen",
      "dash.sum.previewLabel": "Live-Hardwarevorschau",
      "dash.sum.previewMeta": "{keys} Tasten · {zones} LED-Zonen",
      "dash.sum.statKeyStatic": "Statische Tasten",
      "dash.sum.statKeyRainbow": "Regenbogen-Tasten",
      "dash.sum.statBarStatic": "Statische LED-Leiste",
      "dash.sum.statBarRainbow": "Regenbogen-LED-Leiste",
      "dash.sum.ratioStatic": "Statisch: {count} ({pct}%)",
      "dash.sum.ratioRainbow": "Regenbogen: {count} ({pct}%)",
      "dash.sum.paletteTitle": "Konfigurierte Farbpalette",
      "dash.sum.more": "+{count} weitere",
      "dash.sum.rainbow": "Regenbogen",
      "dash.sum.emptyPalette": "Keine Farben konfiguriert",

      "dash.cfg.title": "Konfiguration",
      "dash.cfg.busy": "Vorgang läuft…",
      "dash.cfg.save": "Speichern (.json)",
      "dash.cfg.saveAs": "Speichern unter…",
      "dash.cfg.load": "Laden (.json)",
      "dash.cfg.loadDialog": "Aus Datei laden…",
      "dash.cfg.activePath": "Aktiver Pfad",
      "dash.cfg.lastFile": "Letzte Datei:",
      "dash.cfg.noneSession": "Keine in dieser Sitzung",
      "dash.cfg.time": "Uhrzeit:",

      "dash.tooltip.keyFallback": "Taste {index}",
      "dash.tooltip.zoneFallback": "Zone {index}",

      "lights.sel.none": "Keine Auswahl",
      "lights.sel.one": "1 ausgewählt",
      "lights.sel.many": "{count} ausgewählt",
      "lights.btn.allKeys": "Alle Tasten",
      "lights.btn.lightBar": "LED-Leiste",
      "lights.btn.selectAll": "Alle auswählen",
      "lights.btn.deselect": "Abwählen",
      "lights.toolbar.hint": "Ziehen zum Auswählen · Strg/Umschalt mehrfach",
      "lights.btn.allRainbow": "Alle Regenbogen",
      "lights.btn.allRainbowTitle": "Alle Tasten und die LED-Leiste auf Regenbogen setzen",

      "lights.bar.header": "Vordere LED-Leiste ({count} Zonen)",
      "lights.bar.zoneFallback": "LED-Leiste {label}",
      "lights.tooltip.keyFallback": "Taste {index}",
      "lights.tooltip.zoneFallback": "Zone {index}",

      "lights.inspector.empty": "Wählen Sie eine oder mehrere Tasten oder LED-Zonen aus, um deren Farbe zu ändern.",
      "lights.inspector.active": "Bearbeitung: {targets}",
      "lights.inspector.keyOne": "1 Taste",
      "lights.inspector.keyMany": "{count} Tasten",
      "lights.inspector.zoneOne": "1 LED-Zone",
      "lights.inspector.zoneMany": "{count} LED-Zonen",

      "lights.mode.static": "Feste Farbe",
      "lights.mode.rainbow": "Farbwelle",
      "lights.mode.rainbowFull": "Regenbogen Voll",
      "lights.mode.starlight": "Sternenlicht",
      "lights.mode.reactiveRipple": "Reaktive Welle",
      "lights.effect.applySelection": "Auf Auswahl anwenden",
      "lights.effect.applyAll": "Auf alle anwenden",
      "lights.static.title": "Feste Farbe (Static)",
      "lights.static.pickerAria": "Farbwähler",
      "lights.static.hex": "HEX",
      "lights.static.channelAria": "Kanal {ch}",

      "lights.preset.logitechCyan": "Logitech Cyan",
      "lights.preset.white": "Weiß",
      "lights.preset.electricBlue": "Elektrisches Blau",
      "lights.preset.neonPurple": "Neon-Violett",
      "lights.preset.crimsonRed": "Karmesinrot",
      "lights.preset.emeraldGreen": "Smaragdgrün",
      "lights.preset.sunsetAmber": "Bernstein",
      "lights.preset.off": "Aus",

      "lights.rainbow.title": "Farbwelle (Color Wave)",
      "lights.rainbow.desc": "Lässt eine kontinuierliche Regenbogenwelle in der gewählten Richtung über Tasten und LED-Zonen laufen.",
      "lights.rainbow.apply": "Farbwelle auf Auswahl anwenden",
      "lights.rainbow.speed": "Globale Geschwindigkeit",
      "lights.rainbow.speedAria": "Regenbogen-Geschwindigkeit in Grad pro Sekunde",
      "lights.wave.direction": "Richtung",
      "lights.wave.dir.left_to_right": "Links → Rechts",
      "lights.wave.dir.right_to_left": "Rechts → Links",
      "lights.wave.dir.top_to_bottom": "Oben → Unten",
      "lights.wave.dir.bottom_to_top": "Unten → Oben",
      "lights.wave.dir.center_out": "Mitte → Außen",
      "lights.wave.dir.outside_in": "Außen → Mitte",
      "lights.wave.width": "Wellenbreite (Space)",
      "lights.wave.widthAria": "Multiplikator für räumliche Wellenbreite",

      "lights.rainbowFull.title": "Regenbogen Voll",
      "lights.rainbowFull.desc": "Alle ausgewählten Tasten und LED-Zonen durchlaufen das Farbspektrum gleichzeitig und synchron.",

      "lights.starlight.title": "Sternenlicht (Starlight)",
      "lights.starlight.desc": "Lässt zufällige Tasten aufleuchten und sanft über einem anpassbaren Hintergrund ausblenden.",
      "lights.starlight.bgMode": "Hintergrundmodus",
      "lights.starlight.bgColorAria": "Starlight-Hintergrundfarbe",
      "lights.starlight.starMode": "Sternmodus",
      "lights.starlight.starColorAria": "Starlight-Sternfarbe",
      "lights.starlight.layerMode.static": "Feste Farbe",
      "lights.starlight.layerMode.color_wave": "Farbwelle",
      "lights.starlight.layerMode.rainbow_full": "Regenbogen Voll",
      "lights.starlight.count": "Zufällige Tasten",
      "lights.starlight.countAria": "Anzahl gleichzeitig funkelnder Tasten",
      "lights.starlight.fade": "Ausblenddauer",
      "lights.starlight.fadeAria": "Starlight-Ausblenddauer in Millisekunden",

      "lights.ripple.title": "Reaktive Welle (Reactive Ripple)",
      "lights.ripple.desc": "Breitet bei jedem Tastendruck eine Leuchtwelle über Tastatur und LED-Leiste aus.",
      "lights.ripple.colorMode": "Wellenfarbe",
      "lights.ripple.colorAria": "Farbe der reaktiven Welle",
      "lights.ripple.colorMode.rainbow": "Regenbogen",
      "lights.ripple.colorMode.static": "Feste Farbe",
      "lights.ripple.fade": "Ausblenddauer",
      "lights.ripple.fadeAria": "Wellen-Ausblenddauer in Millisekunden",
      "lights.ripple.speed": "Wellengeschwindigkeit",
      "lights.ripple.speedAria": "Ausbreitungsgeschwindigkeit in Tasteneinheiten pro Sekunde",

      "settings.autostart.title": "Mit Windows starten",
      "settings.autostart.subtitle": "Automatischen Hintergrundstart bei der Anmeldung verwalten.",
      "settings.autostart.label": "Automatisch minimiert mit Windows starten",
      "settings.autostart.hint": "Fügt den Eintrag in der Benutzer-Registry hinzu oder entfernt ihn.",
      "settings.autostart.regKey": "Schlüssel:",
      "settings.autostart.regValue": "Wert:",
      "settings.autostart.regArg": "Argument:",
      "settings.autostart.btnTray": "Jetzt in den Infobereich minimieren",

      "settings.afk.title": "AFK- / Leerlaufverwaltung",
      "settings.afk.subtitle": "Pausiert RGB-Updates vorübergehend, wenn das System inaktiv ist.",
      "settings.afk.label": "Auto-AFK",
      "settings.afk.hint": "Lässt die Tastatur in Pausen ihre native Animation abspielen.",
      "settings.afk.timeout": "Leerlauf-Timeout",
      "settings.afk.note": "Im AFK-Modus empfängt die Tastatur keine RGB-Pakete und spielt ihre native Leerlaufanimation ab; die Steuerung wird sofort bei jedem Tastendruck oder jeder Mausbewegung fortgesetzt.",

      "settings.info.title": "Anwendungsinformationen",
      "settings.info.subtitle": "Build-Details, Entwickler und Zielgerät.",
      "settings.info.version": "Version:",
      "settings.info.developer": "Entwickler:",
      "settings.info.github": "GitHub:",
      "settings.info.hardware": "Hardware:",
    },
  };

  var VALID_CODES = { en: true, it: true, es: true, fr: true, de: true };
  var currentLang = "en";
  var listeners = [];

  function normalizeLang(code) {
    if (typeof code !== "string") return "en";
    var clean = code.trim().toLowerCase().slice(0, 2);
    return VALID_CODES[clean] ? clean : "en";
  }

  function t(key, params) {
    var table = MESSAGES[currentLang] || MESSAGES.en;
    var template =
      Object.prototype.hasOwnProperty.call(table, key)
        ? table[key]
        : Object.prototype.hasOwnProperty.call(MESSAGES.en, key)
        ? MESSAGES.en[key]
        : key;

    if (!params || typeof params !== "object") {
      return template;
    }

    return template.replace(/\{([a-zA-Z0-9_]+)\}/g, function (match, name) {
      return Object.prototype.hasOwnProperty.call(params, name)
        ? String(params[name])
        : match;
    });
  }

  function getLanguage() {
    return currentLang;
  }

  function applyStaticTranslations(root) {
    var scope = root && typeof root.querySelectorAll === "function" ? root : document;

    var textNodes = scope.querySelectorAll("[data-i18n]");
    for (var i = 0; i < textNodes.length; i++) {
      var el = textNodes[i];
      var key = el.getAttribute("data-i18n");
      if (key) {
        el.textContent = t(key);
      }
    }

    var titleNodes = scope.querySelectorAll("[data-i18n-title]");
    for (var j = 0; j < titleNodes.length; j++) {
      var tEl = titleNodes[j];
      var tKey = tEl.getAttribute("data-i18n-title");
      if (tKey) {
        tEl.setAttribute("title", t(tKey));
      }
    }

    var ariaNodes = scope.querySelectorAll("[data-i18n-aria-label]");
    for (var k = 0; k < ariaNodes.length; k++) {
      var aEl = ariaNodes[k];
      var aKey = aEl.getAttribute("data-i18n-aria-label");
      if (aKey) {
        aEl.setAttribute("aria-label", t(aKey));
      }
    }
  }

  function setLanguage(code, force) {
    var next = normalizeLang(code);
    var changed = next !== currentLang;
    currentLang = next;

    if (typeof document !== "undefined") {
      if (document.documentElement) {
        document.documentElement.lang = currentLang;
      }
      document.title = t("app.title");
      applyStaticTranslations(document);
    }

    if (changed || force) {
      for (var i = 0; i < listeners.length; i++) {
        try {
          listeners[i](currentLang);
        } catch (err) {
          console.error("[G316X] i18n listener error:", err);
        }
      }
    }
    return currentLang;
  }

  function onChange(listener) {
    if (typeof listener === "function") {
      listeners.push(listener);
    }
  }

  window.G316X_I18N = {
    SUPPORTED_LANGS: SUPPORTED_LANGS,
    normalizeLang: normalizeLang,
    t: t,
    getLanguage: getLanguage,
    setLanguage: setLanguage,
    applyStaticTranslations: applyStaticTranslations,
    onChange: onChange,
  };
})();
