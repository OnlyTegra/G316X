(function () {
  "use strict";

  window.G316X = window.G316X || {};

  function sendIpc(cmd) {
    if (window.G316X && typeof window.G316X.sendIpc === "function") {
      window.G316X.sendIpc(cmd);
    }
  }

  function t(key, params) {
    if (window.G316X_I18N && typeof window.G316X_I18N.t === "function") {
      return window.G316X_I18N.t(key, params);
    }
    return key;
  }

  function syncSliderFill(slider) {
    if (window.G316X && typeof window.G316X.syncSliderFill === "function") {
      window.G316X.syncSliderFill(slider);
    }
  }

  function makeIcon(paths, size, strokeWidth) {
    if (window.G316X && typeof window.G316X.createSvgIcon === "function") {
      return window.G316X.createSvgIcon(paths, size || 15, strokeWidth || 1.7);
    }
    return document.createTextNode("");
  }

  function el(tag, className, text) {
    var node = document.createElement(tag);
    if (className) node.className = className;
    if (text !== undefined && text !== null) node.textContent = text;
    return node;
  }

  var ICON_POWER = [
    { tag: "path", d: "M8 2.2v5.3" },
    { tag: "path", d: "M4.6 4.1a5.2 5.2 0 1 0 6.8 0" },
  ];

  var ICON_CLOCK = [
    { tag: "circle", cx: 8, cy: 8, r: 6 },
    { tag: "path", d: "M8 4.8v3.4l2.2 1.4" },
  ];

  var ICON_INFO = [
    { tag: "circle", cx: 8, cy: 8, r: 6 },
    { tag: "path", d: "M8 7.2v3.6" },
    { tag: "circle", cx: 8, cy: 5.1, r: 0.55, fill: "currentColor", stroke: "none" },
  ];

  var ICON_TRAY = [
    { tag: "path", d: "M3 12.5h10" },
    { tag: "path", d: "M8 3.5v6.5" },
    { tag: "path", d: "M5.2 7.2 8 10l2.8-2.8" },
  ];

  var ICON_EXT = [
    { tag: "path", d: "M6.5 3.5H3.5a1 1 0 0 0-1 1v8a1 1 0 0 0 1 1h8a1 1 0 0 0 1-1v-3" },
    { tag: "path", d: "M9.5 2.5h4v4" },
    { tag: "path", d: "M13.5 2.5 7.5 8.5" },
  ];

  var ICON_WARN = [
    { tag: "path", d: "M8 2 1.8 13h12.4L8 2z" },
    { tag: "path", d: "M8 6.2v3.2" },
    { tag: "circle", cx: 8, cy: 11.2, r: 0.5, fill: "currentColor", stroke: "none" },
  ];

  var refs = null;
  var isDraggingTimeout = false;
  var windowListenersBound = false;
  var i18nBound = false;
  var currentGithubUrl = "";
  var pendingAutostart = null;
  var pendingAutostartAt = 0;
  var AUTOSTART_PENDING_MS = 500;

  function endDrag() {
    isDraggingTimeout = false;
  }

  function makeCardHeader(titleText, subtitleText, iconPaths) {
    var head = el("div", "card-header");
    var left = el("div");
    var titleGroup = el("div", "card-title-group");
    var ico = makeIcon(iconPaths, 15, 1.7);
    if (ico.classList) ico.classList.add("card-icon");
    titleGroup.appendChild(ico);
    var titleEl = el("h2", "card-title", titleText);
    titleGroup.appendChild(titleEl);
    left.appendChild(titleGroup);
    var subtitleEl = null;
    if (subtitleText) {
      subtitleEl = el("p", "card-subtitle", subtitleText);
      left.appendChild(subtitleEl);
    }
    head.appendChild(left);
    return { root: head, title: titleEl, subtitle: subtitleEl };
  }

  function makeSwitchRow(labelText, hintText, inputId, onToggle) {
    var row = el("label", "switch-row");
    row.htmlFor = inputId;

    var textWrap = el("span", "switch-text");
    var labelEl = el("span", "switch-label", labelText);
    textWrap.appendChild(labelEl);
    var hintEl = null;
    if (hintText) {
      hintEl = el("span", "switch-hint", hintText);
      textWrap.appendChild(hintEl);
    }

    var switchWrap = el("span", "switch");
    var input = document.createElement("input");
    input.type = "checkbox";
    input.id = inputId;
    var slider = el("span", "switch-slider");
    switchWrap.appendChild(input);
    switchWrap.appendChild(slider);

    input.addEventListener("change", function () {
      onToggle(!!input.checked);
    });

    row.appendChild(textWrap);
    row.appendChild(switchWrap);

    return { row: row, input: input, label: labelEl, hint: hintEl };
  }

  function makeKvItem(labelText, valueClass) {
    var label = el("div", "kv-label", labelText);
    var value = el("div", valueClass || "kv-value", "");
    return { label: label, value: value };
  }

  function applySettingsTranslations() {
    if (!refs) return;
    refs.autostartHeader.title.textContent = t("settings.autostart.title");
    if (refs.autostartHeader.subtitle) {
      refs.autostartHeader.subtitle.textContent = t("settings.autostart.subtitle");
    }
    refs.autostartSwitch.label.textContent = t("settings.autostart.label");
    if (refs.autostartSwitch.hint) {
      refs.autostartSwitch.hint.textContent = t("settings.autostart.hint");
    }
    refs.kvKeyLabel.textContent = t("settings.autostart.regKey");
    refs.kvValLabel.textContent = t("settings.autostart.regValue");
    refs.kvArgLabel.textContent = t("settings.autostart.regArg");
    refs.btnTrayLabel.textContent = t("settings.autostart.btnTray");

    refs.afkHeader.title.textContent = t("settings.afk.title");
    if (refs.afkHeader.subtitle) {
      refs.afkHeader.subtitle.textContent = t("settings.afk.subtitle");
    }
    refs.afkSwitch.label.textContent = t("settings.afk.label");
    if (refs.afkSwitch.hint) {
      refs.afkSwitch.hint.textContent = t("settings.afk.hint");
    }
    refs.timeoutLabel.textContent = t("settings.afk.timeout");
    refs.afkNote.textContent = t("settings.afk.note");

    refs.infoHeader.title.textContent = t("settings.info.title");
    if (refs.infoHeader.subtitle) {
      refs.infoHeader.subtitle.textContent = t("settings.info.subtitle");
    }
    refs.kvVersionLabel.textContent = t("settings.info.version");
    refs.kvDeveloperLabel.textContent = t("settings.info.developer");
    refs.kvGithubLabel.textContent = t("settings.info.github");
    refs.kvHardwareLabel.textContent = t("settings.info.hardware");
  }

  function buildSkeleton(container) {
    container.textContent = "";

    var stack = el("div", "settings-stack");

    // -----------------------------------------------------------------------
    // Card 1 – Start with Windows
    // -----------------------------------------------------------------------
    var cardAutostart = el("section", "card");
    var autostartHeader = makeCardHeader(
      t("settings.autostart.title"),
      t("settings.autostart.subtitle"),
      ICON_POWER
    );
    cardAutostart.appendChild(autostartHeader.root);

    var autostartSwitch = makeSwitchRow(
      t("settings.autostart.label"),
      t("settings.autostart.hint"),
      "settings-autostart-toggle",
      function (enabled) {
        pendingAutostart = enabled;
        pendingAutostartAt = Date.now();
        if (refs && refs.autostartToggle) {
          refs.autostartToggle.checked = enabled;
        }
        sendIpc({ type: "setAutostart", enabled: enabled });
      }
    );
    cardAutostart.appendChild(autostartSwitch.row);

    var autostartError = el("div", "alert alert-err");
    autostartError.style.display = "none";
    autostartError.setAttribute("role", "alert");
    var errIconWrap = el("span", "alert-icon");
    errIconWrap.appendChild(makeIcon(ICON_WARN, 14, 1.75));
    var errTextSpan = el("span", "alert-text", "");
    autostartError.appendChild(errIconWrap);
    autostartError.appendChild(errTextSpan);
    cardAutostart.appendChild(autostartError);

    var regWell = el("div", "well");
    var regGrid = el("div", "reg-grid");

    var kvKey = makeKvItem(t("settings.autostart.regKey"), "kv-value mono");
    var kvVal = makeKvItem(t("settings.autostart.regValue"), "kv-value mono");
    var kvArg = makeKvItem(t("settings.autostart.regArg"), "kv-value mono");

    regGrid.appendChild(kvKey.label);
    regGrid.appendChild(kvKey.value);
    regGrid.appendChild(kvVal.label);
    regGrid.appendChild(kvVal.value);
    regGrid.appendChild(kvArg.label);
    regGrid.appendChild(kvArg.value);
    regWell.appendChild(regGrid);
    cardAutostart.appendChild(regWell);

    var actions1 = el("div", "card-actions");
    var btnTray = el("button", "btn btn-secondary btn-sm");
    btnTray.type = "button";
    btnTray.appendChild(makeIcon(ICON_TRAY, 14, 1.75));
    var btnTrayLabel = el("span", "", t("settings.autostart.btnTray"));
    btnTray.appendChild(btnTrayLabel);
    btnTray.addEventListener("click", function () {
      sendIpc({ type: "minimizeToTray" });
    });
    actions1.appendChild(btnTray);
    cardAutostart.appendChild(actions1);

    stack.appendChild(cardAutostart);

    // -----------------------------------------------------------------------
    // Card 2 – AFK / Idle Management
    // -----------------------------------------------------------------------
    var cardAfk = el("section", "card");
    var afkHeader = makeCardHeader(
      t("settings.afk.title"),
      t("settings.afk.subtitle"),
      ICON_CLOCK
    );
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

    var sliderGroup = el("div", "control-group");
    var sliderHeader = el("div", "control-header");
    var sliderLabel = el("label", "control-label", t("settings.afk.timeout"));
    sliderLabel.htmlFor = "settings-afk-timeout";
    var timeoutBadge = el("span", "badge value-badge", "60 s");
    sliderHeader.appendChild(sliderLabel);
    sliderHeader.appendChild(timeoutBadge);

    var timeoutSlider = document.createElement("input");
    timeoutSlider.type = "range";
    timeoutSlider.id = "settings-afk-timeout";
    timeoutSlider.className = "range-slider";
    timeoutSlider.min = "10";
    timeoutSlider.max = "600";
    timeoutSlider.step = "5";
    timeoutSlider.value = "60";
    syncSliderFill(timeoutSlider);

    timeoutSlider.addEventListener("pointerdown", function () {
      isDraggingTimeout = true;
    });
    timeoutSlider.addEventListener("mousedown", function () {
      isDraggingTimeout = true;
    });
    timeoutSlider.addEventListener("touchstart", function () {
      isDraggingTimeout = true;
    }, { passive: true });

    if (!windowListenersBound) {
      windowListenersBound = true;
      window.addEventListener("pointerup", endDrag);
      window.addEventListener("mouseup", endDrag);
      window.addEventListener("touchend", endDrag);
      window.addEventListener("pointercancel", endDrag);
    }

    timeoutSlider.addEventListener("input", function () {
      var secs = Number(timeoutSlider.value);
      timeoutBadge.textContent = secs + " s";
      syncSliderFill(timeoutSlider);
      sendIpc({ type: "setAfkTimeoutSecs", secs: secs });
    });

    timeoutSlider.addEventListener("change", function () {
      var secs = Number(timeoutSlider.value);
      isDraggingTimeout = false;
      timeoutBadge.textContent = secs + " s";
      syncSliderFill(timeoutSlider);
      sendIpc({ type: "setAfkTimeoutSecs", secs: secs });
    });

    var rangeBounds = el("div", "range-bounds");
    rangeBounds.appendChild(el("span", null, "10 s"));
    rangeBounds.appendChild(el("span", null, "600 s"));

    sliderGroup.appendChild(sliderHeader);
    sliderGroup.appendChild(timeoutSlider);
    sliderGroup.appendChild(rangeBounds);
    cardAfk.appendChild(sliderGroup);

    var afkNote = el("p", "muted-note", t("settings.afk.note"));
    cardAfk.appendChild(afkNote);

    stack.appendChild(cardAfk);

    // -----------------------------------------------------------------------
    // Card 3 – Application Info
    // -----------------------------------------------------------------------
    var cardInfo = el("section", "card");
    var infoHeader = makeCardHeader(
      t("settings.info.title"),
      t("settings.info.subtitle"),
      ICON_INFO
    );
    cardInfo.appendChild(infoHeader.root);

    var infoGrid = el("div", "info-grid");

    var kvVersion = makeKvItem(t("settings.info.version"), "kv-value mono tabular-nums");
    var kvDeveloper = makeKvItem(t("settings.info.developer"), "kv-value");
    var kvGithubLabel = el("div", "kv-label", t("settings.info.github"));
    var kvGithubValue = el("div", "kv-value");
    var githubLink = el("a", "ext-link", "");
    githubLink.href = "#";
    var githubLinkText = el("span", "", "");
    githubLink.appendChild(githubLinkText);
    githubLink.appendChild(makeIcon(ICON_EXT, 12, 1.8));
    githubLink.addEventListener("click", function (ev) {
      ev.preventDefault();
      if (currentGithubUrl) {
        sendIpc({ type: "openExternalUrl", url: currentGithubUrl });
      }
    });
    kvGithubValue.appendChild(githubLink);
    var kvHardware = makeKvItem(t("settings.info.hardware"), "kv-value mono");

    infoGrid.appendChild(kvVersion.label);
    infoGrid.appendChild(kvVersion.value);
    infoGrid.appendChild(kvDeveloper.label);
    infoGrid.appendChild(kvDeveloper.value);
    infoGrid.appendChild(kvGithubLabel);
    infoGrid.appendChild(kvGithubValue);
    infoGrid.appendChild(kvHardware.label);
    infoGrid.appendChild(kvHardware.value);

    cardInfo.appendChild(infoGrid);

    stack.appendChild(cardInfo);

    container.appendChild(stack);

    refs = {
      container: container,
      autostartHeader: autostartHeader,
      autostartSwitch: autostartSwitch,
      kvKeyLabel: kvKey.label,
      kvValLabel: kvVal.label,
      kvArgLabel: kvArg.label,
      btnTrayLabel: btnTrayLabel,
      afkHeader: afkHeader,
      afkSwitch: afkSwitch,
      timeoutLabel: sliderLabel,
      afkNote: afkNote,
      infoHeader: infoHeader,
      kvVersionLabel: kvVersion.label,
      kvDeveloperLabel: kvDeveloper.label,
      kvGithubLabel: kvGithubLabel,
      kvHardwareLabel: kvHardware.label,
      autostartToggle: autostartSwitch.input,
      autostartError: autostartError,
      autostartErrorText: errTextSpan,
      regKey: kvKey.value,
      regValue: kvVal.value,
      regArg: kvArg.value,
      afkToggle: afkSwitch.input,
      timeoutGroup: sliderGroup,
      timeoutSlider: timeoutSlider,
      timeoutBadge: timeoutBadge,
      metaVersion: kvVersion.value,
      metaDeveloper: kvDeveloper.value,
      metaGithubLink: githubLink,
      metaGithubText: githubLinkText,
      metaHardware: kvHardware.value,
    };

    if (!i18nBound && window.G316X_I18N && typeof window.G316X_I18N.onChange === "function") {
      i18nBound = true;
      window.G316X_I18N.onChange(applySettingsTranslations);
    }
  }

  window.G316X.renderSettings = function (state) {
    var container = document.getElementById("tab-settings");
    if (!container || !state) return;

    if (!refs || refs.container !== container) {
      buildSkeleton(container);
    }

    // Card 1 – Avvio con Windows
    var autostart = state.autostart || {};
    var enabled = !!autostart.enabled;
    var errText = typeof autostart.error === "string" ? autostart.error.trim() : "";

    if (pendingAutostart !== null) {
      var elapsed = Date.now() - pendingAutostartAt;
      if (errText.length > 0 || enabled === pendingAutostart || elapsed >= AUTOSTART_PENDING_MS) {
        pendingAutostart = null;
        pendingAutostartAt = 0;
      }
    }

    var effectiveEnabled = pendingAutostart !== null ? pendingAutostart : enabled;
    if (refs.autostartToggle.checked !== effectiveEnabled) {
      refs.autostartToggle.checked = effectiveEnabled;
    }

    if (errText.length > 0) {
      refs.autostartErrorText.textContent = errText;
      refs.autostartError.style.display = "";
    } else {
      refs.autostartErrorText.textContent = "";
      refs.autostartError.style.display = "none";
    }

    refs.regKey.textContent = autostart.registryKey || "—";
    refs.regValue.textContent = autostart.valueName || "—";
    refs.regArg.textContent = autostart.argument || "—";

    // Card 2 – Gestione AFK / Idle
    var afkEnabled = !!state.afkEnabled;
    if (refs.afkToggle.checked !== afkEnabled) {
      refs.afkToggle.checked = afkEnabled;
    }

    refs.timeoutSlider.disabled = !afkEnabled;
    refs.timeoutGroup.classList.toggle("is-disabled", !afkEnabled);

    if (!isDraggingTimeout) {
      var secs = Number(state.afkTimeoutSecs);
      if (!Number.isFinite(secs)) secs = 60;
      secs = Math.max(10, Math.min(600, Math.round(secs)));
      refs.timeoutSlider.value = String(secs);
      refs.timeoutBadge.textContent = secs + " s";
      syncSliderFill(refs.timeoutSlider);
    }

    // Card 3 – Informazioni Applicazione
    var meta = state.metadata || {};
    refs.metaVersion.textContent = meta.version
      ? "v" + String(meta.version).replace(/^v/i, "")
      : "—";
    refs.metaDeveloper.textContent = meta.developer || "—";
    refs.metaHardware.textContent = meta.hardware || "—";

    var githubUrl = typeof meta.githubUrl === "string" ? meta.githubUrl : "";
    currentGithubUrl = githubUrl;
    refs.metaGithubText.textContent = githubUrl || "—";
    refs.metaGithubLink.href = githubUrl || "#";
  };
})();
