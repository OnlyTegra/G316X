(function () {
  "use strict";

  var G = (window.G316X = window.G316X || {});

  function sendIpc(cmd) { if (G.sendIpc) G.sendIpc(cmd); }
  function t(key, params) { return window.G316X_I18N ? window.G316X_I18N.t(key, params) : key; }
  function syncSliderFill(s) { if (G.syncSliderFill) G.syncSliderFill(s); }
  function makeIcon(paths, size) { return G.createSvgIcon ? G.createSvgIcon(paths, size || 14, 1.75) : document.createTextNode(""); }

  function el(tag, className, text) {
    var node = document.createElement(tag);
    if (className) node.className = className;
    if (text !== undefined && text !== null) node.textContent = text;
    return node;
  }

  var ICON_CPU = [
    { tag: "rect", x: 4, y: 4, width: 8, height: 8, rx: 1 },
    { tag: "path", d: "M6 2v2M10 2v2M6 12v2M10 12v2M2 6h2M2 10h2M12 6h2M12 10h2" },
  ];
  var ICON_CLOCK = [
    { tag: "circle", cx: 8, cy: 8, r: 6 },
    { tag: "path", d: "M8 4.8v3.4l2.2 1.4" },
  ];
  var ICON_POWER = [
    { tag: "path", d: "M8 2.2v5.3" },
    { tag: "path", d: "M4.6 4.1a5.2 5.2 0 1 0 6.8 0" },
  ];
  var ICON_INFO = [
    { tag: "circle", cx: 8, cy: 8, r: 6 },
    { tag: "path", d: "M8 7.2v3.6" },
    { tag: "circle", cx: 8, cy: 5.1, r: 0.55, fill: "currentColor", stroke: "none" },
  ];
  var ICON_EXT = [
    { tag: "path", d: "M6.5 3.5H3.5a1 1 0 0 0-1 1v8a1 1 0 0 0 1 1h8a1 1 0 0 0 1-1v-3" },
    { tag: "path", d: "M9.5 2.5h4v4M13.5 2.5 7.5 8.5" },
  ];
  var ICON_WARN = [
    { tag: "path", d: "M8 2 1.8 13h12.4L8 2z" },
    { tag: "path", d: "M8 6.2v3.2" },
    { tag: "circle", cx: 8, cy: 11.2, r: 0.5, fill: "currentColor", stroke: "none" },
  ];

  var refs = null;
  var isDraggingTimeout = false;
  var timeoutThrottleTimer = null;
  var pendingTimeoutVal = null;
  var pendingAutostart = null;
  var pendingAutostartAt = 0;
  var pendingBackendPref = null;
  var pendingBackendPrefAt = 0;
  var currentGithubUrl = "";
  var i18nBound = false;

  function makeCardHeader(titleText, iconPaths) {
    var head = el("div", "card-header");
    var titleGroup = el("div", "card-title-group");
    var ico = makeIcon(iconPaths, 14);
    if (ico.classList) ico.classList.add("card-icon");
    titleGroup.appendChild(ico);
    var title = el("h2", "card-title", titleText);
    titleGroup.appendChild(title);
    head.appendChild(titleGroup);
    return { root: head, title: title };
  }

  function makeSwitchRow(labelText, hintText, id, onToggle) {
    var row = el("label", "switch-row");
    row.htmlFor = id;
    var textWrap = el("span", "switch-text");
    var label = el("span", "switch-label", labelText);
    var hint = el("span", "switch-hint", hintText);
    textWrap.appendChild(label);
    textWrap.appendChild(hint);

    var sw = el("span", "switch");
    var input = document.createElement("input");
    input.type = "checkbox";
    input.id = id;
    sw.appendChild(input);
    sw.appendChild(el("span", "switch-slider"));

    input.addEventListener("change", function () { onToggle(!!input.checked); });
    row.appendChild(textWrap);
    row.appendChild(sw);
    return { row: row, input: input, label: label, hint: hint };
  }

  function sendAfkTimeoutThrottled(secs, immediate) {
    if (immediate) {
      if (timeoutThrottleTimer) { clearTimeout(timeoutThrottleTimer); timeoutThrottleTimer = null; }
      pendingTimeoutVal = null;
      sendIpc({ type: "setAfkTimeoutSecs", secs: secs });
      return;
    }
    pendingTimeoutVal = secs;
    if (!timeoutThrottleTimer) {
      timeoutThrottleTimer = setTimeout(function () {
        timeoutThrottleTimer = null;
        if (pendingTimeoutVal !== null) {
          var v = pendingTimeoutVal;
          pendingTimeoutVal = null;
          sendIpc({ type: "setAfkTimeoutSecs", secs: v });
        }
      }, 80);
    }
  }

  function applySettingsTranslations() {
    if (!refs) return;
    refs.backendHeader.title.textContent = t("settings.backend.title");
    refs.backendPrefLabel.textContent = t("settings.backend.prefLabel");
    refs.backendBtns.sdk.textContent = t("settings.backend.sdk");
    refs.backendBtns.lamp_array.textContent = t("settings.backend.lamp_array");
    refs.backendBtns.hid.textContent = t("settings.backend.hid");
    refs.backendBtns.auto.textContent = t("settings.backend.auto");
    refs.backendNote.textContent = t("settings.backend.note");
    refs.lampOpenBtn.textContent = t("settings.backend.openWinLighting");
    refs.gammaSwitch.label.textContent = t("settings.backend.gammaLabel");
    refs.gammaSwitch.hint.textContent = t("settings.backend.gammaHint");

    refs.afkHeader.title.textContent = t("settings.afk.title");
    refs.afkSwitch.label.textContent = t("settings.afk.label");
    refs.afkSwitch.hint.textContent = t("settings.afk.hint");
    refs.timeoutLabel.textContent = t("settings.afk.timeout");

    refs.autostartHeader.title.textContent = t("settings.autostart.title");
    refs.autostartSwitch.label.textContent = t("settings.autostart.label");
    refs.autostartSwitch.hint.textContent = t("settings.autostart.hint");
    refs.regSummary.textContent = t("settings.autostart.details");
    refs.kvKeyLabel.textContent = t("settings.autostart.regKey");
    refs.kvValLabel.textContent = t("settings.autostart.regValue");
    refs.kvArgLabel.textContent = t("settings.autostart.regArg");
    refs.btnTray.textContent = t("settings.autostart.btnTray");

    refs.infoHeader.title.textContent = t("settings.info.title");
    refs.kvVerLabel.textContent = t("settings.info.version");
    refs.kvDevLabel.textContent = t("settings.info.developer");
    refs.kvGhLabel.textContent = t("settings.info.github");
    refs.kvHwLabel.textContent = t("settings.info.hardware");
  }

  function buildSkeleton(container) {
    container.textContent = "";
    var stack = el("div", "settings-stack");

    // 1. Hardware Backend & Color Pipeline
    var cardBackend = el("section", "card");
    var backendHeader = makeCardHeader(t("settings.backend.title"), ICON_CPU);
    cardBackend.appendChild(backendHeader.root);

    var prefWrap = el("div", "control-group");
    var backendPrefLabel = el("span", "control-label", t("settings.backend.prefLabel"));
    var seg = el("div", "segmented-control");
    seg.setAttribute("role", "group");

    var backendBtns = {};
    ["sdk", "lamp_array", "hid", "auto"].forEach(function (pref) {
      var btn = el("button", "seg-btn", t("settings.backend." + pref));
      btn.type = "button";
      btn.dataset.pref = pref;
      btn.addEventListener("click", function () {
        pendingBackendPref = pref;
        pendingBackendPrefAt = Date.now();
        updateBackendButtons(pref);
        sendIpc({ type: "setBackendPreference", preference: pref });
      });
      backendBtns[pref] = btn;
      seg.appendChild(btn);
    });
    prefWrap.appendChild(backendPrefLabel);
    prefWrap.appendChild(seg);
    cardBackend.appendChild(prefWrap);

    var backendNote = el("p", "muted-note", t("settings.backend.note"));
    cardBackend.appendChild(backendNote);

    var lampBox = el("div", "lamp-helper-box");
    lampBox.style.display = "none";
    var lampStatus = el("p", "lamp-helper-text", t("settings.backend.lampUnavailable"));
    var lampOpenBtn = el("button", "btn btn-sm", t("settings.backend.openWinLighting"));
    lampOpenBtn.type = "button";
    lampOpenBtn.addEventListener("click", function () {
      sendIpc({ type: "openExternalUrl", url: "ms-settings:personalization-lighting" });
    });
    lampBox.appendChild(lampStatus);
    lampBox.appendChild(lampOpenBtn);
    cardBackend.appendChild(lampBox);

    var gammaSwitch = makeSwitchRow(
      t("settings.backend.gammaLabel"),
      t("settings.backend.gammaHint"),
      "settings-gamma-toggle",
      function (enabled) {
        sendIpc({ type: "setEffectParams", params: { gammaCorrection: enabled } });
      }
    );
    cardBackend.appendChild(gammaSwitch.row);
    stack.appendChild(cardBackend);

    // 2. AFK / Idle Management
    var cardAfk = el("section", "card");
    var afkHeader = makeCardHeader(t("settings.afk.title"), ICON_CLOCK);
    cardAfk.appendChild(afkHeader.root);

    var afkSwitch = makeSwitchRow(
      t("settings.afk.label"),
      t("settings.afk.hint"),
      "settings-afk-toggle",
      function (enabled) {
        sendIpc({ type: "setAfkEnabled", enabled: enabled });
      }
    );
    cardAfk.appendChild(afkSwitch.row);

    var timeoutGroup = el("div", "control-group");
    var tHead = el("div", "control-header");
    var timeoutLabel = el("label", "control-label", t("settings.afk.timeout"));
    timeoutLabel.htmlFor = "settings-afk-timeout";
    var timeoutBadge = el("span", "value-badge tabular-nums", "60 s");
    tHead.appendChild(timeoutLabel);
    tHead.appendChild(timeoutBadge);

    var timeoutSlider = document.createElement("input");
    timeoutSlider.type = "range";
    timeoutSlider.id = "settings-afk-timeout";
    timeoutSlider.className = "range-slider";
    timeoutSlider.min = "10";
    timeoutSlider.max = "600";
    timeoutSlider.step = "5";
    timeoutSlider.value = "60";
    syncSliderFill(timeoutSlider);

    timeoutSlider.addEventListener("pointerdown", function () { isDraggingTimeout = true; });
    timeoutSlider.addEventListener("pointerup", function () { isDraggingTimeout = false; });
    timeoutSlider.addEventListener("pointercancel", function () { isDraggingTimeout = false; });
    timeoutSlider.addEventListener("input", function () {
      var secs = Number(timeoutSlider.value);
      timeoutBadge.textContent = secs + " s";
      syncSliderFill(timeoutSlider);
      sendAfkTimeoutThrottled(secs, false);
    });
    timeoutSlider.addEventListener("change", function () {
      isDraggingTimeout = false;
      var secs = Number(timeoutSlider.value);
      timeoutBadge.textContent = secs + " s";
      syncSliderFill(timeoutSlider);
      sendAfkTimeoutThrottled(secs, true);
    });

    var bounds = el("div", "range-bounds tabular-nums");
    bounds.appendChild(el("span", null, "10 s"));
    bounds.appendChild(el("span", null, "600 s"));
    timeoutGroup.appendChild(tHead);
    timeoutGroup.appendChild(timeoutSlider);
    timeoutGroup.appendChild(bounds);
    cardAfk.appendChild(timeoutGroup);
    stack.appendChild(cardAfk);

    // 3. Windows Startup
    var cardAuto = el("section", "card");
    var autostartHeader = makeCardHeader(t("settings.autostart.title"), ICON_POWER);
    cardAuto.appendChild(autostartHeader.root);

    var autostartSwitch = makeSwitchRow(
      t("settings.autostart.label"),
      t("settings.autostart.hint"),
      "settings-autostart-toggle",
      function (enabled) {
        pendingAutostart = enabled;
        pendingAutostartAt = Date.now();
        sendIpc({ type: "setAutostart", enabled: enabled });
      }
    );
    cardAuto.appendChild(autostartSwitch.row);

    var autostartError = el("div", "alert alert-err");
    autostartError.style.display = "none";
    autostartError.setAttribute("role", "alert");
    autostartError.appendChild(makeIcon(ICON_WARN, 14));
    var autostartErrorText = el("span", "alert-text", "");
    autostartError.appendChild(autostartErrorText);
    cardAuto.appendChild(autostartError);

    var details = el("details", "settings-details");
    var regSummary = el("summary", "settings-details-summary", t("settings.autostart.details"));
    details.appendChild(regSummary);

    var regGrid = el("div", "kv-grid");
    var kvKeyLabel = el("div", "kv-label", t("settings.autostart.regKey"));
    var regKey = el("div", "kv-value mono", "—");
    var kvValLabel = el("div", "kv-label", t("settings.autostart.regValue"));
    var regValue = el("div", "kv-value mono", "—");
    var kvArgLabel = el("div", "kv-label", t("settings.autostart.regArg"));
    var regArg = el("div", "kv-value mono", "—");
    regGrid.appendChild(kvKeyLabel); regGrid.appendChild(regKey);
    regGrid.appendChild(kvValLabel); regGrid.appendChild(regValue);
    regGrid.appendChild(kvArgLabel); regGrid.appendChild(regArg);
    details.appendChild(regGrid);
    cardAuto.appendChild(details);

    var btnRow = el("div", "card-actions");
    var btnTray = el("button", "btn btn-secondary btn-sm", t("settings.autostart.btnTray"));
    btnTray.type = "button";
    btnTray.addEventListener("click", function () { sendIpc({ type: "minimizeToTray" }); });
    btnRow.appendChild(btnTray);
    cardAuto.appendChild(btnRow);
    stack.appendChild(cardAuto);

    // 4. About
    var cardInfo = el("section", "card");
    var infoHeader = makeCardHeader(t("settings.info.title"), ICON_INFO);
    cardInfo.appendChild(infoHeader.root);

    var infoGrid = el("div", "kv-grid");
    var kvVerLabel = el("div", "kv-label", t("settings.info.version"));
    var metaVersion = el("div", "kv-value mono tabular-nums", "—");
    var kvDevLabel = el("div", "kv-label", t("settings.info.developer"));
    var metaDeveloper = el("div", "kv-value", "—");
    var kvGhLabel = el("div", "kv-label", t("settings.info.github"));
    var kvGhVal = el("div", "kv-value");
    var ghLink = el("a", "ext-link", "");
    ghLink.href = "#";
    var ghText = el("span", "", "—");
    ghLink.appendChild(ghText);
    ghLink.appendChild(makeIcon(ICON_EXT, 12));
    ghLink.addEventListener("click", function (ev) {
      ev.preventDefault();
      if (currentGithubUrl) sendIpc({ type: "openExternalUrl", url: currentGithubUrl });
    });
    kvGhVal.appendChild(ghLink);
    var kvHwLabel = el("div", "kv-label", t("settings.info.hardware"));
    var metaHardware = el("div", "kv-value mono", "—");

    infoGrid.appendChild(kvVerLabel); infoGrid.appendChild(metaVersion);
    infoGrid.appendChild(kvDevLabel); infoGrid.appendChild(metaDeveloper);
    infoGrid.appendChild(kvGhLabel); infoGrid.appendChild(kvGhVal);
    infoGrid.appendChild(kvHwLabel); infoGrid.appendChild(metaHardware);
    cardInfo.appendChild(infoGrid);
    stack.appendChild(cardInfo);

    container.appendChild(stack);

    refs = {
      container: container,
      backendHeader: backendHeader,
      backendPrefLabel: backendPrefLabel,
      backendBtns: backendBtns,
      backendNote: backendNote,
      lampBox: lampBox,
      lampStatus: lampStatus,
      lampOpenBtn: lampOpenBtn,
      gammaSwitch: gammaSwitch,
      afkHeader: afkHeader,
      afkSwitch: afkSwitch,
      timeoutLabel: timeoutLabel,
      timeoutGroup: timeoutGroup,
      timeoutSlider: timeoutSlider,
      timeoutBadge: timeoutBadge,
      autostartHeader: autostartHeader,
      autostartSwitch: autostartSwitch,
      autostartError: autostartError,
      autostartErrorText: autostartErrorText,
      regSummary: regSummary,
      kvKeyLabel: kvKeyLabel, regKey: regKey,
      kvValLabel: kvValLabel, regValue: regValue,
      kvArgLabel: kvArgLabel, regArg: regArg,
      btnTray: btnTray,
      infoHeader: infoHeader,
      kvVerLabel: kvVerLabel, metaVersion: metaVersion,
      kvDevLabel: kvDevLabel, metaDeveloper: metaDeveloper,
      kvGhLabel: kvGhLabel, ghLink: ghLink, ghText: ghText,
      kvHwLabel: kvHwLabel, metaHardware: metaHardware,
    };

    if (!i18nBound && window.G316X_I18N && window.G316X_I18N.onChange) {
      i18nBound = true;
      window.G316X_I18N.onChange(applySettingsTranslations);
    }
  }

  function updateBackendButtons(pref) {
    if (!refs) return;
    ["sdk", "hid", "auto"].forEach(function (p) {
      var btn = refs.backendBtns[p];
      if (!btn) return;
      var active = p === pref;
      btn.classList.toggle("active", active);
      btn.setAttribute("aria-pressed", String(active));
    });
  }

  G.renderSettings = function (state) {
    var container = document.getElementById("tab-settings");
    if (!container || !state) return;
    if (!refs || refs.container !== container) buildSkeleton(container);

    // 1. Backend preference & gamma
    var conn = state.connection || {};
    var pref = conn.backendPreference || conn.backendMode || "sdk";
    if (pendingBackendPref !== null) {
      if (pref === pendingBackendPref || Date.now() - pendingBackendPrefAt > 800) {
        pendingBackendPref = null;
      } else {
        pref = pendingBackendPref;
      }
    }
    updateBackendButtons(pref);

    var showLampBox = pref === "lamp_array" || conn.backendMode === "lamp_array" || conn.lamparrayUnavailable === true;
    refs.lampBox.style.display = showLampBox ? "" : "none";
    if (showLampBox) {
      var isAvail = conn.backendMode === "lamp_array" && conn.connected === true && !conn.lamparrayUnavailable;
      refs.lampBox.classList.toggle("is-available", isAvail);
      refs.lampStatus.textContent = isAvail
        ? t("settings.backend.lampAvailable")
        : t("settings.backend.lampUnavailable");
    }

    var ep = state.effectParams || {};
    var gamma = ep.gammaCorrection !== false;
    if (refs.gammaSwitch.input.checked !== gamma) {
      refs.gammaSwitch.input.checked = gamma;
    }

    // 2. AFK
    var afkEnabled = !!state.afkEnabled;
    if (refs.afkSwitch.input.checked !== afkEnabled) {
      refs.afkSwitch.input.checked = afkEnabled;
    }
    refs.timeoutSlider.disabled = !afkEnabled;
    refs.timeoutGroup.classList.toggle("is-disabled", !afkEnabled);
    if (!isDraggingTimeout) {
      var secs = Math.max(10, Math.min(600, Math.round(Number(state.afkTimeoutSecs) || 60)));
      refs.timeoutSlider.value = String(secs);
      refs.timeoutBadge.textContent = secs + " s";
      syncSliderFill(refs.timeoutSlider);
    }

    // 3. Autostart
    var auto = state.autostart || {};
    var enabled = !!auto.enabled;
    var errText = typeof auto.error === "string" ? auto.error.trim() : "";
    if (pendingAutostart !== null) {
      if (errText || enabled === pendingAutostart || Date.now() - pendingAutostartAt > 500) {
        pendingAutostart = null;
      }
    }
    var effEnabled = pendingAutostart !== null ? pendingAutostart : enabled;
    if (refs.autostartSwitch.input.checked !== effEnabled) {
      refs.autostartSwitch.input.checked = effEnabled;
    }
    if (errText) {
      refs.autostartErrorText.textContent = errText;
      refs.autostartError.style.display = "";
    } else {
      refs.autostartError.style.display = "none";
    }
    refs.regKey.textContent = auto.registryKey || "—";
    refs.regValue.textContent = auto.valueName || "—";
    refs.regArg.textContent = auto.argument || "—";

    // 4. About
    var meta = state.metadata || {};
    refs.metaVersion.textContent = meta.version ? "v" + String(meta.version).replace(/^v/i, "") : "—";
    refs.metaDeveloper.textContent = meta.developer || "—";
    refs.metaHardware.textContent = meta.hardware || "—";
    currentGithubUrl = typeof meta.githubUrl === "string" ? meta.githubUrl : "";
    refs.ghText.textContent = currentGithubUrl || "—";
    refs.ghLink.href = currentGithubUrl || "#";
  };
})();
